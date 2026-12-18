//! `@GlobalScope` functions the VM evaluates directly: math, random, hashing,
//! variant (de)serialization and the `Object`/`RID` helpers.
//!
//! [`call`] returns `None` for names it does not own, so `Vm::call_builtin`
//! keeps precedence for everything it already handles.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use bodot_core::error::{Error, ERROR_NAMES};
use bodot_core::io::marshalls;
use bodot_core::io::variant_text::{format_value, parse_value, TextValue};
use bodot_core::object::{ObjectDb, ObjectId};
use bodot_core::rid::Rid;
use bodot_core::string::GString;
use bodot_core::variant::{
    PackedByteArray, PackedColorArray, PackedFloat32Array, PackedFloat64Array, PackedInt32Array,
    PackedInt64Array, PackedStringArray, PackedVector2Array, PackedVector3Array,
    PackedVector4Array, Variant, VariantType,
};

use super::random;

const TAU: f64 = std::f64::consts::TAU;

pub fn call(name: &str, args: &[Variant]) -> Option<Result<Variant, String>> {
    let evaluate =
        || -> Result<Option<Variant>, String> {
            let value =
                match name {
                    "sin" => unary(args, f64::sin)?,
                    "cos" => unary(args, f64::cos)?,
                    "tan" => unary(args, f64::tan)?,
                    "asin" => unary(args, f64::asin)?,
                    "acos" => unary(args, f64::acos)?,
                    "atan" => unary(args, f64::atan)?,
                    "sinh" => unary(args, f64::sinh)?,
                    "cosh" => unary(args, f64::cosh)?,
                    "tanh" => unary(args, f64::tanh)?,
                    "asinh" => unary(args, f64::asinh)?,
                    "acosh" => unary(args, f64::acosh)?,
                    "atanh" => unary(args, f64::atanh)?,
                    "exp" => unary(args, f64::exp)?,
                    "log" => unary(args, f64::ln)?,
                    "atan2" => binary(args, f64::atan2)?,
                    "deg_to_rad" => unary(args, f64::to_radians)?,
                    "rad_to_deg" => unary(args, f64::to_degrees)?,
                    "is_finite" => Variant::Bool(num(args, 0)?.is_finite()),
                    "lerp_angle" => ternary(args, lerp_angle)?,
                    "angle_difference" => binary(args, angle_difference)?,
                    "move_toward" => ternary(args, move_toward)?,
                    "rotate_toward" => ternary(args, rotate_toward)?,
                    "pingpong" => binary(args, pingpong)?,
                    "posmod" => Variant::Int(posmod(int_arg(args, 0)?, int_arg(args, 1)?)),
                    "smoothstep" => ternary(args, smoothstep)?,
                    "ease" => binary(args, ease)?,
                    "cubic_interpolate" => Variant::Float(cubic_interpolate(
                        num(args, 0)?,
                        num(args, 1)?,
                        num(args, 2)?,
                        num(args, 3)?,
                        num(args, 4)?,
                    )),
                    "cubic_interpolate_angle" => Variant::Float(cubic_interpolate_angle(
                        num(args, 0)?,
                        num(args, 1)?,
                        num(args, 2)?,
                        num(args, 3)?,
                        num(args, 4)?,
                    )),
                    "cubic_interpolate_in_time" => cubic_in_time(args, false)?,
                    "cubic_interpolate_angle_in_time" => cubic_in_time(args, true)?,
                    "bezier_interpolate" => bezier(args, false)?,
                    "bezier_derivative" => bezier(args, true)?,
                    "seed" => {
                        random::seed(int_arg(args, 0)?);
                        Variant::Nil
                    }
                    "randomize" => {
                        random::randomize();
                        Variant::Nil
                    }
                    "randi" => Variant::Int(random::randi()),
                    "randf" => Variant::Float(random::randf()),
                    "randi_range" => {
                        Variant::Int(random::randi_range(int_arg(args, 0)?, int_arg(args, 1)?))
                    }
                    "randf_range" => {
                        Variant::Float(random::randf_range(num(args, 0)?, num(args, 1)?))
                    }
                    "randfn" => Variant::Float(random::randfn(num(args, 0)?, num(args, 1)?)),
                    "rand_from_seed" => {
                        let (next_seed, value) = random::rand_from_seed(int_arg(args, 0)?);
                        Variant::PackedInt64Array(PackedInt64Array::from_slice(&[next_seed, value]))
                    }
                    "is_same" => Variant::Bool(is_same(
                        args.first().unwrap_or(&Variant::Nil),
                        args.get(1).unwrap_or(&Variant::Nil),
                    )),
                    "hash" => {
                        let mut hasher = DefaultHasher::new();
                        args.first().unwrap_or(&Variant::Nil).hash(&mut hasher);
                        Variant::Int(hasher.finish() as i64)
                    }
                    "type_convert" => {
                        type_convert(args.first().unwrap_or(&Variant::Nil), int_arg(args, 1)?)?
                    }
                    "error_string" => {
                        Variant::String(GString::from_utf8(&error_string(int_arg(args, 0)?)))
                    }
                    "var_to_str" => {
                        let text = format_value(&TextValue::Variant(
                            args.first().cloned().unwrap_or(Variant::Nil),
                        ));
                        Variant::String(GString::from_utf8(&text))
                    }
                    "PackedByteArray" => {
                        Variant::PackedByteArray(PackedByteArray(packed_values(args, |value| {
                            match value {
                                Variant::Int(raw) => Some(*raw as u8),
                                Variant::Float(raw) => Some(*raw as u8),
                                _ => None,
                            }
                        })?))
                    }
                    "PackedInt32Array" => {
                        Variant::PackedInt32Array(PackedInt32Array(packed_values(args, |value| {
                            match value {
                                Variant::Int(raw) => Some(*raw as i32),
                                Variant::Float(raw) => Some(*raw as i32),
                                _ => None,
                            }
                        })?))
                    }
                    "PackedInt64Array" => {
                        Variant::PackedInt64Array(PackedInt64Array(packed_values(args, |value| {
                            match value {
                                Variant::Int(raw) => Some(*raw),
                                Variant::Float(raw) => Some(*raw as i64),
                                _ => None,
                            }
                        })?))
                    }
                    "PackedFloat32Array" => Variant::PackedFloat32Array(PackedFloat32Array(
                        packed_values(args, |value| match value {
                            Variant::Float(raw) => Some(*raw as f32),
                            Variant::Int(raw) => Some(*raw as f32),
                            _ => None,
                        })?,
                    )),
                    "PackedFloat64Array" => Variant::PackedFloat64Array(PackedFloat64Array(
                        packed_values(args, |value| match value {
                            Variant::Float(raw) => Some(*raw),
                            Variant::Int(raw) => Some(*raw as f64),
                            _ => None,
                        })?,
                    )),
                    "PackedStringArray" => Variant::PackedStringArray(PackedStringArray(
                        packed_values(args, |value| match value {
                            Variant::String(text) => Some(text.clone()),
                            Variant::StringName(text) => Some(GString::from_utf8(text.as_str())),
                            _ => None,
                        })?,
                    )),
                    "PackedVector2Array" => Variant::PackedVector2Array(PackedVector2Array(
                        packed_values(args, |value| match value {
                            Variant::Vector2(raw) => Some(*raw),
                            _ => None,
                        })?,
                    )),
                    "PackedVector3Array" => Variant::PackedVector3Array(PackedVector3Array(
                        packed_values(args, |value| match value {
                            Variant::Vector3(raw) => Some(*raw),
                            _ => None,
                        })?,
                    )),
                    "PackedVector4Array" => Variant::PackedVector4Array(PackedVector4Array(
                        packed_values(args, |value| match value {
                            Variant::Vector4(raw) => Some(*raw),
                            _ => None,
                        })?,
                    )),
                    "PackedColorArray" => {
                        Variant::PackedColorArray(PackedColorArray(packed_values(args, |value| {
                            match value {
                                Variant::Color(raw) => Some(*raw),
                                _ => None,
                            }
                        })?))
                    }
                    "str_to_var" => str_to_var(args.first().unwrap_or(&Variant::Nil))?,
                    "var_to_bytes" => to_bytes(args, false)?,
                    "var_to_bytes_with_objects" => to_bytes(args, true)?,
                    "bytes_to_var" => from_bytes(args, false)?,
                    "bytes_to_var_with_objects" => from_bytes(args, true)?,
                    "weakref" => args.first().cloned().unwrap_or(Variant::Nil),
                    "instance_from_id" => {
                        let id = int_arg(args, 0)? as u64;
                        match ObjectDb::get(ObjectId::from_raw(id)) {
                            Some(handle) => {
                                let raw = handle.lock().unwrap_or_else(|e| e.into_inner());
                                Variant::Object(raw.get_instance_id().get_id())
                            }
                            None => Variant::Nil,
                        }
                    }
                    "is_instance_id_valid" => {
                        let id = int_arg(args, 0)? as u64;
                        Variant::Bool(ObjectDb::get(ObjectId::from_raw(id)).is_some())
                    }
                    "rid_allocate_id" => Variant::Rid(Rid::from(next_rid())),
                    "rid_from_int64" => Variant::Rid(Rid::from(int_arg(args, 0)? as u64)),
                    _ => return Ok(None),
                };
            Ok(Some(value))
        };
    evaluate().transpose()
}

fn num(args: &[Variant], index: usize) -> Result<f64, String> {
    args.get(index)
        .map(|value| value.as_float())
        .ok_or_else(|| format!("Too few arguments (need {}).", index + 1))
}

/// Elements of the `Array` passed to a `Packed*Array` constructor.
fn packed_values<T>(
    args: &[Variant],
    convert: impl Fn(&Variant) -> Option<T>,
) -> Result<Vec<T>, String> {
    let source = match args.first() {
        None | Some(Variant::Nil) => return Ok(Vec::new()),
        Some(Variant::Array(array)) => array.to_vec(),
        Some(other) => {
            return Err(format!(
                "Cannot build a packed array from {}.",
                other.type_name()
            ))
        }
    };
    source
        .iter()
        .map(|value| {
            convert(value).ok_or_else(|| {
                format!(
                    "Invalid element of type {} in a packed array.",
                    value.type_name()
                )
            })
        })
        .collect()
}

fn int_arg(args: &[Variant], index: usize) -> Result<i64, String> {
    args.get(index)
        .map(|value| value.as_int())
        .ok_or_else(|| format!("Too few arguments (need {}).", index + 1))
}

fn unary(args: &[Variant], f: fn(f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(num(args, 0)?)))
}

fn binary(args: &[Variant], f: fn(f64, f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(num(args, 0)?, num(args, 1)?)))
}

fn ternary(args: &[Variant], f: fn(f64, f64, f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(
        num(args, 0)?,
        num(args, 1)?,
        num(args, 2)?,
    )))
}

fn quaternary(args: &[Variant], f: fn(f64, f64, f64, f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(
        num(args, 0)?,
        num(args, 1)?,
        num(args, 2)?,
        num(args, 3)?,
    )))
}

fn posmod(a: i64, b: i64) -> i64 {
    if b == 0 {
        return 0;
    }
    let r = a % b;
    if (r < 0 && b > 0) || (r > 0 && b < 0) {
        r + b
    } else {
        r
    }
}

/// Shortest signed difference from `from` to `to`, in `(-PI, PI]`.
fn angle_difference(from: f64, to: f64) -> f64 {
    let difference = (to - from) % TAU;
    (2.0 * difference) % TAU - difference
}

fn lerp_angle(from: f64, to: f64, weight: f64) -> f64 {
    from + angle_difference(from, to) * weight
}

fn move_toward(from: f64, to: f64, delta: f64) -> f64 {
    let difference = to - from;
    if difference.abs() <= delta {
        to
    } else {
        from + difference.signum() * delta
    }
}

fn rotate_toward(from: f64, to: f64, delta: f64) -> f64 {
    from + angle_difference(from, to).clamp(-delta, delta)
}

fn pingpong(x: f64, length: f64) -> f64 {
    if length == 0.0 {
        return 0.0;
    }
    length - (x % (2.0 * length) - length).abs()
}

fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    if from == to {
        return 0.0;
    }
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Godot's `ease`: `curve > 1` accelerates, `curve < 1` decelerates, and
/// negative curves invert the direction.
fn ease(x: f64, curve: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    if x > 1.0 {
        return 1.0;
    }
    if curve > 0.0 {
        if curve < 1.0 {
            1.0 - (1.0 - x).powf(1.0 / curve)
        } else {
            x.powf(curve)
        }
    } else if curve < 0.0 {
        if curve > -1.0 {
            x.powf(1.0 / curve)
        } else {
            1.0 - (1.0 - x).powf(-curve)
        }
    } else {
        0.0
    }
}

/// Catmull-Rom through `from`/`to` with `pre`/`post` as the outer controls.
fn cubic_interpolate(from: f64, to: f64, pre: f64, post: f64, weight: f64) -> f64 {
    let t = weight;
    0.5 * ((from * 2.0)
        + (-pre + to) * t
        + (2.0 * pre - 5.0 * from + 4.0 * to - post) * t * t
        + (-pre + 3.0 * from - 3.0 * to + post) * t * t * t)
}

/// Angle-aware Catmull-Rom: each control point is unwrapped onto the shortest
/// arc next to its neighbour before interpolating.
fn cubic_interpolate_angle(from: f64, to: f64, pre: f64, post: f64, weight: f64) -> f64 {
    let to_unwrapped = from + angle_difference(from, to);
    let pre_unwrapped = from + angle_difference(from, pre);
    let post_unwrapped = to_unwrapped + angle_difference(to, post);
    cubic_interpolate(from, to_unwrapped, pre_unwrapped, post_unwrapped, weight)
}

/// `cubic_interpolate_in_time(from, to, pre, post, weight, to_t, pre_t, post_t)`.
fn cubic_in_time(args: &[Variant], angle: bool) -> Result<Variant, String> {
    let from = num(args, 0)?;
    let to = num(args, 1)?;
    let pre = num(args, 2)?;
    let post = num(args, 3)?;
    let weight = num(args, 4)?;
    let pre_t = num(args, 6)?;
    let post_t = num(args, 7)?;
    let (from, to, pre, post) = if angle {
        (
            from,
            from + angle_difference(from, to),
            from + angle_difference(from, pre),
            to + angle_difference(to, post),
        )
    } else {
        (from, to, pre, post)
    };
    let a1 = from + (to - from) * weight;
    let a2 = pre + (from - pre) * (weight + pre_t);
    let a3 = post + (to - post) * (weight - 1.0 - post_t);
    let b1 = a1 + (a2 - a1) * (1.0 + weight);
    let b2 = a1 + (a3 - a1) * weight;
    Ok(Variant::Float(b1 + (b2 - b1) * weight))
}

/// `bezier_interpolate(start, control_1, control_2, end, t)` and its derivative.
fn bezier(args: &[Variant], derivative: bool) -> Result<Variant, String> {
    let start = num(args, 0)?;
    let control_1 = num(args, 1)?;
    let control_2 = num(args, 2)?;
    let end = num(args, 3)?;
    let t = num(args, 4)?;
    let u = 1.0 - t;
    let value = if derivative {
        3.0 * u * u * (control_1 - start)
            + 6.0 * u * t * (control_2 - control_1)
            + 3.0 * t * t * (end - control_2)
    } else {
        u * u * u * start
            + 3.0 * u * u * t * control_1
            + 3.0 * u * t * t * control_2
            + t * t * t * end
    };
    Ok(Variant::Float(value))
}

/// `is_same`: equal type and value, with `NaN` equal to itself.
fn is_same(a: &Variant, b: &Variant) -> bool {
    if let (Variant::Float(x), Variant::Float(y)) = (a, b) {
        if x.is_nan() && y.is_nan() {
            return true;
        }
    }
    a.type_() == b.type_() && a == b
}

fn type_convert(value: &Variant, target: i64) -> Result<Variant, String> {
    let target = match target {
        0 => VariantType::Nil,
        1 => VariantType::Bool,
        2 => VariantType::Int,
        3 => VariantType::Float,
        4 => VariantType::String,
        other => {
            if value.type_() as i32 == other as i32 {
                return Ok(value.clone());
            }
            return Ok(Variant::Nil);
        }
    };
    Ok(match target {
        VariantType::Nil => Variant::Nil,
        VariantType::Bool => Variant::Bool(value.as_bool()),
        VariantType::Int => Variant::Int(value.as_int()),
        VariantType::Float => Variant::Float(value.as_float()),
        VariantType::String => Variant::String(GString::from_utf8(&super::vm::gd_string(value))),
        _ => unreachable!(),
    })
}

fn error_string(code: i64) -> String {
    match usize::try_from(code).ok().and_then(|i| ERROR_NAMES.get(i)) {
        Some(name) => name.to_string(),
        None => Error::Failed.name().to_string(),
    }
}

fn str_to_var(value: &Variant) -> Result<Variant, String> {
    let Variant::String(text) = value else {
        return Err("str_to_var() expects a String.".to_string());
    };
    let parsed =
        parse_value(text.as_str()).map_err(|err| format!("Invalid variant text: {err}"))?;
    Ok(parsed.as_variant())
}

fn to_bytes(args: &[Variant], full_objects: bool) -> Result<Variant, String> {
    let value = args.first().unwrap_or(&Variant::Nil);
    let bytes = marshalls::encode_variant(value, full_objects)
        .map_err(|_| "var_to_bytes() cannot encode this value.".to_string())?;
    Ok(Variant::PackedByteArray(PackedByteArray::from_slice(
        &bytes,
    )))
}

fn from_bytes(args: &[Variant], allow_objects: bool) -> Result<Variant, String> {
    let Variant::PackedByteArray(bytes) = args.first().unwrap_or(&Variant::Nil) else {
        return Err("bytes_to_var() expects a PackedByteArray.".to_string());
    };
    let (value, _) = marshalls::decode_variant(&bytes.0, allow_objects)
        .map_err(|_| "bytes_to_var() could not decode the buffer.".to_string())?;
    Ok(value)
}

fn next_rid() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
#[path = "builtin_functions_tests.rs"]
mod tests;
