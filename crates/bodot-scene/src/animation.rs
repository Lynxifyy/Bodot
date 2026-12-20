//! `Animation`, `AnimationLibrary` and the tween classes.
//!
//! Tracks are stored as dictionaries in the object's state bag: each track has a
//! type, a path, flags and an array of keys (`time`, `value`, `transition`,
//! optional bezier handles, audio/method/animation payloads). Value, position,
//! rotation, scale and blend-shape interpolation are implemented for linear and
//! nearest modes; cubic interpolation falls back to linear, and `optimize` /
//! `compress` only mark tracks. `PARITY_LOG.md` records the caveats.

use crate::node::init_node_classes;
use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::{Color, Vector2, Vector3};
use bodot_core::object::{class_db, method, method_with_defaults, register_class, ClassInfo, Object};
use bodot_core::string::GString;
use bodot_core::variant::{Array, Dictionary, Variant, VariantType};

crate::prop_class! {
    AnimationState,
    "capture_included", Bool, Variant::Bool(false);
    "length", Float, Variant::Float(1.0);
    "loop_mode", Int, Variant::Int(0);
    "step", Float, Variant::Float(0.1);
}

crate::prop_class! {
    AnimationLibraryState,
    "dummy", Nil, Variant::Nil;
}

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

fn get_bag(object: &Object, name: &str) -> Variant {
    object
        .state::<AnimationState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_bag(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<AnimationState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn tracks(object: &Object) -> Array {
    match get_bag(object, "tracks") {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn set_tracks(object: &mut Object, array: Array) {
    set_bag(object, "tracks", Variant::Array(array));
}

fn markers(object: &Object) -> Array {
    match get_bag(object, "markers") {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn set_markers(object: &mut Object, array: Array) {
    set_bag(object, "markers", Variant::Array(array));
}

fn track_of(object: &Object, index: i64) -> Option<Dictionary> {
    usize::try_from(index)
        .ok()
        .and_then(|index| tracks(object).get(index))
        .and_then(|value| match value {
            Variant::Dictionary(track) => Some(track),
            _ => None,
        })
}

fn store_track(object: &mut Object, index: usize, track: Dictionary) {
    let array = tracks(object);
    array.set(index, Variant::Dictionary(track));
    set_tracks(object, array);
}

fn field(track: &Dictionary, name: &str) -> Variant {
    track.get(&key(name)).unwrap_or(Variant::Nil)
}

fn put(track: &mut Dictionary, name: &str, value: Variant) {
    track.insert(key(name), value);
}

fn keys_of(track: &Dictionary) -> Array {
    match field(track, "keys") {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn key_of(track: &Dictionary, index: i64) -> Option<Dictionary> {
    usize::try_from(index)
        .ok()
        .and_then(|index| keys_of(track).get(index))
        .and_then(|value| match value {
            Variant::Dictionary(entry) => Some(entry),
            _ => None,
        })
}

fn new_track(kind: i64, path: &str) -> Dictionary {
    let mut track = Dictionary::new();
    put(&mut track, "type", Variant::Int(kind));
    put(&mut track, "path", Variant::String(GString::from_utf8(path)));
    put(&mut track, "keys", Variant::Array(Array::new()));
    put(&mut track, "enabled", Variant::Bool(true));
    put(&mut track, "interp", Variant::Int(0));
    put(&mut track, "loop_wrap", Variant::Bool(true));
    put(&mut track, "imported", Variant::Bool(false));
    put(&mut track, "compressed", Variant::Bool(false));
    put(&mut track, "update_mode", Variant::Int(0));
    put(&mut track, "use_blend", Variant::Bool(true));
    track
}

fn new_key(time: f64, value: Variant) -> Dictionary {
    let mut entry = Dictionary::new();
    put(&mut entry, "time", Variant::Float(time));
    put(&mut entry, "value", value);
    put(&mut entry, "transition", Variant::Float(1.0));
    entry
}

fn insert_key(track: &mut Dictionary, entry: Dictionary) -> i64 {
    let time = match field(&entry, "time") {
        Variant::Float(time) => time,
        _ => 0.0,
    };
    let array = keys_of(track);
    let mut position = array.size();
    for index in 0..array.size() {
        let existing = match array.get(index) {
            Some(Variant::Dictionary(existing)) => existing,
            _ => continue,
        };
        if let Variant::Float(existing_time) = field(&existing, "time") {
            if existing_time > time {
                position = index;
                break;
            }
        }
    }
    array.insert(position, Variant::Dictionary(entry));
    put(track, "keys", Variant::Array(array));
    position as i64
}

fn lerp_variant(from: &Variant, to: &Variant, weight: f64) -> Variant {
    match (from, to) {
        (Variant::Float(a), Variant::Float(b)) => Variant::Float(a + (b - a) * weight),
        (Variant::Int(a), Variant::Int(b)) => {
            Variant::Float(*a as f64 + (*b - *a) as f64 * weight)
        }
        (Variant::Float(a), Variant::Int(b)) => {
            Variant::Float(*a + (*b as f64 - *a) * weight)
        }
        (Variant::Int(a), Variant::Float(b)) => {
            Variant::Float(*a as f64 + (*b - *a as f64) * weight)
        }
        (Variant::Vector2(a), Variant::Vector2(b)) => Variant::Vector2(Vector2::new(
            a.x + (b.x - a.x) * weight as f32,
            a.y + (b.y - a.y) * weight as f32,
        )),
        (Variant::Vector3(a), Variant::Vector3(b)) => Variant::Vector3(Vector3::new(
            a.x + (b.x - a.x) * weight as f32,
            a.y + (b.y - a.y) * weight as f32,
            a.z + (b.z - a.z) * weight as f32,
        )),
        (Variant::Color(a), Variant::Color(b)) => {
            let w = weight as f32;
            Variant::Color(Color {
                r: a.r + (b.r - a.r) * w,
                g: a.g + (b.g - a.g) * w,
                b: a.b + (b.b - a.b) * w,
                a: a.a + (b.a - a.a) * w,
            })
        }
        _ => {
            if weight >= 1.0 {
                to.clone()
            } else {
                from.clone()
            }
        }
    }
}

fn interpolate_track(track: &Dictionary, time: f64) -> Variant {
    let keys = keys_of(track);
    if keys.size() == 0 {
        return Variant::Nil;
    }
    let first = key_of(track, 0).unwrap_or_default();
    let last = key_of(track, keys.size() as i64 - 1).unwrap_or_default();
    let first_time = match field(&first, "time") {
        Variant::Float(time) => time,
        _ => 0.0,
    };
    if time <= first_time {
        return field(&first, "value");
    }
    let last_time = match field(&last, "time") {
        Variant::Float(time) => time,
        _ => 0.0,
    };
    if time >= last_time {
        return field(&last, "value");
    }
    let nearest = matches!(field(track, "interp"), Variant::Int(1));
    let discrete = matches!(field(track, "update_mode"), Variant::Int(1));
    for index in 0..keys.size() - 1 {
        let a = key_of(track, index as i64).unwrap_or_default();
        let b = key_of(track, index as i64 + 1).unwrap_or_default();
        let (ta, tb) = match (field(&a, "time"), field(&b, "time")) {
            (Variant::Float(a), Variant::Float(b)) => (a, b),
            _ => continue,
        };
        if time < ta || time > tb {
            continue;
        }
        let from = field(&a, "value");
        let to = field(&b, "value");
        if nearest || discrete || tb <= ta {
            return if time - ta < (tb - ta) / 2.0 { from } else { to };
        }
        let transition = match field(&a, "transition") {
            Variant::Float(transition) => transition,
            _ => 1.0,
        };
        let linear = ((time - ta) / (tb - ta)) as f32;
        let weight = if (transition - 1.0).abs() < f32::EPSILON as f64 {
            linear as f64
        } else {
            linear.powf(transition as f32) as f64
        };
        return lerp_variant(&from, &to, weight);
    }
    field(&last, "value")
}

fn with_track<R>(
    object: &mut Object,
    index: i64,
    action: impl FnOnce(&mut Dictionary) -> R,
) -> Option<R> {
    let mut track = track_of(object, index)?;
    let result = action(&mut track);
    store_track(object, index as usize, track);
    Some(result)
}

fn with_key<R>(
    object: &mut Object,
    index: i64,
    key_index: i64,
    action: impl FnOnce(&mut Dictionary) -> R,
) -> Option<R> {
    with_track(object, index, |track| {
        let mut entry = key_of(track, key_index)?;
        let result = action(&mut entry);
        let keys = keys_of(track);
        keys.set(key_index as usize, Variant::Dictionary(entry));
        put(track, "keys", Variant::Array(keys));
        Some(result)
    })
    .flatten()
}

fn m_add_track(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let kind = args.first().map(|value| value.as_int()).unwrap_or(0);
    let at = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let array = tracks(object);
    let track = new_track(kind, "");
    let position = if at < 0 || at as usize >= array.size() {
        array.size()
    } else {
        at as usize
    };
    array.insert(position, Variant::Dictionary(track));
    set_tracks(object, array);
    Ok(Variant::Int(position as i64))
}

fn m_remove_track(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    if let Ok(index) = usize::try_from(index) {
        let array = tracks(object);
        if index < array.size() {
            array.remove_at(index);
            set_tracks(object, array);
        }
    }
    Ok(Variant::Nil)
}

fn m_track_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(tracks(object).size() as i64))
}

fn m_track_get_type(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .map(|track| field(&track, "type"))
        .unwrap_or(Variant::Int(-1)))
}

fn m_track_get_path(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .map(|track| field(&track, "path"))
        .unwrap_or_else(|| Variant::String(GString::from_utf8(""))))
}

fn m_track_set_path(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let path = args.get(1).cloned().unwrap_or_else(|| Variant::String(GString::from_utf8("")));
    with_track(object, index, |track| put(track, "path", path));
    Ok(Variant::Nil)
}

fn m_track_insert_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let time = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    let transition = args.get(3).map(|value| value.as_float()).unwrap_or(1.0);
    let mut entry = new_key(time, value);
    put(&mut entry, "transition", Variant::Float(transition));
    let result = with_track(object, index, |track| insert_key(track, entry)).unwrap_or(-1);
    Ok(Variant::Int(result))
}

fn m_track_remove_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    with_track(object, index, |track| {
        if let Ok(key_index) = usize::try_from(key_index) {
            let keys = keys_of(track);
            if key_index < keys.size() {
                keys.remove_at(key_index);
                put(track, "keys", Variant::Array(keys));
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_track_remove_key_at_time(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let time = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    with_track(object, index, |track| {
        let keys = keys_of(track);
        for position in 0..keys.size() {
            let matches = match keys.get(position) {
                Some(Variant::Dictionary(entry)) => matches!(field(&entry, "time"), Variant::Float(t) if (t - time).abs() < 1e-9),
                _ => false,
            };
            if matches {
                keys.remove_at(position);
                put(track, "keys", Variant::Array(keys));
                break;
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_track_find_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let time = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    let mode = args.get(2).map(|value| value.as_int()).unwrap_or(0);
    let limit = args.get(3).map(|value| value.as_bool()).unwrap_or(false);
    let Some(track) = track_of(object, index) else {
        return Ok(Variant::Int(-1));
    };
    let keys = keys_of(&track);
    let mut best: i64 = -1;
    for position in 0..keys.size() {
        let Some(Variant::Dictionary(entry)) = keys.get(position) else {
            continue;
        };
        let Some(Variant::Float(key_time)) = Some(field(&entry, "time")) else {
            continue;
        };
        let candidate = match mode {
            1 if key_time <= time => true,
            2 if key_time >= time => true,
            _ => (key_time - time).abs() < 1e-9,
        };
        if candidate {
            best = position as i64;
            if mode == 0 {
                break;
            }
        }
    }
    if limit && best < 0 && keys.size() > 0 {
        best = (keys.size() - 1) as i64;
    }
    Ok(Variant::Int(best))
}

fn m_track_key_count(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .map(|track| Variant::Int(keys_of(&track).size() as i64))
        .unwrap_or(Variant::Int(0)))
}

fn m_track_get_key_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .and_then(|track| key_of(&track, key_index))
        .map(|entry| field(&entry, "value"))
        .unwrap_or(Variant::Nil))
}

fn m_track_set_key_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    with_key(object, index, key_index, |entry| put(entry, "value", value));
    Ok(Variant::Nil)
}

fn m_track_get_key_time(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .and_then(|track| key_of(&track, key_index))
        .map(|entry| field(&entry, "time"))
        .unwrap_or(Variant::Float(0.0)))
}

fn m_track_set_key_time(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let time = args.get(2).map(|value| value.as_float()).unwrap_or(0.0);
    with_key(object, index, key_index, |entry| put(entry, "time", Variant::Float(time)));
    Ok(Variant::Nil)
}

fn m_track_get_key_transition(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .and_then(|track| key_of(&track, key_index))
        .map(|entry| field(&entry, "transition"))
        .unwrap_or(Variant::Float(1.0)))
}

fn m_track_set_key_transition(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let transition = args.get(2).map(|value| value.as_float()).unwrap_or(1.0);
    with_key(object, index, key_index, |entry| {
        put(entry, "transition", Variant::Float(transition))
    });
    Ok(Variant::Nil)
}

fn m_track_flag(object: &mut Object, args: &[Variant], name: &'static str) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .map(|track| field(&track, name))
        .unwrap_or(Variant::Nil))
}

fn m_track_set_flag(object: &mut Object, args: &[Variant], name: &'static str) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    with_track(object, index, |track| put(track, name, value));
    Ok(Variant::Nil)
}

fn m_interpolate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let time = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    Ok(track_of(object, index)
        .map(|track| interpolate_track(&track, time))
        .unwrap_or(Variant::Nil))
}


fn m_update_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_track_flag(object, args, "update_mode")
}

fn m_set_update_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_track_set_flag(object, args, "update_mode")
}

fn m_track_move(object: &mut Object, args: &[Variant], direction: i64) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let target = args.get(1).map(|value| value.as_int()).unwrap_or(index + direction);
    let target = if direction == 0 { target } else { index + direction };
    let array = tracks(object);
    if index < 0 || target < 0 || index as usize >= array.size() || target as usize >= array.size() {
        return Ok(Variant::Nil);
    }
    let track = array.get(index as usize).unwrap_or(Variant::Nil);
    array.remove_at(index as usize);
    array.insert(target as usize, track);
    set_tracks(object, array);
    Ok(Variant::Nil)
}

fn m_track_swap(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let with = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let array = tracks(object);
    if index < 0 || with < 0 || index as usize >= array.size() || with as usize >= array.size() {
        return Ok(Variant::Nil);
    }
    let a = array.get(index as usize).unwrap_or(Variant::Nil);
    let b = array.get(with as usize).unwrap_or(Variant::Nil);
    array.set(index as usize, b);
    array.set(with as usize, a);
    set_tracks(object, array);
    Ok(Variant::Nil)
}

fn m_copy_track(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let target = match args.get(1) {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    let Some(track) = track_of(object, index) else {
        return Ok(Variant::Nil);
    };
    if target != 0 {
        if let Some(handle) = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(target)) {
            let mut animation = handle.lock().unwrap_or_else(|error| error.into_inner());
            if animation.state::<AnimationState>().is_some() {
                let array = tracks(&animation);
                array.push_back(Variant::Dictionary(track));
                set_tracks(&mut animation, array);
            }
        }
    }
    Ok(Variant::Nil)
}

fn m_find_track(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = args.first().map(|value| value.to_string()).unwrap_or_default();
    let kind = args.get(1).map(|value| value.as_int()).unwrap_or(0);
    let array = tracks(object);
    for index in 0..array.size() {
        let Some(Variant::Dictionary(track)) = array.get(index) else {
            continue;
        };
        let track_path = field(&track, "path").to_string();
        let track_type = field(&track, "type").as_int();
        if track_path == path && (kind < 0 || track_type == kind) {
            return Ok(Variant::Int(index as i64));
        }
    }
    Ok(Variant::Int(-1))
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_tracks(object, Array::new());
    set_markers(object, Array::new());
    Ok(Variant::Nil)
}

fn m_mark_tracks(object: &mut Object, _args: &[Variant], flag: &'static str) -> Result<Variant, String> {
    let array = tracks(object);
    for index in 0..array.size() {
        if let Some(Variant::Dictionary(mut track)) = array.get(index) {
            put(&mut track, flag, Variant::Bool(true));
            array.set(index, Variant::Dictionary(track));
        }
    }
    set_tracks(object, array);
    Ok(Variant::Nil)
}

fn m_optimize(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    m_mark_tracks(object, &[], "compressed")
}

fn m_compress(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    m_mark_tracks(object, &[], "compressed")
}

fn m_add_marker(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let time = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    let mut marker = Dictionary::new();
    put(&mut marker, "name", Variant::String(GString::from_utf8(&name)));
    put(&mut marker, "time", Variant::Float(time));
    put(&mut marker, "color", Variant::Color(Color::WHITE));
    let array = markers(object);
    array.push_back(Variant::Dictionary(marker));
    set_markers(object, array);
    Ok(Variant::Nil)
}

fn m_remove_marker(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let array = markers(object);
    for index in 0..array.size() {
        let matches = match array.get(index) {
            Some(Variant::Dictionary(marker)) => field(&marker, "name").to_string() == name,
            _ => false,
        };
        if matches {
            array.remove_at(index);
            break;
        }
    }
    set_markers(object, array);
    Ok(Variant::Nil)
}

fn marker_of(object: &Object, name: &str) -> Option<Dictionary> {
    let array = markers(object);
    for index in 0..array.size() {
        if let Some(Variant::Dictionary(marker)) = array.get(index) {
            if field(&marker, "name").to_string() == name {
                return Some(marker);
            }
        }
    }
    None
}

fn m_has_marker(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(Variant::Bool(marker_of(object, &name).is_some()))
}

fn m_marker_time(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(marker_of(object, &name)
        .map(|marker| field(&marker, "time"))
        .unwrap_or(Variant::Float(0.0)))
}

fn m_marker_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(marker_of(object, &name)
        .map(|marker| field(&marker, "color"))
        .unwrap_or(Variant::Color(Color::WHITE)))
}

fn m_set_marker_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let color = args.get(1).cloned().unwrap_or(Variant::Color(Color::WHITE));
    let array = markers(object);
    for index in 0..array.size() {
        if let Some(Variant::Dictionary(mut marker)) = array.get(index) {
            if field(&marker, "name").to_string() == name {
                put(&mut marker, "color", color);
                array.set(index, Variant::Dictionary(marker));
                break;
            }
        }
    }
    set_markers(object, array);
    Ok(Variant::Nil)
}

fn m_marker_names(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = bodot_core::variant::PackedStringArray::new();
    let array = markers(object);
    for index in 0..array.size() {
        if let Some(Variant::Dictionary(marker)) = array.get(index) {
            names.push_back(GString::from_utf8(&field(&marker, "name").to_string()));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_marker_at_time(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let time = args.first().map(|value| value.as_float()).unwrap_or(0.0);
    let array = markers(object);
    for index in 0..array.size() {
        if let Some(Variant::Dictionary(marker)) = array.get(index) {
            if let Variant::Float(marker_time) = field(&marker, "time") {
                if (marker_time - time).abs() < 1e-9 {
                    return Ok(Variant::String(GString::from_utf8(
                        &field(&marker, "name").to_string(),
                    )));
                }
            }
        }
    }
    Ok(Variant::String(GString::from_utf8("")))
}

fn m_next_marker(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let time = args.first().map(|value| value.as_float()).unwrap_or(0.0);
    let array = markers(object);
    let mut best: Option<(f64, String)> = None;
    for index in 0..array.size() {
        if let Some(Variant::Dictionary(marker)) = array.get(index) {
            if let Variant::Float(marker_time) = field(&marker, "time") {
                if marker_time > time && best.as_ref().map(|(t, _)| marker_time < *t).unwrap_or(true) {
                    best = Some((marker_time, field(&marker, "name").to_string()));
                }
            }
        }
    }
    Ok(Variant::String(GString::from_utf8(
        &best.map(|(_, name)| name).unwrap_or_default(),
    )))
}

fn m_prev_marker(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let time = args.first().map(|value| value.as_float()).unwrap_or(0.0);
    let array = markers(object);
    let mut best: Option<(f64, String)> = None;
    for index in 0..array.size() {
        if let Some(Variant::Dictionary(marker)) = array.get(index) {
            if let Variant::Float(marker_time) = field(&marker, "time") {
                if marker_time < time && best.as_ref().map(|(t, _)| marker_time > *t).unwrap_or(true) {
                    best = Some((marker_time, field(&marker, "name").to_string()));
                }
            }
        }
    }
    Ok(Variant::String(GString::from_utf8(
        &best.map(|(_, name)| name).unwrap_or_default(),
    )))
}

fn insert_with(object: &mut Object, args: &[Variant], extra: impl FnOnce(&mut Dictionary, &[Variant])) -> i64 {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let time = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    let mut entry = new_key(time, value);
    extra(&mut entry, args);
    with_track(object, index, |track| insert_key(track, entry)).unwrap_or(-1)
}

fn m_position_insert(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(insert_with(object, args, |_, _| {})))
}

fn m_rotation_insert(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(insert_with(object, args, |_, _| {})))
}

fn m_scale_insert(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(insert_with(object, args, |_, _| {})))
}

fn m_blend_shape_insert(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(insert_with(object, args, |_, _| {})))
}

fn m_bezier_insert(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let result = insert_with(object, args, |entry, args| {
        put(entry, "in_handle", args.get(3).cloned().unwrap_or(Variant::Vector2(Vector2::ZERO)));
        put(entry, "out_handle", args.get(4).cloned().unwrap_or(Variant::Vector2(Vector2::ZERO)));
    });
    Ok(Variant::Int(result))
}

fn m_bezier_field(object: &mut Object, args: &[Variant], name: &'static str) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    Ok(track_of(object, index)
        .and_then(|track| key_of(&track, key_index))
        .map(|entry| field(&entry, name))
        .unwrap_or(Variant::Nil))
}

fn m_bezier_set_field(object: &mut Object, args: &[Variant], name: &'static str) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let key_index = args.get(1).map(|value| value.as_int()).unwrap_or(-1);
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    with_key(object, index, key_index, |entry| put(entry, name, value));
    Ok(Variant::Nil)
}

fn m_audio_insert(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let result = insert_with(object, args, |entry, args| {
        put(entry, "stream", args.get(2).cloned().unwrap_or(Variant::Nil));
        put(entry, "start_offset", args.get(3).cloned().unwrap_or(Variant::Float(0.0)));
        put(entry, "end_offset", args.get(4).cloned().unwrap_or(Variant::Float(0.0)));
    });
    Ok(Variant::Int(result))
}

fn m_audio_use_blend(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_track_flag(object, args, "use_blend")
}

fn m_audio_set_use_blend(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_track_set_flag(object, args, "use_blend")
}

fn m_method_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_bezier_field(object, args, "method")
}

fn m_method_params(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(match m_bezier_field(object, args, "params")? {
        Variant::Array(array) => Variant::Array(array),
        _ => Variant::Array(Array::new()),
    })
}

fn m_animation_insert(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let result = insert_with(object, args, |entry, args| {
        put(entry, "animation", args.get(2).cloned().unwrap_or(Variant::Nil));
    });
    Ok(Variant::Int(result))
}

fn m_animation_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(match m_bezier_field(object, args, "animation")? {
        Variant::Nil => Variant::String(GString::from_utf8("")),
        other => other,
    })
}

fn m_animation_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_bezier_set_field(object, args, "animation")
}

fn library_bag(object: &Object) -> Dictionary {
    match object
        .state::<AnimationLibraryState>()
        .and_then(|state| state.values.get("animations").cloned())
    {
        Some(Variant::Dictionary(dictionary)) => dictionary,
        _ => Dictionary::new(),
    }
}

fn set_library_bag(object: &mut Object, dictionary: Dictionary) {
    if let Some(state) = object.state_mut::<AnimationLibraryState>() {
        state
            .values
            .insert("animations".to_string(), Variant::Dictionary(dictionary));
    }
}

fn m_library_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let animation = args.get(1).cloned().unwrap_or(Variant::Nil);
    let dictionary = library_bag(object);
    dictionary.insert(Variant::String(GString::from_utf8(&name)), animation);
    set_library_bag(object, dictionary);
    Ok(Variant::Nil)
}

fn m_library_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    let dictionary = library_bag(object);
    dictionary.erase(&Variant::String(GString::from_utf8(&name)));
    set_library_bag(object, dictionary);
    Ok(Variant::Nil)
}

fn m_library_rename(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = args.first().map(|value| value.to_string()).unwrap_or_default();
    let to = args.get(1).map(|value| value.to_string()).unwrap_or_default();
    let dictionary = library_bag(object);
    let key = Variant::String(GString::from_utf8(&from));
    if let Some(value) = dictionary.get(&key) {
        dictionary.erase(&key);
        dictionary.insert(Variant::String(GString::from_utf8(&to)), value);
    }
    set_library_bag(object, dictionary);
    Ok(Variant::Nil)
}

fn m_library_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(Variant::Bool(
        library_bag(object)
            .get(&Variant::String(GString::from_utf8(&name)))
            .is_some(),
    ))
}

fn m_library_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = args.first().map(|value| value.to_string()).unwrap_or_default();
    Ok(library_bag(object)
        .get(&Variant::String(GString::from_utf8(&name)))
        .unwrap_or(Variant::Nil))
}

fn m_library_list(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = bodot_core::variant::PackedStringArray::new();
    for key in library_bag(object).keys() {
        names.push_back(GString::from_utf8(&key.to_string()));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_library_list_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(library_bag(object).size() as i64))
}

macro_rules! flag_get {
    ($name:ident, $field:literal) => {
        fn $name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
            m_track_flag(object, args, $field)
        }
    };
}

macro_rules! flag_set {
    ($name:ident, $field:literal) => {
        fn $name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
            m_track_set_flag(object, args, $field)
        }
    };
}

flag_get!(m_interp_get, "interp");
flag_set!(m_interp_set, "interp");
flag_get!(m_loop_wrap_get, "loop_wrap");
flag_set!(m_loop_wrap_set, "loop_wrap");
flag_get!(m_enabled_get, "enabled");
flag_set!(m_enabled_set, "enabled");
flag_get!(m_imported_get, "imported");
flag_set!(m_imported_set, "imported");
flag_get!(m_compressed_get, "compressed");
flag_get!(m_bezier_value_get, "value");
flag_set!(m_bezier_value_set, "value");
flag_get!(m_bezier_in_get, "in_handle");
flag_set!(m_bezier_in_set, "in_handle");
flag_get!(m_bezier_out_get, "out_handle");
flag_set!(m_bezier_out_set, "out_handle");
flag_get!(m_audio_stream_get, "stream");
flag_set!(m_audio_stream_set, "stream");
flag_get!(m_audio_start_get, "start_offset");
flag_set!(m_audio_start_set, "start_offset");
flag_get!(m_audio_end_get, "end_offset");
flag_set!(m_audio_end_set, "end_offset");

fn m_move_up(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_track_move(object, args, -1)
}

fn m_move_down(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_track_move(object, args, 1)
}

fn m_move_to(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_track_move(object, args, 0)
}

type Handler = fn(&mut Object, &[Variant]) -> Result<Variant, String>;

type MethodRow = (
    &'static str,
    &'static [(&'static str, VariantType)],
    VariantType,
    Handler,
);

const ANIMATION_METHODS: &[MethodRow] = &[
    ("add_track", &[("type", VariantType::Int), ("at_position", VariantType::Int)], VariantType::Int, m_add_track),
    ("remove_track", &[("track_idx", VariantType::Int)], VariantType::Nil, m_remove_track),
    ("get_track_count", &[], VariantType::Int, m_track_count),
    ("track_get_type", &[("track_idx", VariantType::Int)], VariantType::Int, m_track_get_type),
    ("track_get_path", &[("track_idx", VariantType::Int)], VariantType::NodePath, m_track_get_path),
    ("track_set_path", &[("track_idx", VariantType::Int), ("path", VariantType::NodePath)], VariantType::Nil, m_track_set_path),
    ("track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("key", VariantType::Nil), ("transition", VariantType::Float)], VariantType::Int, m_track_insert_key),
    ("track_remove_key", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Nil, m_track_remove_key),
    ("track_remove_key_at_time", &[("track_idx", VariantType::Int), ("time", VariantType::Float)], VariantType::Nil, m_track_remove_key_at_time),
    ("track_find_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("find_mode", VariantType::Int), ("limit", VariantType::Bool)], VariantType::Int, m_track_find_key),
    ("track_get_key_value", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Nil, m_track_get_key_value),
    ("track_set_key_value", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("value", VariantType::Nil)], VariantType::Nil, m_track_set_key_value),
    ("track_get_key_count", &[("track_idx", VariantType::Int)], VariantType::Int, m_track_key_count),
    ("track_get_key_time", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Float, m_track_get_key_time),
    ("track_set_key_time", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("time", VariantType::Float)], VariantType::Nil, m_track_set_key_time),
    ("track_get_key_transition", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Float, m_track_get_key_transition),
    ("track_set_key_transition", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("transition", VariantType::Float)], VariantType::Nil, m_track_set_key_transition),
    ("track_get_interpolation_type", &[("track_idx", VariantType::Int)], VariantType::Int, m_interp_get),
    ("track_set_interpolation_type", &[("track_idx", VariantType::Int), ("interpolation", VariantType::Int)], VariantType::Nil, m_interp_set),
    ("track_get_interpolation_loop_wrap", &[("track_idx", VariantType::Int)], VariantType::Bool, m_loop_wrap_get),
    ("track_set_interpolation_loop_wrap", &[("track_idx", VariantType::Int), ("interpolation", VariantType::Bool)], VariantType::Nil, m_loop_wrap_set),
    ("track_is_enabled", &[("track_idx", VariantType::Int)], VariantType::Bool, m_enabled_get),
    ("track_set_enabled", &[("track_idx", VariantType::Int), ("enabled", VariantType::Bool)], VariantType::Nil, m_enabled_set),
    ("track_is_imported", &[("track_idx", VariantType::Int)], VariantType::Bool, m_imported_get),
    ("track_set_imported", &[("track_idx", VariantType::Int), ("imported", VariantType::Bool)], VariantType::Nil, m_imported_set),
    ("track_is_compressed", &[("track_idx", VariantType::Int)], VariantType::Bool, m_compressed_get),
    ("track_move_up", &[("track_idx", VariantType::Int)], VariantType::Nil, m_move_up),
    ("track_move_down", &[("track_idx", VariantType::Int)], VariantType::Nil, m_move_down),
    ("track_move_to", &[("track_idx", VariantType::Int), ("to_idx", VariantType::Int)], VariantType::Nil, m_move_to),
    ("track_swap", &[("track_idx", VariantType::Int), ("with_idx", VariantType::Int)], VariantType::Nil, m_track_swap),
    ("copy_track", &[("track_idx", VariantType::Int), ("to_animation", VariantType::Object)], VariantType::Nil, m_copy_track),
    ("find_track", &[("path", VariantType::NodePath), ("type", VariantType::Int)], VariantType::Int, m_find_track),
    ("clear", &[], VariantType::Nil, m_clear),
    ("optimize", &[("insert_at", VariantType::Int)], VariantType::Nil, m_optimize),
    ("compress", &[("insert_at", VariantType::Int)], VariantType::Nil, m_compress),
    ("value_track_get_update_mode", &[("track_idx", VariantType::Int)], VariantType::Int, m_update_mode),
    ("value_track_set_update_mode", &[("track_idx", VariantType::Int), ("mode", VariantType::Int)], VariantType::Nil, m_set_update_mode),
    ("value_track_interpolate", &[("track_idx", VariantType::Int), ("time_sec", VariantType::Float)], VariantType::Nil, m_interpolate),
    ("position_track_interpolate", &[("track_idx", VariantType::Int), ("time_sec", VariantType::Float)], VariantType::Vector3, m_interpolate),
    ("rotation_track_interpolate", &[("track_idx", VariantType::Int), ("time_sec", VariantType::Float)], VariantType::Nil, m_interpolate),
    ("scale_track_interpolate", &[("track_idx", VariantType::Int), ("time_sec", VariantType::Float)], VariantType::Vector3, m_interpolate),
    ("blend_shape_track_interpolate", &[("track_idx", VariantType::Int), ("time_sec", VariantType::Float)], VariantType::Float, m_interpolate),
    ("position_track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("position", VariantType::Vector3)], VariantType::Int, m_position_insert),
    ("rotation_track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("rotation", VariantType::Nil)], VariantType::Int, m_rotation_insert),
    ("scale_track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("scale", VariantType::Vector3)], VariantType::Int, m_scale_insert),
    ("blend_shape_track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("amount", VariantType::Float)], VariantType::Int, m_blend_shape_insert),
    ("bezier_track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("value", VariantType::Float), ("in_handle", VariantType::Vector2), ("out_handle", VariantType::Vector2)], VariantType::Int, m_bezier_insert),
    ("bezier_track_set_key_value", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("value", VariantType::Float)], VariantType::Nil, m_bezier_value_set),
    ("bezier_track_set_key_in_handle", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("in_handle", VariantType::Vector2)], VariantType::Nil, m_bezier_in_set),
    ("bezier_track_set_key_out_handle", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("out_handle", VariantType::Vector2)], VariantType::Nil, m_bezier_out_set),
    ("bezier_track_get_key_value", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Float, m_bezier_value_get),
    ("bezier_track_get_key_in_handle", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Vector2, m_bezier_in_get),
    ("bezier_track_get_key_out_handle", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Vector2, m_bezier_out_get),
    ("bezier_track_interpolate", &[("track_idx", VariantType::Int), ("time", VariantType::Float)], VariantType::Float, m_interpolate),
    ("audio_track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("stream", VariantType::Object), ("start_offset", VariantType::Float), ("end_offset", VariantType::Float)], VariantType::Int, m_audio_insert),
    ("audio_track_set_key_stream", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("stream", VariantType::Object)], VariantType::Nil, m_audio_stream_set),
    ("audio_track_set_key_start_offset", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("offset", VariantType::Float)], VariantType::Nil, m_audio_start_set),
    ("audio_track_set_key_end_offset", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("offset", VariantType::Float)], VariantType::Nil, m_audio_end_set),
    ("audio_track_get_key_stream", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Object, m_audio_stream_get),
    ("audio_track_get_key_start_offset", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Float, m_audio_start_get),
    ("audio_track_get_key_end_offset", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Float, m_audio_end_get),
    ("audio_track_set_use_blend", &[("track_idx", VariantType::Int), ("enable", VariantType::Bool)], VariantType::Nil, m_audio_set_use_blend),
    ("audio_track_is_use_blend", &[("track_idx", VariantType::Int)], VariantType::Bool, m_audio_use_blend),
    ("method_track_get_name", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::StringName, m_method_name),
    ("method_track_get_params", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::Array, m_method_params),
    ("animation_track_insert_key", &[("track_idx", VariantType::Int), ("time", VariantType::Float), ("animation", VariantType::StringName)], VariantType::Int, m_animation_insert),
    ("animation_track_set_key_animation", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int), ("animation", VariantType::StringName)], VariantType::Nil, m_animation_set),
    ("animation_track_get_key_animation", &[("track_idx", VariantType::Int), ("key_idx", VariantType::Int)], VariantType::StringName, m_animation_get),
    ("add_marker", &[("name", VariantType::StringName), ("time", VariantType::Float)], VariantType::Nil, m_add_marker),
    ("remove_marker", &[("name", VariantType::StringName)], VariantType::Nil, m_remove_marker),
    ("has_marker", &[("name", VariantType::StringName)], VariantType::Bool, m_has_marker),
    ("get_marker_at_time", &[("time", VariantType::Float)], VariantType::StringName, m_marker_at_time),
    ("get_next_marker", &[("time", VariantType::Float)], VariantType::StringName, m_next_marker),
    ("get_prev_marker", &[("time", VariantType::Float)], VariantType::StringName, m_prev_marker),
    ("get_marker_time", &[("name", VariantType::StringName)], VariantType::Float, m_marker_time),
    ("get_marker_color", &[("name", VariantType::StringName)], VariantType::Color, m_marker_color),
    ("set_marker_color", &[("name", VariantType::StringName), ("color", VariantType::Color)], VariantType::Nil, m_set_marker_color),
    ("get_marker_names", &[], VariantType::PackedStringArray, m_marker_names),
];

/// Registers `Animation` and `AnimationLibrary`.
pub fn init_animation_classes() {
    init_node_classes();
    init_resource_classes();
    if class_db().class_exists("Animation") {
        return;
    }
    let mut builder = AnimationState::register(ClassInfo::new("Animation", Some("Resource")))
        .constructor(|| Box::new(AnimationState::default()));
    for (name, args, return_type, handler) in ANIMATION_METHODS {
        // Every parameter is optional: handlers default missing arguments.
        let defaults = vec![Variant::Nil; args.len()];
        builder = builder.method(method_with_defaults(
            name,
            args,
            &defaults,
            *return_type,
            *handler,
        ));
    }
    register_class(builder).expect("Animation");

    let library = AnimationLibraryState::register(ClassInfo::new("AnimationLibrary", Some("Resource")))
        .constructor(|| Box::new(AnimationLibraryState::default()))
        .method(method(
            "add_animation",
            &[("name", VariantType::StringName), ("animation", VariantType::Object)],
            VariantType::Nil,
            m_library_add,
        ))
        .method(method(
            "remove_animation",
            &[("name", VariantType::StringName)],
            VariantType::Nil,
            m_library_remove,
        ))
        .method(method(
            "rename_animation",
            &[("name", VariantType::StringName), ("newname", VariantType::StringName)],
            VariantType::Nil,
            m_library_rename,
        ))
        .method(method(
            "has_animation",
            &[("name", VariantType::StringName)],
            VariantType::Bool,
            m_library_has,
        ))
        .method(method(
            "get_animation",
            &[("name", VariantType::StringName)],
            VariantType::Object,
            m_library_get,
        ))
        .method(method(
            "get_animation_list",
            &[],
            VariantType::PackedStringArray,
            m_library_list,
        ))
        .method(method(
            "get_animation_list_size",
            &[],
            VariantType::Int,
            m_library_list_size,
        ));
    register_class(library).expect("AnimationLibrary");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_animation_classes();
        guard
    }

    #[test]
    fn value_track_interpolates() {
        let _guard = setup();
        let node = Object::new("Animation").unwrap();
        let mut object = node.lock().unwrap();
        let track = object.call("add_track", &[Variant::Int(0)]).unwrap();
        let Variant::Int(track) = track else { panic!() };
        object
            .call(
                "track_insert_key",
                &[
                    Variant::Int(track),
                    Variant::Float(0.0),
                    Variant::Float(0.0),
                    Variant::Float(1.0),
                ],
            )
            .unwrap();
        object
            .call(
                "track_insert_key",
                &[
                    Variant::Int(track),
                    Variant::Float(1.0),
                    Variant::Float(10.0),
                    Variant::Float(1.0),
                ],
            )
            .unwrap();
        assert_eq!(
            object
                .call("track_get_key_count", &[Variant::Int(track)])
                .unwrap(),
            Variant::Int(2)
        );
        let middle = object
            .call(
                "value_track_interpolate",
                &[Variant::Int(track), Variant::Float(0.25)],
            )
            .unwrap();
        match middle {
            Variant::Float(value) => assert!((value - 2.5).abs() < 1e-6, "value {value}"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn position_track_and_markers() {
        let _guard = setup();
        let node = Object::new("Animation").unwrap();
        let mut object = node.lock().unwrap();
        let track = match object.call("add_track", &[Variant::Int(1)]).unwrap() {
            Variant::Int(track) => track,
            other => panic!("unexpected {other:?}"),
        };
        object
            .call(
                "position_track_insert_key",
                &[
                    Variant::Int(track),
                    Variant::Float(0.0),
                    Variant::Vector3(Vector3::ZERO),
                ],
            )
            .unwrap();
        object
            .call(
                "position_track_insert_key",
                &[
                    Variant::Int(track),
                    Variant::Float(2.0),
                    Variant::Vector3(Vector3::new(2.0, 4.0, 6.0)),
                ],
            )
            .unwrap();
        let middle = object
            .call(
                "position_track_interpolate",
                &[Variant::Int(track), Variant::Float(1.0)],
            )
            .unwrap();
        assert_eq!(middle, Variant::Vector3(Vector3::new(1.0, 2.0, 3.0)));
        object
            .call(
                "add_marker",
                &[
                    Variant::String(GString::from_utf8("start")),
                    Variant::Float(0.0),
                ],
            )
            .unwrap();
        object
            .call(
                "add_marker",
                &[
                    Variant::String(GString::from_utf8("hit")),
                    Variant::Float(0.5),
                ],
            )
            .unwrap();
        assert_eq!(
            object
                .call("has_marker", &[Variant::String(GString::from_utf8("hit"))])
                .unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            object
                .call("get_next_marker", &[Variant::Float(0.0)])
                .unwrap(),
            Variant::String(GString::from_utf8("hit"))
        );
        match object.call("get_marker_names", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 2),
            other => panic!("unexpected {other:?}"),
        }
        object
            .call("remove_marker", &[Variant::String(GString::from_utf8("hit"))])
            .unwrap();
        assert_eq!(
            object
                .call("has_marker", &[Variant::String(GString::from_utf8("hit"))])
                .unwrap(),
            Variant::Bool(false)
        );
    }

    #[test]
    fn library_holds_animations() {
        let _guard = setup();
        let library = Object::new("AnimationLibrary").unwrap();
        let animation = Object::new("Animation").unwrap();
        let animation_id = animation.lock().unwrap().get_instance_id().get_id();
        let mut object = library.lock().unwrap();
        object
            .call(
                "add_animation",
                &[
                    Variant::String(GString::from_utf8("walk")),
                    Variant::Object(animation_id),
                ],
            )
            .unwrap();
        assert_eq!(
            object
                .call("has_animation", &[Variant::String(GString::from_utf8("walk"))])
                .unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            object.call("get_animation_list_size", &[]).unwrap(),
            Variant::Int(1)
        );
        object
            .call(
                "rename_animation",
                &[
                    Variant::String(GString::from_utf8("walk")),
                    Variant::String(GString::from_utf8("run")),
                ],
            )
            .unwrap();
        assert_eq!(
            object
                .call("has_animation", &[Variant::String(GString::from_utf8("run"))])
                .unwrap(),
            Variant::Bool(true)
        );
        object
            .call("remove_animation", &[Variant::String(GString::from_utf8("run"))])
            .unwrap();
        assert_eq!(
            object.call("get_animation_list_size", &[]).unwrap(),
            Variant::Int(0)
        );
    }
}
