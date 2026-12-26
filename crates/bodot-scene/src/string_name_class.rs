//! The `StringName` builtin type as a `ClassDB`-visible class.
//!
//! Upstream: `core/string/string_name.cpp` (interning table) and
//! `doc/classes/StringName.xml` (the 110 instance methods). Every method
//! mirrors `String`; static-only methods (`chr`, `humanize_size`, `num*`) are
//! intentionally absent, matching the XML.

use bodot_core::object::{class_db, named_method, register_class, ClassInfo, MethodFlags, Object};
use bodot_core::string::GString;
use bodot_core::string_name::StringNameState;
use bodot_core::variant::{Variant, VariantType as T};

/// An optional-argument default from the class XML.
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
            D::Str(value) => Variant::String(bodot_core::string::GString::from_utf8(value)),
        }
    }
}

struct MethodSpec {
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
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
    let text = object
        .state::<StringNameState>()
        .map(|state| GString::from_utf8(state.0.as_str()))
        .ok_or_else(|| "StringName receiver has no state".to_string())?;
    bodot_core::string_methods::call_string_name(&text, name, args)
        .unwrap_or_else(|| Err(format!("StringName has no method '{name}()'.")))
}

/// Registers the `StringName` pseudo-class. Idempotent.
pub fn register_string_name_class() {
    bodot_core::object::init_object_classes();
    if class_db().class_exists("StringName") {
        return;
    }
    let mut info = ClassInfo::new("StringName", Some("Object"))
        .constructor(|| Box::new(StringNameState::default()));
    for method in METHODS {
        let defaults: Vec<Variant> = method.defaults.iter().map(|d| d.to_variant()).collect();
        info = info.method(named_method(
            method.name,
            method.args,
            &defaults,
            method.returns,
            MethodFlags(MethodFlags::NORMAL | MethodFlags::CONST),
            dispatch,
        ));
    }
    register_class(info).expect("register StringName");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;
    use bodot_core::string_name::StringName;

    fn setup() {
        register_string_name_class();
    }

    fn name_object(name: &str) -> ObjectHandle {
        let handle = Object::new("StringName").expect("StringName is instantiable");
        handle
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .state_mut::<StringNameState>()
            .expect("StringName state")
            .0 = StringName::new(name);
        handle
    }

    fn call_on(name: &str, method: &str, args: &[Variant]) -> Variant {
        name_object(name)
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .call(method, args)
            .expect("StringName method call")
    }

    #[test]
    fn registers_the_xml_surface() {
        setup();
        assert_eq!(METHODS.len(), 110);
        let registered: std::collections::HashSet<String> = class_db()
            .get_method_list("StringName")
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
        assert!(class_db().find_method("StringName", "length").is_some());
        assert!(class_db().find_method("StringName", "chr").is_none());
    }

    #[test]
    fn delegates_string_semantics() {
        setup();
        assert_eq!(call_on("Player", "length", &[]), Variant::Int(6));
        assert_eq!(
            call_on("Player", "to_lower", &[]),
            Variant::String(GString::from_utf8("player"))
        );
        assert_eq!(
            call_on("a,b", "split", &[Variant::String(GString::from_utf8(","))]),
            Variant::PackedStringArray(bodot_core::variant::PackedStringArray(vec![
                GString::from_utf8("a"),
                GString::from_utf8("b"),
            ]))
        );
        assert_eq!(
            call_on("res://player.tscn", "get_extension", &[]),
            Variant::String(GString::from_utf8("tscn"))
        );
    }

    #[test]
    fn static_string_methods_are_not_available() {
        setup();
        let error = name_object("x")
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .call("chr", &[Variant::Int(65)])
            .unwrap_err();
        assert!(error.contains("chr"));
    }
}
