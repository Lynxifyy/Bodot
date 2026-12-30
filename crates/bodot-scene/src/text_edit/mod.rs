//! `TextEdit`, a multiline shaped text editor.
//!
//! Ported from `scene/gui/text_edit.cpp`. Bodot keeps the text as a `Vec` of
//! logical lines, each caret owns its selection origin, and every mutation is
//! recorded as a full-buffer snapshot. That trades some memory for undo that
//! cannot corrupt the buffer, which matters more than snapshot size at typical
//! editor lengths. Styling, gutters, minimap and syntax highlighting are editor
//! features that need the theme and render paths; they are intentionally absent
//! rather than silently returning empty values.
//!
//! The module is split into three files: this one owns the text model and edit
//! primitives, `ops` exposes the bound methods and input handling, and `class`
//! registers the ClassDB entry and its tests.

mod class;
mod ops;

pub use class::init_text_edit_class;

use bodot_core::object::Object;
use bodot_core::variant::Array;
use bodot_servers::text::line_break::{
    BreakFlags, BREAK_MANDATORY, BREAK_TRIM_END_EDGE_SPACES, BREAK_TRIM_START_EDGE_SPACES,
    BREAK_WORD_BOUND,
};

use crate::control::ControlState;
use crate::gui_text;

pub const CARET_TYPE_LINE: i64 = 0;
pub const CARET_TYPE_BLOCK: i64 = 1;

pub const SELECTION_MODE_NONE: i64 = 0;
pub const SELECTION_MODE_SHIFT: i64 = 1;
pub const SELECTION_MODE_POINTER: i64 = 2;
pub const SELECTION_MODE_WORD: i64 = 3;
pub const SELECTION_MODE_LINE: i64 = 4;

pub const LINE_WRAPPING_NONE: i64 = 0;
pub const LINE_WRAPPING_BOUNDARY: i64 = 1;

pub const GUTTER_TYPE_STRING: i64 = 0;
pub const GUTTER_TYPE_ICON: i64 = 1;
pub const GUTTER_TYPE_CUSTOM: i64 = 2;

pub const SEARCH_MATCH_CASE: i64 = 1;
pub const SEARCH_WHOLE_WORDS: i64 = 2;
pub const SEARCH_BACKWARDS: i64 = 4;

pub const MENU_CUT: i64 = 0;
pub const MENU_COPY: i64 = 1;
pub const MENU_PASTE: i64 = 2;
pub const MENU_CLEAR: i64 = 3;
pub const MENU_SELECT_ALL: i64 = 4;
pub const MENU_UNDO: i64 = 5;
pub const MENU_REDO: i64 = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caret {
    pub line: usize,
    pub column: usize,
    pub origin_line: usize,
    pub origin_column: usize,
    pub selection_active: bool,
    pub selection_mode: i64,
    pub last_wrap_index: i64,
}

impl Default for Caret {
    fn default() -> Self {
        Self {
            line: 0,
            column: 0,
            origin_line: 0,
            origin_column: 0,
            selection_active: false,
            selection_mode: SELECTION_MODE_NONE,
            last_wrap_index: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    lines: Vec<String>,
    carets: Vec<Caret>,
    version: i64,
}

#[derive(Clone, Debug)]
pub struct TextEditState {
    pub lines: Vec<String>,
    pub carets: Vec<Caret>,
    pub autowrap_mode: i64,
    pub wrap_mode: i64,
    pub backspace_deletes_composite: bool,
    pub caret_blink: bool,
    pub caret_blink_interval: f64,
    pub caret_draw_when_editable_disabled: bool,
    pub caret_mid_grapheme: bool,
    pub caret_move_on_right_click: bool,
    pub caret_multiple: bool,
    pub caret_type: i64,
    pub context_menu_enabled: bool,
    pub custom_word_separators: String,
    pub deselect_on_focus_loss: bool,
    pub drag_and_drop_selection: bool,
    pub draw_control_chars: bool,
    pub draw_spaces: bool,
    pub draw_tabs: bool,
    pub editable: bool,
    pub emoji_menu_enabled: bool,
    pub empty_selection_clipboard: bool,
    pub focus_mode: i64,
    pub highlight_all_occurrences: bool,
    pub highlight_current_line: bool,
    pub indent_wrapped_lines: bool,
    pub language: String,
    pub middle_mouse_paste: bool,
    pub minimap_draw: bool,
    pub minimap_width: i64,
    pub mouse_default_cursor_shape: i64,
    pub placeholder_text: String,
    pub scroll_fit_content_height: bool,
    pub scroll_fit_content_width: bool,
    pub scroll_horizontal: i64,
    pub scroll_past_end_of_file: bool,
    pub scroll_smooth: bool,
    pub scroll_v_scroll_speed: f64,
    pub scroll_vertical: f64,
    pub selecting_enabled: bool,
    pub selection_handle_enabled: bool,
    pub shortcut_keys_enabled: bool,
    pub structured_text_bidi_override: i64,
    pub structured_text_bidi_override_options: Array,
    pub syntax_highlighter: Option<u64>,
    pub tab_input_mode: bool,
    pub text_direction: i64,
    pub use_custom_word_separators: bool,
    pub use_default_word_separators: bool,
    pub virtual_keyboard_enabled: bool,
    pub virtual_keyboard_show_on_focus: bool,
    pub tab_size: i64,
    pub overtype: bool,
    pub clipboard: String,
    pub primary_clipboard: String,
    pub ime_text: String,
    pub search_text: String,
    pub search_flags: i64,
    pub version: i64,
    pub saved_version: i64,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    depth: u32,
    text_dirty: bool,
    caret_dirty: bool,
    edited_from: Option<i64>,
    edited_to: Option<i64>,
}

impl Default for TextEditState {
    fn default() -> Self {
        Self {
            lines: vec![String::new()],
            carets: vec![Caret::default()],
            autowrap_mode: 3,
            wrap_mode: LINE_WRAPPING_NONE,
            backspace_deletes_composite: false,
            caret_blink: false,
            caret_blink_interval: 0.65,
            caret_draw_when_editable_disabled: false,
            caret_mid_grapheme: false,
            caret_move_on_right_click: true,
            caret_multiple: true,
            caret_type: CARET_TYPE_LINE,
            context_menu_enabled: true,
            custom_word_separators: String::new(),
            deselect_on_focus_loss: true,
            drag_and_drop_selection: true,
            draw_control_chars: false,
            draw_spaces: false,
            draw_tabs: false,
            editable: true,
            emoji_menu_enabled: true,
            empty_selection_clipboard: true,
            focus_mode: 2,
            highlight_all_occurrences: false,
            highlight_current_line: false,
            indent_wrapped_lines: false,
            language: String::new(),
            middle_mouse_paste: true,
            minimap_draw: false,
            minimap_width: 80,
            mouse_default_cursor_shape: 1,
            placeholder_text: String::new(),
            scroll_fit_content_height: false,
            scroll_fit_content_width: false,
            scroll_horizontal: 0,
            scroll_past_end_of_file: false,
            scroll_smooth: false,
            scroll_v_scroll_speed: 80.0,
            scroll_vertical: 0.0,
            selecting_enabled: true,
            selection_handle_enabled: true,
            shortcut_keys_enabled: true,
            structured_text_bidi_override: 0,
            structured_text_bidi_override_options: Array::new(),
            syntax_highlighter: None,
            tab_input_mode: true,
            text_direction: 0,
            use_custom_word_separators: false,
            use_default_word_separators: true,
            virtual_keyboard_enabled: true,
            virtual_keyboard_show_on_focus: true,
            tab_size: 4,
            overtype: false,
            clipboard: String::new(),
            primary_clipboard: String::new(),
            ime_text: String::new(),
            search_text: String::new(),
            search_flags: 0,
            version: 0,
            saved_version: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            depth: 0,
            text_dirty: false,
            caret_dirty: false,
            edited_from: None,
            edited_to: None,
        }
    }
}

pub(crate) fn char_to_byte(text: &str, column: usize) -> usize {
    text.char_indices()
        .nth(column)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

pub(crate) fn text_slice(text: &str, start: usize, end: usize) -> &str {
    let start = char_to_byte(text, start);
    let end = char_to_byte(text, end);
    &text[start..end.max(start)]
}

fn compare(line_a: usize, col_a: usize, line_b: usize, col_b: usize) -> std::cmp::Ordering {
    (line_a, col_a).cmp(&(line_b, col_b))
}

impl TextEditState {
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// Replaces the whole buffer without recording undo. Editor document
    /// loaders use this so a freshly opened file does not start with an undo
    /// entry for its own initial contents.
    pub fn replace_text(&mut self, text: &str) {
        self.lines = text.split('\n').map(str::to_owned).collect();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.carets.clear();
        self.carets.push(Caret::default());
        self.clear_history();
        self.depth = 0;
        self.version = 0;
        self.saved_version = 0;
        self.text_dirty = false;
        self.caret_dirty = false;
        self.edited_from = None;
        self.edited_to = None;
    }

    /// Inserts `text` at a logical position and leaves the primary caret after
    /// the inserted text. Columns are Unicode code points, matching `TextEdit`.
    pub fn insert_text_at(&mut self, line: usize, column: usize, text: &str) -> (usize, usize) {
        let (line, column) = self.clamp_caret(line as i64, column as i64);
        self.prepare();
        let end = self.raw_insert(line, column, text);
        self.set_caret(end.0, end.1);
        self.finish();
        end
    }

    pub fn set_caret(&mut self, line: usize, column: usize) {
        let (line, column) = self.clamp_caret(line as i64, column as i64);
        if let Some(caret) = self.carets.first_mut() {
            caret.line = line;
            caret.column = column;
            caret.origin_line = line;
            caret.origin_column = column;
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
        self.caret_dirty = true;
    }

    pub fn caret_position(&self) -> (usize, usize) {
        self.carets
            .first()
            .map(|caret| (caret.line, caret.column))
            .unwrap_or((0, 0))
    }

    pub fn line_text(&self, line: usize) -> &str {
        self.lines.get(line).map(String::as_str).unwrap_or("")
    }

    pub(crate) fn clamp_caret(&self, line: i64, column: i64) -> (usize, usize) {
        let line = line.clamp(0, self.lines.len().saturating_sub(1) as i64) as usize;
        let length = self.lines[line].chars().count() as i64;
        (line, column.clamp(0, length) as usize)
    }

    pub(crate) fn caret(&self, index: i64) -> Option<&Caret> {
        if index < 0 {
            return self.carets.first();
        }
        self.carets.get(index as usize)
    }

    pub(crate) fn selected_range(&self, caret: &Caret) -> Option<((usize, usize), (usize, usize))> {
        if !caret.selection_active {
            return None;
        }
        let ordered = compare(
            caret.origin_line,
            caret.origin_column,
            caret.line,
            caret.column,
        );
        if ordered == std::cmp::Ordering::Greater {
            Some((
                (caret.line, caret.column),
                (caret.origin_line, caret.origin_column),
            ))
        } else {
            Some((
                (caret.origin_line, caret.origin_column),
                (caret.line, caret.column),
            ))
        }
    }

    pub(crate) fn prepare(&mut self) {
        if self.depth == 0 {
            let snapshot = self.snapshot();
            self.undo.push(snapshot);
            if self.undo.len() > 256 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.depth += 1;
    }

    pub(crate) fn finish(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            lines: self.lines.clone(),
            carets: self.carets.clone(),
            version: self.version,
        }
    }

    pub(crate) fn restore(&mut self, snapshot: Snapshot) {
        self.lines = snapshot.lines;
        self.carets = snapshot.carets;
        self.version = snapshot.version;
        self.text_dirty = true;
        self.caret_dirty = true;
        self.edited_from = Some(0);
        self.edited_to = Some(self.lines.len().saturating_sub(1) as i64);
    }

    pub(crate) fn current_snapshot(&self) -> Snapshot {
        self.snapshot()
    }

    pub(crate) fn push_redo(&mut self, snapshot: Snapshot) {
        self.redo.push(snapshot);
    }

    pub(crate) fn push_undo(&mut self, snapshot: Snapshot) {
        self.undo.push(snapshot);
    }

    pub(crate) fn pop_undo(&mut self) -> Option<Snapshot> {
        self.undo.pop()
    }

    pub(crate) fn pop_redo(&mut self) -> Option<Snapshot> {
        self.redo.pop()
    }

    pub(crate) fn clear_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub(crate) fn has_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub(crate) fn has_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn mark_edit(&mut self, from_line: usize, to_line: usize) {
        self.text_dirty = true;
        self.version += 1;
        let from = from_line as i64;
        let to = to_line as i64;
        self.edited_from = Some(self.edited_from.map_or(from, |old| old.min(from)));
        self.edited_to = Some(self.edited_to.map_or(to, |old| old.max(to)));
    }

    pub(crate) fn raw_insert(&mut self, line: usize, column: usize, text: &str) -> (usize, usize) {
        let text = text.replace('\r', "");
        let byte = char_to_byte(&self.lines[line], column);
        let tail = self.lines[line].split_off(byte);
        let mut parts = text.split('\n');
        let first = parts.next().unwrap_or("");
        self.lines[line].push_str(first);
        let mut end_line = line;
        for part in parts {
            end_line += 1;
            self.lines.insert(end_line, part.to_owned());
        }
        let end_column = self.lines[end_line].chars().count();
        self.lines[end_line].push_str(&tail);
        self.mark_edit(line, end_line);
        (end_line, end_column)
    }

    pub(crate) fn raw_remove(
        &mut self,
        from_line: usize,
        from_column: usize,
        to_line: usize,
        to_column: usize,
    ) -> String {
        if (from_line, from_column) >= (to_line, to_column) {
            return String::new();
        }
        if from_line == to_line {
            let start = char_to_byte(&self.lines[from_line], from_column);
            let end = char_to_byte(&self.lines[from_line], to_column);
            let removed = self.lines[from_line][start..end].to_owned();
            self.lines[from_line].replace_range(start..end, "");
            self.mark_edit(from_line, from_line);
            return removed;
        }
        let start = char_to_byte(&self.lines[from_line], from_column);
        let end = char_to_byte(&self.lines[to_line], to_column);
        let mut removed = self.lines[from_line][start..].to_owned();
        removed.push('\n');
        for line in &self.lines[from_line + 1..to_line] {
            removed.push_str(line);
            removed.push('\n');
        }
        removed.push_str(&self.lines[to_line][..end]);
        let head = self.lines[from_line][..start].to_owned();
        let tail = self.lines[to_line][end..].to_owned();
        self.lines[from_line] = head + &tail;
        self.lines.drain(from_line + 1..=to_line);
        self.mark_edit(from_line, to_line);
        removed
    }

    pub(crate) fn adjust_positions_after(
        &mut self,
        from: (usize, usize),
        to: (usize, usize),
        skip: Option<usize>,
    ) {
        let lengths: Vec<usize> = self.lines.iter().map(|text| text.chars().count()).collect();
        for (index, caret) in self.carets.iter_mut().enumerate() {
            if Some(index) == skip {
                continue;
            }
            let (line, column) = map_position(caret.line, caret.column, from, to);
            let (origin_line, origin_column) =
                map_position(caret.origin_line, caret.origin_column, from, to);
            caret.line = line;
            caret.column = column;
            caret.origin_line = origin_line;
            caret.origin_column = origin_column;
            caret.column = caret.column.min(lengths.get(line).copied().unwrap_or(0));
            caret.origin_column = caret
                .origin_column
                .min(lengths.get(origin_line).copied().unwrap_or(0));
        }
    }

    pub(crate) fn delete_selection_at(&mut self, index: usize) -> bool {
        let Some(caret) = self.carets.get(index).cloned() else {
            return false;
        };
        let Some((from, to)) = self.selected_range(&caret) else {
            return false;
        };
        self.raw_remove(from.0, from.1, to.0, to.1);
        self.adjust_positions_after(from, to, Some(index));
        if let Some(caret) = self.carets.get_mut(index) {
            caret.line = from.0;
            caret.column = from.1;
            caret.origin_line = from.0;
            caret.origin_column = from.1;
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
        self.caret_dirty = true;
        true
    }

    pub(crate) fn insert_at_index(&mut self, text: &str, index: usize) {
        let Some(caret) = self.carets.get(index).cloned() else {
            return;
        };
        let (from, to) = self
            .selected_range(&caret)
            .unwrap_or(((caret.line, caret.column), (caret.line, caret.column)));
        self.raw_remove(from.0, from.1, to.0, to.1);
        self.adjust_positions_after(from, to, Some(index));
        let (line, column) = (from.0, from.1);
        let (end_line, end_column) = self.raw_insert(line, column, text);
        self.adjust_positions_after((line, column), (end_line, end_column), Some(index));
        if let Some(caret) = self.carets.get_mut(index) {
            caret.line = end_line;
            caret.column = end_column;
            caret.origin_line = end_line;
            caret.origin_column = end_column;
            caret.selection_active = false;
            caret.selection_mode = SELECTION_MODE_NONE;
        }
        self.caret_dirty = true;
    }

    pub(crate) fn reverse_caret_order(&self, index: i64) -> Vec<usize> {
        let mut order: Vec<usize> = if index < 0 {
            (0..self.carets.len()).collect()
        } else if (index as usize) < self.carets.len() {
            vec![index as usize]
        } else {
            Vec::new()
        };
        order.sort_by(|a, b| {
            let a = &self.carets[*a];
            let b = &self.carets[*b];
            compare(b.line, b.column, a.line, a.column)
        });
        order
    }

    pub(crate) fn merge_carets(&mut self) {
        let mut seen = Vec::new();
        let mut kept = Vec::new();
        for caret in &self.carets {
            if !seen.contains(&(caret.line, caret.column)) {
                seen.push((caret.line, caret.column));
                kept.push(caret.clone());
            }
        }
        if !kept.is_empty() {
            self.carets = kept;
        }
        self.caret_dirty = true;
    }

    pub(crate) fn visual_lines(&self, width: f32) -> Vec<(usize, usize, usize)> {
        let mut out = Vec::new();
        let flags = BreakFlags(
            BREAK_MANDATORY
                | BREAK_WORD_BOUND
                | (BREAK_TRIM_START_EDGE_SPACES | BREAK_TRIM_END_EDGE_SPACES),
        );
        for (index, line) in self.lines.iter().enumerate() {
            if self.wrap_mode == LINE_WRAPPING_NONE || line.is_empty() {
                out.push((index, 0, line.chars().count()));
                continue;
            }
            let ranges = gui_text::wrap_ranges(line, width, flags);
            if ranges.is_empty() {
                out.push((index, 0, 0));
            } else {
                for (start, end) in ranges {
                    out.push((index, start, end));
                }
            }
        }
        if out.is_empty() {
            out.push((0, 0, 0));
        }
        out
    }

    pub(crate) fn visual_index_of(
        &self,
        visual: &[(usize, usize, usize)],
        line: usize,
        column: usize,
    ) -> usize {
        for (index, (source, start, end)) in visual.iter().enumerate() {
            if *source == line && column >= *start && column <= *end {
                return index;
            }
        }
        visual
            .iter()
            .rposition(|(source, _, _)| *source <= line)
            .unwrap_or(0)
    }

    pub(crate) fn x_at_column(&self, line: usize, column: usize) -> f32 {
        let text = self.lines.get(line).map(String::as_str).unwrap_or("");
        gui_text::text_width(text_slice(text, 0, column))
    }

    pub(crate) fn column_at_x(&self, line: usize, x: f32) -> usize {
        let text = self.lines.get(line).map(String::as_str).unwrap_or("");
        let metrics = gui_text::measure(text);
        let mut width = 0.0f64;
        for (index, advance) in metrics.character_widths.iter().enumerate() {
            if width + advance * 0.5 > f64::from(x) {
                return index;
            }
            width += advance;
        }
        text.chars().count()
    }
}

fn map_position(
    line: usize,
    column: usize,
    from: (usize, usize),
    to: (usize, usize),
) -> (usize, usize) {
    let point = (line, column);
    if point < from {
        return point;
    }
    if point < to {
        return from;
    }
    if line == to.0 {
        (from.0, from.1 + column.saturating_sub(to.1))
    } else {
        (from.0 + line.saturating_sub(to.0), column)
    }
}

pub(crate) fn control_width(object: &Object) -> f32 {
    object
        .state::<ControlState>()
        .map(|state| state.size_cache.x)
        .unwrap_or(0.0)
}

pub(crate) fn control_height(object: &Object) -> f32 {
    object
        .state::<ControlState>()
        .map(|state| state.size_cache.y)
        .unwrap_or(0.0)
}

pub(crate) fn state_of(object: &Object) -> Result<&TextEditState, String> {
    object
        .state::<TextEditState>()
        .ok_or_else(|| "TextEdit is missing its state".to_owned())
}

pub(crate) fn state_mut(object: &mut Object) -> Result<&mut TextEditState, String> {
    object
        .state_mut::<TextEditState>()
        .ok_or_else(|| "TextEdit is missing its state".to_owned())
}
