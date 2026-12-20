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

/// Registers the `JSON` singleton.
pub fn init_bag_classes() {
    init_node_classes();
    if class_db().class_exists("JSON") {
        return;
    }
    let mut builder = BagState::register(ClassInfo::new("JSON", Some("RefCounted")))
        .constructor(|| {
            let mut state = BagState::default();
            state.values.insert("data".into(), Variant::Nil);
            state.values.insert("text".into(), Variant::String(GString::from_utf8("")));
            state.values.insert("error_line".into(), Variant::Int(0));
            state.values.insert("error_message".into(), Variant::String(GString::from_utf8("")));
            Box::new(state)
        });
    for (name, args, return_type, handler) in JSON_ROWS {
        builder = builder.method(method_with_defaults(
            name,
            args,
            &vec![Variant::Nil; args.len()],
            *return_type,
            *handler,
        ));
    }
    register_class(builder).expect("JSON");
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
