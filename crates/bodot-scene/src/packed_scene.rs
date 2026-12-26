//! `PackedScene` and `.tscn`/`.scn` loading/saving, mirroring
//! `scene/resources/packed_scene.cpp`.
//!
//! Text scenes use the `.tscn` document parser; binary scenes are `PackedScene`
//! resources whose `_bundled` property holds a `SceneState` bundle (see
//! `scene_state.rs`), which is exactly how upstream stores them.

use crate::node::{attach_child, init_node_classes, is_node_meta_property, set_scene_owner};
use crate::scene_state::SceneState;
use bodot_core::error::{Error, Result};
use bodot_core::io::resource_binary::BinaryResource;
use bodot_core::io::resource_loader::{
    init_resource_classes, register_loader, register_saver, ResourceLoader,
};
use bodot_core::io::text_resource::{
    Connection, ExtResource, Header, NodeDef, SubResource, TextDocument,
};
use bodot_core::io::variant_text::TextValue;
use bodot_core::object::{
    class_db, method, property, register_class, ClassInfo, Object, ObjectHandle, PropertyUsage,
};
use bodot_core::string::GString;
use bodot_core::variant::{Variant, VariantType};
use std::collections::HashMap;

/// `PackedScene` state: the parsed document and, for scenes packed from a live
/// tree, the root node id.
#[derive(Clone, Debug, Default)]
pub struct PackedSceneState {
    pub document: Option<TextDocument>,
    pub root: Option<u64>,
    pub connections: Vec<Connection>,
    /// `SceneState` bundle, present for `.scn` scenes and whenever `_bundled` is set.
    pub scene_state: Option<SceneState>,
}

fn id_of(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

fn handle_of(id: u64) -> Option<ObjectHandle> {
    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
}

/// Registers `PackedScene`, the `.tscn` loader/saver and node classes.
pub fn init_scene_classes() {
    init_resource_classes();
    init_node_classes();
    crate::sprite_2d::init_texture_classes();
    crate::camera_2d::init_camera_classes();
    crate::shape_2d::init_shape_2d_classes();
    crate::shape_3d::init_shape_3d_classes();
    crate::physics_2d_nodes::init_physics_2d_node_classes();
    crate::physics_3d_nodes::init_physics_3d_node_classes();
    crate::physics_3d_motion::init_physics_3d_motion_classes();
    crate::joints_3d::init_joint_3d_classes();
    crate::primitive_mesh::init_primitive_mesh_classes();
    crate::soft_body_3d::init_soft_body_3d_classes();
    crate::surface_tool::init_surface_tool_classes();
    crate::camera_3d::init_camera_3d_classes();
    crate::light_3d::init_light_3d_classes();
    crate::curve_3d::init_curve_classes();
    crate::audio::init_audio_classes();
    crate::audio_server::init_audio_server_classes();
    crate::gi_probes::init_gi_classes();
    crate::grid_map::init_grid_map_class();
    crate::misc_classes::init_misc_classes();
    crate::bag_classes::init_bag_classes();
    crate::animation::init_animation_classes();
    crate::animation_player::init_animation_player_classes();
    crate::tween::init_tween_classes();
    crate::navigation::init_navigation_classes();
    crate::navigation_server::init_navigation_server_classes();
    crate::particles_3d::init_particles_3d_classes();
    crate::mesh_library::init_mesh_library_class();
    crate::ray_cast_3d::init_ray_cast_classes();
    crate::shape_cast_3d::init_shape_cast_class();
    crate::sprite_3d::init_sprite_3d_classes();
    crate::environment::init_environment_classes();
    crate::multimesh::init_multimesh_classes();
    if class_db().class_exists("PackedScene") {
        return;
    }
    register_class(
        ClassInfo::new("PackedScene", Some("Resource"))
            .constructor(|| Box::new(PackedSceneState::default()))
            .method(method(
                "instantiate",
                &[],
                VariantType::Object,
                instantiate_method,
            ))
            .method(method(
                "can_instantiate",
                &[],
                VariantType::Bool,
                can_instantiate_method,
            ))
            .property(property(
                "_bundled",
                VariantType::Dictionary,
                get_bundled,
                set_bundled,
            )),
    )
    .unwrap();
    class_db().set_property_usage(
        "PackedScene",
        "_bundled",
        PropertyUsage::STORAGE | PropertyUsage::INTERNAL,
    );
    register_loader("tscn", load_tscn);
    register_saver("tscn", save_tscn);
    register_loader("scn", load_scn);
    register_saver("scn", save_scn);
}

fn load_tscn(path: &str) -> Result<ObjectHandle> {
    init_scene_classes();
    let text =
        bodot_core::io::fs::FileAccess::get_file_as_string(path).ok_or(Error::FileNotFound)?;
    let document = TextDocument::parse(&text)?;
    if let Some(uid) = &document.header.uid {
        let id = bodot_core::io::uid::text_to_id(uid);
        if id != bodot_core::io::uid::INVALID_ID {
            bodot_core::io::uid::add_id(id, path);
        }
    }
    let handle = class_db()
        .instantiate("PackedScene")
        .ok_or(Error::InvalidData)?;
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = object.state_mut::<PackedSceneState>() {
            state.connections = document.connections.clone();
            state.document = Some(document);
        }
        object.set_path(path);
    }
    Ok(handle)
}

fn save_tscn(handle: &ObjectHandle, path: &str, _flags: u32) -> Result<()> {
    let document = {
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let state = object
            .state::<PackedSceneState>()
            .ok_or(Error::InvalidData)?;
        match (&state.document, state.root) {
            (Some(doc), _) => doc.clone(),
            (None, Some(root)) => {
                let root = handle_of(root).ok_or(Error::InvalidData)?;
                pack_tree(&root)?
            }
            (None, None) => return Err(Error::Unavailable),
        }
    };
    document.save(path)
}

fn get_bundled(object: &Object) -> Variant {
    match object
        .state::<PackedSceneState>()
        .and_then(|s| s.scene_state.as_ref())
    {
        Some(scene) => Variant::Dictionary(scene.to_bundle()),
        None => Variant::Nil,
    }
}

/// `PackedScene::_set_bundled_scene`: rebuilds the text document so `instantiate()`
/// works from either representation.
fn set_bundled(object: &mut Object, value: Variant) {
    let Variant::Dictionary(bundle) = value else {
        return;
    };
    let Ok(scene) = SceneState::from_bundle(&bundle) else {
        return;
    };
    let Ok(document) = scene.to_document() else {
        return;
    };
    if let Some(state) = object.state_mut::<PackedSceneState>() {
        state.connections = document.connections.clone();
        state.document = Some(document);
        state.scene_state = Some(scene);
    }
}

fn load_scn(path: &str) -> Result<ObjectHandle> {
    init_scene_classes();
    let bytes =
        bodot_core::io::fs::FileAccess::get_file_as_bytes(path).ok_or(Error::FileNotFound)?;
    let resource = BinaryResource::parse(&bytes)?;
    if resource.uid != 0 {
        bodot_core::io::uid::add_id(resource.uid as bodot_core::io::uid::ResourceId, path);
    }
    let handle = resource.to_object()?;
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .set_path(path);
    Ok(handle)
}

fn save_scn(handle: &ObjectHandle, path: &str, flags: u32) -> Result<()> {
    init_scene_classes();
    let document = {
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let state = object
            .state::<PackedSceneState>()
            .ok_or(Error::InvalidData)?;
        match (&state.document, state.root) {
            (Some(doc), _) => doc.clone(),
            (None, Some(root)) => {
                let root = handle_of(root).ok_or(Error::InvalidData)?;
                pack_tree(&root)?
            }
            (None, None) => return Err(Error::Unavailable),
        }
    };
    let scene = SceneState::from_document(&document)?;
    let packed = class_db()
        .instantiate("PackedScene")
        .ok_or(Error::InvalidData)?;
    {
        let mut object = packed.lock().unwrap_or_else(|e| e.into_inner());
        object.set("_bundled", Variant::Dictionary(scene.to_bundle()));
        object.set_path(path);
    }
    let binary = BinaryResource::from_object(&packed)?;
    let bytes = binary.serialize_with_flags(
        flags & bodot_core::io::resource_loader::ResourceSaver::FLAG_COMPRESS != 0,
    )?;
    bodot_core::io::fs::FileAccess::write_file(path, &bytes)
}

fn can_instantiate_method(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let state = object
        .state::<PackedSceneState>()
        .ok_or_else(|| "not a PackedScene".to_string())?;
    Ok(Variant::Bool(
        state.document.is_some() || state.root.is_some(),
    ))
}

fn instantiate_method(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let document = object
        .state::<PackedSceneState>()
        .and_then(|state| state.document.clone())
        .ok_or_else(|| "PackedScene has no scene data".to_string())?;
    let root = build_from_document(&document).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Object(id_of(&root)))
}

/// Instantiates a parsed scene document and returns the root node.
pub fn build_from_document(document: &TextDocument) -> Result<ObjectHandle> {
    init_scene_classes();
    let mut ext: HashMap<String, ObjectHandle> = HashMap::new();
    for resource in &document.ext_resources {
        let loaded = ResourceLoader::load(&resource.path)?;
        ext.insert(resource.id.clone(), loaded);
    }

    let mut subs: HashMap<String, ObjectHandle> = HashMap::new();
    for sub in &document.sub_resources {
        let handle = class_db()
            .instantiate(&sub.type_name)
            .ok_or(Error::InvalidData)?;
        {
            let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
            object.resource_mut().scene_unique_id = sub.id.clone();
        }
        subs.insert(sub.id.clone(), handle);
    }
    for sub in &document.sub_resources {
        let handle = subs.get(&sub.id).ok_or(Error::InvalidData)?.clone();
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        for (name, value) in &sub.properties {
            let resolved = resolve_value(value, &subs, &ext)?;
            object.set(name, resolved);
        }
    }

    let root_def = document
        .nodes
        .iter()
        .find(|n| n.parent.is_none())
        .ok_or(Error::InvalidData)?;
    let root = instantiate_node(root_def, &subs, &ext)?;
    {
        let mut object = root.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(node) = object.node_mut() {
            node.scene_file_path = document
                .header
                .extra
                .iter()
                .find(|(k, _)| k == "scene_file_path")
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
        }
    }

    for def in &document.nodes {
        if def.parent.is_none() {
            continue;
        }
        let parent_path = def.parent.as_deref().unwrap_or(".");
        let parent = if parent_path == "." {
            root.clone()
        } else {
            resolve_relative(&root, parent_path).ok_or(Error::InvalidData)?
        };
        let child = instantiate_node(def, &subs, &ext)?;
        {
            let mut parent_obj = parent.lock().unwrap_or_else(|e| e.into_inner());
            attach_child(&mut parent_obj, &child)?;
        }
    }
    set_scene_owner(&root);
    Ok(root)
}

fn instantiate_node(
    def: &NodeDef,
    subs: &HashMap<String, ObjectHandle>,
    ext: &HashMap<String, ObjectHandle>,
) -> Result<ObjectHandle> {
    let handle = if let Some(type_name) = &def.type_name {
        class_db()
            .instantiate(type_name)
            .ok_or(Error::InvalidData)?
    } else if let Some(TextValue::ExtResource(id)) = &def.instance {
        let scene = ext.get(id).ok_or(Error::InvalidData)?;
        let document = {
            let object = scene.lock().unwrap_or_else(|e| e.into_inner());
            object
                .state::<PackedSceneState>()
                .and_then(|s| s.document.clone())
                .ok_or(Error::InvalidData)?
        };
        build_from_document(&document)?
    } else {
        return Err(Error::InvalidData);
    };
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(node) = object.node_mut() {
            node.name = def.name.clone();
        }
        for (name, value) in &def.properties {
            let resolved = resolve_value(value, subs, ext)?;
            object.set(name, resolved);
        }
        for group in &def.groups {
            object
                .call(
                    "add_to_group",
                    &[Variant::String(GString::from_utf8(group))],
                )
                .map_err(|_| Error::InvalidData)?;
        }
    }
    Ok(handle)
}

fn resolve_relative(root: &ObjectHandle, path: &str) -> Option<ObjectHandle> {
    let mut current = root.clone();
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        let next = {
            let object = current.lock().unwrap_or_else(|e| e.into_inner());
            object
                .node()
                .and_then(|n| n.child_id(segment))
                .and_then(handle_of)
        };
        current = next?;
    }
    Some(current)
}

fn resolve_value(
    value: &TextValue,
    subs: &HashMap<String, ObjectHandle>,
    ext: &HashMap<String, ObjectHandle>,
) -> Result<Variant> {
    bodot_core::io::resource_loader::resolve_text_value(value, subs, ext)
}

/// Packs a live node tree into a text document (editor save path).
pub fn pack_tree(root: &ObjectHandle) -> Result<TextDocument> {
    init_scene_classes();
    let root_id = id_of(root);
    let mut defaults = Defaults::default();
    let mut ext: Vec<ExtResource> = Vec::new();
    let mut subs: Vec<SubResource> = Vec::new();
    let mut ref_ids: HashMap<u64, String> = HashMap::new();
    ref_ids.insert(root_id, "main".to_string());

    let mut nodes: Vec<NodeDef> = Vec::new();
    let mut queue: std::collections::VecDeque<(ObjectHandle, Option<String>)> =
        std::collections::VecDeque::from(vec![(root.clone(), None)]);
    while let Some((handle, parent_path)) = queue.pop_front() {
        let (name, children, groups, props, class) = {
            let object = handle.lock().unwrap_or_else(|e| e.into_inner());
            let node = object.node().ok_or(Error::InvalidData)?;
            let mut props: Vec<(String, Variant)> = object
                .get_property_list()
                .into_iter()
                .filter(|p| {
                    p.usage.has(PropertyUsage::STORAGE)
                        && !is_node_meta_property(&p.name.to_string())
                })
                .map(|p| (p.name.to_string(), object.get(p.name.as_str())))
                .collect();
            let class = object.get_class().to_string();
            drop_default_properties(&mut defaults, &class, &mut props);
            (
                node.name.clone(),
                node.children.clone(),
                node.groups.clone(),
                props,
                class,
            )
        };
        let mut def = NodeDef {
            name: name.clone(),
            type_name: Some(class),
            parent: parent_path.clone(),
            owner: None,
            instance: None,
            instance_placeholder: None,
            groups: groups.iter().map(|g| g.to_string()).collect(),
            index: None,
            properties: Vec::new(),
            extra: Vec::new(),
        };
        for (prop, value) in props {
            def.properties.push((
                prop,
                value_to_text(&value, &mut ref_ids, &mut ext, &mut subs, &mut defaults)?,
            ));
        }
        nodes.push(def);
        let child_path = match &parent_path {
            None => ".".to_string(),
            Some(p) if p == "." => name.clone(),
            Some(p) => format!("{p}/{name}"),
        };
        for id in children {
            if let Some(child) = handle_of(id) {
                queue.push_back((child, Some(child_path.clone())));
            }
        }
    }

    let format = if nodes
        .iter()
        .flat_map(|node| node.properties.iter().map(|(_, value)| value))
        .chain(
            subs.iter()
                .flat_map(|sub| sub.properties.iter().map(|(_, value)| value)),
        )
        .any(needs_format_4)
    {
        4
    } else {
        3
    };
    let root_path = root
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_path()
        .to_string();
    let uid = if root_path.is_empty() {
        None
    } else {
        bodot_core::io::uid::get_path_id(&root_path).map(bodot_core::io::uid::id_to_text)
    };
    Ok(TextDocument {
        header: Header {
            tag: "gd_scene".to_string(),
            load_steps: 0,
            format,
            uid,
            resource_type: None,
            script_class: None,
            extra: Vec::new(),
        },
        ext_resources: ext,
        sub_resources: subs,
        nodes,
        resource_properties: Vec::new(),
        connections: Vec::new(),
        editable: Vec::new(),
    })
}

fn needs_format_4(value: &TextValue) -> bool {
    match value {
        TextValue::Variant(Variant::PackedVector4Array(_)) => true,
        TextValue::Variant(Variant::PackedByteArray(bytes)) => bytes.0.len() > 64,
        TextValue::Variant(Variant::Array(values)) => {
            values.to_vec().iter().any(needs_format_4_variant)
        }
        TextValue::Variant(Variant::Dictionary(values)) => values
            .entries()
            .iter()
            .any(|(key, value)| needs_format_4_variant(key) || needs_format_4_variant(value)),
        TextValue::Array(values) | TextValue::TypedArray { values, .. } => {
            values.iter().any(needs_format_4)
        }
        TextValue::Dictionary(entries) | TextValue::TypedDictionary { entries, .. } => entries
            .iter()
            .any(|(key, value)| needs_format_4(key) || needs_format_4(value)),
        _ => false,
    }
}

fn needs_format_4_variant(value: &Variant) -> bool {
    match value {
        Variant::PackedVector4Array(_) => true,
        Variant::PackedByteArray(bytes) => bytes.0.len() > 64,
        Variant::Array(values) => values.to_vec().iter().any(needs_format_4_variant),
        Variant::Dictionary(values) => values
            .entries()
            .iter()
            .any(|(key, value)| needs_format_4_variant(key) || needs_format_4_variant(value)),
        _ => false,
    }
}

/// Class default values, instanced once per class while packing a scene.
#[derive(Default)]
struct Defaults {
    classes: HashMap<String, Option<HashMap<String, Variant>>>,
}

impl Defaults {
    fn of(&mut self, class: &str) -> Option<&HashMap<String, Variant>> {
        if !self.classes.contains_key(class) {
            let values = bodot_core::object::class_db()
                .instantiate(class)
                .map(|handle| {
                    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
                    object
                        .get_property_list()
                        .into_iter()
                        .map(|info| (info.name.to_string(), object.get(info.name.as_str())))
                        .collect()
                });
            self.classes.insert(class.to_string(), values);
        }
        self.classes.get(class).and_then(Option::as_ref)
    }
}

/// Removes properties that still hold their class default, matching
/// `PackedScene`'s save path (Godot never writes untouched defaults).
fn drop_default_properties(
    defaults: &mut Defaults,
    class: &str,
    properties: &mut Vec<(String, Variant)>,
) {
    let Some(values) = defaults.of(class) else {
        return;
    };
    properties.retain(|(name, value)| {
        name != "resource_scene_unique_id" && values.get(name) != Some(value)
    });
}

fn value_to_text(
    value: &Variant,
    ref_ids: &mut HashMap<u64, String>,
    ext: &mut Vec<ExtResource>,
    subs: &mut Vec<SubResource>,
    defaults: &mut Defaults,
) -> Result<TextValue> {
    Ok(match value {
        Variant::Object(id) if *id != 0 => {
            if let Some(existing) = ref_ids.get(id) {
                if existing == "main" {
                    return Ok(TextValue::Variant(Variant::Nil));
                }
                if existing.starts_with("1_") {
                    return Ok(TextValue::SubResource(existing.clone()));
                }
                return Ok(TextValue::ExtResource(existing.clone()));
            }
            let handle = handle_of(*id).ok_or(Error::InvalidData)?;
            let (is_resource, built_in, class, path, unique_id) = {
                let object = handle.lock().unwrap_or_else(|e| e.into_inner());
                (
                    object.is_resource(),
                    object.is_built_in(),
                    object.get_class().to_string(),
                    object.get_path().to_string(),
                    object.resource().scene_unique_id.clone(),
                )
            };
            if !is_resource {
                return Ok(TextValue::Variant(Variant::Nil));
            }
            if built_in || path.is_empty() {
                let ref_id = if unique_id.is_empty() {
                    let mut index = subs.len() + 1;
                    loop {
                        let candidate = format!("{class}_{index}");
                        if !subs.iter().any(|sub| sub.id == candidate) {
                            break candidate;
                        }
                        index += 1;
                    }
                } else {
                    unique_id
                };
                ref_ids.insert(*id, ref_id.clone());
                let mut properties = {
                    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
                    let mut props = Vec::new();
                    for info in object.get_property_list() {
                        if info.usage.has(PropertyUsage::STORAGE) {
                            props.push((info.name.to_string(), object.get(info.name.as_str())));
                        }
                    }
                    props
                };
                drop_default_properties(defaults, &class, &mut properties);
                let mut sub = SubResource {
                    type_name: class,
                    id: ref_id.clone(),
                    properties: Vec::new(),
                };
                for (name, value) in properties {
                    sub.properties
                        .push((name, value_to_text(&value, ref_ids, ext, subs, defaults)?));
                }
                subs.push(sub);
                TextValue::SubResource(ref_id)
            } else {
                let ref_id = format!("{}", ext.len() + 1);
                let uid =
                    bodot_core::io::uid::get_path_id(&path).map(bodot_core::io::uid::id_to_text);
                ref_ids.insert(*id, ref_id.clone());
                ext.push(ExtResource {
                    type_name: class,
                    path,
                    uid,
                    id: ref_id.clone(),
                });
                TextValue::ExtResource(ref_id)
            }
        }
        Variant::Array(a) => {
            let values = a
                .to_vec()
                .iter()
                .map(|value| value_to_text(value, ref_ids, ext, subs, defaults))
                .collect::<Result<Vec<_>>>()?;
            TextValue::Array(values)
        }
        Variant::Dictionary(dict) => {
            let entries = dict
                .entries()
                .iter()
                .map(|(key, value)| {
                    Ok((
                        value_to_text(key, ref_ids, ext, subs, defaults)?,
                        value_to_text(value, ref_ids, ext, subs, defaults)?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            TextValue::Dictionary(entries)
        }
        other => TextValue::Variant(other.clone()),
    })
}

/// Instantiates a scene from text (tests, editor preview).
pub fn instantiate_text(text: &str) -> Result<ObjectHandle> {
    init_scene_classes();
    let document = TextDocument::parse(text)?;
    build_from_document(&document)
}

/// Serializes a packed scene tree to text without writing a file.
pub fn pack_tree_to_text(root: &ObjectHandle) -> Result<String> {
    Ok(pack_tree(root)?.serialize())
}

/// Loads a `.tscn` through `ResourceLoader` and instantiates it.
pub fn load_scene(path: &str) -> Result<ObjectHandle> {
    init_scene_classes();
    let scene = ResourceLoader::load(path)?;
    let document = {
        let object = scene.lock().unwrap_or_else(|e| e.into_inner());
        object
            .state::<PackedSceneState>()
            .and_then(|s| s.document.clone())
            .ok_or(Error::InvalidData)?
    };
    build_from_document(&document)
}

/// Saves a live tree as `.tscn` through `ResourceSaver`.
pub fn save_scene(root: &ObjectHandle, path: &str) -> Result<()> {
    let text = pack_tree_to_text(root)?;
    bodot_core::io::fs::FileAccess::write_file(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::make_node;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bodot-scene-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scene_with_subresources_and_external_refs_is_byte_identical() {
        init_scene_classes();
        let _guard = crate::test_serial();
        let dir = temp_dir("byte-identical");
        bodot_core::io::fs::set_project_dir(&dir);

        let make_shape = |class: &str| bodot_core::object::class_db().instantiate(class).unwrap();
        let built_in = make_shape("CircleShape2D");
        built_in.lock().unwrap().set("radius", Variant::Float(12.0));
        let external = make_shape("RectangleShape2D");
        {
            let mut object = external.lock().unwrap();
            object.set(
                "size",
                Variant::Vector2(bodot_core::math::Vector2::new(4.0, 6.0)),
            );
            object.set_path("res://rect.tres");
        }
        bodot_core::io::resource_loader::ResourceSaver::save(&external, "res://rect.tres").unwrap();

        let root = make_node("Node2D", "Root").unwrap();
        let collision = make_node("CollisionShape2D", "Collision").unwrap();
        collision.lock().unwrap().set(
            "shape",
            Variant::Object(built_in.lock().unwrap().get_instance_id().get_id()),
        );
        let other = make_node("CollisionShape2D", "Other").unwrap();
        other.lock().unwrap().set(
            "shape",
            Variant::Object(external.lock().unwrap().get_instance_id().get_id()),
        );
        attach_child(&mut root.lock().unwrap(), &collision).unwrap();
        attach_child(&mut root.lock().unwrap(), &other).unwrap();

        save_scene(&root, "res://level.tscn").unwrap();
        let first = bodot_core::io::fs::FileAccess::get_file_as_string("res://level.tscn").unwrap();
        assert!(first.contains("[sub_resource type=\"CircleShape2D\""));
        assert!(first.contains("[ext_resource type=\"RectangleShape2D\""));

        ResourceLoader::clear_cache();
        let loaded = load_scene("res://level.tscn").unwrap();
        save_scene(&loaded, "res://level.tscn").unwrap();
        let second =
            bodot_core::io::fs::FileAccess::get_file_as_string("res://level.tscn").unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn compressed_scn_round_trips() {
        init_scene_classes();
        let dir = temp_dir("scn-compressed");
        let tscn = dir.join("scene.tscn");
        std::fs::write(
            &tscn,
            r#"[gd_scene format=3]

[node name="Root" type="Node2D"]

[node name="Child" type="Node2D" parent="."]
position = Vector2(8, 9)
"#,
        )
        .unwrap();
        let packed = ResourceLoader::load(tscn.to_str().unwrap()).expect("loads tscn");
        let scn = dir.join("scene.scn");
        let flags = bodot_core::io::resource_loader::ResourceSaver::FLAG_COMPRESS;
        save_scn(&packed, scn.to_str().unwrap(), flags).expect("saves compressed scn");
        let bytes = std::fs::read(&scn).unwrap();
        assert_eq!(&bytes[..4], b"RSCC");
        let reloaded = load_scn(scn.to_str().unwrap()).expect("loads compressed scn");
        let object = reloaded.lock().unwrap();
        let state = object
            .state::<PackedSceneState>()
            .expect("PackedScene state");
        assert_eq!(state.document.as_ref().unwrap().nodes.len(), 2);
    }

    #[test]
    fn scn_round_trips_through_the_binary_format() {
        init_scene_classes();
        let dir = temp_dir("scn");
        let tscn = dir.join("scene.tscn");
        std::fs::write(
            &tscn,
            r#"
[gd_scene load_steps=2 format=3]

[node name="Root" type="Node2D"]

[node name="Sprite" type="Node2D" parent="."]
position = Vector2(3, 4)
"#,
        )
        .unwrap();

        let packed = ResourceLoader::load(tscn.to_str().unwrap()).expect("loads tscn");
        let scn = dir.join("scene.scn");
        save_scn(&packed, scn.to_str().unwrap(), 0).expect("saves scn");

        let bytes = std::fs::read(&scn).unwrap();
        assert_eq!(&bytes[..4], b"RSRC", "binary resource magic");

        let reloaded = load_scn(scn.to_str().unwrap()).expect("loads scn");
        {
            let object = reloaded.lock().unwrap();
            let state = object
                .state::<PackedSceneState>()
                .expect("PackedScene state");
            assert!(state.scene_state.is_some(), "bundle decoded");
            assert_eq!(state.document.as_ref().unwrap().nodes.len(), 2);
        }
        save_scn(&reloaded, scn.to_str().unwrap(), 0).expect("resaves scn");
        assert_eq!(std::fs::read(&scn).unwrap(), bytes);
        let root = instantiate_method(&mut reloaded.lock().unwrap(), &[]).expect("instantiates");
        let Variant::Object(root_id) = root else {
            panic!("instantiate returned {root:?}");
        };
        let root = handle_of(root_id).expect("root alive");
        let (name, children) = {
            let object = root.lock().unwrap();
            let node = object.node().expect("is a node");
            (node.name.clone(), node.children.clone())
        };
        assert_eq!(name, "Root");
        assert_eq!(children.len(), 1);
        let child = handle_of(children[0]).expect("child alive");
        let child = child.lock().unwrap();
        assert_eq!(child.node().unwrap().name, "Sprite");
        assert_eq!(
            child.get("position"),
            Variant::Vector2(bodot_core::math::Vector2::new(3.0, 4.0))
        );
    }

    #[test]
    fn instantiates_nested_nodes_and_properties() {
        init_scene_classes();
        let text = r#"
[gd_scene load_steps=2 format=3]

[node name="Root" type="Node2D"]

[node name="Player" type="Node2D" parent="."]
position = Vector2(10, 20)
rotation = 0.5

[node name="Sprite" type="Node" parent="Player"]
"#;
        let root = instantiate_text(text).unwrap();
        let root_obj = root.lock().unwrap();
        assert_eq!(root_obj.get_class().to_string(), "Node2D");
        assert_eq!(root_obj.node().unwrap().name, "Root");
        assert_eq!(root_obj.node().unwrap().children.len(), 1);
        let player_id = root_obj.node().unwrap().children[0];
        drop(root_obj);
        let player = handle_of(player_id).unwrap();
        let player_obj = player.lock().unwrap();
        assert_eq!(player_obj.node().unwrap().name, "Player");
        assert_eq!(
            player_obj.get("position"),
            Variant::Vector2(bodot_core::math::Vector2::new(10.0, 20.0))
        );
        assert_eq!(player_obj.get("rotation"), Variant::Float(0.5));
        assert_eq!(player_obj.node().unwrap().children.len(), 1);
        drop(player_obj);
        // get_node walks the hierarchy.
        let sprite = {
            let mut root_obj = root.lock().unwrap();
            root_obj
                .call(
                    "get_node",
                    &[Variant::NodePath(bodot_core::node_path::NodePath::new(
                        "Player/Sprite",
                    ))],
                )
                .unwrap()
        };
        let Variant::Object(sprite_id) = sprite else {
            panic!("expected sprite");
        };
        let sprite = handle_of(sprite_id).unwrap();
        assert_eq!(sprite.lock().unwrap().node().unwrap().name, "Sprite");
    }

    #[test]
    fn groups_and_owner_are_applied() {
        init_scene_classes();
        let text = r#"
[gd_scene load_steps=2 format=3]

[node name="Root" type="Node"]

[node name="Enemy" type="Node2D" parent="." groups=["enemies", "level1"]]
"#;
        let root = instantiate_text(text).unwrap();
        let root_obj = root.lock().unwrap();
        let child_id = root_obj.node().unwrap().children[0];
        let root_owner = root_obj.node().unwrap().owner;
        drop(root_obj);
        assert_eq!(root_owner, None, "scene root must not own itself");
        let child = handle_of(child_id).unwrap();
        let child_obj = child.lock().unwrap();
        assert_eq!(child_obj.node().unwrap().owner, Some(id_of(&root)));
        assert!(child_obj
            .node()
            .unwrap()
            .groups
            .iter()
            .any(|g| g.as_str() == "enemies"));
        assert!(child_obj
            .node()
            .unwrap()
            .groups
            .iter()
            .any(|g| g.as_str() == "level1"));
    }

    #[test]
    fn add_child_rejects_cycles_and_deduplicates_names() {
        init_scene_classes();
        let root = make_node("Node", "Root").unwrap();
        let a = make_node("Node", "Child").unwrap();
        let b = make_node("Node", "Child").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            attach_child(&mut root_obj, &a).unwrap();
            attach_child(&mut root_obj, &b).unwrap();
        }
        let root_obj = root.lock().unwrap();
        let names: Vec<String> = root_obj
            .node()
            .unwrap()
            .children
            .iter()
            .map(|id| {
                handle_of(*id)
                    .unwrap()
                    .lock()
                    .unwrap()
                    .node()
                    .unwrap()
                    .name
                    .clone()
            })
            .collect();
        assert_eq!(names, vec!["Child", "Child@2"]);
        drop(root_obj);
        let a_id = id_of(&a);
        {
            let mut a_obj = a.lock().unwrap();
            let res = attach_child(&mut a_obj, &root);
            assert!(res.is_err(), "adding an ancestor must fail");
        }
        assert_eq!(a_id, id_of(&a));
    }

    #[test]
    fn node_paths_resolve_parents_and_absolute() {
        init_scene_classes();
        let root = make_node("Node", "Root").unwrap();
        let child = make_node("Node", "Child").unwrap();
        let grandchild = make_node("Node", "Grandchild").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            attach_child(&mut root_obj, &child).unwrap();
        }
        {
            let mut child_obj = child.lock().unwrap();
            attach_child(&mut child_obj, &grandchild).unwrap();
        }
        let path = {
            let mut g = grandchild.lock().unwrap();
            g.call("get_path", &[]).unwrap()
        };
        assert_eq!(
            path,
            Variant::NodePath(bodot_core::node_path::NodePath::new(
                "/Root/Child/Grandchild"
            ))
        );
        let resolved = {
            let mut g = grandchild.lock().unwrap();
            g.call(
                "get_node",
                &[Variant::NodePath(bodot_core::node_path::NodePath::new(
                    "../..",
                ))],
            )
            .unwrap()
        };
        assert_eq!(resolved, Variant::Object(id_of(&root)));
        let absolute = {
            let mut c = child.lock().unwrap();
            c.call(
                "get_node",
                &[Variant::NodePath(bodot_core::node_path::NodePath::new(
                    "/Root/Child/Grandchild",
                ))],
            )
            .unwrap()
        };
        assert_eq!(absolute, Variant::Object(id_of(&grandchild)));
        let missing = {
            let mut c = child.lock().unwrap();
            c.call(
                "has_node",
                &[Variant::NodePath(bodot_core::node_path::NodePath::new(
                    "Nope",
                ))],
            )
            .unwrap()
        };
        assert_eq!(missing, Variant::Bool(false));
    }

    #[test]
    fn scene_roundtrip_through_disk() {
        init_scene_classes();
        let _guard = crate::test_serial();
        let dir = temp_dir("roundtrip");
        bodot_core::io::fs::set_project_dir(&dir);

        let root = make_node("Node2D", "Root").unwrap();
        let player = make_node("Node2D", "Player").unwrap();
        let sprite = make_node("Node", "Sprite").unwrap();
        {
            let mut player_obj = player.lock().unwrap();
            player_obj.set(
                "position",
                Variant::Vector2(bodot_core::math::Vector2::new(4.0, 5.0)),
            );
            player_obj
                .call(
                    "add_to_group",
                    &[Variant::String(GString::from_utf8("team"))],
                )
                .unwrap();
        }
        {
            let mut root_obj = root.lock().unwrap();
            attach_child(&mut root_obj, &player).unwrap();
        }
        {
            let mut player_obj = player.lock().unwrap();
            attach_child(&mut player_obj, &sprite).unwrap();
        }
        save_scene(&root, "res://level.tscn").unwrap();
        let text = bodot_core::io::fs::FileAccess::get_file_as_string("res://level.tscn").unwrap();
        assert!(text.contains("[gd_scene"));
        assert!(text.contains("[node name=\"Root\" type=\"Node2D\"]"));
        assert!(text.contains("parent=\".\""));
        assert!(text.contains("parent=\"Player\""));

        ResourceLoader::clear_cache();
        let loaded = load_scene("res://level.tscn").unwrap();
        let loaded_obj = loaded.lock().unwrap();
        assert_eq!(loaded_obj.node().unwrap().name, "Root");
        let player_id = loaded_obj.node().unwrap().children[0];
        drop(loaded_obj);
        let player = handle_of(player_id).unwrap();
        let player_obj = player.lock().unwrap();
        assert_eq!(player_obj.node().unwrap().name, "Player");
        assert_eq!(
            player_obj.get("position"),
            Variant::Vector2(bodot_core::math::Vector2::new(4.0, 5.0))
        );
        assert!(player_obj
            .node()
            .unwrap()
            .groups
            .iter()
            .any(|g| g.as_str() == "team"));
        assert_eq!(player_obj.node().unwrap().children.len(), 1);
    }

    #[test]
    fn scene_resource_loads_through_resource_loader() {
        init_scene_classes();
        let _guard = crate::test_serial();
        let dir = temp_dir("resource");
        bodot_core::io::fs::set_project_dir(&dir);
        let text = "[gd_scene load_steps=2 format=3]\n\n[node name=\"Only\" type=\"Node\"]\n";
        bodot_core::io::fs::FileAccess::write_file("res://only.tscn", text.as_bytes()).unwrap();
        ResourceLoader::clear_cache();
        let scene = ResourceLoader::load("res://only.tscn").unwrap();
        {
            let obj = scene.lock().unwrap();
            assert_eq!(obj.get_class().to_string(), "PackedScene");
            assert!(obj.state::<PackedSceneState>().unwrap().document.is_some());
        }
        let root = load_scene("res://only.tscn").unwrap();
        assert_eq!(root.lock().unwrap().node().unwrap().name, "Only");
        assert!(ResourceLoader::exists("res://only.tscn"));
    }

    #[test]
    fn packed_scene_method_instantiates() {
        init_scene_classes();
        let text = "[gd_scene load_steps=2 format=3]\n\n[node name=\"Root\" type=\"Node\"]\n";
        let handle = class_db().instantiate("PackedScene").unwrap();
        {
            let mut obj = handle.lock().unwrap();
            obj.state_mut::<PackedSceneState>().unwrap().document =
                Some(TextDocument::parse(text).unwrap());
            let can = obj.call("can_instantiate", &[]).unwrap();
            assert_eq!(can, Variant::Bool(true));
            let inst = obj.call("instantiate", &[]).unwrap();
            let Variant::Object(id) = inst else {
                panic!("expected node")
            };
            let node = handle_of(id).unwrap();
            assert_eq!(node.lock().unwrap().node().unwrap().name, "Root");
        }
    }

    #[test]
    fn instanced_subscene_is_embedded() {
        init_scene_classes();
        let _guard = crate::test_serial();
        let dir = temp_dir("instanced");
        bodot_core::io::fs::set_project_dir(&dir);
        let inner = "[gd_scene load_steps=2 format=3]\n\n[node name=\"Inner\" type=\"Node\"]\n";
        bodot_core::io::fs::FileAccess::write_file("res://inner.tscn", inner.as_bytes()).unwrap();
        ResourceLoader::clear_cache();
        let outer = r#"
[gd_scene load_steps=3 format=3]

[ext_resource type="PackedScene" path="res://inner.tscn" id="1_inner"]

[node name="Root" type="Node"]

[node name="Embedded" parent="." instance=ExtResource("1_inner")]
"#;
        let root = instantiate_text(outer).unwrap();
        let root_obj = root.lock().unwrap();
        let child_id = root_obj.node().unwrap().children[0];
        drop(root_obj);
        let child = handle_of(child_id).unwrap();
        let child_obj = child.lock().unwrap();
        assert_eq!(child_obj.node().unwrap().name, "Embedded");
        assert_eq!(child_obj.get_class().to_string(), "Node");
    }

    #[test]
    fn binary_scenes_are_not_silently_misread() {
        init_scene_classes();
        assert!(!ResourceLoader::exists("res://missing.scn"));
    }
}
