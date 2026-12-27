//! ClassDB registration for `TextEdit`.
//!
//! Properties are typed fields on `TextEditState`; this file only mirrors them
//! into Godot's property table and binds the operations implemented in `ops`.

use std::sync::OnceLock;

use super::ops;
use super::*;
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, signal, ClassInfo, Object, PropertyDef,
    PropertyInfo,
};
use bodot_core::string::GString;
use bodot_core::variant::{Array, Variant, VariantType};

pub fn init_text_edit_class() {
    crate::control::init_control_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("TextEdit") {
            return;
        }
        let mut builder = ClassInfo::new("TextEdit", Some("Control"))
            .constructor(|| Box::new(TextEditState::default()))
            .property(prop(
                "autowrap_mode",
                VariantType::Int,
                g_autowrap_mode,
                s_autowrap_mode,
                Variant::Int(3),
            ))
            .property(prop(
                "backspace_deletes_composite_character_enabled",
                VariantType::Bool,
                g_backspace_composite,
                s_backspace_composite,
                Variant::Bool(false),
            ))
            .property(prop(
                "caret_blink",
                VariantType::Bool,
                g_caret_blink,
                s_caret_blink,
                Variant::Bool(false),
            ))
            .property(prop(
                "caret_blink_interval",
                VariantType::Float,
                g_caret_blink_interval,
                s_caret_blink_interval,
                Variant::Float(0.65),
            ))
            .property(prop(
                "caret_draw_when_editable_disabled",
                VariantType::Bool,
                g_caret_draw_disabled,
                s_caret_draw_disabled,
                Variant::Bool(false),
            ))
            .property(prop(
                "caret_mid_grapheme",
                VariantType::Bool,
                g_caret_mid_grapheme,
                s_caret_mid_grapheme,
                Variant::Bool(false),
            ))
            .property(prop(
                "caret_move_on_right_click",
                VariantType::Bool,
                g_caret_right_click,
                s_caret_right_click,
                Variant::Bool(true),
            ))
            .property(prop(
                "caret_multiple",
                VariantType::Bool,
                g_caret_multiple,
                s_caret_multiple,
                Variant::Bool(true),
            ))
            .property(prop(
                "caret_type",
                VariantType::Int,
                g_caret_type,
                s_caret_type,
                Variant::Int(CARET_TYPE_LINE),
            ))
            .property(prop(
                "context_menu_enabled",
                VariantType::Bool,
                g_context_menu,
                s_context_menu,
                Variant::Bool(true),
            ))
            .property(prop(
                "custom_word_separators",
                VariantType::String,
                g_custom_separators,
                s_custom_separators,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "deselect_on_focus_loss_enabled",
                VariantType::Bool,
                g_deselect_focus_loss,
                s_deselect_focus_loss,
                Variant::Bool(true),
            ))
            .property(prop(
                "drag_and_drop_selection_enabled",
                VariantType::Bool,
                g_drag_drop,
                s_drag_drop,
                Variant::Bool(true),
            ))
            .property(prop(
                "draw_control_chars",
                VariantType::Bool,
                g_draw_control,
                s_draw_control,
                Variant::Bool(false),
            ))
            .property(prop(
                "draw_spaces",
                VariantType::Bool,
                g_draw_spaces,
                s_draw_spaces,
                Variant::Bool(false),
            ))
            .property(prop(
                "draw_tabs",
                VariantType::Bool,
                g_draw_tabs,
                s_draw_tabs,
                Variant::Bool(false),
            ))
            .property(prop(
                "editable",
                VariantType::Bool,
                g_editable,
                s_editable,
                Variant::Bool(true),
            ))
            .property(prop(
                "emoji_menu_enabled",
                VariantType::Bool,
                g_emoji_menu,
                s_emoji_menu,
                Variant::Bool(true),
            ))
            .property(prop(
                "empty_selection_clipboard_enabled",
                VariantType::Bool,
                g_empty_clipboard,
                s_empty_clipboard,
                Variant::Bool(true),
            ))
            .property(prop(
                "focus_mode",
                VariantType::Int,
                g_focus_mode,
                s_focus_mode,
                Variant::Int(2),
            ))
            .property(prop(
                "highlight_all_occurrences",
                VariantType::Bool,
                g_highlight_occurrences,
                s_highlight_occurrences,
                Variant::Bool(false),
            ))
            .property(prop(
                "highlight_current_line",
                VariantType::Bool,
                g_highlight_current,
                s_highlight_current,
                Variant::Bool(false),
            ))
            .property(prop(
                "indent_wrapped_lines",
                VariantType::Bool,
                g_indent_wrapped,
                s_indent_wrapped,
                Variant::Bool(false),
            ))
            .property(prop(
                "language",
                VariantType::String,
                g_language,
                s_language,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "middle_mouse_paste_enabled",
                VariantType::Bool,
                g_middle_paste,
                s_middle_paste,
                Variant::Bool(true),
            ))
            .property(prop(
                "minimap_draw",
                VariantType::Bool,
                g_minimap_draw,
                s_minimap_draw,
                Variant::Bool(false),
            ))
            .property(prop(
                "minimap_width",
                VariantType::Int,
                g_minimap_width,
                s_minimap_width,
                Variant::Int(80),
            ))
            .property(prop(
                "mouse_default_cursor_shape",
                VariantType::Int,
                g_cursor_shape,
                s_cursor_shape,
                Variant::Int(1),
            ))
            .property(prop(
                "placeholder_text",
                VariantType::String,
                g_placeholder,
                s_placeholder,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "scroll_fit_content_height",
                VariantType::Bool,
                g_fit_height,
                s_fit_height,
                Variant::Bool(false),
            ))
            .property(prop(
                "scroll_fit_content_width",
                VariantType::Bool,
                g_fit_width,
                s_fit_width,
                Variant::Bool(false),
            ))
            .property(prop(
                "scroll_horizontal",
                VariantType::Int,
                g_scroll_h,
                s_scroll_h,
                Variant::Int(0),
            ))
            .property(prop(
                "scroll_past_end_of_file",
                VariantType::Bool,
                g_scroll_past,
                s_scroll_past,
                Variant::Bool(false),
            ))
            .property(prop(
                "scroll_smooth",
                VariantType::Bool,
                g_scroll_smooth,
                s_scroll_smooth,
                Variant::Bool(false),
            ))
            .property(prop(
                "scroll_v_scroll_speed",
                VariantType::Float,
                g_scroll_speed,
                s_scroll_speed,
                Variant::Float(80.0),
            ))
            .property(prop(
                "scroll_vertical",
                VariantType::Float,
                g_scroll_v,
                s_scroll_v,
                Variant::Float(0.0),
            ))
            .property(prop(
                "selecting_enabled",
                VariantType::Bool,
                g_selecting,
                s_selecting,
                Variant::Bool(true),
            ))
            .property(prop(
                "selection_handle_enabled",
                VariantType::Bool,
                g_selection_handle,
                s_selection_handle,
                Variant::Bool(true),
            ))
            .property(prop(
                "shortcut_keys_enabled",
                VariantType::Bool,
                g_shortcuts,
                s_shortcuts,
                Variant::Bool(true),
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
                "syntax_highlighter",
                VariantType::Object,
                g_highlighter,
                s_highlighter,
                Variant::Nil,
            ))
            .property(prop(
                "tab_input_mode",
                VariantType::Bool,
                g_tab_input,
                s_tab_input,
                Variant::Bool(true),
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
                "use_custom_word_separators",
                VariantType::Bool,
                g_use_custom,
                s_use_custom,
                Variant::Bool(false),
            ))
            .property(prop(
                "use_default_word_separators",
                VariantType::Bool,
                g_use_default,
                s_use_default,
                Variant::Bool(true),
            ))
            .property(prop(
                "virtual_keyboard_enabled",
                VariantType::Bool,
                g_virtual_keyboard,
                s_virtual_keyboard,
                Variant::Bool(true),
            ))
            .property(prop(
                "virtual_keyboard_show_on_focus",
                VariantType::Bool,
                g_virtual_keyboard_focus,
                s_virtual_keyboard_focus,
                Variant::Bool(true),
            ))
            .property(prop(
                "wrap_mode",
                VariantType::Int,
                g_wrap_mode,
                s_wrap_mode,
                Variant::Int(LINE_WRAPPING_NONE),
            ))
            .signal(signal("caret_changed", &[]))
            .signal(signal("gutter_added", &[]))
            .signal(signal("gutter_removed", &[]))
            .signal(signal(
                "gutter_clicked",
                &[("line", VariantType::Int), ("gutter", VariantType::Int)],
            ))
            .signal(signal(
                "lines_edited_from",
                &[
                    ("from_line", VariantType::Int),
                    ("to_line", VariantType::Int),
                ],
            ))
            .signal(signal("text_changed", &[]))
            .signal(signal("text_set", &[]));

        for (name, value) in [
            ("CARET_TYPE_LINE", CARET_TYPE_LINE),
            ("CARET_TYPE_BLOCK", CARET_TYPE_BLOCK),
            ("SELECTION_MODE_NONE", SELECTION_MODE_NONE),
            ("SELECTION_MODE_SHIFT", SELECTION_MODE_SHIFT),
            ("SELECTION_MODE_POINTER", SELECTION_MODE_POINTER),
            ("SELECTION_MODE_WORD", SELECTION_MODE_WORD),
            ("SELECTION_MODE_LINE", SELECTION_MODE_LINE),
            ("LINE_WRAPPING_NONE", LINE_WRAPPING_NONE),
            ("LINE_WRAPPING_BOUNDARY", LINE_WRAPPING_BOUNDARY),
            ("GUTTER_TYPE_STRING", GUTTER_TYPE_STRING),
            ("GUTTER_TYPE_ICON", GUTTER_TYPE_ICON),
            ("GUTTER_TYPE_CUSTOM", GUTTER_TYPE_CUSTOM),
            ("SEARCH_MATCH_CASE", SEARCH_MATCH_CASE),
            ("SEARCH_WHOLE_WORDS", SEARCH_WHOLE_WORDS),
            ("SEARCH_BACKWARDS", SEARCH_BACKWARDS),
            ("MENU_CUT", MENU_CUT),
            ("MENU_COPY", MENU_COPY),
            ("MENU_PASTE", MENU_PASTE),
            ("MENU_CLEAR", MENU_CLEAR),
            ("MENU_SELECT_ALL", MENU_SELECT_ALL),
            ("MENU_UNDO", MENU_UNDO),
            ("MENU_REDO", MENU_REDO),
        ] {
            builder = builder.constant(name, value);
        }

        for info in methods() {
            builder = builder.method(info);
        }
        register_class(builder).expect("TextEdit registration");
    });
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

macro_rules! int_accessors {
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

macro_rules! float_accessors {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            state_of(object)
                .map(|state| Variant::Float(state.$field))
                .unwrap_or(Variant::Nil)
        }
        fn $set(object: &mut Object, value: Variant) {
            if let Ok(state) = state_mut(object) {
                state.$field = value.as_float();
            }
        }
    };
}

macro_rules! string_accessors {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            state_of(object)
                .map(|state| Variant::String(GString::from_utf8(&state.$field)))
                .unwrap_or(Variant::Nil)
        }
        fn $set(object: &mut Object, value: Variant) {
            if let Ok(state) = state_mut(object) {
                state.$field = value.to_string();
            }
        }
    };
}

int_accessors!(g_autowrap_mode, s_autowrap_mode, autowrap_mode);
int_accessors!(g_caret_type, s_caret_type, caret_type);
int_accessors!(g_focus_mode, s_focus_mode, focus_mode);
int_accessors!(g_minimap_width, s_minimap_width, minimap_width);
int_accessors!(g_cursor_shape, s_cursor_shape, mouse_default_cursor_shape);
int_accessors!(g_scroll_h, s_scroll_h, scroll_horizontal);
int_accessors!(
    g_bidi_override,
    s_bidi_override,
    structured_text_bidi_override
);
int_accessors!(g_text_direction, s_text_direction, text_direction);
int_accessors!(g_wrap_mode, s_wrap_mode, wrap_mode);
float_accessors!(
    g_caret_blink_interval,
    s_caret_blink_interval,
    caret_blink_interval
);
float_accessors!(g_scroll_speed, s_scroll_speed, scroll_v_scroll_speed);
float_accessors!(g_scroll_v, s_scroll_v, scroll_vertical);
string_accessors!(
    g_custom_separators,
    s_custom_separators,
    custom_word_separators
);
string_accessors!(g_language, s_language, language);
string_accessors!(g_placeholder, s_placeholder, placeholder_text);

bool_accessors!(
    g_backspace_composite,
    s_backspace_composite,
    backspace_deletes_composite
);
bool_accessors!(g_caret_blink, s_caret_blink, caret_blink);
bool_accessors!(
    g_caret_draw_disabled,
    s_caret_draw_disabled,
    caret_draw_when_editable_disabled
);
bool_accessors!(
    g_caret_mid_grapheme,
    s_caret_mid_grapheme,
    caret_mid_grapheme
);
bool_accessors!(
    g_caret_right_click,
    s_caret_right_click,
    caret_move_on_right_click
);
bool_accessors!(g_caret_multiple, s_caret_multiple, caret_multiple);
bool_accessors!(g_context_menu, s_context_menu, context_menu_enabled);
bool_accessors!(
    g_deselect_focus_loss,
    s_deselect_focus_loss,
    deselect_on_focus_loss
);
bool_accessors!(g_drag_drop, s_drag_drop, drag_and_drop_selection);
bool_accessors!(g_draw_control, s_draw_control, draw_control_chars);
bool_accessors!(g_draw_spaces, s_draw_spaces, draw_spaces);
bool_accessors!(g_draw_tabs, s_draw_tabs, draw_tabs);
bool_accessors!(g_editable, s_editable, editable);
bool_accessors!(g_emoji_menu, s_emoji_menu, emoji_menu_enabled);
bool_accessors!(
    g_empty_clipboard,
    s_empty_clipboard,
    empty_selection_clipboard
);
bool_accessors!(
    g_highlight_occurrences,
    s_highlight_occurrences,
    highlight_all_occurrences
);
bool_accessors!(
    g_highlight_current,
    s_highlight_current,
    highlight_current_line
);
bool_accessors!(g_indent_wrapped, s_indent_wrapped, indent_wrapped_lines);
bool_accessors!(g_middle_paste, s_middle_paste, middle_mouse_paste);
bool_accessors!(g_minimap_draw, s_minimap_draw, minimap_draw);
bool_accessors!(g_fit_height, s_fit_height, scroll_fit_content_height);
bool_accessors!(g_fit_width, s_fit_width, scroll_fit_content_width);
bool_accessors!(g_scroll_past, s_scroll_past, scroll_past_end_of_file);
bool_accessors!(g_scroll_smooth, s_scroll_smooth, scroll_smooth);
bool_accessors!(g_selecting, s_selecting, selecting_enabled);
bool_accessors!(
    g_selection_handle,
    s_selection_handle,
    selection_handle_enabled
);
bool_accessors!(g_shortcuts, s_shortcuts, shortcut_keys_enabled);
bool_accessors!(g_tab_input, s_tab_input, tab_input_mode);
bool_accessors!(g_use_custom, s_use_custom, use_custom_word_separators);
bool_accessors!(g_use_default, s_use_default, use_default_word_separators);
bool_accessors!(
    g_virtual_keyboard,
    s_virtual_keyboard,
    virtual_keyboard_enabled
);
bool_accessors!(
    g_virtual_keyboard_focus,
    s_virtual_keyboard_focus,
    virtual_keyboard_show_on_focus
);

fn g_text(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(&state.text())))
        .unwrap_or(Variant::Nil)
}

fn s_text(object: &mut Object, value: Variant) {
    let _ = ops::m_set_text(object, &[value]);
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

fn g_highlighter(object: &Object) -> Variant {
    state_of(object)
        .map(|state| {
            state
                .syntax_highlighter
                .map(Variant::Object)
                .unwrap_or(Variant::Nil)
        })
        .unwrap_or(Variant::Nil)
}

fn s_highlighter(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.syntax_highlighter = match value {
            Variant::Object(id) => Some(id),
            _ => None,
        };
    }
}

fn methods() -> Vec<bodot_core::object::MethodInfo> {
    let int = VariantType::Int;
    let boolean = VariantType::Bool;
    let string = VariantType::String;
    let vector2 = VariantType::Vector2;
    let vector2i = VariantType::Vector2i;
    let rect2i = VariantType::Rect2i;
    let packed_i32 = VariantType::PackedInt32Array;
    let packed_string = VariantType::PackedStringArray;
    let array = VariantType::Array;
    let nil = VariantType::Nil;
    vec![
        method_with_defaults(
            "_backspace",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_backspace,
        ),
        method_with_defaults(
            "_copy",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_copy,
        ),
        method_with_defaults(
            "_cut",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_cut,
        ),
        method(
            "_handle_unicode_input",
            &[("unicode_char", int), ("caret_index", int)],
            nil,
            ops::m_handle_unicode,
        ),
        method_with_defaults(
            "_paste",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_paste,
        ),
        method_with_defaults(
            "_paste_primary_clipboard",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_paste_primary,
        ),
        method(
            "add_caret",
            &[("line", int), ("column", int)],
            int,
            ops::m_add_caret,
        ),
        method_with_defaults("apply_ime", &[], &[], nil, ops::m_apply_ime),
        method_with_defaults(
            "backspace",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_backspace,
        ),
        method("begin_complex_operation", &[], nil, ops::m_begin_complex),
        method("cancel_ime", &[], nil, ops::m_cancel_ime),
        method("clear", &[], nil, ops::m_clear),
        method("clear_undo_history", &[], nil, ops::m_clear_undo_history),
        method_with_defaults(
            "copy",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_copy,
        ),
        method_with_defaults(
            "cut",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_cut,
        ),
        method_with_defaults(
            "delete_selection",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_delete_selection,
        ),
        method_with_defaults(
            "deselect",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_deselect,
        ),
        method("end_complex_operation", &[], nil, ops::m_end_complex),
        method_with_defaults(
            "get_caret_column",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_caret_column,
        ),
        method("get_caret_count", &[], int, ops::m_get_caret_count),
        method_with_defaults(
            "get_caret_draw_pos",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            vector2,
            ops::m_get_caret_draw_pos,
        ),
        method(
            "get_caret_index_edit_order",
            &[],
            packed_i32,
            ops::m_get_caret_index_edit_order,
        ),
        method_with_defaults(
            "get_caret_line",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_caret_line,
        ),
        method_with_defaults(
            "get_caret_wrap_index",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_caret_wrap_index,
        ),
        method_with_defaults(
            "get_first_non_whitespace_column",
            &[("line", int)],
            &[],
            int,
            ops::m_get_first_non_whitespace_column,
        ),
        method(
            "get_first_visible_line",
            &[],
            int,
            ops::m_get_first_visible_line,
        ),
        method_with_defaults(
            "get_indent_level",
            &[("line", int)],
            &[],
            int,
            ops::m_get_indent_level,
        ),
        method(
            "get_last_full_visible_line",
            &[],
            int,
            ops::m_get_last_full_visible_line,
        ),
        method(
            "get_last_full_visible_line_wrap_index",
            &[],
            int,
            ops::m_get_last_full_visible_line_wrap_index,
        ),
        method(
            "get_last_unhidden_line",
            &[],
            int,
            ops::m_get_last_unhidden_line,
        ),
        method_with_defaults("get_line", &[("line", int)], &[], string, ops::m_get_line),
        method_with_defaults(
            "get_line_column_at_pos",
            &[
                ("position", vector2i),
                ("clamp_line", boolean),
                ("clamp_column", boolean),
            ],
            &[Variant::Bool(true), Variant::Bool(true)],
            vector2i,
            ops::m_get_line_column_at_pos,
        ),
        method("get_line_count", &[], int, ops::m_get_line_count),
        method("get_line_height", &[], int, ops::m_get_line_height),
        method_with_defaults(
            "get_line_ranges_from_carets",
            &[("only_selections", boolean), ("merge_adjacent", boolean)],
            &[Variant::Bool(false), Variant::Bool(true)],
            array,
            ops::m_get_line_ranges_from_carets,
        ),
        method_with_defaults(
            "get_line_width",
            &[("line", int), ("wrap_index", int)],
            &[Variant::Int(-1)],
            int,
            ops::m_get_line_width,
        ),
        method_with_defaults(
            "get_line_with_ime",
            &[("line", int)],
            &[],
            string,
            ops::m_get_line_with_ime,
        ),
        method_with_defaults(
            "get_line_wrap_count",
            &[("line", int)],
            &[],
            int,
            ops::m_get_line_wrap_count,
        ),
        method_with_defaults(
            "get_line_wrap_index_at_column",
            &[("line", int), ("column", int)],
            &[],
            int,
            ops::m_get_line_wrap_index_at_column,
        ),
        method_with_defaults(
            "get_line_wrapped_text",
            &[("line", int)],
            &[],
            packed_string,
            ops::m_get_line_wrapped_text,
        ),
        method_with_defaults(
            "get_pos_at_line_column",
            &[("line", int), ("column", int)],
            &[],
            vector2i,
            ops::m_get_pos_at_line_column,
        ),
        method_with_defaults(
            "get_rect_at_line_column",
            &[("line", int), ("column", int)],
            &[],
            rect2i,
            ops::m_get_rect_at_line_column,
        ),
        method("get_saved_version", &[], int, ops::m_get_saved_version),
        method_with_defaults(
            "get_scroll_pos_for_line",
            &[("line", int), ("wrap_index", int)],
            &[Variant::Int(0)],
            VariantType::Float,
            ops::m_get_scroll_pos_for_line,
        ),
        method_with_defaults(
            "get_selected_text",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            string,
            ops::m_get_selected_text,
        ),
        method_with_defaults(
            "get_selection_at_line_column",
            &[
                ("line", int),
                ("column", int),
                ("include_edges", boolean),
                ("only_selections", boolean),
            ],
            &[Variant::Bool(true), Variant::Bool(true)],
            int,
            ops::m_get_selection_at_line_column,
        ),
        method_with_defaults(
            "get_selection_column",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_column,
        ),
        method_with_defaults(
            "get_selection_from_column",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_from_column,
        ),
        method_with_defaults(
            "get_selection_from_line",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_from_line,
        ),
        method_with_defaults(
            "get_selection_line",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_line,
        ),
        method("get_selection_mode", &[], int, ops::m_get_selection_mode),
        method_with_defaults(
            "get_selection_origin_column",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_origin_column,
        ),
        method_with_defaults(
            "get_selection_origin_line",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_origin_line,
        ),
        method_with_defaults(
            "get_selection_to_column",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_to_column,
        ),
        method_with_defaults(
            "get_selection_to_line",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            int,
            ops::m_get_selection_to_line,
        ),
        method_with_defaults(
            "get_sorted_carets",
            &[("include_ignored_carets", boolean)],
            &[Variant::Bool(false)],
            packed_i32,
            ops::m_get_sorted_carets,
        ),
        method("get_tab_size", &[], int, ops::m_get_tab_size),
        method(
            "get_total_visible_line_count",
            &[],
            int,
            ops::m_get_total_visible_line_count,
        ),
        method("get_version", &[], int, ops::m_get_version),
        method(
            "get_visible_line_count",
            &[],
            int,
            ops::m_get_visible_line_count,
        ),
        method(
            "get_visible_line_count_in_range",
            &[("from_line", int), ("to_line", int)],
            int,
            ops::m_get_visible_line_count_in_range,
        ),
        method(
            "get_word_at_pos",
            &[("position", vector2)],
            string,
            ops::m_get_word_at_pos,
        ),
        method_with_defaults(
            "get_word_under_caret",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            string,
            ops::m_get_word_under_caret,
        ),
        method("has_ime_text", &[], boolean, ops::m_has_ime_text),
        method("has_redo", &[], boolean, ops::m_has_redo),
        method_with_defaults(
            "has_selection",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            boolean,
            ops::m_has_selection,
        ),
        method("has_undo", &[], boolean, ops::m_has_undo),
        method(
            "insert_line_at",
            &[("line", int), ("text", string)],
            nil,
            ops::m_insert_line_at,
        ),
        method_with_defaults(
            "insert_text",
            &[
                ("text", string),
                ("line", int),
                ("column", int),
                ("before_selection_begin", boolean),
                ("before_selection_end", boolean),
            ],
            &[Variant::Bool(true), Variant::Bool(false)],
            nil,
            ops::m_insert_text,
        ),
        method_with_defaults(
            "insert_text_at_caret",
            &[("text", string), ("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_insert_text_at_caret,
        ),
        method_with_defaults(
            "is_caret_after_selection_origin",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            boolean,
            ops::m_is_caret_after_selection_origin,
        ),
        method_with_defaults(
            "is_caret_visible",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            boolean,
            ops::m_is_caret_visible,
        ),
        method_with_defaults(
            "is_line_in_viewport",
            &[("line", int)],
            &[],
            boolean,
            ops::m_is_line_in_viewport,
        ),
        method_with_defaults(
            "is_line_wrapped",
            &[("line", int)],
            &[],
            boolean,
            ops::m_is_line_wrapped,
        ),
        method("is_menu_visible", &[], boolean, ops::m_is_menu_visible),
        method(
            "is_overtype_mode_enabled",
            &[],
            boolean,
            ops::m_overtype_enabled,
        ),
        method("menu_option", &[("option", int)], nil, ops::m_menu_option),
        method(
            "merge_overlapping_carets",
            &[],
            nil,
            ops::m_merge_overlapping_carets,
        ),
        method_with_defaults(
            "paste",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_paste,
        ),
        method_with_defaults(
            "paste_primary_clipboard",
            &[("caret_index", int)],
            &[Variant::Int(-1)],
            nil,
            ops::m_paste_primary,
        ),
        method("redo", &[], nil, ops::m_redo),
        method("remove_caret", &[("caret", int)], nil, ops::m_remove_caret),
        method_with_defaults(
            "remove_line_at",
            &[("line", int), ("move_carets_down", boolean)],
            &[Variant::Bool(true)],
            nil,
            ops::m_remove_line_at,
        ),
        method(
            "remove_secondary_carets",
            &[],
            nil,
            ops::m_remove_secondary_carets,
        ),
        method(
            "remove_text",
            &[
                ("from_line", int),
                ("from_column", int),
                ("to_line", int),
                ("to_column", int),
            ],
            nil,
            ops::m_remove_text,
        ),
        method(
            "search",
            &[
                ("text", string),
                ("flags", int),
                ("from_line", int),
                ("from_column", int),
            ],
            vector2i,
            ops::m_search,
        ),
        method_with_defaults(
            "select",
            &[
                ("origin_line", int),
                ("origin_column", int),
                ("caret_line", int),
                ("caret_column", int),
                ("caret_index", int),
            ],
            &[Variant::Int(0)],
            nil,
            ops::m_select,
        ),
        method("select_all", &[], nil, ops::m_select_all),
        method_with_defaults(
            "select_word_under_caret",
            &[("caret_index", int)],
            &[Variant::Int(0)],
            nil,
            ops::m_select_word_under_caret,
        ),
        method_with_defaults(
            "set_caret_column",
            &[
                ("column", int),
                ("adjust_viewport", boolean),
                ("caret_index", int),
            ],
            &[Variant::Bool(true), Variant::Int(0)],
            nil,
            ops::m_set_caret_column,
        ),
        method_with_defaults(
            "set_caret_line",
            &[
                ("line", int),
                ("adjust_viewport", boolean),
                ("can_be_hidden", boolean),
                ("wrap_index", int),
                ("caret_index", int),
            ],
            &[
                Variant::Bool(true),
                Variant::Bool(true),
                Variant::Int(0),
                Variant::Int(0),
            ],
            nil,
            ops::m_set_caret_line,
        ),
        method(
            "set_line",
            &[("line", int), ("new_text", string)],
            nil,
            ops::m_set_line,
        ),
        method(
            "set_overtype_mode_enabled",
            &[("enabled", boolean)],
            nil,
            ops::m_set_overtype,
        ),
        method(
            "set_search_flags",
            &[("flags", int)],
            nil,
            ops::m_set_search_flags,
        ),
        method(
            "set_search_text",
            &[("search_text", string)],
            nil,
            ops::m_set_search_text,
        ),
        method(
            "set_selection_mode",
            &[("mode", int)],
            nil,
            ops::m_set_selection_mode,
        ),
        method_with_defaults(
            "set_selection_origin_column",
            &[("column", int), ("caret_index", int)],
            &[Variant::Int(0)],
            nil,
            ops::m_set_selection_origin_column,
        ),
        method_with_defaults(
            "set_selection_origin_line",
            &[
                ("line", int),
                ("can_be_hidden", boolean),
                ("wrap_index", int),
                ("caret_index", int),
            ],
            &[Variant::Bool(true), Variant::Int(-1), Variant::Int(0)],
            nil,
            ops::m_set_selection_origin_line,
        ),
        method("set_tab_size", &[("size", int)], nil, ops::m_set_tab_size),
        method(
            "swap_lines",
            &[("from_line", int), ("to_line", int)],
            nil,
            ops::m_swap_lines,
        ),
        method("tag_saved_version", &[], nil, ops::m_tag_saved_version),
        method("undo", &[], nil, ops::m_undo),
        method(
            "_gui_input",
            &[("event", VariantType::Object)],
            nil,
            ops::m_gui_input,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::string_name::StringName;
    use std::sync::{Arc, Mutex};

    fn new_text() -> Arc<Mutex<Object>> {
        crate::init_bag_classes();
        Object::new("TextEdit").expect("TextEdit is registered")
    }

    fn set(text: &Arc<Mutex<Object>>, name: &str, value: Variant) {
        text.lock().unwrap().set(name, value);
    }

    fn call(text: &Arc<Mutex<Object>>, name: &str, args: &[Variant]) -> Variant {
        text.lock().unwrap().call(name, args).unwrap()
    }

    fn content(text: &Arc<Mutex<Object>>) -> String {
        match text.lock().unwrap().get("text") {
            Variant::String(value) => value.to_string(),
            other => panic!("text returned {other:?}"),
        }
    }

    fn set_text(text: &Arc<Mutex<Object>>, value: &str) {
        set(text, "text", Variant::String(GString::from_utf8(value)));
    }

    fn action(text: &Arc<Mutex<Object>>, name: &str) {
        let event = Object::new("InputEventAction").unwrap();
        {
            let mut event = event.lock().unwrap();
            event.set("action", Variant::StringName(StringName::new(name)));
            event.set("pressed", Variant::Bool(true));
        }
        let id = event.lock().unwrap().get_instance_id().get_id();
        call(text, "_gui_input", &[Variant::Object(id)]);
    }

    #[test]
    fn defaults_match_the_class_reference() {
        let _guard = crate::test_serial();
        let text = new_text();
        {
            let object = text.lock().unwrap();
            assert_eq!(object.get("text"), Variant::String(GString::from_utf8("")));
            assert_eq!(object.get("editable"), Variant::Bool(true));
            assert_eq!(object.get("wrap_mode"), Variant::Int(LINE_WRAPPING_NONE));
            assert_eq!(object.get("caret_type"), Variant::Int(CARET_TYPE_LINE));
            assert_eq!(object.get("caret_blink"), Variant::Bool(false));
            assert_eq!(object.get("focus_mode"), Variant::Int(2));
            assert_eq!(object.get("scroll_v_scroll_speed"), Variant::Float(80.0));
            assert_eq!(object.get("minimap_width"), Variant::Int(80));
        }
        assert_eq!(call(&text, "get_caret_count", &[]), Variant::Int(1));
        assert_eq!(call(&text, "get_line_count", &[]), Variant::Int(1));
    }

    #[test]
    fn set_text_splits_lines_and_keeps_trailing_empties() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "one\ntwo\n");
        assert_eq!(call(&text, "get_line_count", &[]), Variant::Int(3));
        assert_eq!(
            call(&text, "get_line", &[Variant::Int(0)]),
            Variant::String(GString::from_utf8("one"))
        );
        assert_eq!(
            call(&text, "get_line", &[Variant::Int(2)]),
            Variant::String(GString::from_utf8(""))
        );
        assert_eq!(content(&text), "one\ntwo\n");
    }

    #[test]
    fn typing_replaces_selection_and_backspace_joins_lines() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "one\ntwo");
        call(
            &text,
            "select",
            &[
                Variant::Int(0),
                Variant::Int(1),
                Variant::Int(1),
                Variant::Int(2),
                Variant::Int(0),
            ],
        );
        assert_eq!(
            call(&text, "get_selected_text", &[]),
            Variant::String(GString::from_utf8("ne\ntw"))
        );
        call(
            &text,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("X"))],
        );
        assert_eq!(content(&text), "oXo");
        call(
            &text,
            "set_caret_column",
            &[Variant::Int(3), Variant::Bool(false), Variant::Int(0)],
        );
        call(&text, "backspace", &[]);
        assert_eq!(content(&text), "oX");
    }

    #[test]
    fn composite_character_backspace_removes_the_whole_grapheme() {
        let _guard = crate::test_serial();
        let text = new_text();
        set(
            &text,
            "backspace_deletes_composite_character_enabled",
            Variant::Bool(true),
        );
        set_text(&text, "e\u{301}");
        call(
            &text,
            "set_caret_column",
            &[Variant::Int(2), Variant::Bool(false), Variant::Int(0)],
        );
        call(&text, "backspace", &[]);
        assert_eq!(content(&text), "");
        assert_eq!(call(&text, "get_caret_column", &[]), Variant::Int(0));
    }

    #[test]
    fn undo_and_redo_restore_text_and_carets() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "abc");
        call(
            &text,
            "set_caret_column",
            &[Variant::Int(3), Variant::Bool(false), Variant::Int(0)],
        );
        call(
            &text,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("d"))],
        );
        assert_eq!(content(&text), "abcd");
        assert_eq!(call(&text, "has_undo", &[]), Variant::Bool(true));
        call(&text, "undo", &[]);
        assert_eq!(content(&text), "abc");
        assert_eq!(call(&text, "has_redo", &[]), Variant::Bool(true));
        call(&text, "redo", &[]);
        assert_eq!(content(&text), "abcd");
    }

    #[test]
    fn multiple_carets_insert_independently() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "abc");
        call(
            &text,
            "set_caret_column",
            &[Variant::Int(0), Variant::Bool(false), Variant::Int(0)],
        );
        assert_eq!(
            call(&text, "add_caret", &[Variant::Int(0), Variant::Int(3)]),
            Variant::Int(1)
        );
        call(
            &text,
            "insert_text_at_caret",
            &[Variant::String(GString::from_utf8("X"))],
        );
        assert_eq!(content(&text), "XabcX");
        assert_eq!(call(&text, "get_caret_count", &[]), Variant::Int(2));
        call(&text, "remove_secondary_carets", &[]);
        assert_eq!(call(&text, "get_caret_count", &[]), Variant::Int(1));
    }

    #[test]
    fn line_operations_insert_remove_and_swap() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "one\ntwo");
        call(
            &text,
            "insert_line_at",
            &[
                Variant::Int(1),
                Variant::String(GString::from_utf8("middle")),
            ],
        );
        assert_eq!(content(&text), "one\nmiddle\ntwo");
        call(&text, "swap_lines", &[Variant::Int(0), Variant::Int(2)]);
        assert_eq!(content(&text), "two\nmiddle\none");
        call(&text, "remove_line_at", &[Variant::Int(1)]);
        assert_eq!(content(&text), "two\none");
        call(
            &text,
            "set_line",
            &[Variant::Int(0), Variant::String(GString::from_utf8("ONE"))],
        );
        assert_eq!(content(&text), "ONE\none");
    }

    #[test]
    fn search_honours_case_whole_words_and_backwards() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "one two ONE two");
        assert_eq!(
            call(
                &text,
                "search",
                &[
                    Variant::String(GString::from_utf8("one")),
                    Variant::Int(0),
                    Variant::Int(0),
                    Variant::Int(0),
                ],
            ),
            Variant::Vector2i(bodot_core::math::Vector2i::new(0, 0))
        );
        assert_eq!(
            call(
                &text,
                "search",
                &[
                    Variant::String(GString::from_utf8("one")),
                    Variant::Int(SEARCH_MATCH_CASE),
                    Variant::Int(0),
                    Variant::Int(1),
                ],
            ),
            Variant::Vector2i(bodot_core::math::Vector2i::new(0, 0))
        );
        assert_eq!(
            call(
                &text,
                "search",
                &[
                    Variant::String(GString::from_utf8("two")),
                    Variant::Int(SEARCH_WHOLE_WORDS | SEARCH_BACKWARDS),
                    Variant::Int(0),
                    Variant::Int(16),
                ],
            ),
            Variant::Vector2i(bodot_core::math::Vector2i::new(12, 0))
        );
    }

    #[test]
    fn word_queries_and_indentation_follow_upstream() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "  \tword and more");
        assert_eq!(
            call(&text, "get_first_non_whitespace_column", &[Variant::Int(0)]),
            Variant::Int(3)
        );
        assert_eq!(
            call(&text, "get_indent_level", &[Variant::Int(0)]),
            Variant::Int(6)
        );
        call(
            &text,
            "set_caret_column",
            &[Variant::Int(4), Variant::Bool(false), Variant::Int(0)],
        );
        assert_eq!(
            call(&text, "get_word_under_caret", &[]),
            Variant::String(GString::from_utf8("word"))
        );
        call(&text, "select_word_under_caret", &[]);
        assert_eq!(
            call(&text, "get_selected_text", &[]),
            Variant::String(GString::from_utf8("word"))
        );
    }

    #[test]
    fn ime_composition_is_visible_and_committed() {
        let _guard = crate::test_serial();
        let text = new_text();
        assert_eq!(call(&text, "has_ime_text", &[]), Variant::Bool(false));
        text.lock()
            .unwrap()
            .state_mut::<TextEditState>()
            .unwrap()
            .ime_text = "かな".to_owned();
        assert_eq!(call(&text, "has_ime_text", &[]), Variant::Bool(true));
        assert_eq!(
            call(&text, "get_line_with_ime", &[Variant::Int(0)]),
            Variant::String(GString::from_utf8("かな"))
        );
        call(&text, "apply_ime", &[]);
        assert_eq!(content(&text), "かな");
        assert_eq!(call(&text, "has_ime_text", &[]), Variant::Bool(false));
    }

    #[test]
    fn keyboard_input_inserts_unicode_and_backspaces() {
        let _guard = crate::test_serial();
        let text = new_text();
        let event = Object::new("InputEventKey").unwrap();
        {
            let mut event = event.lock().unwrap();
            event.set("pressed", Variant::Bool(true));
            event.set("unicode", Variant::Int(i64::from('Z' as u32)));
        }
        let id = event.lock().unwrap().get_instance_id().get_id();
        call(&text, "_gui_input", &[Variant::Object(id)]);
        assert_eq!(content(&text), "Z");
        action(&text, "ui_text_backspace");
        assert_eq!(content(&text), "");
        action(&text, "ui_text_newline");
        assert_eq!(content(&text), "\n");
        assert_eq!(call(&text, "get_line_count", &[]), Variant::Int(2));
    }

    #[test]
    fn version_tracks_edits_until_tagged() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "abc");
        let version = call(&text, "get_version", &[]).as_int();
        assert!(version > 0);
        call(&text, "tag_saved_version", &[]);
        assert_eq!(call(&text, "get_saved_version", &[]), Variant::Int(version));
        call(
            &text,
            "insert_text",
            &[
                Variant::String(GString::from_utf8("d")),
                Variant::Int(0),
                Variant::Int(3),
            ],
        );
        assert!(call(&text, "get_version", &[]).as_int() > version);
        assert_eq!(call(&text, "get_saved_version", &[]), Variant::Int(version));
    }

    #[test]
    fn caret_draw_positions_follow_shaped_columns() {
        let _guard = crate::test_serial();
        let text = new_text();
        set_text(&text, "abc\ndef");
        call(
            &text,
            "set_caret_line",
            &[
                Variant::Int(1),
                Variant::Bool(false),
                Variant::Bool(true),
                Variant::Int(0),
                Variant::Int(0),
            ],
        );
        call(
            &text,
            "set_caret_column",
            &[Variant::Int(2), Variant::Bool(false), Variant::Int(0)],
        );
        let position = match call(&text, "get_caret_draw_pos", &[]) {
            Variant::Vector2(value) => value,
            other => panic!("expected Vector2, got {other:?}"),
        };
        assert!(position.x > 0.0);
        assert!(position.y > 0.0);
        let bounds = match call(
            &text,
            "get_rect_at_line_column",
            &[Variant::Int(1), Variant::Int(2)],
        ) {
            Variant::Rect2i(value) => value,
            other => panic!("expected Rect2i, got {other:?}"),
        };
        assert_eq!(bounds.position.y, position.y as i32);
    }
}
