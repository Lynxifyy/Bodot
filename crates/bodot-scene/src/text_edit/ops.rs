//! Bound `TextEdit` operations: text mutation, selection, clipboard, queries and
//! keyboard input. State layout and raw edit primitives live in the parent module.

use super::*;
use bodot_core::math::{Rect2i, Vector2, Vector2i};
use bodot_core::string::GString;
use bodot_core::variant::{PackedInt32Array, PackedStringArray, Variant};
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn arg_string(args: &[Variant], index: usize) -> String {
    match args.get(index) {
        Some(Variant::String(value)) => value.to_string(),
        Some(Variant::StringName(value)) => value.to_string(),
        _ => String::new(),
    }
}

pub(super) fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    match args.get(index) {
        Some(Variant::Int(value)) => *value,
        Some(Variant::Float(value)) => *value as i64,
        _ => fallback,
    }
}

pub(super) fn arg_bool(args: &[Variant], index: usize, fallback: bool) -> bool {
    args.get(index).map(Variant::as_bool).unwrap_or(fallback)
}

fn flush(object: &mut Object) {
    let events = {
        let Some(state) = object.state_mut::<TextEditState>() else {
            return;
        };
        if state.depth > 0 {
            return;
        }
        let events = (
            state.text_dirty,
            state.caret_dirty,
            state.edited_from.take(),
            state.edited_to.take(),
        );
        state.text_dirty = false;
        state.caret_dirty = false;
        events
    };
    if let (_, _, Some(from), Some(to)) = events {
        let _ = object.emit_signal("lines_edited_from", &[Variant::Int(from), Variant::Int(to)]);
    }
    if events.0 {
        let _ = object.emit_signal("text_changed", &[]);
    }
    if events.1 {
        let _ = object.emit_signal("caret_changed", &[]);
    }
}

pub(super) fn begin(object: &mut Object) -> Result<(), String> {
    state_mut(object)?.prepare();
    Ok(())
}

pub(super) fn end(object: &mut Object) -> Result<(), String> {
    state_mut(object)?.finish();
    flush(object);
    Ok(())
}

/* Text and edit operations. */

pub(super) fn m_set_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let text = arg_string(args, 0);
    let last_line = {
        let state = state_mut(object)?;
        state.prepare();
        let old_last = state.lines.len().saturating_sub(1);
        let old_end = state.lines[old_last].chars().count();
        state.raw_remove(0, 0, old_last, old_end);
        state.raw_insert(0, 0, &text);
        state.carets.clear();
        state.carets.push(Caret::default());
        state.caret_dirty = false;
        state.text_dirty = false;
        state.finish();
        state.lines.len().saturating_sub(1)
    };
    flush(object);
    let _ = object.emit_signal(
        "lines_edited_from",
        &[Variant::Int(0), Variant::Int(last_line as i64)],
    );
    let _ = object.emit_signal("text_set", &[]);
    Ok(Variant::Nil)
}

pub(super) fn m_get_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let state = state_of(object)?;
    Ok(Variant::String(GString::from_utf8(
        state
            .lines
            .get(line.max(0) as usize)
            .map(String::as_str)
            .unwrap_or(""),
    )))
}

pub(super) fn m_get_line_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.lines.len() as i64))
}

pub(super) fn m_insert_text_at_caret(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let text = arg_string(args, 0);
    let index = arg_int(args, 1, -1);
    let order = {
        let state = state_of(object)?;
        if !state.editable {
            return Ok(Variant::Nil);
        }
        state.reverse_caret_order(index)
    };
    if order.is_empty() {
        return Ok(Variant::Nil);
    }
    begin(object)?;
    {
        let state = state_mut(object)?;
        for caret in order {
            state.insert_at_index(&text, caret);
        }
        state.merge_carets();
    }
    end(object)?;
    Ok(Variant::Nil)
}

pub(super) fn m_insert_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let text = arg_string(args, 0);
    let line = arg_int(args, 1, 0);
    let column = arg_int(args, 2, 0);
    begin(object)?;
    {
        let state = state_mut(object)?;
        if !state.editable {
            state.finish();
            return Ok(Variant::Nil);
        }
        let (line, column) = state.clamp_caret(line, column);
        let (end_line, end_column) = state.raw_insert(line, column, &text);
        state.adjust_positions_after((line, column), (end_line, end_column), None);
        state.caret_dirty = true;
        state.finish();
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_remove_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from_line = arg_int(args, 0, 0);
    let from_column = arg_int(args, 1, 0);
    let to_line = arg_int(args, 2, 0);
    let to_column = arg_int(args, 3, 0);
    begin(object)?;
    {
        let state = state_mut(object)?;
        if !state.editable {
            state.finish();
            return Ok(Variant::Nil);
        }
        let from = state.clamp_caret(from_line, from_column);
        let to = state.clamp_caret(to_line, to_column);
        if from >= to {
            state.finish();
            return Ok(Variant::Nil);
        }
        state.raw_remove(from.0, from.1, to.0, to.1);
        state.adjust_positions_after(from, to, None);
        state.caret_dirty = true;
        state.finish();
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_backspace(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let order = {
        let state = state_of(object)?;
        if !state.editable {
            return Ok(Variant::Nil);
        }
        state.reverse_caret_order(index)
    };
    if order.is_empty() {
        return Ok(Variant::Nil);
    }
    begin(object)?;
    {
        let state = state_mut(object)?;
        for caret_index in order {
            let Some(caret) = state.carets.get(caret_index).cloned() else {
                continue;
            };
            if caret.selection_active {
                state.delete_selection_at(caret_index);
                continue;
            }
            if caret.line == 0 && caret.column == 0 {
                continue;
            }
            let (from_line, from_column) = if caret.column == 0 {
                let previous = caret.line - 1;
                (previous, state.lines[previous].chars().count())
            } else if state.caret_mid_grapheme || !state.backspace_deletes_composite {
                (caret.line, caret.column - 1)
            } else {
                let text = &state.lines[caret.line];
                let prefix = text_slice(text, 0, caret.column);
                let previous = prefix
                    .grapheme_indices(true)
                    .next_back()
                    .map(|(byte, _)| prefix[..byte].chars().count())
                    .unwrap_or(0);
                (caret.line, previous)
            };
            state.raw_remove(from_line, from_column, caret.line, caret.column);
            state.adjust_positions_after(
                (from_line, from_column),
                (caret.line, caret.column),
                Some(caret_index),
            );
            if let Some(caret) = state.carets.get_mut(caret_index) {
                caret.line = from_line;
                caret.column = from_column;
                caret.origin_line = from_line;
                caret.origin_column = from_column;
                caret.selection_active = false;
            }
            state.caret_dirty = true;
        }
        state.merge_carets();
    }
    end(object)?;
    Ok(Variant::Nil)
}

fn delete_char_at(object: &mut Object, index: i64) -> Result<(), String> {
    let order = {
        let state = state_of(object)?;
        if !state.editable {
            return Ok(());
        }
        state.reverse_caret_order(index)
    };
    if order.is_empty() {
        return Ok(());
    }
    begin(object)?;
    {
        let state = state_mut(object)?;
        for caret_index in order {
            let Some(caret) = state.carets.get(caret_index).cloned() else {
                continue;
            };
            if caret.selection_active {
                state.delete_selection_at(caret_index);
                continue;
            }
            let length = state.lines[caret.line].chars().count();
            if caret.column < length {
                state.raw_remove(caret.line, caret.column, caret.line, caret.column + 1);
                state.adjust_positions_after(
                    (caret.line, caret.column),
                    (caret.line, caret.column + 1),
                    Some(caret_index),
                );
                state.caret_dirty = true;
            } else if caret.line + 1 < state.lines.len() {
                state.raw_remove(caret.line, caret.column, caret.line + 1, 0);
                state.adjust_positions_after(
                    (caret.line, caret.column),
                    (caret.line + 1, 0),
                    Some(caret_index),
                );
                state.caret_dirty = true;
            }
        }
    }
    end(object)?;
    Ok(())
}

pub(super) fn m_delete_selection(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    {
        let state = state_of(object)?;
        if !state.editable {
            return Ok(Variant::Nil);
        }
    }
    begin(object)?;
    {
        let state = state_mut(object)?;
        if index < 0 {
            for caret in 0..state.carets.len() {
                state.delete_selection_at(caret);
            }
        } else {
            state.delete_selection_at(index.max(0) as usize);
        }
    }
    end(object)?;
    Ok(Variant::Nil)
}

pub(super) fn m_deselect(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let state = state_mut(object)?;
    if index < 0 {
        for caret in &mut state.carets {
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
    } else if let Some(caret) = state.carets.get_mut(index.max(0) as usize) {
        caret.selection_active = false;
        caret.selection_mode = SELECTION_MODE_NONE;
    }
    state.caret_dirty = true;
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_select(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let origin_line = arg_int(args, 0, 0);
    let origin_column = arg_int(args, 1, 0);
    let caret_line = arg_int(args, 2, 0);
    let caret_column = arg_int(args, 3, 0);
    let index = arg_int(args, 4, 0);
    let state = state_mut(object)?;
    let (origin_line, origin_column) = state.clamp_caret(origin_line, origin_column);
    let (caret_line, caret_column) = state.clamp_caret(caret_line, caret_column);
    let selecting = state.selecting_enabled;
    let Some(caret) = state.carets.get_mut(index.max(0) as usize) else {
        return Ok(Variant::Nil);
    };
    caret.line = caret_line;
    caret.column = caret_column;
    caret.origin_line = origin_line;
    caret.origin_column = origin_column;
    caret.selection_active =
        selecting && (origin_line != caret_line || origin_column != caret_column);
    caret.selection_mode = if caret.selection_active {
        SELECTION_MODE_SHIFT
    } else {
        SELECTION_MODE_NONE
    };
    state.caret_dirty = true;
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_select_all(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    begin(object)?;
    {
        let state = state_mut(object)?;
        if !state.selecting_enabled {
            state.finish();
            return Ok(Variant::Nil);
        }
        let last = state.lines.len() - 1;
        let length = state.lines[last].chars().count();
        if last == 0 && length == 0 {
            state.finish();
            return Ok(Variant::Nil);
        }
        state.carets.clear();
        state.carets.push(Caret {
            line: last,
            column: length,
            origin_line: 0,
            origin_column: 0,
            selection_active: true,
            selection_mode: SELECTION_MODE_SHIFT,
            last_wrap_index: 0,
        });
        state.caret_dirty = true;
        state.finish();
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_has_selection(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let state = state_of(object)?;
    if index < 0 {
        return Ok(Variant::Bool(
            state.carets.iter().any(|caret| caret.selection_active),
        ));
    }
    Ok(Variant::Bool(
        state
            .carets
            .get(index.max(0) as usize)
            .map(|caret| caret.selection_active)
            .unwrap_or(false),
    ))
}

pub(super) fn m_get_selected_text(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let state = state_of(object)?;
    let mut parts = Vec::new();
    for caret_index in if index < 0 {
        (0..state.carets.len()).collect::<Vec<_>>()
    } else {
        vec![index.max(0) as usize]
    } {
        let Some(caret) = state.carets.get(caret_index) else {
            continue;
        };
        let Some((from, to)) = state.selected_range(caret) else {
            continue;
        };
        if from.0 == to.0 {
            parts.push(text_slice(&state.lines[from.0], from.1, to.1).to_owned());
        } else {
            let end = state.lines[from.0].chars().count();
            let mut text = text_slice(&state.lines[from.0], from.1, end).to_owned();
            for line in &state.lines[from.0 + 1..to.0] {
                text.push('\n');
                text.push_str(line);
            }
            text.push('\n');
            text.push_str(text_slice(&state.lines[to.0], 0, to.1));
            parts.push(text);
        }
    }
    Ok(Variant::String(GString::from_utf8(&parts.join("\n"))))
}

fn selection_bounds(state: &TextEditState, index: i64) -> Option<((usize, usize), (usize, usize))> {
    state
        .caret(index)
        .and_then(|caret| state.selected_range(caret))
}

pub(super) fn m_get_selection_from_line(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    Ok(Variant::Int(
        selection_bounds(state, index)
            .map(|(from, _)| from.0 as i64)
            .unwrap_or_else(|| {
                state
                    .caret(index)
                    .map(|caret| caret.line as i64)
                    .unwrap_or(-1)
            }),
    ))
}

pub(super) fn m_get_selection_from_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    Ok(Variant::Int(
        selection_bounds(state, index)
            .map(|(from, _)| from.1 as i64)
            .unwrap_or_else(|| {
                state
                    .caret(index)
                    .map(|caret| caret.column as i64)
                    .unwrap_or(-1)
            }),
    ))
}

pub(super) fn m_get_selection_to_line(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    Ok(Variant::Int(
        selection_bounds(state, index)
            .map(|(_, to)| to.0 as i64)
            .unwrap_or_else(|| {
                state
                    .caret(index)
                    .map(|caret| caret.line as i64)
                    .unwrap_or(-1)
            }),
    ))
}

pub(super) fn m_get_selection_to_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    Ok(Variant::Int(
        selection_bounds(state, index)
            .map(|(_, to)| to.1 as i64)
            .unwrap_or_else(|| {
                state
                    .caret(index)
                    .map(|caret| caret.column as i64)
                    .unwrap_or(-1)
            }),
    ))
}

pub(super) fn m_get_selection_origin_line(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    Ok(Variant::Int(
        state_of(object)?
            .caret(index)
            .map(|caret| caret.origin_line as i64)
            .unwrap_or(-1),
    ))
}

pub(super) fn m_get_selection_origin_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    Ok(Variant::Int(
        state_of(object)?
            .caret(index)
            .map(|caret| caret.origin_column as i64)
            .unwrap_or(-1),
    ))
}

pub(super) fn m_set_selection_origin_line(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let index = arg_int(args, 3, 0);
    let state = state_mut(object)?;
    if !state.selecting_enabled {
        return Ok(Variant::Nil);
    }
    let (line, _) = state.clamp_caret(line, 0);
    if let Some(caret) = state.carets.get_mut(index.max(0) as usize) {
        caret.origin_line = line;
        caret.origin_column = caret.origin_column.min(state.lines[line].chars().count());
        if caret.selection_active
            && caret.line == caret.origin_line
            && caret.column == caret.origin_column
        {
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
    }
    state.caret_dirty = true;
    Ok(Variant::Nil)
}

pub(super) fn m_set_selection_origin_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let column = arg_int(args, 0, 0);
    let index = arg_int(args, 1, 0);
    let state = state_mut(object)?;
    if !state.selecting_enabled {
        return Ok(Variant::Nil);
    }
    if let Some(caret) = state.carets.get_mut(index.max(0) as usize) {
        let length = state.lines[caret.origin_line].chars().count() as i64;
        caret.origin_column = column.clamp(0, length) as usize;
        if caret.selection_active
            && caret.line == caret.origin_line
            && caret.column == caret.origin_column
        {
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
    }
    state.caret_dirty = true;
    Ok(Variant::Nil)
}

pub(super) fn m_is_caret_after_selection_origin(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    let Some(caret) = state.caret(index) else {
        return Ok(Variant::Bool(false));
    };
    if !caret.selection_active {
        return Ok(Variant::Bool(true));
    }
    Ok(Variant::Bool(
        compare(
            caret.line,
            caret.column,
            caret.origin_line,
            caret.origin_column,
        ) != std::cmp::Ordering::Less,
    ))
}

pub(super) fn m_get_selection_mode(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?
            .carets
            .first()
            .map(|caret| caret.selection_mode)
            .unwrap_or(SELECTION_MODE_NONE),
    ))
}

pub(super) fn m_set_selection_mode(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let mode = arg_int(args, 0, 0);
    let state = state_mut(object)?;
    for caret in &mut state.carets {
        caret.selection_mode = mode;
    }
    Ok(Variant::Nil)
}

pub(super) fn m_get_caret_column(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    Ok(Variant::Int(
        state_of(object)?
            .caret(index)
            .map(|caret| caret.column as i64)
            .unwrap_or(-1),
    ))
}

pub(super) fn m_get_caret_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    Ok(Variant::Int(
        state_of(object)?
            .caret(index)
            .map(|caret| caret.line as i64)
            .unwrap_or(-1),
    ))
}

pub(super) fn m_get_caret_wrap_index(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    let Some(caret) = state.caret(index) else {
        return Ok(Variant::Int(-1));
    };
    let visual = state.visual_lines(control_width(object));
    let visual_index = state.visual_index_of(&visual, caret.line, caret.column);
    Ok(Variant::Int(
        visual[..visual_index]
            .iter()
            .filter(|(line, _, _)| *line == caret.line)
            .count() as i64,
    ))
}

pub(super) fn m_get_caret_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.carets.len() as i64))
}

pub(super) fn m_set_caret_column(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let column = arg_int(args, 0, 0);
    let index = arg_int(args, 2, 0);
    let state = state_mut(object)?;
    if let Some(caret) = state.carets.get_mut(index.max(0) as usize) {
        let length = state.lines[caret.line].chars().count() as i64;
        caret.column = column.clamp(0, length) as usize;
        if caret.selection_active
            && caret.line == caret.origin_line
            && caret.column == caret.origin_column
        {
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
    }
    state.caret_dirty = true;
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_set_caret_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let index = arg_int(args, 4, 0);
    let state = state_mut(object)?;
    let (line, _) = state.clamp_caret(line, 0);
    if let Some(caret) = state.carets.get_mut(index.max(0) as usize) {
        caret.line = line;
        let length = state.lines[line].chars().count();
        caret.column = caret.column.min(length);
        if caret.selection_active
            && caret.line == caret.origin_line
            && caret.column == caret.origin_column
        {
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
    }
    state.caret_dirty = true;
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_get_caret_draw_pos(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    let Some(caret) = state.caret(index) else {
        return Ok(Variant::Vector2(Vector2::ZERO));
    };
    let visual = state.visual_lines(control_width(object));
    let visual_index = state.visual_index_of(&visual, caret.line, caret.column);
    Ok(Variant::Vector2(Vector2::new(
        state.x_at_column(caret.line, caret.column),
        visual_index as f32 * gui_text::line_height(),
    )))
}

pub(super) fn m_add_caret(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let column = arg_int(args, 1, 0);
    let state = state_mut(object)?;
    if !state.caret_multiple {
        return Ok(Variant::Int(0));
    }
    let (line, column) = state.clamp_caret(line, column);
    if let Some(index) = state
        .carets
        .iter()
        .position(|caret| caret.line == line && caret.column == column)
    {
        return Ok(Variant::Int(index as i64));
    }
    state.carets.push(Caret {
        line,
        column,
        origin_line: line,
        origin_column: column,
        ..Caret::default()
    });
    state.caret_dirty = true;
    Ok(Variant::Int((state.carets.len() - 1) as i64))
}

pub(super) fn m_remove_caret(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_mut(object)?;
    if state.carets.len() > 1 && (index as usize) < state.carets.len() {
        state.carets.remove(index.max(0) as usize);
        state.caret_dirty = true;
    }
    Ok(Variant::Nil)
}

pub(super) fn m_remove_secondary_carets(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_mut(object)?;
    if state.carets.len() > 1 {
        state.carets.truncate(1);
        state.caret_dirty = true;
    }
    Ok(Variant::Nil)
}

pub(super) fn m_merge_overlapping_carets(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    begin(object)?;
    state_mut(object)?.merge_carets();
    end(object)?;
    Ok(Variant::Nil)
}

pub(super) fn m_get_sorted_carets(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_of(object)?;
    let mut indexes: Vec<usize> = (0..state.carets.len()).collect();
    indexes.sort_by_key(|index| {
        let caret = &state.carets[*index];
        state
            .selected_range(caret)
            .map(|(from, _)| from)
            .unwrap_or((caret.line, caret.column))
    });
    let mut out = PackedInt32Array::new();
    for index in indexes {
        out.push_back(index as i32);
    }
    Ok(Variant::PackedInt32Array(out))
}

pub(super) fn m_get_caret_index_edit_order(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    m_get_sorted_carets(object, &[])
}

/* Line operations. */

pub(super) fn m_set_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let text = arg_string(args, 1);
    begin(object)?;
    {
        let state = state_mut(object)?;
        if line < 0 || line as usize >= state.lines.len() {
            state.finish();
            return Ok(Variant::Nil);
        }
        let line = line as usize;
        let end = state.lines[line].chars().count();
        state.raw_remove(line, 0, line, end);
        let (_, end_column) = state.raw_insert(line, 0, &text);
        state.adjust_positions_after((line, 0), (line, end_column), None);
        state.caret_dirty = true;
        state.finish();
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_insert_line_at(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let text = arg_string(args, 1);
    begin(object)?;
    {
        let state = state_mut(object)?;
        if line < 0 || line as usize >= state.lines.len() {
            state.finish();
            return Ok(Variant::Nil);
        }
        let line = line as usize;
        let inserted = format!("{text}\n");
        let (end_line, end_column) = state.raw_insert(line, 0, &inserted);
        state.adjust_positions_after((line, 0), (end_line, end_column), None);
        state.caret_dirty = true;
        state.finish();
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_remove_line_at(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let move_carets = arg_bool(args, 1, true);
    begin(object)?;
    {
        let state = state_mut(object)?;
        if line < 0 || line as usize >= state.lines.len() {
            state.finish();
            return Ok(Variant::Nil);
        }
        let line = line as usize;
        if state.lines.len() == 1 {
            let end = state.lines[0].chars().count();
            state.raw_remove(0, 0, 0, end);
            state.adjust_positions_after((0, 0), (0, end), None);
            state.finish();
            flush(object);
            return Ok(Variant::Nil);
        }
        let last = line + 1 == state.lines.len();
        let (from_line, from_column, to_line, to_column) = if last {
            let previous = line - 1;
            (previous, state.lines[previous].chars().count(), line, 0)
        } else {
            (line, 0, line + 1, 0)
        };
        state.raw_remove(from_line, from_column, to_line, to_column);
        state.adjust_positions_after((from_line, from_column), (to_line, to_column), None);
        for caret in &mut state.carets {
            if caret.line >= to_line {
                caret.line = caret.line.saturating_sub(1);
            } else if caret.line >= from_line {
                caret.line = from_line;
                let length = state.lines[from_line].chars().count();
                caret.column = caret.column.min(length);
            }
            if !move_carets && caret.line == from_line {
                caret.line = (from_line + 1).min(state.lines.len().saturating_sub(1));
            }
        }
        state.caret_dirty = true;
        state.finish();
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_swap_lines(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = arg_int(args, 0, 0);
    let to = arg_int(args, 1, 0);
    begin(object)?;
    {
        let state = state_mut(object)?;
        if from != to
            && from >= 0
            && to >= 0
            && (from as usize) < state.lines.len()
            && (to as usize) < state.lines.len()
        {
            state.lines.swap(from as usize, to as usize);
            state.version += 1;
            let low = from.min(to) as usize;
            let high = from.max(to) as usize;
            state.edited_from = Some(low as i64);
            state.edited_to = Some(high as i64);
            state.text_dirty = true;
            for caret in &mut state.carets {
                if caret.line == from as usize {
                    caret.line = to as usize;
                } else if caret.line == to as usize {
                    caret.line = from as usize;
                }
                if caret.origin_line == from as usize {
                    caret.origin_line = to as usize;
                } else if caret.origin_line == to as usize {
                    caret.origin_line = from as usize;
                }
            }
            state.caret_dirty = true;
        }
        state.finish();
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    m_set_text(object, &[Variant::String(GString::from_utf8(""))])
}

/* Undo, version and clipboard. */

pub(super) fn m_undo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Ok(state) = state_mut(object) {
        if let Some(snapshot) = state.pop_undo() {
            let current = state.current_snapshot();
            state.push_redo(current);
            state.restore(snapshot);
            state.version += 1;
        }
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_redo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Ok(state) = state_mut(object) {
        if let Some(snapshot) = state.pop_redo() {
            let current = state.current_snapshot();
            state.push_undo(current);
            state.restore(snapshot);
            state.version += 1;
        }
    }
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_has_undo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(state_of(object)?.has_undo()))
}

pub(super) fn m_has_redo(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(state_of(object)?.has_redo()))
}

pub(super) fn m_clear_undo_history(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    state_mut(object)?.clear_history();
    Ok(Variant::Nil)
}

pub(super) fn m_get_version(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.version))
}

pub(super) fn m_get_saved_version(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.saved_version))
}

pub(super) fn m_tag_saved_version(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_mut(object)?;
    state.saved_version = state.version;
    Ok(Variant::Nil)
}

fn copy_selected(object: &mut Object, primary: bool) -> Result<(), String> {
    let text = {
        let state = state_of(object)?;
        let mut parts = Vec::new();
        for caret in &state.carets {
            if let Some((from, to)) = state.selected_range(caret) {
                if from.0 == to.0 {
                    parts.push(text_slice(&state.lines[from.0], from.1, to.1).to_owned());
                } else {
                    let end = state.lines[from.0].chars().count();
                    let mut piece = text_slice(&state.lines[from.0], from.1, end).to_owned();
                    for line in &state.lines[from.0 + 1..to.0] {
                        piece.push('\n');
                        piece.push_str(line);
                    }
                    piece.push('\n');
                    piece.push_str(text_slice(&state.lines[to.0], 0, to.1));
                    parts.push(piece);
                }
            } else if state.empty_selection_clipboard {
                parts.push(state.lines[caret.line].clone());
            }
        }
        parts.join("\n")
    };
    let state = state_mut(object)?;
    if primary {
        state.primary_clipboard = text;
    } else {
        state.clipboard = text;
    }
    Ok(())
}

pub(super) fn m_copy(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let _index = arg_int(args, 0, -1);
    copy_selected(object, false)?;
    Ok(Variant::Nil)
}

pub(super) fn m_cut(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    copy_selected(object, false)?;
    let Some(has_selection) = object
        .state::<TextEditState>()
        .map(|state| state.carets.iter().any(|caret| caret.selection_active))
    else {
        return Ok(Variant::Nil);
    };
    if has_selection {
        return m_delete_selection(object, &[Variant::Int(index)]);
    }
    let line = state_of(object)?
        .caret(index)
        .map(|caret| caret.line)
        .unwrap_or(0);
    m_remove_line_at(object, &[Variant::Int(line as i64), Variant::Bool(true)])
}

pub(super) fn m_paste(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let text = state_of(object)?.clipboard.clone();
    if text.is_empty() {
        return Ok(Variant::Nil);
    }
    m_insert_text_at_caret(
        object,
        &[
            Variant::String(GString::from_utf8(&text)),
            Variant::Int(index),
        ],
    )
}

pub(super) fn m_paste_primary(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, -1);
    let text = state_of(object)?.primary_clipboard.clone();
    if text.is_empty() {
        return Ok(Variant::Nil);
    }
    m_insert_text_at_caret(
        object,
        &[
            Variant::String(GString::from_utf8(&text)),
            Variant::Int(index),
        ],
    )
}

pub(super) fn m_apply_ime(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let text = state_of(object)?.ime_text.clone();
    if text.is_empty() {
        return Ok(Variant::Nil);
    }
    {
        state_mut(object)?.ime_text.clear();
    }
    m_insert_text_at_caret(object, &[Variant::String(GString::from_utf8(&text))])
}

pub(super) fn m_cancel_ime(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.ime_text.clear();
    Ok(Variant::Nil)
}

pub(super) fn m_has_ime_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(!state_of(object)?.ime_text.is_empty()))
}

pub(super) fn m_handle_unicode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = arg_int(args, 0, 0);
    let index = arg_int(args, 1, -1);
    let Some(character) = u32::try_from(value).ok().and_then(char::from_u32) else {
        return Ok(Variant::Nil);
    };
    m_insert_text_at_caret(
        object,
        &[
            Variant::String(GString::from_utf8(&character.to_string())),
            Variant::Int(index),
        ],
    )
}

pub(super) fn m_overtype_enabled(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Bool(state_of(object)?.overtype))
}

pub(super) fn m_set_overtype(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.overtype = arg_bool(args, 0, false);
    Ok(Variant::Nil)
}

pub(super) fn m_get_tab_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.tab_size))
}

pub(super) fn m_set_tab_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.tab_size = arg_int(args, 0, 4).max(1);
    Ok(Variant::Nil)
}

pub(super) fn m_set_search_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.search_text = arg_string(args, 0);
    Ok(Variant::Nil)
}

pub(super) fn m_set_search_flags(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.search_flags = arg_int(args, 0, 0);
    Ok(Variant::Nil)
}

/* Queries and layout. */

pub(super) fn m_get_line_height(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(gui_text::line_height().ceil() as i64))
}

pub(super) fn m_get_line_width(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let wrap = arg_int(args, 1, -1);
    let width = {
        let state = state_of(object)?;
        let Some(text) = state.lines.get(line.max(0) as usize) else {
            return Ok(Variant::Int(0));
        };
        if wrap < 0 {
            gui_text::text_width(text)
        } else {
            let visual = state.visual_lines(control_width(object));
            let mut count = 0;
            let mut found = None;
            for (source, start, end) in &visual {
                if *source == line.max(0) as usize {
                    if count == wrap {
                        found = Some(gui_text::text_width(text_slice(text, *start, *end)));
                        break;
                    }
                    count += 1;
                }
            }
            found.unwrap_or(0.0)
        }
    };
    Ok(Variant::Int(width.ceil() as i64))
}

pub(super) fn m_get_line_wrap_count(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let state = state_of(object)?;
    if line < 0 || line as usize >= state.lines.len() || state.wrap_mode == LINE_WRAPPING_NONE {
        return Ok(Variant::Int(0));
    }
    let visual = state.visual_lines(control_width(object));
    Ok(Variant::Int(
        visual
            .iter()
            .filter(|(source, _, _)| *source == line as usize)
            .count()
            .saturating_sub(1) as i64,
    ))
}

pub(super) fn m_get_line_wrapped_text(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let mut out = PackedStringArray::new();
    {
        let state = state_of(object)?;
        let Some(text) = state.lines.get(line.max(0) as usize) else {
            return Ok(Variant::PackedStringArray(out));
        };
        let visual = state.visual_lines(control_width(object));
        for (source, start, end) in visual {
            if source == line.max(0) as usize {
                out.push_back(GString::from_utf8(text_slice(text, start, end)));
            }
        }
    }
    Ok(Variant::PackedStringArray(out))
}

pub(super) fn m_is_line_wrapped(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let state = state_of(object)?;
    if line < 0 || line as usize >= state.lines.len() || state.wrap_mode == LINE_WRAPPING_NONE {
        return Ok(Variant::Bool(false));
    }
    let visual = state.visual_lines(control_width(object));
    Ok(Variant::Bool(
        visual
            .iter()
            .filter(|(source, _, _)| *source == line as usize)
            .count()
            > 1,
    ))
}

pub(super) fn m_get_line_wrap_index_at_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let column = arg_int(args, 1, 0);
    let state = state_of(object)?;
    let visual = state.visual_lines(control_width(object));
    let line_index = line.max(0) as usize;
    let Some(text) = state.lines.get(line_index) else {
        return Ok(Variant::Int(-1));
    };
    let column = column.clamp(0, text.chars().count() as i64) as usize;
    let visual_index = state.visual_index_of(&visual, line_index, column);
    Ok(Variant::Int(
        visual[..visual_index]
            .iter()
            .filter(|(source, _, _)| *source == line_index)
            .count() as i64,
    ))
}

pub(super) fn m_get_first_visible_line(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_of(object)?;
    let height = gui_text::line_height().max(1.0);
    Ok(Variant::Int(
        (state.scroll_vertical.max(0.0) / f64::from(height)) as i64,
    ))
}

pub(super) fn m_get_visible_line_count(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_of(object)?;
    let visual = state.visual_lines(control_width(object));
    let first = m_get_first_visible_line(object, &[])?.as_int().max(0) as usize;
    let height = control_height(object);
    let per_line = gui_text::line_height().max(1.0);
    let count = if height <= 0.0 {
        visual.len().saturating_sub(first)
    } else {
        (height / per_line).floor() as usize
    };
    Ok(Variant::Int(
        count.min(visual.len().saturating_sub(first)) as i64
    ))
}

pub(super) fn m_get_total_visible_line_count(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_of(object)?;
    Ok(Variant::Int(
        state.visual_lines(control_width(object)).len() as i64,
    ))
}

pub(super) fn m_get_visible_line_count_in_range(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let from = arg_int(args, 0, 0);
    let to = arg_int(args, 1, 0);
    let state = state_of(object)?;
    if from < 0 || to < 0 || from as usize >= state.lines.len() || to as usize >= state.lines.len()
    {
        return Ok(Variant::Int(0));
    }
    let (from, to) = if from <= to { (from, to) } else { (to, from) };
    let visual = state.visual_lines(control_width(object));
    Ok(Variant::Int(
        visual
            .iter()
            .filter(|(source, _, _)| *source >= from as usize && *source <= to as usize)
            .count() as i64,
    ))
}

pub(super) fn m_is_line_in_viewport(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let state = state_of(object)?;
    if line < 0 || line as usize >= state.lines.len() {
        return Ok(Variant::Bool(false));
    }
    let first = m_get_first_visible_line(object, &[])?.as_int().max(0);
    let visible = m_get_visible_line_count(object, &[])?.as_int();
    Ok(Variant::Bool(line >= first && line < first + visible))
}

pub(super) fn m_get_last_full_visible_line(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_of(object)?;
    let visual = state.visual_lines(control_width(object));
    let first = m_get_first_visible_line(object, &[])?.as_int().max(0) as usize;
    let visible = m_get_visible_line_count(object, &[])?.as_int().max(0) as usize;
    let index = (first + visible.saturating_sub(1)).min(visual.len().saturating_sub(1));
    Ok(Variant::Int(
        visual
            .get(index)
            .map(|(line, _, _)| *line as i64)
            .unwrap_or(-1),
    ))
}

pub(super) fn m_get_last_full_visible_line_wrap_index(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let state = state_of(object)?;
    let visual = state.visual_lines(control_width(object));
    let first = m_get_first_visible_line(object, &[])?.as_int().max(0) as usize;
    let visible = m_get_visible_line_count(object, &[])?.as_int().max(0) as usize;
    let index = (first + visible.saturating_sub(1)).min(visual.len().saturating_sub(1));
    let Some((line, _, _)) = visual.get(index) else {
        return Ok(Variant::Int(-1));
    };
    Ok(Variant::Int(
        visual[..index]
            .iter()
            .filter(|(source, _, _)| source == line)
            .count() as i64,
    ))
}

pub(super) fn m_get_line_column_at_pos(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let position = match args.first() {
        Some(Variant::Vector2i(value)) => *value,
        _ => Vector2i::ZERO,
    };
    let clamp_line = arg_bool(args, 1, true);
    let clamp_column = arg_bool(args, 2, true);
    let state = state_of(object)?;
    let visual = state.visual_lines(control_width(object));
    let height = gui_text::line_height().max(1.0);
    let mut index = (position.y.max(0) as f32 / height).floor() as usize;
    if index >= visual.len() {
        if !clamp_line {
            return Ok(Variant::Vector2i(Vector2i::new(-1, -1)));
        }
        index = visual.len().saturating_sub(1);
    }
    let (line, start, end) = visual[index];
    let text = &state.lines[line];
    let column = state.column_at_x(line, position.x.max(0) as f32).max(start);
    let column = column.min(end);
    if !clamp_column && column != state.column_at_x(line, position.x.max(0) as f32) {
        return Ok(Variant::Vector2i(Vector2i::new(-1, -1)));
    }
    let _ = text;
    Ok(Variant::Vector2i(Vector2i::new(
        line as i32,
        (start + column - start) as i32,
    )))
}

pub(super) fn m_get_pos_at_line_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let column = arg_int(args, 1, 0);
    let state = state_of(object)?;
    if line < 0 || line as usize >= state.lines.len() {
        return Ok(Variant::Vector2i(Vector2i::new(-1, -1)));
    }
    let line = line as usize;
    let column = state.clamp_caret(line as i64, column).1;
    let visual = state.visual_lines(control_width(object));
    let index = state.visual_index_of(&visual, line, column);
    Ok(Variant::Vector2i(Vector2i::new(
        state.x_at_column(line, column) as i32,
        (index as f32 * gui_text::line_height()) as i32,
    )))
}

pub(super) fn m_get_rect_at_line_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let column = arg_int(args, 1, 0);
    let state = state_of(object)?;
    if line < 0 || line as usize >= state.lines.len() {
        return Ok(Variant::Rect2i(Rect2i::new(Vector2i::ZERO, Vector2i::ZERO)));
    }
    let line = line as usize;
    let column = state.clamp_caret(line as i64, column).1;
    let visual = state.visual_lines(control_width(object));
    let index = state.visual_index_of(&visual, line, column);
    let text = &state.lines[line];
    let character = text
        .chars()
        .nth(column)
        .map(String::from)
        .unwrap_or_default();
    let width = gui_text::text_width(&character).ceil() as i32;
    Ok(Variant::Rect2i(Rect2i::new(
        Vector2i::new(
            state.x_at_column(line, column) as i32,
            (index as f32 * gui_text::line_height()) as i32,
        ),
        Vector2i::new(width, gui_text::line_height().ceil() as i32),
    )))
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

pub(super) fn m_get_word_at_pos(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = match args.first() {
        Some(Variant::Vector2(value)) => *value,
        _ => Vector2::ZERO,
    };
    let state = state_of(object)?;
    let visual = state.visual_lines(control_width(object));
    let height = gui_text::line_height().max(1.0);
    let index = (position.y.max(0.0) / height).floor() as usize;
    let Some((line, start, end)) = visual.get(index).copied() else {
        return Ok(Variant::String(GString::from_utf8("")));
    };
    let column = state
        .column_at_x(line, position.x.max(0.0))
        .clamp(start, end);
    Ok(Variant::String(GString::from_utf8(&word_at(
        &state.lines[line],
        column,
    ))))
}

fn word_at(text: &str, column: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() || column >= chars.len() || !is_word_char(chars[column]) {
        return String::new();
    }
    let mut start = column;
    while start > 0 && is_word_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = column + 1;
    while end < chars.len() && is_word_char(chars[end]) {
        end += 1;
    }
    chars[start..end].iter().collect()
}

pub(super) fn m_get_word_under_caret(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let state = state_of(object)?;
    let Some(caret) = state.caret(index) else {
        return Ok(Variant::String(GString::from_utf8("")));
    };
    Ok(Variant::String(GString::from_utf8(&word_at(
        &state.lines[caret.line],
        caret.column,
    ))))
}

pub(super) fn m_select_word_under_caret(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let (line, start, end) = {
        let state = state_of(object)?;
        let Some(caret) = state.caret(index) else {
            return Ok(Variant::Nil);
        };
        let word = word_at(&state.lines[caret.line], caret.column);
        if word.is_empty() {
            return Ok(Variant::Nil);
        }
        let chars: Vec<char> = state.lines[caret.line].chars().collect();
        let mut start = caret.column;
        while start > 0 && is_word_char(chars[start - 1]) {
            start -= 1;
        }
        (caret.line, start, start + word.chars().count())
    };
    m_select(
        object,
        &[
            Variant::Int(line as i64),
            Variant::Int(start as i64),
            Variant::Int(line as i64),
            Variant::Int(end as i64),
            Variant::Int(index),
        ],
    )
}

pub(super) fn m_get_first_non_whitespace_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let state = state_of(object)?;
    let Some(text) = state.lines.get(line.max(0) as usize) else {
        return Ok(Variant::Int(0));
    };
    Ok(Variant::Int(
        text.chars().take_while(|ch| ch.is_whitespace()).count() as i64,
    ))
}

pub(super) fn m_get_indent_level(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let state = state_of(object)?;
    let Some(text) = state.lines.get(line.max(0) as usize) else {
        return Ok(Variant::Int(0));
    };
    let mut tabs = 0;
    let mut spaces = 0;
    for ch in text.chars() {
        match ch {
            '\t' => tabs += 1,
            ' ' => spaces += 1,
            _ => break,
        }
    }
    Ok(Variant::Int(tabs * state.tab_size + spaces))
}

pub(super) fn m_get_line_with_ime(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let state = state_of(object)?;
    let Some(text) = state.lines.get(line.max(0) as usize) else {
        return Ok(Variant::String(GString::from_utf8("")));
    };
    if state.ime_text.is_empty()
        || state.carets.first().map(|c| c.line) != Some(line.max(0) as usize)
    {
        return Ok(Variant::String(GString::from_utf8(text)));
    }
    let column = state.carets[0].column;
    let mut combined = text_slice(text, 0, column).to_owned();
    combined.push_str(&state.ime_text);
    combined.push_str(text_slice(text, column, text.chars().count()));
    Ok(Variant::String(GString::from_utf8(&combined)))
}

pub(super) fn m_is_menu_visible(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    // No context menu is created by this class; a visible menu would need the
    // PopupMenu implementation that depends on the display layer.
    Ok(Variant::Bool(false))
}

pub(super) fn m_menu_option(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let option = arg_int(args, 0, 0);
    match option {
        MENU_CUT => m_cut(object, &[]),
        MENU_COPY => m_copy(object, &[]),
        MENU_PASTE => m_paste(object, &[]),
        MENU_CLEAR => m_delete_selection(object, &[]),
        MENU_SELECT_ALL => m_select_all(object, &[]),
        MENU_UNDO => m_undo(object, &[]),
        MENU_REDO => m_redo(object, &[]),
        _ => Ok(Variant::Nil),
    }
}

/* Search. */

fn find_in_line(
    line: &str,
    key: &str,
    from: usize,
    backwards: bool,
    match_case: bool,
    whole_words: bool,
) -> Option<usize> {
    let line: Vec<char> = line.chars().collect();
    let key_chars: Vec<char> = key.chars().collect();
    if key_chars.is_empty() || key_chars.len() > line.len() {
        return None;
    }
    let key_is_word_start = is_word_char(key_chars[0]);
    let key_is_word_end = is_word_char(*key_chars.last().unwrap_or(&' '));
    let last_start = line.len() - key_chars.len();
    let matches = |start: usize| -> bool {
        for (offset, key_char) in key_chars.iter().enumerate() {
            let candidate = line[start + offset];
            let equal = if match_case {
                candidate == *key_char
            } else {
                candidate.to_lowercase().eq(key_char.to_lowercase())
            };
            if !equal {
                return false;
            }
        }
        if whole_words {
            if key_is_word_start && start > 0 && is_word_char(line[start - 1]) {
                return false;
            }
            let after = start + key_chars.len();
            if key_is_word_end && after < line.len() && is_word_char(line[after]) {
                return false;
            }
        }
        true
    };
    if backwards {
        let start = from.min(last_start);
        (0..=start).rev().find(|index| matches(*index))
    } else {
        (from.min(last_start)..=last_start).find(|index| matches(*index))
    }
}

pub(super) fn m_search(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let key = arg_string(args, 0);
    let flags = arg_int(args, 1, 0);
    let from_line = arg_int(args, 2, 0);
    let from_column = arg_int(args, 3, 0);
    let state = state_of(object)?;
    if key.is_empty() || from_line < 0 || from_line as usize >= state.lines.len() || from_column < 0
    {
        return Ok(Variant::Vector2i(Vector2i::new(-1, -1)));
    }
    let backwards = flags & SEARCH_BACKWARDS != 0;
    let match_case = flags & SEARCH_MATCH_CASE != 0;
    let whole_words = flags & SEARCH_WHOLE_WORDS != 0;
    let mut line = from_line as usize;
    let mut column = from_column as usize;
    if backwards {
        let length = state.lines[line].chars().count();
        let key_length = key.chars().count();
        column = column.min(length.saturating_sub(key_length));
    }
    for _ in 0..state.lines.len() + 1 {
        if let Some(found) = find_in_line(
            &state.lines[line],
            &key,
            column,
            backwards,
            match_case,
            whole_words,
        ) {
            return Ok(Variant::Vector2i(Vector2i::new(found as i32, line as i32)));
        }
        if backwards {
            if line == 0 {
                line = state.lines.len() - 1;
                column = state.lines[line].chars().count();
            } else {
                line -= 1;
                column = state.lines[line].chars().count();
            }
        } else if line + 1 == state.lines.len() {
            line = 0;
            column = 0;
        } else {
            line += 1;
            column = 0;
        }
    }
    Ok(Variant::Vector2i(Vector2i::new(-1, -1)))
}

/* Keyboard and pointer input. */

fn event_property(event: &Variant, name: &str) -> Option<Variant> {
    let Variant::Object(id) = event else {
        return None;
    };
    let handle = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*id))?;
    let value = handle
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(name);
    Some(value)
}

fn move_caret_by_lines(state: &mut TextEditState, delta: i64, extend: bool) {
    let Some(caret) = state.carets.first_mut() else {
        return;
    };
    if extend && !caret.selection_active {
        caret.origin_line = caret.line;
        caret.origin_column = caret.column;
        caret.selection_active = true;
    } else if !extend && caret.selection_active {
        let ordered = compare(
            caret.origin_line,
            caret.origin_column,
            caret.line,
            caret.column,
        );
        let collapse = if delta < 0 {
            ordered != std::cmp::Ordering::Greater
        } else {
            ordered == std::cmp::Ordering::Greater
        };
        if collapse {
            caret.line = caret.origin_line;
            caret.column = caret.origin_column;
        }
        caret.selection_active = false;
        caret.selection_mode = SELECTION_MODE_NONE;
    }
    let target =
        (caret.line as i64 + delta).clamp(0, state.lines.len().saturating_sub(1) as i64) as usize;
    caret.line = target;
    let length = state.lines[target].chars().count();
    caret.column = caret.column.min(length);
}

pub(super) fn m_gui_input(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(event) = args.first() else {
        return Ok(Variant::Nil);
    };
    let pressed = event_property(event, "pressed")
        .map(|value| value.as_bool())
        .unwrap_or(true);
    if !pressed {
        return Ok(Variant::Nil);
    }

    // Pointer input. Absent properties read as zero, so a key event is not
    // mistaken for a left click.
    let button = event_property(event, "button_index")
        .map(|value| value.as_int())
        .unwrap_or(0);
    if button == 1 {
        let position = match event_property(event, "position") {
            Some(Variant::Vector2(value)) => value,
            _ => return Ok(Variant::Nil),
        };
        let line = (position.y.max(0.0) / gui_text::line_height().max(1.0)).floor() as i64;
        let state = state_mut(object)?;
        let (line, _) = state.clamp_caret(line, 0);
        let column = state.column_at_x(line, position.x.max(0.0));
        state.carets.clear();
        state.carets.push(Caret {
            line,
            column,
            origin_line: line,
            origin_column: column,
            ..Caret::default()
        });
        state.caret_dirty = true;
        flush(object);
        return Ok(Variant::Nil);
    }
    if button > 0 {
        return Ok(Variant::Nil);
    }

    let shift = event_property(event, "shift_pressed")
        .map(|value| value.as_bool())
        .unwrap_or(false);
    let action = event_property(event, "action").and_then(|value| match value {
        Variant::StringName(name) => Some(name.to_string()),
        Variant::String(name) => Some(name.to_string()),
        _ => None,
    });
    match action.as_deref() {
        Some("ui_text_backspace") => {
            m_backspace(object, &[])?;
        }
        Some("ui_text_delete") => {
            delete_char_at(object, -1)?;
        }
        Some("ui_text_left") => {
            move_horizontal(object, -1, shift)?;
        }
        Some("ui_text_right") => {
            move_horizontal(object, 1, shift)?;
        }
        Some("ui_text_up") => {
            move_vertical(object, -1, shift)?;
        }
        Some("ui_text_down") => {
            move_vertical(object, 1, shift)?;
        }
        Some("ui_text_home") => {
            move_to_edge(object, false, shift)?;
        }
        Some("ui_text_end") => {
            move_to_edge(object, true, shift)?;
        }
        Some("ui_text_newline") | Some("ui_accept") => {
            m_insert_text_at_caret(object, &[Variant::String(GString::from_utf8("\n"))])?;
        }
        Some("ui_text_tab") => {
            let insert = if state_of(object)?.tab_input_mode {
                "\t".to_owned()
            } else {
                String::new()
            };
            if !insert.is_empty() {
                m_insert_text_at_caret(object, &[Variant::String(GString::from_utf8(&insert))])?;
            }
        }
        Some("ui_select_all") => {
            m_select_all(object, &[])?;
        }
        Some("ui_cut") => {
            m_cut(object, &[])?;
        }
        Some("ui_copy") => {
            m_copy(object, &[])?;
        }
        Some("ui_paste") => {
            m_paste(object, &[])?;
        }
        Some("ui_undo") => {
            m_undo(object, &[])?;
        }
        Some("ui_redo") => {
            m_redo(object, &[])?;
        }
        _ => {
            let unicode = event_property(event, "unicode")
                .map(|value| value.as_int())
                .unwrap_or(0);
            if unicode > 0 {
                if let Some(character) = u32::try_from(unicode).ok().and_then(char::from_u32) {
                    m_insert_text_at_caret(
                        object,
                        &[Variant::String(GString::from_utf8(&character.to_string()))],
                    )?;
                }
            }
        }
    }
    Ok(Variant::Nil)
}

fn move_horizontal(object: &mut Object, delta: i64, extend: bool) -> Result<(), String> {
    let state = state_mut(object)?;
    let Some(current) = state.carets.first().cloned() else {
        return Ok(());
    };
    if !extend && current.selection_active {
        let (from, to) = state.selected_range(&current).unwrap_or((
            (current.line, current.column),
            (current.line, current.column),
        ));
        let target = if delta < 0 { from } else { to };
        let caret = &mut state.carets[0];
        caret.line = target.0;
        caret.column = target.1;
        caret.selection_active = false;
        caret.selection_mode = SELECTION_MODE_NONE;
    } else {
        let length = state.lines[current.line].chars().count();
        let caret = &mut state.carets[0];
        if extend && !caret.selection_active {
            caret.origin_line = caret.line;
            caret.origin_column = caret.column;
            caret.selection_active = true;
        }
        if delta < 0 {
            caret.column = caret.column.saturating_sub(1);
        } else {
            caret.column = (caret.column + 1).min(length);
        }
    }
    state.caret_dirty = true;
    flush(object);
    Ok(())
}

fn move_vertical(object: &mut Object, delta: i64, extend: bool) -> Result<(), String> {
    let state = state_mut(object)?;
    if extend {
        if let Some(caret) = state.carets.first_mut() {
            if !caret.selection_active {
                caret.origin_line = caret.line;
                caret.origin_column = caret.column;
                caret.selection_active = true;
            }
        }
    }
    move_caret_by_lines(state, delta, false);
    state.caret_dirty = true;
    flush(object);
    Ok(())
}

fn move_to_edge(object: &mut Object, end: bool, extend: bool) -> Result<(), String> {
    let state = state_mut(object)?;
    if extend {
        if let Some(caret) = state.carets.first_mut() {
            if !caret.selection_active {
                caret.origin_line = caret.line;
                caret.origin_column = caret.column;
                caret.selection_active = true;
            }
        }
    }
    let Some(line) = state.carets.first().map(|caret| caret.line) else {
        return Ok(());
    };
    let length = state.lines[line].chars().count();
    let caret = &mut state.carets[0];
    caret.column = if end { length } else { 0 };
    state.caret_dirty = true;
    flush(object);
    Ok(())
}

/* Complex edit grouping and small query helpers. */

pub(super) fn m_begin_complex(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.prepare();
    Ok(Variant::Nil)
}

pub(super) fn m_end_complex(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.finish();
    flush(object);
    Ok(Variant::Nil)
}

pub(super) fn m_get_line_ranges_from_carets(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let only_selections = arg_bool(args, 0, false);
    let merge_adjacent = arg_bool(args, 1, true);
    let state = state_of(object)?;
    let mut ranges: Vec<(i64, i64)> = Vec::new();
    for caret in &state.carets {
        if only_selections && !caret.selection_active {
            continue;
        }
        let Some((from, to)) = state.selected_range(caret) else {
            continue;
        };
        let mut last = to.0 as i64;
        if caret.selection_active && to.1 == 0 && last > from.0 as i64 {
            last -= 1;
        }
        ranges.push((from.0 as i64, last));
    }
    ranges.sort();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (from, to) in ranges {
        if let Some(last) = merged.last_mut() {
            if merge_adjacent && from <= last.1 + 1 {
                last.1 = last.1.max(to);
                continue;
            }
        }
        merged.push((from, to));
    }
    let out = Array::new();
    for (from, to) in merged {
        out.push_back(Variant::Vector2i(Vector2i::new(from as i32, to as i32)));
    }
    Ok(Variant::Array(out))
}

pub(super) fn m_is_caret_visible(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0, 0);
    let line = {
        let state = state_of(object)?;
        state.caret(index).map(|caret| caret.line as i64)
    };
    let Some(line) = line else {
        return Ok(Variant::Bool(false));
    };
    let first = m_get_first_visible_line(object, &[])?.as_int().max(0);
    let visible = m_get_visible_line_count(object, &[])?.as_int();
    Ok(Variant::Bool(line >= first && line < first + visible))
}

pub(super) fn m_get_scroll_pos_for_line(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let wrap = arg_int(args, 1, 0);
    let state = state_of(object)?;
    if line < 0 || line as usize >= state.lines.len() {
        return Ok(Variant::Float(0.0));
    }
    let visual = state.visual_lines(control_width(object));
    let mut count = 0;
    for (index, (source, _, _)) in visual.iter().enumerate() {
        if *source == line as usize {
            if count == wrap {
                return Ok(Variant::Float(
                    (index as f32 * gui_text::line_height()) as f64,
                ));
            }
            count += 1;
        }
    }
    Ok(Variant::Float(0.0))
}

pub(super) fn m_get_last_unhidden_line(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?.lines.len().saturating_sub(1) as i64,
    ))
}

pub(super) fn m_get_selection_line(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    m_get_selection_origin_line(object, args)
}

pub(super) fn m_get_selection_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    m_get_selection_origin_column(object, args)
}

pub(super) fn m_get_selection_at_line_column(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0);
    let column = arg_int(args, 1, 0);
    let include_edges = arg_bool(args, 2, true);
    let only_selections = arg_bool(args, 3, true);
    let state = state_of(object)?;
    for (index, caret) in state.carets.iter().enumerate() {
        if only_selections && !caret.selection_active {
            continue;
        }
        let Some((from, to)) = state.selected_range(caret) else {
            continue;
        };
        let point = (line.max(0) as usize, column.max(0) as usize);
        let after_from = if include_edges {
            point >= from
        } else {
            point > from
        };
        let before_to = if include_edges {
            point <= to
        } else {
            point < to
        };
        if after_from && before_to {
            return Ok(Variant::Int(index as i64));
        }
    }
    Ok(Variant::Int(-1))
}
