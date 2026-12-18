//! The `Script` and `GDScript` resource classes, mirroring
//! `core/object/script_language.h` and `modules/gdscript/gdscript.h`.

use std::path::Path;

use bodot_core::error::{Error, Result};
use bodot_core::object::{
    class_db, method, method_with_defaults, property, register_class, ClassInfo, Object,
    ObjectHandle, PropertyDef, PropertyInfo,
};
use bodot_core::string::GString;
use bodot_core::variant::{Variant, VariantType};

use super::parser::parse;

/// `GDScript` state: the source text and the path it was loaded from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GdScriptState {
    pub source: String,
    pub path: String,
}

/// Registers `Script` (abstract base) and `GDScript`.
pub fn init_gdscript_classes() {
    bodot_core::io::resource_loader::init_resource_classes();
    if class_db().class_exists("GDScript") {
        return;
    }
    register_class(
        ClassInfo::new("Script", Some("Resource"))
            .method(method(
                "can_instantiate",
                &[],
                VariantType::Bool,
                m_can_instantiate,
            ))
            .method(method(
                "get_source_code",
                &[],
                VariantType::String,
                m_get_source_code,
            ))
            .method(method(
                "set_source_code",
                &[("source", VariantType::String)],
                VariantType::Nil,
                m_set_source_code,
            ))
            .method(method(
                "has_source_code",
                &[],
                VariantType::Bool,
                m_has_source_code,
            ))
            .method(method_with_defaults(
                "reload",
                &[("keep_state", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Int,
                m_reload,
            ))
            .method(method(
                "get_instance_base_type",
                &[],
                VariantType::String,
                m_instance_base_type,
            )),
    )
    .unwrap();

    bodot_core::io::resource_loader::register_loader("gd", load_handler);
    register_class(
        ClassInfo::new("GDScript", Some("Script"))
            .constructor(|| Box::new(GdScriptState::default()))
            .property(property(
                "source_code",
                VariantType::String,
                get_source_code,
                set_source_code,
            ))
            .property(PropertyDef {
                info: PropertyInfo::new("path", VariantType::String),
                getter: Some(get_path),
                setter: Some(set_path),
                default: Some(Variant::String(GString::default())),
            }),
    )
    .unwrap();
}

/// Creates a `GDScript` resource from source text.
pub fn new_gdscript(source: &str, path: &str) -> Result<ObjectHandle> {
    init_gdscript_classes();
    let handle = class_db()
        .instantiate("GDScript")
        .ok_or(Error::InvalidData)?;
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = object.state_mut::<GdScriptState>() {
            state.source = source.to_string();
            state.path = path.to_string();
        }
    }
    Ok(handle)
}

/// `ResourceLoader` handler for `.gd` files.
fn load_handler(path: &str) -> Result<ObjectHandle> {
    let source =
        bodot_core::io::fs::FileAccess::get_file_as_string(path).ok_or(Error::FileCantOpen)?;
    new_gdscript(&source, path)
}

/// Loads a `.gd` file into a `GDScript` resource.
pub fn load_gdscript(path: &Path) -> Result<ObjectHandle> {
    let path = path.display().to_string();
    load_handler(&path)
}

/// The `GDScript` state of a resource handle, if it is a `GDScript`.
pub fn gdscript_state(handle: &ObjectHandle) -> Option<GdScriptState> {
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    object.state::<GdScriptState>().cloned()
}

/// Whether `handle` is a `GDScript` resource.
pub fn is_gdscript(handle: &ObjectHandle) -> bool {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<GdScriptState>()
        .is_some()
}

fn m_can_instantiate(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let Some(state) = object.state::<GdScriptState>() else {
        return Ok(Variant::Bool(false));
    };
    let (_, errors) = parse(&state.source);
    Ok(Variant::Bool(errors.is_empty()))
}

fn m_get_source_code(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(get_source_code(object))
}

fn m_set_source_code(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    match args.first() {
        Some(Variant::String(source)) => {
            set_source_code(object, Variant::String(source.clone()));
            Ok(Variant::Nil)
        }
        _ => Err("set_source_code() expects a String.".to_string()),
    }
}

fn m_has_source_code(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let has = object
        .state::<GdScriptState>()
        .map(|state| !state.source.is_empty())
        .unwrap_or(false);
    Ok(Variant::Bool(has))
}

fn m_reload(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(state) = object.state::<GdScriptState>() else {
        return Ok(Variant::Int(0));
    };
    let (_, errors) = parse(&state.source);
    Ok(Variant::Int(i64::from(!errors.is_empty())))
}

fn m_instance_base_type(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(get_instance_base_type(object))
}

fn get_source_code(object: &Object) -> Variant {
    let source = object
        .state::<GdScriptState>()
        .map(|state| state.source.clone())
        .unwrap_or_default();
    Variant::String(GString::from_utf8(&source))
}

fn set_source_code(object: &mut Object, value: Variant) {
    let Variant::String(source) = value else {
        return;
    };
    if let Some(state) = object.state_mut::<GdScriptState>() {
        state.source = source.to_string();
    }
}

fn get_path(object: &Object) -> Variant {
    let path = object
        .state::<GdScriptState>()
        .map(|state| state.path.clone())
        .unwrap_or_default();
    Variant::String(GString::from_utf8(&path))
}

fn set_path(object: &mut Object, value: Variant) {
    let Variant::String(path) = value else {
        return;
    };
    if let Some(state) = object.state_mut::<GdScriptState>() {
        state.path = path.to_string();
    }
}

fn get_instance_base_type(object: &Object) -> Variant {
    let base = object
        .state::<GdScriptState>()
        .map(|state| instance_base_type(&state.source))
        .unwrap_or_else(|| "RefCounted".to_string());
    Variant::String(GString::from_utf8(&base))
}

/// The native base class named by a script's `extends` header.
fn instance_base_type(source: &str) -> String {
    let (script, errors) = parse(source);
    if !errors.is_empty() {
        return "RefCounted".to_string();
    }
    match script.class.extends_chain.first() {
        Some(base) if !base.starts_with("res://") && !base.ends_with(".gd") => base.clone(),
        _ => "RefCounted".to_string(),
    }
}

#[cfg(test)]
#[path = "script_resource_tests.rs"]
mod tests;
