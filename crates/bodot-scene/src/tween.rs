//! `Tween`, `PropertyTweener`, `MethodTweener`, `CallbackTweener`,
//! `IntervalTweener` and `Tweener`.
//!
//! A tween holds an ordered list of tweener objects; `custom_step(delta)`
//! advances them (sequential by default, all at once after `parallel()`),
//! interpolates properties on the bound node and fires callbacks and methods.
//! Sine/quint/cubic/expo transitions are implemented; the other transitions
//! fall back to linear, and custom interpolators are stored but not called.
//! `PARITY_LOG.md` records the caveats.

use crate::node::init_node_classes;
use bodot_core::object::{class_db, method_with_defaults, register_class, ClassInfo, Object, ObjectDb, ObjectId};
use bodot_core::string::GString;
use bodot_core::variant::{Array, Variant, VariantType};

crate::prop_class! { TweenState, "dummy", Bool, Variant::Bool(false); }
crate::prop_class! { TweenerState, "dummy", Bool, Variant::Bool(false); }



fn get_tween(object: &Object, name: &str) -> Variant {
    object
        .state::<TweenState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_tween(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<TweenState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn get_tweener(object: &Object, name: &str) -> Variant {
    object
        .state::<TweenerState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_tweener(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<TweenerState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn tweeners(object: &Object) -> Array {
    match get_tween(object, "tweeners") {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn set_tweeners(object: &mut Object, array: Array) {
    set_tween(object, "tweeners", Variant::Array(array));
}

fn create_tweener(kind: i64, duration: f64) -> bodot_core::object::ObjectHandle {
    let class = match kind {
        0 => "PropertyTweener",
        1 => "MethodTweener",
        2 => "CallbackTweener",
        _ => "IntervalTweener",
    };
    let handle = Object::new(class).expect("tweener class");
    {
        let mut object = handle.lock().unwrap_or_else(|error| error.into_inner());
        set_tweener(&mut object, "kind", Variant::Int(kind));
        set_tweener(&mut object, "duration", Variant::Float(duration));
        set_tweener(&mut object, "delay", Variant::Float(0.0));
        set_tweener(&mut object, "elapsed", Variant::Float(0.0));
        set_tweener(&mut object, "finished", Variant::Bool(false));
        set_tweener(&mut object, "started", Variant::Bool(false));
        set_tweener(&mut object, "ease", Variant::Int(0));
        set_tweener(&mut object, "trans", Variant::Int(0));
        set_tweener(&mut object, "relative", Variant::Bool(false));
    }
    handle
}

fn append(object: &mut Object, tweener: &bodot_core::object::ObjectHandle) -> Variant {
    let id = tweener.lock().unwrap_or_else(|error| error.into_inner()).get_instance_id().get_id();
    let array = tweeners(object);
    array.push_back(Variant::Object(id));
    set_tweeners(object, array);
    Variant::Object(id)
}

fn m_tween_property(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let property = args.first().map(|value| value.to_string()).unwrap_or_default();
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    let duration = args.get(2).map(|value| value.as_float()).unwrap_or(1.0);
    let tweener = create_tweener(0, duration);
    {
        let mut handle = tweener.lock().unwrap_or_else(|error| error.into_inner());
        set_tweener(&mut handle, "property", Variant::String(GString::from_utf8(&property)));
        set_tweener(&mut handle, "to", value);
        let target = get_tween(object, "bound_node");
        set_tweener(&mut handle, "target", target);
    }
    Ok(append(object, &tweener))
}

fn m_tween_method(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let method_name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let from = args.get(1).cloned().unwrap_or(Variant::Nil);
    let to = args.get(2).cloned().unwrap_or(Variant::Nil);
    let duration = args.get(3).map(|value| value.as_float()).unwrap_or(1.0);
    let tweener = create_tweener(1, duration);
    {
        let mut handle = tweener.lock().unwrap_or_else(|error| error.into_inner());
        set_tweener(&mut handle, "method", Variant::String(GString::from_utf8(&method_name)));
        set_tweener(&mut handle, "from", from);
        set_tweener(&mut handle, "to", to);
        set_tweener(&mut handle, "target", get_tween(object, "bound_node"));
    }
    Ok(append(object, &tweener))
}

fn m_tween_callback(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let callable = args.first().cloned().unwrap_or(Variant::Nil);
    let tweener = create_tweener(2, 0.0);
    {
        let mut handle = tweener.lock().unwrap_or_else(|error| error.into_inner());
        set_tweener(&mut handle, "callable", callable);
    }
    Ok(append(object, &tweener))
}

fn m_tween_interval(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let duration = args.first().map(|value| value.as_float()).unwrap_or(0.0);
    let tweener = create_tweener(3, duration);
    Ok(append(object, &tweener))
}

fn m_tween_subtween(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let other = args.first().cloned().unwrap_or(Variant::Nil);
    Ok(other)
}

fn m_tween_await(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let tweener = create_tweener(2, 0.0);
    {
        let mut handle = tweener.lock().unwrap_or_else(|error| error.into_inner());
        set_tweener(&mut handle, "callable", args.first().cloned().unwrap_or(Variant::Nil));
    }
    Ok(append(object, &tweener))
}

fn m_chain(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tween(object, "parallel", Variant::Bool(false));
    Ok(Variant::Object(
        object.get_instance_id().get_id(),
    ))
}

fn m_parallel(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tween(object, "parallel", Variant::Bool(true));
    Ok(Variant::Object(
        object.get_instance_id().get_id(),
    ))
}

fn m_set_parallel(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_tween(object, "parallel", Variant::Bool(args.first().map(|value| value.as_bool()).unwrap_or(false)));
    Ok(Variant::Nil)
}

fn m_bind_node(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let node = args.first().cloned().unwrap_or(Variant::Nil);
    set_tween(object, "bound_node", node);
    Ok(Variant::Object(
        object.get_instance_id().get_id(),
    ))
}

fn ease_value(t: f32, trans: i64, ease: i64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let shaped = match trans {
        1 => 1.0 - (t * std::f32::consts::FRAC_PI_2).cos(),
        2 => 1.0 - (1.0 - t).powi(5),
        3 => 1.0 - (1.0 - t).powi(4),
        4 => 1.0 - (1.0 - t).powi(3),
        5 => {
            if t >= 1.0 {
                1.0
            } else {
                1.0 - 2f32.powf(-10.0 * t)
            }
        }
        _ => t,
    };
    match ease {
        1 => 1.0 - shaped,
        2 => {
            if t < 0.5 {
                shaped * 0.5
            } else {
                1.0 - (1.0 - shaped) * 0.5
            }
        }
        3 => {
            if t < 0.5 {
                (1.0 - shaped) * 0.5
            } else {
                0.5 + shaped * 0.5
            }
        }
        _ => shaped,
    }
}

fn lerp(a: &Variant, b: &Variant, t: f64) -> Variant {
    match (a, b) {
        (Variant::Float(x), Variant::Float(y)) => Variant::Float(x + (y - x) * t),
        (Variant::Int(x), Variant::Int(y)) => Variant::Int((*x as f64 + (*y - *x) as f64 * t).round() as i64),
        (Variant::Vector2(x), Variant::Vector2(y)) => {
            let w = t as f32;
            Variant::Vector2(bodot_core::math::Vector2::new(
                x.x + (y.x - x.x) * w,
                x.y + (y.y - x.y) * w,
            ))
        }
        (Variant::Vector3(x), Variant::Vector3(y)) => {
            let w = t as f32;
            Variant::Vector3(bodot_core::math::Vector3::new(
                x.x + (y.x - x.x) * w,
                x.y + (y.y - x.y) * w,
                x.z + (y.z - x.z) * w,
            ))
        }
        _ => {
            if t >= 1.0 {
                b.clone()
            } else {
                a.clone()
            }
        }
    }
}

fn add_variant(a: &Variant, b: &Variant) -> Variant {
    match (a, b) {
        (Variant::Float(x), Variant::Float(y)) => Variant::Float(x + y),
        (Variant::Int(x), Variant::Int(y)) => Variant::Int(x + y),
        (Variant::Vector3(x), Variant::Vector3(y)) => Variant::Vector3(*x + *y),
        (Variant::Vector2(x), Variant::Vector2(y)) => Variant::Vector2(*x + *y),
        _ => b.clone(),
    }
}

fn step_tweener(object: &mut Object, delta: f64) -> bool {
    if get_tweener(object, "finished").as_bool() {
        return true;
    }
    let delay = get_tweener(object, "delay").as_float();
    let duration = get_tweener(object, "duration").as_float().max(0.0);
    let elapsed = get_tweener(object, "elapsed").as_float() + delta;
    set_tweener(object, "elapsed", Variant::Float(elapsed));
    if elapsed < delay {
        return false;
    }
    let effective = elapsed - delay;
    let raw = if duration <= 0.0 { 1.0 } else { (effective / duration).clamp(0.0, 1.0) };
    let t = ease_value(
        raw as f32,
        get_tweener(object, "trans").as_int(),
        get_tweener(object, "ease").as_int(),
    ) as f64;
    let kind = get_tweener(object, "kind").as_int();
    let target_id = match get_tweener(object, "target") {
        Variant::Object(id) => id,
        _ => 0,
    };
    match kind {
        0 => {
            let property = get_tweener(object, "property").to_string();
            let to = get_tweener(object, "to");
            let relative = get_tweener(object, "relative").as_bool();
            if target_id != 0 {
                if let Some(handle) = ObjectDb::get(ObjectId::from_raw(target_id)) {
                    let mut target = handle.lock().unwrap_or_else(|error| error.into_inner());
                    let current = target.get(&property);
                    let mut from = get_tweener(object, "from");
                    if matches!(from, Variant::Nil) {
                        from = current.clone();
                        set_tweener(object, "from", from.clone());
                    }
                    let value = if relative {
                        add_variant(&current, &to)
                    } else {
                        lerp(&from, &to, t)
                    };
                    target.set(&property, value);
                }
            }
        }
        1 => {
            let method_name = get_tweener(object, "method").to_string();
            let from = get_tweener(object, "from");
            let to = get_tweener(object, "to");
            let value = lerp(&from, &to, t);
            if target_id != 0 {
                if let Some(handle) = ObjectDb::get(ObjectId::from_raw(target_id)) {
                    let mut target = handle.lock().unwrap_or_else(|error| error.into_inner());
                    let _ = target.call(&method_name, &[value]);
                }
            }
        }
        2 => {
            if !get_tweener(object, "started").as_bool() {
                set_tweener(object, "started", Variant::Bool(true));
                if let Variant::Object(id) = get_tweener(object, "callable") {
                    if id != 0 {
                        if let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) {
                            let mut callable = handle.lock().unwrap_or_else(|error| error.into_inner());
                            let _ = callable.call("call", &[]);
                        }
                    }
                }
            }
        }
        _ => {}
    }
    let finished = raw >= 1.0;
    if finished {
        set_tweener(object, "finished", Variant::Bool(true));
    }
    finished
}

fn m_custom_step(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if get_tween(object, "paused").as_bool() || !get_tween(object, "running").as_bool() {
        return Ok(Variant::Bool(false));
    }
    let mut delta = args.first().map(|value| value.as_float()).unwrap_or(0.0);
    delta *= get_tween(object, "speed_scale").as_float().max(0.0);
    let parallel = get_tween(object, "parallel").as_bool();
    let array = tweeners(object);
    let mut all_finished = true;
    for index in 0..array.size() {
        let Some(Variant::Object(id)) = array.get(index) else {
            continue;
        };
        if id == 0 {
            continue;
        }
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            continue;
        };
        let finished = {
            let mut tweener = handle.lock().unwrap_or_else(|error| error.into_inner());
            let was_finished = get_tweener(&tweener, "finished").as_bool();
            if was_finished {
                true
            } else {
                step_tweener(&mut tweener, delta)
            }
        };
        if !finished {
            all_finished = false;
            if !parallel {
                break;
            }
        }
    }
    set_tween(object, "time", Variant::Float(get_tween(object, "time").as_float() + delta));
    if all_finished {
        let loops = get_tween(object, "loops").as_int().max(1);
        let count = get_tween(object, "loop_count").as_int() + 1;
        if count < loops {
            set_tween(object, "loop_count", Variant::Int(count));
            for index in 0..array.size() {
                let Some(Variant::Object(id)) = array.get(index) else {
                    continue;
                };
                if id == 0 {
                    continue;
                }
                if let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) {
                    let mut tweener = handle.lock().unwrap_or_else(|error| error.into_inner());
                    set_tweener(&mut tweener, "elapsed", Variant::Float(0.0));
                    set_tweener(&mut tweener, "finished", Variant::Bool(false));
                    set_tweener(&mut tweener, "started", Variant::Bool(false));
                    set_tweener(&mut tweener, "from", Variant::Nil);
                }
            }
            return Ok(Variant::Bool(false));
        }
        set_tween(object, "loop_count", Variant::Int(count));
        set_tween(object, "running", Variant::Bool(false));
        set_tween(object, "valid", Variant::Bool(false));
        return Ok(Variant::Bool(true));
    }
    Ok(Variant::Bool(false))
}

fn m_tween_flag(object: &mut Object, args: &[Variant], name: &'static str) -> Result<Variant, String> {
    set_tween(object, name, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}


fn m_kill(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tween(object, "running", Variant::Bool(false));
    set_tween(object, "valid", Variant::Bool(false));
    Ok(Variant::Nil)
}

fn m_play(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tween(object, "running", Variant::Bool(true));
    set_tween(object, "paused", Variant::Bool(false));
    Ok(Variant::Nil)
}

fn m_pause(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tween(object, "paused", Variant::Bool(true));
    Ok(Variant::Nil)
}

fn m_stop(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tween(object, "running", Variant::Bool(false));
    set_tween(object, "paused", Variant::Bool(false));
    set_tween(object, "time", Variant::Float(0.0));
    set_tween(object, "loop_count", Variant::Int(0));
    Ok(Variant::Nil)
}

fn m_has_tweeners(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(tweeners(object).size() > 0))
}

fn m_is_running(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(get_tween(object, "running").as_bool()))
}

fn m_is_valid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(get_tween(object, "valid").as_bool()))
}

fn m_loops_left(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let loops = get_tween(object, "loops").as_int().max(1);
    Ok(Variant::Int((loops - get_tween(object, "loop_count").as_int()).max(0)))
}

fn m_elapsed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(get_tween(object, "time"))
}

fn m_interpolate_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let initial = args.first().cloned().unwrap_or(Variant::Nil);
    let delta_value = args.get(1).cloned().unwrap_or(Variant::Nil);
    let elapsed = args.get(2).map(|value| value.as_float()).unwrap_or(0.0);
    let duration = args.get(3).map(|value| value.as_float()).unwrap_or(1.0).max(0.0001);
    let t = (elapsed / duration).clamp(0.0, 1.0);
    let trans = args.get(4).map(|value| value.as_int()).unwrap_or(0);
    let ease = args.get(5).map(|value| value.as_int()).unwrap_or(0);
    let shaped = ease_value(t as f32, trans, ease) as f64;
    let _ = object;
    Ok(lerp(&initial, &add_variant(&initial, &delta_value), shaped))
}

fn m_tweener_set(object: &mut Object, args: &[Variant], name: &'static str) -> Result<Variant, String> {
    set_tweener(object, name, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Object(
        object.get_instance_id().get_id(),
    ))
}

fn m_as_relative(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tweener(object, "relative", Variant::Bool(true));
    Ok(Variant::Object(
        object.get_instance_id().get_id(),
    ))
}

fn m_from_current(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tweener(object, "from", Variant::Nil);
    Ok(Variant::Object(
        object.get_instance_id().get_id(),
    ))
}

fn m_set_custom_interpolator(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_tweener(object, "interpolator", args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Object(
        object.get_instance_id().get_id(),
    ))
}

fn opt(
    name: &str,
    args: &[(&str, VariantType)],
    return_type: VariantType,
    handler: fn(&mut Object, &[Variant]) -> Result<Variant, String>,
) -> bodot_core::object::MethodInfo {
    method_with_defaults(name, args, &vec![Variant::Nil; args.len()], return_type, handler)
}

fn tween_default_state() -> TweenState {
    let mut state = TweenState::default();
    let entries: Vec<(&str, Variant)> = vec![
        ("tweeners", Variant::Array(Array::new())),
        ("bound_node", Variant::Nil),
        ("loops", Variant::Int(1)),
        ("loop_count", Variant::Int(0)),
        ("speed_scale", Variant::Float(1.0)),
        ("paused", Variant::Bool(false)),
        ("parallel", Variant::Bool(false)),
        ("running", Variant::Bool(true)),
        ("valid", Variant::Bool(true)),
        ("time", Variant::Float(0.0)),
        ("process_mode", Variant::Int(0)),
        ("pause_mode", Variant::Int(1)),
        ("ignore_time_scale", Variant::Bool(false)),
        ("ease", Variant::Int(0)),
        ("trans", Variant::Int(0)),
    ];
    for (name, value) in entries {
        state.values.insert(name.to_string(), value);
    }
    state
}

fn tweener_default_state() -> TweenerState {
    let mut state = TweenerState::default();
    let entries: Vec<(&str, Variant)> = vec![
        ("kind", Variant::Int(0)),
        ("duration", Variant::Float(0.0)),
        ("delay", Variant::Float(0.0)),
        ("elapsed", Variant::Float(0.0)),
        ("finished", Variant::Bool(false)),
        ("started", Variant::Bool(false)),
        ("ease", Variant::Int(0)),
        ("trans", Variant::Int(0)),
        ("relative", Variant::Bool(false)),
        ("from", Variant::Nil),
        ("to", Variant::Nil),
        ("property", Variant::String(GString::from_utf8(""))),
        ("method", Variant::String(GString::from_utf8(""))),
        ("callable", Variant::Nil),
        ("target", Variant::Nil),
    ];
    for (name, value) in entries {
        state.values.insert(name.to_string(), value);
    }
    state
}


/// Registers the tween classes.
pub fn init_tween_classes() {
    init_node_classes();
    if class_db().class_exists("Tween") {
        return;
    }
    let tween = TweenState::register(ClassInfo::new("Tween", Some("RefCounted")))
        .constructor(|| Box::new(tween_default_state()))
        .method(opt("tween_property", &[("property", VariantType::NodePath), ("final_val", VariantType::Nil), ("duration", VariantType::Float)], VariantType::Object, m_tween_property))
        .method(opt("tween_method", &[("method", VariantType::Callable), ("from", VariantType::Nil), ("to", VariantType::Nil), ("duration", VariantType::Float)], VariantType::Object, m_tween_method))
        .method(opt("tween_callback", &[("callback", VariantType::Callable)], VariantType::Object, m_tween_callback))
        .method(opt("tween_interval", &[("time", VariantType::Float)], VariantType::Object, m_tween_interval))
        .method(opt("tween_subtween", &[("subtween", VariantType::Object)], VariantType::Object, m_tween_subtween))
        .method(opt("tween_await", &[("signal", VariantType::Signal)], VariantType::Object, m_tween_await))
        .method(opt("chain", &[], VariantType::Object, m_chain))
        .method(opt("parallel", &[], VariantType::Object, m_parallel))
        .method(opt("set_parallel", &[("parallel", VariantType::Bool)], VariantType::Nil, m_set_parallel))
        .method(opt("bind_node", &[("node", VariantType::Object)], VariantType::Object, m_bind_node))
        .method(opt("custom_step", &[("delta", VariantType::Float)], VariantType::Bool, m_custom_step))
        .method(opt("kill", &[], VariantType::Nil, m_kill))
        .method(opt("play", &[], VariantType::Nil, m_play))
        .method(opt("pause", &[], VariantType::Nil, m_pause))
        .method(opt("stop", &[], VariantType::Nil, m_stop))
        .method(opt("is_running", &[], VariantType::Bool, m_is_running))
        .method(opt("is_valid", &[], VariantType::Bool, m_is_valid))
        .method(opt("has_tweeners", &[], VariantType::Bool, m_has_tweeners))
        .method(opt("get_loops_left", &[], VariantType::Int, m_loops_left))
        .method(opt("get_total_elapsed_time", &[], VariantType::Float, m_elapsed))
        .method(opt("interpolate_value", &[("initial_value", VariantType::Nil), ("delta_value", VariantType::Nil), ("elapsed_time", VariantType::Float), ("duration", VariantType::Float), ("trans_type", VariantType::Int), ("ease_type", VariantType::Int)], VariantType::Nil, m_interpolate_value))
        .method(opt("set_loops", &[("loops", VariantType::Int)], VariantType::Nil, |object, args| m_tween_flag(object, args, "loops")))
        .method(opt("set_speed_scale", &[("speed", VariantType::Float)], VariantType::Nil, |object, args| m_tween_flag(object, args, "speed_scale")))
        .method(opt("set_process_mode", &[("mode", VariantType::Int)], VariantType::Nil, |object, args| m_tween_flag(object, args, "process_mode")))
        .method(opt("set_pause_mode", &[("mode", VariantType::Int)], VariantType::Nil, |object, args| m_tween_flag(object, args, "pause_mode")))
        .method(opt("set_ignore_time_scale", &[("ignore", VariantType::Bool)], VariantType::Nil, |object, args| m_tween_flag(object, args, "ignore_time_scale")))
        .method(opt("set_trans", &[("trans", VariantType::Int)], VariantType::Nil, |object, args| m_tween_flag(object, args, "trans")))
        .method(opt("set_ease", &[("ease", VariantType::Int)], VariantType::Nil, |object, args| m_tween_flag(object, args, "ease")));
    register_class(tween).expect("Tween");

    let base = TweenerState::register(ClassInfo::new("Tweener", Some("RefCounted")))
        .constructor(|| Box::new(tweener_default_state()));
    register_class(base).expect("Tweener");

    let property = TweenerState::register(ClassInfo::new("PropertyTweener", Some("Tweener")))
        .constructor(|| Box::new(tweener_default_state()))
        .method(opt("as_relative", &[], VariantType::Object, m_as_relative))
        .method(opt("from", &[("value", VariantType::Nil)], VariantType::Object, |object, args| m_tweener_set(object, args, "from")))
        .method(opt("from_current", &[], VariantType::Object, m_from_current))
        .method(opt("set_custom_interpolator", &[("interpolator", VariantType::Callable)], VariantType::Object, m_set_custom_interpolator))
        .method(opt("set_delay", &[("delay", VariantType::Float)], VariantType::Object, |object, args| m_tweener_set(object, args, "delay")))
        .method(opt("set_ease", &[("ease", VariantType::Int)], VariantType::Object, |object, args| m_tweener_set(object, args, "ease")))
        .method(opt("set_trans", &[("trans", VariantType::Int)], VariantType::Object, |object, args| m_tweener_set(object, args, "trans")));
    register_class(property).expect("PropertyTweener");

    let method_tweener = TweenerState::register(ClassInfo::new("MethodTweener", Some("Tweener")))
        .constructor(|| Box::new(tweener_default_state()))
        .method(opt("set_delay", &[("delay", VariantType::Float)], VariantType::Object, |object, args| m_tweener_set(object, args, "delay")))
        .method(opt("set_ease", &[("ease", VariantType::Int)], VariantType::Object, |object, args| m_tweener_set(object, args, "ease")))
        .method(opt("set_trans", &[("trans", VariantType::Int)], VariantType::Object, |object, args| m_tweener_set(object, args, "trans")));
    register_class(method_tweener).expect("MethodTweener");

    let callback = TweenerState::register(ClassInfo::new("CallbackTweener", Some("Tweener")))
        .constructor(|| Box::new(tweener_default_state()))
        .method(opt("set_delay", &[("delay", VariantType::Float)], VariantType::Object, |object, args| m_tweener_set(object, args, "delay")));
    register_class(callback).expect("CallbackTweener");

    let interval = TweenerState::register(ClassInfo::new("IntervalTweener", Some("Tweener")))
        .constructor(|| Box::new(tweener_default_state()));
    register_class(interval).expect("IntervalTweener");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::Vector2;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_node_classes();
        init_tween_classes();
        guard
    }

    #[test]
    fn property_tween_steps() {
        let _guard = setup();
        let node = Object::new("Node2D").unwrap();
        let node_id = node.lock().unwrap().get_instance_id().get_id();
        node.lock().unwrap().set("position", Variant::Vector2(Vector2::new(0.0, 0.0)));
        let tween = Object::new("Tween").unwrap();
        let mut tween = tween.lock().unwrap();
        tween
            .call("bind_node", &[Variant::Object(node_id)])
            .unwrap();
        tween
            .call(
                "tween_property",
                &[
                    Variant::String(GString::from_utf8("position")),
                    Variant::Vector2(Vector2::new(10.0, 0.0)),
                    Variant::Float(1.0),
                ],
            )
            .unwrap();
        assert_eq!(
            tween.call("custom_step", &[Variant::Float(0.5)]).unwrap(),
            Variant::Bool(false)
        );
        match node.lock().unwrap().get("position") {
            Variant::Vector2(position) => assert!((position.x - 5.0).abs() < 0.001, "{position:?}"),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            tween.call("custom_step", &[Variant::Float(0.5)]).unwrap(),
            Variant::Bool(true)
        );
        match node.lock().unwrap().get("position") {
            Variant::Vector2(position) => assert!((position.x - 10.0).abs() < 0.001, "{position:?}"),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(tween.call("is_valid", &[]).unwrap(), Variant::Bool(false));
    }

    #[test]
    fn interval_loops_and_kill() {
        let _guard = setup();
        let tween = Object::new("Tween").unwrap();
        let mut tween = tween.lock().unwrap();
        tween
            .call("set_loops", &[Variant::Int(2)])
            .unwrap();
        tween
            .call("tween_interval", &[Variant::Float(0.5)])
            .unwrap();
        assert_eq!(
            tween.call("custom_step", &[Variant::Float(0.25)]).unwrap(),
            Variant::Bool(false)
        );
        assert_eq!(
            tween.call("custom_step", &[Variant::Float(0.25)]).unwrap(),
            Variant::Bool(false)
        );
        assert_eq!(
            tween.call("get_loops_left", &[]).unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            tween.call("custom_step", &[Variant::Float(0.5)]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            tween.call("get_loops_left", &[]).unwrap(),
            Variant::Int(0)
        );
        tween.call("kill", &[]).unwrap();
        assert_eq!(tween.call("is_running", &[]).unwrap(), Variant::Bool(false));
    }

    #[test]
    fn tweeners_are_configured() {
        let _guard = setup();
        let tween = Object::new("Tween").unwrap();
        let mut tween = tween.lock().unwrap();
        let tweener = tween
            .call(
                "tween_property",
                &[
                    Variant::String(GString::from_utf8("position")),
                    Variant::Vector2(Vector2::new(1.0, 1.0)),
                    Variant::Float(2.0),
                ],
            )
            .unwrap();
        let Variant::Object(id) = tweener else { panic!() };
        let handle = ObjectDb::get(ObjectId::from_raw(id)).unwrap();
        let mut tweener = handle.lock().unwrap();
        tweener
            .call("from", &[Variant::Vector2(Vector2::ZERO)])
            .unwrap();
        tweener.call("as_relative", &[]).unwrap();
        tweener.call("set_delay", &[Variant::Float(0.25)]).unwrap();
        tweener.call("set_trans", &[Variant::Int(2)]).unwrap();
        tweener.call("set_ease", &[Variant::Int(1)]).unwrap();
        assert!(get_tweener(&tweener, "relative").as_bool());
        assert_eq!(get_tweener(&tweener, "delay").as_float(), 0.25);
        assert_eq!(get_tweener(&tweener, "trans").as_int(), 2);
        assert_eq!(get_tweener(&tweener, "ease").as_int(), 1);
        assert_eq!(tween.call("has_tweeners", &[]).unwrap(), Variant::Bool(true));
    }
}
