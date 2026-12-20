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

const JSON_PROPS: &[&str] = &["data"];

const ENGINE_PROPS: &[&str] = &[
    "max_fps",
    "max_physics_steps_per_frame",
    "physics_jitter_fix",
    "physics_ticks_per_second",
    "print_error_messages",
    "print_to_stdout",
    "time_scale",
];

const TRANSLATION_PROPS: &[&str] = &["pseudolocalization_enabled"];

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
            state.values.insert("singletons".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("frames_drawn".into(), Variant::Int(0));
            state.values.insert("physics_frames".into(), Variant::Int(0));
            state.values.insert("process_frames".into(), Variant::Int(0));
            state.values.insert("settings".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("changed".into(), Variant::Array(Array::new()));
            state.values.insert("property_info".into(), Variant::Array(Array::new()));
            state.values.insert("order".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("flags".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("domains".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("locale".into(), Variant::String(GString::from_utf8("en")));
            state.values.insert("translations".into(), Variant::Array(Array::new()));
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

/// Registers a class with metadata-only properties (no accessors yet).
fn reg_props(name: &str, parent: &str, rows: &[Row], props: &[&str]) {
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
            state.values.insert("singletons".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("frames_drawn".into(), Variant::Int(0));
            state.values.insert("physics_frames".into(), Variant::Int(0));
            state.values.insert("process_frames".into(), Variant::Int(0));
            state.values.insert("settings".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("changed".into(), Variant::Array(Array::new()));
            state.values.insert("property_info".into(), Variant::Array(Array::new()));
            state.values.insert("order".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("flags".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("domains".into(), Variant::Dictionary(Dictionary::new()));
            state.values.insert("locale".into(), Variant::String(GString::from_utf8("en")));
            state.values.insert("translations".into(), Variant::Array(Array::new()));
            Box::new(state)
        });
    for (method_name, args, return_type, handler) in rows {
        builder = builder.method(method_with_defaults(
            method_name,
            args,
            &vec![Variant::Nil; args.len()],
            *return_type,
            *handler,
        ));
    }
    for property in props {
        builder.properties.push(bodot_core::object::PropertyDef {
            info: bodot_core::object::PropertyInfo::new(property, VariantType::Nil),
            getter: None,
            setter: None,
            default: None,
        });
    }
    register_class(builder).expect("bag class");
}

/// Registers the small engine singletons.
pub fn init_bag_classes() {
    init_node_classes();
    reg_props("JSON", "RefCounted", JSON_ROWS, JSON_PROPS);
    reg("ConfigFile", "RefCounted", CONFIG_ROWS);
    reg("InputMap", "Object", INPUT_MAP_ROWS);
    reg("Performance", "Object", PERFORMANCE_ROWS);
    reg("ClassDB", "Object", CLASSDB_ROWS);
    reg_props("Engine", "Object", ENGINE_ROWS, ENGINE_PROPS);
    reg("Time", "Object", TIME_ROWS);
    reg_props(
        "ProjectSettings",
        "Object",
        PROJECT_ROWS,
        crate::project_settings_props::PROJECT_SETTING_NAMES,
    );
    reg_props("TranslationServer", "Object", TRANSLATION_ROWS, TRANSLATION_PROPS);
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
    let config = dict(object, "config");
    let entries = section_of(object, &section);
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
    let config = dict(object, "config");
    config.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "config", config);
    Ok(Variant::Nil)
}

fn m_cfg_erase_key(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let section = arg_str(args, 0, "");
    let config = dict(object, "config");
    let entries = section_of(object, &section);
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
    let config = Dictionary::new();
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
            let entries = match config.get(&gs(&section)) {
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

// ---------------------------------------------------------------- InputMap

use bodot_core::variant::Array;

fn action_of(object: &Object, action: &str) -> Dictionary {
    match dict(object, "actions").get(&gs(action)) {
        Some(Variant::Dictionary(d)) => d,
        _ => Dictionary::new(),
    }
}

fn store_action(object: &mut Object, action: &str, entry: Dictionary) {
    let actions = dict(object, "actions");
    actions.insert(gs(action), Variant::Dictionary(entry));
    store_dict(object, "actions", actions);
}

fn events_of(entry: &Dictionary) -> Array {
    match entry.get(&gs("events")) {
        Some(Variant::Array(a)) => a,
        _ => Array::new(),
    }
}

fn m_im_add_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let entry = Dictionary::new();
    entry.insert(gs("deadzone"), Variant::Float(crate::arg_f(args, 1, 0.5)));
    entry.insert(gs("events"), Variant::Array(Array::new()));
    entry.insert(gs("description"), gs(""));
    store_action(object, &arg_str(args, 0, ""), entry);
    Ok(Variant::Nil)
}

fn m_im_erase_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let actions = dict(object, "actions");
    actions.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "actions", actions);
    Ok(Variant::Nil)
}

fn m_im_has_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(dict(object, "actions").get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_im_actions(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in dict(object, "actions").keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_im_add_event(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let entry = action_of(object, &action);
    let events = events_of(&entry);
    events.push_back(args.get(1).cloned().unwrap_or(Variant::Nil));
    entry.insert(gs("events"), Variant::Array(events));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_erase_event(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let wanted = text(&args.get(1).cloned().unwrap_or(Variant::Nil));
    let entry = action_of(object, &action);
    let events = events_of(&entry);
    let kept = Array::new();
    for index in 0..events.size() {
        if let Some(item) = events.get(index) {
            if text(&item) != wanted {
                kept.push_back(item);
            }
        }
    }
    entry.insert(gs("events"), Variant::Array(kept));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_erase_events(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let entry = action_of(object, &action);
    entry.insert(gs("events"), Variant::Array(Array::new()));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_get_deadzone(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(action_of(object, &arg_str(args, 0, ""))
        .get(&gs("deadzone"))
        .unwrap_or(Variant::Float(0.5)))
}

fn m_im_set_deadzone(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let action = arg_str(args, 0, "");
    let entry = action_of(object, &action);
    entry.insert(gs("deadzone"), Variant::Float(crate::arg_f(args, 1, 0.5)));
    store_action(object, &action, entry);
    Ok(Variant::Nil)
}

fn m_im_get_events(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(events_of(&action_of(object, &arg_str(args, 0, "")))))
}

fn m_im_has_event(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let events = events_of(&action_of(object, &arg_str(args, 0, "")));
    let wanted = text(&args.get(1).cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Bool(
        (0..events.size()).any(|i| events.get(i).map(|v| text(&v)) == Some(wanted.clone())),
    ))
}

fn m_im_event_is_action(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let events = events_of(&action_of(object, &arg_str(args, 1, "")));
    let wanted = text(&args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Bool(
        (0..events.size()).any(|i| events.get(i).map(|v| text(&v)) == Some(wanted.clone())),
    ))
}

fn m_im_description(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(action_of(object, &arg_str(args, 0, ""))
        .get(&gs("description"))
        .unwrap_or_else(|| gs("")))
}

fn m_im_load(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

// ------------------------------------------------------------ Performance

fn m_perf_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let monitors = dict(object, "monitors");
    monitors.insert(gs(&arg_str(args, 0, "")), args.get(1).cloned().unwrap_or(Variant::Nil));
    store_dict(object, "monitors", monitors);
    Ok(Variant::Nil)
}

fn m_perf_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let monitors = dict(object, "monitors");
    monitors.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "monitors", monitors);
    Ok(Variant::Nil)
}

fn m_perf_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(dict(object, "monitors").get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_perf_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(dict(object, "monitors").get(&gs(&arg_str(args, 0, ""))).unwrap_or(Variant::Nil))
}

fn m_perf_names(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in dict(object, "monitors").keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_perf_types(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let types = Array::new();
    for _ in dict(object, "monitors").keys() {
        types.push_back(Variant::Int(0));
    }
    Ok(Variant::Array(types))
}

fn m_perf_monitor(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_perf_modified(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

const INPUT_MAP_ROWS: &[Row] = &[
    ("add_action", &[("action", VariantType::StringName), ("deadzone", VariantType::Float)], VariantType::Nil, m_im_add_action),
    ("erase_action", &[("action", VariantType::StringName)], VariantType::Nil, m_im_erase_action),
    ("has_action", &[("action", VariantType::StringName)], VariantType::Bool, m_im_has_action),
    ("get_actions", &[], VariantType::PackedStringArray, m_im_actions),
    ("action_add_event", &[("action", VariantType::StringName), ("event", VariantType::Object)], VariantType::Nil, m_im_add_event),
    ("action_erase_event", &[("action", VariantType::StringName), ("event", VariantType::Object)], VariantType::Nil, m_im_erase_event),
    ("action_erase_events", &[("action", VariantType::StringName)], VariantType::Nil, m_im_erase_events),
    ("action_get_deadzone", &[("action", VariantType::StringName)], VariantType::Float, m_im_get_deadzone),
    ("action_set_deadzone", &[("action", VariantType::StringName), ("deadzone", VariantType::Float)], VariantType::Nil, m_im_set_deadzone),
    ("action_get_events", &[("action", VariantType::StringName)], VariantType::Array, m_im_get_events),
    ("action_has_event", &[("action", VariantType::StringName), ("event", VariantType::Object)], VariantType::Bool, m_im_has_event),
    ("event_is_action", &[("event", VariantType::Object), ("action", VariantType::StringName), ("exact_match", VariantType::Bool)], VariantType::Bool, m_im_event_is_action),
    ("get_action_description", &[("action", VariantType::StringName)], VariantType::String, m_im_description),
    ("load_from_project_settings", &[], VariantType::Nil, m_im_load),
];

const PERFORMANCE_ROWS: &[Row] = &[
    ("add_custom_monitor", &[("id", VariantType::StringName), ("callable", VariantType::Callable), ("arguments", VariantType::Array)], VariantType::Nil, m_perf_add),
    ("remove_custom_monitor", &[("id", VariantType::StringName)], VariantType::Nil, m_perf_remove),
    ("has_custom_monitor", &[("id", VariantType::StringName)], VariantType::Bool, m_perf_has),
    ("get_custom_monitor", &[("id", VariantType::StringName)], VariantType::Nil, m_perf_get),
    ("get_custom_monitor_names", &[], VariantType::PackedStringArray, m_perf_names),
    ("get_custom_monitor_types", &[], VariantType::Array, m_perf_types),
    ("get_monitor", &[("monitor", VariantType::Int)], VariantType::Float, m_perf_monitor),
    ("get_monitor_modification_time", &[], VariantType::Int, m_perf_modified),
];

#[cfg(test)]
mod singleton_tests {
    use super::*;

    #[test]
    fn input_map_actions() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let map = Object::new("InputMap").unwrap();
        let mut map = map.lock().unwrap();
        map.call("add_action", &[gs("jump"), Variant::Float(0.25)]).unwrap();
        assert_eq!(map.call("has_action", &[gs("jump")]).unwrap(), Variant::Bool(true));
        assert_eq!(
            map.call("action_get_deadzone", &[gs("jump")]).unwrap(),
            Variant::Float(0.25)
        );
        map.call("action_add_event", &[gs("jump"), Variant::Int(1)]).unwrap();
        assert_eq!(
            map.call("action_has_event", &[gs("jump"), Variant::Int(1)]).unwrap(),
            Variant::Bool(true)
        );
        map.call("action_erase_event", &[gs("jump"), Variant::Int(1)]).unwrap();
        assert_eq!(
            map.call("action_has_event", &[gs("jump"), Variant::Int(1)]).unwrap(),
            Variant::Bool(false)
        );
        match map.call("get_actions", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        map.call("erase_action", &[gs("jump")]).unwrap();
        assert_eq!(map.call("has_action", &[gs("jump")]).unwrap(), Variant::Bool(false));
    }

    #[test]
    fn performance_monitors() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let perf = Object::new("Performance").unwrap();
        let mut perf = perf.lock().unwrap();
        perf.call("add_custom_monitor", &[gs("fps")]).unwrap();
        assert_eq!(
            perf.call("has_custom_monitor", &[gs("fps")]).unwrap(),
            Variant::Bool(true)
        );
        match perf.call("get_custom_monitor_names", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        perf.call("remove_custom_monitor", &[gs("fps")]).unwrap();
        assert_eq!(
            perf.call("has_custom_monitor", &[gs("fps")]).unwrap(),
            Variant::Bool(false)
        );
    }
}

// ----------------------------------------------------------------- ClassDB

fn class_names() -> Vec<String> {
    let mut names: Vec<String> = class_db()
        .class_names()
        .into_iter()
        .map(|name| name.to_string())
        .collect();
    names.sort();
    names
}

fn property_info(name: &str, type_: VariantType) -> Variant {
    let entry = Dictionary::new();
    entry.insert(gs("name"), gs(name));
    entry.insert(gs("type"), Variant::Int(type_ as i64));
    entry.insert(gs("class_name"), gs(""));
    entry.insert(gs("hint"), Variant::Int(0));
    entry.insert(gs("hint_string"), gs(""));
    entry.insert(gs("usage"), Variant::Int(6));
    Variant::Dictionary(entry)
}

fn m_cdb_exists(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(class_db().class_exists(&arg_str(args, 0, ""))))
}

fn m_cdb_list(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for name in class_names() {
        names.push_back(GString::from_utf8(&name));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cdb_parent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(match class_db().get_parent_class(&arg_str(args, 0, "")) {
        Some(parent) => gs(&parent.to_string()),
        None => gs(""),
    })
}

fn m_cdb_is_parent(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(class_db().is_parent_class(
        &arg_str(args, 0, ""),
        &arg_str(args, 1, ""),
    )))
}

fn m_cdb_can_instantiate(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        class_db()
            .get_class(&arg_str(args, 0, ""))
            .map(|info| info.is_instantiable)
            .unwrap_or(false),
    ))
}

fn m_cdb_instantiate(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match Object::new(&arg_str(args, 0, "")) {
        Some(handle) => Ok(Variant::Object(
            handle.lock().unwrap_or_else(|e| e.into_inner()).get_instance_id().get_id(),
        )),
        None => Ok(Variant::Nil),
    }
}

fn m_cdb_true(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(true))
}

fn m_cdb_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_cdb_zero(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_cdb_methods(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let list = Array::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for method in &info.methods {
            let entry = Dictionary::new();
            entry.insert(gs("name"), gs(&method.name.to_string()));
            entry.insert(gs("flags"), Variant::Int(1));
            entry.insert(gs("id"), Variant::Int(0));
            let method_args = Array::new();
            for arg in &method.args {
                method_args.push_back(property_info(&arg.name.to_string(), arg.type_));
            }
            entry.insert(gs("args"), Variant::Array(method_args));
            let defaults = Array::new();
            for value in &method.defaults {
                defaults.push_back(value.clone());
            }
            entry.insert(gs("default_args"), Variant::Array(defaults));
            entry.insert(
                gs("return"),
                property_info("", method.return_info.type_),
            );
            list.push_back(Variant::Dictionary(entry));
        }
    }
    Ok(Variant::Array(list))
}

fn m_cdb_properties(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let list = Array::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for property in &info.properties {
            list.push_back(property_info(&property.info.name.to_string(), property.info.type_));
        }
    }
    Ok(Variant::Array(list))
}

fn m_cdb_signals(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let list = Array::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for signal in &info.signals {
            let entry = Dictionary::new();
            entry.insert(gs("name"), gs(&signal.name.to_string()));
            let signal_args = Array::new();
            for arg in &signal.args {
                signal_args.push_back(property_info(&arg.name.to_string(), arg.type_));
            }
            entry.insert(gs("args"), Variant::Array(signal_args));
            list.push_back(Variant::Dictionary(entry));
        }
    }
    Ok(Variant::Array(list))
}

fn m_cdb_has_method(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let method = arg_str(args, 1, "");
    Ok(Variant::Bool(
        class_db()
            .get_class(&class)
            .map(|info| info.methods.iter().any(|m| m.name.to_string() == method))
            .unwrap_or(false),
    ))
}

fn m_cdb_has_signal(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let signal = arg_str(args, 1, "");
    Ok(Variant::Bool(
        class_db()
            .get_class(&class)
            .map(|info| info.signals.iter().any(|s| s.name.to_string() == signal))
            .unwrap_or(false),
    ))
}

fn m_cdb_has_constant(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let constant = arg_str(args, 1, "");
    Ok(Variant::Bool(
        class_db()
            .get_class(&class)
            .map(|info| info.constants.iter().any(|(name, _)| name.to_string() == constant))
            .unwrap_or(false),
    ))
}

fn m_cdb_constant(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let constant = arg_str(args, 1, "");
    Ok(class_db()
        .get_class(&class)
        .and_then(|info| {
            info.constants
                .iter()
                .find(|(name, _)| name.to_string() == constant)
                .map(|(_, value)| Variant::Int(*value))
        })
        .unwrap_or(Variant::Int(0)))
}

fn m_cdb_constants(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    if let Some(info) = class_db().get_class(&arg_str(args, 0, "")) {
        for (name, _) in &info.constants {
            names.push_back(GString::from_utf8(&name.to_string()));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cdb_argument_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let class = arg_str(args, 0, "");
    let method = arg_str(args, 1, "");
    Ok(Variant::Int(
        class_db()
            .get_class(&class)
            .and_then(|info| info.methods.iter().find(|m| m.name.to_string() == method).map(|m| m.args.len() as i64))
            .unwrap_or(0),
    ))
}

fn m_cdb_inheriters(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let base = arg_str(args, 0, "");
    let mut names = PackedStringArray::new();
    for name in class_names() {
        if name != base && class_db().is_parent_class(&name, &base) {
            names.push_back(GString::from_utf8(&name));
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_cdb_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_cdb_empty(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(""))
}

fn m_cdb_empty_names(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::PackedStringArray(PackedStringArray::new()))
}

const CLASSDB_ROWS: &[Row] = &[
    ("can_instantiate", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_can_instantiate),
    ("class_call_static", &[("class", VariantType::StringName), ("method", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_exists", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_exists),
    ("class_get_api_type", &[("class", VariantType::StringName)], VariantType::Int, m_cdb_zero),
    ("class_get_enum_constants", &[("class", VariantType::StringName), ("enum", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::PackedStringArray, m_cdb_empty_names),
    ("class_get_enum_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::PackedStringArray, m_cdb_empty_names),
    ("class_get_integer_constant", &[("class", VariantType::StringName), ("name", VariantType::StringName)], VariantType::Int, m_cdb_constant),
    ("class_get_integer_constant_enum", &[("class", VariantType::StringName), ("name", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::StringName, m_cdb_empty),
    ("class_get_integer_constant_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::PackedStringArray, m_cdb_constants),
    ("class_get_method_argument_count", &[("class", VariantType::StringName), ("method", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Int, m_cdb_argument_count),
    ("class_get_method_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Array, m_cdb_methods),
    ("class_get_property", &[("object", VariantType::Object), ("property", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_get_property_default_value", &[("class", VariantType::StringName), ("property", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_get_property_getter", &[("class", VariantType::StringName), ("property", VariantType::StringName)], VariantType::StringName, m_cdb_empty),
    ("class_get_property_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Array, m_cdb_properties),
    ("class_get_property_setter", &[("class", VariantType::StringName), ("property", VariantType::StringName)], VariantType::StringName, m_cdb_empty),
    ("class_get_signal", &[("class", VariantType::StringName), ("signal", VariantType::StringName)], VariantType::Nil, m_cdb_nil),
    ("class_get_signal_list", &[("class", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Array, m_cdb_signals),
    ("class_has_enum", &[("class", VariantType::StringName), ("name", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Bool, m_cdb_false),
    ("class_has_integer_constant", &[("class", VariantType::StringName), ("name", VariantType::StringName)], VariantType::Bool, m_cdb_has_constant),
    ("class_has_method", &[("class", VariantType::StringName), ("method", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Bool, m_cdb_has_method),
    ("class_has_signal", &[("class", VariantType::StringName), ("signal", VariantType::StringName)], VariantType::Bool, m_cdb_has_signal),
    ("class_set_property", &[("object", VariantType::Object), ("property", VariantType::StringName), ("value", VariantType::Nil)], VariantType::Nil, m_cdb_nil),
    ("get_class_list", &[], VariantType::PackedStringArray, m_cdb_list),
    ("get_inheriters_from_class", &[("class", VariantType::StringName)], VariantType::PackedStringArray, m_cdb_inheriters),
    ("get_parent_class", &[("class", VariantType::StringName)], VariantType::StringName, m_cdb_parent),
    ("instantiate", &[("class", VariantType::StringName)], VariantType::Object, m_cdb_instantiate),
    ("is_class_enabled", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_true),
    ("is_class_enum_bitfield", &[("class", VariantType::StringName), ("enum", VariantType::StringName), ("no_inheritance", VariantType::Bool)], VariantType::Bool, m_cdb_false),
    ("is_class_exposed", &[("class", VariantType::StringName)], VariantType::Bool, m_cdb_true),
    ("is_parent_class", &[("class", VariantType::StringName), ("inherits", VariantType::StringName)], VariantType::Bool, m_cdb_is_parent),
];

#[cfg(test)]
mod classdb_tests {
    use super::*;

    #[test]
    fn class_db_introspection() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let db = Object::new("ClassDB").unwrap();
        let mut db = db.lock().unwrap();
        assert_eq!(
            db.call("class_exists", &[gs("Node")]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            db.call("get_parent_class", &[gs("Node2D")]).unwrap(),
            gs("CanvasItem")
        );
        assert_eq!(
            db.call("is_parent_class", &[gs("Node2D"), gs("Node")]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            db.call("class_has_method", &[gs("Node"), gs("get_name")]).unwrap(),
            Variant::Bool(true)
        );
        match db.call("get_class_list", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert!(names.size() > 10),
            other => panic!("unexpected {other:?}"),
        }
        match db.call("class_get_method_list", &[gs("Node")]).unwrap() {
            Variant::Array(methods) => assert!(methods.size() > 0),
            other => panic!("unexpected {other:?}"),
        }
        match db.call("instantiate", &[gs("Node2D")]).unwrap() {
            Variant::Object(id) => assert_ne!(id, 0),
            other => panic!("unexpected {other:?}"),
        }
    }
}

// ------------------------------------------------------------------ Engine

fn m_eng_version_info(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let info = Dictionary::new();
    info.insert(gs("major"), Variant::Int(4));
    info.insert(gs("minor"), Variant::Int(8));
    info.insert(gs("patch"), Variant::Int(0));
    info.insert(gs("hex"), Variant::Int(0x04_08_00));
    info.insert(gs("status"), gs("stable"));
    info.insert(gs("build"), gs(""));
    info.insert(gs("hash"), gs("6b1d9928"));
    info.insert(gs("timestamp"), Variant::Int(0));
    info.insert(gs("string"), gs("4.8.stable.bodot"));
    Ok(Variant::Dictionary(info))
}

fn m_eng_architecture(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(std::env::consts::ARCH))
}

fn m_eng_empty_dict(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(Dictionary::new()))
}

fn m_eng_license(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(
        "Bodot is a clean-room Rust rewrite of Godot Engine 4.8-stable (MIT). \
         Godot Engine is Copyright (c) 2014-present Godot Engine contributors; \
         Copyright (c) 2007-2014 Juan Linietsky, Ariel Manzur.",
    ))
}

fn m_eng_counter(object: &mut Object, _args: &[Variant], name: &'static str) -> Result<Variant, String> {
    Ok(bg(object, name))
}

fn m_eng_fps(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_eng_zero_float(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(0.0))
}

fn m_eng_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_eng_zero(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_eng_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_eng_register_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_str(args, 0, "");
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    let singletons = dict(object, "singletons");
    singletons.insert(gs(&name), value);
    store_dict(object, "singletons", singletons);
    Ok(Variant::Nil)
}

fn m_eng_unregister_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let singletons = dict(object, "singletons");
    singletons.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "singletons", singletons);
    Ok(Variant::Nil)
}

fn m_eng_has_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        dict(object, "singletons").get(&gs(&arg_str(args, 0, ""))).is_some(),
    ))
}

fn m_eng_get_singleton(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(dict(object, "singletons")
        .get(&gs(&arg_str(args, 0, "")))
        .unwrap_or(Variant::Nil))
}

fn m_eng_singleton_list(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for key in dict(object, "singletons").keys() {
        names.push_back(GString::from_utf8(&text(&key)));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_eng_empty_array(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

fn m_eng_frames_drawn(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_eng_counter(object, args, "frames_drawn")
}

fn m_eng_physics_frames(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_eng_counter(object, args, "physics_frames")
}

fn m_eng_process_frames(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_eng_counter(object, args, "process_frames")
}

const ENGINE_ROWS: &[Row] = &[
    ("capture_script_backtraces", &[("enabled", VariantType::Bool)], VariantType::Nil, m_eng_nil),
    ("get_architecture_name", &[], VariantType::String, m_eng_architecture),
    ("get_author_info", &[], VariantType::Dictionary, m_eng_empty_dict),
    ("get_copyright_info", &[], VariantType::Array, m_eng_empty_array),
    ("get_donor_info", &[], VariantType::Dictionary, m_eng_empty_dict),
    ("get_frames_drawn", &[], VariantType::Int, m_eng_frames_drawn),
    ("get_frames_per_second", &[], VariantType::Float, m_eng_fps),
    ("get_license_info", &[], VariantType::Dictionary, m_eng_empty_dict),
    ("get_license_text", &[], VariantType::String, m_eng_license),
    ("get_main_loop", &[], VariantType::Object, m_eng_nil),
    ("get_physics_frames", &[], VariantType::Int, m_eng_physics_frames),
    ("get_physics_interpolation_fraction", &[], VariantType::Float, m_eng_zero_float),
    ("get_process_frames", &[], VariantType::Int, m_eng_process_frames),
    ("get_script_language", &[("index", VariantType::Int)], VariantType::Object, m_eng_nil),
    ("get_script_language_count", &[], VariantType::Int, m_eng_zero),
    ("get_singleton", &[("name", VariantType::StringName)], VariantType::Object, m_eng_get_singleton),
    ("get_singleton_list", &[], VariantType::PackedStringArray, m_eng_singleton_list),
    ("get_version_info", &[], VariantType::Dictionary, m_eng_version_info),
    ("get_write_movie_path", &[], VariantType::String, m_cdb_empty),
    ("has_singleton", &[("name", VariantType::StringName)], VariantType::Bool, m_eng_has_singleton),
    ("is_editor_hint", &[], VariantType::Bool, m_eng_false),
    ("is_embedded_in_editor", &[], VariantType::Bool, m_eng_false),
    ("is_in_physics_frame", &[], VariantType::Bool, m_eng_false),
    ("register_script_language", &[("language", VariantType::Object)], VariantType::Nil, m_eng_nil),
    ("register_singleton", &[("name", VariantType::StringName), ("instance", VariantType::Object)], VariantType::Nil, m_eng_register_singleton),
    ("unregister_script_language", &[("language", VariantType::Object)], VariantType::Nil, m_eng_nil),
    ("unregister_singleton", &[("name", VariantType::StringName)], VariantType::Nil, m_eng_unregister_singleton),
];

#[cfg(test)]
mod engine_tests {
    use super::*;

    #[test]
    fn engine_singletons_and_version() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let engine = Object::new("Engine").unwrap();
        let mut engine = engine.lock().unwrap();
        match engine.call("get_version_info", &[]).unwrap() {
            Variant::Dictionary(info) => {
                assert_eq!(info.get(&gs("major")), Some(Variant::Int(4)));
                assert_eq!(info.get(&gs("minor")), Some(Variant::Int(8)));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_ne!(engine.call("get_architecture_name", &[]).unwrap(), gs(""));
        assert_eq!(engine.call("is_editor_hint", &[]).unwrap(), Variant::Bool(false));
        engine
            .call("register_singleton", &[gs("AudioServer"), Variant::Int(7)])
            .unwrap();
        assert_eq!(
            engine.call("has_singleton", &[gs("AudioServer")]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            engine.call("get_singleton", &[gs("AudioServer")]).unwrap(),
            Variant::Int(7)
        );
        match engine.call("get_singleton_list", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        engine
            .call("unregister_singleton", &[gs("AudioServer")])
            .unwrap();
        assert_eq!(
            engine.call("has_singleton", &[gs("AudioServer")]).unwrap(),
            Variant::Bool(false)
        );
    }
}

// -------------------------------------------------------------------- Time

fn now_unix() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parts(unix: f64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let seconds = unix.floor() as i64;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let weekday = (days + 4).rem_euclid(7);
    (year, month, day, weekday, rest / 3_600, (rest % 3_600) / 60, rest % 60)
}

fn datetime_dict(unix: f64) -> Dictionary {
    let (year, month, day, weekday, hour, minute, second) = parts(unix);
    let dict = Dictionary::new();
    dict.insert(gs("year"), Variant::Int(year));
    dict.insert(gs("month"), Variant::Int(month));
    dict.insert(gs("day"), Variant::Int(day));
    dict.insert(gs("weekday"), Variant::Int(weekday));
    dict.insert(gs("hour"), Variant::Int(hour));
    dict.insert(gs("minute"), Variant::Int(minute));
    dict.insert(gs("second"), Variant::Int(second));
    dict.insert(gs("dst"), Variant::Bool(false));
    dict
}

fn datetime_text(unix: f64, use_space: bool) -> String {
    let (year, month, day, _, hour, minute, second) = parts(unix);
    format!(
        "{year:04}-{month:02}-{day:02}{}{hour:02}:{minute:02}:{second:02}",
        if use_space { ' ' } else { 'T' }
    )
}

fn date_text(unix: f64) -> String {
    let (year, month, day, ..) = parts(unix);
    format!("{year:04}-{month:02}-{day:02}")
}

fn time_text(unix: f64) -> String {
    let (_, _, _, _, hour, minute, second) = parts(unix);
    format!("{hour:02}:{minute:02}:{second:02}")
}

fn parse_datetime(source: &str) -> Option<f64> {
    let cleaned = source.trim().replace('T', " ");
    let mut date_time = cleaned.split_whitespace();
    let date = date_time.next()?;
    let time = date_time.next().unwrap_or("00:00:00");
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    let mut time_parts = time.split(':');
    let hour: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    let minute: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    let second: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    Some(
        (days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second) as f64,
    )
}

fn dict_int(dict: &Dictionary, key: &str) -> i64 {
    match dict.get(&gs(key)) {
        Some(value) => value.as_int(),
        None => 0,
    }
}

fn m_time_dict_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(datetime_dict(now_unix())))
}

fn m_time_dict_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(datetime_dict(crate::arg_f(args, 0, 0.0))))
}

fn m_time_date_dict_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(now_unix());
    dict.erase(&gs("hour"));
    dict.erase(&gs("minute"));
    dict.erase(&gs("second"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_date_dict_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(crate::arg_f(args, 0, 0.0));
    dict.erase(&gs("hour"));
    dict.erase(&gs("minute"));
    dict.erase(&gs("second"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_time_dict_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(now_unix());
    dict.erase(&gs("year"));
    dict.erase(&gs("month"));
    dict.erase(&gs("day"));
    dict.erase(&gs("weekday"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_time_dict_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = datetime_dict(crate::arg_f(args, 0, 0.0));
    dict.erase(&gs("year"));
    dict.erase(&gs("month"));
    dict.erase(&gs("day"));
    dict.erase(&gs("weekday"));
    Ok(Variant::Dictionary(dict))
}

fn m_time_datetime_system(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&datetime_text(now_unix(), crate::arg_b(args, 0, false))))
}

fn m_time_datetime_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&datetime_text(
        crate::arg_f(args, 0, 0.0),
        crate::arg_b(args, 1, false),
    )))
}

fn m_time_datetime_from_dict(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = match args.first().cloned().unwrap_or(Variant::Nil) {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    let unix = (days_from_civil(
        dict_int(&dict, "year"),
        dict_int(&dict, "month"),
        dict_int(&dict, "day"),
    ) * 86_400
        + dict_int(&dict, "hour") * 3_600
        + dict_int(&dict, "minute") * 60
        + dict_int(&dict, "second")) as f64;
    Ok(gs(&datetime_text(unix, crate::arg_b(args, 1, false))))
}

fn m_time_datetime_from_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match parse_datetime(&arg_str(args, 0, "")) {
        Some(unix) => Ok(Variant::Dictionary(datetime_dict(unix))),
        None => Ok(Variant::Dictionary(Dictionary::new())),
    }
}

fn m_time_date_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&date_text(now_unix())))
}

fn m_time_date_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&date_text(crate::arg_f(args, 0, 0.0))))
}

fn m_time_time_system(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&time_text(now_unix())))
}

fn m_time_time_unix(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&time_text(crate::arg_f(args, 0, 0.0))))
}

fn m_time_offset_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let minutes = crate::arg_i(args, 0, 0);
    let sign = if minutes < 0 { '-' } else { '+' };
    let total = minutes.abs();
    Ok(gs(&format!("{sign}{:02}:{:02}", total / 60, total % 60)))
}

fn m_time_ticks_msec(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int((now_unix() * 1_000.0) as i64))
}

fn m_time_ticks_usec(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int((now_unix() * 1_000_000.0) as i64))
}

fn m_time_unix_from_dict(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let dict = match args.first().cloned().unwrap_or(Variant::Nil) {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    Ok(Variant::Float(
        (days_from_civil(
            dict_int(&dict, "year"),
            dict_int(&dict, "month"),
            dict_int(&dict, "day"),
        ) * 86_400
            + dict_int(&dict, "hour") * 3_600
            + dict_int(&dict, "minute") * 60
            + dict_int(&dict, "second")) as f64,
    ))
}

fn m_time_unix_from_string(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        parse_datetime(&arg_str(args, 0, "")).unwrap_or(0.0),
    ))
}

fn m_time_zone(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let zone = Dictionary::new();
    zone.insert(gs("bias"), Variant::Int(0));
    zone.insert(gs("name"), gs("UTC"));
    Ok(Variant::Dictionary(zone))
}

fn m_time_now(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(now_unix()))
}

const TIME_ROWS: &[Row] = &[
    ("get_date_dict_from_system", &[], VariantType::Dictionary, m_time_date_dict_system),
    ("get_date_dict_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::Dictionary, m_time_date_dict_unix),
    ("get_date_string_from_system", &[], VariantType::String, m_time_date_system),
    ("get_date_string_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::String, m_time_date_unix),
    ("get_datetime_dict_from_datetime_string", &[("datetime", VariantType::String), ("weekday", VariantType::Bool)], VariantType::Dictionary, m_time_datetime_from_string),
    ("get_datetime_dict_from_system", &[("utc", VariantType::Bool)], VariantType::Dictionary, m_time_dict_system),
    ("get_datetime_dict_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::Dictionary, m_time_dict_unix),
    ("get_datetime_string_from_datetime_dict", &[("datetime", VariantType::Dictionary), ("use_space", VariantType::Bool)], VariantType::String, m_time_datetime_from_dict),
    ("get_datetime_string_from_system", &[("utc", VariantType::Bool), ("use_space", VariantType::Bool)], VariantType::String, m_time_datetime_system),
    ("get_datetime_string_from_unix_time", &[("unix_time_val", VariantType::Int), ("use_space", VariantType::Bool)], VariantType::String, m_time_datetime_unix),
    ("get_offset_string_from_offset_minutes", &[("offset_minutes", VariantType::Int)], VariantType::String, m_time_offset_string),
    ("get_ticks_msec", &[], VariantType::Int, m_time_ticks_msec),
    ("get_ticks_usec", &[], VariantType::Int, m_time_ticks_usec),
    ("get_time_dict_from_system", &[("utc", VariantType::Bool)], VariantType::Dictionary, m_time_time_dict_system),
    ("get_time_dict_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::Dictionary, m_time_time_dict_unix),
    ("get_time_string_from_system", &[("utc", VariantType::Bool)], VariantType::String, m_time_time_system),
    ("get_time_string_from_unix_time", &[("unix_time_val", VariantType::Int)], VariantType::String, m_time_time_unix),
    ("get_time_zone_from_system", &[], VariantType::Dictionary, m_time_zone),
    ("get_unix_time_from_datetime_dict", &[("datetime", VariantType::Dictionary)], VariantType::Float, m_time_unix_from_dict),
    ("get_unix_time_from_datetime_string", &[("datetime", VariantType::String)], VariantType::Float, m_time_unix_from_string),
    ("get_unix_time_from_system", &[], VariantType::Float, m_time_now),
];

#[cfg(test)]
mod time_tests {
    use super::*;

    #[test]
    fn time_conversions() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let time = Object::new("Time").unwrap();
        let mut time = time.lock().unwrap();
        assert_eq!(
            time.call("get_datetime_string_from_unix_time", &[Variant::Int(0)])
                .unwrap(),
            gs("1970-01-01T00:00:00")
        );
        assert_eq!(
            time.call("get_unix_time_from_datetime_string", &[gs("1970-01-01T00:00:00")])
                .unwrap(),
            Variant::Float(0.0)
        );
        assert_eq!(
            time.call("get_date_string_from_unix_time", &[Variant::Int(86_400)])
                .unwrap(),
            gs("1970-01-02")
        );
        assert_eq!(
            time.call("get_offset_string_from_offset_minutes", &[Variant::Int(-90)])
                .unwrap(),
            gs("-01:30")
        );
        match time.call("get_datetime_dict_from_unix_time", &[Variant::Int(0)]).unwrap() {
            Variant::Dictionary(dict) => {
                assert_eq!(dict.get(&gs("year")), Some(Variant::Int(1970)));
                assert_eq!(dict.get(&gs("weekday")), Some(Variant::Int(4)));
            }
            other => panic!("unexpected {other:?}"),
        }
        match time.call("get_ticks_msec", &[]).unwrap() {
            Variant::Int(ticks) => assert!(ticks > 0),
            other => panic!("unexpected {other:?}"),
        }
    }
}

// -------------------------------------------------------- ProjectSettings

fn settings(object: &Object) -> Dictionary {
    dict(object, "settings")
}

fn m_ps_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_str(args, 0, "");
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    let all = settings(object);
    if all.get(&gs(&name)) != Some(value.clone()) {
        let changed = match bg(object, "changed") {
            Variant::Array(array) => array,
            _ => Array::new(),
        };
        if !(0..changed.size()).any(|i| changed.get(i).map(|v| text(&v)) == Some(name.clone())) {
            changed.push_back(gs(&name));
        }
        bs(object, "changed", Variant::Array(changed));
    }
    all.insert(gs(&name), value);
    store_dict(object, "settings", all);
    Ok(Variant::Nil)
}

fn m_ps_get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(settings(object)
        .get(&gs(&arg_str(args, 0, "")))
        .unwrap_or_else(|| args.get(1).cloned().unwrap_or(Variant::Nil)))
}

fn m_ps_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(settings(object).get(&gs(&arg_str(args, 0, ""))).is_some()))
}

fn m_ps_clear(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let all = settings(object);
    all.erase(&gs(&arg_str(args, 0, "")));
    store_dict(object, "settings", all);
    Ok(Variant::Nil)
}

fn m_ps_changed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    if let Variant::Array(array) = bg(object, "changed") {
        for index in 0..array.size() {
            if let Some(value) = array.get(index) {
                names.push_back(GString::from_utf8(&text(&value)));
            }
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_ps_changed_in_group(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let prefix = arg_str(args, 0, "");
    let mut names = PackedStringArray::new();
    if let Variant::Array(array) = bg(object, "changed") {
        for index in 0..array.size() {
            if let Some(value) = array.get(index) {
                let name = text(&value);
                if name.starts_with(&prefix) {
                    names.push_back(GString::from_utf8(&name));
                }
            }
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_ps_add_info(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let infos = match bg(object, "property_info") {
        Variant::Array(array) => array,
        _ => Array::new(),
    };
    infos.push_back(args.first().cloned().unwrap_or(Variant::Nil));
    bs(object, "property_info", Variant::Array(infos));
    Ok(Variant::Nil)
}

fn m_ps_global_classes(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

fn m_ps_order(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(match bg(object, "order") {
        Variant::Dictionary(order) => order.get(&gs(&arg_str(args, 0, ""))).unwrap_or(Variant::Int(0)),
        _ => Variant::Int(0),
    })
}

fn m_ps_set_order(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let order = match bg(object, "order") {
        Variant::Dictionary(order) => order,
        _ => Dictionary::new(),
    };
    order.insert(
        gs(&arg_str(args, 0, "")),
        Variant::Int(crate::arg_i(args, 1, 0)),
    );
    bs(object, "order", Variant::Dictionary(order));
    Ok(Variant::Nil)
}

fn m_ps_globalize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    if let Some(rest) = path.strip_prefix("res://") {
        let base = std::env::current_dir().unwrap_or_default();
        return Ok(gs(&base.join(rest).to_string_lossy()));
    }
    Ok(gs(&path))
}

fn m_ps_localize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    let base = std::env::current_dir().unwrap_or_default();
    let base = base.to_string_lossy().to_string();
    if let Some(rest) = path.strip_prefix(&base) {
        return Ok(gs(&format!("res://{}", rest.trim_start_matches('/'))));
    }
    Ok(gs(&path))
}

fn m_ps_load_pack(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_ps_save_text(object: &Object) -> String {
    let mut out = String::new();
    for name in settings(object).keys() {
        let value = settings(object).get(&name).unwrap_or(Variant::Nil);
        let rendered = match &value {
            Variant::String(s) => format!("\"{}\"", s),
            other => other.stringify(true),
        };
        out.push_str(&text(&name));
        out.push('=');
        out.push_str(&rendered);
        out.push('\n');
    }
    out
}

fn m_ps_save(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let base = std::env::current_dir().unwrap_or_default();
    match std::fs::write(base.join("project.godot"), m_ps_save_text(object)) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_ps_save_custom(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let path = arg_str(args, 0, "");
    match std::fs::write(path, m_ps_save_text(object)) {
        Ok(()) => Ok(Variant::Int(0)),
        Err(_) => Ok(Variant::Int(7)),
    }
}

fn m_ps_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flags = match bg(object, "flags") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    flags.insert(
        gs(&arg_str(args, 0, "")),
        args.get(1).cloned().unwrap_or(Variant::Bool(true)),
    );
    bs(object, "flags", Variant::Dictionary(flags));
    Ok(Variant::Nil)
}

fn m_ps_initial(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_ps_set(object, args)
}

const PROJECT_ROWS: &[Row] = &[
    ("add_property_info", &[("info", VariantType::Dictionary)], VariantType::Nil, m_ps_add_info),
    ("check_changed_settings_in_group", &[("setting_prefix", VariantType::String)], VariantType::PackedStringArray, m_ps_changed_in_group),
    ("clear", &[("name", VariantType::String)], VariantType::Nil, m_ps_clear),
    ("get_changed_settings", &[], VariantType::PackedStringArray, m_ps_changed),
    ("get_global_class_list", &[], VariantType::Array, m_ps_global_classes),
    ("get_order", &[("name", VariantType::String)], VariantType::Int, m_ps_order),
    ("get_setting", &[("name", VariantType::String), ("default", VariantType::Nil)], VariantType::Nil, m_ps_get),
    ("get_setting_with_override", &[("name", VariantType::StringName)], VariantType::Nil, m_ps_get),
    ("get_setting_with_override_and_custom_features", &[("name", VariantType::StringName), ("features", VariantType::PackedStringArray)], VariantType::Nil, m_ps_get),
    ("globalize_path", &[("path", VariantType::String)], VariantType::String, m_ps_globalize),
    ("has_setting", &[("name", VariantType::String)], VariantType::Bool, m_ps_has),
    ("load_resource_pack", &[("pack", VariantType::String), ("replace_files", VariantType::Bool), ("offset", VariantType::Int)], VariantType::Bool, m_ps_load_pack),
    ("localize_path", &[("path", VariantType::String)], VariantType::String, m_ps_localize),
    ("save", &[], VariantType::Int, m_ps_save),
    ("save_custom", &[("file", VariantType::String)], VariantType::Int, m_ps_save_custom),
    ("set_as_basic", &[("name", VariantType::String), ("basic", VariantType::Bool)], VariantType::Nil, m_ps_flag),
    ("set_as_internal", &[("name", VariantType::String), ("internal", VariantType::Bool)], VariantType::Nil, m_ps_flag),
    ("set_initial_value", &[("name", VariantType::String), ("value", VariantType::Nil)], VariantType::Nil, m_ps_initial),
    ("set_order", &[("name", VariantType::String), ("position", VariantType::Int)], VariantType::Nil, m_ps_set_order),
    ("set_restart_if_changed", &[("name", VariantType::String), ("restart", VariantType::Bool)], VariantType::Nil, m_ps_flag),
    ("set_setting", &[("name", VariantType::String), ("value", VariantType::Nil)], VariantType::Nil, m_ps_set),
];

#[cfg(test)]
mod project_tests {
    use super::*;

    #[test]
    fn project_settings_round_trip() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let project = Object::new("ProjectSettings").unwrap();
        let mut project = project.lock().unwrap();
        project
            .call("set_setting", &[gs("application/config/name"), gs("Bodot")])
            .unwrap();
        project
            .call("set_setting", &[gs("display/window/size/viewport_width"), Variant::Int(1280)])
            .unwrap();
        assert_eq!(
            project.call("get_setting", &[gs("application/config/name")]).unwrap(),
            gs("Bodot")
        );
        assert_eq!(
            project.call("get_setting", &[gs("missing"), Variant::Int(5)]).unwrap(),
            Variant::Int(5)
        );
        assert_eq!(
            project.call("has_setting", &[gs("application/config/name")]).unwrap(),
            Variant::Bool(true)
        );
        match project.call("get_changed_settings", &[]).unwrap() {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 2),
            other => panic!("unexpected {other:?}"),
        }
        match project
            .call("check_changed_settings_in_group", &[gs("display/")])
            .unwrap()
        {
            Variant::PackedStringArray(names) => assert_eq!(names.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        let global = text(&project.call("globalize_path", &[gs("res://icon.svg")]).unwrap());
        assert!(global.ends_with("icon.svg"), "{global}");
        assert_eq!(
            project.call("localize_path", &[gs(&global)]).unwrap(),
            gs("res://icon.svg")
        );
        project.call("clear", &[gs("application/config/name")]).unwrap();
        assert_eq!(
            project.call("has_setting", &[gs("application/config/name")]).unwrap(),
            Variant::Bool(false)
        );
    }
}

// ------------------------------------------------------- TranslationServer

fn as_object(value: &Variant) -> Option<bodot_core::object::ObjectHandle> {
    match value {
        Variant::Object(id) => {
            bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*id))
        }
        _ => None,
    }
}

fn translation_ids(object: &Object) -> Array {
    match bg(object, "translations") {
        Variant::Array(array) => array,
        _ => Array::new(),
    }
}

fn store_translations(object: &mut Object, array: Array) {
    bs(object, "translations", Variant::Array(array));
}

fn translation_locale(handle: &bodot_core::object::ObjectHandle) -> String {
    let guard = handle.lock().unwrap_or_else(|e| e.into_inner());
    let locale = guard.get("locale");
    if locale == Variant::Nil {
        String::new()
    } else {
        text(&locale)
    }
}

fn normalize_locale(locale: &str) -> String {
    let normalized = locale.replace('-', "_");
    let mut parts = normalized.split('_');
    let language = parts.next().unwrap_or("").to_lowercase();
    let rest: Vec<String> = parts.map(|part| part.to_uppercase()).collect();
    if rest.is_empty() {
        language
    } else {
        format!("{language}_{}", rest.join("_"))
    }
}

fn m_tr_set_locale(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let locale = normalize_locale(&arg_str(args, 0, "en"));
    bs(object, "locale", gs(&locale));
    Ok(Variant::Nil)
}

fn m_tr_locale(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(bg(object, "locale"))
}

fn m_tr_standardize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&normalize_locale(&arg_str(args, 0, ""))))
}

fn m_tr_compare(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let a = normalize_locale(&arg_str(args, 0, ""));
    let b = normalize_locale(&arg_str(args, 1, ""));
    Ok(Variant::Int(match a.cmp(&b) {
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
    }))
}

fn m_tr_add(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    ids.push_back(args.first().cloned().unwrap_or(Variant::Nil));
    store_translations(object, ids);
    Ok(Variant::Nil)
}

fn m_tr_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    store_translations(object, Array::new());
    Ok(Variant::Nil)
}

fn m_tr_all(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(translation_ids(object)))
}

fn m_tr_loaded_locales(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    let mut names = PackedStringArray::new();
    for index in 0..ids.size() {
        if let Some(handle) = ids.get(index).and_then(|value| as_object(&value)) {
            let locale = translation_locale(&handle);
            if !locale.is_empty() {
                names.push_back(GString::from_utf8(&locale));
            }
        }
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_tr_has(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    let wanted = text(&args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Bool(
        (0..ids.size()).any(|i| ids.get(i).map(|v| text(&v)) == Some(wanted.clone())),
    ))
}

fn m_tr_has_locale(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let wanted = normalize_locale(&arg_str(args, 0, ""));
    let ids = translation_ids(object);
    Ok(Variant::Bool((0..ids.size()).any(|i| {
        ids.get(i)
            .and_then(|value| as_object(&value))
            .map(|handle| normalize_locale(&translation_locale(&handle)) == wanted)
            .unwrap_or(false)
    })))
}

fn m_tr_object(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let wanted = normalize_locale(&arg_str(args, 0, ""));
    let ids = translation_ids(object);
    for index in 0..ids.size() {
        if let Some(value) = ids.get(index) {
            if let Some(handle) = as_object(&value) {
                if normalize_locale(&translation_locale(&handle)) == wanted {
                    return Ok(value);
                }
            }
        }
    }
    Ok(Variant::Nil)
}

fn m_tr_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let ids = translation_ids(object);
    let wanted = text(&args.first().cloned().unwrap_or(Variant::Nil));
    let kept = Array::new();
    for index in 0..ids.size() {
        if let Some(value) = ids.get(index) {
            if text(&value) != wanted {
                kept.push_back(value);
            }
        }
    }
    store_translations(object, kept);
    Ok(Variant::Nil)
}

fn translate_message(object: &Object, message: &str, context: &str) -> String {
    let ids = translation_ids(object);
    for index in 0..ids.size() {
        let Some(handle) = ids.get(index).and_then(|value| as_object(&value)) else {
            continue;
        };
        let mut guard = handle.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.has_method("get_message") {
            continue;
        }
        let args = if context.is_empty() {
            vec![gs(message)]
        } else {
            vec![gs(message), gs(context)]
        };
        if let Ok(Variant::String(translated)) = guard.call("get_message", &args) {
            if !translated.is_empty() {
                return translated.to_string();
            }
        }
    }
    message.to_string()
}

fn m_tr_translate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let message = arg_str(args, 0, "");
    let context = arg_str(args, 1, "");
    Ok(gs(&translate_message(object, &message, &context)))
}

fn m_tr_translate_plural(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let message = arg_str(args, 0, "");
    let plural = arg_str(args, 1, "");
    let count = crate::arg_i(args, 2, 1);
    let context = arg_str(args, 3, "");
    let base = if count == 1 { message } else { plural };
    Ok(gs(&translate_message(object, &base, &context)))
}

fn m_tr_domain(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let domains = match bg(object, "domains") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    let name = arg_str(args, 0, "");
    if let Some(existing) = domains.get(&gs(&name)) {
        return Ok(existing);
    }
    let index = domains.size() as i64;
    domains.insert(gs(&name), Variant::Int(index));
    bs(object, "domains", Variant::Dictionary(domains));
    Ok(Variant::Int(index))
}

fn m_tr_has_domain(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(match bg(object, "domains") {
        Variant::Dictionary(dict) => dict.get(&gs(&arg_str(args, 0, ""))).is_some(),
        _ => false,
    }))
}

fn m_tr_remove_domain(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let domains = match bg(object, "domains") {
        Variant::Dictionary(dict) => dict,
        _ => Dictionary::new(),
    };
    domains.erase(&gs(&arg_str(args, 0, "")));
    bs(object, "domains", Variant::Dictionary(domains));
    Ok(Variant::Nil)
}

fn m_tr_plural_rules(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(2))
}

fn m_tr_percent(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(gs("%"))
}

fn m_tr_format_number(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let number = crate::arg_f(args, 0, 0.0);
    let decimals = crate::arg_i(args, 1, -1);
    if decimals >= 0 {
        Ok(gs(&format!("{:.*}", decimals as usize, number)))
    } else {
        Ok(gs(&format!("{number}")))
    }
}

fn m_tr_parse_number(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let source = arg_str(args, 0, "").replace(',', "");
    Ok(Variant::Float(source.trim().parse().unwrap_or(0.0)))
}

fn m_tr_pseudolocalize(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&format!("[!! {} !!]", arg_str(args, 0, ""))))
}

fn m_tr_reload(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_tr_all_codes(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for code in ["en", "de", "es", "fr", "ja", "ko", "pt", "ru", "zh", "zh_Hant"] {
        names.push_back(GString::from_utf8(code));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_tr_all_countries(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for code in ["US", "GB", "DE", "FR", "ES", "JP", "KR", "BR", "RU", "CN", "TW"] {
        names.push_back(GString::from_utf8(code));
    }
    Ok(Variant::PackedStringArray(names))
}

fn m_tr_all_scripts(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut names = PackedStringArray::new();
    for code in ["Latn", "Cyrl", "Arab", "Hani", "Hang", "Hira", "Kana", "Grek", "Hebr"] {
        names.push_back(GString::from_utf8(code));
    }
    Ok(Variant::PackedStringArray(names))
}

fn code_name(code: &str, table: &[(&str, &str)]) -> String {
    table
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(code))
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| code.to_string())
}

fn m_tr_language_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&code_name(&arg_str(args, 0, ""), &[
        ("en", "English"), ("de", "German"), ("es", "Spanish"), ("fr", "French"),
        ("ja", "Japanese"), ("ko", "Korean"), ("pt", "Portuguese"), ("ru", "Russian"),
        ("zh", "Chinese"), ("zh_Hant", "Traditional Chinese"),
    ])))
}

fn m_tr_country_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&code_name(&arg_str(args, 0, ""), &[
        ("US", "United States"), ("GB", "United Kingdom"), ("DE", "Germany"),
        ("FR", "France"), ("ES", "Spain"), ("JP", "Japan"), ("KR", "South Korea"),
        ("BR", "Brazil"), ("RU", "Russia"), ("CN", "China"), ("TW", "Taiwan"),
    ])))
}

fn m_tr_script_name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(gs(&code_name(&arg_str(args, 0, ""), &[
        ("Latn", "Latin"), ("Cyrl", "Cyrillic"), ("Arab", "Arabic"), ("Hani", "Han"),
        ("Hang", "Hangul"), ("Hira", "Hiragana"), ("Kana", "Katakana"),
        ("Grek", "Greek"), ("Hebr", "Hebrew"),
    ])))
}

fn m_tr_find(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Dictionary(Dictionary::new()))
}

const TRANSLATION_ROWS: &[Row] = &[
    ("add_translation", &[("translation", VariantType::Object)], VariantType::Nil, m_tr_add),
    ("clear", &[], VariantType::Nil, m_tr_clear),
    ("compare_locales", &[("locale_a", VariantType::String), ("locale_b", VariantType::String)], VariantType::Int, m_tr_compare),
    ("find_translations", &[("path", VariantType::String), ("min_value", VariantType::Float), ("max_value", VariantType::Float)], VariantType::Dictionary, m_tr_find),
    ("format_number", &[("number", VariantType::String), ("decimals", VariantType::Int)], VariantType::String, m_tr_format_number),
    ("get_all_countries", &[], VariantType::PackedStringArray, m_tr_all_countries),
    ("get_all_languages", &[], VariantType::PackedStringArray, m_tr_all_codes),
    ("get_all_scripts", &[], VariantType::PackedStringArray, m_tr_all_scripts),
    ("get_country_name", &[("country", VariantType::String)], VariantType::String, m_tr_country_name),
    ("get_language_name", &[("language", VariantType::String)], VariantType::String, m_tr_language_name),
    ("get_loaded_locales", &[], VariantType::PackedStringArray, m_tr_loaded_locales),
    ("get_locale", &[], VariantType::String, m_tr_locale),
    ("get_locale_name", &[("locale", VariantType::String)], VariantType::String, m_tr_language_name),
    ("get_or_add_domain", &[("domain", VariantType::StringName)], VariantType::Int, m_tr_domain),
    ("get_percent_sign", &[], VariantType::String, m_tr_percent),
    ("get_plural_rules", &[("locale", VariantType::String)], VariantType::Int, m_tr_plural_rules),
    ("get_script_name", &[("script", VariantType::String)], VariantType::String, m_tr_script_name),
    ("get_tool_locale", &[], VariantType::String, m_tr_locale),
    ("get_translation_object", &[("locale", VariantType::String)], VariantType::Object, m_tr_object),
    ("get_translations", &[], VariantType::Array, m_tr_all),
    ("has_domain", &[("domain", VariantType::StringName)], VariantType::Bool, m_tr_has_domain),
    ("has_translation", &[("translation", VariantType::Object), ("locale", VariantType::String)], VariantType::Bool, m_tr_has),
    ("has_translation_for_locale", &[("locale", VariantType::String)], VariantType::Bool, m_tr_has_locale),
    ("parse_number", &[("number", VariantType::String), ("locale", VariantType::String)], VariantType::Float, m_tr_parse_number),
    ("pseudolocalize", &[("message", VariantType::StringName)], VariantType::StringName, m_tr_pseudolocalize),
    ("reload_pseudolocalization", &[], VariantType::Nil, m_tr_reload),
    ("remove_domain", &[("domain", VariantType::StringName)], VariantType::Nil, m_tr_remove_domain),
    ("remove_translation", &[("translation", VariantType::Object)], VariantType::Nil, m_tr_remove),
    ("set_locale", &[("locale", VariantType::String)], VariantType::Nil, m_tr_set_locale),
    ("standardize_locale", &[("locale", VariantType::String), ("add_defaults", VariantType::Bool)], VariantType::String, m_tr_standardize),
    ("translate", &[("message", VariantType::StringName), ("context", VariantType::StringName)], VariantType::StringName, m_tr_translate),
    ("translate_plural", &[("message", VariantType::StringName), ("plural_message", VariantType::StringName), ("n", VariantType::Int), ("context", VariantType::StringName)], VariantType::StringName, m_tr_translate_plural),
];

#[cfg(test)]
mod translation_tests {
    use super::*;

    #[test]
    fn translation_server_locales() {
        let _guard = crate::test_serial();
        init_node_classes();
        init_bag_classes();
        let server = Object::new("TranslationServer").unwrap();
        let mut server = server.lock().unwrap();
        server.call("set_locale", &[gs("en-us")]).unwrap();
        assert_eq!(server.call("get_locale", &[]).unwrap(), gs("en_US"));
        assert_eq!(
            server.call("standardize_locale", &[gs("pt-br")]).unwrap(),
            gs("pt_BR")
        );
        assert_eq!(
            server.call("compare_locales", &[gs("en_US"), gs("en-us")]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            server.call("translate", &[gs("Hello")]).unwrap(),
            gs("Hello")
        );
        assert_eq!(
            server.call("translate_plural", &[gs("one"), gs("many"), Variant::Int(3)]).unwrap(),
            gs("many")
        );
        assert_eq!(
            server.call("pseudolocalize", &[gs("Hi")]).unwrap(),
            gs("[!! Hi !!]")
        );
        assert_eq!(
            server.call("format_number", &[Variant::Float(1.5), Variant::Int(2)]).unwrap(),
            gs("1.50")
        );
        assert_eq!(
            server.call("parse_number", &[gs("1,234.5")]).unwrap(),
            Variant::Float(1234.5)
        );
        assert_eq!(
            server.call("get_language_name", &[gs("de")]).unwrap(),
            gs("German")
        );
        assert_eq!(
            server.call("get_or_add_domain", &[gs("main")]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            server.call("get_or_add_domain", &[gs("main")]).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(
            server.call("get_or_add_domain", &[gs("extra")]).unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            server.call("has_domain", &[gs("extra")]).unwrap(),
            Variant::Bool(true)
        );
        server.call("remove_domain", &[gs("extra")]).unwrap();
        assert_eq!(
            server.call("has_domain", &[gs("extra")]).unwrap(),
            Variant::Bool(false)
        );
    }
}
