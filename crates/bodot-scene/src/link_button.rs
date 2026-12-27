//! `LinkButton`, a clickable text link.
//!
//! Upstream `scene/gui/link_button.cpp` derives from `BaseButton`, shapes one
//! `TextLine` and opens `uri` through `OS::shell_open` when pressed. Bodot keeps
//! the same public state and shaped minimum size. Opening a URI belongs to the
//! platform layer, so it is deliberately absent here rather than faked.

use std::sync::OnceLock;

use bodot_core::object::{class_db, register_class, ClassInfo, Object, PropertyDef, PropertyInfo};
use bodot_core::string::GString;
use bodot_core::variant::{Array, Variant, VariantType};

use crate::gui_text;

pub const UNDERLINE_MODE_ALWAYS: i64 = 0;
pub const UNDERLINE_MODE_ON_HOVER: i64 = 1;
pub const UNDERLINE_MODE_NEVER: i64 = 2;

#[derive(Clone, Debug)]
pub struct LinkButtonState {
    pub text: String,
    pub uri: String,
    pub language: String,
    pub text_direction: i64,
    pub structured_text_bidi_override: i64,
    pub structured_text_bidi_override_options: Array,
    pub text_overrun_behavior: i64,
    pub ellipsis_char: String,
    pub underline: i64,
    pub focus_mode: i64,
    pub mouse_default_cursor_shape: i64,
}

impl Default for LinkButtonState {
    fn default() -> Self {
        Self {
            text: String::new(),
            uri: String::new(),
            language: String::new(),
            text_direction: 0,
            structured_text_bidi_override: 0,
            structured_text_bidi_override_options: Array::new(),
            text_overrun_behavior: 0,
            ellipsis_char: "…".to_owned(),
            underline: UNDERLINE_MODE_ALWAYS,
            focus_mode: 3,
            mouse_default_cursor_shape: 2,
        }
    }
}

impl LinkButtonState {
    pub fn minimum_size(&self) -> (f32, f32) {
        if self.text.is_empty() {
            return (0.0, gui_text::line_height());
        }
        let width = if self.text_overrun_behavior == 0 {
            gui_text::text_width(&self.text)
        } else {
            0.0
        };
        (width, gui_text::measure(&self.text).height() as f32)
    }

    fn display_text(&self) -> String {
        self.text.clone()
    }
}

pub fn init_link_button_class() {
    crate::control::init_control_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("LinkButton") {
            return;
        }
        let mut builder = ClassInfo::new("LinkButton", Some("BaseButton"))
            .constructor(|| Box::new(LinkButtonState::default()))
            .property(prop(
                "ellipsis_char",
                VariantType::String,
                g_ellipsis_char,
                s_ellipsis_char,
                Variant::String(GString::from_utf8("…")),
            ))
            .property(prop(
                "focus_mode",
                VariantType::Int,
                g_focus_mode,
                s_focus_mode,
                Variant::Int(3),
            ))
            .property(prop(
                "language",
                VariantType::String,
                g_language,
                s_language,
                Variant::String(GString::from_utf8("")),
            ))
            .property(prop(
                "mouse_default_cursor_shape",
                VariantType::Int,
                g_cursor_shape,
                s_cursor_shape,
                Variant::Int(2),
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
                "underline",
                VariantType::Int,
                g_underline,
                s_underline,
                Variant::Int(UNDERLINE_MODE_ALWAYS),
            ))
            .property(prop(
                "uri",
                VariantType::String,
                g_uri,
                s_uri,
                Variant::String(GString::from_utf8("")),
            ))
            .method(bodot_core::object::method(
                "get_minimum_size",
                &[],
                VariantType::Vector2,
                m_minimum_size,
            ));
        for (name, value) in [
            ("UNDERLINE_MODE_ALWAYS", UNDERLINE_MODE_ALWAYS),
            ("UNDERLINE_MODE_ON_HOVER", UNDERLINE_MODE_ON_HOVER),
            ("UNDERLINE_MODE_NEVER", UNDERLINE_MODE_NEVER),
        ] {
            builder = builder.constant(name, value);
        }
        register_class(builder).expect("LinkButton registration");
    });
}

fn m_minimum_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let (width, height) = state_of(object)?.minimum_size();
    Ok(Variant::Vector2(bodot_core::math::Vector2::new(
        width, height,
    )))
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

fn state_of(object: &Object) -> Result<&LinkButtonState, String> {
    object
        .state::<LinkButtonState>()
        .ok_or_else(|| "LinkButton is missing its state".to_owned())
}

fn state_mut(object: &mut Object) -> Result<&mut LinkButtonState, String> {
    object
        .state_mut::<LinkButtonState>()
        .ok_or_else(|| "LinkButton is missing its state".to_owned())
}

fn g_text(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(&state.display_text())))
        .unwrap_or(Variant::Nil)
}
fn s_text(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.text = value.to_string();
    }
}

fn g_uri(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(&state.uri)))
        .unwrap_or(Variant::Nil)
}
fn s_uri(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.uri = value.to_string();
    }
}

fn g_language(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(&state.language)))
        .unwrap_or(Variant::Nil)
}
fn s_language(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.language = value.to_string();
    }
}

fn g_text_direction(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.text_direction))
        .unwrap_or(Variant::Nil)
}
fn s_text_direction(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.text_direction = value.as_int();
    }
}

fn g_bidi_override(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.structured_text_bidi_override))
        .unwrap_or(Variant::Nil)
}
fn s_bidi_override(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.structured_text_bidi_override = value.as_int();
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

fn g_overrun(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.text_overrun_behavior))
        .unwrap_or(Variant::Nil)
}
fn s_overrun(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.text_overrun_behavior = value.as_int();
    }
}

fn g_ellipsis_char(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::String(GString::from_utf8(&state.ellipsis_char)))
        .unwrap_or(Variant::Nil)
}
fn s_ellipsis_char(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.ellipsis_char = value.to_string().chars().take(1).collect();
    }
}

fn g_underline(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.underline))
        .unwrap_or(Variant::Nil)
}
fn s_underline(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.underline = value.as_int();
    }
}

fn g_focus_mode(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.focus_mode))
        .unwrap_or(Variant::Nil)
}
fn s_focus_mode(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.focus_mode = value.as_int();
    }
}

fn g_cursor_shape(object: &Object) -> Variant {
    state_of(object)
        .map(|state| Variant::Int(state.mouse_default_cursor_shape))
        .unwrap_or(Variant::Nil)
}
fn s_cursor_shape(object: &mut Object, value: Variant) {
    if let Ok(state) = state_mut(object) {
        state.mouse_default_cursor_shape = value.as_int();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn new_button() -> Arc<Mutex<Object>> {
        crate::init_bag_classes();
        Object::new("LinkButton").expect("LinkButton is registered")
    }

    fn call(button: &Arc<Mutex<Object>>, name: &str, args: &[Variant]) -> Variant {
        button.lock().unwrap().call(name, args).unwrap()
    }

    #[test]
    fn defaults_follow_upstream() {
        let _guard = crate::test_serial();
        let button = new_button();
        let object = button.lock().unwrap();
        assert_eq!(object.get("text"), Variant::String(GString::from_utf8("")));
        assert_eq!(
            object.get("ellipsis_char"),
            Variant::String(GString::from_utf8("…"))
        );
        assert_eq!(object.get("focus_mode"), Variant::Int(3));
        assert_eq!(object.get("mouse_default_cursor_shape"), Variant::Int(2));
        assert_eq!(object.get("underline"), Variant::Int(UNDERLINE_MODE_ALWAYS));
        assert_eq!(object.get("text_overrun_behavior"), Variant::Int(0));
    }

    #[test]
    fn text_drives_the_minimum_size_and_overrun_clears_the_width() {
        let _guard = crate::test_serial();
        let button = new_button();
        button
            .lock()
            .unwrap()
            .set("text", Variant::String(GString::from_utf8("Bodot link")));
        let size = match call(&button, "get_minimum_size", &[]) {
            Variant::Vector2(size) => size,
            other => panic!("expected Vector2, got {other:?}"),
        };
        assert!(size.x > 0.0);
        assert!(size.y > 0.0);

        button
            .lock()
            .unwrap()
            .set("text_overrun_behavior", Variant::Int(1));
        let clipped = match call(&button, "get_minimum_size", &[]) {
            Variant::Vector2(size) => size,
            other => panic!("expected Vector2, got {other:?}"),
        };
        assert_eq!(clipped.x, 0.0);
    }

    #[test]
    fn link_state_round_trips_every_property() {
        let _guard = crate::test_serial();
        let button = new_button();
        {
            let mut object = button.lock().unwrap();
            object.set(
                "uri",
                Variant::String(GString::from_utf8("https://godotengine.org")),
            );
            object.set("language", Variant::String(GString::from_utf8("fr")));
            object.set("underline", Variant::Int(UNDERLINE_MODE_ON_HOVER));
            object.set("text_direction", Variant::Int(2));
            object.set("ellipsis_char", Variant::String(GString::from_utf8("...")));
        }
        let object = button.lock().unwrap();
        assert_eq!(
            object.get("uri"),
            Variant::String(GString::from_utf8("https://godotengine.org"))
        );
        assert_eq!(
            object.get("language"),
            Variant::String(GString::from_utf8("fr"))
        );
        assert_eq!(object.get("underline"), Variant::Int(1));
        assert_eq!(object.get("text_direction"), Variant::Int(2));
        assert_eq!(
            object.get("ellipsis_char"),
            Variant::String(GString::from_utf8("."))
        );
    }
}
