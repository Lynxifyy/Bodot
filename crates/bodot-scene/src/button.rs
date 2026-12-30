//! `BaseButton`, `Button`, `CheckBox` and `CheckButton`.
//!
//! Upstream: `scene/gui/base_button.cpp`, `button.cpp`, `check_box.cpp` and
//! `check_button.cpp`. The clickable state machine is real; theme drawing and
//! shortcut feedback belong to the renderer and are intentionally not faked.

use std::sync::OnceLock;

use bodot_core::object::{
    class_db, method, register_class, signal as signal_def, ClassInfo, Object, PropertyDef,
    PropertyInfo,
};
use bodot_core::string::GString;
use bodot_core::variant::{Variant, VariantType};

use crate::control::ControlState;

pub const DRAW_NORMAL: i64 = 0;
pub const DRAW_PRESSED: i64 = 1;
pub const DRAW_HOVER: i64 = 2;
pub const DRAW_DISABLED: i64 = 3;
pub const DRAW_HOVER_PRESSED: i64 = 4;

pub const ACTION_MODE_BUTTON_PRESS: i64 = 0;
pub const ACTION_MODE_BUTTON_RELEASE: i64 = 1;

pub const ALIGNMENT_LEFT: i64 = 0;
pub const ALIGNMENT_CENTER: i64 = 1;
pub const ALIGNMENT_RIGHT: i64 = 2;
pub const ALIGNMENT_FILL: i64 = 3;

#[derive(Clone, Debug)]
pub struct BaseButtonState {
    pub action_mode: i64,
    pub button_mask: i64,
    /// `None` keeps the class default (`true` for checks, `false` otherwise).
    pub toggle_mode: Option<bool>,
    pub disabled: bool,
    pub keep_pressed_outside: bool,
    pub shortcut_feedback: bool,
    pub shortcut_in_tooltip: bool,
    pub shortcut: Option<u64>,
    pub button_group: Option<u64>,
    pub pressed: bool,
    pub press_attempt: bool,
    pub pressing_inside: bool,
    pub pressed_down_with_focus: bool,
    pub hovering: bool,
    pub focus_mode: i64,
}

impl Default for BaseButtonState {
    fn default() -> Self {
        Self {
            action_mode: ACTION_MODE_BUTTON_RELEASE,
            button_mask: 1,
            toggle_mode: None,
            disabled: false,
            keep_pressed_outside: false,
            shortcut_feedback: true,
            shortcut_in_tooltip: true,
            shortcut: None,
            button_group: None,
            pressed: false,
            press_attempt: false,
            pressing_inside: false,
            pressed_down_with_focus: false,
            hovering: false,
            focus_mode: 2,
        }
    }
}

impl BaseButtonState {
    pub fn toggle_mode(&self) -> bool {
        self.toggle_mode.unwrap_or(false)
    }

    pub fn draw_mode(&self, toggle_mode: bool) -> i64 {
        if self.disabled {
            return DRAW_DISABLED;
        }
        if !self.press_attempt && self.hovering {
            return if self.pressed {
                DRAW_HOVER_PRESSED
            } else {
                DRAW_HOVER
            };
        }
        let pressing = if self.press_attempt {
            let inside = self.pressing_inside || self.keep_pressed_outside;
            if self.pressed && toggle_mode {
                !inside
            } else {
                inside
            }
        } else {
            self.pressed
        };
        if pressing {
            DRAW_PRESSED
        } else {
            DRAW_NORMAL
        }
    }
}

#[derive(Clone, Debug)]
pub struct ButtonState {
    pub alignment: i64,
    pub autowrap_mode: i64,
    pub autowrap_trim_flags: i64,
    pub clip_text: bool,
    pub expand_icon: bool,
    pub flat: bool,
    pub icon: Option<u64>,
    pub icon_alignment: i64,
    pub language: String,
    pub text: String,
    pub text_direction: i64,
    pub text_overrun_behavior: i64,
    pub vertical_icon_alignment: i64,
}

impl Default for ButtonState {
    fn default() -> Self {
        Self {
            alignment: ALIGNMENT_CENTER,
            autowrap_mode: 0,
            autowrap_trim_flags: 128,
            clip_text: false,
            expand_icon: false,
            flat: false,
            icon: None,
            icon_alignment: ALIGNMENT_LEFT,
            language: String::new(),
            text: String::new(),
            text_direction: 0,
            text_overrun_behavior: 0,
            vertical_icon_alignment: 1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CheckState {
    pub alignment: i64,
}

impl Default for CheckState {
    fn default() -> Self {
        Self {
            alignment: ALIGNMENT_LEFT,
        }
    }
}

pub fn init_button_classes() {
    crate::control::init_control_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("BaseButton") {
            return;
        }
        register_base_button();
        register_button();
        register_check_box();
        register_check_button();
    });
}

fn register_base_button() {
    let mut builder = ClassInfo::new("BaseButton", Some("Control"))
        .constructor(|| Box::new(BaseButtonState::default()))
        .method(method("_pressed", &[], VariantType::Nil, m_pressed))
        .method(method(
            "_toggled",
            &[("toggled_on", VariantType::Bool)],
            VariantType::Nil,
            m_toggled,
        ))
        .method(method(
            "get_draw_mode",
            &[],
            VariantType::Int,
            m_get_draw_mode,
        ))
        .method(method("is_hovered", &[], VariantType::Bool, m_is_hovered))
        .method(method("press", &[], VariantType::Nil, m_press))
        .method(method(
            "set_pressed_no_signal",
            &[("pressed", VariantType::Bool)],
            VariantType::Nil,
            m_set_pressed_no_signal,
        ))
        .signal(signal_def("button_down", &[]))
        .signal(signal_def("button_up", &[]))
        .signal(signal_def("pressed", &[]))
        .signal(signal_def("toggled", &[("toggled_on", VariantType::Bool)]));
    for (name, value) in [
        ("DRAW_NORMAL", DRAW_NORMAL),
        ("DRAW_PRESSED", DRAW_PRESSED),
        ("DRAW_HOVER", DRAW_HOVER),
        ("DRAW_DISABLED", DRAW_DISABLED),
        ("DRAW_HOVER_PRESSED", DRAW_HOVER_PRESSED),
        ("ACTION_MODE_BUTTON_PRESS", ACTION_MODE_BUTTON_PRESS),
        ("ACTION_MODE_BUTTON_RELEASE", ACTION_MODE_BUTTON_RELEASE),
    ] {
        builder = builder.constant(name, value);
    }
    builder = builder
        .property(prop(
            "action_mode",
            VariantType::Int,
            g_action_mode,
            s_action_mode,
            Variant::Int(ACTION_MODE_BUTTON_RELEASE),
        ))
        .property(prop(
            "button_group",
            VariantType::Object,
            g_button_group,
            s_button_group,
            Variant::Nil,
        ))
        .property(prop(
            "button_mask",
            VariantType::Int,
            g_button_mask,
            s_button_mask,
            Variant::Int(1),
        ))
        .property(prop(
            "button_pressed",
            VariantType::Bool,
            g_button_pressed,
            s_button_pressed,
            Variant::Bool(false),
        ))
        .property(prop(
            "disabled",
            VariantType::Bool,
            g_disabled,
            s_disabled,
            Variant::Bool(false),
        ))
        .property(prop(
            "focus_mode",
            VariantType::Int,
            g_focus_mode,
            s_focus_mode,
            Variant::Int(2),
        ))
        .property(prop(
            "keep_pressed_outside",
            VariantType::Bool,
            g_keep_pressed_outside,
            s_keep_pressed_outside,
            Variant::Bool(false),
        ))
        .property(prop(
            "shortcut",
            VariantType::Object,
            g_shortcut,
            s_shortcut,
            Variant::Nil,
        ))
        .property(prop(
            "shortcut_feedback",
            VariantType::Bool,
            g_shortcut_feedback,
            s_shortcut_feedback,
            Variant::Bool(true),
        ))
        .property(prop(
            "shortcut_in_tooltip",
            VariantType::Bool,
            g_shortcut_in_tooltip,
            s_shortcut_in_tooltip,
            Variant::Bool(true),
        ))
        .property(prop(
            "toggle_mode",
            VariantType::Bool,
            g_toggle_mode,
            s_toggle_mode,
            Variant::Bool(false),
        ));
    register_class(builder).expect("BaseButton registration");
}

fn register_button() {
    let mut builder = ClassInfo::new("Button", Some("BaseButton"))
        .constructor(|| Box::new(ButtonState::default()));
    builder = builder
        .property(prop(
            "alignment",
            VariantType::Int,
            g_alignment,
            s_alignment,
            Variant::Int(ALIGNMENT_CENTER),
        ))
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
            g_autowrap_trim_flags,
            s_autowrap_trim_flags,
            Variant::Int(128),
        ))
        .property(prop(
            "clip_text",
            VariantType::Bool,
            g_clip_text,
            s_clip_text,
            Variant::Bool(false),
        ))
        .property(prop(
            "expand_icon",
            VariantType::Bool,
            g_expand_icon,
            s_expand_icon,
            Variant::Bool(false),
        ))
        .property(prop(
            "flat",
            VariantType::Bool,
            g_flat,
            s_flat,
            Variant::Bool(false),
        ))
        .property(prop(
            "icon",
            VariantType::Object,
            g_icon,
            s_icon,
            Variant::Nil,
        ))
        .property(prop(
            "icon_alignment",
            VariantType::Int,
            g_icon_alignment,
            s_icon_alignment,
            Variant::Int(ALIGNMENT_LEFT),
        ))
        .property(prop(
            "language",
            VariantType::String,
            g_language,
            s_language,
            Variant::String(GString::from_utf8("")),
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
            g_text_overrun,
            s_text_overrun,
            Variant::Int(0),
        ))
        .property(prop(
            "vertical_icon_alignment",
            VariantType::Int,
            g_vertical_icon_alignment,
            s_vertical_icon_alignment,
            Variant::Int(1),
        ));
    register_class(builder).expect("Button registration");
}

fn register_check_box() {
    let builder = ClassInfo::new("CheckBox", Some("Button"))
        .constructor(|| Box::new(CheckState::default()))
        .property(prop(
            "alignment",
            VariantType::Int,
            g_check_alignment,
            s_check_alignment,
            Variant::Int(ALIGNMENT_LEFT),
        ))
        .property(prop(
            "toggle_mode",
            VariantType::Bool,
            g_toggle_mode,
            s_toggle_mode,
            Variant::Bool(true),
        ));
    register_class(builder).expect("CheckBox registration");
}

fn register_check_button() {
    let builder = ClassInfo::new("CheckButton", Some("Button"))
        .constructor(|| Box::new(CheckState::default()))
        .property(prop(
            "alignment",
            VariantType::Int,
            g_check_alignment,
            s_check_alignment,
            Variant::Int(ALIGNMENT_LEFT),
        ))
        .property(prop(
            "toggle_mode",
            VariantType::Bool,
            g_toggle_mode,
            s_toggle_mode,
            Variant::Bool(true),
        ));
    register_class(builder).expect("CheckButton registration");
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

fn base(object: &Object) -> Result<&BaseButtonState, String> {
    object
        .state::<BaseButtonState>()
        .ok_or_else(|| "BaseButton state is missing".to_string())
}

fn base_mut(object: &mut Object) -> Result<&mut BaseButtonState, String> {
    object
        .state_mut::<BaseButtonState>()
        .ok_or_else(|| "BaseButton state is missing".to_string())
}

fn button(object: &Object) -> Result<&ButtonState, String> {
    object
        .state::<ButtonState>()
        .ok_or_else(|| "Button state is missing".to_string())
}

fn button_mut(object: &mut Object) -> Result<&mut ButtonState, String> {
    object
        .state_mut::<ButtonState>()
        .ok_or_else(|| "Button state is missing".to_string())
}

fn check(object: &Object) -> Result<&CheckState, String> {
    object
        .state::<CheckState>()
        .ok_or_else(|| "CheckBox state is missing".to_string())
}

fn check_mut(object: &mut Object) -> Result<&mut CheckState, String> {
    object
        .state_mut::<CheckState>()
        .ok_or_else(|| "CheckBox state is missing".to_string())
}

fn is_toggle_mode(object: &Object) -> bool {
    base(object)
        .ok()
        .and_then(|state| state.toggle_mode)
        .unwrap_or_else(|| object.is_class("CheckBox") || object.is_class("CheckButton"))
}

fn is_pressed(object: &Object) -> bool {
    base(object)
        .map(|state| {
            if is_toggle_mode(object) {
                state.pressed
            } else {
                state.press_attempt
            }
        })
        .unwrap_or(false)
}

fn set_pressed_value(object: &mut Object, value: bool, signal: bool) {
    if !is_toggle_mode(object) {
        return;
    }
    let changed = {
        let Ok(state) = base_mut(object) else {
            return;
        };
        if state.pressed == value {
            return;
        }
        state.pressed = value;
        true
    };
    if signal && changed {
        let _ = object.call("_toggled", &[Variant::Bool(value)]);
    }
}

fn set_focus_mode(object: &mut Object, value: i64) {
    if let Ok(state) = base_mut(object) {
        state.focus_mode = value;
    }
    if let Some(control) = object.state_mut::<ControlState>() {
        control.focus_mode = value;
    }
}

fn m_pressed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = object.emit_signal("pressed", &[]);
    Ok(Variant::Nil)
}

fn m_toggled(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let toggled_on = args.first().map(Variant::as_bool).unwrap_or(false);
    let _ = object.emit_signal("toggled", &[Variant::Bool(toggled_on)]);
    Ok(Variant::Nil)
}

fn m_get_draw_mode(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let toggle = is_toggle_mode(object);
    Ok(Variant::Int(base(object)?.draw_mode(toggle)))
}

fn m_is_hovered(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(base(object)?.hovering))
}

fn m_press(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let toggle = is_toggle_mode(object);
    let disabled = base(object)?.disabled;
    if disabled {
        return Ok(Variant::Nil);
    }
    let toggled_on = if toggle {
        let state = base_mut(object)?;
        state.pressed = !state.pressed;
        Some(state.pressed)
    } else {
        None
    };
    if let Some(on) = toggled_on {
        let _ = object.call("_toggled", &[Variant::Bool(on)]);
    }
    let _ = object.call("_pressed", &[]);
    Ok(Variant::Nil)
}

fn m_set_pressed_no_signal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_pressed_value(
        object,
        args.first().map(Variant::as_bool).unwrap_or(false),
        false,
    );
    Ok(Variant::Nil)
}

fn g_action_mode(object: &Object) -> Variant {
    base(object)
        .map(|state| Variant::Int(state.action_mode))
        .unwrap_or(Variant::Nil)
}

fn s_action_mode(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.action_mode = value.as_int();
    }
}

fn g_button_group(object: &Object) -> Variant {
    base(object)
        .ok()
        .and_then(|state| state.button_group)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil)
}

fn s_button_group(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.button_group = match value {
            Variant::Object(id) => Some(id),
            _ => None,
        };
    }
}

fn g_button_mask(object: &Object) -> Variant {
    base(object)
        .map(|state| Variant::Int(state.button_mask))
        .unwrap_or(Variant::Nil)
}

fn s_button_mask(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.button_mask = value.as_int();
    }
}

fn g_button_pressed(object: &Object) -> Variant {
    Variant::Bool(is_pressed(object))
}

fn s_button_pressed(object: &mut Object, value: Variant) {
    set_pressed_value(object, value.as_bool(), true);
}

fn g_disabled(object: &Object) -> Variant {
    base(object)
        .map(|state| Variant::Bool(state.disabled))
        .unwrap_or(Variant::Nil)
}

fn s_disabled(object: &mut Object, value: Variant) {
    let disabled = value.as_bool();
    let (was_down, toggle) = match base(object) {
        Ok(state) => (state.pressed_down_with_focus, is_toggle_mode(object)),
        Err(_) => (false, false),
    };
    if let Ok(state) = base_mut(object) {
        if state.disabled == disabled {
            return;
        }
        state.disabled = disabled;
        if disabled {
            if !toggle {
                state.pressed = false;
            }
            state.press_attempt = false;
            state.pressing_inside = false;
            state.pressed_down_with_focus = false;
        }
    }
    if disabled && was_down {
        let _ = object.emit_signal("button_up", &[]);
    }
}

fn g_focus_mode(object: &Object) -> Variant {
    base(object)
        .map(|state| Variant::Int(state.focus_mode))
        .unwrap_or(Variant::Nil)
}

fn s_focus_mode(object: &mut Object, value: Variant) {
    set_focus_mode(object, value.as_int());
}

fn g_keep_pressed_outside(object: &Object) -> Variant {
    base(object)
        .map(|state| Variant::Bool(state.keep_pressed_outside))
        .unwrap_or(Variant::Nil)
}

fn s_keep_pressed_outside(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.keep_pressed_outside = value.as_bool();
    }
}

fn g_shortcut(object: &Object) -> Variant {
    base(object)
        .ok()
        .and_then(|state| state.shortcut)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil)
}

fn s_shortcut(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.shortcut = match value {
            Variant::Object(id) => Some(id),
            _ => None,
        };
    }
}

fn g_shortcut_feedback(object: &Object) -> Variant {
    base(object)
        .map(|state| Variant::Bool(state.shortcut_feedback))
        .unwrap_or(Variant::Nil)
}

fn s_shortcut_feedback(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.shortcut_feedback = value.as_bool();
    }
}

fn g_shortcut_in_tooltip(object: &Object) -> Variant {
    base(object)
        .map(|state| Variant::Bool(state.shortcut_in_tooltip))
        .unwrap_or(Variant::Nil)
}

fn s_shortcut_in_tooltip(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.shortcut_in_tooltip = value.as_bool();
    }
}

fn g_toggle_mode(object: &Object) -> Variant {
    Variant::Bool(is_toggle_mode(object))
}

fn s_toggle_mode(object: &mut Object, value: Variant) {
    if let Ok(state) = base_mut(object) {
        state.toggle_mode = Some(value.as_bool());
    }
}

fn g_alignment(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Int(state.alignment))
        .unwrap_or(Variant::Nil)
}

fn s_alignment(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.alignment = value.as_int();
    }
}

fn g_autowrap_mode(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Int(state.autowrap_mode))
        .unwrap_or(Variant::Nil)
}

fn s_autowrap_mode(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.autowrap_mode = value.as_int();
    }
}

fn g_autowrap_trim_flags(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Int(state.autowrap_trim_flags))
        .unwrap_or(Variant::Nil)
}

fn s_autowrap_trim_flags(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.autowrap_trim_flags = value.as_int();
    }
}

fn g_clip_text(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Bool(state.clip_text))
        .unwrap_or(Variant::Nil)
}

fn s_clip_text(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.clip_text = value.as_bool();
    }
}

fn g_expand_icon(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Bool(state.expand_icon))
        .unwrap_or(Variant::Nil)
}

fn s_expand_icon(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.expand_icon = value.as_bool();
    }
}

fn g_flat(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Bool(state.flat))
        .unwrap_or(Variant::Nil)
}

fn s_flat(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.flat = value.as_bool();
    }
}

fn g_icon(object: &Object) -> Variant {
    button(object)
        .ok()
        .and_then(|state| state.icon)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil)
}

fn s_icon(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.icon = match value {
            Variant::Object(id) => Some(id),
            _ => None,
        };
    }
}

fn g_icon_alignment(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Int(state.icon_alignment))
        .unwrap_or(Variant::Nil)
}

fn s_icon_alignment(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.icon_alignment = value.as_int();
    }
}

fn g_language(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::String(GString::from_utf8(&state.language)))
        .unwrap_or(Variant::Nil)
}

fn s_language(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.language = value.to_string();
    }
}

fn g_text(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::String(GString::from_utf8(&state.text)))
        .unwrap_or(Variant::Nil)
}

fn s_text(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.text = value.to_string();
    }
}

fn g_text_direction(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Int(state.text_direction))
        .unwrap_or(Variant::Nil)
}

fn s_text_direction(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.text_direction = value.as_int();
    }
}

fn g_text_overrun(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Int(state.text_overrun_behavior))
        .unwrap_or(Variant::Nil)
}

fn s_text_overrun(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.text_overrun_behavior = value.as_int();
    }
}

fn g_vertical_icon_alignment(object: &Object) -> Variant {
    button(object)
        .map(|state| Variant::Int(state.vertical_icon_alignment))
        .unwrap_or(Variant::Nil)
}

fn s_vertical_icon_alignment(object: &mut Object, value: Variant) {
    if let Ok(state) = button_mut(object) {
        state.vertical_icon_alignment = value.as_int();
    }
}

fn g_check_alignment(object: &Object) -> Variant {
    check(object)
        .map(|state| Variant::Int(state.alignment))
        .unwrap_or(Variant::Nil)
}

fn s_check_alignment(object: &mut Object, value: Variant) {
    let alignment = value.as_int();
    if let Ok(state) = check_mut(object) {
        state.alignment = alignment;
    }
    if let Ok(state) = button_mut(object) {
        state.alignment = alignment;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use bodot_core::variant::Callable;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_button_classes();
        guard
    }

    fn call(object: &bodot_core::object::ObjectHandle, name: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(name, args).unwrap()
    }

    fn get(object: &bodot_core::object::ObjectHandle, name: &str) -> Variant {
        object.lock().unwrap().get(name)
    }

    fn set(object: &bodot_core::object::ObjectHandle, name: &str, value: Variant) {
        object.lock().unwrap().set(name, value);
    }

    #[test]
    fn defaults_and_constants_match_upstream() {
        let _guard = setup();
        let base = Object::new("BaseButton").unwrap();
        assert_eq!(get(&base, "action_mode"), Variant::Int(1));
        assert_eq!(get(&base, "button_mask"), Variant::Int(1));
        assert_eq!(get(&base, "focus_mode"), Variant::Int(2));
        assert_eq!(get(&base, "toggle_mode"), Variant::Bool(false));
        assert_eq!(get(&base, "button_pressed"), Variant::Bool(false));
        assert_eq!(get(&base, "shortcut_feedback"), Variant::Bool(true));

        let button = Object::new("Button").unwrap();
        assert_eq!(get(&button, "alignment"), Variant::Int(1));
        assert_eq!(get(&button, "autowrap_trim_flags"), Variant::Int(128));
        assert_eq!(get(&button, "vertical_icon_alignment"), Variant::Int(1));

        assert_eq!(
            class_db().constants_of("BaseButton"),
            vec![
                ("DRAW_NORMAL".into(), 0),
                ("DRAW_PRESSED".into(), 1),
                ("DRAW_HOVER".into(), 2),
                ("DRAW_DISABLED".into(), 3),
                ("DRAW_HOVER_PRESSED".into(), 4),
                ("ACTION_MODE_BUTTON_PRESS".into(), 0),
                ("ACTION_MODE_BUTTON_RELEASE".into(), 1),
            ]
        );
    }

    #[test]
    fn toggle_press_emits_signals_and_disabled_blocks_it() {
        let _guard = setup();
        let button = Object::new("Button").unwrap();
        let pressed = Arc::new(Mutex::new(Vec::new()));
        let toggled = Arc::new(Mutex::new(Vec::new()));
        let pressed_sink = pressed.clone();
        let toggled_sink = toggled.clone();
        {
            let object = button.lock().unwrap();
            object
                .connect(
                    "pressed",
                    Callable::custom(move |_| {
                        pressed_sink.lock().unwrap().push(true);
                        Variant::Nil
                    }),
                )
                .unwrap();
            object
                .connect(
                    "toggled",
                    Callable::custom(move |args| {
                        toggled_sink.lock().unwrap().push(args[0].as_bool());
                        Variant::Nil
                    }),
                )
                .unwrap();
        }
        set(&button, "toggle_mode", Variant::Bool(true));
        call(&button, "press", &[]);
        assert_eq!(get(&button, "button_pressed"), Variant::Bool(true));
        call(&button, "press", &[]);
        assert_eq!(get(&button, "button_pressed"), Variant::Bool(false));
        assert_eq!(&*pressed.lock().unwrap(), &[true, true]);
        assert_eq!(&*toggled.lock().unwrap(), &[true, false]);

        set(&button, "disabled", Variant::Bool(true));
        call(&button, "press", &[]);
        assert_eq!(get(&button, "button_pressed"), Variant::Bool(false));
        assert_eq!(&*pressed.lock().unwrap(), &[true, true]);
    }

    #[test]
    fn set_pressed_no_signal_updates_state_without_toggled() {
        let _guard = setup();
        let button = Object::new("Button").unwrap();
        let toggled = Arc::new(Mutex::new(0));
        let sink = toggled.clone();
        button
            .lock()
            .unwrap()
            .connect(
                "toggled",
                Callable::custom(move |_| {
                    *sink.lock().unwrap() += 1;
                    Variant::Nil
                }),
            )
            .unwrap();
        set(&button, "toggle_mode", Variant::Bool(true));
        call(&button, "set_pressed_no_signal", &[Variant::Bool(true)]);
        assert_eq!(get(&button, "button_pressed"), Variant::Bool(true));
        assert_eq!(*toggled.lock().unwrap(), 0);
        call(&button, "set_pressed_no_signal", &[Variant::Bool(false)]);
        assert_eq!(get(&button, "button_pressed"), Variant::Bool(false));
        assert_eq!(*toggled.lock().unwrap(), 0);
    }

    #[test]
    fn draw_mode_follows_hover_press_and_disabled() {
        let _guard = setup();
        let button = Object::new("Button").unwrap();
        assert_eq!(
            call(&button, "get_draw_mode", &[]),
            Variant::Int(DRAW_NORMAL)
        );
        {
            let mut object = button.lock().unwrap();
            object.state_mut::<BaseButtonState>().unwrap().hovering = true;
        }
        assert_eq!(
            call(&button, "get_draw_mode", &[]),
            Variant::Int(DRAW_HOVER)
        );
        set(&button, "disabled", Variant::Bool(true));
        assert_eq!(
            call(&button, "get_draw_mode", &[]),
            Variant::Int(DRAW_DISABLED)
        );
    }

    #[test]
    fn non_toggle_press_does_not_latch_button_pressed() {
        let _guard = setup();
        let button = Object::new("Button").unwrap();
        let pressed = Arc::new(Mutex::new(0));
        let sink = pressed.clone();
        button
            .lock()
            .unwrap()
            .connect(
                "pressed",
                Callable::custom(move |_| {
                    *sink.lock().unwrap() += 1;
                    Variant::Nil
                }),
            )
            .unwrap();
        call(&button, "press", &[]);
        call(&button, "press", &[]);
        assert_eq!(*pressed.lock().unwrap(), 2);
        assert_eq!(get(&button, "button_pressed"), Variant::Bool(false));
    }

    #[test]
    fn keep_pressed_outside_changes_the_draw_mode() {
        let _guard = setup();
        let button = Object::new("Button").unwrap();
        {
            let mut object = button.lock().unwrap();
            let state = object.state_mut::<BaseButtonState>().unwrap();
            state.press_attempt = true;
            state.pressing_inside = false;
        }
        assert_eq!(
            call(&button, "get_draw_mode", &[]),
            Variant::Int(DRAW_NORMAL)
        );
        set(&button, "keep_pressed_outside", Variant::Bool(true));
        assert_eq!(
            call(&button, "get_draw_mode", &[]),
            Variant::Int(DRAW_PRESSED)
        );
    }

    #[test]
    fn button_text_icon_and_flat_properties_round_trip() {
        let _guard = setup();
        let button = Object::new("Button").unwrap();
        set(
            &button,
            "text",
            Variant::String(GString::from_utf8("Launch")),
        );
        set(&button, "icon", Variant::Object(7));
        set(&button, "flat", Variant::Bool(true));
        set(&button, "clip_text", Variant::Bool(true));
        assert_eq!(
            get(&button, "text"),
            Variant::String(GString::from_utf8("Launch"))
        );
        assert_eq!(get(&button, "icon"), Variant::Object(7));
        assert_eq!(get(&button, "flat"), Variant::Bool(true));
        assert_eq!(get(&button, "clip_text"), Variant::Bool(true));
        set(&button, "icon", Variant::Nil);
        assert_eq!(get(&button, "icon"), Variant::Nil);
    }

    #[test]
    fn base_button_shortcut_and_group_ids_round_trip() {
        let _guard = setup();
        let button = Object::new("BaseButton").unwrap();
        set(&button, "shortcut", Variant::Object(11));
        set(&button, "button_group", Variant::Object(12));
        assert_eq!(get(&button, "shortcut"), Variant::Object(11));
        assert_eq!(get(&button, "button_group"), Variant::Object(12));
        set(&button, "button_group", Variant::Nil);
        assert_eq!(get(&button, "button_group"), Variant::Nil);
    }

    #[test]
    fn focus_mode_writes_the_control_state() {
        let _guard = setup();
        let button = Object::new("Button").unwrap();
        set(&button, "focus_mode", Variant::Int(0));
        let object = button.lock().unwrap();
        assert_eq!(object.state::<ControlState>().unwrap().focus_mode, 0);
    }

    #[test]
    fn check_classes_default_to_toggle_mode_and_left_alignment() {
        let _guard = setup();
        for class in ["CheckBox", "CheckButton"] {
            let check = Object::new(class).unwrap();
            assert_eq!(get(&check, "toggle_mode"), Variant::Bool(true));
            assert_eq!(get(&check, "alignment"), Variant::Int(0));
            set(&check, "alignment", Variant::Int(2));
            assert_eq!(get(&check, "alignment"), Variant::Int(2));
            assert!(check.lock().unwrap().is_class("Button"));
        }
        let check = Object::new("CheckBox").unwrap();
        set(&check, "toggle_mode", Variant::Bool(false));
        assert_eq!(get(&check, "toggle_mode"), Variant::Bool(false));
    }
}
