//! `JSON` singleton (chunked bag-class batch; more classes follow).

use crate::node::init_node_classes;
use bodot_core::object::{class_db, method_with_defaults, register_class, ClassInfo, Object};
use bodot_core::string::GString;
use bodot_core::variant::{Variant, VariantType};

crate::prop_class! { BagState, "dummy", Nil, Variant::Nil; }

fn bg(object: &Object, name: &str) -> Variant {
    object.state::<BagState>().and_then(|s| s.values.get(name).cloned()).unwrap_or(Variant::Nil)
}

fn bs(object: &mut Object, name: &str, value: Variant) {
    if let Some(state) = object.state_mut::<BagState>() {
        state.values.insert(name.to_string(), value);
    }
}

fn text(value: &Variant) -> String {
    match value {
        Variant::Nil => String::new(),
        other => other.to_string(),
    }
}

fn arg_str(args: &[Variant], index: usize, default: &str) -> String {
    match args.get(index) {
        Some(Variant::Nil) | None => default.to_string(),
        Some(value) => text(value),
    }
}

fn gs(value: &str) -> Variant {
    Variant::String(GString::from_utf8(value))
}

fn m_parse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = arg_str(args, 0, "");
    match bodot_core::json::parse(&source) {
        Ok(value) => {
            bs(object, "data", value);
            bs(object, "text", gs(&source));
            bs(object, "error_line", Variant::Int(0));
            bs(object, "error_message", gs(""));
            Ok(Variant::Int(0))
        }
        Err(error) => {
            bs(object, "data", Variant::Nil);
            bs(object, "error_message", gs(&error));
            Ok(Variant::Int(1))
        }
    }
}

fn m_parse_string(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_parse(object, args)?;
    Ok(bg(object, "data"))
}

fn m_stringify(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = args.first().cloned().unwrap_or(Variant::Nil);
    Ok(gs(&bodot_core::json::stringify(
        &value,
        &arg_str(args, 1, ""),
        crate::arg_b(args, 2, true),
        crate::arg_b(args, 3, false),
    )))
}

fn m_to_native(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(bodot_core::json::parse_string(&arg_str(args, 0, "")))
}

fn m_from_native(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&bodot_core::json::stringify(
        &args.first().cloned().unwrap_or(Variant::Nil),
        "",
        true,
        false,
    )))
}

fn m_error_line(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "error_line"))
}

fn m_error_message(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "error_message"))
}

fn m_parsed_text(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "text"))
}

type Handler = fn(&mut Object, &[Variant]) -> Result<Variant, String>;
type Row = (&'static str, &'static [(&'static str, VariantType)], VariantType, Handler);

const JSON_ROWS: &[Row] = &[
    ("parse", &[("json_text", VariantType::String)], VariantType::Int, m_parse),
    ("parse_string", &[("json_string", VariantType::String)], VariantType::Nil, m_parse_string),
    ("stringify", &[("data", VariantType::Nil), ("indent", VariantType::String), ("sort_keys", VariantType::Bool), ("full_precision", VariantType::Bool)], VariantType::String, m_stringify),
    ("to_native", &[("json_text", VariantType::String), ("allow_objects", VariantType::Bool)], VariantType::Nil, m_to_native),
    ("from_native", &[("variant", VariantType::Nil), ("full_objects", VariantType::Bool)], VariantType::String, m_from_native),
    ("get_error_line", &[], VariantType::Int, m_error_line),
    ("get_error_message", &[], VariantType::String, m_error_message),
    ("get_parsed_text", &[], VariantType::String, m_parsed_text),
];

fn reg(name: &str, parent: &str, rows: &[Row]) {
    if class_db().class_exists(name) {
        return;
    }
    let mut builder = BagState::register(ClassInfo::new(name, Some(parent)))
        .constructor(|| {
            let mut state = BagState::default();
            state.values.insert("data".into(), Variant::Nil);
            state.values.insert("text".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("error_line".into(), Variant::Int(0));
            state.values.insert("error_message".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("config".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("actions".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("monitors".into(), Variant::Dictionary(Dictionary::new()));
            Box::new(state)
        });
    for (name, args, return_type, handler) in rows {
        builder = builder.method(method_with_defaults(
            name,
            args,
            &vec![Variant::Nil; args.len()],
            *return_type,
            *handler,
        ));
    }
    register_class(builder).expect("bag class");
}

/// Registers the small engine singletons.
pub fn init_bag_classes() {
    init_node_classes();
    reg("JSON", "RefCounted", JSON_ROWS);
    reg("ConfigFile", "RefCounted", CONFIG_ROWS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let json = Object::new("JSON").unwrap();
        let mut json = json.lock().unwrap();
        assert_eq!(json.call("parse", &[gs("{\"a\": 1}")]).unwrap(), Variant::Int(0));
        match json.call("parse_string", &[gs("[1, 2]")]).unwrap() {
            Variant::Array(array) => assert_eq!(array.size(), 2),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(json.call("stringify", &[Variant::Int(7), gs("")]).unwrap(), gs("7"));
        assert_eq!(json.call("parse", &[gs("{bad")]).unwrap(), Variant::Int(1));
        assert_ne!(json.call("get_error_message", &[]).unwrap(), gs(""));
    }
}

// ------------------------------------------------------------- ConfigFile

use bodot_core::variant::{Dictionary, PackedStringArray};

fn dict(object: &Object, name: &str) -> Dictionary {
    match bg(object, name) {
        Variant::Dictionary(d) => d,
        _ => Dictionary::new(),
    }
}

fn store_dict(object: &mut Object, name: &str, d: Dictionary) {
    bs(object, name, Variant::Dictionary(d));
}

fn section_of(object: &Object, section: &str) -> Dictionary {
    match dict(object, "config").get(&gs(section)) {
        Some(Variant::Dictionary(d)) => d,
        _ => Dictionary::new(),
    }
}

fn m_cfg_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    let key = arg_str(args, 1, "");
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    let mut config = dict(object, "config");
    let mut entries = section_of(object, &section);
    entries.insert(gs(&key), value);
    config.insert(gs(&section), Variant::Dictionary(entries));
    store_dict(object, "config", config);
    Ok(Variant::Nil)
}

fn m_cfg_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    let key = arg_str(args, 1, "");
    Ok(section_of(object, &section)
        .get(&gs(&key))
        .unwrap_or_else(|| args.get(2).cloned().unwrap_or(Variant::Nil)))
}

fn m_cfg_has_section(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(dict(object, "config").get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_cfg_has_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    Ok(Variant::Bool(section_of(object, &section).get(&gs(&arg_str(args, 1, ""))).is_some()))
}

fn m_cfg_sections(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in dict(object, "config").keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cfg_section_keys(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in section_of(object, &arg_str(args, 0, "")).keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cfg_erase_section(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut config = dict(object, "config");
    config.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "config", config);
    Ok(Variant::Nil)
}

fn m_cfg_erase_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    let mut config = dict(object, "config");
    let mut entries = section_of(object, &section);
    entries.erase(&gs(&arg_str(args, 1, "")));
    config.insert(gs(&section), Variant::Dictionary(entries));
    store_dict(object, "config", config);
    Ok(Variant::Nil)
}

fn m_cfg_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    store_dict(object, "config", Dictionary::new());
    Ok(Variant::Nil)
}

fn m_cfg_encode(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut out = String::new();
    for section in dict(object, "config").keys() {
        out.push('[');
        out.push_str(&text(&section));
        out.push_str("]\n");
        for key in section_of(object, &text(&section)).keys() {
            let value = section_of(object, &text(&section))
                .get(&key)
                .unwrap_or(Variant::Nil);
            let rendered = match &value {
                Variant::String(s) => {
                    format!("\"{}\"", s.to_string().replace('\\', "\\\\").replace('"', "\\\""))
                }
                other => other.stringify(true),
            };
            out.push_str(&text(&key));
            out.push('=');
            out.push_str(&rendered);
            out.push('\n');
        }
    }
    Ok(gs(&out))
}

fn m_cfg_parse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = arg_str(args, 0, "");
    let mut config = Dictionary::new();
    let mut section = String::new();
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            if config.get(&gs(&section)).is_none() {
                config.insert(gs(&section), Variant::Dictionary(Dictionary::new()));
            }
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let mut entries = match config.get(&gs(&section)) {
                Some(Variant::Dictionary(d)) => d,
                _ => Dictionary::new(),
            };
            let stored = match bodot_core::json::parse_string(value.trim()) {
                Variant::Nil => gs(value.trim()),
                other => other,
            };
            entries.insert(gs(key.trim()), stored);
            config.insert(gs(&section), Variant::Dictionary(entries));
        }
    }
    store_dict(object, "config", config);
    Ok(Variant::Int(0))
}

fn m_cfg_load(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match std::fs::read_to_string(arg_str(args, 0, "")) {
        Ok(source) => m_cfg_parse(object, &[gs(&source)]),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_cfg_save(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = text(&m_cfg_encode(object, &[])?);
    match std::fs::write(arg_str(args, 0, ""), source) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_cfg_load_encrypted(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_cfg_load(object, &args[..1.min(args.len())])
}

fn m_cfg_save_encrypted(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_cfg_save(object, &args[..1.min(args.len())])
}

const CONFIG_ROWS: &[Row] = &[
    ("set_value", &[("section", VariantType::String), ("key", VariantType::String), ("value", VariantType::Nil)], VariantType::Nil, m_cfg_set),
    ("get_value", &[("section", VariantType::String), ("key", VariantType::String), ("default", VariantType::Nil)], VariantType::Nil, m_cfg_get),
    ("has_section", &[("section", VariantType::String)], VariantType::Bool, m_cfg_has_section),
    ("has_section_key", &[("section", VariantType::String), ("key", VariantType::String)], VariantType::Bool, m_cfg_has_key),
    ("get_sections", &[], VariantType::PackedStringArray, m_cfg_sections),
    ("get_section_keys", &[("section", VariantType::String)], VariantType::PackedStringArray, m_cfg_section_keys),
    ("erase_section", &[("section", VariantType::String)], VariantType::Nil, m_cfg_erase_section),
    ("erase_section_key", &[("section", VariantType::String), ("key", VariantType::String)], VariantType::Nil, m_cfg_erase_key),
    ("clear", &[], VariantType::Nil, m_cfg_clear),
    ("encode_to_text", &[], VariantType::String, m_cfg_encode),
    ("parse", &[("data", VariantType::String)], VariantType::Int, m_cfg_parse),
    ("load", &[("path", VariantType::String)], VariantType::Int, m_cfg_load),
    ("save", &[("path", VariantType::String)], VariantType::Int, m_cfg_save),
    ("load_encrypted", &[("path", VariantType::String), ("key", VariantType::PackedByteArray)], VariantType::Int, m_cfg_load_encrypted),
    ("load_encrypted_pass", &[("path", VariantType::String), ("password", VariantType::String)], VariantType::Int, m_cfg_load_encrypted),
    ("save_encrypted", &[("path", VariantType::String), ("key", VariantType::PackedByteArray)], VariantType::Int, m_cfg_save_encrypted),
    ("save_encrypted_pass", &[("path", VariantType::String), ("password", VariantType::String)], VariantType::Int, m_cfg_save_encrypted),
];

#[cfg(test)]
mod config_tests {
    use super::*;

    #[test]
    fn config_text_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let config = Object::new("ConfigFile").unwrap();
        {
            let mut config = config.lock().unwrap();
            config
                .call("set_value", &[gs("app"), gs("name"), gs("bodot")])
                .unwrap();
            config
                .call("set_value", &[gs("app"), gs("width"), Variant::Int(800)])
                .unwrap();
            let encoded = text(&config.call("encode_to_text", &[]).unwrap());
            assert!(encoded.contains("[app]"), "{encoded}");
            assert!(encoded.contains("name=\"bodot\""), "{encoded}");
        }
        let other = Object::new("ConfigFile").unwrap();
        {
            let encoded = text(&config.lock().unwrap().call("encode_to_text", &[]).unwrap());
            let mut other = other.lock().unwrap();
            assert_eq!(other.call("parse", &[gs(&encoded)]).unwrap(), Variant::Int(0));
            assert_eq!(
                other.call("get_value", &[gs("app"), gs("name")]).unwrap(),
                gs("bodot")
            );
            assert_eq!(
                other.call("get_value", &[gs("app"), gs("width")]).unwrap(),
                Variant::Int(800)
            );
            assert_eq!(
                other.call("has_section_key", &[gs("app"), gs("width")]).unwrap(),
                Variant::Bool(true)
            );
            other.call("erase_section_key", &[gs("app"), gs("width")]).unwrap();
            assert_eq!(
                other.call("has_section_key", &[gs("app"), gs("width")]).unwrap(),
                Variant::Bool(false)
            );
        }
    }

    #[test]
    fn config_file_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let path = std::env::temp_dir().join("bodot-config-test.cfg");
        let config = Object::new("ConfigFile").unwrap();
        config
            .lock()
            .unwrap()
            .call("set_value", &[gs("net"), gs("port"), Variant::Int(7777)])
            .unwrap();
        let saved = config
            .lock()
            .unwrap()
            .call("save", &[gs(&path.to_string_lossy())])
            .unwrap();
        assert_eq!(saved, Variant::Int(0));
        let other = Object::new("ConfigFile").unwrap();
        let loaded = other
            .lock()
            .unwrap()
            .call("load", &[gs(&path.to_string_lossy())])
            .unwrap();
        assert_eq!(loaded, Variant::Int(0));
        assert_eq!(
            other
                .lock()
                .unwrap()
                .call("get_value", &[gs("net"), gs("port")])
                .unwrap(),
            Variant::Int(7777)
        );
        let _ = std::fs::remove_file(path);
    }
}
