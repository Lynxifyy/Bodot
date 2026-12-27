//! `@GlobalScope` and `@GDScript` utility functions.
//!
//! Mirrors `core/variant/variant_utility.cpp` (`VariantUtilityFunctions`) and
//! `modules/gdscript/gdscript_utility_functions.cpp` (`GDScriptUtilityFunctions`).
//! Every entry is a pure function of its arguments except the print family and
//! the process-wide random generator, which mirror Godot's global state.
//!
//! [`call`] returns `None` for names it does not own so callers can chain other
//! dispatchers. Handlers return `Err` where upstream raises a call error; the
//! message is the engine-visible reason.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::error::ERROR_NAMES;
use crate::io::marshalls;
use crate::io::resource_loader::ResourceLoader;
use crate::io::variant_text::{format_value, parse_value, TextValue};
use crate::math::{
    Color, RandomPcg, Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i, PCG_DEFAULT_INC_64,
};
use crate::object::{class_db, ObjectDb, ObjectId};
use crate::rid::Rid;
use crate::string::GString;
use crate::string_name::StringName;
use crate::variant::{Array, PackedByteArray, PackedInt64Array, Variant, VariantType};

const TAU: f64 = std::f64::consts::TAU;
/// `CMP_EPSILON` from `core/math/math_funcs.h`.
const CMP_EPSILON: f64 = 0.00001;

/// Sentinel used to distinguish "not our function" from a real call error.
const UNKNOWN: &str = "\u{0}bodot:unknown-global-scope";

/// Evaluates a global-scope function, or returns `None` when `name` is not one.
pub fn call(name: &str, args: &[Variant]) -> Option<Result<Variant, String>> {
    // The closure lets each arm use `?` on `Result` while still reporting
    // unknown names as `None` through the sentinel above.
    let result: Result<Variant, String> = (|| {
        match name {
            // Math
            "sin" => unary(args, f64::sin),
            "cos" => unary(args, f64::cos),
            "tan" => unary(args, f64::tan),
            "sinh" => unary(args, f64::sinh),
            "cosh" => unary(args, f64::cosh),
            "tanh" => unary(args, f64::tanh),
            "asin" => unary(args, f64::asin),
            "acos" => unary(args, f64::acos),
            "atan" => unary(args, f64::atan),
            "asinh" => unary(args, f64::asinh),
            "acosh" => unary(args, f64::acosh),
            "atanh" => unary(args, f64::atanh),
            "exp" => unary(args, f64::exp),
            "log" => unary(args, f64::ln),
            "sqrt" => unary(args, f64::sqrt),
            "atan2" => binary(args, f64::atan2),
            "pow" => binary(args, f64::powf),
            "fmod" => binary(args, |x, y| x % y),
            "fposmod" => binary(args, fposmod),
            "posmod" => Ok(Variant::Int(posmod(need_i(args, 0)?, need_i(args, 1)?))),
            "floor" => map_number(
                args.first(),
                Variant::Int,
                f64::floor,
                f64::floor,
                std::convert::identity,
            ),
            "ceil" => map_number(
                args.first(),
                Variant::Int,
                f64::ceil,
                f64::ceil,
                std::convert::identity,
            ),
            "round" => map_number(
                args.first(),
                Variant::Int,
                f64::round,
                f64::round,
                std::convert::identity,
            ),
            "abs" => map_number(
                args.first(),
                |v| Variant::Int(v.wrapping_abs()),
                f64::abs,
                f64::abs,
                i64::wrapping_abs,
            ),
            "sign" => map_number(
                args.first(),
                |v| Variant::Int(sign_i(v)),
                sign_f,
                sign_f,
                sign_i,
            ),
            "floorf" => float_map(args, f64::floor),
            "ceilf" => float_map(args, f64::ceil),
            "roundf" => float_map(args, f64::round),
            "absf" => float_map(args, f64::abs),
            "signf" => float_map(args, sign_f),
            "floori" => int_map(args, |v| v.floor() as i64),
            "ceili" => int_map(args, |v| v.ceil() as i64),
            "roundi" => int_map(args, |v| v.round() as i64),
            "absi" => Ok(Variant::Int(need_i(args, 0)?.wrapping_abs())),
            "signi" => Ok(Variant::Int(sign_i(need_i(args, 0)?))),
            "snapped" => snapped(args),
            "snappedf" => Ok(Variant::Float(snapped_f(
                need_f(args, 0)?,
                need_f(args, 1)?,
            ))),
            "snappedi" => Ok(Variant::Int(snapped_f(
                need_i(args, 0)? as f64,
                need_i(args, 1)? as f64,
            ) as i64)),
            "is_nan" => Ok(Variant::Bool(need_f(args, 0)?.is_nan())),
            "is_inf" => Ok(Variant::Bool(need_f(args, 0)?.is_infinite())),
            "is_finite" => Ok(Variant::Bool(need_f(args, 0)?.is_finite())),
            "is_equal_approx" => Ok(Variant::Bool(is_equal_approx(
                need_f(args, 0)?,
                need_f(args, 1)?,
            ))),
            "is_zero_approx" => Ok(Variant::Bool(need_f(args, 0)?.abs() < CMP_EPSILON)),
            "ease" => binary(args, ease),
            "step_decimals" => Ok(Variant::Int(step_decimals(need_f(args, 0)?))),
            "lerp" => lerp(args),
            "lerpf" => ternary(args, |a, b, w| a + (b - a) * w),
            "cubic_interpolate" => Ok(Variant::Float(cubic_interpolate(
                need_f(args, 0)?,
                need_f(args, 1)?,
                need_f(args, 2)?,
                need_f(args, 3)?,
                need_f(args, 4)?,
            ))),
            "cubic_interpolate_angle" => Ok(Variant::Float(cubic_interpolate_angle(
                need_f(args, 0)?,
                need_f(args, 1)?,
                need_f(args, 2)?,
                need_f(args, 3)?,
                need_f(args, 4)?,
            ))),
            "cubic_interpolate_in_time" => cubic_in_time(args, false),
            "cubic_interpolate_angle_in_time" => cubic_in_time(args, true),
            "bezier_interpolate" => bezier(args, false),
            "bezier_derivative" => bezier(args, true),
            "angle_difference" => binary(args, angle_difference),
            "lerp_angle" => ternary(args, lerp_angle),
            "inverse_lerp" => ternary(args, |from, to, value| (value - from) / (to - from)),
            "remap" => remap(args),
            "smoothstep" => ternary(args, smoothstep),
            "move_toward" => ternary(args, move_toward),
            "rotate_toward" => ternary(args, rotate_toward),
            "deg_to_rad" => unary(args, f64::to_radians),
            "rad_to_deg" => unary(args, f64::to_degrees),
            "linear_to_db" => unary(args, |x| x.ln() * 20.0 / std::f64::consts::LN_10),
            "db_to_linear" => unary(args, |x| (x * std::f64::consts::LN_10 / 20.0).exp()),
            "wrap" => wrap(args),
            "wrapi" => Ok(Variant::Int(wrap_i(
                need_i(args, 0)?,
                need_i(args, 1)?,
                need_i(args, 2)?,
            ))),
            "wrapf" => Ok(Variant::Float(wrap_f(
                need_f(args, 0)?,
                need_f(args, 1)?,
                need_f(args, 2)?,
            ))),
            "max" => reduce(args, true),
            "min" => reduce(args, false),
            "maxf" => Ok(Variant::Float(max_f(need_f(args, 0)?, need_f(args, 1)?))),
            "minf" => Ok(Variant::Float(min_f(need_f(args, 0)?, need_f(args, 1)?))),
            "maxi" => Ok(Variant::Int(need_i(args, 0)?.max(need_i(args, 1)?))),
            "mini" => Ok(Variant::Int(need_i(args, 0)?.min(need_i(args, 1)?))),
            "clamp" => clamp(args),
            "clampf" => Ok(Variant::Float(
                need_f(args, 0)?.clamp(need_f(args, 1)?, need_f(args, 2)?),
            )),
            "clampi" => Ok(Variant::Int(
                need_i(args, 0)?.clamp(need_i(args, 1)?, need_i(args, 2)?),
            )),
            "nearest_po2" => Ok(Variant::Int(nearest_po2(need_i(args, 0)?))),
            "pingpong" => binary(args, pingpong),

            // Random
            "randomize" => {
                randomize();
                Ok(Variant::Nil)
            }
            "randi" => Ok(Variant::Int(randi())),
            "randf" => Ok(Variant::Float(randf())),
            "randi_range" => Ok(Variant::Int(randi_range(
                need_i(args, 0)?,
                need_i(args, 1)?,
            ))),
            "randf_range" => Ok(Variant::Float(randf_range(
                need_f(args, 0)?,
                need_f(args, 1)?,
            ))),
            "randfn" => Ok(Variant::Float(randfn(need_f(args, 0)?, need_f(args, 1)?))),
            "seed" => {
                seed(need_i(args, 0)?);
                Ok(Variant::Nil)
            }
            "rand_from_seed" => rand_from_seed(args),

            // Utility
            "weakref" => weakref(args),
            "typeof" => Ok(Variant::Int(need(args, 0)?.type_() as i64)),
            "type_convert" => Ok(type_convert(need(args, 0)?, need_i(args, 1)?)),
            "str" => Ok(Variant::String(GString::from_utf8(&join_concat(args)))),
            "error_string" => Ok(Variant::String(GString::from_utf8(&error_string(need_i(
                args, 0,
            )?)))),
            "type_string" => Ok(Variant::String(GString::from_utf8(&type_string(need_i(
                args, 0,
            )?)))),
            "print" | "print_rich" => {
                println!("{}", join_concat(args));
                Ok(Variant::Nil)
            }
            "print_verbose" => {
                println!("{}", join_concat(args));
                Ok(Variant::Nil)
            }
            "printerr" | "push_error" | "push_warning" => {
                eprintln!("{}", join_concat(args));
                Ok(Variant::Nil)
            }
            "printraw" => {
                print!("{}", join_concat(args));
                Ok(Variant::Nil)
            }
            "printt" => {
                println!("{}", join_sep(args, '\t'));
                Ok(Variant::Nil)
            }
            "prints" => {
                println!("{}", join_sep(args, ' '));
                Ok(Variant::Nil)
            }
            "var_to_str" => Ok(Variant::String(GString::from_utf8(&format_value(
                &TextValue::Variant(need(args, 0)?.clone()),
            )))),
            "str_to_var" => str_to_var(args),
            "var_to_bytes" => to_bytes(args, false),
            "var_to_bytes_with_objects" => to_bytes(args, true),
            "bytes_to_var" => from_bytes(args, false),
            "bytes_to_var_with_objects" => from_bytes(args, true),
            "hash" => Ok(Variant::Int(hash_variant(need(args, 0)?))),
            "instance_from_id" => instance_from_id(args),
            "is_instance_id_valid" => Ok(Variant::Bool(
                ObjectDb::get(ObjectId::from_raw(need_i(args, 0)? as u64)).is_some(),
            )),
            "is_instance_valid" => Ok(Variant::Bool(is_instance_valid(need(args, 0)?))),
            "rid_allocate_id" => Ok(Variant::Int(rid_allocate_id())),
            "rid_from_int64" => Ok(Variant::Rid(Rid::from(need_i(args, 0)? as u64))),
            "is_same" => Ok(Variant::Bool(is_same(need(args, 0)?, need(args, 1)?))),

            // @GDScript utilities
            "char" => char_fn(args),
            "ord" => ord(args),
            "len" => len(args),
            "range" => range(args),
            "Color8" => color8(args),
            "type_exists" => Ok(Variant::Bool(class_db().class_exists(&need_str(args, 0)?))),
            "is_instance_of" => is_instance_of(args),
            "load" => load(args),
            "convert" => convert(args),
            "assert" => Ok(Variant::Nil),
            "get_stack" => Ok(Variant::Array(Array::new())),
            "print_debug" => {
                println!("{}", join_concat(args));
                Ok(Variant::Nil)
            }
            "print_stack" => Ok(Variant::Nil),
            "preload" => {
                Err("preload() is resolved by the GDScript compiler, not at runtime.".into())
            }
            "inst_to_dict" => Err("inst_to_dict() requires a GDScript instance.".into()),
            "dict_to_inst" => Err("dict_to_inst() requires a GDScript class at @path.".into()),

            _ => Err(UNKNOWN.to_string()),
        }
    })();
    match result {
        Err(err) if err == UNKNOWN => None,
        other => Some(other),
    }
}

// --------------------------------------------------------------------------
// Argument helpers
// --------------------------------------------------------------------------

fn too_few(needed: usize) -> String {
    format!("Too few arguments (need {needed}).")
}

fn need(args: &[Variant], index: usize) -> Result<&Variant, String> {
    args.get(index).ok_or_else(|| too_few(index + 1))
}

fn need_f(args: &[Variant], index: usize) -> Result<f64, String> {
    Ok(need(args, index)?.as_float())
}

fn need_i(args: &[Variant], index: usize) -> Result<i64, String> {
    Ok(need(args, index)?.as_int())
}

fn need_str(args: &[Variant], index: usize) -> Result<String, String> {
    match need(args, index)? {
        Variant::String(s) => Ok(s.as_str().to_string()),
        Variant::StringName(s) => Ok(s.as_str().to_string()),
        other => Err(format!("Expected a String, got {}.", other.type_name())),
    }
}

/// Reads an optional int argument where a padded `Nil` means "use the default".
fn arg_i(args: &[Variant], index: usize, default: i64) -> i64 {
    match args.get(index) {
        None | Some(Variant::Nil) => default,
        Some(value) => value.as_int(),
    }
}

fn unary(args: &[Variant], f: impl Fn(f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(need_f(args, 0)?)))
}

fn binary(args: &[Variant], f: impl Fn(f64, f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(need_f(args, 0)?, need_f(args, 1)?)))
}

fn ternary(args: &[Variant], f: impl Fn(f64, f64, f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(
        need_f(args, 0)?,
        need_f(args, 1)?,
        need_f(args, 2)?,
    )))
}

fn float_map(args: &[Variant], f: impl Fn(f64) -> f64) -> Result<Variant, String> {
    Ok(Variant::Float(f(need_f(args, 0)?)))
}

fn int_map(args: &[Variant], f: impl Fn(f64) -> i64) -> Result<Variant, String> {
    Ok(Variant::Int(f(need_f(args, 0)?)))
}

/// Applies an operation to the numeric `Variant` shapes upstream accepts:
/// int, float, and the `Vector2/2i/3/3i/4/4i` family.
fn map_number(
    x: Option<&Variant>,
    int_scalar: impl Fn(i64) -> Variant,
    float_scalar: impl Fn(f64) -> f64,
    float_component: impl Fn(f64) -> f64,
    int_component: impl Fn(i64) -> i64,
) -> Result<Variant, String> {
    let value = x.ok_or_else(|| too_few(1))?;
    let fc = &float_component;
    let ic = &int_component;
    let mapped = match value {
        Variant::Int(v) => int_scalar(*v),
        Variant::Float(v) => Variant::Float(float_scalar(*v)),
        Variant::Vector2(v) => {
            Variant::Vector2(Vector2::new(fc(v.x as f64) as f32, fc(v.y as f64) as f32))
        }
        Variant::Vector2i(v) => {
            Variant::Vector2i(Vector2i::new(ic(v.x as i64) as i32, ic(v.y as i64) as i32))
        }
        Variant::Vector3(v) => Variant::Vector3(Vector3::new(
            fc(v.x as f64) as f32,
            fc(v.y as f64) as f32,
            fc(v.z as f64) as f32,
        )),
        Variant::Vector3i(v) => Variant::Vector3i(Vector3i::new(
            ic(v.x as i64) as i32,
            ic(v.y as i64) as i32,
            ic(v.z as i64) as i32,
        )),
        Variant::Vector4(v) => Variant::Vector4(Vector4::new(
            fc(v.x as f64) as f32,
            fc(v.y as f64) as f32,
            fc(v.z as f64) as f32,
            fc(v.w as f64) as f32,
        )),
        Variant::Vector4i(v) => Variant::Vector4i(Vector4i::new(
            ic(v.x as i64) as i32,
            ic(v.y as i64) as i32,
            ic(v.z as i64) as i32,
            ic(v.w as i64) as i32,
        )),
        other => {
            return Err(format!(
                "Argument \"x\" must be numeric, got {}.",
                other.type_name()
            ))
        }
    };
    Ok(mapped)
}

// --------------------------------------------------------------------------
// Scalar math (`core/math/math_funcs.*`)
// --------------------------------------------------------------------------

fn sign_f(x: f64) -> f64 {
    match x {
        x if x < 0.0 => -1.0,
        x if x > 0.0 => 1.0,
        _ => 0.0,
    }
}

fn sign_i(x: i64) -> i64 {
    x.signum()
}

fn fposmod(x: f64, y: f64) -> f64 {
    let mut v = x % y;
    if (v < 0.0 && y > 0.0) || (v > 0.0 && y < 0.0) {
        v += y;
    }
    // Avoid returning -0.0 when the result is exact zero.
    v + 0.0
}

fn posmod(x: i64, y: i64) -> i64 {
    if y == 0 {
        return 0;
    }
    let mut v = x % y;
    if (v < 0 && y > 0) || (v > 0 && y < 0) {
        v += y;
    }
    v
}

/// `Math::snapped`: round to the nearest multiple of `step`.
fn snapped_f(value: f64, step: f64) -> f64 {
    if step != 0.0 {
        (value / step + 0.5).floor() * step
    } else {
        value
    }
}

/// `Math::is_equal_approx`: relative tolerance with a `CMP_EPSILON` floor.
fn is_equal_approx(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let mut tolerance = CMP_EPSILON * a.abs();
    if tolerance < CMP_EPSILON {
        tolerance = CMP_EPSILON;
    }
    (a - b).abs() < tolerance
}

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
        if x < 0.5 {
            (x * 2.0).powf(-curve) * 0.5
        } else {
            (1.0 - (1.0 - (x - 0.5) * 2.0).powf(-curve)) * 0.5 + 0.5
        }
    } else {
        0.0
    }
}

fn step_decimals(x: f64) -> i64 {
    const SD: [f64; 10] = [
        1.0,
        0.1,
        0.01,
        0.001,
        0.0001,
        0.00001,
        0.000001,
        0.0000001,
        0.00000001,
        0.000000001,
    ];
    let mut d = 0;
    let mut step = SD[0];
    while d < 9 {
        if (step - x).abs() < 0.00000000001 {
            break;
        }
        d += 1;
        step = SD[d];
    }
    d as i64
}

fn cubic_interpolate(from: f64, to: f64, pre: f64, post: f64, weight: f64) -> f64 {
    let t = weight;
    let p0 = pre;
    let p1 = from;
    let p2 = to;
    let p3 = post;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t)
}

/// Applies upstream's angle unwrapping before a cubic interpolation.
fn unwrap_angles(from: f64, to: f64, pre: f64, post: f64) -> (f64, f64, f64, f64) {
    let from_rot = from % TAU;
    let pre_diff = (pre - from_rot) % TAU;
    let pre_rot = from_rot + (2.0 * pre_diff) % TAU - pre_diff;
    let to_diff = (to - from_rot) % TAU;
    let to_rot = from_rot + (2.0 * to_diff) % TAU - to_diff;
    let post_diff = (post - to_rot) % TAU;
    let post_rot = to_rot + (2.0 * post_diff) % TAU - post_diff;
    (from_rot, to_rot, pre_rot, post_rot)
}

fn cubic_interpolate_angle(from: f64, to: f64, pre: f64, post: f64, weight: f64) -> f64 {
    let (from, to, pre, post) = unwrap_angles(from, to, pre, post);
    cubic_interpolate(from, to, pre, post, weight)
}

fn lerp_f(a: f64, b: f64, weight: f64) -> f64 {
    a + (b - a) * weight
}

/// `VariantUtilityFunctions::cubic_interpolate[_angle]_in_time`, using the
/// Barry–Goldman formulation with arbitrary sample times.
fn cubic_in_time(args: &[Variant], angle: bool) -> Result<Variant, String> {
    let mut from = need_f(args, 0)?;
    let mut to = need_f(args, 1)?;
    let mut pre = need_f(args, 2)?;
    let mut post = need_f(args, 3)?;
    let weight = need_f(args, 4)?;
    let to_t = need_f(args, 5)?;
    let pre_t = need_f(args, 6)?;
    let post_t = need_f(args, 7)?;
    if angle {
        let (f, t, p, q) = unwrap_angles(from, to, pre, post);
        from = f;
        to = t;
        pre = p;
        post = q;
    }
    let t = lerp_f(0.0, to_t, weight);
    let a1 = lerp_f(
        pre,
        from,
        if pre_t == 0.0 {
            0.0
        } else {
            (t - pre_t) / -pre_t
        },
    );
    let a2 = lerp_f(from, to, if to_t == 0.0 { 0.5 } else { t / to_t });
    let a3 = lerp_f(
        to,
        post,
        if post_t - to_t == 0.0 {
            1.0
        } else {
            (t - to_t) / (post_t - to_t)
        },
    );
    let b1 = lerp_f(
        a1,
        a2,
        if to_t - pre_t == 0.0 {
            0.0
        } else {
            (t - pre_t) / (to_t - pre_t)
        },
    );
    let b2 = lerp_f(a2, a3, if post_t == 0.0 { 1.0 } else { t / post_t });
    let value = lerp_f(b1, b2, if to_t == 0.0 { 0.5 } else { t / to_t });
    Ok(Variant::Float(value))
}

fn bezier(args: &[Variant], derivative: bool) -> Result<Variant, String> {
    let start = need_f(args, 0)?;
    let control_1 = need_f(args, 1)?;
    let control_2 = need_f(args, 2)?;
    let end = need_f(args, 3)?;
    let t = need_f(args, 4)?;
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

fn angle_difference(from: f64, to: f64) -> f64 {
    let difference = (to - from) % TAU;
    (2.0 * difference) % TAU - difference
}

fn lerp_angle(from: f64, to: f64, weight: f64) -> f64 {
    from + angle_difference(from, to) * weight
}

fn remap(args: &[Variant]) -> Result<Variant, String> {
    let value = need_f(args, 0)?;
    let input_start = need_f(args, 1)?;
    let input_stop = need_f(args, 2)?;
    let output_start = need_f(args, 3)?;
    let output_stop = need_f(args, 4)?;
    Ok(Variant::Float(lerp_f(
        output_start,
        output_stop,
        (value - input_start) / (input_stop - input_start),
    )))
}

fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    if is_equal_approx(from, to) {
        return if from <= to {
            if x <= from {
                0.0
            } else {
                1.0
            }
        } else if x <= to {
            1.0
        } else {
            0.0
        };
    }
    let x = ((x - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn move_toward(from: f64, to: f64, delta: f64) -> f64 {
    let difference = to - from;
    if difference.abs() <= delta {
        to
    } else {
        from + sign_f(difference) * delta
    }
}

fn rotate_toward(from: f64, to: f64, delta: f64) -> f64 {
    let difference = angle_difference(from, to);
    let abs_difference = difference.abs();
    from + delta.clamp(abs_difference - std::f64::consts::PI, abs_difference)
        * if difference >= 0.0 { 1.0 } else { -1.0 }
}

fn wrap_i(value: i64, min: i64, max: i64) -> i64 {
    let range = max.wrapping_sub(min);
    if range == 0 {
        min
    } else {
        min.wrapping_add(value.wrapping_sub(min).rem_euclid(range))
    }
}

fn wrap_f(value: f64, min: f64, max: f64) -> f64 {
    let range = max - min;
    if is_equal_approx(0.0, range) {
        min
    } else {
        let result = value - range * ((value - min) / range).floor();
        if is_equal_approx(result, max) {
            min
        } else {
            result
        }
    }
}

fn max_f(a: f64, b: f64) -> f64 {
    // Matches the `MAX` macro, including its NaN ordering semantics.
    if a > b {
        a
    } else {
        b
    }
}

fn min_f(a: f64, b: f64) -> f64 {
    if a < b {
        a
    } else {
        b
    }
}

fn less(a: &Variant, b: &Variant) -> bool {
    match (a, b) {
        (Variant::Int(x), Variant::Int(y)) => x < y,
        _ => a.as_float() < b.as_float(),
    }
}

fn greater(a: &Variant, b: &Variant) -> bool {
    match (a, b) {
        (Variant::Int(x), Variant::Int(y)) => x > y,
        _ => a.as_float() > b.as_float(),
    }
}

/// `max`/`min`: vararg over int/float, returning the winning original variant.
fn reduce(args: &[Variant], is_max: bool) -> Result<Variant, String> {
    if args.len() < 2 {
        return Err(too_few(2));
    }
    for value in args {
        if !value.type_().is_numeric() {
            return Err("max()/min() only accept int and float arguments.".into());
        }
    }
    let mut best = &args[0];
    for value in &args[1..] {
        let take = if is_max {
            less(best, value)
        } else {
            greater(best, value)
        };
        if take {
            best = value;
        }
    }
    Ok(best.clone())
}

fn clamp(args: &[Variant]) -> Result<Variant, String> {
    let value = need(args, 0)?;
    let min = need(args, 1)?;
    let max = need(args, 2)?;
    if !value.type_().is_numeric() || !min.type_().is_numeric() || !max.type_().is_numeric() {
        return Err("clamp() only accepts int and float arguments.".into());
    }
    let mut result = value.clone();
    if less(&result, min) {
        result = min.clone();
    }
    if greater(&result, max) {
        result = max.clone();
    }
    Ok(result)
}

fn wrap(args: &[Variant]) -> Result<Variant, String> {
    let value = need(args, 0)?;
    let min = need(args, 1)?;
    let max = need(args, 2)?;
    match value {
        Variant::Int(v) => {
            if let (Variant::Int(a), Variant::Int(b)) = (min, max) {
                Ok(Variant::Int(wrap_i(*v, *a, *b)))
            } else {
                Ok(Variant::Float(wrap_f(
                    *v as f64,
                    min.as_float(),
                    max.as_float(),
                )))
            }
        }
        Variant::Float(v) => Ok(Variant::Float(wrap_f(*v, min.as_float(), max.as_float()))),
        _ => Err("wrap() only accepts int and float.".into()),
    }
}

fn nearest_po2(value: i64) -> i64 {
    let mut n = (value as u64).wrapping_sub(1);
    n |= n >> 1;
    n |= n >> 2;
    n |= n >> 4;
    n |= n >> 8;
    n |= n >> 16;
    n |= n >> 32;
    n.wrapping_add(1) as i64
}

fn pingpong(value: f64, length: f64) -> f64 {
    if length != 0.0 {
        let mut t = (value - length) / (length * 2.0);
        t -= t.floor();
        (t * length * 2.0 - length).abs()
    } else {
        0.0
    }
}

fn lerp(args: &[Variant]) -> Result<Variant, String> {
    let from = need(args, 0)?;
    let to = need(args, 1)?;
    let weight = need_f(args, 2)?;
    if from.type_() != to.type_() {
        return Err("lerp() arguments must share a type.".into());
    }
    let w = weight as f32;
    let result = match (from, to) {
        (Variant::Int(a), Variant::Int(b)) => {
            Variant::Float(*a as f64 + (*b as f64 - *a as f64) * weight)
        }
        (Variant::Float(a), Variant::Float(b)) => Variant::Float(a + (b - a) * weight),
        (Variant::Vector2(a), Variant::Vector2(b)) => Variant::Vector2(a.lerp(*b, w)),
        (Variant::Vector3(a), Variant::Vector3(b)) => Variant::Vector3(a.lerp(*b, w)),
        (Variant::Vector4(a), Variant::Vector4(b)) => Variant::Vector4(a.lerp(*b, w)),
        (Variant::Quaternion(a), Variant::Quaternion(b)) => Variant::Quaternion(a.slerp(*b, w)),
        (Variant::Basis(a), Variant::Basis(b)) => Variant::Basis(a.slerp(*b, w)),
        (Variant::Transform2D(a), Variant::Transform2D(b)) => {
            Variant::Transform2D(a.interpolate_with(*b, w))
        }
        (Variant::Transform3D(a), Variant::Transform3D(b)) => {
            Variant::Transform3D(a.interpolate_with(*b, w))
        }
        (Variant::Color(a), Variant::Color(b)) => Variant::Color(a.lerp(*b, w)),
        other => {
            return Err(format!(
                "lerp() does not support {} arguments.",
                other.0.type_name()
            ))
        }
    };
    Ok(result)
}

fn snapped(args: &[Variant]) -> Result<Variant, String> {
    let value = need(args, 0)?;
    let step = need(args, 1)?;
    let step_error = || "snapped() step must be int, float, or match the vector type.".to_string();
    let result = match value {
        Variant::Int(v) => match step {
            Variant::Int(s) => Variant::Int(snapped_f(*v as f64, *s as f64) as i64),
            Variant::Float(s) => Variant::Float(snapped_f(*v as f64, *s)),
            _ => return Err(step_error()),
        },
        Variant::Float(v) => match step {
            Variant::Int(s) => Variant::Float(snapped_f(*v, *s as f64)),
            Variant::Float(s) => Variant::Float(snapped_f(*v, *s)),
            _ => return Err(step_error()),
        },
        Variant::Vector2(v) => match step {
            Variant::Vector2(s) => Variant::Vector2(v.snapped(*s)),
            _ => return Err(step_error()),
        },
        Variant::Vector2i(v) => match step {
            Variant::Vector2i(s) => Variant::Vector2i(v.snapped(*s)),
            _ => return Err(step_error()),
        },
        Variant::Vector3(v) => match step {
            Variant::Vector3(s) => Variant::Vector3(v.snapped(*s)),
            _ => return Err(step_error()),
        },
        Variant::Vector3i(v) => match step {
            Variant::Vector3i(s) => Variant::Vector3i(v.snapped(*s)),
            _ => return Err(step_error()),
        },
        Variant::Vector4(v) => match step {
            Variant::Vector4(s) => Variant::Vector4(v.snapped(*s)),
            _ => return Err(step_error()),
        },
        Variant::Vector4i(v) => match step {
            Variant::Vector4i(s) => Variant::Vector4i(v.snapped(*s)),
            _ => return Err(step_error()),
        },
        other => return Err(format!("snapped() does not support {}.", other.type_name())),
    };
    Ok(result)
}

// --------------------------------------------------------------------------
// Global random generator (`core/math/random_pcg.h`, `Math::rand*`)
// --------------------------------------------------------------------------

fn global_rng() -> &'static Mutex<RandomPcg> {
    static RNG: OnceLock<Mutex<RandomPcg>> = OnceLock::new();
    RNG.get_or_init(|| Mutex::new(RandomPcg::default()))
}

fn with_rng<T>(f: impl FnOnce(&mut RandomPcg) -> T) -> T {
    let mut rng = global_rng().lock().unwrap_or_else(|e| e.into_inner());
    f(&mut rng)
}

fn seed(value: i64) {
    with_rng(|rng| rng.seed(value as u64));
}

fn randomize() {
    // Upstream mixes unix time and microsecond ticks; nanosecond wall time is the
    // closest portable entropy source we expose here.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    with_rng(|rng| rng.seed(nanos));
}

fn randi() -> i64 {
    with_rng(|rng| rng.next_u32() as i64)
}

fn randf() -> f64 {
    with_rng(|rng| rng.randf() as f64)
}

fn randi_range(from: i64, to: i64) -> i64 {
    with_rng(|rng| rng.random_range_int(from, to))
}

fn randf_range(from: f64, to: f64) -> f64 {
    with_rng(|rng| rng.randd() * (to - from) + from)
}

fn randfn(mean: f64, deviation: f64) -> f64 {
    with_rng(|rng| {
        let mut temp = rng.randd();
        if temp < CMP_EPSILON {
            temp += CMP_EPSILON;
        }
        mean + deviation * ((TAU * rng.randd()).cos() * (-2.0 * temp.ln()).sqrt())
    })
}

fn rand_from_seed(args: &[Variant]) -> Result<Variant, String> {
    let seed = need_i(args, 0)?;
    let mut rng = RandomPcg::new(seed as u64, PCG_DEFAULT_INC_64);
    let value = rng.next_u32();
    Ok(Variant::PackedInt64Array(PackedInt64Array::from_slice(&[
        value as i64,
        seed,
    ])))
}

// --------------------------------------------------------------------------
// Variant utilities (`VariantUtilityFunctions`)
// --------------------------------------------------------------------------

fn weakref(args: &[Variant]) -> Result<Variant, String> {
    match need(args, 0)? {
        Variant::Object(_) | Variant::Nil => Ok(args[0].clone()),
        other => Err(format!(
            "weakref() expects an Object, got {}.",
            other.type_name()
        )),
    }
}

/// Scalar `type_convert`. Richer conversions (vectors, containers) arrive with
/// the per-type constructors; anything unsupported yields `Nil` like upstream's
/// failed conversion.
fn type_convert(value: &Variant, target: i64) -> Variant {
    let Some(target) = VariantType::from_index(target) else {
        return Variant::Nil;
    };
    if value.type_() == target {
        return value.clone();
    }
    match target {
        VariantType::Nil => Variant::Nil,
        VariantType::Bool => Variant::Bool(value.as_bool()),
        VariantType::Int => Variant::Int(value.as_int()),
        VariantType::Float => Variant::Float(value.as_float()),
        VariantType::String => Variant::String(value.as_string()),
        VariantType::StringName => Variant::StringName(StringName::new(value.as_string().as_str())),
        _ => Variant::Nil,
    }
}

fn convert(args: &[Variant]) -> Result<Variant, String> {
    Ok(type_convert(need(args, 0)?, need_i(args, 1)?))
}

fn join_concat(args: &[Variant]) -> String {
    let mut out = String::new();
    for value in args {
        out.push_str(value.as_string().as_str());
    }
    out
}

fn join_sep(args: &[Variant], separator: char) -> String {
    let mut out = String::new();
    for (i, value) in args.iter().enumerate() {
        if i > 0 {
            out.push(separator);
        }
        out.push_str(value.as_string().as_str());
    }
    out
}

fn error_string(code: i64) -> String {
    usize::try_from(code)
        .ok()
        .and_then(|i| ERROR_NAMES.get(i))
        .map(|name| (*name).to_string())
        .unwrap_or_else(|| "(invalid error code)".to_string())
}

fn type_string(index: i64) -> String {
    VariantType::from_index(index)
        .map(|t| t.name().to_string())
        .unwrap_or_else(|| "<invalid type>".to_string())
}

fn hash_variant(value: &Variant) -> i64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish() as i64
}

fn str_to_var(args: &[Variant]) -> Result<Variant, String> {
    let text = need_str(args, 0)?;
    Ok(parse_value(&text)
        .map(|value| value.as_variant())
        .unwrap_or(Variant::Nil))
}

fn to_bytes(args: &[Variant], full_objects: bool) -> Result<Variant, String> {
    let value = need(args, 0)?;
    let bytes = marshalls::encode_variant(value, full_objects).unwrap_or_default();
    Ok(Variant::PackedByteArray(PackedByteArray::from_slice(
        &bytes,
    )))
}

fn from_bytes(args: &[Variant], allow_objects: bool) -> Result<Variant, String> {
    let Variant::PackedByteArray(bytes) = need(args, 0)? else {
        return Err("bytes_to_var() expects a PackedByteArray.".into());
    };
    Ok(marshalls::decode_variant(&bytes.0, allow_objects)
        .map(|(value, _)| value)
        .unwrap_or(Variant::Nil))
}

fn instance_from_id(args: &[Variant]) -> Result<Variant, String> {
    let id = need_i(args, 0)?;
    let Some(handle) = ObjectDb::get(ObjectId::from_raw(id as u64)) else {
        return Ok(Variant::Nil);
    };
    let actual = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id();
    Ok(Variant::Object(actual))
}

fn is_instance_valid(value: &Variant) -> bool {
    match value {
        Variant::Object(id) => ObjectDb::get(ObjectId::from_raw(*id)).is_some(),
        _ => false,
    }
}

fn rid_allocate_id() -> i64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    (NEXT.fetch_add(1, Ordering::Relaxed) + 1) as i64
}

fn feq(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// `Variant::identity_compare`. Containers compare by reference like upstream;
/// packed arrays compare by value here because they are owned in this runtime.
fn is_same(a: &Variant, b: &Variant) -> bool {
    if a.type_() != b.type_() {
        return false;
    }
    match (a, b) {
        (Variant::Float(x), Variant::Float(y)) => feq(*x, *y),
        (Variant::Vector2(x), Variant::Vector2(y)) => x.is_same(*y),
        (Variant::Vector3(x), Variant::Vector3(y)) => x.is_same(*y),
        (Variant::Vector4(x), Variant::Vector4(y)) => x.is_same(*y),
        (Variant::Vector2i(x), Variant::Vector2i(y)) => x == y,
        (Variant::Vector3i(x), Variant::Vector3i(y)) => x == y,
        (Variant::Vector4i(x), Variant::Vector4i(y)) => x == y,
        (Variant::Quaternion(x), Variant::Quaternion(y)) => {
            feq(x.x as f64, y.x as f64)
                && feq(x.y as f64, y.y as f64)
                && feq(x.z as f64, y.z as f64)
                && feq(x.w as f64, y.w as f64)
        }
        (Variant::Color(x), Variant::Color(y)) => {
            feq(x.r as f64, y.r as f64)
                && feq(x.g as f64, y.g as f64)
                && feq(x.b as f64, y.b as f64)
                && feq(x.a as f64, y.a as f64)
        }
        (Variant::Array(x), Variant::Array(y)) => x.ptr_eq(y),
        (Variant::Dictionary(x), Variant::Dictionary(y)) => x.ptr_eq(y),
        (Variant::Object(x), Variant::Object(y)) => x == y,
        _ => a == b,
    }
}

// --------------------------------------------------------------------------
// `@GDScript` utilities (`GDScriptUtilityFunctions`)
// --------------------------------------------------------------------------

fn char_fn(args: &[Variant]) -> Result<Variant, String> {
    let code = need_i(args, 0)?;
    if code <= 0 || (code & 0xFFFFF800) == 0xD800 || code > 0x10FFFF {
        return Err(format!("{code} is not a valid character code."));
    }
    Ok(Variant::String(GString::chr(code)))
}

fn ord(args: &[Variant]) -> Result<Variant, String> {
    let Variant::String(string) = need(args, 0)? else {
        return Err("ord() expects a String.".into());
    };
    if string.length() != 1 {
        return Err("Expected a string of length 1 (a character).".into());
    }
    Ok(Variant::Int(string.unicode_at(0)))
}

fn len(args: &[Variant]) -> Result<Variant, String> {
    let value = need(args, 0)?;
    let size = match value {
        Variant::String(s) => s.length(),
        Variant::StringName(s) => s.as_str().chars().count(),
        Variant::Dictionary(d) => d.size(),
        Variant::Array(a) => a.size(),
        Variant::PackedByteArray(a) => a.size(),
        Variant::PackedInt32Array(a) => a.size(),
        Variant::PackedInt64Array(a) => a.size(),
        Variant::PackedFloat32Array(a) => a.size(),
        Variant::PackedFloat64Array(a) => a.size(),
        Variant::PackedStringArray(a) => a.size(),
        Variant::PackedVector2Array(a) => a.size(),
        Variant::PackedVector3Array(a) => a.size(),
        Variant::PackedColorArray(a) => a.size(),
        Variant::PackedVector4Array(a) => a.size(),
        other => {
            return Err(format!(
                "Value of type '{}' can't provide a length.",
                other.type_name()
            ))
        }
    };
    Ok(Variant::Int(size as i64))
}

fn range(args: &[Variant]) -> Result<Variant, String> {
    let mut values = Vec::new();
    match args.len() {
        0 => {}
        1 => {
            let count = need_i(args, 0)?;
            for i in 0..count {
                values.push(Variant::Int(i));
            }
        }
        2 => {
            let from = need_i(args, 0)?;
            let to = need_i(args, 1)?;
            for i in from..to {
                values.push(Variant::Int(i));
            }
        }
        _ => {
            let from = need_i(args, 0)?;
            let to = need_i(args, 1)?;
            let increment = need_i(args, 2)?;
            if increment == 0 {
                return Err("Step argument is 0!".into());
            }
            if increment > 0 {
                let mut i = from;
                while i < to {
                    values.push(Variant::Int(i));
                    i += increment;
                }
            } else {
                let mut i = from;
                while i > to {
                    values.push(Variant::Int(i));
                    i += increment;
                }
            }
        }
    }
    Ok(Variant::Array(Array::from_vec(values)))
}

fn color8(args: &[Variant]) -> Result<Variant, String> {
    let r = need_i(args, 0)?;
    let g = need_i(args, 1)?;
    let b = need_i(args, 2)?;
    let a = arg_i(args, 3, 255);
    Ok(Variant::Color(Color::from_rgba8(r, g, b, a)))
}

fn is_instance_of(args: &[Variant]) -> Result<Variant, String> {
    let value = need(args, 0)?;
    let type_arg = need(args, 1)?;
    if let Variant::Int(builtin_type) = type_arg {
        return Ok(Variant::Bool(value.type_() as i64 == *builtin_type));
    }
    let Variant::Object(type_id) = type_arg else {
        return Err("Invalid type argument for is_instance_of().".into());
    };
    let Some(type_object) = ObjectDb::get(ObjectId::from_raw(*type_id)) else {
        return Ok(Variant::Bool(false));
    };
    let class = type_object
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_class()
        .to_string();
    let result = if let Variant::Object(value_id) = value {
        ObjectDb::get(ObjectId::from_raw(*value_id))
            .map(|object| {
                object
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .is_class(&class)
            })
            .unwrap_or(false)
    } else {
        false
    };
    Ok(Variant::Bool(result))
}

fn load(args: &[Variant]) -> Result<Variant, String> {
    let path = need_str(args, 0)?;
    match ResourceLoader::load(&path) {
        Ok(handle) => {
            let id = handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_instance_id()
                .get_id();
            Ok(Variant::Object(id))
        }
        Err(_) => Ok(Variant::Nil),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serialises seed-sensitive tests because the generator is process-wide.
    static RNG_LOCK: Mutex<()> = Mutex::new(());

    fn eval(name: &str, args: &[Variant]) -> Variant {
        call(name, args)
            .unwrap_or_else(|| panic!("{name} is not registered"))
            .unwrap_or_else(|err| panic!("{name} failed: {err}"))
    }

    fn f(name: &str, args: &[Variant]) -> f64 {
        match eval(name, args) {
            Variant::Float(v) => v,
            other => panic!("{name} returned {other:?}, expected float"),
        }
    }

    fn i(name: &str, args: &[Variant]) -> i64 {
        match eval(name, args) {
            Variant::Int(v) => v,
            other => panic!("{name} returned {other:?}, expected int"),
        }
    }

    fn b(name: &str, args: &[Variant]) -> bool {
        match eval(name, args) {
            Variant::Bool(v) => v,
            other => panic!("{name} returned {other:?}, expected bool"),
        }
    }

    fn approx(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    #[test]
    fn scalar_math_matches_godot() {
        approx(f("sin", &[Variant::Float(0.0)]), 0.0);
        approx(f("cos", &[Variant::Float(0.0)]), 1.0);
        approx(
            f("atan2", &[Variant::Float(1.0), Variant::Float(1.0)]),
            std::f64::consts::FRAC_PI_4,
        );
        approx(
            f("pow", &[Variant::Float(2.0), Variant::Float(10.0)]),
            1024.0,
        );
        approx(f("log", &[Variant::Float(std::f64::consts::E)]), 1.0);
        approx(f("fmod", &[Variant::Float(5.5), Variant::Float(2.0)]), 1.5);
        approx(
            f("fposmod", &[Variant::Float(-1.0), Variant::Float(3.0)]),
            2.0,
        );
        assert_eq!(i("posmod", &[Variant::Int(-1), Variant::Int(3)]), 2);
        assert_eq!(i("posmod", &[Variant::Int(7), Variant::Int(3)]), 1);
    }

    #[test]
    fn rounding_and_abs_cover_vectors() {
        // `floor`/`ceil`/`round` preserve float inputs as floats; only the
        // `*i` variants and int inputs return ints.
        approx(f("floor", &[Variant::Float(1.9)]), 1.0);
        approx(f("ceil", &[Variant::Float(1.1)]), 2.0);
        approx(f("round", &[Variant::Float(1.5)]), 2.0);
        assert_eq!(i("floori", &[Variant::Float(1.9)]), 1);
        assert_eq!(i("floor", &[Variant::Int(7)]), 7);
        assert_eq!(i("abs", &[Variant::Int(-9)]), 9);
        assert_eq!(i("sign", &[Variant::Int(-9)]), -1);
        assert_eq!(
            eval("floor", &[Variant::Vector2(Vector2::new(1.9, -1.1))]),
            Variant::Vector2(Vector2::new(1.0, -2.0))
        );
        assert_eq!(
            eval("sign", &[Variant::Vector2i(Vector2i::new(-3, 0))]),
            Variant::Vector2i(Vector2i::new(-1, 0))
        );
        approx(
            f("snapped", &[Variant::Float(1.3), Variant::Float(0.5)]),
            1.5,
        );
        assert_eq!(i("snappedi", &[Variant::Int(13), Variant::Int(5)]), 15);
    }

    #[test]
    fn approximation_helpers() {
        assert!(b(
            "is_equal_approx",
            &[Variant::Float(1.0), Variant::Float(1.000001)]
        ));
        assert!(!b(
            "is_equal_approx",
            &[Variant::Float(1.0), Variant::Float(1.01)]
        ));
        assert!(b("is_zero_approx", &[Variant::Float(1e-7)]));
        assert!(b("is_nan", &[Variant::Float(f64::NAN)]));
        assert!(b("is_inf", &[Variant::Float(f64::INFINITY)]));
        assert!(!b("is_finite", &[Variant::Float(f64::INFINITY)]));
    }

    #[test]
    fn interpolation_helpers_match_upstream() {
        approx(f("ease", &[Variant::Float(0.5), Variant::Float(2.0)]), 0.25);
        // curve < 1 uses 1 - (1 - x)^(1 / curve) => 1 - 0.5^2.
        approx(f("ease", &[Variant::Float(0.5), Variant::Float(0.5)]), 0.75);
        assert_eq!(i("step_decimals", &[Variant::Float(0.01)]), 2);
        assert_eq!(i("step_decimals", &[Variant::Float(1.0)]), 0);
        approx(
            f(
                "cubic_interpolate",
                &[
                    Variant::Float(0.0),
                    Variant::Float(1.0),
                    Variant::Float(0.0),
                    Variant::Float(1.0),
                    Variant::Float(0.5),
                ],
            ),
            0.5,
        );
        approx(
            f(
                "lerp_angle",
                &[
                    Variant::Float(0.0),
                    Variant::Float(std::f64::consts::FRAC_PI_2),
                    Variant::Float(0.5),
                ],
            ),
            std::f64::consts::FRAC_PI_4,
        );
        approx(
            f(
                "angle_difference",
                &[
                    Variant::Float(0.0),
                    Variant::Float(std::f64::consts::FRAC_PI_2),
                ],
            ),
            std::f64::consts::FRAC_PI_2,
        );
        approx(
            f(
                "remap",
                &[
                    Variant::Float(0.5),
                    Variant::Float(0.0),
                    Variant::Float(1.0),
                    Variant::Float(10.0),
                    Variant::Float(20.0),
                ],
            ),
            15.0,
        );
        approx(
            f(
                "smoothstep",
                &[
                    Variant::Float(0.0),
                    Variant::Float(1.0),
                    Variant::Float(0.5),
                ],
            ),
            0.5,
        );
        approx(
            f(
                "move_toward",
                &[
                    Variant::Float(0.0),
                    Variant::Float(10.0),
                    Variant::Float(4.0),
                ],
            ),
            4.0,
        );
        approx(
            f(
                "move_toward",
                &[
                    Variant::Float(9.0),
                    Variant::Float(10.0),
                    Variant::Float(4.0),
                ],
            ),
            10.0,
        );
        approx(
            f(
                "rotate_toward",
                &[
                    Variant::Float(0.0),
                    Variant::Float(std::f64::consts::FRAC_PI_2),
                    Variant::Float(0.1),
                ],
            ),
            0.1,
        );
    }

    #[test]
    fn wrap_and_reduce() {
        assert_eq!(
            i(
                "wrapi",
                &[Variant::Int(10), Variant::Int(0), Variant::Int(5)]
            ),
            0
        );
        approx(
            f(
                "wrapf",
                &[
                    Variant::Float(10.0),
                    Variant::Float(0.0),
                    Variant::Float(5.0),
                ],
            ),
            0.0,
        );
        assert_eq!(i("nearest_po2", &[Variant::Int(5)]), 8);
        assert_eq!(i("nearest_po2", &[Variant::Int(8)]), 8);
        assert_eq!(i("nearest_po2", &[Variant::Int(0)]), 0);
        approx(
            f("pingpong", &[Variant::Float(2.0), Variant::Float(1.0)]),
            0.0,
        );
        approx(
            f("pingpong", &[Variant::Float(3.0), Variant::Float(1.0)]),
            1.0,
        );
        assert_eq!(
            eval("max", &[Variant::Int(1), Variant::Float(2.5)]),
            Variant::Float(2.5)
        );
        assert_eq!(
            eval("max", &[Variant::Int(3), Variant::Int(2)]),
            Variant::Int(3)
        );
        assert_eq!(
            eval(
                "min",
                &[Variant::Int(3), Variant::Int(2), Variant::Float(0.5)]
            ),
            Variant::Float(0.5)
        );
        assert_eq!(
            eval(
                "clamp",
                &[Variant::Int(5), Variant::Int(0), Variant::Int(3)]
            ),
            Variant::Int(3)
        );
        assert_eq!(
            i(
                "clampi",
                &[Variant::Int(-2), Variant::Int(0), Variant::Int(3)]
            ),
            0
        );
    }

    #[test]
    fn lerp_preserves_type_family() {
        assert_eq!(
            eval(
                "lerp",
                &[Variant::Int(0), Variant::Int(10), Variant::Float(0.5)]
            ),
            Variant::Float(5.0)
        );
        assert_eq!(
            eval(
                "lerp",
                &[
                    Variant::Vector2(Vector2::new(0.0, 0.0)),
                    Variant::Vector2(Vector2::new(10.0, 10.0)),
                    Variant::Float(0.5),
                ]
            ),
            Variant::Vector2(Vector2::new(5.0, 5.0))
        );
    }

    #[test]
    fn rand_from_seed_matches_godot_golden_vector() {
        // doc/classes/@GlobalScope.xml: rand_from_seed(4) -> [2879024997, 4]
        let value = eval("rand_from_seed", &[Variant::Int(4)]);
        let Variant::PackedInt64Array(values) = value else {
            panic!("expected PackedInt64Array");
        };
        assert_eq!(values.0, vec![2_879_024_997, 4]);
    }

    #[test]
    fn global_random_is_deterministic_after_seed() {
        let _guard = RNG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        eval("seed", &[Variant::Int(42)]);
        let first = i("randi", &[]);
        let second = f("randf", &[]);
        eval("seed", &[Variant::Int(42)]);
        assert_eq!(first, i("randi", &[]));
        assert_eq!(second, f("randf", &[]));
        assert_eq!(i("randi_range", &[Variant::Int(3), Variant::Int(3)]), 3);
        approx(
            f("randf_range", &[Variant::Float(1.0), Variant::Float(1.0)]),
            1.0,
        );
        let in_range = i("randi_range", &[Variant::Int(0), Variant::Int(9)]);
        assert!((0..=9).contains(&in_range));
        let value = f("randf", &[]);
        assert!((0.0..=1.0).contains(&value));
    }

    #[test]
    fn type_and_string_helpers() {
        assert_eq!(
            i("typeof", &[Variant::Vector2(Vector2::ZERO)]),
            VariantType::Vector2 as i64
        );
        assert_eq!(
            eval("type_string", &[Variant::Int(VariantType::Int as i64)]),
            Variant::String(GString::from_utf8("int"))
        );
        assert_eq!(
            eval("type_string", &[Variant::Int(999)]),
            Variant::String(GString::from_utf8("<invalid type>"))
        );
        assert_eq!(
            eval("error_string", &[Variant::Int(-1)]),
            Variant::String(GString::from_utf8("(invalid error code)"))
        );
        assert_eq!(
            eval(
                "str",
                &[
                    Variant::Int(1),
                    Variant::Float(2.5),
                    Variant::String(GString::from_utf8("x"))
                ]
            ),
            Variant::String(GString::from_utf8("12.5x"))
        );
        assert_eq!(
            eval(
                "type_convert",
                &[
                    Variant::String(GString::from_utf8("12")),
                    Variant::Int(VariantType::Int as i64)
                ]
            ),
            Variant::Int(12)
        );
    }

    #[test]
    fn gdscript_utilities() {
        assert_eq!(
            eval("char", &[Variant::Int(65)]),
            Variant::String(GString::from_utf8("A"))
        );
        assert!(call("char", &[Variant::Int(0)]).unwrap().is_err());
        assert!(call("char", &[Variant::Int(0xD800)]).unwrap().is_err());
        assert_eq!(i("ord", &[Variant::String(GString::from_utf8("A"))]), 65);
        assert!(call("ord", &[Variant::String(GString::from_utf8("AB"))])
            .unwrap()
            .is_err());
        assert_eq!(i("len", &[Variant::String(GString::from_utf8("héllo"))]), 5);
        assert_eq!(
            eval("range", &[Variant::Int(3)]),
            Variant::Array(Array::from_vec(vec![
                Variant::Int(0),
                Variant::Int(1),
                Variant::Int(2)
            ]))
        );
        assert_eq!(
            eval(
                "range",
                &[Variant::Int(5), Variant::Int(0), Variant::Int(-2)]
            ),
            Variant::Array(Array::from_vec(vec![
                Variant::Int(5),
                Variant::Int(3),
                Variant::Int(1)
            ]))
        );
        let Variant::Color(color) = eval(
            "Color8",
            &[Variant::Int(255), Variant::Int(0), Variant::Int(0)],
        ) else {
            panic!("expected Color");
        };
        approx(color.r as f64, 1.0);
        approx(color.a as f64, 1.0);
        assert!(b(
            "is_instance_of",
            &[Variant::Int(1), Variant::Int(VariantType::Int as i64)]
        ));
        assert!(!b(
            "is_instance_of",
            &[
                Variant::String(GString::from_utf8("x")),
                Variant::Int(VariantType::Int as i64)
            ]
        ));
    }

    #[test]
    fn serialization_round_trips() {
        let original = Variant::Array(Array::from_vec(vec![
            Variant::Int(1),
            Variant::String(GString::from_utf8("two")),
        ]));
        let bytes = eval("var_to_bytes", std::slice::from_ref(&original));
        assert_eq!(eval("bytes_to_var", &[bytes]), original);

        let text = eval("var_to_str", &[Variant::Int(7)]);
        assert_eq!(text, Variant::String(GString::from_utf8("7")));
        assert_eq!(eval("str_to_var", &[text]), Variant::Int(7));
    }

    #[test]
    fn identity_hash_and_rid() {
        assert!(b(
            "is_same",
            &[Variant::Float(f64::NAN), Variant::Float(f64::NAN)]
        ));
        assert!(!b("is_same", &[Variant::Int(1), Variant::Float(1.0)]));
        let shared = Array::new();
        assert!(b(
            "is_same",
            &[
                Variant::Array(shared.clone()),
                Variant::Array(shared.clone())
            ]
        ));
        assert!(!b(
            "is_same",
            &[Variant::Array(Array::new()), Variant::Array(Array::new())]
        ));
        assert_eq!(
            i("hash", &[Variant::String(GString::from_utf8("abc"))]),
            i("hash", &[Variant::String(GString::from_utf8("abc"))])
        );
        assert_ne!(
            i("hash", &[Variant::String(GString::from_utf8("abc"))]),
            i("hash", &[Variant::String(GString::from_utf8("abd"))])
        );
        let first = i("rid_allocate_id", &[]);
        let second = i("rid_allocate_id", &[]);
        assert!(second > first);
        assert_eq!(
            eval("rid_from_int64", &[Variant::Int(7)]),
            Variant::Rid(Rid::from(7))
        );
        assert_eq!(
            eval("instance_from_id", &[Variant::Int(12345)]),
            Variant::Nil
        );
        assert!(!b("is_instance_valid", &[Variant::Nil]));
        assert!(!b("is_instance_valid", &[Variant::Object(12345)]));
    }

    #[test]
    fn unknown_names_return_none() {
        assert!(call("not_a_godot_function", &[]).is_none());
    }
}
