//! `Label`, plain shaped text with paragraph and autowrap layout.
//!
//! Ported from `scene/gui/label.cpp`. The text is split into paragraphs by
//! `paragraph_separator`, each paragraph is shaped once with the shared GUI font
//! and wrapped through `bodot_servers::text::line_break` (UAX #14). Cache fields
//! from upstream are omitted: layout is recomputed from the current control size,
//! which keeps the state small and cannot go stale.

use std::sync::OnceLock;

use bodot_core::math::{Rect2, Vector2};
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, Object, PropertyDef,
    PropertyInfo,
};
use bodot_core::string::GString;
use bodot_core::variant::{Array, PackedFloat32Array, Variant, VariantType};
use bodot_servers::text::line_break::{
    BreakFlags, BREAK_ADAPTIVE, BREAK_MANDATORY, BREAK_TRIM_END_EDGE_SPACES,
    BREAK_TRIM_START_EDGE_SPACES, BREAK_WORD_BOUND,
};

use crate::control::ControlState;
use crate::gui_text;

pub const AUTOWRAP_OFF: i64 = 0;
pub const AUTOWRAP_ARBITRARY: i64 = 1;
pub const AUTOWRAP_WORD: i64 = 2;
pub const AUTOWRAP_WORD_SMART: i64 = 3;

#[derive(Clone, Debug)]
struct Line {
    paragraph: usize,
    start: usize,
    end: usize,
}

#[derive(Clone, Debug)]
pub struct LabelState {
    pub text: String,
    pub horizontal_alignment: i64,
    pub vertical_alignment: i64,
    pub autowrap_mode: i64,
    pub autowrap_trim_flags: i64,
    pub justification_flags: i64,
    pub clip_text: bool,
    pub ellipsis_char: String,
    pub overrun_behavior: i64,
    pub uppercase: bool,
    pub language: String,
    pub paragraph_separator: String,
    pub text_direction: i64,
    pub structured_text_bidi_override: i64,
    pub structured_text_bidi_override_options: Array,
    pub visible_characters: i64,
    pub visible_ratio: f64,
    pub visible_characters_behavior: i64,
    pub lines_skipped: i64,
    pub max_lines_visible: i64,
    pub tab_stops: PackedFloat32Array,
    pub resize_font_to_fit: bool,
    pub minimum_font_size: i64,
    pub maximum_font_size: i64,
    pub label_settings: Option<u64>,
    pub mouse_filter: i64,
    pub size_flags_vertical: i64,
}

impl Default for LabelState {
    fn default() -> Self {
        Self {
            text: String::new(),
            horizontal_alignment: 0,
            vertical_alignment: 0,
            autowrap_mode: AUTOWRAP_OFF,
            autowrap_trim_flags: i64::from(
                BREAK_TRIM_START_EDGE_SPACES | BREAK_TRIM_END_EDGE_SPACES,
            ),
            justification_flags: 163,
            clip_text: false,
            ellipsis_char: "…".to_owned(),
            overrun_behavior: 0,
            uppercase: false,
            language: String::new(),
            paragraph_separator: "\\n".to_owned(),
            text_direction: 0,
            structured_text_bidi_override: 0,
            structured_text_bidi_override_options: Array::new(),
            visible_characters: -1,
            visible_ratio: 1.0,
            visible_characters_behavior: 0,
            lines_skipped: 0,
            max_lines_visible: -1,
            tab_stops: PackedFloat32Array::new(),
            resize_font_to_fit: false,
            minimum_font_size: 10,
            maximum_font_size: 60,
            label_settings: None,
            mouse_filter: 2,
            size_flags_vertical: 4,
        }
    }
}

impl LabelState {
    pub fn display_text(&self) -> String {
        if self.uppercase {
            self.text.to_uppercase()
        } else {
            self.text.clone()
        }
    }

    fn paragraphs(&self) -> Vec<String> {
        let separator = unescape_separator(&self.paragraph_separator);
        if separator.is_empty() {
            return vec![self.display_text()];
        }
        self.display_text()
            .split(&separator)
            .map(str::to_owned)
            .collect()
    }

    fn break_flags(&self) -> BreakFlags {
        let mut flags = BREAK_MANDATORY;
        match self.autowrap_mode {
            AUTOWRAP_ARBITRARY => flags |= BREAK_ADAPTIVE,
            AUTOWRAP_WORD => flags |= BREAK_WORD_BOUND,
            AUTOWRAP_WORD_SMART => flags |= BREAK_WORD_BOUND | BREAK_ADAPTIVE,
            _ => {}
        }
        flags |= self.autowrap_trim_flags as u32;
        BreakFlags(flags)
    }

    fn lines_with_width(&self, width: f32) -> Vec<Line> {
        let mut lines = Vec::new();
        let flags = self.break_flags();
        for (paragraph, text) in self.paragraphs().iter().enumerate() {
            if self.autowrap_mode == AUTOWRAP_OFF || text.is_empty() {
                lines.push(Line {
                    paragraph,
                    start: 0,
                    end: text.chars().count(),
                });
                continue;
            }
            let ranges = gui_text::wrap_ranges(text, width, flags);
            if ranges.is_empty() {
                lines.push(Line {
                    paragraph,
                    start: 0,
                    end: 0,
                });
            } else {
                for (start, end) in ranges {
                    lines.push(Line {
                        paragraph,
                        start,
                        end,
                    });
                }
            }
        }
        if lines.is_empty() {
            lines.push(Line {
                paragraph: 0,
                start: 0,
                end: 0,
            });
        }
        lines
    }
}

fn unescape_separator(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn line_source<'a>(paragraphs: &'a [String], line: &Line) -> &'a str {
    paragraphs
        .get(line.paragraph)
        .map(|text| slice_chars(text, line.start, line.end))
        .unwrap_or("")
}

fn slice_chars(text: &str, start: usize, end: usize) -> &str {
    let start = char_to_byte(text, start);
    let end = char_to_byte(text, end);
    &text[start..end.max(start)]
}

fn char_to_byte(text: &str, column: usize) -> usize {
    text.char_indices()
        .nth(column)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn control_width(object: &Object) -> f32 {
    object
        .state::<ControlState>()
        .map(|state| state.size_cache.x)
        .unwrap_or(0.0)
}

fn control_height(object: &Object) -> f32 {
    object
        .state::<ControlState>()
        .map(|state| state.size_cache.y)
        .unwrap_or(0.0)
}

fn layout(object: &Object) -> Vec<Line> {
    state_of(object)
        .map(|state| state.lines_with_width(control_width(object)))
        .unwrap_or_default()
}

pub fn init_label_class() {
    crate::control::init_control_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("Label") {
            return;
        }
        let builder = ClassInfo::new("Label", Some("Control"))
            .constructor(|| Box::new(LabelState::default()))
            .property(prop(
                "autowrap_mode",
                VariantType::Int,
                g_autowrap_mode,
                s_autowrap_mode,
                Variant::Int(0),
            ))
            .property(prop(
                "autowrap_trim_flags",
                VariantType::Int,
                g_autowrap_trim,
                s_autowrap_trim,
                Variant::Int(192),
            ))
            .property(prop(
                "clip_text",
                VariantType::Bool,
                g_clip_text,
                s_clip_text,
                Variant::Bool(false),
            ))
            .property(prop(
                "ellipsis_char",
                VariantType::String,
                g_ellipsis,
                s_ellipsis,
                Variant::String(GString::from_utf8("…")),
            ))
            .property(prop(
                "horizontal_alignment",
                VariantType::Int,
                g_h_align,
                s_h_align,
                Variant::Int(0),
            ))
            .property(prop(
                "justification_flags",
                VariantType::Int,
                g_justification,
                s_justification,
                Variant::Int(163),
            ))
            .property(prop(
                "label_settings",
                VariantType::Object,
                g_label_settings,
                s_label_settings,
                Variant::Nil,
            ))
            .property(prop(
                "language",
                VariantType::String,
                g_language,
                s_language,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "lines_skipped",
                VariantType::Int,
                g_lines_skipped,
                s_lines_skipped,
                Variant::Int(0),
            ))
            .property(prop(
                "max_lines_visible",
                VariantType::Int,
                g_max_lines,
                s_max_lines,
                Variant::Int(-1),
            ))
            .property(prop(
                "maximum_font_size",
                VariantType::Int,
                g_max_font,
                s_max_font,
                Variant::Int(60),
            ))
            .property(prop(
                "minimum_font_size",
                VariantType::Int,
                g_min_font,
                s_min_font,
                Variant::Int(10),
            ))
            .property(prop(
                "mouse_filter",
                VariantType::Int,
                g_mouse_filter,
                s_mouse_filter,
                Variant::Int(2),
            ))
            .property(prop(
                "paragraph_separator",
                VariantType::String,
                g_paragraph_separator,
                s_paragraph_separator,
                Variant::String(GString::from_utf8("\\n")),
            ))
            .property(prop(
                "resize_font_to_fit",
                VariantType::Bool,
                g_resize_font,
                s_resize_font,
                Variant::Bool(false),
            ))
            .property(prop(
                "size_flags_vertical",
                VariantType::Int,
                g_v_size_flags,
                s_v_size_flags,
                Variant::Int(4),
            ))
            .property(prop(
                "structured_text_bidi_override",
                VariantType::Int,
                g_bidi_override,
                s_bidi_override,
                Variant::Int(0),
            ))
            .property(prop(
                "structured_text_bidi_override_options",
                VariantType::Array,
                g_bidi_options,
                s_bidi_options,
                Variant::Array(Array::new()),
            ))
            .property(prop(
                "tab_stops",
                VariantType::PackedFloat32Array,
                g_tab_stops,
                s_tab_stops,
                Variant::PackedFloat32Array(PackedFloat32Array::new()),
            ))
            .property(prop(
                "text",
                VariantType::String,
                g_text,
                s_text,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "text_direction",
                VariantType::Int,
                g_text_direction,
                s_text_direction,
                Variant::Int(0),
            ))
            .property(prop(
                "text_overrun_behavior",
                VariantType::Int,
                g_overrun,
                s_overrun,
                Variant::Int(0),
            ))
            .property(prop(
                "uppercase",
                VariantType::Bool,
                g_uppercase,
                s_uppercase,
                Variant::Bool(false),
            ))
            .property(prop(
                "vertical_alignment",
                VariantType::Int,
                g_v_align,
                s_v_align,
                Variant::Int(0),
            ))
            .property(prop(
                "visible_characters",
                VariantType::Int,
                g_visible_chars,
                s_visible_chars,
                Variant::Int(-1),
            ))
            .property(prop(
                "visible_characters_behavior",
                VariantType::Int,
                g_visible_behavior,
                s_visible_behavior,
                Variant::Int(0),
            ))
            .property(prop(
                "visible_ratio",
                VariantType::Float,
                g_visible_ratio,
                s_visible_ratio,
                Variant::Float(1.0),
            ))
            .method(method_with_defaults(
                "get_line_height",
                &[("line", VariantType::Int)],
                &[Variant::Int(-1)],
                VariantType::Int,
                m_line_height,
            ))
            .method(method(
                "get_line_count",
                &[],
                VariantType::Int,
                m_line_count,
            ))
            .method(method(
                "get_visible_line_count",
                &[],
                VariantType::Int,
                m_visible_line_count,
            ))
            .method(method(
                "get_total_character_count",
                &[],
                VariantType::Int,
                m_total_characters,
            ))
            .method(method(
                "get_rendered_font_size",
                &[],
                VariantType::Int,
                m_rendered_font_size,
            ))
            .method(method(
                "get_character_bounds",
                &[("pos", VariantType::Int)],
                VariantType::Rect2,
                m_character_bounds,
            ))
            .method(method(
                "get_minimum_size",
                &[],
                VariantType::Vector2,
                m_minimum_size,
            ));
        register_class(builder).expect("Label registration");
    });
}

fn m_line_height(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let requested = args.first().map(Variant::as_int).unwrap_or(-1);
    let state = state_of(object)?;
    let paragraphs = state.paragraphs();
    let lines = layout(object);
    let height = if requested >= 0 {
        lines
            .get(requested as usize)
            .map(|line| gui_text::measure(line_source(&paragraphs, line)).height())
            .unwrap_or(0.0)
    } else {
        lines
            .iter()
            .map(|line| gui_text::measure(line_source(&paragraphs, line)).height())
            .fold(gui_text::line_height() as f64, f64::max)
    };
    Ok(Variant::Int(height.ceil() as i64))
}

fn m_line_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(layout(object).len() as i64))
}

fn m_visible_line_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    let lines = layout(object);
    let skipped = state.lines_skipped.max(0) as usize;
    let available = lines.len().saturating_sub(skipped);
    let max = if state.max_lines_visible < 0 {
        available
    } else {
        available.min(state.max_lines_visible as usize)
    };
    let height = control_height(object);
    if height <= 0.0 {
        return Ok(Variant::Int(max as i64));
    }
    let per_line = gui_text::line_height().max(1.0);
    Ok(Variant::Int(
        max.min((height / per_line).floor() as usize) as i64
    ))
}

fn m_total_characters(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?.display_text().chars().count() as i64,
    ))
}

fn m_rendered_font_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    if state.resize_font_to_fit {
        let min = state.minimum_font_size.max(1);
        let max = state.maximum_font_size.max(min);
        return Ok(Variant::Int(max.clamp(min, max)));
    }
    Ok(Variant::Int(gui_text::FONT_SIZE))
}

fn m_character_bounds(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = args.first().map(Variant::as_int).unwrap_or(-1);
    if position < 0 {
        return Ok(Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::ZERO)));
    }
    let state = state_of(object)?;
    let paragraphs = state.paragraphs();
    let lines = layout(object);
    let position = position as usize;
    let line_height = gui_text::line_height();
    let width = control_width(object);
    for (index, line) in lines.iter().enumerate() {
        if position < line.start || position >= line.end {
            continue;
        }
        let source = line_source(&paragraphs, line);
        let prefix: String = source.chars().take(position - line.start).collect();
        let character: String = source
            .chars()
            .nth(position - line.start)
            .map(String::from)
            .unwrap_or_default();
        let prefix_width = gui_text::text_width(&prefix);
        let character_width = gui_text::text_width(&character);
        let line_width = gui_text::text_width(source);
        let offset = match state.horizontal_alignment {
            1 => ((width - line_width) * 0.5).max(0.0),
            2 => (width - line_width).max(0.0),
            _ => 0.0,
        };
        return Ok(Variant::Rect2(Rect2::new(
            Vector2::new(offset + prefix_width, index as f32 * line_height),
            Vector2::new(character_width, line_height),
        )));
    }
    Ok(Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::ZERO)))
}

fn m_minimum_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_of(object)?;
    let paragraphs = state.paragraphs();
    let width = paragraphs
        .iter()
        .map(|text| gui_text::text_width(text))
        .fold(0.0f32, f32::max);
    let height = if state.autowrap_mode == AUTOWRAP_OFF {
        paragraphs
            .iter()
            .map(|text| gui_text::measure(text).height() as f32)
            .sum::<f32>()
            .max(gui_text::line_height())
    } else {
        1.0
    };
    Ok(Variant::Vector2(Vector2::new(width, height)))
}

fn prop(
    name: &str,
    kind: VariantType,
    getter: fn(&Object) -> Variant,
    setter: fn(&mut Object, Variant),
    default: Variant,
) -> PropertyDef {
    PropertyDef {
        info: PropertyInfo::new(name, kind),
        getter: Some(getter),
        setter: Some(setter),
        default: Some(default),
    }
}

fn state_of(object: &Object) -> Result<&LabelState, String> {
    object
        .state::<LabelState>()
        .ok_or_else(|| "Label is missing its state".to_owned())
}

fn state_mut(object: &mut Object) -> Result<&mut LabelState, String> {
    object
        .state_mut::<LabelState>()
        .ok_or_else(|| "Label is missing its state".to_owned())
}

macro_rules! scalar_accessors {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            state_of(object)
                .map(|state| Variant::Int(state.$field))
                .unwrap_or(Variant::Nil)
        }
        fn $set(object: &mut Object, value: Variant) {
            if let Ok(state) = state_mut(object) {
                state.$field = value.as_int();
            }
        }
    };
}

macro_rules! bool_accessors {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            state_of(object)
                .map(|state| Variant::Bool(state.$field))
                .unwrap_or(Variant::Nil)
        }
        fn $set(object: &mut Object, value: Variant) {
            if let Ok(state) = state_mut(object) {
                state.$field = value.as_bool();
            }
        }
    };
}

bool_accessors!(g_resize_font, s_resize_font, resize_font_to_fit);
bool_accessors!(g_clip_text, s_clip_text, clip_text);
bool_accessors!(g_uppercase, s_uppercase, uppercase);
scalar_accessors!(g_autowrap_mode, s_autowrap_mode, autowrap_mode);
scalar_accessors!(g_autowrap_trim, s_autowrap_trim, autowrap_trim_flags);
scalar_accessors!(g_h_align, s_h_align, horizontal_alignment);
scalar_accessors!(g_v_align, s_v_align, vertical_alignment);
scalar_accessors!(g_justification, s_justification, justification_flags);
scalar_accessors!(g_lines_skipped, s_lines_skipped, lines_skipped);
scalar_accessors!(g_max_lines, s_max_lines, max_lines_visible);
scalar_accessors!(g_min_font, s_min_font, minimum_font_size);
scalar_accessors!(g_max_font, s_max_font, maximum_font_size);
scalar_accessors!(g_mouse_filter, s_mouse_filter, mouse_filter);
scalar_accessors!(g_v_size_flags, s_v_size_flags, size_flags_vertical);
scalar_accessors!(g_text_direction, s_text_direction, text_direction);
scalar_accessors!(g_overrun, s_overrun, overrun_behavior);
scalar_accessors!(
    g_visible_behavior,
    s_visible_behavior,
    visible_characters_behavior
);
scalar_accessors!(
    g_bidi_override,
    s_bidi_override,
    structured_text_bidi_override
);

fn g_text(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(&state.text)))
        .unwrap_or(Variant::Nil)
}
fn s_text(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.text = value.to_string();
    }
}

fn g_language(object: &Object) -> Variant {
    string_property(object, |state| &state.language)
}
fn s_language(object: &mut Object, value: Variant) {
    set_string_property(object, |state| &mut state.language, value);
}

fn g_paragraph_separator(object: &Object) -> Variant {
    string_property(object, |state| &state.paragraph_separator)
}
fn s_paragraph_separator(object: &mut Object, value: Variant) {
    set_string_property(object, |state| &mut state.paragraph_separator, value);
}

fn g_ellipsis(object: &Object) -> Variant {
    string_property(object, |state| &state.ellipsis_char)
}
fn s_ellipsis(object: &mut Object, value: Variant) {
    set_string_property(object, |state| &mut state.ellipsis_char, value);
}

fn string_property(object: &Object, field: impl Fn(&LabelState) -> &String) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(field(state))))
        .unwrap_or(Variant::Nil)
}

fn set_string_property(
    object: &mut Object,
    field: impl Fn(&mut LabelState) -> &mut String,
    value: Variant,
) {
    if let Ok(state) = state_mut(object) {
        *field(state) = value.to_string();
    }
}

fn g_label_settings(object: &Object) -> Variant {
    state_of(object)
        .map(|state| {
            state
                .label_settings
                .map(Variant::Object)
                .unwrap_or(Variant::Nil)
        })
        .unwrap_or(Variant::Nil)
}
fn s_label_settings(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.label_settings = match value {
            Variant::Object(id) => Some(id),
            _ => None,
        };
    }
}

fn g_bidi_options(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Array(state.structured_text_bidi_override_options.clone()))
        .unwrap_or(Variant::Nil)
}
fn s_bidi_options(object: &mut Object, value: Variant) {
    if let (Ok(state), Variant::Array(value)) = (state_mut(object), value) {
        state.structured_text_bidi_override_options = value;
    }
}

fn g_tab_stops(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::PackedFloat32Array(state.tab_stops.clone()))
        .unwrap_or(Variant::Nil)
}
fn s_tab_stops(object: &mut Object, value: Variant) {
    if let (Ok(state), Variant::PackedFloat32Array(value)) = (state_mut(object), value) {
        state.tab_stops = value;
    }
}

fn g_visible_chars(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.visible_characters))
        .unwrap_or(Variant::Nil)
}
fn s_visible_chars(object: &mut Object, value: Variant) {
    let Ok(state) = state_mut(object) else {
        return;
    };
    let amount = value.as_int();
    state.visible_characters = amount;
    let total = state.display_text().chars().count();
    state.visible_ratio = if amount < 0 || total == 0 {
        1.0
    } else {
        (amount as f64 / total as f64).min(1.0)
    };
}

fn g_visible_ratio(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Float(state.visible_ratio))
        .unwrap_or(Variant::Nil)
}
fn s_visible_ratio(object: &mut Object, value: Variant) {
    let Ok(state) = state_mut(object) else {
        return;
    };
    let ratio = value.as_float();
    let total = state.display_text().chars().count() as f64;
    if ratio >= 1.0 {
        state.visible_ratio = 1.0;
        state.visible_characters = -1;
    } else if ratio < 0.0 {
        state.visible_ratio = 0.0;
        state.visible_characters = 0;
    } else {
        state.visible_ratio = ratio;
        state.visible_characters = (total * ratio) as i64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn new_label() -> Arc<Mutex<Object>> {
        crate::init_bag_classes();
        Object::new("Label").expect("Label is registered")
    }

    fn set(label: &Arc<Mutex<Object>>, name: &str, value: Variant) {
        label.lock().unwrap().set(name, value);
    }

    fn call(label: &Arc<Mutex<Object>>, name: &str, args: &[Variant]) -> Variant {
        label.lock().unwrap().call(name, args).unwrap()
    }

    #[test]
    fn explicit_newlines_and_trailing_empties_count_as_lines() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(
            &label,
            "text",
            Variant::String(GString::from_utf8("one\ntwo\nthree")),
        );
        assert_eq!(call(&label, "get_line_count", &[]), Variant::Int(3));
        set(
            &label,
            "text",
            Variant::String(GString::from_utf8("one\ntwo\n")),
        );
        assert_eq!(call(&label, "get_line_count", &[]), Variant::Int(3));
    }

    #[test]
    fn word_wrap_adds_lines_and_respects_the_width() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(
            &label,
            "text",
            Variant::String(GString::from_utf8(
                "the quick brown fox jumps over the lazy dog again and again",
            )),
        );
        label
            .lock()
            .unwrap()
            .call("set_size", &[Variant::Vector2(Vector2::new(120.0, 200.0))])
            .unwrap();
        set(&label, "autowrap_mode", Variant::Int(AUTOWRAP_WORD));
        let count = match call(&label, "get_line_count", &[]) {
            Variant::Int(value) => value,
            other => panic!("expected Int, got {other:?}"),
        };
        assert!(count > 1, "wrapped text should use more than one line");
        let object = label.lock().unwrap();
        let state = state_of(&object).unwrap();
        let paragraphs = state.paragraphs();
        for line in layout(&object) {
            let source = line_source(&paragraphs, &line);
            let width = gui_text::text_width(source);
            assert!(width <= 121.0, "line {source:?} is {width}px wide");
        }
    }

    #[test]
    fn visible_characters_and_ratio_stay_in_sync() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(
            &label,
            "text",
            Variant::String(GString::from_utf8("abcdefghij")),
        );
        set(&label, "visible_characters", Variant::Int(4));
        assert_eq!(
            call(&label, "get_total_character_count", &[]),
            Variant::Int(10)
        );
        assert_eq!(
            label.lock().unwrap().get("visible_ratio"),
            Variant::Float(0.4)
        );
        set(&label, "visible_ratio", Variant::Float(0.5));
        assert_eq!(
            label.lock().unwrap().get("visible_characters"),
            Variant::Int(5)
        );
    }

    #[test]
    fn character_bounds_are_shaped_and_aligned() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(&label, "text", Variant::String(GString::from_utf8("Bodot")));
        label
            .lock()
            .unwrap()
            .call("set_size", &[Variant::Vector2(Vector2::new(200.0, 40.0))])
            .unwrap();
        let first = match call(&label, "get_character_bounds", &[Variant::Int(0)]) {
            Variant::Rect2(rect) => rect,
            other => panic!("expected Rect2, got {other:?}"),
        };
        let second = match call(&label, "get_character_bounds", &[Variant::Int(1)]) {
            Variant::Rect2(rect) => rect,
            other => panic!("expected Rect2, got {other:?}"),
        };
        assert!(first.size.x > 0.0);
        assert!(second.position.x > first.position.x);
        set(&label, "horizontal_alignment", Variant::Int(1));
        let centered = match call(&label, "get_character_bounds", &[Variant::Int(0)]) {
            Variant::Rect2(rect) => rect,
            other => panic!("expected Rect2, got {other:?}"),
        };
        assert!(centered.position.x > first.position.x);
    }

    #[test]
    fn uppercase_changes_display_but_not_the_stored_text() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(&label, "text", Variant::String(GString::from_utf8("Bodot")));
        set(&label, "uppercase", Variant::Bool(true));
        assert_eq!(
            label.lock().unwrap().get("text"),
            Variant::String(GString::from_utf8("Bodot"))
        );
        let object = label.lock().unwrap();
        let state = state_of(&object).unwrap();
        assert_eq!(state.display_text(), "BODOT");
    }
}
