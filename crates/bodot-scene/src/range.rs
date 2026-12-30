//! `Range` and `ProgressBar`.
//!
//! Upstream: `scene/gui/range.cpp` and `scene/gui/progress_bar.cpp`. The shared
//! range values use an `Arc<Mutex<_>>`, mirroring `Range::Shared`: `share()`
//! makes two controls observe the same min/max/value/step/page state.
//!
//! Bodot emits `value_changed` even when the node is outside the scene tree.
//! Upstream gates that signal on `is_inside_tree()`; editor previews and tests
//! need the notification before insertion.

use std::sync::{Arc, Mutex, OnceLock};

use bodot_core::object::{
    class_db, method, register_class, signal as signal_def, ClassInfo, Object, ObjectDb, ObjectId,
    PropertyDef, PropertyInfo,
};
use bodot_core::variant::{Variant, VariantType};

use crate::control::ControlState;

pub const FILL_BEGIN_TO_END: i64 = 0;
pub const FILL_END_TO_BEGIN: i64 = 1;
pub const FILL_TOP_TO_BOTTOM: i64 = 2;
pub const FILL_BOTTOM_TO_TOP: i64 = 3;

#[derive(Clone, Debug)]
pub struct RangeShared {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub page: f64,
    pub exp_ratio: bool,
    pub allow_greater: bool,
    pub allow_lesser: bool,
    /// False keeps the class default: 1.0 for sliders, 0.01 otherwise.
    pub step_explicit: bool,
    pub owners: Vec<u64>,
}

impl Default for RangeShared {
    fn default() -> Self {
        Self {
            value: 0.0,
            min: 0.0,
            max: 100.0,
            step: 0.01,
            page: 0.0,
            exp_ratio: false,
            allow_greater: false,
            allow_lesser: false,
            step_explicit: false,
            owners: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RangeState {
    pub shared: Arc<Mutex<RangeShared>>,
    pub rounded: bool,
    pub size_flags_vertical: i64,
}

impl Default for RangeState {
    fn default() -> Self {
        Self {
            shared: Arc::new(Mutex::new(RangeShared::default())),
            rounded: false,
            size_flags_vertical: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProgressBarState {
    pub fill_mode: i64,
    pub show_percentage: bool,
    pub indeterminate: bool,
    pub editor_preview_indeterminate: bool,
}

impl Default for ProgressBarState {
    fn default() -> Self {
        Self {
            fill_mode: FILL_BEGIN_TO_END,
            show_percentage: true,
            indeterminate: false,
            editor_preview_indeterminate: false,
        }
    }
}

pub fn init_range_classes() {
    crate::control::init_control_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("Range") {
            return;
        }
        register_range();
        register_progress_bar();
    });
}

fn register_range() {
    let mut builder = ClassInfo::new("Range", Some("Control"))
        .constructor(|| Box::new(RangeState::default()))
        .method(method(
            "_value_changed",
            &[("value", VariantType::Float)],
            VariantType::Nil,
            m_value_changed,
        ))
        .method(method(
            "set_value_no_signal",
            &[("value", VariantType::Float)],
            VariantType::Nil,
            m_set_value_no_signal,
        ))
        .method(method(
            "share",
            &[("with", VariantType::Object)],
            VariantType::Nil,
            m_share,
        ))
        .method(method("unshare", &[], VariantType::Nil, m_unshare))
        .signal(signal_def("changed", &[]))
        .signal(signal_def(
            "value_changed",
            &[("value", VariantType::Float)],
        ));
    builder = builder
        .property(prop(
            "allow_greater",
            VariantType::Bool,
            g_allow_greater,
            s_allow_greater,
            Variant::Bool(false),
        ))
        .property(prop(
            "allow_lesser",
            VariantType::Bool,
            g_allow_lesser,
            s_allow_lesser,
            Variant::Bool(false),
        ))
        .property(prop(
            "exp_edit",
            VariantType::Bool,
            g_exp_ratio,
            s_exp_ratio,
            Variant::Bool(false),
        ))
        .property(prop(
            "max_value",
            VariantType::Float,
            g_max,
            s_max,
            Variant::Float(100.0),
        ))
        .property(prop(
            "min_value",
            VariantType::Float,
            g_min,
            s_min,
            Variant::Float(0.0),
        ))
        .property(prop(
            "page",
            VariantType::Float,
            g_page,
            s_page,
            Variant::Float(0.0),
        ))
        .property(prop(
            "ratio",
            VariantType::Float,
            g_ratio,
            s_ratio,
            Variant::Float(0.0),
        ))
        .property(prop(
            "rounded",
            VariantType::Bool,
            g_rounded,
            s_rounded,
            Variant::Bool(false),
        ))
        .property(prop(
            "size_flags_vertical",
            VariantType::Int,
            g_size_flags_vertical,
            s_size_flags_vertical,
            Variant::Int(0),
        ))
        .property(prop(
            "step",
            VariantType::Float,
            g_step,
            s_step,
            Variant::Float(0.01),
        ))
        .property(prop(
            "value",
            VariantType::Float,
            g_value,
            s_value,
            Variant::Float(0.0),
        ));
    register_class(builder).expect("Range registration");
}

fn register_progress_bar() {
    let mut builder = ClassInfo::new("ProgressBar", Some("Range"))
        .constructor(|| Box::new(ProgressBarState::default()));
    for (name, value) in [
        ("FILL_BEGIN_TO_END", FILL_BEGIN_TO_END),
        ("FILL_END_TO_BEGIN", FILL_END_TO_BEGIN),
        ("FILL_TOP_TO_BOTTOM", FILL_TOP_TO_BOTTOM),
        ("FILL_BOTTOM_TO_TOP", FILL_BOTTOM_TO_TOP),
    ] {
        builder = builder.constant(name, value);
    }
    builder = builder
        .property(prop(
            "editor_preview_indeterminate",
            VariantType::Bool,
            g_editor_preview_indeterminate,
            s_editor_preview_indeterminate,
            Variant::Bool(false),
        ))
        .property(prop(
            "fill_mode",
            VariantType::Int,
            g_fill_mode,
            s_fill_mode,
            Variant::Int(FILL_BEGIN_TO_END),
        ))
        .property(prop(
            "indeterminate",
            VariantType::Bool,
            g_indeterminate,
            s_indeterminate,
            Variant::Bool(false),
        ))
        .property(prop(
            "show_percentage",
            VariantType::Bool,
            g_show_percentage,
            s_show_percentage,
            Variant::Bool(true),
        ));
    register_class(builder).expect("ProgressBar registration");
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

fn range(object: &Object) -> Result<&RangeState, String> {
    object
        .state::<RangeState>()
        .ok_or_else(|| "Range state is missing".to_string())
}

fn range_mut(object: &mut Object) -> Result<&mut RangeState, String> {
    object
        .state_mut::<RangeState>()
        .ok_or_else(|| "Range state is missing".to_string())
}

fn progress(object: &Object) -> Result<&ProgressBarState, String> {
    object
        .state::<ProgressBarState>()
        .ok_or_else(|| "ProgressBar state is missing".to_string())
}

fn progress_mut(object: &mut Object) -> Result<&mut ProgressBarState, String> {
    object
        .state_mut::<ProgressBarState>()
        .ok_or_else(|| "ProgressBar state is missing".to_string())
}

fn resolved_step(object: &Object, shared: &RangeShared) -> f64 {
    if shared.step_explicit {
        shared.step
    } else if object.is_class("Slider") {
        1.0
    } else {
        0.01
    }
}

fn calc_value(object: &Object, shared: &RangeShared, rounded: bool, value: f64) -> f64 {
    if value.is_nan() {
        return value;
    }
    let step = resolved_step(object, shared);
    let mut value = value;
    if step > 0.0 {
        if shared.min.abs() > step * 1e14 {
            value = snapped(value, step);
        } else {
            value = snapped(value - shared.min, step) + shared.min;
        }
    }
    if rounded {
        value = value.round();
    }
    if !shared.allow_greater && value > shared.max - shared.page {
        value = shared.max - shared.page;
    }
    if !shared.allow_lesser && value < shared.min {
        value = shared.min;
    }
    value
}

fn snapped(value: f64, step: f64) -> f64 {
    if step == 0.0 {
        return value;
    }
    (value / step + 0.5).floor() * step
}

fn set_value_inner(object: &mut Object, value: f64, emit: bool) {
    let Ok(state) = range(object) else {
        return;
    };
    let shared = state.shared.clone();
    let rounded = state.rounded;
    let (old, new, owners) = {
        let mut shared = shared.lock().unwrap_or_else(|error| error.into_inner());
        let old = shared.value;
        let new = calc_value(object, &shared, rounded, value);
        shared.value = new;
        (old, new, shared.owners.clone())
    };
    if emit && old != new && !(old.is_nan() && new.is_nan()) {
        emit_value_changed(object, &owners, new);
    }
}

fn emit_value_changed(object: &Object, owners: &[u64], value: f64) {
    let self_id = object.get_instance_id().get_id();
    let mut emitted_self = false;
    for id in owners {
        if *id == self_id {
            emitted_self = true;
            let _ = object.emit_signal("value_changed", &[Variant::Float(value)]);
        } else if let Some(handle) = ObjectDb::get(ObjectId::from_raw(*id)) {
            let other = handle.lock().unwrap_or_else(|error| error.into_inner());
            let _ = other.emit_signal("value_changed", &[Variant::Float(value)]);
        }
    }
    if !emitted_self {
        let _ = object.emit_signal("value_changed", &[Variant::Float(value)]);
    }
}

fn emit_changed(object: &Object) {
    let _ = object.emit_signal("changed", &[]);
}

fn m_value_changed(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = args.first().map(Variant::as_float).unwrap_or(0.0);
    let _ = object.emit_signal("value_changed", &[Variant::Float(value)]);
    Ok(Variant::Nil)
}

fn m_set_value_no_signal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_value_inner(
        object,
        args.first().map(Variant::as_float).unwrap_or(0.0),
        false,
    );
    Ok(Variant::Nil)
}

fn m_share(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Variant::Object(other_id) = args.first().cloned().unwrap_or(Variant::Nil) else {
        return Err("share() expects a Range".to_string());
    };
    let Some(other_handle) = ObjectDb::get(ObjectId::from_raw(other_id)) else {
        return Err("share() expects a live Range".to_string());
    };
    let shared = {
        let other = other_handle
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        range(&other)?.shared.clone()
    };
    {
        let mut shared = shared.lock().unwrap_or_else(|error| error.into_inner());
        if !shared.owners.contains(&object.get_instance_id().get_id()) {
            shared.owners.push(object.get_instance_id().get_id());
        }
        if !shared.owners.contains(&other_id) {
            shared.owners.push(other_id);
        }
    }
    range_mut(object)?.shared = shared;
    Ok(Variant::Nil)
}

fn m_unshare(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let self_id = object.get_instance_id().get_id();
    let state = range_mut(object)?;
    let copy = {
        let shared = state
            .shared
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        RangeShared {
            value: shared.value,
            min: shared.min,
            max: shared.max,
            step: shared.step,
            page: shared.page,
            exp_ratio: shared.exp_ratio,
            allow_greater: shared.allow_greater,
            allow_lesser: shared.allow_lesser,
            step_explicit: shared.step_explicit,
            owners: vec![self_id],
        }
    };
    state.shared = Arc::new(Mutex::new(copy));
    Ok(Variant::Nil)
}

fn g_min(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Float(shared.min))
        })
        .unwrap_or(Variant::Nil)
}

fn s_min(object: &mut Object, value: Variant) {
    let value = value.as_float();
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    let shared = state.shared.clone();
    let changed = {
        let mut shared = shared.lock().unwrap_or_else(|error| error.into_inner());
        if shared.min == value {
            return;
        }
        shared.min = value;
        shared.max = shared.max.max(shared.min);
        shared.page = shared.page.clamp(0.0, shared.max - shared.min);
        true
    };
    if changed {
        let current = shared.lock().map(|shared| shared.value).unwrap_or(0.0);
        set_value_inner(object, current, true);
        emit_changed(object);
    }
}

fn g_max(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Float(shared.max))
        })
        .unwrap_or(Variant::Nil)
}

fn s_max(object: &mut Object, value: Variant) {
    let value = value.as_float();
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    let shared = state.shared.clone();
    let changed = {
        let mut shared = shared.lock().unwrap_or_else(|error| error.into_inner());
        let max = value.max(shared.min);
        if shared.max == max {
            return;
        }
        shared.max = max;
        shared.page = shared.page.clamp(0.0, shared.max - shared.min);
        true
    };
    if changed {
        let current = shared.lock().map(|shared| shared.value).unwrap_or(0.0);
        set_value_inner(object, current, true);
        emit_changed(object);
    }
}

fn g_step(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Float(resolved_step(object, &shared)))
        })
        .unwrap_or(Variant::Nil)
}

fn s_step(object: &mut Object, value: Variant) {
    let value = value.as_float();
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    let shared = state.shared.clone();
    let changed = {
        let mut shared = shared.lock().unwrap_or_else(|error| error.into_inner());
        if shared.step == value && shared.step_explicit {
            return;
        }
        shared.step = value;
        shared.step_explicit = true;
        true
    };
    if changed {
        emit_changed(object);
    }
}

fn g_page(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Float(shared.page))
        })
        .unwrap_or(Variant::Nil)
}

fn s_page(object: &mut Object, value: Variant) {
    let value = value.as_float();
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    let shared = state.shared.clone();
    let changed = {
        let mut shared = shared.lock().unwrap_or_else(|error| error.into_inner());
        let page = value.clamp(0.0, shared.max - shared.min);
        if shared.page == page {
            return;
        }
        shared.page = page;
        true
    };
    if changed {
        let current = shared.lock().map(|shared| shared.value).unwrap_or(0.0);
        set_value_inner(object, current, true);
        emit_changed(object);
    }
}

fn g_value(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Float(shared.value))
        })
        .unwrap_or(Variant::Nil)
}

fn s_value(object: &mut Object, value: Variant) {
    set_value_inner(object, value.as_float(), true);
}

fn g_ratio(object: &Object) -> Variant {
    let Ok(state) = range(object) else {
        return Variant::Nil;
    };
    let shared = state
        .shared
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if (shared.max - shared.min).abs() < f64::EPSILON {
        return Variant::Float(1.0);
    }
    let ratio = if shared.exp_ratio && shared.min >= 0.0 {
        let exp_min = if shared.min == 0.0 {
            0.0
        } else {
            shared.min.log2()
        };
        let exp_max = shared.max.log2();
        let value = shared
            .value
            .clamp(shared.min, shared.max)
            .max(f64::MIN_POSITIVE);
        ((value.log2() - exp_min) / (exp_max - exp_min)).clamp(0.0, 1.0)
    } else {
        ((shared.value.clamp(shared.min, shared.max) - shared.min) / (shared.max - shared.min))
            .clamp(0.0, 1.0)
    };
    Variant::Float(ratio)
}

fn s_ratio(object: &mut Object, value: Variant) {
    let ratio = value.as_float();
    let Ok(state) = range(object) else {
        return;
    };
    let shared = state
        .shared
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let value = if shared.exp_ratio && shared.min >= 0.0 && shared.max > 0.0 {
        let exp_min = if shared.min == 0.0 {
            0.0
        } else {
            shared.min.log2()
        };
        let exp_max = shared.max.log2();
        2f64.powf(exp_min + (exp_max - exp_min) * ratio)
    } else {
        shared.min + (shared.max - shared.min) * ratio
    }
    .clamp(shared.min, shared.max);
    drop(shared);
    set_value_inner(object, value, true);
}

fn g_exp_ratio(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Bool(shared.exp_ratio))
        })
        .unwrap_or(Variant::Nil)
}

fn s_exp_ratio(object: &mut Object, value: Variant) {
    let value = value.as_bool();
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    let shared = state.shared.clone();
    if let Ok(mut shared) = shared.lock() {
        shared.exp_ratio = value;
    };
}

fn g_rounded(object: &Object) -> Variant {
    range(object)
        .map(|state| Variant::Bool(state.rounded))
        .unwrap_or(Variant::Nil)
}

fn s_rounded(object: &mut Object, value: Variant) {
    if let Ok(state) = range_mut(object) {
        state.rounded = value.as_bool();
    }
}

fn g_allow_greater(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Bool(shared.allow_greater))
        })
        .unwrap_or(Variant::Nil)
}

fn s_allow_greater(object: &mut Object, value: Variant) {
    let value = value.as_bool();
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    if let Ok(mut shared) = state.shared.lock() {
        shared.allow_greater = value;
    };
}

fn g_allow_lesser(object: &Object) -> Variant {
    range(object)
        .ok()
        .and_then(|state| {
            state
                .shared
                .lock()
                .ok()
                .map(|shared| Variant::Bool(shared.allow_lesser))
        })
        .unwrap_or(Variant::Nil)
}

fn s_allow_lesser(object: &mut Object, value: Variant) {
    let value = value.as_bool();
    let Some(state) = object.state::<RangeState>() else {
        return;
    };
    if let Ok(mut shared) = state.shared.lock() {
        shared.allow_lesser = value;
    };
}

fn g_size_flags_vertical(object: &Object) -> Variant {
    range(object)
        .map(|state| Variant::Int(state.size_flags_vertical))
        .unwrap_or(Variant::Nil)
}

fn s_size_flags_vertical(object: &mut Object, value: Variant) {
    let flags = value.as_int();
    if let Ok(state) = range_mut(object) {
        state.size_flags_vertical = flags;
    }
    if let Some(control) = object.state_mut::<ControlState>() {
        control.size_flags_vertical = flags;
    }
}

fn g_fill_mode(object: &Object) -> Variant {
    progress(object)
        .map(|state| Variant::Int(state.fill_mode))
        .unwrap_or(Variant::Nil)
}

fn s_fill_mode(object: &mut Object, value: Variant) {
    if let Ok(state) = progress_mut(object) {
        state.fill_mode = value.as_int();
    }
}

fn g_show_percentage(object: &Object) -> Variant {
    progress(object)
        .map(|state| Variant::Bool(state.show_percentage))
        .unwrap_or(Variant::Nil)
}

fn s_show_percentage(object: &mut Object, value: Variant) {
    if let Ok(state) = progress_mut(object) {
        state.show_percentage = value.as_bool();
    }
}

fn g_indeterminate(object: &Object) -> Variant {
    progress(object)
        .map(|state| Variant::Bool(state.indeterminate))
        .unwrap_or(Variant::Nil)
}

fn s_indeterminate(object: &mut Object, value: Variant) {
    if let Ok(state) = progress_mut(object) {
        state.indeterminate = value.as_bool();
    }
}

fn g_editor_preview_indeterminate(object: &Object) -> Variant {
    progress(object)
        .map(|state| Variant::Bool(state.editor_preview_indeterminate))
        .unwrap_or(Variant::Nil)
}

fn s_editor_preview_indeterminate(object: &mut Object, value: Variant) {
    if let Ok(state) = progress_mut(object) {
        state.editor_preview_indeterminate = value.as_bool();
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
        init_range_classes();
        guard
    }

    fn call(object: &ObjectHandle, name: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(name, args).unwrap()
    }

    fn get(object: &ObjectHandle, name: &str) -> Variant {
        object.lock().unwrap().get(name)
    }

    fn set(object: &ObjectHandle, name: &str, value: Variant) {
        object.lock().unwrap().set(name, value);
    }

    #[test]
    fn defaults_and_progress_constants() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        assert_eq!(get(&range, "min_value"), Variant::Float(0.0));
        assert_eq!(get(&range, "max_value"), Variant::Float(100.0));
        assert_eq!(get(&range, "step"), Variant::Float(0.01));
        assert_eq!(get(&range, "value"), Variant::Float(0.0));
        assert_eq!(get(&range, "ratio"), Variant::Float(0.0));
        assert_eq!(get(&range, "size_flags_vertical"), Variant::Int(0));

        let progress = Object::new("ProgressBar").unwrap();
        assert_eq!(get(&progress, "fill_mode"), Variant::Int(0));
        assert_eq!(get(&progress, "show_percentage"), Variant::Bool(true));
        assert_eq!(
            class_db().constants_of("ProgressBar"),
            vec![
                ("FILL_BEGIN_TO_END".into(), 0),
                ("FILL_END_TO_BEGIN".into(), 1),
                ("FILL_TOP_TO_BOTTOM".into(), 2),
                ("FILL_BOTTOM_TO_TOP".into(), 3),
            ]
        );
    }

    #[test]
    fn values_snap_clamp_and_respect_page() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        set(&range, "step", Variant::Float(1.0));
        set(&range, "value", Variant::Float(7.6));
        assert_eq!(get(&range, "value"), Variant::Float(8.0));
        set(&range, "value", Variant::Float(-5.0));
        assert_eq!(get(&range, "value"), Variant::Float(0.0));
        set(&range, "page", Variant::Float(10.0));
        set(&range, "value", Variant::Float(1000.0));
        assert_eq!(get(&range, "value"), Variant::Float(90.0));
        set(&range, "allow_greater", Variant::Bool(true));
        set(&range, "value", Variant::Float(1000.0));
        assert_eq!(get(&range, "value"), Variant::Float(1000.0));
        set(&range, "rounded", Variant::Bool(true));
        set(&range, "value", Variant::Float(12.4));
        assert_eq!(get(&range, "value"), Variant::Float(12.0));
    }

    #[test]
    fn ratio_is_linear_or_exponential() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        set(&range, "min_value", Variant::Float(10.0));
        set(&range, "max_value", Variant::Float(20.0));
        set(&range, "step", Variant::Float(1.0));
        set(&range, "ratio", Variant::Float(0.5));
        assert_eq!(get(&range, "value"), Variant::Float(15.0));
        set(&range, "exp_edit", Variant::Bool(true));
        set(&range, "min_value", Variant::Float(1.0));
        set(&range, "max_value", Variant::Float(16.0));
        set(&range, "ratio", Variant::Float(0.5));
        assert_eq!(get(&range, "value"), Variant::Float(4.0));
        assert!((get(&range, "ratio").as_float() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn value_signal_and_no_signal_path() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        range
            .lock()
            .unwrap()
            .connect(
                "value_changed",
                Callable::custom(move |args| {
                    sink.lock().unwrap().push(args[0].as_float());
                    Variant::Nil
                }),
            )
            .unwrap();
        set(&range, "step", Variant::Float(1.0));
        set(&range, "value", Variant::Float(3.0));
        assert_eq!(&*seen.lock().unwrap(), &[3.0]);
        call(&range, "set_value_no_signal", &[Variant::Float(7.0)]);
        assert_eq!(get(&range, "value"), Variant::Float(7.0));
        assert_eq!(&*seen.lock().unwrap(), &[3.0]);
    }

    #[test]
    fn shared_ranges_observe_one_value_until_unshared() {
        let _guard = setup();
        let left = Object::new("Range").unwrap();
        let right = Object::new("Range").unwrap();
        let right_id = right.lock().unwrap().get_instance_id().get_id();
        call(&left, "share", &[Variant::Object(right_id)]);
        set(&left, "value", Variant::Float(25.0));
        assert_eq!(get(&right, "value"), Variant::Float(25.0));
        set(&right, "max_value", Variant::Float(200.0));
        assert_eq!(get(&left, "max_value"), Variant::Float(200.0));
        call(&right, "unshare", &[]);
        set(&right, "value", Variant::Float(80.0));
        assert_eq!(get(&left, "value"), Variant::Float(25.0));
        assert_eq!(get(&right, "value"), Variant::Float(80.0));
    }

    #[test]
    fn min_and_max_adjustments_keep_page_and_value_inside() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        set(&range, "page", Variant::Float(50.0));
        set(&range, "value", Variant::Float(95.0));
        set(&range, "min_value", Variant::Float(90.0));
        assert_eq!(get(&range, "max_value"), Variant::Float(100.0));
        assert_eq!(get(&range, "page"), Variant::Float(10.0));
        set(&range, "max_value", Variant::Float(80.0));
        assert_eq!(get(&range, "max_value"), Variant::Float(90.0));
        assert_eq!(get(&range, "page"), Variant::Float(0.0));
        assert_eq!(get(&range, "value"), Variant::Float(90.0));
    }

    #[test]
    fn allow_lesser_permits_values_below_minimum() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        set(&range, "min_value", Variant::Float(10.0));
        set(&range, "step", Variant::Float(1.0));
        set(&range, "value", Variant::Float(5.0));
        assert_eq!(get(&range, "value"), Variant::Float(10.0));
        set(&range, "allow_lesser", Variant::Bool(true));
        set(&range, "value", Variant::Float(5.0));
        assert_eq!(get(&range, "value"), Variant::Float(5.0));
    }

    #[test]
    fn exponential_ratio_hits_both_bounds() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        set(&range, "min_value", Variant::Float(1.0));
        set(&range, "max_value", Variant::Float(16.0));
        set(&range, "exp_edit", Variant::Bool(true));
        set(&range, "ratio", Variant::Float(0.0));
        assert_eq!(get(&range, "value"), Variant::Float(1.0));
        set(&range, "ratio", Variant::Float(1.0));
        assert_eq!(get(&range, "value"), Variant::Float(16.0));
    }

    #[test]
    fn shared_value_change_notifies_every_owner() {
        let _guard = setup();
        let left = Object::new("Range").unwrap();
        let right = Object::new("Range").unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        for object in [&left, &right] {
            let sink = seen.clone();
            object
                .lock()
                .unwrap()
                .connect(
                    "value_changed",
                    Callable::custom(move |args| {
                        sink.lock().unwrap().push(args[0].as_float());
                        Variant::Nil
                    }),
                )
                .unwrap();
        }
        let right_id = right.lock().unwrap().get_instance_id().get_id();
        call(&left, "share", &[Variant::Object(right_id)]);
        set(&left, "value", Variant::Float(42.0));
        assert_eq!(&*seen.lock().unwrap(), &[42.0, 42.0]);
    }

    #[test]
    fn changed_signal_covers_min_max_step_and_page() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        let seen = Arc::new(Mutex::new(0));
        let sink = seen.clone();
        range
            .lock()
            .unwrap()
            .connect(
                "changed",
                Callable::custom(move |_| {
                    *sink.lock().unwrap() += 1;
                    Variant::Nil
                }),
            )
            .unwrap();
        set(&range, "min_value", Variant::Float(1.0));
        set(&range, "max_value", Variant::Float(20.0));
        set(&range, "step", Variant::Float(2.0));
        set(&range, "page", Variant::Float(3.0));
        assert_eq!(*seen.lock().unwrap(), 4);
    }

    #[test]
    fn size_flags_vertical_writes_the_control_state() {
        let _guard = setup();
        let range = Object::new("Range").unwrap();
        set(&range, "size_flags_vertical", Variant::Int(3));
        let object = range.lock().unwrap();
        assert_eq!(
            object.state::<ControlState>().unwrap().size_flags_vertical,
            3
        );
    }

    #[test]
    fn progress_bar_properties_round_trip() {
        let _guard = setup();
        let progress = Object::new("ProgressBar").unwrap();
        set(&progress, "fill_mode", Variant::Int(FILL_BOTTOM_TO_TOP));
        set(&progress, "show_percentage", Variant::Bool(false));
        set(&progress, "indeterminate", Variant::Bool(true));
        set(
            &progress,
            "editor_preview_indeterminate",
            Variant::Bool(true),
        );
        assert_eq!(get(&progress, "fill_mode"), Variant::Int(3));
        assert_eq!(get(&progress, "show_percentage"), Variant::Bool(false));
        assert_eq!(get(&progress, "indeterminate"), Variant::Bool(true));
        assert_eq!(
            get(&progress, "editor_preview_indeterminate"),
            Variant::Bool(true)
        );
        assert!(progress.lock().unwrap().is_class("Range"));
    }
}
