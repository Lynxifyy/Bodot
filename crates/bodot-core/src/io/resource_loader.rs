//! `ResourceLoader` / `ResourceSaver` and the `.tres` / `.res` pipelines,
//! mirroring `core/io/resource_loader.cpp` and `resource_format_text.cpp`.
//!
//! `.tscn` / `.scn` scenes are handled by `bodot-scene` (`PackedScene`);
//! until that crate lands, [`ResourceLoader::load`] reports
//! `ERR_UNAVAILABLE` for them instead of pretending to load a scene.

use crate::error::{Error, Result};
use crate::io::resource_binary::{BinaryResource, ExternalResource, InternalResource, RawValue};
use crate::io::fs::FileAccess;
use crate::io::text_resource::{ExtResource, Header, SubResource, TextDocument};
use crate::io::variant_text::TextValue;
use crate::object::{class_db, ClassInfo, Object, ObjectHandle, PropertyDef};
use crate::string::GString;
use crate::string_name::StringName;
use crate::variant::{Array, Dictionary, Variant, VariantType};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, RwLock};

fn init_flag() -> &'static OnceLock<()> {
    static INIT: OnceLock<()> = OnceLock::new();
    &INIT
}

/// Registers `Object`, `RefCounted` and `Resource`, the classes the IO layer
/// relies on. Idempotent and safe to call from any thread.
pub fn init_resource_classes() {
    init_flag().get_or_init(|| {
        if !class_db().class_exists("Object") {
            class_db()
                .register(ClassInfo::new("Object", None).constructor(|| Box::new(())))
                .ok();
        }
        if !class_db().class_exists("RefCounted") {
            class_db()
                .register(
                    ClassInfo::new("RefCounted", Some("Object"))
                        .constructor(|| Box::new(()))
                        .refcounted(true),
                )
                .ok();
        }
        if !class_db().class_exists("Resource") {
            class_db()
                .register(
                    ClassInfo::new("Resource", Some("RefCounted"))
                        .constructor(|| Box::new(()))
                        .property(PropertyDef {
                            info: crate::object::PropertyInfo::new(
                                "resource_path",
                                VariantType::String,
                            ),
                            getter: Some(resource_get_path),
                            setter: Some(resource_set_path),
                            default: None,
                        })
                        .property(PropertyDef {
                            info: crate::object::PropertyInfo::new(
                                "resource_name",
                                VariantType::String,
                            ),
                            getter: Some(resource_get_name),
                            setter: Some(resource_set_name),
                            default: None,
                        })
                        .property(PropertyDef {
                            info: crate::object::PropertyInfo::new(
                                "resource_scene_unique_id",
                                VariantType::String,
                            ),
                            getter: Some(resource_get_unique_id),
                            setter: Some(resource_set_unique_id),
                            default: None,
                        })
                        .property(PropertyDef {
                            info: crate::object::PropertyInfo::new(
                                "resource_local_to_scene",
                                VariantType::Bool,
                            ),
                            getter: Some(resource_get_local_to_scene),
                            setter: Some(resource_set_local_to_scene),
                            default: None,
                        }),
                )
                .ok();
        }
    });
}

fn resource_get_path(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(object.get_path()))
}
fn resource_set_path(object: &mut Object, value: Variant) {
    object.set_path(&value.as_string().to_string());
}
fn resource_get_name(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(&object.resource().resource_name))
}
fn resource_set_name(object: &mut Object, value: Variant) {
    object.resource_mut().resource_name = value.as_string().to_string();
}
fn resource_get_unique_id(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(&object.resource().scene_unique_id))
}
fn resource_set_unique_id(object: &mut Object, value: Variant) {
    object.resource_mut().scene_unique_id = value.as_string().to_string();
}
fn resource_get_local_to_scene(object: &Object) -> Variant {
    Variant::Bool(object.resource().local_to_scene)
}
fn resource_set_local_to_scene(object: &mut Object, value: Variant) {
    object.resource_mut().local_to_scene = value.as_bool();
}

fn cache() -> &'static RwLock<HashMap<String, ObjectHandle>> {
    static CACHE: OnceLock<RwLock<HashMap<String, ObjectHandle>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

/// A format loader registered by a higher layer (for example `.tscn` by
/// `bodot-scene`). The loader returns the resource object; `ResourceLoader`
/// handles caching and path assignment.
pub type LoadHandler = fn(&str) -> Result<ObjectHandle>;
/// A format saver registered by a higher layer.
pub type SaveHandler = fn(&ObjectHandle, &str) -> Result<()>;

fn loaders() -> &'static RwLock<HashMap<String, LoadHandler>> {
    static LOADERS: OnceLock<RwLock<HashMap<String, LoadHandler>>> = OnceLock::new();
    LOADERS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn savers() -> &'static RwLock<HashMap<String, SaveHandler>> {
    static SAVERS: OnceLock<RwLock<HashMap<String, SaveHandler>>> = OnceLock::new();
    SAVERS.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Registers a loader for an extension (lowercase, without the dot).
pub fn register_loader(ext: &str, handler: LoadHandler) {
    loaders()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(ext.to_ascii_lowercase(), handler);
}

/// Registers a saver for an extension (lowercase, without the dot).
pub fn register_saver(ext: &str, handler: SaveHandler) {
    savers()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(ext.to_ascii_lowercase(), handler);
}

pub struct ResourceLoader;

impl ResourceLoader {
    /// Loads a resource, reusing the cached instance for repeated paths.
    pub fn load(path: &str) -> Result<ObjectHandle> {
        init_resource_classes();
        if let Some(cached) = cache()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
            .cloned()
        {
            return Ok(cached);
        }
        let ext = extension(path);
        let registered = loaders()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&ext)
            .copied();
        let handle = match registered {
            Some(handler) => handler(path)?,
            None => match ext.as_str() {
                "tres" => load_text(path)?,
                "res" => load_binary(path)?,
                _ => return Err(Error::FileUnrecognized),
            },
        };
        if let Ok(mut object) = handle.lock() {
            if object.get_path().is_empty() {
                object.set_path(path);
            }
        }
        cache()
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(path.to_string(), handle.clone());
        Ok(handle)
    }

    /// `ResourceLoader.exists`: the file is present and the format is known.
    pub fn exists(path: &str) -> bool {
        if !FileAccess::file_exists(path) {
            return false;
        }
        let ext = extension(path);
        matches!(ext.as_str(), "tres" | "res")
            || loaders()
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .contains_key(&ext)
    }

    /// Loads a text resource from a string (tests and editor previews).
    pub fn load_text_string(text: &str) -> Result<ObjectHandle> {
        init_resource_classes();
        let doc = TextDocument::parse(text)?;
        text_document_to_object(&doc, None)
    }

    pub fn has_cached(path: &str) -> bool {
        cache()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(path)
    }

    pub fn clear_cache() {
        cache()
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
}

pub struct ResourceSaver;

impl ResourceSaver {
    /// Saves a resource; the extension selects the format.
    pub fn save(object: &ObjectHandle, path: &str) -> Result<()> {
        init_resource_classes();
        let ext = extension(path);
        let registered = savers()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&ext)
            .copied();
        if let Some(handler) = registered {
            return handler(object, path);
        }
        match ext.as_str() {
            "tres" => {
                let doc = object_to_text_document(object, path)?;
                doc.save(path)
            }
            "res" => {
                let doc = BinaryResource::from_object(object)?;
                let bytes = doc.serialize()?;
                FileAccess::write_file(path, &bytes)
            }
            _ => Err(Error::FileUnrecognized),
        }
    }
}

fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

fn load_binary(path: &str) -> Result<ObjectHandle> {
    let bytes = FileAccess::get_file_as_bytes(path).ok_or(Error::FileNotFound)?;
    let doc = BinaryResource::parse(&bytes)?;
    doc.to_object()
}

fn load_text(path: &str) -> Result<ObjectHandle> {
    let text = FileAccess::get_file_as_string(path).ok_or(Error::FileNotFound)?;
    let doc = TextDocument::parse(&text)?;
    text_document_to_object(&doc, Some(path))
}

/// Converts a parsed `.tres` document into live objects.
fn text_document_to_object(doc: &TextDocument, path: Option<&str>) -> Result<ObjectHandle> {
    if doc.header.tag != "gd_resource" {
        return Err(Error::Unavailable);
    }
    let type_name = doc
        .header
        .resource_type
        .clone()
        .ok_or(Error::InvalidData)?;
    if !class_db().can_instantiate(&type_name) {
        return Err(Error::InvalidData);
    }

    let mut subs: HashMap<String, ObjectHandle> = HashMap::new();
    for sub in &doc.sub_resources {
        if !class_db().can_instantiate(&sub.type_name) {
            return Err(Error::InvalidData);
        }
        let handle = class_db()
            .instantiate(&sub.type_name)
            .ok_or(Error::InvalidData)?;
        {
            let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
            object.resource_mut().scene_unique_id = sub.id.clone();
        }
        subs.insert(sub.id.clone(), handle);
    }

    let mut ext: HashMap<String, ObjectHandle> = HashMap::new();
    for resource in &doc.ext_resources {
        let loaded = ResourceLoader::load(&resource.path)?;
        ext.insert(resource.id.clone(), loaded);
    }

    for sub in &doc.sub_resources {
        let handle = subs.get(&sub.id).ok_or(Error::Bug)?.clone();
        let props = resolve_text_properties(&sub.properties, &subs, &ext)?;
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        for (name, value) in props {
            object.set(&name, value);
        }
    }

    let handle = class_db()
        .instantiate(&type_name)
        .ok_or(Error::InvalidData)?;
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        for (name, value) in resolve_text_properties(&doc.resource_properties, &subs, &ext)? {
            object.set(&name, value);
        }
        if let Some(path) = path {
            object.set_path(path);
        }
        if let Some(uid) = &doc.header.uid {
            let _ = uid;
        }
    }
    Ok(handle)
}

fn resolve_text_properties(
    props: &[(String, TextValue)],
    subs: &HashMap<String, ObjectHandle>,
    ext: &HashMap<String, ObjectHandle>,
) -> Result<Vec<(String, Variant)>> {
    props
        .iter()
        .map(|(name, value)| {
            let resolved = match value {
                TextValue::Variant(v) => v.clone(),
                TextValue::SubResource(id) => {
                    let handle = subs.get(id).ok_or(Error::InvalidData)?;
                    Variant::Object(
                        handle
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .get_instance_id()
                            .get_id(),
                    )
                }
                TextValue::ExtResource(id) => {
                    let handle = ext.get(id).ok_or(Error::InvalidData)?;
                    Variant::Object(
                        handle
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .get_instance_id()
                            .get_id(),
                    )
                }
                TextValue::Resource(path) => {
                    let handle = ResourceLoader::load(path)?;
                    let id = handle
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get_instance_id()
                        .get_id();
                    Variant::Object(id)
                }
            };
            Ok((name.clone(), resolved))
        })
        .collect()
}

/// Builds a `.tres` document from a live object graph.
fn object_to_text_document(object: &ObjectHandle, path: &str) -> Result<TextDocument> {
    let (main_id, main_class, main_props) = {
        let obj = object.lock().unwrap_or_else(|e| e.into_inner());
        let props: Vec<(String, Variant)> = obj
            .get_property_list()
            .into_iter()
            .filter(|p| p.usage.has(crate::object::PropertyUsage::STORAGE))
            .map(|p| (p.name.to_string(), obj.get(p.name.as_str())))
            .collect();
        (obj.get_instance_id().get_id(), obj.get_class().to_string(), props)
    };
    let mut internals: Vec<ObjectHandle> = vec![object.clone()];
    let mut externals: Vec<ExternalResource> = Vec::new();
    let mut ids: HashMap<u64, String> = HashMap::new();
    ids.insert(main_id, "main".to_string());

    let mut queue = vec![main_id];
    while let Some(id) = queue.pop() {
        let Some(handle) = crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(id))
        else {
            continue;
        };
        let values: Vec<Variant> = {
            let obj = handle.lock().unwrap_or_else(|e| e.into_inner());
            obj.get_property_list()
                .into_iter()
                .filter(|p| p.usage.has(crate::object::PropertyUsage::STORAGE))
                .map(|p| obj.get(p.name.as_str()))
                .collect()
        };
        let mut refs = Vec::new();
        for value in &values {
            collect_refs(value, &mut refs);
        }
        for child_id in refs {
            if ids.contains_key(&child_id) {
                continue;
            }
            let Some(child) =
                crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(child_id))
            else {
                continue;
            };
            let (is_resource, built_in, class, child_path) = {
                let child_obj = child.lock().unwrap_or_else(|e| e.into_inner());
                (
                    child_obj.is_resource(),
                    child_obj.is_built_in(),
                    child_obj.get_class().to_string(),
                    child_obj.get_path().to_string(),
                )
            };
            if !is_resource {
                continue;
            }
            if built_in {
                let id = format!("1_{}", internals.len());
                ids.insert(child_id, id);
                internals.push(child.clone());
                queue.push(child_id);
            } else {
                let index = externals.len();
                ids.insert(child_id, format!("2_{index}"));
                externals.push(ExternalResource {
                    type_name: class,
                    path: child_path,
                    uid: 0,
                });
            }
        }
    }

    let mut doc = TextDocument {
        header: Header {
            tag: "gd_resource".to_string(),
            load_steps: (internals.len() + externals.len()) as i64,
            format: 3,
            uid: None,
            resource_type: Some(main_class),
            extra: Vec::new(),
        },
        ..Default::default()
    };
    for (i, ext) in externals.iter().enumerate() {
        doc.ext_resources.push(ExtResource {
            type_name: ext.type_name.clone(),
            path: ext.path.clone(),
            uid: None,
            id: format!("2_{i}"),
        });
    }
    for handle in internals.iter().skip(1) {
        let (unique_id, class, props) = {
            let obj = handle.lock().unwrap_or_else(|e| e.into_inner());
            let props: Vec<(String, Variant)> = obj
                .get_property_list()
                .into_iter()
                .filter(|p| p.usage.has(crate::object::PropertyUsage::STORAGE))
                .map(|p| (p.name.to_string(), obj.get(p.name.as_str())))
                .collect();
            (
                obj.resource().scene_unique_id.clone(),
                obj.get_class().to_string(),
                props,
            )
        };
        let id = if unique_id.is_empty() {
            format!("1_{}", doc.sub_resources.len())
        } else {
            unique_id
        };
        let mut sub = SubResource {
            type_name: class,
            id,
            properties: Vec::new(),
        };
        for (name, value) in props {
            if name == "script" {
                continue;
            }
            sub.properties.push((name, variant_to_text(&value, &ids)?));
        }
        doc.sub_resources.push(sub);
    }
    for (name, value) in main_props {
        if name == "script" {
            continue;
        }
        doc.resource_properties
            .push((name, variant_to_text(&value, &ids)?));
    }
    let _ = path;
    Ok(doc)
}

fn collect_refs(value: &Variant, out: &mut Vec<u64>) {
    match value {
        Variant::Object(id) if *id != 0 => out.push(*id),
        Variant::Array(a) => {
            for v in a.to_vec() {
                collect_refs(&v, out);
            }
        }
        Variant::Dictionary(d) => {
            for (k, v) in d.entries() {
                collect_refs(&k, out);
                collect_refs(&v, out);
            }
        }
        _ => {}
    }
}

fn variant_to_text(value: &Variant, ids: &HashMap<u64, String>) -> Result<TextValue> {
    Ok(match value {
        Variant::Object(id) => {
            if *id == 0 {
                TextValue::Variant(Variant::Nil)
            } else {
                match ids.get(id) {
                    Some(id) if id == "main" => TextValue::Variant(Variant::Nil),
                    Some(id) if id.starts_with("1_") => TextValue::SubResource(id.clone()),
                    Some(id) => TextValue::ExtResource(id.clone()),
                    None => TextValue::Variant(Variant::Nil),
                }
            }
        }
        Variant::Array(a) => {
            // The text parser cannot represent object references inside
            // arrays, so refuse rather than silently dropping them.
            for v in a.to_vec() {
                if matches!(v, Variant::Object(id) if id != 0) {
                    return Err(Error::Unavailable);
                }
            }
            TextValue::Variant(value.clone())
        }
        Variant::Dictionary(d) => {
            for (k, v) in d.entries() {
                if matches!(k, Variant::Object(id) if id != 0)
                    || matches!(v, Variant::Object(id) if id != 0)
                {
                    return Err(Error::Unavailable);
                }
            }
            TextValue::Variant(value.clone())
        }
        other => TextValue::Variant(other.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::{method, property, register_class, PropertyDef, PropertyInfo};

    #[derive(Default)]
    struct TestResState {
        amount: i64,
        label: String,
    }

    fn get_amount(o: &Object) -> Variant {
        Variant::Int(o.state::<TestResState>().map(|s| s.amount).unwrap_or(0))
    }
    fn set_amount(o: &mut Object, v: Variant) {
        if let Some(s) = o.state_mut::<TestResState>() {
            s.amount = v.as_int();
        }
    }
    fn get_label(o: &Object) -> Variant {
        Variant::String(GString::from_utf8(
            &o.state::<TestResState>().map(|s| s.label.clone()).unwrap_or_default(),
        ))
    }
    fn set_label(o: &mut Object, v: Variant) {
        if let Some(s) = o.state_mut::<TestResState>() {
            s.label = v.as_string().to_string();
        }
    }
    fn get_child(o: &Object) -> Variant {
        o.get_meta("child")
    }
    fn set_child(o: &mut Object, v: Variant) {
        o.set_meta("child", v);
    }

    fn register_test_resource() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            init_resource_classes();
            register_class(
                ClassInfo::new("TestResource", Some("Resource"))
                    .constructor(|| Box::new(TestResState::default()))
                    .property(property(
                        "amount",
                        VariantType::Int,
                        get_amount,
                        set_amount,
                    ))
                    .property(property(
                        "label",
                        VariantType::String,
                        get_label,
                        set_label,
                    ))
                    .property(PropertyDef {
                        info: PropertyInfo::new("child", VariantType::Object),
                        getter: Some(get_child),
                        setter: Some(set_child),
                        default: None,
                    })
                    .method(method("describe", &[], VariantType::String, |o, _| {
                        Ok(Variant::String(GString::from_utf8(&format!(
                            "{}:{}",
                            get_label(o).as_string(),
                            get_amount(o).as_int()
                        ))))
                    })),
            )
            .unwrap();
        });
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bodot-res-{tag}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_resource(amount: i64, label: &str) -> ObjectHandle {
        let handle = class_db().instantiate("TestResource").unwrap();
        {
            let mut object = handle.lock().unwrap();
            object.set("amount", Variant::Int(amount));
            object.set("label", Variant::String(GString::from_utf8(label)));
        }
        handle
    }

    #[test]
    fn resource_classes_register_once() {
        register_test_resource();
        assert!(class_db().class_exists("Resource"));
        assert!(class_db().is_refcounted("TestResource"));
        assert!(class_db().is_parent_class("TestResource", "Resource"));
        let handle = make_resource(3, "x");
        assert!(handle.lock().unwrap().is_resource());
    }

    #[test]
    fn text_roundtrip_through_disk() {
        register_test_resource();
        let _guard = crate::io::test_serial();
        let dir = temp_dir("text");
        crate::io::fs::set_project_dir(&dir);
        let handle = make_resource(42, "hello");
        {
            let mut object = handle.lock().unwrap();
            object.set_path("res://thing.tres");
        }
        ResourceSaver::save(&handle, "res://thing.tres").unwrap();
        let text = FileAccess::get_file_as_string("res://thing.tres").unwrap();
        assert!(text.contains("[gd_resource type=\"TestResource\""));
        assert!(text.contains("amount = 42"));

        ResourceLoader::clear_cache();
        let loaded = ResourceLoader::load("res://thing.tres").unwrap();
        let mut object = loaded.lock().unwrap();
        assert_eq!(object.get("amount"), Variant::Int(42));
        assert_eq!(
            object.get("label"),
            Variant::String(GString::from_utf8("hello"))
        );
        assert_eq!(object.get_path(), "res://thing.tres");
        assert_eq!(
            object.call("describe", &[]).unwrap(),
            Variant::String(GString::from_utf8("hello:42"))
        );
    }

    #[test]
    fn binary_roundtrip_through_disk() {
        register_test_resource();
        let _guard = crate::io::test_serial();
        let dir = temp_dir("binary");
        crate::io::fs::set_project_dir(&dir);
        let handle = make_resource(7, "binary");
        {
            let mut object = handle.lock().unwrap();
            object.set_path("res://thing.res");
        }
        ResourceSaver::save(&handle, "res://thing.res").unwrap();
        let bytes = FileAccess::get_file_as_bytes("res://thing.res").unwrap();
        assert_eq!(&bytes[0..4], b"RSRC");
        assert_eq!(&bytes[bytes.len() - 4..], b"RSRC");

        ResourceLoader::clear_cache();
        let loaded = ResourceLoader::load("res://thing.res").unwrap();
        let object = loaded.lock().unwrap();
        assert_eq!(object.get("amount"), Variant::Int(7));
        assert_eq!(
            object.get("label"),
            Variant::String(GString::from_utf8("binary"))
        );
    }

    #[test]
    fn binary_document_roundtrips_raw_values() {
        register_test_resource();
        let mut doc = BinaryResource {
            type_name: "TestResource".to_string(),
            uid: 0,
            script_class: None,
            properties: vec![
                ("amount".to_string(), RawValue::Variant(Variant::Int(9))),
                (
                    "label".to_string(),
                    RawValue::Variant(Variant::String(GString::from_utf8("raw"))),
                ),
            ],
            external: Vec::new(),
            internal: Vec::new(),
        };
        doc.internal.push(InternalResource {
            path: "local://sub".to_string(),
            type_name: "TestResource".to_string(),
            properties: vec![(
                "amount".to_string(),
                RawValue::Variant(Variant::Int(1)),
            )],
        });
        doc.properties.push((
            "child".to_string(),
            RawValue::InternalRef(1),
        ));
        let bytes = doc.serialize().unwrap();
        let parsed = BinaryResource::parse(&bytes).unwrap();
        assert_eq!(parsed.type_name, "TestResource");
        assert_eq!(parsed.internal.len(), 1);
        assert_eq!(parsed.properties.len(), 3);
        let object = parsed.to_object().unwrap();
        let obj = object.lock().unwrap();
        assert_eq!(obj.get("amount"), Variant::Int(9));
        let child = obj.get_meta("child");
        match child {
            Variant::Object(id) => {
                let child = crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(id)).unwrap();
                assert_eq!(child.lock().unwrap().get("amount"), Variant::Int(1));
            }
            other => panic!("expected child object, got {other:?}"),
        }
    }

    #[test]
    fn external_reference_roundtrip() {
        register_test_resource();
        let _guard = crate::io::test_serial();
        let dir = temp_dir("external");
        crate::io::fs::set_project_dir(&dir);

        let sub = make_resource(5, "sub");
        {
            let mut object = sub.lock().unwrap();
            object.set_path("res://sub.tres");
        }
        ResourceSaver::save(&sub, "res://sub.tres").unwrap();

        let main = make_resource(6, "main");
        {
            let mut object = main.lock().unwrap();
            object.set_path("res://main.tres");
            object.set(
                "child",
                Variant::Object(sub.lock().unwrap().get_instance_id().get_id()),
            );
        }
        ResourceSaver::save(&main, "res://main.tres").unwrap();
        let text = FileAccess::get_file_as_string("res://main.tres").unwrap();
        assert!(text.contains("ExtResource"));

        ResourceLoader::clear_cache();
        let loaded = ResourceLoader::load("res://main.tres").unwrap();
        let object = loaded.lock().unwrap();
        let child = object.get_meta("child");
        let Variant::Object(child_id) = child else {
            panic!("expected child object");
        };
        let child = crate::object::ObjectDb::get(crate::object::ObjectId::from_raw(child_id)).unwrap();
        assert_eq!(
            child.lock().unwrap().get("label"),
            Variant::String(GString::from_utf8("sub"))
        );
    }

    #[test]
    fn unregistered_scene_format_is_unrecognized() {
        init_resource_classes();
        // `.tscn` support is registered by `bodot-scene`; without it the
        // extension must not be silently treated as a text resource.
        assert!(matches!(
            ResourceLoader::load("res://x.tscn"),
            Err(Error::FileUnrecognized)
        ));
    }

    #[test]
    fn cache_reuses_instances() {
        register_test_resource();
        let _guard = crate::io::test_serial();
        let dir = temp_dir("cache");
        crate::io::fs::set_project_dir(&dir);
        let handle = make_resource(1, "cached");
        {
            let mut object = handle.lock().unwrap();
            object.set_path("res://cached.res");
        }
        ResourceSaver::save(&handle, "res://cached.res").unwrap();
        ResourceLoader::clear_cache();
        let a = ResourceLoader::load("res://cached.res").unwrap();
        let b = ResourceLoader::load("res://cached.res").unwrap();
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        assert!(ResourceLoader::has_cached("res://cached.res"));
        ResourceLoader::clear_cache();
        assert!(!ResourceLoader::has_cached("res://cached.res"));
        assert!(matches!(
            ResourceLoader::load("res://missing.res"),
            Err(Error::FileNotFound)
        ));
    }
}
