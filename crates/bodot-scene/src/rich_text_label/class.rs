//! ClassDB registration and tests for `RichTextLabel`.
//!
//! The property table mirrors `doc/classes/RichTextLabel.xml`; methods are bound
//! only when their behavior is implemented below. Textures, tables, effects,
//! menus and scrollbars stay unregistered and are tracked by the parity
//! manifest.

use std::sync::OnceLock;

use bodot_core::math::{Color, Rect2i, Vector2i};
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, signal, ClassInfo, Object, PropertyDef,
    PropertyInfo,
};
use bodot_core::string::GString;
use bodot_core::variant::{Array, PackedFloat32Array, Variant, VariantType};

use super::*;
use crate::control::ControlState;

pub fn init_rich_text_label_class() {
    crate::control::init_control_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("RichTextLabel") {
            return;
        }
        let mut builder = ClassInfo::new("RichTextLabel", Some("Control"))
            .constructor(|| Box::new(RichTextLabelState::default()))
            .signal(signal("finished", &[]))
            .signal(signal("meta_clicked", &[("meta", VariantType::Nil)]))
            .signal(signal("meta_hover_ended", &[("meta", VariantType::Nil)]))
            .signal(signal("meta_hover_started", &[("meta", VariantType::Nil)]))
            .property(prop(
                "autowrap_mode",
                VariantType::Int,
                g_autowrap_mode,
                s_autowrap_mode,
                Variant::Int(AUTOWRAP_WORD_SMART),
            ))
            .property(prop(
                "autowrap_trim_flags",
                VariantType::Int,
                g_autowrap_trim_flags,
                s_autowrap_trim_flags,
                Variant::Int(i64::from(
                    BREAK_TRIM_START_EDGE_SPACES | BREAK_TRIM_END_EDGE_SPACES,
                )),
            ))
            .property(prop(
                "bbcode_enabled",
                VariantType::Bool,
                g_bbcode_enabled,
                s_bbcode_enabled,
                Variant::Bool(false),
            ))
            .property(prop(
                "clip_contents",
                VariantType::Bool,
                g_clip_contents,
                s_clip_contents,
                Variant::Bool(true),
            ))
            .property(prop(
                "context_menu_enabled",
                VariantType::Bool,
                g_context_menu,
                s_context_menu,
                Variant::Bool(false),
            ))
            .property(prop(
                "custom_effects",
                VariantType::Array,
                g_custom_effects,
                s_custom_effects,
                Variant::Array(Array::new()),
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
                "fit_content",
                VariantType::Bool,
                g_fit_content,
                s_fit_content,
                Variant::Bool(false),
            ))
            .property(prop(
                "focus_mode",
                VariantType::Int,
                g_focus_mode,
                s_focus_mode,
                Variant::Int(3),
            ))
            .property(prop(
                "hint_underlined",
                VariantType::Bool,
                g_hint_underlined,
                s_hint_underlined,
                Variant::Bool(true),
            ))
            .property(prop(
                "horizontal_alignment",
                VariantType::Int,
                g_horizontal_alignment,
                s_horizontal_alignment,
                Variant::Int(0),
            ))
            .property(prop(
                "justification_flags",
                VariantType::Int,
                g_justification_flags,
                s_justification_flags,
                Variant::Int(163),
            ))
            .property(prop(
                "language",
                VariantType::String,
                g_language,
                s_language,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "maximum_font_size",
                VariantType::Int,
                g_maximum_font_size,
                s_maximum_font_size,
                Variant::Int(60),
            ))
            .property(prop(
                "meta_underlined",
                VariantType::Bool,
                g_meta_underlined,
                s_meta_underlined,
                Variant::Bool(true),
            ))
            .property(prop(
                "minimum_font_size",
                VariantType::Int,
                g_minimum_font_size,
                s_minimum_font_size,
                Variant::Int(10),
            ))
            .property(prop(
                "progress_bar_delay",
                VariantType::Int,
                g_progress_bar_delay,
                s_progress_bar_delay,
                Variant::Int(1000),
            ))
            .property(prop(
                "resize_font_to_fit",
                VariantType::Bool,
                g_resize_font,
                s_resize_font,
                Variant::Bool(false),
            ))
            .property(prop(
                "resource_access_flags",
                VariantType::Int,
                g_resource_access_flags,
                s_resource_access_flags,
                Variant::Int(RESOURCE_ACCESS_RESOURCES | RESOURCE_ACCESS_USERDATA),
            ))
            .property(prop(
                "scroll_active",
                VariantType::Bool,
                g_scroll_active,
                s_scroll_active,
                Variant::Bool(true),
            ))
            .property(prop(
                "scroll_following",
                VariantType::Bool,
                g_scroll_following,
                s_scroll_following,
                Variant::Bool(false),
            ))
            .property(prop(
                "scroll_following_visible_characters",
                VariantType::Bool,
                g_scroll_following_visible,
                s_scroll_following_visible,
                Variant::Bool(false),
            ))
            .property(prop(
                "selection_enabled",
                VariantType::Bool,
                g_selection_enabled,
                s_selection_enabled,
                Variant::Bool(false),
            ))
            .property(prop(
                "shortcut_keys_enabled",
                VariantType::Bool,
                g_shortcut_keys,
                s_shortcut_keys,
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
                "tab_size",
                VariantType::Int,
                g_tab_size,
                s_tab_size,
                Variant::Int(4),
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
                "threaded",
                VariantType::Bool,
                g_threaded,
                s_threaded,
                Variant::Bool(false),
            ))
            .property(prop(
                "vertical_alignment",
                VariantType::Int,
                g_vertical_alignment,
                s_vertical_alignment,
                Variant::Int(0),
            ))
            .property(prop(
                "visible_characters",
                VariantType::Int,
                g_visible_characters,
                s_visible_characters,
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
            ));

        for (name, value) in [
            ("LIST_NUMBERS", LIST_NUMBERS),
            ("LIST_LETTERS", LIST_LETTERS),
            ("LIST_ROMAN", LIST_ROMAN),
            ("LIST_DOTS", LIST_DOTS),
            ("META_UNDERLINE_NEVER", META_UNDERLINE_NEVER),
            ("META_UNDERLINE_ALWAYS", META_UNDERLINE_ALWAYS),
            ("META_UNDERLINE_ON_HOVER", META_UNDERLINE_ON_HOVER),
            ("MENU_COPY", MENU_COPY),
            ("MENU_SELECT_ALL", MENU_SELECT_ALL),
            ("MENU_MAX", MENU_MAX),
            ("UPDATE_TEXTURE", UPDATE_TEXTURE),
            ("UPDATE_SIZE", UPDATE_SIZE),
            ("UPDATE_COLOR", UPDATE_COLOR),
            ("UPDATE_ALIGNMENT", UPDATE_ALIGNMENT),
            ("UPDATE_REGION", UPDATE_REGION),
            ("UPDATE_PAD", UPDATE_PAD),
            ("UPDATE_TOOLTIP", UPDATE_TOOLTIP),
            ("UPDATE_WIDTH_UNIT", UPDATE_WIDTH_UNIT),
            ("IMAGE_UNIT_PIXEL", IMAGE_UNIT_PIXEL),
            ("IMAGE_UNIT_PERCENT", IMAGE_UNIT_PERCENT),
            ("IMAGE_UNIT_EM", IMAGE_UNIT_EM),
            ("RESOURCE_ACCESS_RESOURCES", RESOURCE_ACCESS_RESOURCES),
            ("RESOURCE_ACCESS_USERDATA", RESOURCE_ACCESS_USERDATA),
            ("RESOURCE_ACCESS_FILESYSTEM", RESOURCE_ACCESS_FILESYSTEM),
            ("RESOURCE_ACCESS_PIPE", RESOURCE_ACCESS_PIPE),
            ("RESOURCE_ACCESS_NETWORK", RESOURCE_ACCESS_NETWORK),
        ] {
            builder = builder.constant(name, value);
        }

        builder = builder
            .method(method(
                "add_text",
                &[("text", VariantType::String)],
                VariantType::Nil,
                m_add_text,
            ))
            .method(method(
                "append_text",
                &[("bbcode", VariantType::String)],
                VariantType::Nil,
                m_append_text,
            ))
            .method(method("clear", &[], VariantType::Nil, m_clear))
            .method(method("deselect", &[], VariantType::Nil, m_deselect))
            .method(method(
                "get_character_line",
                &[("character", VariantType::Int)],
                VariantType::Int,
                m_get_character_line,
            ))
            .method(method(
                "get_character_paragraph",
                &[("character", VariantType::Int)],
                VariantType::Int,
                m_get_character_paragraph,
            ))
            .method(method(
                "get_content_height",
                &[],
                VariantType::Int,
                m_get_content_height,
            ))
            .method(method(
                "get_content_width",
                &[],
                VariantType::Int,
                m_get_content_width,
            ))
            .method(method(
                "get_line_count",
                &[],
                VariantType::Int,
                m_get_line_count,
            ))
            .method(method(
                "get_line_height",
                &[("line", VariantType::Int)],
                VariantType::Int,
                m_get_line_height,
            ))
            .method(method(
                "get_line_offset",
                &[("line", VariantType::Int)],
                VariantType::Float,
                m_get_line_offset,
            ))
            .method(method(
                "get_line_range",
                &[("line", VariantType::Int)],
                VariantType::Vector2i,
                m_get_line_range,
            ))
            .method(method(
                "get_line_width",
                &[("line", VariantType::Int)],
                VariantType::Int,
                m_get_line_width,
            ))
            .method(method(
                "get_paragraph_count",
                &[],
                VariantType::Int,
                m_get_paragraph_count,
            ))
            .method(method(
                "get_paragraph_offset",
                &[("paragraph", VariantType::Int)],
                VariantType::Float,
                m_get_paragraph_offset,
            ))
            .method(method(
                "get_parsed_text",
                &[],
                VariantType::String,
                m_get_parsed_text,
            ))
            .method(method(
                "get_rendered_font_size",
                &[],
                VariantType::Int,
                m_get_rendered_font_size,
            ))
            .method(method(
                "get_selected_text",
                &[],
                VariantType::String,
                m_get_selected_text,
            ))
            .method(method(
                "get_selection_from",
                &[],
                VariantType::Int,
                m_get_selection_from,
            ))
            .method(method(
                "get_selection_line_offset",
                &[],
                VariantType::Float,
                m_get_selection_line_offset,
            ))
            .method(method(
                "get_selection_to",
                &[],
                VariantType::Int,
                m_get_selection_to,
            ))
            .method(method(
                "get_total_character_count",
                &[],
                VariantType::Int,
                m_get_total_character_count,
            ))
            .method(method(
                "get_visible_content_rect",
                &[],
                VariantType::Rect2i,
                m_get_visible_content_rect,
            ))
            .method(method(
                "get_visible_line_count",
                &[],
                VariantType::Int,
                m_get_visible_line_count,
            ))
            .method(method(
                "get_visible_paragraph_count",
                &[],
                VariantType::Int,
                m_get_visible_paragraph_count,
            ))
            .method(method("is_finished", &[], VariantType::Bool, m_is_finished))
            .method(method("is_ready", &[], VariantType::Bool, m_is_ready))
            .method(method("newline", &[], VariantType::Nil, m_newline))
            .method(method(
                "parse_bbcode",
                &[("bbcode", VariantType::String)],
                VariantType::Nil,
                m_parse_bbcode,
            ))
            .method(method("pop", &[], VariantType::Nil, m_pop))
            .method(method("pop_all", &[], VariantType::Nil, m_pop_all))
            .method(method("pop_context", &[], VariantType::Nil, m_pop_context))
            .method(method(
                "push_bgcolor",
                &[("bgcolor", VariantType::Color)],
                VariantType::Nil,
                m_push_bgcolor,
            ))
            .method(method("push_bold", &[], VariantType::Nil, m_push_bold))
            .method(method(
                "push_bold_italics",
                &[],
                VariantType::Nil,
                m_push_bold_italics,
            ))
            .method(method(
                "push_color",
                &[("color", VariantType::Color)],
                VariantType::Nil,
                m_push_color,
            ))
            .method(method(
                "push_context",
                &[],
                VariantType::Nil,
                m_push_context,
            ))
            .method(method(
                "push_fgcolor",
                &[("fgcolor", VariantType::Color)],
                VariantType::Nil,
                m_push_fgcolor,
            ))
            .method(method(
                "push_font_size",
                &[("font_size", VariantType::Int)],
                VariantType::Nil,
                m_push_font_size,
            ))
            .method(method(
                "push_hint",
                &[("description", VariantType::String)],
                VariantType::Nil,
                m_push_hint,
            ))
            .method(method(
                "push_indent",
                &[("level", VariantType::Int)],
                VariantType::Nil,
                m_push_indent,
            ))
            .method(method(
                "push_italics",
                &[],
                VariantType::Nil,
                m_push_italics,
            ))
            .method(method(
                "push_language",
                &[("language", VariantType::String)],
                VariantType::Nil,
                m_push_language,
            ))
            .method(method_with_defaults(
                "push_list",
                &[
                    ("level", VariantType::Int),
                    ("type", VariantType::Int),
                    ("capitalize", VariantType::Bool),
                    ("bullet", VariantType::String),
                ],
                &[
                    Variant::Int(1),
                    Variant::Int(LIST_DOTS),
                    Variant::Bool(false),
                    Variant::String(GString::from_utf8("•")),
                ],
                VariantType::Nil,
                m_push_list,
            ))
            .method(method_with_defaults(
                "push_meta",
                &[
                    ("data", VariantType::Nil),
                    ("underline_mode", VariantType::Int),
                    ("tooltip", VariantType::String),
                ],
                &[
                    Variant::Nil,
                    Variant::Int(META_UNDERLINE_ALWAYS),
                    Variant::String(GString::from_utf8("")),
                ],
                VariantType::Nil,
                m_push_meta,
            ))
            .method(method("push_mono", &[], VariantType::Nil, m_push_mono))
            .method(method("push_normal", &[], VariantType::Nil, m_push_normal))
            .method(method(
                "push_outline_color",
                &[("color", VariantType::Color)],
                VariantType::Nil,
                m_push_outline_color,
            ))
            .method(method(
                "push_outline_size",
                &[("outline_size", VariantType::Int)],
                VariantType::Nil,
                m_push_outline_size,
            ))
            .method(method_with_defaults(
                "push_paragraph",
                &[
                    ("alignment", VariantType::Int),
                    ("base_direction", VariantType::Int),
                    ("language", VariantType::String),
                    ("st_parser", VariantType::Int),
                    ("justification_flags", VariantType::Int),
                    ("tab_stops", VariantType::PackedFloat32Array),
                ],
                &[
                    Variant::Int(0),
                    Variant::Int(0),
                    Variant::String(GString::from_utf8("")),
                    Variant::Int(0),
                    Variant::Int(163),
                    Variant::PackedFloat32Array(PackedFloat32Array::new()),
                ],
                VariantType::Nil,
                m_push_paragraph,
            ))
            .method(method_with_defaults(
                "push_strikethrough",
                &[("color", VariantType::Color)],
                &[Variant::Color(Color::new(0.0, 0.0, 0.0, 0.0))],
                VariantType::Nil,
                m_push_strikethrough,
            ))
            .method(method_with_defaults(
                "push_underline",
                &[("color", VariantType::Color)],
                &[Variant::Color(Color::new(0.0, 0.0, 0.0, 0.0))],
                VariantType::Nil,
                m_push_underline,
            ))
            .method(method("select_all", &[], VariantType::Nil, m_select_all))
            .method(method(
                "_gui_input",
                &[("event", VariantType::Nil)],
                VariantType::Nil,
                m_gui_input,
            ));

        register_class(builder).expect("RichTextLabel registration");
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

fn state_of(object: &Object) -> Result<&RichTextLabelState, String> {
    object
        .state::<RichTextLabelState>()
        .ok_or_else(|| "RichTextLabel is missing its state".to_owned())
}

fn state_mut(object: &mut Object) -> Result<&mut RichTextLabelState, String> {
    object
        .state_mut::<RichTextLabelState>()
        .ok_or_else(|| "RichTextLabel is missing its state".to_owned())
}

fn control_width(object: &Object) -> f32 {
    object
        .state::<ControlState>()
        .map(|state| state.size_cache.x)
        .unwrap_or(0.0)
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
int_accessors!(
    g_autowrap_trim_flags,
    s_autowrap_trim_flags,
    autowrap_trim_flags
);
int_accessors!(g_focus_mode, s_focus_mode, focus_mode);
int_accessors!(
    g_horizontal_alignment,
    s_horizontal_alignment,
    horizontal_alignment
);
int_accessors!(
    g_justification_flags,
    s_justification_flags,
    justification_flags
);
int_accessors!(g_maximum_font_size, s_maximum_font_size, maximum_font_size);
int_accessors!(g_minimum_font_size, s_minimum_font_size, minimum_font_size);
int_accessors!(
    g_progress_bar_delay,
    s_progress_bar_delay,
    progress_bar_delay
);
int_accessors!(
    g_resource_access_flags,
    s_resource_access_flags,
    resource_access_flags
);
bool_accessors!(g_shortcut_keys, s_shortcut_keys, shortcut_keys_enabled);
int_accessors!(
    g_bidi_override,
    s_bidi_override,
    structured_text_bidi_override
);
int_accessors!(g_tab_size, s_tab_size, tab_size);
int_accessors!(g_text_direction, s_text_direction, text_direction);
int_accessors!(
    g_vertical_alignment,
    s_vertical_alignment,
    vertical_alignment
);
int_accessors!(
    g_visible_behavior,
    s_visible_behavior,
    visible_characters_behavior
);
bool_accessors!(g_clip_contents, s_clip_contents, clip_contents);
bool_accessors!(g_context_menu, s_context_menu, context_menu_enabled);
bool_accessors!(
    g_deselect_focus_loss,
    s_deselect_focus_loss,
    deselect_on_focus_loss
);
bool_accessors!(g_drag_drop, s_drag_drop, drag_and_drop_selection);
bool_accessors!(g_fit_content, s_fit_content, fit_content);
bool_accessors!(g_hint_underlined, s_hint_underlined, hint_underlined);
bool_accessors!(g_meta_underlined, s_meta_underlined, meta_underlined);
bool_accessors!(g_resize_font, s_resize_font, resize_font_to_fit);
bool_accessors!(g_scroll_active, s_scroll_active, scroll_active);
bool_accessors!(g_scroll_following, s_scroll_following, scroll_following);
bool_accessors!(
    g_scroll_following_visible,
    s_scroll_following_visible,
    scroll_following_visible_characters
);
bool_accessors!(g_selection_enabled, s_selection_enabled, selection_enabled);
bool_accessors!(g_threaded, s_threaded, threaded);
string_accessors!(g_language, s_language, language);

fn g_bbcode_enabled(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Bool(state.bbcode_enabled))
        .unwrap_or(Variant::Nil)
}

fn s_bbcode_enabled(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.set_bbcode_enabled(value.as_bool());
    }
}

fn g_text(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(&state.text)))
        .unwrap_or(Variant::Nil)
}

fn s_text(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.set_source(value.to_string());
    }
}

fn g_custom_effects(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Array(state.custom_effects.clone()))
        .unwrap_or(Variant::Nil)
}

fn s_custom_effects(object: &mut Object, value: Variant) {
    if let (Ok(state), Variant::Array(effects)) = (state_mut(object), value) {
        state.custom_effects = effects;
    }
}

fn g_bidi_options(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Array(state.structured_text_bidi_override_options.clone()))
        .unwrap_or(Variant::Nil)
}

fn s_bidi_options(object: &mut Object, value: Variant) {
    if let (Ok(state), Variant::Array(options)) = (state_mut(object), value) {
        state.structured_text_bidi_override_options = options;
    }
}

fn g_tab_stops(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::PackedFloat32Array(state.tab_stops.clone()))
        .unwrap_or(Variant::Nil)
}

fn s_tab_stops(object: &mut Object, value: Variant) {
    if let (Ok(state), Variant::PackedFloat32Array(stops)) = (state_mut(object), value) {
        state.tab_stops = stops;
    }
}

fn g_visible_ratio(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Float(state.visible_ratio))
        .unwrap_or(Variant::Nil)
}

fn s_visible_ratio(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        let ratio = value.as_float();
        if ratio >= 1.0 {
            state.visible_characters = -1;
            state.visible_ratio = 1.0;
        } else if ratio < 0.0 {
            state.visible_characters = 0;
            state.visible_ratio = 0.0;
        } else {
            state.visible_characters = (state.total_character_count() as f64 * ratio) as i64;
            state.visible_ratio = ratio;
        }
    }
}

fn g_visible_characters(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.visible_characters))
        .unwrap_or(Variant::Nil)
}

fn s_visible_characters(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        let amount = value.as_int();
        state.visible_characters = amount;
        if amount < 0 {
            state.visible_ratio = 1.0;
        } else {
            let total = state.total_character_count();
            state.visible_ratio = if total == 0 {
                0.0
            } else {
                amount as f64 / total as f64
            };
        }
    }
}

fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    args.get(index).map(Variant::as_int).unwrap_or(fallback)
}

fn arg_string(args: &[Variant], index: usize) -> String {
    args.get(index).map(Variant::to_string).unwrap_or_default()
}

fn arg_color(args: &[Variant], index: usize, fallback: Color) -> Color {
    match args.get(index) {
        Some(Variant::Color(color)) => *color,
        _ => fallback,
    }
}

fn m_add_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.add_text(&arg_string(args, 0));
    Ok(Variant::Nil)
}

fn m_append_text(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.append_bbcode(&arg_string(args, 0));
    let _ = object.emit_signal("finished", &[]);
    Ok(Variant::Nil)
}

fn m_parse_bbcode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    {
        let state = state_mut(object)?;
        state.clear();
        state.append_bbcode(&arg_string(args, 0));
    }
    let _ = object.emit_signal("finished", &[]);
    Ok(Variant::Nil)
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.clear();
    Ok(Variant::Nil)
}

fn m_deselect(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.deselect();
    Ok(Variant::Nil)
}

fn m_newline(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.newline();
    Ok(Variant::Nil)
}

fn m_pop(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.pop();
    Ok(Variant::Nil)
}

fn m_pop_all(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.pop_all();
    Ok(Variant::Nil)
}

fn m_pop_context(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.pop_context();
    Ok(Variant::Nil)
}

fn m_push_bgcolor(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(
        object,
        ItemKind::BgColor(arg_color(args, 0, Color::new(0.0, 0.0, 0.0, 0.0))),
    )
}

fn m_push_bold(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    push_style(object, ItemKind::Bold)
}

fn m_push_bold_italics(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    push_style(object, ItemKind::BoldItalics)
}

fn m_push_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(
        object,
        ItemKind::Color(arg_color(args, 0, Color::new(1.0, 1.0, 1.0, 1.0))),
    )
}

fn m_push_context(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.push_context();
    Ok(Variant::Nil)
}

fn m_push_fgcolor(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(
        object,
        ItemKind::FgColor(arg_color(args, 0, Color::new(1.0, 1.0, 1.0, 1.0))),
    )
}

fn m_push_font_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(object, ItemKind::FontSize(arg_int(args, 0, 16)))
}

fn m_push_hint(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.push_hint(arg_string(args, 0));
    Ok(Variant::Nil)
}

fn m_push_indent(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.push_indent(arg_int(args, 0, 0));
    Ok(Variant::Nil)
}

fn m_push_italics(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    push_style(object, ItemKind::Italics)
}

fn m_push_language(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.push_language(arg_string(args, 0));
    Ok(Variant::Nil)
}

fn m_push_list(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.push_list(
        arg_int(args, 0, 1),
        arg_int(args, 1, LIST_DOTS),
        args.get(2).map(Variant::as_bool).unwrap_or(false),
        args.get(3)
            .map(Variant::to_string)
            .unwrap_or_else(|| "•".to_owned()),
    );
    Ok(Variant::Nil)
}

fn m_push_meta(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.push_meta(
        args.first().cloned().unwrap_or(Variant::Nil),
        arg_int(args, 1, META_UNDERLINE_ALWAYS),
        args.get(2).map(Variant::to_string).unwrap_or_default(),
    );
    Ok(Variant::Nil)
}

fn m_push_mono(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    push_style(object, ItemKind::Mono)
}

fn m_push_normal(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    push_style(object, ItemKind::Normal)
}

fn m_push_outline_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(
        object,
        ItemKind::OutlineColor(arg_color(args, 0, Color::new(0.0, 0.0, 0.0, 0.0))),
    )
}

fn m_push_outline_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(object, ItemKind::OutlineSize(arg_int(args, 0, 0)))
}

fn m_push_paragraph(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.push_paragraph(arg_int(args, 0, 0));
    Ok(Variant::Nil)
}

fn m_push_strikethrough(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(
        object,
        ItemKind::Strikethrough(arg_color(args, 0, Color::new(0.0, 0.0, 0.0, 0.0))),
    )
}

fn m_push_underline(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    push_style(
        object,
        ItemKind::Underline(arg_color(args, 0, Color::new(0.0, 0.0, 0.0, 0.0))),
    )
}

fn push_style(object: &mut Object, kind: ItemKind) -> Result<Variant, String> {
    state_mut(object)?.push_style(kind);
    Ok(Variant::Nil)
}

fn m_select_all(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.select_all();
    Ok(Variant::Nil)
}

fn m_get_parsed_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(GString::from_utf8(
        &state_of(object)?.parsed_text(),
    )))
}

fn m_get_total_character_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?.total_character_count() as i64
    ))
}

fn m_get_selected_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::String(GString::from_utf8(
        &state_of(object)?.selection_text(),
    )))
}

fn m_get_selection_from(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.selection_from))
}

fn m_get_selection_to(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.selection_to))
}

fn m_get_selection_line_offset(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let width = control_width(object);
    let state = state_of(object)?;
    if state.selection_from < 0 {
        return Ok(Variant::Float(-1.0));
    }
    let line = state.line_at_char(width, state.selection_from as usize);
    Ok(Variant::Float(f64::from(state.line_offset(width, line))))
}

fn m_get_content_height(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?
            .content_height(control_width(object))
            .round() as i64,
    ))
}

fn m_get_content_width(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?
            .content_width(control_width(object))
            .round() as i64,
    ))
}

fn m_get_line_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?.layout(control_width(object)).len() as i64,
    ))
}

fn m_get_line_height(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0).max(0) as usize;
    let lines = state_of(object)?.layout(control_width(object));
    Ok(Variant::Int(
        lines
            .get(line)
            .map(|line| line.height.round() as i64)
            .unwrap_or(0),
    ))
}

fn m_get_line_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0).max(0) as usize;
    let width = control_width(object);
    Ok(Variant::Float(f64::from(
        state_of(object)?.line_offset(width, line),
    )))
}

fn m_get_line_range(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line_index = arg_int(args, 0, 0).max(0) as usize;
    let width = control_width(object);
    let state = state_of(object)?;
    let lines = state.layout(width);
    let paragraphs = state.paragraphs();
    let Some(line) = lines.get(line_index) else {
        return Ok(Variant::Vector2i(Vector2i::ZERO));
    };
    let offset = paragraphs
        .get(line.paragraph)
        .map(|paragraph| paragraph.offset)
        .unwrap_or(0);
    Ok(Variant::Vector2i(Vector2i::new(
        (offset + line.start) as i32,
        (offset + line.end) as i32,
    )))
}

fn m_get_line_width(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let line = arg_int(args, 0, 0).max(0) as usize;
    let lines = state_of(object)?.layout(control_width(object));
    Ok(Variant::Int(
        lines
            .get(line)
            .map(|line| line.width.round() as i64)
            .unwrap_or(0),
    ))
}

fn m_get_paragraph_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.paragraphs().len() as i64))
}

fn m_get_paragraph_offset(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let paragraph = arg_int(args, 0, 0).max(0) as usize;
    let width = control_width(object);
    Ok(Variant::Float(f64::from(
        state_of(object)?.paragraph_offset(width, paragraph),
    )))
}

fn m_get_visible_line_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object)?.layout(control_width(object)).len() as i64,
    ))
}

fn m_get_visible_paragraph_count(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(state_of(object)?.paragraphs().len() as i64))
}

fn m_get_visible_content_rect(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let width = control_width(object);
    let state = state_of(object)?;
    Ok(Variant::Rect2i(Rect2i::new(
        Vector2i::ZERO,
        Vector2i::new(
            state.content_width(width).round() as i32,
            state.content_height(width).round() as i32,
        ),
    )))
}

fn m_get_character_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let character = arg_int(args, 0, 0).max(0) as usize;
    let width = control_width(object);
    Ok(Variant::Int(
        state_of(object)?.line_at_char(width, character) as i64,
    ))
}

fn m_get_character_paragraph(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let character = arg_int(args, 0, 0).max(0) as usize;
    Ok(Variant::Int(
        state_of(object)?.paragraph_at_char(character) as i64
    ))
}

fn m_get_rendered_font_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = state_of(object)?;
    Ok(Variant::Int(gui_text::FONT_SIZE))
}

fn m_is_finished(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = state_of(object)?;
    Ok(Variant::Bool(true))
}

fn m_is_ready(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = state_of(object)?;
    Ok(Variant::Bool(true))
}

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

fn m_gui_input(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(event) = args.first() else {
        return Ok(Variant::Nil);
    };
    let pressed = event_property(event, "pressed")
        .map(|value| value.as_bool())
        .unwrap_or(true);
    let button = event_property(event, "button_index")
        .map(|value| value.as_int())
        .unwrap_or(0);
    let position = match event_property(event, "position") {
        Some(Variant::Vector2(position)) => position,
        _ => return Ok(Variant::Nil),
    };
    let width = control_width(object);

    if button == 1 && pressed {
        let meta = state_of(object)?.meta_at(width, position.x, position.y);
        let character = state_of(object)?.char_at_position(width, position.x, position.y);
        {
            let state = state_mut(object)?;
            if state.selection_enabled {
                state.selection_from = character.unwrap_or(0) as i64;
                state.selection_to = state.selection_from;
            }
        }
        if let Some(meta) = meta {
            let _ = object.emit_signal("meta_clicked", &[meta]);
        }
        return Ok(Variant::Nil);
    }

    if button == 0 {
        let meta = state_of(object)?.meta_at(width, position.x, position.y);
        let previous = state_of(object)?.hovered_meta.clone();
        if previous != meta {
            if let Some(previous) = previous {
                let _ = object.emit_signal("meta_hover_ended", &[previous]);
            }
            if let Some(meta) = meta.clone() {
                let _ = object.emit_signal("meta_hover_started", &[meta]);
            }
            state_mut(object)?.hovered_meta = meta;
        }
        return Ok(Variant::Nil);
    }

    Ok(Variant::Nil)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    use bodot_core::math::Vector2;
    use bodot_core::variant::Callable;

    fn new_label() -> Arc<Mutex<Object>> {
        crate::init_bag_classes();
        Object::new("RichTextLabel").expect("RichTextLabel is registered")
    }

    fn set(label: &Arc<Mutex<Object>>, name: &str, value: Variant) {
        label.lock().unwrap().set(name, value);
    }

    fn call(label: &Arc<Mutex<Object>>, name: &str, args: &[Variant]) -> Variant {
        label.lock().unwrap().call(name, args).unwrap()
    }

    fn parsed(label: &Arc<Mutex<Object>>) -> String {
        match call(label, "get_parsed_text", &[]) {
            Variant::String(value) => value.to_string(),
            other => panic!("get_parsed_text returned {other:?}"),
        }
    }

    fn parse(label: &Arc<Mutex<Object>>, source: &str) {
        set(label, "text", Variant::String(GString::from_utf8(source)));
    }

    fn click(label: &Arc<Mutex<Object>>, position: Vector2) {
        let event = Object::new("InputEventMouseButton").unwrap();
        {
            let mut event = event.lock().unwrap();
            event.set("button_index", Variant::Int(1));
            event.set("pressed", Variant::Bool(true));
            event.set("position", Variant::Vector2(position));
        }
        let id = event.lock().unwrap().get_instance_id().get_id();
        call(label, "_gui_input", &[Variant::Object(id)]);
    }

    #[test]
    fn defaults_match_the_class_reference() {
        let _guard = crate::test_serial();
        let label = new_label();
        let object = label.lock().unwrap();
        assert_eq!(
            object.get("autowrap_mode"),
            Variant::Int(AUTOWRAP_WORD_SMART)
        );
        assert_eq!(object.get("bbcode_enabled"), Variant::Bool(false));
        assert_eq!(object.get("clip_contents"), Variant::Bool(true));
        assert_eq!(object.get("horizontal_alignment"), Variant::Int(0));
        assert_eq!(object.get("visible_characters"), Variant::Int(-1));
        assert_eq!(object.get("visible_ratio"), Variant::Float(1.0));
        assert_eq!(object.get("meta_underlined"), Variant::Bool(true));
        assert_eq!(object.get("tab_size"), Variant::Int(4));
    }

    #[test]
    fn bbcode_builds_typed_styles_and_parsed_text() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(&label, "bbcode_enabled", Variant::Bool(true));
        parse(
            &label,
            "[b]bold[/b] [i]italics[/i] [color=red]red[/color] [url=https://example.com]link[/url] [lb]x[rb]",
        );
        assert_eq!(parsed(&label), "bold italics red link [x]");
        let object = label.lock().unwrap();
        let state = object.state::<RichTextLabelState>().unwrap();
        let paragraphs = state.paragraphs();
        assert_eq!(paragraphs.len(), 1);
        assert!(paragraphs[0].runs[0].style.bold);
        assert_eq!(paragraphs[0].runs[0].text, "bold");
        assert!(paragraphs[0].runs[2].style.italics);
        assert_eq!(paragraphs[0].runs[4].style.color, Color::RED);
        assert_eq!(state.meta_spans().len(), 1);
    }

    #[test]
    fn nested_tags_and_malformed_tags_stay_stable() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(&label, "bbcode_enabled", Variant::Bool(true));
        parse(&label, "[b][i]both[/i][/b] [center]mid[/center]tail");
        assert_eq!(parsed(&label), "both midtail");
        {
            let object = label.lock().unwrap();
            let state = object.state::<RichTextLabelState>().unwrap();
            let paragraphs = state.paragraphs();
            assert_eq!(paragraphs.len(), 2);
            assert!(paragraphs[0].runs[0].style.bold);
            assert!(paragraphs[0].runs[0].style.italics);
            assert_eq!(paragraphs[1].alignment, 1);
        }

        parse(&label, "[b]bold[/i]tail[/b]");
        assert_eq!(parsed(&label), "bold[/i]tail");
        parse(&label, "[b]unclosed");
        assert_eq!(parsed(&label), "unclosed");
        parse(&label, "a [no-close");
        assert_eq!(parsed(&label), "a [no-close");
    }

    #[test]
    fn push_and_pop_keep_the_item_stack_balanced() {
        let _guard = crate::test_serial();
        let label = new_label();
        call(&label, "push_bold", &[]);
        call(
            &label,
            "add_text",
            &[Variant::String(GString::from_utf8("b"))],
        );
        call(&label, "push_italics", &[]);
        call(
            &label,
            "add_text",
            &[Variant::String(GString::from_utf8("i"))],
        );
        call(&label, "pop", &[]);
        call(&label, "pop", &[]);
        call(&label, "pop", &[]);
        call(
            &label,
            "add_text",
            &[Variant::String(GString::from_utf8("!"))],
        );
        assert_eq!(parsed(&label), "bi!");
        assert_eq!(
            label
                .lock()
                .unwrap()
                .state::<RichTextLabelState>()
                .unwrap()
                .current,
            0
        );

        call(&label, "push_context", &[]);
        call(
            &label,
            "add_text",
            &[Variant::String(GString::from_utf8("ctx"))],
        );
        call(&label, "pop_context", &[]);
        call(&label, "pop_all", &[]);
        assert_eq!(parsed(&label), "bi!ctx");
    }

    #[test]
    fn wrapping_uses_shaped_line_ranges() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(&label, "size", Variant::Vector2(Vector2::new(90.0, 200.0)));
        set(&label, "autowrap_mode", Variant::Int(AUTOWRAP_WORD));
        parse(&label, "one two three four five six seven eight");
        let count = match call(&label, "get_line_count", &[]) {
            Variant::Int(value) => value,
            other => panic!("line count returned {other:?}"),
        };
        assert!(count > 1, "expected wrapped lines, got {count}");
        for line in 0..count {
            let width = match call(&label, "get_line_width", &[Variant::Int(line)]) {
                Variant::Int(value) => value,
                other => panic!("line width returned {other:?}"),
            };
            assert!(width <= 90, "line {line} is {width}px wide");
        }
        let range = call(&label, "get_line_range", &[Variant::Int(0)]);
        assert!(matches!(range, Variant::Vector2i(_)));
        assert!(matches!(
            call(&label, "get_content_height", &[]),
            Variant::Int(value) if value > 0
        ));
    }

    #[test]
    fn meta_click_emits_the_url_and_clear_resets_content() {
        let _guard = crate::test_serial();
        let label = new_label();
        set(&label, "size", Variant::Vector2(Vector2::new(240.0, 100.0)));
        set(&label, "bbcode_enabled", Variant::Bool(true));
        parse(&label, "[url=https://example.com]link[/url]");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        label
            .lock()
            .unwrap()
            .connect(
                "meta_clicked",
                Callable::custom(move |args| {
                    if let Some(Variant::String(value)) = args.first() {
                        sink.lock().unwrap().push(value.to_string());
                    }
                    Variant::Nil
                }),
            )
            .unwrap();
        click(&label, Vector2::new(8.0, 5.0));
        assert_eq!(&*seen.lock().unwrap(), &["https://example.com".to_owned()]);

        call(&label, "select_all", &[]);
        assert_eq!(
            call(&label, "get_selected_text", &[]),
            Variant::String(GString::from_utf8("link"))
        );
        call(&label, "clear", &[]);
        assert_eq!(parsed(&label), "");
        assert_eq!(call(&label, "get_selection_from", &[]), Variant::Int(-1));
        assert_eq!(
            call(&label, "get_total_character_count", &[]),
            Variant::Int(0)
        );
    }

    #[test]
    fn visible_characters_truncate_layout_and_sync_ratio() {
        let _guard = crate::test_serial();
        let label = new_label();
        parse(&label, "abcdef");
        set(&label, "visible_characters", Variant::Int(3));
        assert_eq!(
            label.lock().unwrap().get("visible_ratio"),
            Variant::Float(0.5)
        );
        assert_eq!(
            call(&label, "get_line_range", &[Variant::Int(0)]),
            Variant::Vector2i(Vector2i::new(0, 3))
        );
        set(&label, "visible_ratio", Variant::Float(0.5));
        assert_eq!(
            label.lock().unwrap().get("visible_characters"),
            Variant::Int(3)
        );
        set(&label, "visible_ratio", Variant::Float(0.0));
        assert_eq!(call(&label, "get_line_count", &[]), Variant::Int(0));
        set(&label, "visible_characters", Variant::Int(-1));
        assert_eq!(call(&label, "get_line_count", &[]), Variant::Int(1));
    }

    #[test]
    fn paragraph_and_character_queries_cover_newlines() {
        let _guard = crate::test_serial();
        let label = new_label();
        parse(&label, "alpha\nbeta");
        assert_eq!(call(&label, "get_paragraph_count", &[]), Variant::Int(2));
        assert_eq!(
            call(&label, "get_character_paragraph", &[Variant::Int(0)]),
            Variant::Int(0)
        );
        assert_eq!(
            call(&label, "get_character_paragraph", &[Variant::Int(6)]),
            Variant::Int(1)
        );
        assert_eq!(
            call(&label, "get_character_line", &[Variant::Int(6)]),
            Variant::Int(1)
        );
        assert_eq!(
            call(&label, "get_total_character_count", &[]),
            Variant::Int(10)
        );
        assert_eq!(parsed(&label), "alpha\nbeta");
    }
}
