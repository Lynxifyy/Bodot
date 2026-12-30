//! `Slider`, `HSlider` and `VSlider`.
//!
//! Upstream: `scene/gui/slider.cpp`. The range maths lives in [`crate::range`];
//! this module adds the slider's editing flags, ticks and drag lifecycle. The
//! actual pointer-to-ratio mapping is exposed as [`drag_to_ratio`] so the input
//! router can drive it without duplicating the value semantics.

use std::sync::OnceLock;

use bodot_core::object::{
    class_db, register_class, signal as signal_def, ClassInfo, Object, PropertyDef, PropertyInfo,
};
use bodot_core::variant::{Variant, VariantType};

use crate::control::ControlState;
use crate::range::RangeState;

pub const TICK_POSITION_BOTTOM_RIGHT: i64 = 0;
pub const TICK_POSITION_TOP_LEFT: i64 = 1;
pub const TICK_POSITION_BOTH: i64 = 2;
pub const TICK_POSITION_CENTER: i64 = 3;

pub const ORIENTATION_HORIZONTAL: i64 = 0;
pub const ORIENTATION_VERTICAL: i64 = 1;

#[derive(Clone, Debug)]
pub struct SliderState {
    pub custom_step: f64,
    pub tick_count: i64,
    pub ticks_on_borders: bool,
    pub ticks_position: i64,
    pub editable: bool,
    pub scrollable: bool,
    pub focus_mode: i64,
    pub orientation: Option<i64>,
    pub grab_active: bool,
    pub grab_value_before: f64,
    pub mouse_inside: bool,
}

impl Default for SliderState {
    fn default() -> Self {
        Self {
            custom_step: -1.0,
            tick_count: 0,
            ticks_on_borders: false,
            ticks_position: TICK_POSITION_BOTTOM_RIGHT,
            editable: true,
            scrollable: true,
            focus_mode: 2,
            orientation: None,
            grab_active: false,
            grab_value_before: 0.0,
            mouse_inside: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct VSliderState {
    pub size_flags_horizontal: i64,
    pub size_flags_vertical: i64,
}

impl Default for VSliderState {
    fn default() -> Self {
        Self {
            size_flags_horizontal: 0,
            size_flags_vertical: 1,
        }
    }
}

pub fn init_slider_classes() {
    crate::range::init_range_classes();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("Slider") {
            return;
        }
        register_slider();
        register_h_slider();
        register_v_slider();
    });
}

fn register_slider() {
    let mut builder = ClassInfo::new("Slider", Some("Range"))
        .constructor(|| Box::new(SliderState::default()))
        .signal(signal_def(
            "drag_ended",
            &[("value_changed", VariantType::Bool)],
        ))
        .signal(signal_def("drag_started", &[]));
    for (name, value) in [
        ("TICK_POSITION_BOTTOM_RIGHT", TICK_POSITION_BOTTOM_RIGHT),
        ("TICK_POSITION_TOP_LEFT", TICK_POSITION_TOP_LEFT),
        ("TICK_POSITION_BOTH", TICK_POSITION_BOTH),
        ("TICK_POSITION_CENTER", TICK_POSITION_CENTER),
    ] {
        builder = builder.constant(name, value);
    }
    builder = builder
        .property(prop(
            "editable",
            VariantType::Bool,
            g_editable,
            s_editable,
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
            "scrollable",
            VariantType::Bool,
            g_scrollable,
            s_scrollable,
            Variant::Bool(true),
        ))
        .property(prop(
            "step",
            VariantType::Float,
            g_step,
            s_step,
            Variant::Float(1.0),
        ))
        .property(prop(
            "tick_count",
            VariantType::Int,
            g_tick_count,
            s_tick_count,
            Variant::Int(0),
        ))
        .property(prop(
            "ticks_on_borders",
            VariantType::Bool,
            g_ticks_on_borders,
            s_ticks_on_borders,
            Variant::Bool(false),
        ))
        .property(prop(
            "ticks_position",
            VariantType::Int,
            g_ticks_position,
            s_ticks_position,
            Variant::Int(TICK_POSITION_BOTTOM_RIGHT),
        ));
    register_class(builder).expect("Slider registration");
}

fn register_h_slider() {
    let builder = ClassInfo::new("HSlider", Some("Slider")).constructor(|| Box::new(()));
    register_class(builder).expect("HSlider registration");
}

fn register_v_slider() {
    let builder = ClassInfo::new("VSlider", Some("Slider"))
        .constructor(|| Box::new(VSliderState::default()))
        .property(prop(
            "size_flags_horizontal",
            VariantType::Int,
            g_v_size_flags_horizontal,
            s_v_size_flags_horizontal,
            Variant::Int(0),
        ))
        .property(prop(
            "size_flags_vertical",
            VariantType::Int,
            g_v_size_flags_vertical,
            s_v_size_flags_vertical,
            Variant::Int(1),
        ));
    register_class(builder).expect("VSlider registration");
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

fn slider(object: &Object) -> Result<&SliderState, String> {
    object
        .state::<SliderState>()
        .ok_or_else(|| "Slider state is missing".to_string())
}

fn slider_mut(object: &mut Object) -> Result<&mut SliderState, String> {
    object
        .state_mut::<SliderState>()
        .ok_or_else(|| "Slider state is missing".to_string())
}

fn v_slider(object: &Object) -> Result<&VSliderState, String> {
    object
        .state::<VSliderState>()
        .ok_or_else(|| "VSlider state is missing".to_string())
}

fn v_slider_mut(object: &mut Object) -> Result<&mut VSliderState, String> {
    object
        .state_mut::<VSliderState>()
        .ok_or_else(|| "VSlider state is missing".to_string())
}

pub fn orientation(object: &Object) -> i64 {
    slider(object)
        .ok()
        .and_then(|state| state.orientation)
        .unwrap_or_else(|| {
            if object.is_class("HSlider") {
                ORIENTATION_HORIZONTAL
            } else {
                ORIENTATION_VERTICAL
            }
        })
}

fn range_step(object: &Object) -> Option<f64> {
    let state = object.state::<RangeState>()?;
    let shared = state
        .shared
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    Some(if shared.step_explicit {
        shared.step
    } else {
        1.0
    })
}

fn set_range_step(object: &mut Object, value: f64) {
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    let shared = state.shared.clone();
    if let Ok(mut shared) = shared.lock() {
        shared.step = value;
        shared.step_explicit = true;
    }
    let _ = object.emit_signal("changed", &[]);
}

pub fn begin_drag(object: &mut Object) {
    let Ok(state) = slider(object) else {
        return;
    };
    if !state.editable {
        return;
    }
    let value = object.get("value").as_float();
    if let Ok(state) = slider_mut(object) {
        if state.grab_active {
            return;
        }
        state.grab_active = true;
        state.grab_value_before = value;
    }
    let _ = object.emit_signal("drag_started", &[]);
}

pub fn end_drag(object: &mut Object) {
    let before = match slider(object) {
        Ok(state) if state.grab_active => state.grab_value_before,
        _ => return,
    };
    let value = object.get("value").as_float();
    if let Ok(state) = slider_mut(object) {
        state.grab_active = false;
    }
    let _ = object.emit_signal("drag_ended", &[Variant::Bool(value != before)]);
}

pub fn drag_to_ratio(object: &mut Object, ratio: f64) {
    let Ok(state) = slider(object) else {
        return;
    };
    if !state.editable {
        return;
    }
    object.set("ratio", Variant::Float(ratio.clamp(0.0, 1.0)));
}

fn g_editable(object: &Object) -> Variant {
    slider(object)
        .map(|state| Variant::Bool(state.editable))
        .unwrap_or(Variant::Nil)
}

fn s_editable(object: &mut Object, value: Variant) {
    let editable = value.as_bool();
    if let Ok(state) = slider_mut(object) {
        state.editable = editable;
        if !editable {
            state.grab_active = false;
        }
    }
}

fn g_focus_mode(object: &Object) -> Variant {
    slider(object)
        .map(|state| Variant::Int(state.focus_mode))
        .unwrap_or(Variant::Nil)
}

fn s_focus_mode(object: &mut Object, value: Variant) {
    let focus = value.as_int();
    if let Ok(state) = slider_mut(object) {
        state.focus_mode = focus;
    }
    if let Some(control) = object.state_mut::<ControlState>() {
        control.focus_mode = focus;
    }
}

fn g_scrollable(object: &Object) -> Variant {
    slider(object)
        .map(|state| Variant::Bool(state.scrollable))
        .unwrap_or(Variant::Nil)
}

fn s_scrollable(object: &mut Object, value: Variant) {
    if let Ok(state) = slider_mut(object) {
        state.scrollable = value.as_bool();
    }
}

fn g_step(object: &Object) -> Variant {
    range_step(object)
        .map(Variant::Float)
        .unwrap_or(Variant::Nil)
}

fn s_step(object: &mut Object, value: Variant) {
    set_range_step(object, value.as_float());
}

fn g_tick_count(object: &Object) -> Variant {
    slider(object)
        .map(|state| Variant::Int(state.tick_count))
        .unwrap_or(Variant::Nil)
}

fn s_tick_count(object: &mut Object, value: Variant) {
    if let Ok(state) = slider_mut(object) {
        state.tick_count = value.as_int().max(0);
    }
}

fn g_ticks_on_borders(object: &Object) -> Variant {
    slider(object)
        .map(|state| Variant::Bool(state.ticks_on_borders))
        .unwrap_or(Variant::Nil)
}

fn s_ticks_on_borders(object: &mut Object, value: Variant) {
    if let Ok(state) = slider_mut(object) {
        state.ticks_on_borders = value.as_bool();
    }
}

fn g_ticks_position(object: &Object) -> Variant {
    slider(object)
        .map(|state| Variant::Int(state.ticks_position))
        .unwrap_or(Variant::Nil)
}

fn s_ticks_position(object: &mut Object, value: Variant) {
    if let Ok(state) = slider_mut(object) {
        state.ticks_position = value.as_int();
    }
}

fn g_v_size_flags_horizontal(object: &Object) -> Variant {
    v_slider(object)
        .map(|state| Variant::Int(state.size_flags_horizontal))
        .unwrap_or(Variant::Nil)
}

fn s_v_size_flags_horizontal(object: &mut Object, value: Variant) {
    let flags = value.as_int();
    if let Ok(state) = v_slider_mut(object) {
        state.size_flags_horizontal = flags;
    }
    if let Some(control) = object.state_mut::<ControlState>() {
        control.size_flags_horizontal = flags;
    }
}

fn g_v_size_flags_vertical(object: &Object) -> Variant {
    v_slider(object)
        .map(|state| Variant::Int(state.size_flags_vertical))
        .unwrap_or(Variant::Nil)
}

fn s_v_size_flags_vertical(object: &mut Object, value: Variant) {
    let flags = value.as_int();
    if let Ok(state) = v_slider_mut(object) {
        state.size_flags_vertical = flags;
    }
    if let Some(control) = object.state_mut::<ControlState>() {
        control.size_flags_vertical = flags;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use bodot_core::object::ObjectHandle;
    use bodot_core::variant::Callable;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_slider_classes();
        guard
    }

    fn get(object: &ObjectHandle, name: &str) -> Variant {
        object.lock().unwrap().get(name)
    }

    fn set(object: &ObjectHandle, name: &str, value: Variant) {
        object.lock().unwrap().set(name, value);
    }

    #[test]
    fn slider_defaults_and_orientation() {
        let _guard = setup();
        let slider = Object::new("Slider").unwrap();
        assert_eq!(get(&slider, "step"), Variant::Float(1.0));
        assert_eq!(get(&slider, "focus_mode"), Variant::Int(2));
        assert_eq!(get(&slider, "editable"), Variant::Bool(true));
        assert_eq!(get(&slider, "scrollable"), Variant::Bool(true));
        assert_eq!(get(&slider, "tick_count"), Variant::Int(0));
        assert_eq!(get(&slider, "ticks_position"), Variant::Int(0));
        assert_eq!(orientation(&slider.lock().unwrap()), ORIENTATION_VERTICAL);

        let horizontal = Object::new("HSlider").unwrap();
        assert_eq!(
            orientation(&horizontal.lock().unwrap()),
            ORIENTATION_HORIZONTAL
        );
        assert_eq!(get(&horizontal, "step"), Variant::Float(1.0));
        let vertical = Object::new("VSlider").unwrap();
        assert_eq!(orientation(&vertical.lock().unwrap()), ORIENTATION_VERTICAL);
        assert_eq!(get(&vertical, "size_flags_horizontal"), Variant::Int(0));
        assert_eq!(get(&vertical, "size_flags_vertical"), Variant::Int(1));
    }

    #[test]
    fn slider_values_snap_to_its_default_step() {
        let _guard = setup();
        let slider = Object::new("HSlider").unwrap();
        set(&slider, "value", Variant::Float(2.6));
        assert_eq!(get(&slider, "value"), Variant::Float(3.0));
        set(&slider, "step", Variant::Float(0.5));
        set(&slider, "value", Variant::Float(2.6));
        assert_eq!(get(&slider, "value"), Variant::Float(2.5));
    }

    #[test]
    fn ticks_and_editing_flags_round_trip() {
        let _guard = setup();
        let slider = Object::new("VSlider").unwrap();
        set(&slider, "tick_count", Variant::Int(8));
        set(&slider, "ticks_on_borders", Variant::Bool(true));
        set(
            &slider,
            "ticks_position",
            Variant::Int(TICK_POSITION_CENTER),
        );
        set(&slider, "editable", Variant::Bool(false));
        assert_eq!(get(&slider, "tick_count"), Variant::Int(8));
        assert_eq!(get(&slider, "ticks_on_borders"), Variant::Bool(true));
        assert_eq!(get(&slider, "ticks_position"), Variant::Int(3));
        assert_eq!(get(&slider, "editable"), Variant::Bool(false));
        set(&slider, "tick_count", Variant::Int(-4));
        assert_eq!(get(&slider, "tick_count"), Variant::Int(0));
    }

    #[test]
    fn step_property_writes_the_shared_range_state() {
        let _guard = setup();
        let slider = Object::new("HSlider").unwrap();
        set(&slider, "step", Variant::Float(0.25));
        set(&slider, "value", Variant::Float(2.6));
        assert_eq!(get(&slider, "value"), Variant::Float(2.5));
        let object = slider.lock().unwrap();
        let range = object.state::<RangeState>().unwrap();
        let shared = range.shared.lock().unwrap();
        assert!(shared.step_explicit);
        assert_eq!(shared.step, 0.25);
    }

    #[test]
    fn drag_to_ratio_clamps_and_editable_blocks_it() {
        let _guard = setup();
        let slider = Object::new("HSlider").unwrap();
        set(&slider, "editable", Variant::Bool(false));
        drag_to_ratio(&mut slider.lock().unwrap(), 0.5);
        assert_eq!(get(&slider, "value"), Variant::Float(0.0));
        set(&slider, "editable", Variant::Bool(true));
        drag_to_ratio(&mut slider.lock().unwrap(), 2.0);
        assert_eq!(get(&slider, "value"), Variant::Float(100.0));
    }

    #[test]
    fn v_slider_flags_write_the_control_state() {
        let _guard = setup();
        let slider = Object::new("VSlider").unwrap();
        set(&slider, "size_flags_horizontal", Variant::Int(3));
        set(&slider, "size_flags_vertical", Variant::Int(2));
        let object = slider.lock().unwrap();
        let state = object.state::<VSliderState>().unwrap();
        assert_eq!(state.size_flags_horizontal, 3);
        assert_eq!(state.size_flags_vertical, 2);
        let control = object.state::<ControlState>().unwrap();
        assert_eq!(control.size_flags_horizontal, 3);
        assert_eq!(control.size_flags_vertical, 2);
    }

    #[test]
    fn h_slider_inherits_the_base_slider_state() {
        let _guard = setup();
        let slider = Object::new("HSlider").unwrap();
        set(&slider, "editable", Variant::Bool(false));
        set(&slider, "tick_count", Variant::Int(4));
        assert_eq!(get(&slider, "editable"), Variant::Bool(false));
        assert_eq!(get(&slider, "tick_count"), Variant::Int(4));
    }

    #[test]
    fn drag_lifecycle_reports_whether_value_changed() {
        let _guard = setup();
        let slider = Object::new("HSlider").unwrap();
        let started = Arc::new(Mutex::new(0));
        let ended = Arc::new(Mutex::new(Vec::new()));
        let started_sink = started.clone();
        let ended_sink = ended.clone();
        {
            let object = slider.lock().unwrap();
            object
                .connect(
                    "drag_started",
                    Callable::custom(move |_| {
                        *started_sink.lock().unwrap() += 1;
                        Variant::Nil
                    }),
                )
                .unwrap();
            object
                .connect(
                    "drag_ended",
                    Callable::custom(move |args| {
                        ended_sink.lock().unwrap().push(args[0].as_bool());
                        Variant::Nil
                    }),
                )
                .unwrap();
        }
        begin_drag(&mut slider.lock().unwrap());
        drag_to_ratio(&mut slider.lock().unwrap(), 0.25);
        end_drag(&mut slider.lock().unwrap());
        assert_eq!(*started.lock().unwrap(), 1);
        assert_eq!(&*ended.lock().unwrap(), &[true]);
        begin_drag(&mut slider.lock().unwrap());
        end_drag(&mut slider.lock().unwrap());
        assert_eq!(&*ended.lock().unwrap(), &[true, false]);

        set(&slider, "editable", Variant::Bool(false));
        begin_drag(&mut slider.lock().unwrap());
        end_drag(&mut slider.lock().unwrap());
        assert_eq!(*started.lock().unwrap(), 2);
        assert_eq!(&*ended.lock().unwrap(), &[true, false]);
    }
}
