//! GDScript builtin call fallback.
//!
//! The math, random, serialization and identity builtins live in
//! [`bodot_core::global_scope`], the same table `@GlobalScope` exposes through
//! `ClassDB`. The VM's only extra names are the packed-array constructors,
//! which upstream models as `Variant` constructors rather than global calls.

use bodot_core::string::GString;
use bodot_core::variant::{
    PackedByteArray, PackedColorArray, PackedFloat32Array, PackedFloat64Array, PackedInt32Array,
    PackedInt64Array, PackedStringArray, PackedVector2Array, PackedVector3Array,
    PackedVector4Array, Variant,
};

const UNKNOWN: &str = "\u{0}bodot:unknown-gdscript-builtin";

/// Returns `None` when `name` is neither a global-scope builtin nor a packed
/// array constructor.
pub fn call(name: &str, args: &[Variant]) -> Option<Result<Variant, String>> {
    if let Some(result) = bodot_core::global_scope::call(name, args) {
        return Some(result);
    }
    let result: Result<Variant, String> = (|| match name {
        "PackedByteArray" => Ok(Variant::PackedByteArray(PackedByteArray(packed_values(
            args,
            |value| match value {
                Variant::Int(raw) => Some(*raw as u8),
                Variant::Float(raw) => Some(*raw as u8),
                _ => None,
            },
        )?))),
        "PackedInt32Array" => Ok(Variant::PackedInt32Array(PackedInt32Array(packed_values(
            args,
            |value| match value {
                Variant::Int(raw) => Some(*raw as i32),
                Variant::Float(raw) => Some(*raw as i32),
                _ => None,
            },
        )?))),
        "PackedInt64Array" => Ok(Variant::PackedInt64Array(PackedInt64Array(packed_values(
            args,
            |value| match value {
                Variant::Int(raw) => Some(*raw),
                Variant::Float(raw) => Some(*raw as i64),
                _ => None,
            },
        )?))),
        "PackedFloat32Array" => Ok(Variant::PackedFloat32Array(PackedFloat32Array(
            packed_values(args, |value| match value {
                Variant::Float(raw) => Some(*raw as f32),
                Variant::Int(raw) => Some(*raw as f32),
                _ => None,
            })?,
        ))),
        "PackedFloat64Array" => Ok(Variant::PackedFloat64Array(PackedFloat64Array(
            packed_values(args, |value| match value {
                Variant::Float(raw) => Some(*raw),
                Variant::Int(raw) => Some(*raw as f64),
                _ => None,
            })?,
        ))),
        "PackedStringArray" => Ok(Variant::PackedStringArray(PackedStringArray(
            packed_values(args, |value| match value {
                Variant::String(text) => Some(text.clone()),
                Variant::StringName(text) => Some(GString::from_utf8(text.as_str())),
                _ => None,
            })?,
        ))),
        "PackedVector2Array" => Ok(Variant::PackedVector2Array(PackedVector2Array(
            packed_values(args, |value| match value {
                Variant::Vector2(raw) => Some(*raw),
                _ => None,
            })?,
        ))),
        "PackedVector3Array" => Ok(Variant::PackedVector3Array(PackedVector3Array(
            packed_values(args, |value| match value {
                Variant::Vector3(raw) => Some(*raw),
                _ => None,
            })?,
        ))),
        "PackedVector4Array" => Ok(Variant::PackedVector4Array(PackedVector4Array(
            packed_values(args, |value| match value {
                Variant::Vector4(raw) => Some(*raw),
                _ => None,
            })?,
        ))),
        "PackedColorArray" => Ok(Variant::PackedColorArray(PackedColorArray(packed_values(
            args,
            |value| match value {
                Variant::Color(raw) => Some(*raw),
                _ => None,
            },
        )?))),
        _ => Err(UNKNOWN.to_string()),
    })();
    match result {
        Err(err) if err == UNKNOWN => None,
        other => Some(other),
    }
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

#[cfg(test)]
#[path = "builtin_functions_tests.rs"]
mod tests;
