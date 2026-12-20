//! `AnimationMixer` and `AnimationPlayer`.
//!
//! A mixer owns named `AnimationLibrary` objects and a list of active
//! animations. `AnimationPlayer.play()` starts an animation and `advance(delta)`
//! samples it: value, position, rotation, scale and method tracks are applied to
//! the nodes below the player's root (paths are split on `:` into node path and
//! property), loops follow the animation's `loop_mode`, and a queued animation
//! starts when the current one ends. Blend times, blend shapes, audio and
//! animation tracks are stored but not applied; `PARITY_LOG.md` says so.

use crate::animation::init_animation_classes;
use crate::node::init_node_classes;
use bodot_core::math::{Quaternion, Vector3};
use bodot_core::object::{class_db, method_with_defaults, register_class, ClassInfo, Object, ObjectDb, ObjectId};
use bodot_core::string::GString;
use bodot_core::variant::{Array, Dictionary, PackedStringArray, Variant, VariantType};

crate::prop_class! { AnimationMixerState, "dummy", Bool, Variant::Bool(false); }

fn g(object: &Object, name: &str) -> Variant {
    object
        .state::<AnimationMixerState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn s(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<AnimationMixerState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn libraries(object: &Object) -> Dictionary {
    match g(object, "libraries") {
        Variant::Dictionary(dictionary) => dictionary,
        _ => Dictionary::new(),
    }
}

fn set_libraries(object: &mut Object, dictionary: Dictionary) {
    s(object, "libraries", Variant::Dictionary(dictionary));
}

fn object_id(value: &Variant) -> u64 {
    match value {
        Variant::Object(id) => *id,
        _ => 0,
    }
}

fn library_animations(library_id: u64) -> Dictionary {
    if library_id == 0 {
        return Dictionary::new();
    }
    ObjectDb::get(ObjectId::from_raw(library_id))
        .map(|handle| {
            let library = handle.lock().unwrap_or_else(|error| error.into_inner());
            library
                .state::<crate::animation::AnimationLibraryState>()
                .and_then(|state| state.values.get("animations").cloned())
                .and_then(|value| match value {
                    Variant::Dictionary(dictionary) => Some(dictionary),
                    _ => None,
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

fn find_animation_in(object: &Object, name: &str) -> Option<(String, u64)> {
    let key = Variant::String(GString::from_utf8(name));
    for library_name in libraries(object).keys() {
        let library_id = object_id(&libraries(object).get(&library_name).unwrap_or(Variant::Nil));
        let animations = library_animations(library_id);
        if let Some(value) = animations.get(&key) {
            return Some((library_name.to_string(), object_id(&value)));
        }
    }
    None
}

fn m_add_library(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let library = args.get(1).cloned().unwrap_or(Variant::Nil);
    if object_id(&library) == 0 {
        return Ok(Variant::Int(31));
    }
    let dictionary = libraries(object);
    dictionary.insert(Variant::String(GString::from_utf8(&name)), library);
    set_libraries(object, dictionary);
    Ok(Variant::Int(0))
}

fn m_remove_library(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let dictionary = libraries(object);
    dictionary.erase(&Variant::String(GString::from_utf8(&name)));
    set_libraries(object, dictionary);
    Ok(Variant::Nil)
}

fn m_rename_library(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = args.first().map(|value| value.to_string()).unwrap_or_default();
    let to = args.get(1).map(|value| value.to_string()).unwrap_or_default();
    let dictionary = libraries(object);
    let key = Variant::String(GString::from_utf8(&from));
    if let Some(value) = dictionary.get(&key) {
        dictionary.erase(&key);
        dictionary.insert(Variant::String(GString::from_utf8(&to)), value);
    }
    set_libraries(object, dictionary);
    Ok(Variant::Nil)
}

fn m_has_library(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(Variant::Bool(
        libraries(object).get(&Variant::String(GString::from_utf8(&name))).is_some(),
    ))
}

fn m_get_library(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(libraries(object)
        .get(&Variant::String(GString::from_utf8(&name)))
        .unwrap_or(Variant::Nil))
}

fn m_library_list(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let array = Array::new();
    for key in libraries(object).keys() {
        array.push_back(key);
    }
    Ok(Variant::Array(array))
}

fn m_has_animation(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(Variant::Bool(find_animation_in(object, &name).is_some()))
}

fn m_get_animation(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(find_animation_in(object, &name)
        .map(|(_, id)| Variant::Object(id))
        .unwrap_or(Variant::Object(0)))
}

fn m_find_animation(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let wanted = object_id(&args.first().cloned().unwrap_or(Variant::Nil));
    let mut result = String::new();
    for library_name in libraries(object).keys() {
        let library_id = object_id(&libraries(object).get(&library_name).unwrap_or(Variant::Nil));
        let animations = library_animations(library_id);
        for name in animations.keys() {
            if object_id(&animations.get(&name).unwrap_or(Variant::Nil)) == wanted {
                result = name.to_string();
                break;
            }
        }
    }
    Ok(Variant::String(GString::from_utf8(&result)))
}

fn m_find_library(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let wanted = object_id(&args.first().cloned().unwrap_or(Variant::Nil));
    let mut result = String::new();
    for library_name in libraries(object).keys() {
        let library_id = object_id(&libraries(object).get(&library_name).unwrap_or(Variant::Nil));
        let animations = library_animations(library_id);
        for name in animations.keys() {
            if object_id(&animations.get(&name).unwrap_or(Variant::Nil)) == wanted {
                result = library_name.to_string();
                break;
            }
        }
    }
    Ok(Variant::String(GString::from_utf8(&result)))
}

fn m_animation_list(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for library_name in libraries(object).keys() {
        let library_id = object_id(&libraries(object).get(&library_name).unwrap_or(Variant::Nil));
        for name in library_animations(library_id).keys() {
            names.push_back(GString::from_utf8(&name.to_string()));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_root_motion(object: &mut Object, _args: &[Variant], name: &'static str) -> Result<Variant, String> {
    Ok(g(object, name))
}

fn m_clear_caches(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    s(object, "active", Variant::Array(Array::new()));
    Ok(Variant::Nil)
}

fn m_post_process(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(args.get(4).cloned().unwrap_or(Variant::Nil))
}

fn m_capture(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    s(object, "active", Variant::Array(Array::new()));
    Ok(Variant::Nil)
}

fn animation_length(animation_id: u64) -> f64 {
    ObjectDb::get(ObjectId::from_raw(animation_id))
        .map(|handle| {
            let animation = handle.lock().unwrap_or_else(|error| error.into_inner());
            match animation.get("length") {
                Variant::Float(length) => length,
                _ => 1.0,
            }
        })
        .unwrap_or(1.0)
}

fn animation_loop_mode(animation_id: u64) -> i64 {
    ObjectDb::get(ObjectId::from_raw(animation_id))
        .map(|handle| {
            let animation = handle.lock().unwrap_or_else(|error| error.into_inner());
            animation.get("loop_mode").as_int()
        })
        .unwrap_or(0)
}

fn resolve_node(root_id: u64, node_path: &str) -> Option<bodot_core::object::ObjectHandle> {
    if root_id == 0 {
        return None;
    }
    let root = ObjectDb::get(ObjectId::from_raw(root_id))?;
    if node_path.is_empty() || node_path == "." {
        return Some(root);
    }
    let resolved = {
        let root_object = root.lock().unwrap_or_else(|error| error.into_inner());
        crate::node::resolve_from_object(&root_object, node_path)
    };
    resolved
}

fn apply_animation(object: &mut Object, animation_id: u64, time: f64) {
    let Some(handle) = ObjectDb::get(ObjectId::from_raw(animation_id)) else {
        return;
    };
    let root_id = object_id(&g(object, "root"));
    let track_count = {
        let mut animation = handle.lock().unwrap_or_else(|error| error.into_inner());
        animation.call("get_track_count", &[]).map(|value| value.as_int()).unwrap_or(0)
    };
    for track in 0..track_count {
        let (kind, path, enabled) = {
            let mut animation = handle.lock().unwrap_or_else(|error| error.into_inner());
            let kind = animation
                .call("track_get_type", &[Variant::Int(track)])
                .map(|value| value.as_int())
                .unwrap_or(0);
            let path = animation
                .call("track_get_path", &[Variant::Int(track)])
                .map(|value| value.to_string())
                .unwrap_or_default();
            let enabled = animation
                .call("track_is_enabled", &[Variant::Int(track)])
                .map(|value| value.as_bool())
                .unwrap_or(true);
            (kind, path, enabled)
        };
        if !enabled {
            continue;
        }
        let (node_path, property) = match path.split_once(':') {
            Some((node, property)) => (node, property),
            None => (".", path.as_str()),
        };
        let Some(target) = resolve_node(root_id, node_path) else {
            continue;
        };
        match kind {
            0..=4 => {
                let value = {
                    let mut animation = handle.lock().unwrap_or_else(|error| error.into_inner());
                    animation.call(
                        "value_track_interpolate",
                        &[Variant::Int(track), Variant::Float(time)],
                    )
                };
                if let Ok(value) = value {
                    let mut node = target.lock().unwrap_or_else(|error| error.into_inner());
                    node.set(property, value);
                }
            }
            5 => {
                let (name, params) = {
                    let mut animation = handle.lock().unwrap_or_else(|error| error.into_inner());
                    let key = animation
                        .call(
                            "track_find_key",
                            &[Variant::Int(track), Variant::Float(time), Variant::Int(1)],
                        )
                        .map(|value| value.as_int())
                        .unwrap_or(-1);
                    let name = animation
                        .call(
                            "method_track_get_name",
                            &[Variant::Int(track), Variant::Int(key)],
                        )
                        .map(|value| value.to_string())
                        .unwrap_or_default();
                    let params = match animation.call(
                        "method_track_get_params",
                        &[Variant::Int(track), Variant::Int(key)],
                    ) {
                        Ok(Variant::Array(array)) => (0..array.size())
                            .filter_map(|index| array.get(index))
                            .collect::<Vec<_>>(),
                        _ => Vec::new(),
                    };
                    (name, params)
                };
                if !name.is_empty() {
                    let mut node = target.lock().unwrap_or_else(|error| error.into_inner());
                    let _ = node.call(&name, &params);
                }
            }
            _ => {}
        }
    }
}

fn m_advance(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let delta = crate::arg_f(args, 0, 0.0);
    if !g(object, "playing").as_bool() {
        return Ok(Variant::Nil);
    }
    let animation_id = match g(object, "animation") {
        Variant::Object(id) => id,
        _ => 0,
    };
    if animation_id == 0 {
        return Ok(Variant::Nil);
    }
    let length = animation_length(animation_id);
    let speed = g(object, "speed").as_float();
    let mut time = g(object, "position").as_float() + delta * speed;
    let loop_mode = animation_loop_mode(animation_id);
    if time >= length || time <= 0.0 {
        match loop_mode {
            2 => {
                if length > 0.0 {
                    time %= length;
                    if time < 0.0 {
                        time += length;
                    }
                } else {
                    time = 0.0;
                }
            }
            3 => {
                time = time.clamp(0.0, length);
                s(object, "speed", Variant::Float(-speed));
            }
            _ => {
                time = time.clamp(0.0, length);
                let queued = g(object, "queued").to_string();
                if queued.is_empty() {
                    s(object, "playing", Variant::Bool(false));
                } else {
                    s(object, "queued", Variant::String(GString::from_utf8("")));
                    start_animation(object, &queued, 1.0, false);
                    time = 0.0;
                }
            }
        }
    }
    s(object, "position", Variant::Float(time));
    apply_animation(object, animation_id, time);
    Ok(Variant::Nil)
}

fn start_animation(object: &mut Object, name: &str, speed: f64, from_end: bool) {
    let Some((_, animation_id)) = find_animation_in(object, name) else {
        return;
    };
    let length = animation_length(animation_id);
    let position = if from_end { length } else { 0.0 };
    s(object, "current_animation", Variant::String(GString::from_utf8(name)));
    s(object, "animation", Variant::Object(animation_id));
    s(object, "position", Variant::Float(position));
    s(object, "speed", Variant::Float(speed));
    s(object, "playing", Variant::Bool(true));
}

fn m_play(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let custom_speed = crate::arg_f(args, 2, 1.0);
    let from_end = crate::arg_b(args, 3, false);
    let speed = if from_end { -custom_speed.abs() } else { custom_speed };
    start_animation(object, &name, speed, from_end);
    Ok(Variant::Nil)
}

fn m_play_backwards(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    start_animation(object, &name, -1.0, true);
    Ok(Variant::Nil)
}

fn m_play_section(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let start = crate::arg_f(args, 1, 0.0);
    let end = crate::arg_f(args, 2, 0.0);
    s(object, "section_start", Variant::Float(start));
    s(object, "section_end", Variant::Float(end));
    s(object, "has_section", Variant::Bool(true));
    let speed = crate::arg_f(args, 4, 1.0);
    start_animation(object, &name, speed, false);
    s(object, "position", Variant::Float(start));
    Ok(Variant::Nil)
}

fn m_play_section_backwards(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let start = crate::arg_f(args, 1, 0.0);
    let end = crate::arg_f(args, 2, 0.0);
    s(object, "section_start", Variant::Float(start));
    s(object, "section_end", Variant::Float(end));
    s(object, "has_section", Variant::Bool(true));
    start_animation(object, &name, -1.0, false);
    s(object, "position", Variant::Float(end));
    Ok(Variant::Nil)
}

fn marker_time(_object: &Object, animation_id: u64, marker: &str) -> f64 {
    if animation_id == 0 {
        return 0.0;
    }
    ObjectDb::get(ObjectId::from_raw(animation_id))
        .map(|handle| {
            let mut animation = handle.lock().unwrap_or_else(|error| error.into_inner());
            animation
                .call(
                    "get_marker_time",
                    &[Variant::String(GString::from_utf8(marker))],
                )
                .map(|value| value.as_float())
                .unwrap_or(0.0)
        })
        .unwrap_or(0.0)
}

fn m_play_section_markers(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let from = args.get(1).map(|value| value.to_string()).unwrap_or_default();
    let to = args.get(2).map(|value| value.to_string()).unwrap_or_default();
    let animation_id = find_animation_in(object, &name).map(|(_, id)| id).unwrap_or(0);
    let start = marker_time(object, animation_id, &from);
    let end = marker_time(object, animation_id, &to);
    s(object, "section_start", Variant::Float(start));
    s(object, "section_end", Variant::Float(end));
    s(object, "has_section", Variant::Bool(true));
    let speed = crate::arg_f(args, 4, 1.0);
    start_animation(object, &name, speed, false);
    s(object, "position", Variant::Float(start));
    Ok(Variant::Nil)
}

fn m_play_section_markers_backwards(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let from = args.get(1).map(|value| value.to_string()).unwrap_or_default();
    let to = args.get(2).map(|value| value.to_string()).unwrap_or_default();
    let animation_id = find_animation_in(object, &name).map(|(_, id)| id).unwrap_or(0);
    let start = marker_time(object, animation_id, &from);
    let end = marker_time(object, animation_id, &to);
    s(object, "section_start", Variant::Float(start));
    s(object, "section_end", Variant::Float(end));
    s(object, "has_section", Variant::Bool(true));
    start_animation(object, &name, -1.0, false);
    s(object, "position", Variant::Float(end));
    Ok(Variant::Nil)
}

fn m_play_with_capture(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    start_animation(object, &name, 1.0, false);
    Ok(Variant::Nil)
}

fn m_pause(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    s(object, "playing", Variant::Bool(false));
    Ok(Variant::Nil)
}

fn m_stop(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let keep = crate::arg_b(args, 0, false);
    s(object, "playing", Variant::Bool(false));
    if !keep {
        s(object, "position", Variant::Float(0.0));
        s(object, "current_animation", Variant::String(GString::from_utf8("")));
        s(object, "animation", Variant::Object(0));
    }
    Ok(Variant::Nil)
}

fn m_seek(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let seconds = crate::arg_f(args, 0, 0.0);
    s(object, "position", Variant::Float(seconds.max(0.0)));
    let animation_id = object_id(&g(object, "animation"));
    if animation_id != 0 {
        apply_animation(object, animation_id, seconds.max(0.0));
    }
    Ok(Variant::Nil)
}

fn m_queue(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    s(object, "queued", Variant::String(GString::from_utf8(&name)));
    Ok(Variant::Nil)
}

fn m_clear_queue(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    s(object, "queued", Variant::String(GString::from_utf8("")));
    Ok(Variant::Nil)
}

fn m_get_queue(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g(object, "queued"))
}

fn m_is_playing(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(g(object, "playing").as_bool()))
}

fn m_is_active(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(!g(object, "current_animation").to_string().is_empty()))
}

fn m_playing_speed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if g(object, "playing").as_bool() {
        Ok(g(object, "speed"))
    } else {
        Ok(Variant::Float(0.0))
    }
}

fn m_get_next(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(match g(object, "next") {
        Variant::Dictionary(dictionary) => dictionary
            .get(&Variant::String(GString::from_utf8(&name)))
            .unwrap_or(Variant::String(GString::from_utf8(""))),
        _ => Variant::String(GString::from_utf8("")),
    })
}

fn m_set_next(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let next = args.get(1).cloned().unwrap_or(Variant::Nil);
    let dictionary = match g(object, "next") {
        Variant::Dictionary(dictionary) => dictionary,
        _ => Dictionary::new(),
    };
    dictionary.insert(Variant::String(GString::from_utf8(&name)), next);
    s(object, "next", Variant::Dictionary(dictionary));
    Ok(Variant::Nil)
}

fn m_get_blend(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = args.first().map(|value| value.to_string()).unwrap_or_default();
    let to = args.get(1).map(|value| value.to_string()).unwrap_or_default();
    let key = format!("{from}/{to}");
    Ok(match g(object, "blend_times") {
        Variant::Dictionary(dictionary) => dictionary
            .get(&Variant::String(GString::from_utf8(&key)))
            .unwrap_or(Variant::Float(0.0)),
        _ => Variant::Float(0.0),
    })
}

fn m_set_blend(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = args.first().map(|value| value.to_string()).unwrap_or_default();
    let to = args.get(1).map(|value| value.to_string()).unwrap_or_default();
    let seconds = crate::arg_f(args, 2, 0.0);
    let key = format!("{from}/{to}");
    let dictionary = match g(object, "blend_times") {
        Variant::Dictionary(dictionary) => dictionary,
        _ => Dictionary::new(),
    };
    dictionary.insert(Variant::String(GString::from_utf8(&key)), Variant::Float(seconds));
    s(object, "blend_times", Variant::Dictionary(dictionary));
    Ok(Variant::Nil)
}

fn m_get_root(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g(object, "root"))
}

fn m_set_root(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = args.first().map(|value| value.to_string()).unwrap_or_default();
    let resolved = crate::node::resolve_from_object(object, &path)
        .map(|handle| handle.lock().unwrap_or_else(|error| error.into_inner()).get_instance_id().get_id())
        .unwrap_or(0);
    s(object, "root", Variant::Object(resolved));
    Ok(Variant::Nil)
}

fn m_has_section(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(g(object, "has_section").as_bool()))
}

fn m_section_start(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g(object, "section_start"))
}

fn m_section_end(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g(object, "section_end"))
}

fn m_set_section(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    s(object, "section_start", args.first().cloned().unwrap_or(Variant::Float(0.0)));
    s(object, "section_end", args.get(1).cloned().unwrap_or(Variant::Float(0.0)));
    s(object, "has_section", Variant::Bool(true));
    Ok(Variant::Nil)
}

fn m_reset_section(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    s(object, "section_start", Variant::Float(0.0));
    s(object, "section_end", Variant::Float(0.0));
    s(object, "has_section", Variant::Bool(false));
    Ok(Variant::Nil)
}

fn m_set_section_markers(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = args.first().map(|value| value.to_string()).unwrap_or_default();
    let to = args.get(1).map(|value| value.to_string()).unwrap_or_default();
    let animation_id = object_id(&g(object, "animation"));
    s(object, "section_start", Variant::Float(marker_time(object, animation_id, &from)));
    s(object, "section_end", Variant::Float(marker_time(object, animation_id, &to)));
    s(object, "has_section", Variant::Bool(true));
    Ok(Variant::Nil)
}

fn opt(
    name: &str,
    args: &[(&str, VariantType)],
    return_type: VariantType,
    handler: fn(&mut Object, &[Variant]) -> Result<Variant, String>,
) -> bodot_core::object::MethodInfo {
    method_with_defaults(name, args, &vec![Variant::Nil; args.len()], return_type, handler)
}

fn mixer_default_state() -> AnimationMixerState {
    let mut state = AnimationMixerState::default();
    let entries: Vec<(&str, Variant)> = vec![
        ("libraries", Variant::Dictionary(Dictionary::new())),
        ("active", Variant::Array(Array::new())),
        ("root_motion_position", Variant::Vector3(Vector3::ZERO)),
        ("root_motion_position_accumulator", Variant::Vector3(Vector3::ZERO)),
        ("root_motion_rotation", Variant::Quaternion(Quaternion::IDENTITY)),
        ("root_motion_rotation_accumulator", Variant::Quaternion(Quaternion::IDENTITY)),
        ("root_motion_scale", Variant::Vector3(Vector3::new(1.0, 1.0, 1.0))),
        ("root_motion_scale_accumulator", Variant::Vector3(Vector3::new(1.0, 1.0, 1.0))),
    ];
    for (name, value) in entries {
        state.values.insert(name.to_string(), value);
    }
    state
}

fn player_default_state() -> AnimationMixerState {
    let mut state = mixer_default_state();
    let entries: Vec<(&str, Variant)> = vec![
        ("animation", Variant::Object(0)),
        ("current_animation", Variant::String(GString::from_utf8(""))),
        ("position", Variant::Float(0.0)),
        ("speed", Variant::Float(1.0)),
        ("playing", Variant::Bool(false)),
        ("queued", Variant::String(GString::from_utf8(""))),
        ("root", Variant::Object(0)),
        ("has_section", Variant::Bool(false)),
        ("section_start", Variant::Float(0.0)),
        ("section_end", Variant::Float(0.0)),
        ("next", Variant::Dictionary(Dictionary::new())),
        ("blend_times", Variant::Dictionary(Dictionary::new())),
        ("method_call_mode", Variant::Int(0)),
        ("process_callback", Variant::Int(1)),
    ];
    for (name, value) in entries {
        state.values.insert(name.to_string(), value);
    }
    state
}

/// Registers `AnimationMixer` and `AnimationPlayer`.
pub fn init_animation_player_classes() {
    init_node_classes();
    init_animation_classes();
    if class_db().class_exists("AnimationMixer") {
        return;
    }
    let mixer = AnimationMixerState::register(ClassInfo::new("AnimationMixer", Some("Node")))
        .constructor(|| Box::new(mixer_default_state()))
        .method(opt("add_animation_library", &[("name", VariantType::StringName), ("library", VariantType::Object)], VariantType::Int, m_add_library))
        .method(opt("remove_animation_library", &[("name", VariantType::StringName)], VariantType::Nil, m_remove_library))
        .method(opt("rename_animation_library", &[("name", VariantType::StringName), ("newname", VariantType::StringName)], VariantType::Nil, m_rename_library))
        .method(opt("has_animation_library", &[("name", VariantType::StringName)], VariantType::Bool, m_has_library))
        .method(opt("get_animation_library", &[("name", VariantType::StringName)], VariantType::Object, m_get_library))
        .method(opt("get_animation_library_list", &[], VariantType::Array, m_library_list))
        .method(opt("has_animation", &[("name", VariantType::StringName)], VariantType::Bool, m_has_animation))
        .method(opt("get_animation", &[("name", VariantType::StringName)], VariantType::Object, m_get_animation))
        .method(opt("find_animation", &[("animation", VariantType::Object)], VariantType::StringName, m_find_animation))
        .method(opt("find_animation_library", &[("animation", VariantType::Object)], VariantType::StringName, m_find_library))
        .method(opt("get_animation_list", &[], VariantType::PackedStringArray, m_animation_list))
        .method(opt("advance", &[("delta", VariantType::Float)], VariantType::Nil, m_advance))
        .method(opt("capture", &[("name", VariantType::StringName), ("duration", VariantType::Float), ("trans_type", VariantType::Int), ("ease_type", VariantType::Int)], VariantType::Nil, m_capture))
        .method(opt("clear_caches", &[], VariantType::Nil, m_clear_caches))
        .method(opt("_post_process_key_value", &[("animation", VariantType::Object), ("track", VariantType::Int), ("value", VariantType::Nil), ("object_id", VariantType::Int), ("object_sub_idx", VariantType::Int)], VariantType::Nil, m_post_process))
        .method(opt("get_root_motion_position", &[], VariantType::Vector3, |object, args| m_root_motion(object, args, "root_motion_position")))
        .method(opt("get_root_motion_position_accumulator", &[], VariantType::Vector3, |object, args| m_root_motion(object, args, "root_motion_position_accumulator")))
        .method(opt("get_root_motion_rotation", &[], VariantType::Quaternion, |object, args| m_root_motion(object, args, "root_motion_rotation")))
        .method(opt("get_root_motion_rotation_accumulator", &[], VariantType::Quaternion, |object, args| m_root_motion(object, args, "root_motion_rotation_accumulator")))
        .method(opt("get_root_motion_scale", &[], VariantType::Vector3, |object, args| m_root_motion(object, args, "root_motion_scale")))
        .method(opt("get_root_motion_scale_accumulator", &[], VariantType::Vector3, |object, args| m_root_motion(object, args, "root_motion_scale_accumulator")));
    register_class(mixer).expect("AnimationMixer");

    let player = AnimationMixerState::register(ClassInfo::new("AnimationPlayer", Some("AnimationMixer")))
        .constructor(|| Box::new(player_default_state()))
        .method(opt("animation_get_next", &[("animation", VariantType::StringName)], VariantType::StringName, m_get_next))
        .method(opt("animation_set_next", &[("animation", VariantType::StringName), ("next_animation", VariantType::StringName)], VariantType::Nil, m_set_next))
        .method(opt("clear_queue", &[], VariantType::Nil, m_clear_queue))
        .method(opt("get_blend_time", &[("animation_from", VariantType::StringName), ("animation_to", VariantType::StringName)], VariantType::Float, m_get_blend))
        .method(opt("set_blend_time", &[("animation_from", VariantType::StringName), ("animation_to", VariantType::StringName), ("sec", VariantType::Float)], VariantType::Nil, m_set_blend))
        .method(opt("get_method_call_mode", &[], VariantType::Int, |object, _args| Ok(g(object, "method_call_mode"))))
        .method(opt("set_method_call_mode", &[("mode", VariantType::Int)], VariantType::Nil, |object, args| { s(object, "method_call_mode", args.first().cloned().unwrap_or(Variant::Int(0))); Ok(Variant::Nil) }))
        .method(opt("get_playing_speed", &[], VariantType::Float, m_playing_speed))
        .method(opt("get_process_callback", &[], VariantType::Int, |object, _args| Ok(g(object, "process_callback"))))
        .method(opt("set_process_callback", &[("mode", VariantType::Int)], VariantType::Nil, |object, args| { s(object, "process_callback", args.first().cloned().unwrap_or(Variant::Int(1))); Ok(Variant::Nil) }))
        .method(opt("get_queue", &[], VariantType::StringName, m_get_queue))
        .method(opt("get_root", &[], VariantType::NodePath, m_get_root))
        .method(opt("set_root", &[("path", VariantType::NodePath)], VariantType::Nil, m_set_root))
        .method(opt("get_section_end_time", &[], VariantType::Float, m_section_end))
        .method(opt("get_section_start_time", &[], VariantType::Float, m_section_start))
        .method(opt("has_section", &[], VariantType::Bool, m_has_section))
        .method(opt("is_animation_active", &[], VariantType::Bool, m_is_active))
        .method(opt("is_playing", &[], VariantType::Bool, m_is_playing))
        .method(opt("pause", &[], VariantType::Nil, m_pause))
        .method(opt("play", &[("name", VariantType::StringName), ("custom_blend", VariantType::Float), ("custom_speed", VariantType::Float), ("from_end", VariantType::Bool)], VariantType::Nil, m_play))
        .method(opt("play_backwards", &[("name", VariantType::StringName), ("custom_blend", VariantType::Float)], VariantType::Nil, m_play_backwards))
        .method(opt("play_section", &[("name", VariantType::StringName), ("start_time", VariantType::Float), ("end_time", VariantType::Float), ("custom_blend", VariantType::Float), ("custom_speed", VariantType::Float), ("from_end", VariantType::Bool)], VariantType::Nil, m_play_section))
        .method(opt("play_section_backwards", &[("name", VariantType::StringName), ("start_time", VariantType::Float), ("end_time", VariantType::Float), ("custom_blend", VariantType::Float)], VariantType::Nil, m_play_section_backwards))
        .method(opt("play_section_with_markers", &[("name", VariantType::StringName), ("start_marker", VariantType::StringName), ("end_marker", VariantType::StringName), ("custom_blend", VariantType::Float), ("custom_speed", VariantType::Float), ("from_end", VariantType::Bool)], VariantType::Nil, m_play_section_markers))
        .method(opt("play_section_with_markers_backwards", &[("name", VariantType::StringName), ("start_marker", VariantType::StringName), ("end_marker", VariantType::StringName), ("custom_blend", VariantType::Float)], VariantType::Nil, m_play_section_markers_backwards))
        .method(opt("play_with_capture", &[("name", VariantType::StringName), ("duration", VariantType::Float), ("custom_blend", VariantType::Float), ("custom_speed", VariantType::Float), ("from_end", VariantType::Bool), ("trans_type", VariantType::Int), ("ease_type", VariantType::Int)], VariantType::Nil, m_play_with_capture))
        .method(opt("queue", &[("name", VariantType::StringName)], VariantType::Nil, m_queue))
        .method(opt("reset_section", &[], VariantType::Nil, m_reset_section))
        .method(opt("seek", &[("seconds", VariantType::Float), ("update", VariantType::Bool), ("update_only", VariantType::Bool)], VariantType::Nil, m_seek))
        .method(opt("set_section", &[("start_time", VariantType::Float), ("end_time", VariantType::Float)], VariantType::Nil, m_set_section))
        .method(opt("set_section_with_markers", &[("start_marker", VariantType::StringName), ("end_marker", VariantType::StringName)], VariantType::Nil, m_set_section_markers))
        .method(opt("stop", &[("keep_state", VariantType::Bool)], VariantType::Nil, m_stop));
    register_class(player).expect("AnimationPlayer");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_node_classes();
        init_animation_classes();
        init_animation_player_classes();
        guard
    }

    fn make_animation() -> (bodot_core::object::ObjectHandle, u64) {
        let animation = Object::new("Animation").unwrap();
        let id = animation.lock().unwrap().get_instance_id().get_id();
        {
            let mut animation = animation.lock().unwrap();
            animation.set("length", Variant::Float(1.0));
            let track = animation
                .call("add_track", &[Variant::Int(0)])
                .unwrap()
                .as_int();
            animation
                .call(
                    "track_set_path",
                    &[
                        Variant::Int(track),
                        Variant::String(GString::from_utf8(".:position")),
                    ],
                )
                .unwrap();
            animation
                .call(
                    "track_insert_key",
                    &[
                        Variant::Int(track),
                        Variant::Float(0.0),
                        Variant::Vector2(bodot_core::math::Vector2::ZERO),
                        Variant::Float(1.0),
                    ],
                )
                .unwrap();
            animation
                .call(
                    "track_insert_key",
                    &[
                        Variant::Int(track),
                        Variant::Float(1.0),
                        Variant::Vector2(bodot_core::math::Vector2::new(10.0, 0.0)),
                        Variant::Float(1.0),
                    ],
                )
                .unwrap();
        }
        (animation, id)
    }

    fn with_library(
        player: &bodot_core::object::ObjectHandle,
        name: &str,
        animation_id: u64,
    ) -> bodot_core::object::ObjectHandle {
        let library = Object::new("AnimationLibrary").unwrap();
        let library_id = library.lock().unwrap().get_instance_id().get_id();
        library
            .lock()
            .unwrap()
            .call(
                "add_animation",
                &[
                    Variant::String(GString::from_utf8(name)),
                    Variant::Object(animation_id),
                ],
            )
            .unwrap();
        player
            .lock()
            .unwrap()
            .call(
                "add_animation_library",
                &[
                    Variant::String(GString::from_utf8("")),
                    Variant::Object(library_id),
                ],
            )
            .unwrap();
        library
    }

    #[test]
    fn mixer_libraries_and_lookup() {
        let _guard = setup();
        let player = Object::new("AnimationPlayer").unwrap();
        let (_animation, animation_id) = make_animation();
        let _library = with_library(&player, "move", animation_id);
        let mut player_lock = player.lock().unwrap();
        assert_eq!(
            player_lock
                .call("has_animation", &[Variant::String(GString::from_utf8("move"))])
                .unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            player_lock
                .call("has_animation_library", &[Variant::String(GString::from_utf8(""))])
                .unwrap(),
            Variant::Bool(true)
        );
        match player_lock.call("get_animation_list", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            player_lock
                .call("find_animation", &[Variant::Object(animation_id)])
                .unwrap(),
            Variant::String(GString::from_utf8("move"))
        );
        assert_eq!(
            player_lock
                .call("get_animation", &[Variant::String(GString::from_utf8("move"))])
                .unwrap(),
            Variant::Object(animation_id)
        );
    }

    #[test]
    fn player_advances_position_track() {
        let _guard = setup();
        let player = Object::new("AnimationPlayer").unwrap();
        let target = crate::node::make_node("Node2D", "Target").unwrap();
        let target_id = target.lock().unwrap().get_instance_id().get_id();
        player
            .lock()
            .unwrap()
            .call("add_child", &[Variant::Object(target_id)])
            .unwrap();
        let (_animation, animation_id) = make_animation();
        let _library = with_library(&player, "move", animation_id);
        {
            let mut player = player.lock().unwrap();
            player
                .call("set_root", &[Variant::String(GString::from_utf8("Target"))])
                .unwrap();
            player
                .call("play", &[Variant::String(GString::from_utf8("move"))])
                .unwrap();
            assert_eq!(player.call("is_playing", &[]).unwrap(), Variant::Bool(true));
            player.call("advance", &[Variant::Float(0.5)]).unwrap();
        }
        let position = {
            let target = target.lock().unwrap();
            target.get("position")
        };
        match position {
            Variant::Vector2(position) => assert!((position.x - 5.0).abs() < 0.01, "{position:?}"),
            other => panic!("unexpected {other:?}"),
        }
        {
            let mut player = player.lock().unwrap();
            player.call("advance", &[Variant::Float(0.5)]).unwrap();
            assert_eq!(
                player.call("is_playing", &[]).unwrap(),
                Variant::Bool(false)
            );
        }
        let position = {
            let target = target.lock().unwrap();
            target.get("position")
        };
        match position {
            Variant::Vector2(position) => assert!((position.x - 10.0).abs() < 0.01, "{position:?}"),
            other => panic!("unexpected {other:?}"),
        }
    }
}


