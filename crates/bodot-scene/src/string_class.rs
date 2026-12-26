//! The `String` builtin type as a `ClassDB`-visible class.
//!
//! `Variant::String` is the runtime representation; this module registers the
//! same surface for reflection and for `Object::call`. Upstream declares the
//! methods in `core/string/ustring.h`; names, argument types and defaults come
//! from `doc/classes/String.xml` (Godot 4.8).
//!
//! Untyped `Variant` parameters use `VariantType::Nil`, the GDExtension
//! wildcard for "any variant" (`String.format`'s `values`).

use bodot_core::object::{class_db, named_method, register_class, ClassInfo, MethodFlags, Object};
use bodot_core::string::{GString, StringState};
use bodot_core::variant::{Variant, VariantType as T};

/// An optional-argument default from `String.xml`.
#[derive(Clone, Copy)]
enum D {
    Int(i64),
    Bool(bool),
    Str(&'static str),
}

impl D {
    fn to_variant(self) -> Variant {
        match self {
            D::Int(value) => Variant::Int(value),
            D::Bool(value) => Variant::Bool(value),
            D::Str(value) => Variant::String(GString::from_utf8(value)),
        }
    }
}

struct MethodSpec {
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
    flags: MethodFlags,
}

const fn spec(
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
) -> MethodSpec {
    MethodSpec {
        name,
        args,
        defaults,
        returns,
        flags: MethodFlags(MethodFlags::NORMAL | MethodFlags::CONST),
    }
}

const fn spec_static(
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
) -> MethodSpec {
    MethodSpec {
        name,
        args,
        defaults,
        returns,
        flags: MethodFlags(MethodFlags::NORMAL | MethodFlags::CONST | MethodFlags::STATIC),
    }
}

const METHODS: &[MethodSpec] = &[
    spec("begins_with", &[("text", T::String)], &[], T::Bool),
    spec("bigrams", &[], &[], T::PackedStringArray),
    spec("bin_to_int", &[], &[], T::Int),
    spec("c_escape", &[], &[], T::String),
    spec("c_unescape", &[], &[], T::String),
    spec("capitalize", &[], &[], T::String),
    spec("casecmp_to", &[("to", T::String)], &[], T::Int),
    spec_static("chr", &[("code", T::Int)], &[], T::String),
    spec("contains", &[("what", T::String)], &[], T::Bool),
    spec("containsn", &[("what", T::String)], &[], T::Bool),
    spec(
        "count",
        &[("what", T::String), ("from", T::Int), ("to", T::Int)],
        &[D::Int(0), D::Int(0)],
        T::Int,
    ),
    spec(
        "countn",
        &[("what", T::String), ("from", T::Int), ("to", T::Int)],
        &[D::Int(0), D::Int(0)],
        T::Int,
    ),
    spec("dedent", &[], &[], T::String),
    spec("ends_with", &[("text", T::String)], &[], T::Bool),
    spec(
        "erase",
        &[("position", T::Int), ("chars", T::Int)],
        &[D::Int(1)],
        T::String,
    ),
    spec("filecasecmp_to", &[("to", T::String)], &[], T::Int),
    spec("filenocasecmp_to", &[("to", T::String)], &[], T::Int),
    spec(
        "find",
        &[("what", T::String), ("from", T::Int)],
        &[D::Int(0)],
        T::Int,
    ),
    spec(
        "findn",
        &[("what", T::String), ("from", T::Int)],
        &[D::Int(0)],
        T::Int,
    ),
    spec(
        "format",
        &[("values", T::Nil), ("placeholder", T::String)],
        &[D::Str("{_}")],
        T::String,
    ),
    spec("get_base_dir", &[], &[], T::String),
    spec("get_basename", &[], &[], T::String),
    spec("get_extension", &[], &[], T::String),
    spec("get_file", &[], &[], T::String),
    spec(
        "get_slice",
        &[("delimiter", T::String), ("slice", T::Int)],
        &[],
        T::String,
    ),
    spec("get_slice_count", &[("delimiter", T::String)], &[], T::Int),
    spec(
        "get_slicec",
        &[("delimiter", T::Int), ("slice", T::Int)],
        &[],
        T::String,
    ),
    spec("hash", &[], &[], T::Int),
    spec("hex_decode", &[], &[], T::PackedByteArray),
    spec("hex_to_int", &[], &[], T::Int),
    spec_static("humanize_size", &[("size", T::Int)], &[], T::String),
    spec("indent", &[("prefix", T::String)], &[], T::String),
    spec(
        "insert",
        &[("position", T::Int), ("what", T::String)],
        &[],
        T::String,
    ),
    spec("is_absolute_path", &[], &[], T::Bool),
    spec("is_empty", &[], &[], T::Bool),
    spec("is_relative_path", &[], &[], T::Bool),
    spec("is_subsequence_of", &[("text", T::String)], &[], T::Bool),
    spec("is_subsequence_ofn", &[("text", T::String)], &[], T::Bool),
    spec("is_valid_ascii_identifier", &[], &[], T::Bool),
    spec("is_valid_filename", &[], &[], T::Bool),
    spec("is_valid_float", &[], &[], T::Bool),
    spec(
        "is_valid_hex_number",
        &[("with_prefix", T::Bool)],
        &[D::Bool(false)],
        T::Bool,
    ),
    spec("is_valid_html_color", &[], &[], T::Bool),
    spec("is_valid_identifier", &[], &[], T::Bool),
    spec("is_valid_int", &[], &[], T::Bool),
    spec("is_valid_ip_address", &[], &[], T::Bool),
    spec("is_valid_unicode_identifier", &[], &[], T::Bool),
    spec("join", &[("parts", T::PackedStringArray)], &[], T::String),
    spec("json_escape", &[], &[], T::String),
    spec("left", &[("length", T::Int)], &[], T::String),
    spec("length", &[], &[], T::Int),
    spec(
        "lpad",
        &[("min_length", T::Int), ("character", T::String)],
        &[D::Str(" ")],
        T::String,
    ),
    spec("lstrip", &[("chars", T::String)], &[], T::String),
    spec("match", &[("expr", T::String)], &[], T::Bool),
    spec("matchn", &[("expr", T::String)], &[], T::Bool),
    spec("md5_buffer", &[], &[], T::PackedByteArray),
    spec("md5_text", &[], &[], T::String),
    spec("naturalcasecmp_to", &[("to", T::String)], &[], T::Int),
    spec("naturalnocasecmp_to", &[("to", T::String)], &[], T::Int),
    spec("nocasecmp_to", &[("to", T::String)], &[], T::Int),
    spec_static(
        "num",
        &[("number", T::Float), ("decimals", T::Int)],
        &[D::Int(-1)],
        T::String,
    ),
    spec_static(
        "num_int64",
        &[
            ("number", T::Int),
            ("base", T::Int),
            ("capitalize_hex", T::Bool),
        ],
        &[D::Int(10), D::Bool(false)],
        T::String,
    ),
    spec_static("num_scientific", &[("number", T::Float)], &[], T::String),
    spec_static(
        "num_uint64",
        &[
            ("number", T::Int),
            ("base", T::Int),
            ("capitalize_hex", T::Bool),
        ],
        &[D::Int(10), D::Bool(false)],
        T::String,
    ),
    spec("pad_decimals", &[("digits", T::Int)], &[], T::String),
    spec("pad_zeros", &[("digits", T::Int)], &[], T::String),
    spec("path_join", &[("path", T::String)], &[], T::String),
    spec("remove_char", &[("what", T::Int)], &[], T::String),
    spec("remove_chars", &[("chars", T::String)], &[], T::String),
    spec("repeat", &[("count", T::Int)], &[], T::String),
    spec(
        "replace",
        &[("what", T::String), ("forwhat", T::String)],
        &[],
        T::String,
    ),
    spec(
        "replace_char",
        &[("key", T::Int), ("with", T::Int)],
        &[],
        T::String,
    ),
    spec(
        "replace_chars",
        &[("keys", T::String), ("with", T::Int)],
        &[],
        T::String,
    ),
    spec(
        "replacen",
        &[("what", T::String), ("forwhat", T::String)],
        &[],
        T::String,
    ),
    spec("reverse", &[], &[], T::String),
    spec(
        "rfind",
        &[("what", T::String), ("from", T::Int)],
        &[D::Int(-1)],
        T::Int,
    ),
    spec(
        "rfindn",
        &[("what", T::String), ("from", T::Int)],
        &[D::Int(-1)],
        T::Int,
    ),
    spec("right", &[("length", T::Int)], &[], T::String),
    spec(
        "rpad",
        &[("min_length", T::Int), ("character", T::String)],
        &[D::Str(" ")],
        T::String,
    ),
    spec(
        "rsplit",
        &[
            ("delimiter", T::String),
            ("allow_empty", T::Bool),
            ("maxsplit", T::Int),
        ],
        &[D::Str(""), D::Bool(true), D::Int(0)],
        T::PackedStringArray,
    ),
    spec("rstrip", &[("chars", T::String)], &[], T::String),
    spec("sha1_buffer", &[], &[], T::PackedByteArray),
    spec("sha1_text", &[], &[], T::String),
    spec("sha256_buffer", &[], &[], T::PackedByteArray),
    spec("sha256_text", &[], &[], T::String),
    spec("similarity", &[("text", T::String)], &[], T::Float),
    spec("simplify_path", &[], &[], T::String),
    spec(
        "split",
        &[
            ("delimiter", T::String),
            ("allow_empty", T::Bool),
            ("maxsplit", T::Int),
        ],
        &[D::Str(""), D::Bool(true), D::Int(0)],
        T::PackedStringArray,
    ),
    spec(
        "split_floats",
        &[("delimiter", T::String), ("allow_empty", T::Bool)],
        &[D::Bool(true)],
        T::PackedFloat64Array,
    ),
    spec(
        "strip_edges",
        &[("left", T::Bool), ("right", T::Bool)],
        &[D::Bool(true), D::Bool(true)],
        T::String,
    ),
    spec("strip_escapes", &[], &[], T::String),
    spec(
        "substr",
        &[("from", T::Int), ("len", T::Int)],
        &[D::Int(-1)],
        T::String,
    ),
    spec("to_ascii_buffer", &[], &[], T::PackedByteArray),
    spec("to_camel_case", &[], &[], T::String),
    spec("to_float", &[], &[], T::Float),
    spec("to_int", &[], &[], T::Int),
    spec("to_kebab_case", &[], &[], T::String),
    spec("to_lower", &[], &[], T::String),
    spec(
        "to_multibyte_char_buffer",
        &[("encoding", T::String)],
        &[D::Str("")],
        T::PackedByteArray,
    ),
    spec("to_pascal_case", &[], &[], T::String),
    spec("to_snake_case", &[], &[], T::String),
    spec("to_upper", &[], &[], T::String),
    spec("to_utf16_buffer", &[], &[], T::PackedByteArray),
    spec("to_utf32_buffer", &[], &[], T::PackedByteArray),
    spec("to_utf8_buffer", &[], &[], T::PackedByteArray),
    spec("to_wchar_buffer", &[], &[], T::PackedByteArray),
    spec("trim_prefix", &[("prefix", T::String)], &[], T::String),
    spec("trim_suffix", &[("suffix", T::String)], &[], T::String),
    spec("unicode_at", &[("at", T::Int)], &[], T::Int),
    spec("uri_decode", &[], &[], T::String),
    spec("uri_encode", &[], &[], T::String),
    spec("uri_file_decode", &[], &[], T::String),
    spec("validate_filename", &[], &[], T::String),
    spec("validate_node_name", &[], &[], T::String),
    spec(
        "xml_escape",
        &[("escape_quotes", T::Bool)],
        &[D::Bool(false)],
        T::String,
    ),
    spec("xml_unescape", &[], &[], T::String),
];

fn dispatch(object: &mut Object, name: &str, args: &[Variant]) -> Result<Variant, String> {
    let state = object
        .state::<StringState>()
        .ok_or_else(|| "String receiver has no state".to_string())?;
    bodot_core::string_methods::call(&state.0, name, args)
        .unwrap_or_else(|| Err(format!("String has no method '{name}()'.")))
}

/// Registers the `String` pseudo-class. Idempotent.
pub fn register_string_class() {
    bodot_core::object::init_object_classes();
    if class_db().class_exists("String") {
        return;
    }

    let mut info =
        ClassInfo::new("String", Some("Object")).constructor(|| Box::new(StringState::default()));
    for method in METHODS {
        let defaults: Vec<Variant> = method.defaults.iter().map(|d| d.to_variant()).collect();
        info = info.method(named_method(
            method.name,
            method.args,
            &defaults,
            method.returns,
            method.flags,
            dispatch,
        ));
    }
    register_class(info).expect("register String");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn setup() {
        register_string_class();
    }

    fn string_object(text: &str) -> ObjectHandle {
        let handle = Object::new("String").expect("String is instantiable");
        handle
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .state_mut::<StringState>()
            .expect("String state")
            .0 = GString::from_utf8(text);
        handle
    }

    fn call_on(text: &str, method: &str, args: &[Variant]) -> Variant {
        string_object(text)
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .call(method, args)
            .expect("String method call")
    }

    #[test]
    fn registers_the_xml_surface() {
        setup();
        assert_eq!(METHODS.len(), 116);
        let registered: std::collections::HashSet<String> = class_db()
            .get_method_list("String")
            .iter()
            .map(|method| method.name.to_string())
            .collect();
        for spec in METHODS {
            assert!(
                registered.contains(spec.name),
                "{} is not registered",
                spec.name
            );
        }
        let chr = class_db().find_method("String", "chr").expect("chr");
        assert!(chr.flags.has(MethodFlags::STATIC));
    }

    #[test]
    fn xml_defaults_are_registered() {
        setup();
        let substr = class_db().find_method("String", "substr").expect("substr");
        assert_eq!(substr.defaults, vec![Variant::Int(-1)]);
        let format = class_db().find_method("String", "format").expect("format");
        assert_eq!(
            format.defaults,
            vec![Variant::String(GString::from_utf8("{_}"))]
        );
        let split = class_db().find_method("String", "split").expect("split");
        assert_eq!(
            split.defaults,
            vec![
                Variant::String(GString::from_utf8("")),
                Variant::Bool(true),
                Variant::Int(0),
            ]
        );
    }

    #[test]
    fn dispatches_through_object_call() {
        setup();
        assert_eq!(
            call_on(
                "banana",
                "count",
                &[Variant::String(GString::from_utf8("na"))]
            ),
            Variant::Int(2)
        );
        assert_eq!(
            call_on(
                "a,b,,c",
                "split",
                &[
                    Variant::String(GString::from_utf8(",")),
                    Variant::Bool(false),
                ]
            ),
            Variant::PackedStringArray(bodot_core::variant::PackedStringArray(vec![
                GString::from_utf8("a"),
                GString::from_utf8("b"),
                GString::from_utf8("c"),
            ]))
        );
        assert_eq!(
            call_on("", "humanize_size", &[Variant::Int(1536)]),
            Variant::String(GString::from_utf8("1.50 KiB"))
        );
        assert_eq!(
            call_on("5", "pad_decimals", &[Variant::Int(2)]),
            Variant::String(GString::from_utf8("5.00"))
        );
    }

    #[test]
    fn invalid_hex_reports_an_error() {
        setup();
        let error = string_object("abc")
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .call("hex_decode", &[])
            .unwrap_err();
        assert!(error.contains("uneven"));
    }
}
