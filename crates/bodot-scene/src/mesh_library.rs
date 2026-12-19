//! `MeshLibrary` (`scene/resources/mesh_library.cpp`).
//!
//! A mesh library maps integer item ids to a mesh, its transform and shadow
//! casting mode, a set of collision shapes, an optional navigation mesh, a
//! preview texture and a category label. `GridMap` consumes it.

use bodot_core::math::Transform3D;
use bodot_core::object::{class_db, method, property, register_class, ClassInfo, Object};
use bodot_core::variant::{Array, PackedInt32Array, Variant, VariantType};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct LibraryItem {
    pub name: String,
    pub mesh: Option<u64>,
    pub mesh_transform: Transform3D,
    pub mesh_cast_shadow: i64,
    pub shapes: Array,
    pub navigation_mesh: Option<u64>,
    pub navigation_mesh_transform: Transform3D,
    pub navigation_layers: u32,
    pub preview: Option<u64>,
    pub category: String,
}

impl Default for LibraryItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            mesh: None,
            mesh_transform: Transform3D::IDENTITY,
            mesh_cast_shadow: 0,
            shapes: Array::new(),
            navigation_mesh: None,
            navigation_mesh_transform: Transform3D::IDENTITY,
            navigation_layers: 1,
            preview: None,
            category: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshLibraryState {
    pub items: BTreeMap<i64, LibraryItem>,
}

fn library(object: &Object) -> Option<&MeshLibraryState> {
    object.state::<MeshLibraryState>()
}

fn library_mut(object: &mut Object) -> Option<&mut MeshLibraryState> {
    object.state_mut::<MeshLibraryState>()
}

fn item(object: &Object, id: i64) -> Option<&LibraryItem> {
    library(object).and_then(|state| state.items.get(&id))
}

fn item_mut(object: &mut Object, id: i64) -> Option<&mut LibraryItem> {
    library_mut(object).and_then(|state| state.items.get_mut(&id))
}

fn arg_id(args: &[Variant]) -> i64 {
    args.first().map(|value| value.as_int()).unwrap_or(0)
}

fn arg_object(args: &[Variant], index: usize) -> Option<u64> {
    match args.get(index) {
        Some(Variant::Object(id)) => Some(*id),
        _ => None,
    }
}

fn arg_transform(args: &[Variant], index: usize) -> Transform3D {
    match args.get(index) {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => Transform3D::IDENTITY,
    }
}

fn arg_string(args: &[Variant], index: usize) -> String {
    match args.get(index) {
        Some(Variant::String(name)) => name.to_string(),
        _ => String::new(),
    }
}

fn gstring(value: &str) -> Variant {
    Variant::String(bodot_core::string::GString::from_utf8(value))
}

fn m_create_item(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = arg_id(args);
    if id < 0 {
        return Ok(Variant::Nil);
    }
    if let Some(state) = library_mut(object) {
        state.items.entry(id).or_default();
    }
    Ok(Variant::Nil)
}

fn m_remove_item(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = arg_id(args);
    if let Some(state) = library_mut(object) {
        state.items.remove(&id);
    }
    Ok(Variant::Nil)
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = library_mut(object) {
        state.items.clear();
    }
    Ok(Variant::Nil)
}

fn m_get_item_list(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut ids = PackedInt32Array::new();
    if let Some(state) = library(object) {
        for id in state.items.keys() {
            ids.push_back(*id as i32);
        }
    }
    Ok(Variant::PackedInt32Array(ids))
}

fn m_get_item_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        library(object).map(|state| state.items.len()).unwrap_or(0) as i64,
    ))
}

fn m_get_last_unused_item_id(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let next = library(object)
        .and_then(|state| state.items.keys().next_back().copied())
        .map(|last| last + 1)
        .unwrap_or(0);
    Ok(Variant::Int(next))
}

fn m_find_item_by_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_string(args, 0);
    let found = library(object)
        .and_then(|state| {
            state
                .items
                .iter()
                .find(|(_, item)| item.name == name)
                .map(|(id, _)| *id)
        })
        .unwrap_or(-1);
    Ok(Variant::Int(found))
}

fn m_get_item_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = item(object, arg_id(args))
        .map(|item| item.name.clone())
        .unwrap_or_default();
    Ok(gstring(&name))
}

fn m_set_item_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = arg_string(args, 1);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.name = name;
    }
    Ok(Variant::Nil)
}

fn m_get_item_category(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let category = item(object, arg_id(args))
        .map(|item| item.category.clone())
        .unwrap_or_default();
    Ok(gstring(&category))
}

fn m_set_item_category(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let category = arg_string(args, 1);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.category = category;
    }
    Ok(Variant::Nil)
}

fn object_value(value: Option<u64>) -> Variant {
    match value {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn m_get_item_mesh(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(object_value(item(object, arg_id(args)).and_then(|item| item.mesh)))
}

fn m_set_item_mesh(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mesh = arg_object(args, 1);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.mesh = mesh;
    }
    Ok(Variant::Nil)
}

fn m_get_item_mesh_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let transform = item(object, arg_id(args))
        .map(|item| item.mesh_transform)
        .unwrap_or(Transform3D::IDENTITY);
    Ok(Variant::Transform3D(transform))
}

fn m_set_item_mesh_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let transform = arg_transform(args, 1);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.mesh_transform = transform;
    }
    Ok(Variant::Nil)
}

fn m_get_item_mesh_cast_shadow(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        item(object, arg_id(args))
            .map(|item| item.mesh_cast_shadow)
            .unwrap_or(0),
    ))
}

fn m_set_item_mesh_cast_shadow(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mode = args.get(1).map(|value| value.as_int()).unwrap_or(0);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.mesh_cast_shadow = mode;
    }
    Ok(Variant::Nil)
}

fn m_get_item_shapes(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let shapes = item(object, arg_id(args))
        .map(|item| item.shapes.clone())
        .unwrap_or_default();
    Ok(Variant::Array(shapes))
}

fn m_set_item_shapes(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let shapes = match args.get(1) {
        Some(Variant::Array(shapes)) => shapes.clone(),
        _ => Array::new(),
    };
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.shapes = shapes;
    }
    Ok(Variant::Nil)
}

fn m_get_item_navigation_mesh(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(object_value(
        item(object, arg_id(args)).and_then(|item| item.navigation_mesh),
    ))
}

fn m_set_item_navigation_mesh(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mesh = arg_object(args, 1);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.navigation_mesh = mesh;
    }
    Ok(Variant::Nil)
}

fn m_get_item_navigation_mesh_transform(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let transform = item(object, arg_id(args))
        .map(|item| item.navigation_mesh_transform)
        .unwrap_or(Transform3D::IDENTITY);
    Ok(Variant::Transform3D(transform))
}

fn m_set_item_navigation_mesh_transform(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let transform = arg_transform(args, 1);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.navigation_mesh_transform = transform;
    }
    Ok(Variant::Nil)
}

fn m_get_item_navigation_layers(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        item(object, arg_id(args))
            .map(|item| item.navigation_layers as i64)
            .unwrap_or(1),
    ))
}

fn m_set_item_navigation_layers(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let layers = args.get(1).map(|value| value.as_int()).unwrap_or(1) as u32;
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.navigation_layers = layers;
    }
    Ok(Variant::Nil)
}

fn m_get_item_preview(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(object_value(item(object, arg_id(args)).and_then(|item| item.preview)))
}

fn m_set_item_preview(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let preview = arg_object(args, 1);
    if let Some(item) = item_mut(object, arg_id(args)) {
        item.preview = preview;
    }
    Ok(Variant::Nil)
}

fn resolved_name(template: &str) -> String {
    bodot_core::object::current_indexed_property().unwrap_or_else(|| template.to_string())
}

fn g_item_field(object: &Object, template: &str) -> Variant {
    let name = resolved_name(template);
    let Some(rest) = name.strip_prefix("item/") else {
        return Variant::Nil;
    };
    let Some((index, field)) = rest.split_once('/') else {
        return Variant::Nil;
    };
    let Ok(index) = index.parse::<i64>() else {
        return Variant::Nil;
    };
    let Some(item) = item(object, index) else {
        return Variant::Nil;
    };
    match field {
        "category" => gstring(&item.category),
        "mesh" => object_value(item.mesh),
        "mesh_cast_shadow" => Variant::Int(item.mesh_cast_shadow),
        "mesh_transform" => Variant::Transform3D(item.mesh_transform),
        "name" => gstring(&item.name),
        "navigation_layers" => Variant::Int(item.navigation_layers as i64),
        "navigation_mesh" => object_value(item.navigation_mesh),
        "navigation_mesh_transform" => Variant::Transform3D(item.navigation_mesh_transform),
        "preview" => object_value(item.preview),
        "shapes" => Variant::Array(item.shapes.clone()),
        _ => Variant::Nil,
    }
}

fn s_item_field(object: &mut Object, template: &str, value: Variant) {
    let name = resolved_name(template);
    let Some(rest) = name.strip_prefix("item/") else {
        return;
    };
    let Some((index, field)) = rest.split_once('/') else {
        return;
    };
    let Ok(index) = index.parse::<i64>() else {
        return;
    };
    let Some(item) = item_mut(object, index) else {
        return;
    };
    match (field, value) {
        ("category", Variant::String(text)) => item.category = text.to_string(),
        ("name", Variant::String(text)) => item.name = text.to_string(),
        ("mesh", value) => item.mesh = object_id(&value),
        ("preview", value) => item.preview = object_id(&value),
        ("navigation_mesh", value) => item.navigation_mesh = object_id(&value),
        ("mesh_cast_shadow", value) => item.mesh_cast_shadow = value.as_int(),
        ("navigation_layers", value) => item.navigation_layers = value.as_int() as u32,
        ("mesh_transform", Variant::Transform3D(transform)) => item.mesh_transform = transform,
        ("navigation_mesh_transform", Variant::Transform3D(transform)) => {
            item.navigation_mesh_transform = transform
        }
        ("shapes", Variant::Array(shapes)) => item.shapes = shapes,
        _ => {}
    }
}

fn object_id(value: &Variant) -> Option<u64> {
    match value {
        Variant::Object(id) => Some(*id),
        _ => None,
    }
}

/// Registers `MeshLibrary`.
pub fn init_mesh_library_class() {
    bodot_core::io::resource_loader::init_resource_classes();
    if class_db().class_exists("MeshLibrary") {
        return;
    }
    let info = ClassInfo::new("MeshLibrary", Some("Resource"))
        .constructor(|| Box::new(MeshLibraryState::default()))
        .method(method("create_item", &[("id", VariantType::Int)], VariantType::Nil, m_create_item))
        .method(method("remove_item", &[("id", VariantType::Int)], VariantType::Nil, m_remove_item))
        .method(method("clear", &[], VariantType::Nil, m_clear))
        .method(method("get_item_list", &[], VariantType::PackedInt32Array, m_get_item_list))
        .method(method("get_item_count", &[], VariantType::Int, m_get_item_count))
        .method(method(
            "get_last_unused_item_id",
            &[],
            VariantType::Int,
            m_get_last_unused_item_id,
        ))
        .method(method(
            "find_item_by_name",
            &[("name", VariantType::String)],
            VariantType::Int,
            m_find_item_by_name,
        ))
        .method(method(
            "get_item_name",
            &[("id", VariantType::Int)],
            VariantType::String,
            m_get_item_name,
        ))
        .method(method(
            "set_item_name",
            &[("id", VariantType::Int), ("name", VariantType::String)],
            VariantType::Nil,
            m_set_item_name,
        ))
        .method(method(
            "get_item_category",
            &[("id", VariantType::Int)],
            VariantType::String,
            m_get_item_category,
        ))
        .method(method(
            "set_item_category",
            &[("id", VariantType::Int), ("category", VariantType::String)],
            VariantType::Nil,
            m_set_item_category,
        ))
        .method(method(
            "get_item_mesh",
            &[("id", VariantType::Int)],
            VariantType::Object,
            m_get_item_mesh,
        ))
        .method(method(
            "set_item_mesh",
            &[("id", VariantType::Int), ("mesh", VariantType::Object)],
            VariantType::Nil,
            m_set_item_mesh,
        ))
        .method(method(
            "get_item_mesh_transform",
            &[("id", VariantType::Int)],
            VariantType::Transform3D,
            m_get_item_mesh_transform,
        ))
        .method(method(
            "set_item_mesh_transform",
            &[("id", VariantType::Int), ("transform", VariantType::Transform3D)],
            VariantType::Nil,
            m_set_item_mesh_transform,
        ))
        .method(method(
            "get_item_mesh_cast_shadow",
            &[("id", VariantType::Int)],
            VariantType::Int,
            m_get_item_mesh_cast_shadow,
        ))
        .method(method(
            "set_item_mesh_cast_shadow",
            &[("id", VariantType::Int), ("mode", VariantType::Int)],
            VariantType::Nil,
            m_set_item_mesh_cast_shadow,
        ))
        .method(method(
            "get_item_shapes",
            &[("id", VariantType::Int)],
            VariantType::Array,
            m_get_item_shapes,
        ))
        .method(method(
            "set_item_shapes",
            &[("id", VariantType::Int), ("shapes", VariantType::Array)],
            VariantType::Nil,
            m_set_item_shapes,
        ))
        .method(method(
            "get_item_navigation_mesh",
            &[("id", VariantType::Int)],
            VariantType::Object,
            m_get_item_navigation_mesh,
        ))
        .method(method(
            "set_item_navigation_mesh",
            &[("id", VariantType::Int), ("mesh", VariantType::Object)],
            VariantType::Nil,
            m_set_item_navigation_mesh,
        ))
        .method(method(
            "get_item_navigation_mesh_transform",
            &[("id", VariantType::Int)],
            VariantType::Transform3D,
            m_get_item_navigation_mesh_transform,
        ))
        .method(method(
            "set_item_navigation_mesh_transform",
            &[("id", VariantType::Int), ("transform", VariantType::Transform3D)],
            VariantType::Nil,
            m_set_item_navigation_mesh_transform,
        ))
        .method(method(
            "get_item_navigation_layers",
            &[("id", VariantType::Int)],
            VariantType::Int,
            m_get_item_navigation_layers,
        ))
        .method(method(
            "set_item_navigation_layers",
            &[("id", VariantType::Int), ("layers", VariantType::Int)],
            VariantType::Nil,
            m_set_item_navigation_layers,
        ))
        .method(method(
            "get_item_preview",
            &[("id", VariantType::Int)],
            VariantType::Object,
            m_get_item_preview,
        ))
        .method(method(
            "set_item_preview",
            &[("id", VariantType::Int), ("texture", VariantType::Object)],
            VariantType::Nil,
            m_set_item_preview,
        ));
    register_class(item_properties(info)).expect("MeshLibrary");
}

macro_rules! item_property {
    ($name:literal, $ty:ident) => {
        property(
            $name,
            VariantType::$ty,
            |object| g_item_field(object, $name),
            |object, value| s_item_field(object, $name, value),
        )
    };
}

fn item_properties(builder: ClassInfo) -> ClassInfo {
    builder
        .property(item_property!("item/{index}/category", String))
        .property(item_property!("item/{index}/mesh", Object))
        .property(item_property!("item/{index}/mesh_cast_shadow", Int))
        .property(item_property!("item/{index}/mesh_transform", Transform3D))
        .property(item_property!("item/{index}/name", String))
        .property(item_property!("item/{index}/navigation_layers", Int))
        .property(item_property!("item/{index}/navigation_mesh", Object))
        .property(item_property!("item/{index}/navigation_mesh_transform", Transform3D))
        .property(item_property!("item/{index}/preview", Object))
        .property(item_property!("item/{index}/shapes", Array))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::{Basis, Vector3};
    use bodot_core::variant::Dictionary;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_mesh_library_class();
        crate::mesh_3d::init_mesh_3d_classes();
        guard
    }

    #[test]
    fn items_are_created_and_listed() {
        let _guard = setup();
        let node = Object::new("MeshLibrary").unwrap();
        let mut object = node.lock().unwrap();
        object.call("create_item", &[Variant::Int(3)]).unwrap();
        object.call("create_item", &[Variant::Int(1)]).unwrap();
        assert_eq!(object.call("get_item_count", &[]).unwrap(), Variant::Int(2));
        let Variant::PackedInt32Array(ids) = object.call("get_item_list", &[]).unwrap() else {
            panic!("expected the item list");
        };
        assert_eq!(ids.as_slice(), &[1, 3]);
        assert_eq!(
            object.call("get_last_unused_item_id", &[]).unwrap(),
            Variant::Int(4)
        );
        object.call("remove_item", &[Variant::Int(1)]).unwrap();
        assert_eq!(object.call("get_item_count", &[]).unwrap(), Variant::Int(1));
        object.call("clear", &[]).unwrap();
        assert_eq!(object.call("get_item_count", &[]).unwrap(), Variant::Int(0));
        assert_eq!(
            object.call("get_last_unused_item_id", &[]).unwrap(),
            Variant::Int(0)
        );
    }

    #[test]
    fn item_fields_round_trip() {
        let _guard = setup();
        let mesh = Object::new("ArrayMesh").unwrap();
        let mesh_id = {
            let handle = mesh.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        let node = Object::new("MeshLibrary").unwrap();
        let mut object = node.lock().unwrap();
        object.call("create_item", &[Variant::Int(7)]).unwrap();
        object
            .call(
                "set_item_name",
                &[Variant::Int(7), Variant::String(bodot_core::string::GString::from_utf8("rock"))],
            )
            .unwrap();
        object
            .call(
                "set_item_category",
                &[Variant::Int(7), Variant::String(bodot_core::string::GString::from_utf8("terrain"))],
            )
            .unwrap();
        object
            .call("set_item_mesh", &[Variant::Int(7), Variant::Object(mesh_id)])
            .unwrap();
        object
            .call(
                "set_item_mesh_transform",
                &[
                    Variant::Int(7),
                    Variant::Transform3D(Transform3D::new(
                        Basis::IDENTITY,
                        Vector3::new(0.5, 0.0, 0.0),
                    )),
                ],
            )
            .unwrap();
        object
            .call(
                "set_item_navigation_layers",
                &[Variant::Int(7), Variant::Int(5)],
            )
            .unwrap();
        assert_eq!(
            object.call("get_item_name", &[Variant::Int(7)]).unwrap(),
            Variant::String(bodot_core::string::GString::from_utf8("rock"))
        );
        assert_eq!(
            object
                .call("find_item_by_name", &[Variant::String(bodot_core::string::GString::from_utf8("rock"))])
                .unwrap(),
            Variant::Int(7)
        );
        assert_eq!(
            object.call("get_item_mesh", &[Variant::Int(7)]).unwrap(),
            Variant::Object(mesh_id)
        );
        assert_eq!(
            object.call("get_item_navigation_layers", &[Variant::Int(7)]).unwrap(),
            Variant::Int(5)
        );
        let transform = match object
            .call("get_item_mesh_transform", &[Variant::Int(7)])
            .unwrap()
        {
            Variant::Transform3D(transform) => transform,
            other => panic!("expected a transform, got {other:?}"),
        };
        assert!((transform.origin.x - 0.5).abs() < 1e-6);
        assert_eq!(
            object.call("get_item_category", &[Variant::Int(7)]).unwrap(),
            gstring("terrain")
        );
        assert_eq!(object.get("item/7/category"), gstring("terrain"));
        object.set("item/7/name", gstring("stone"));
        assert_eq!(
            object.call("get_item_name", &[Variant::Int(7)]).unwrap(),
            gstring("stone")
        );
        assert_eq!(object.get("item/7/mesh"), Variant::Object(mesh_id));
    }

    #[test]
    fn item_defaults_and_shapes() {
        let _guard = setup();
        let node = Object::new("MeshLibrary").unwrap();
        let mut object = node.lock().unwrap();
        object.call("create_item", &[Variant::Int(0)]).unwrap();
        assert_eq!(
            object
                .call("get_item_navigation_layers", &[Variant::Int(0)])
                .unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            object.call("get_item_mesh", &[Variant::Int(0)]).unwrap(),
            Variant::Nil
        );
        assert_eq!(
            object
                .call("get_item_mesh_cast_shadow", &[Variant::Int(0)])
                .unwrap(),
            Variant::Int(0)
        );
        let shapes = Array::new();
        shapes.push_back(Variant::Dictionary(Dictionary::new()));
        object
            .call("set_item_shapes", &[Variant::Int(0), Variant::Array(shapes)])
            .unwrap();
        let Variant::Array(stored) = object.call("get_item_shapes", &[Variant::Int(0)]).unwrap()
        else {
            panic!("expected the shapes array");
        };
        assert_eq!(stored.size(), 1);
        assert_eq!(
            object.call("get_item_name", &[Variant::Int(99)]).unwrap(),
            gstring("")
        );
    }
}
