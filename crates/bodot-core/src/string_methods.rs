//! Builtin `String` method dispatch.
//!
//! Upstream: `core/string/ustring.cpp` (the `String` methods) and
//! `doc/classes/String.xml` (signatures and default values). The GDScript VM
//! calls this table for `Variant::String`, and the reflection `String`
//! pseudo-class uses it for `ClassDB` calls, so both paths share one
//! implementation.
//!
//! Static `String` methods (`chr`, `humanize_size`, `num`, `num_int64`,
//! `num_scientific`, `num_uint64`) ignore the receiver, exactly as upstream.

use crate::string::GString;
use crate::variant::{PackedByteArray, PackedFloat64Array, PackedStringArray, Variant};

/// Distinguishes an unknown method from a method that rejected its arguments.
enum Failure {
    Unknown,
    Message(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Message(message)
    }
}

/// Dispatches `name` on `text`. `None` means the name is not a `String` method.
pub fn call(text: &GString, name: &str, args: &[Variant]) -> Option<Result<Variant, String>> {
    dispatch(text, name, args)
}

/// `StringName` exposes the instance half of the `String` surface; the six
/// static methods (`chr`, `humanize_size`, `num*`) are not part of it.
pub fn call_string_name(
    text: &GString,
    name: &str,
    args: &[Variant],
) -> Option<Result<Variant, String>> {
    if matches!(
        name,
        "chr" | "humanize_size" | "num" | "num_int64" | "num_scientific" | "num_uint64"
    ) {
        return None;
    }
    dispatch(text, name, args)
}

fn dispatch(text: &GString, name: &str, args: &[Variant]) -> Option<Result<Variant, String>> {
    let result = (|| -> Result<Variant, Failure> {
        Ok(match name {
            "begins_with" => Variant::Bool(text.begins_with(&string_arg(args, 0)?)),
            "bigrams" => Variant::PackedStringArray(PackedStringArray(text.bigrams())),
            "bin_to_int" => Variant::Int(text.bin_to_int()),
            "c_escape" => Variant::String(text.c_escape()),
            "c_unescape" => Variant::String(text.c_unescape()),
            "capitalize" => Variant::String(text.capitalize()),
            "casecmp_to" => Variant::Int(text.casecmp_to(&string_arg(args, 0)?)),
            "chr" => Variant::String(GString::chr(int_arg(args, 0)?)),
            "contains" => Variant::Bool(text.contains(&string_arg(args, 0)?)),
            "containsn" => Variant::Bool(text.containsn(&string_arg(args, 0)?)),
            "count" => Variant::Int(text.count(
                &string_arg(args, 0)?,
                int_or(args, 1, 0),
                int_or(args, 2, 0),
            )),
            "countn" => Variant::Int(text.countn(
                &string_arg(args, 0)?,
                int_or(args, 1, 0),
                int_or(args, 2, 0),
            )),
            "dedent" => Variant::String(text.dedent()),
            "ends_with" => Variant::Bool(text.ends_with(&string_arg(args, 0)?)),
            "erase" => Variant::String(text.erase(int_arg(args, 0)?, int_or(args, 1, 1))),
            "filecasecmp_to" => Variant::Int(text.filecasecmp_to(&string_arg(args, 0)?)),
            "filenocasecmp_to" => Variant::Int(text.filenocasecmp_to(&string_arg(args, 0)?)),
            "find" => Variant::Int(text.find(&string_arg(args, 0)?, int_or(args, 1, 0))),
            "findn" => Variant::Int(text.findn(&string_arg(args, 0)?, int_or(args, 1, 0))),
            "format" => Variant::String(text.format(arg(args, 0)?, &string_or(args, 1, "{_}"))),
            "get_base_dir" => Variant::String(text.get_base_dir()),
            "get_basename" => Variant::String(text.get_basename()),
            "get_extension" => Variant::String(text.get_extension()),
            "get_file" => Variant::String(text.get_file()),
            "get_slice" => {
                Variant::String(text.get_slice(&string_arg(args, 0)?, int_arg(args, 1)?))
            }
            "get_slice_count" => Variant::Int(text.get_slice_count(&string_arg(args, 0)?)),
            "get_slicec" => Variant::String(text.get_slicec(char_arg(args, 0)?, int_arg(args, 1)?)),
            "hash" => Variant::Int(text.hash() as i64),
            "hex_decode" => Variant::PackedByteArray(PackedByteArray(text.hex_decode()?)),
            "hex_to_int" => Variant::Int(text.hex_to_int()),
            "humanize_size" => Variant::String(GString::humanize_size(int_arg(args, 0)? as u64)),
            "indent" => Variant::String(text.indent(&string_arg(args, 0)?)),
            "insert" => Variant::String(text.insert(int_arg(args, 0)?, &string_arg(args, 1)?)),
            "is_absolute_path" => Variant::Bool(text.is_absolute_path()),
            "is_empty" => Variant::Bool(text.is_empty()),
            "is_relative_path" => Variant::Bool(text.is_relative_path()),
            "is_subsequence_of" => Variant::Bool(text.is_subsequence_of(&string_arg(args, 0)?)),
            "is_subsequence_ofn" => Variant::Bool(text.is_subsequence_ofn(&string_arg(args, 0)?)),
            "is_valid_ascii_identifier" => Variant::Bool(text.is_valid_ascii_identifier()),
            "is_valid_filename" => Variant::Bool(text.is_valid_filename()),
            "is_valid_float" => Variant::Bool(text.is_valid_float()),
            "is_valid_hex_number" => {
                Variant::Bool(text.is_valid_hex_number(bool_or(args, 0, false)))
            }
            "is_valid_html_color" => Variant::Bool(text.is_valid_html_color()),
            "is_valid_identifier" => Variant::Bool(text.is_valid_identifier()),
            "is_valid_int" => Variant::Bool(text.is_valid_int()),
            "is_valid_ip_address" => Variant::Bool(text.is_valid_ip_address()),
            "is_valid_unicode_identifier" => Variant::Bool(text.is_valid_unicode_identifier()),
            "join" => Variant::String(text.join(&packed_strings(args, 0)?)),
            "json_escape" => Variant::String(text.json_escape()),
            "left" => Variant::String(text.left(int_arg(args, 0)?)),
            "length" => Variant::Int(text.length() as i64),
            "lpad" => {
                Variant::String(text.lpad(int_arg(args, 0)?, first_char(&string_or(args, 1, " "))))
            }
            "lstrip" => Variant::String(text.lstrip(&string_arg(args, 0)?)),
            "match" => Variant::Bool(text.match_pattern(&string_arg(args, 0)?)),
            "matchn" => Variant::Bool(text.matchn(&string_arg(args, 0)?)),
            "md5_buffer" => Variant::PackedByteArray(PackedByteArray(text.md5_buffer())),
            "md5_text" => Variant::String(text.md5_text()),
            "naturalcasecmp_to" => Variant::Int(text.naturalcasecmp_to(&string_arg(args, 0)?)),
            "naturalnocasecmp_to" => Variant::Int(text.naturalnocasecmp_to(&string_arg(args, 0)?)),
            "nocasecmp_to" => Variant::Int(text.nocasecmp_to(&string_arg(args, 0)?)),
            "num" => Variant::String(GString::num(float_arg(args, 0)?, int_or(args, 1, -1))),
            "num_int64" => Variant::String(GString::num_int64(
                int_arg(args, 0)?,
                int_or(args, 1, 10) as u32,
                bool_or(args, 2, false),
            )),
            "num_scientific" => Variant::String(GString::num_scientific(float_arg(args, 0)?)),
            "num_uint64" => Variant::String(GString::num_uint64(
                int_arg(args, 0)? as u64,
                int_or(args, 1, 10) as u32,
                bool_or(args, 2, false),
            )),
            "pad_decimals" => Variant::String(text.pad_decimals(int_arg(args, 0)?)),
            "pad_zeros" => Variant::String(text.pad_zeros(int_arg(args, 0)?)),
            "path_join" => Variant::String(text.path_join(&string_arg(args, 0)?)),
            "remove_char" => Variant::String(text.remove_char(char_arg(args, 0)?)),
            "remove_chars" => Variant::String(text.remove_chars(&string_arg(args, 0)?)),
            "repeat" => Variant::String(text.repeat(int_arg(args, 0)?)),
            "replace" => {
                Variant::String(text.replace(&string_arg(args, 0)?, &string_arg(args, 1)?))
            }
            "replace_char" => {
                Variant::String(text.replace_char(char_arg(args, 0)?, char_arg(args, 1)?))
            }
            "replace_chars" => {
                Variant::String(text.replace_chars(&string_arg(args, 0)?, char_arg(args, 1)?))
            }
            "replacen" => {
                Variant::String(text.replacen(&string_arg(args, 0)?, &string_arg(args, 1)?))
            }
            "reverse" => Variant::String(text.reverse()),
            "rfind" => Variant::Int(text.rfind(&string_arg(args, 0)?, int_or(args, 1, -1))),
            "rfindn" => Variant::Int(text.rfindn(&string_arg(args, 0)?, int_or(args, 1, -1))),
            "right" => Variant::String(text.right(int_arg(args, 0)?)),
            "rpad" => {
                Variant::String(text.rpad(int_arg(args, 0)?, first_char(&string_or(args, 1, " "))))
            }
            "rsplit" => Variant::PackedStringArray(PackedStringArray(text.rsplit_max(
                &string_or(args, 0, ""),
                bool_or(args, 1, true),
                int_or(args, 2, 0),
            ))),
            "rstrip" => Variant::String(text.rstrip(&string_arg(args, 0)?)),
            "sha1_buffer" => Variant::PackedByteArray(PackedByteArray(text.sha1_buffer())),
            "sha1_text" => Variant::String(text.sha1_text()),
            "sha256_buffer" => Variant::PackedByteArray(PackedByteArray(text.sha256_buffer())),
            "sha256_text" => Variant::String(text.sha256_text()),
            "similarity" => Variant::Float(text.similarity(&string_arg(args, 0)?) as f64),
            "simplify_path" => Variant::String(text.simplify_path()),
            "split" => Variant::PackedStringArray(PackedStringArray(text.split_max(
                &string_or(args, 0, ""),
                bool_or(args, 1, true),
                int_or(args, 2, 0),
            ))),
            "split_floats" => Variant::PackedFloat64Array(PackedFloat64Array(
                text.split_floats(&string_arg(args, 0)?, bool_or(args, 1, true)),
            )),
            "strip_edges" => {
                Variant::String(text.strip_edges(bool_or(args, 0, true), bool_or(args, 1, true)))
            }
            "strip_escapes" => Variant::String(text.strip_escapes()),
            "substr" => Variant::String(text.substr(int_arg(args, 0)?, int_or(args, 1, -1))),
            "to_ascii_buffer" => Variant::PackedByteArray(PackedByteArray(text.to_ascii_buffer())),
            "to_camel_case" => Variant::String(text.to_camel_case()),
            "to_float" => Variant::Float(text.to_float()),
            "to_int" => Variant::Int(text.to_int()),
            "to_kebab_case" => Variant::String(text.to_kebab_case()),
            "to_lower" => Variant::String(text.to_lower()),
            // Bodot has no iconv-style encoding table; the empty encoding keeps
            // the UTF-8 buffer that GString already produces.
            "to_multibyte_char_buffer" => {
                Variant::PackedByteArray(PackedByteArray(text.to_multibyte_char_buffer()))
            }
            "to_pascal_case" => Variant::String(text.to_pascal_case()),
            "to_snake_case" => Variant::String(text.to_snake_case()),
            "to_upper" => Variant::String(text.to_upper()),
            "to_utf16_buffer" => {
                Variant::PackedByteArray(PackedByteArray(le_bytes_u16(text.to_utf16_buffer())))
            }
            "to_utf32_buffer" => {
                Variant::PackedByteArray(PackedByteArray(le_bytes_u32(text.to_utf32_buffer())))
            }
            "to_utf8_buffer" => Variant::PackedByteArray(PackedByteArray(text.to_utf8_buffer())),
            "to_wchar_buffer" => {
                Variant::PackedByteArray(PackedByteArray(le_bytes_u32(text.to_wchar_buffer())))
            }
            "trim_prefix" => Variant::String(text.trim_prefix(&string_arg(args, 0)?)),
            "trim_suffix" => Variant::String(text.trim_suffix(&string_arg(args, 0)?)),
            "unicode_at" => Variant::Int(text.unicode_at(int_arg(args, 0)?)),
            "uri_decode" => Variant::String(text.uri_decode()),
            "uri_encode" => Variant::String(text.uri_encode()),
            "uri_file_decode" => Variant::String(text.uri_file_decode()),
            "validate_filename" => Variant::String(text.validate_filename()),
            "validate_node_name" => Variant::String(text.validate_node_name()),
            "xml_escape" => Variant::String(text.xml_escape(bool_or(args, 0, false))),
            "xml_unescape" => Variant::String(text.xml_unescape()),
            _ => return Err(Failure::Unknown),
        })
    })();

    match result {
        Ok(value) => Some(Ok(value)),
        Err(Failure::Unknown) => None,
        Err(Failure::Message(message)) => Some(Err(message)),
    }
}

fn arg(args: &[Variant], index: usize) -> Result<&Variant, String> {
    args.get(index)
        .ok_or_else(|| format!("Too few arguments: need at least {}.", index + 1))
}

fn string_arg(args: &[Variant], index: usize) -> Result<String, String> {
    Ok(arg(args, index)?.as_string().into_string())
}

fn string_or(args: &[Variant], index: usize, default: &str) -> String {
    args.get(index)
        .map(|value| value.as_string().into_string())
        .unwrap_or_else(|| default.to_string())
}

fn int_arg(args: &[Variant], index: usize) -> Result<i64, String> {
    Ok(arg(args, index)?.as_int())
}

fn int_or(args: &[Variant], index: usize, default: i64) -> i64 {
    args.get(index).map(Variant::as_int).unwrap_or(default)
}

fn float_arg(args: &[Variant], index: usize) -> Result<f64, String> {
    Ok(arg(args, index)?.as_float())
}

fn bool_or(args: &[Variant], index: usize, default: bool) -> bool {
    args.get(index).map(Variant::as_bool).unwrap_or(default)
}

/// Converts a Unicode scalar value argument, treating invalid values as NUL as
/// upstream does when a `char32_t` is passed to a methods that expects one.
fn char_arg(args: &[Variant], index: usize) -> Result<char, String> {
    Ok(char::from_u32(int_arg(args, index)? as u32).unwrap_or('\0'))
}

fn first_char(text: &str) -> char {
    text.chars().next().unwrap_or(' ')
}

fn packed_strings(args: &[Variant], index: usize) -> Result<Vec<GString>, String> {
    match arg(args, index)? {
        Variant::PackedStringArray(array) => Ok(array.0.clone()),
        Variant::Array(array) => Ok(array
            .to_vec()
            .iter()
            .map(|value| value.as_string())
            .collect()),
        other => Err(format!(
            "Expected a PackedStringArray, got {:?}.",
            other.type_()
        )),
    }
}

fn le_bytes_u16(values: Vec<u16>) -> Vec<u8> {
    values
        .into_iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn le_bytes_u32(values: Vec<u32>) -> Vec<u8> {
    values
        .into_iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::variant::{Array, Variant};

    fn text(value: &str) -> GString {
        GString::from_utf8(value)
    }

    fn ok(name: &str, receiver: &str, args: &[Variant]) -> Variant {
        call(&text(receiver), name, args)
            .unwrap_or_else(|| panic!("{name} should be a String method"))
            .unwrap_or_else(|error| panic!("{name} failed: {error}"))
    }

    #[test]
    fn unknown_methods_return_none() {
        assert!(call(&text("x"), "not_a_string_method", &[]).is_none());
    }

    #[test]
    fn instance_methods_use_the_receiver() {
        assert_eq!(ok("length", "héllo", &[]), Variant::Int(5));
        assert_eq!(
            ok("substr", "Hello", &[Variant::Int(1), Variant::Int(3)]),
            Variant::String(text("ell"))
        );
        assert_eq!(
            ok(
                "find",
                "banana",
                &[Variant::String(text("na")), Variant::Int(-1)]
            ),
            Variant::Int(4)
        );
        assert_eq!(ok("is_empty", "", &[]), Variant::Bool(true));
    }

    #[test]
    fn split_uses_xml_defaults() {
        assert_eq!(
            ok("split", "", &[]),
            Variant::PackedStringArray(PackedStringArray(vec![text("")]))
        );
        assert_eq!(
            ok(
                "split",
                "a,b,c",
                &[
                    Variant::String(text(",")),
                    Variant::Bool(true),
                    Variant::Int(1)
                ]
            ),
            Variant::PackedStringArray(PackedStringArray(vec![text("a"), text("b,c")]))
        );
    }

    #[test]
    fn static_methods_ignore_the_receiver() {
        assert_eq!(
            ok("chr", "ignored", &[Variant::Int(65)]),
            Variant::String(text("A"))
        );
        assert_eq!(
            ok(
                "num_int64",
                "ignored",
                &[Variant::Int(255), Variant::Int(16)]
            ),
            Variant::String(text("ff"))
        );
        assert_eq!(
            ok("humanize_size", "ignored", &[Variant::Int(1536)]),
            Variant::String(text("1.50 KiB"))
        );
    }

    #[test]
    fn conversion_and_buffers() {
        assert_eq!(
            ok("hex_decode", "486921", &[]),
            Variant::PackedByteArray(PackedByteArray(b"Hi!".to_vec()))
        );
        assert!(call(&text("abc"), "hex_decode", &[]).unwrap().is_err());
        assert_eq!(
            ok("to_utf16_buffer", "A", &[]),
            Variant::PackedByteArray(PackedByteArray(vec![0x41, 0x00]))
        );
        assert_eq!(
            ok(
                "replace_chars",
                "banana",
                &[Variant::String(text("an")), Variant::Int('o' as i64)]
            ),
            Variant::String(text("booooo"))
        );
    }

    #[test]
    fn format_accepts_arrays_and_dictionaries() {
        let values = Variant::Array(Array::from_vec(vec![
            Variant::String(text("Robot")),
            Variant::Int(7),
        ]));
        assert_eq!(
            ok("format", "{0}: {1}", &[values]),
            Variant::String(text("Robot: 7"))
        );
    }
}
