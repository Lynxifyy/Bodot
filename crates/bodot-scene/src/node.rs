//! `Node` and `Node2D`, mirroring `scene/main/node.cpp` and
//! `scene/2d/node_2d.cpp` for the parts that do not require a `SceneTree`.

use bodot_core::error::{Error, Result};
use bodot_core::math::{Transform2D, Vector2};
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, signal, ClassInfo, Object,
    ObjectHandle, PropertyDef, PropertyInfo, PropertyUsage,
};
use bodot_core::string::GString;
use bodot_core::string_name::StringName;
use bodot_core::variant::{Array, Variant, VariantType};

pub const NOTIFICATION_ENTER_TREE: i32 = 10;
pub const NOTIFICATION_EXIT_TREE: i32 = 11;
pub const NOTIFICATION_READY: i32 = 13;
pub const NOTIFICATION_PROCESS: i32 = 17;
pub const NOTIFICATION_PHYSICS_PROCESS: i32 = 18;

fn node_data(object: &Object) -> Result<&bodot_core::object::NodeData> {
    object.node().ok_or(Error::InvalidParameter)
}

fn node_data_mut(object: &mut Object) -> Result<&mut bodot_core::object::NodeData> {
    object.node_mut().ok_or(Error::InvalidParameter)
}

pub(crate) fn id_of(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

pub(crate) fn handle_of(id: u64) -> Option<ObjectHandle> {
    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
}

/// Registers `Node`, `CanvasItem` and `Node2D` (idempotent and thread-safe).
pub fn init_node_classes() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(register_node_classes);
}

/// `global_*` properties are derived from the local transform; upstream gives them
/// `PROPERTY_USAGE_NONE`, so they must never be serialized or duplicated.
fn mark_derived_properties() {
    for name in [
        "global_position",
        "global_rotation",
        "global_rotation_degrees",
        "global_scale",
        "global_skew",
        "global_transform",
    ] {
        class_db().set_property_usage("Node2D", name, PropertyUsage::NONE);
    }
}

fn register_node_classes() {
    bodot_core::io::resource_loader::init_resource_classes();
    if class_db().class_exists("Node2D") {
        return;
    }
    ensure_node_class();
    // `CanvasItem` is registered by `canvas_item.rs` (it owns the state and the draw
    // list); registering it here first would shadow that.
    crate::canvas_item::init_canvas_item_class();
    register_node2d_class();
}

/// Registers the `Node` base class only (no `OnceLock`, so `canvas_item` can call it
/// while `init_node_classes` is still running).
pub fn ensure_node_class() {
    bodot_core::object::init_object_classes();
    if class_db().class_exists("Node") {
        return;
    }
    register_class(
        ClassInfo::new("Node", Some("Object"))
            .constructor(|| Box::new(()))
            .property(PropertyDef {
                info: PropertyInfo::new("name", VariantType::String),
                getter: Some(get_name),
                setter: Some(set_name),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("owner", VariantType::Object),
                getter: Some(get_owner),
                setter: Some(set_owner_prop),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("scene_file_path", VariantType::String),
                getter: Some(get_scene_file_path),
                setter: Some(set_scene_file_path),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("process_mode", VariantType::Int),
                getter: Some(get_process_mode),
                setter: Some(set_process_mode),
                default: None,
            })
            .signal(signal("renamed", &[]))
            .signal(signal("tree_entered", &[]))
            .signal(signal("tree_exiting", &[]))
            .signal(signal("tree_exited", &[]))
            .signal(signal("ready", &[]))
            .signal(signal(
                "child_entered_tree",
                &[("node", VariantType::Object)],
            ))
            .signal(signal(
                "child_exiting_tree",
                &[("node", VariantType::Object)],
            ))
            .signal(signal("child_order_changed", &[]))
            .method(method(
                "add_child",
                &[("node", VariantType::Object)],
                VariantType::Nil,
                add_child,
            ))
            .method(method(
                "remove_child",
                &[("node", VariantType::Object)],
                VariantType::Nil,
                remove_child,
            ))
            .method(method(
                "get_child",
                &[("idx", VariantType::Int)],
                VariantType::Object,
                m_get_child,
            ))
            .method(method(
                "get_child_count",
                &[],
                VariantType::Int,
                m_get_child_count,
            ))
            .method(method_with_defaults(
                "get_children",
                &[("include_internal", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Array,
                m_get_children,
            ))
            .method(method(
                "is_ancestor_of",
                &[("node", VariantType::Object)],
                VariantType::Bool,
                m_is_ancestor_of,
            ))
            .method(method_with_defaults(
                "reparent",
                &[
                    ("parent", VariantType::Object),
                    ("keep_global_transform", VariantType::Bool),
                ],
                &[Variant::Bool(true)],
                VariantType::Nil,
                reparent,
            ))
            .method(method_with_defaults(
                "duplicate",
                &[("flags", VariantType::Int)],
                &[Variant::Int(15)],
                VariantType::Object,
                duplicate,
            ))
            .method(method_with_defaults(
                "add_sibling",
                &[
                    ("sibling", VariantType::Object),
                    ("force_readable_name", VariantType::Bool),
                ],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_add_sibling,
            ))
            .method(method("get_parent", &[], VariantType::Object, m_get_parent))
            .method(method(
                "get_node",
                &[("path", VariantType::NodePath)],
                VariantType::Object,
                get_node,
            ))
            .method(method(
                "get_node_or_null",
                &[("path", VariantType::NodePath)],
                VariantType::Object,
                get_node_or_null,
            ))
            .method(method(
                "has_node",
                &[("path", VariantType::NodePath)],
                VariantType::Bool,
                m_has_node,
            ))
            .method(method("get_path", &[], VariantType::NodePath, m_get_path))
            .method(method("get_index", &[], VariantType::Int, m_get_index))
            .method(method(
                "move_child",
                &[
                    ("child_node", VariantType::Object),
                    ("to_index", VariantType::Int),
                ],
                VariantType::Nil,
                move_child,
            ))
            .method(method(
                "add_to_group",
                &[("group", VariantType::StringName)],
                VariantType::Nil,
                add_to_group,
            ))
            .method(method(
                "remove_from_group",
                &[("group", VariantType::StringName)],
                VariantType::Nil,
                remove_from_group,
            ))
            .method(method(
                "is_in_group",
                &[("group", VariantType::StringName)],
                VariantType::Bool,
                m_is_in_group,
            ))
            .method(method("get_groups", &[], VariantType::Array, m_get_groups))
            .method(method(
                "set_owner",
                &[("owner", VariantType::Object)],
                VariantType::Nil,
                set_owner,
            ))
            .method(method("get_owner", &[], VariantType::Object, m_get_owner))
            .method(method(
                "set_process",
                &[("enable", VariantType::Bool)],
                VariantType::Nil,
                set_process,
            ))
            .method(method(
                "is_processing",
                &[],
                VariantType::Bool,
                m_is_processing,
            ))
            .method(method(
                "set_physics_process",
                &[("enable", VariantType::Bool)],
                VariantType::Nil,
                set_physics_process,
            ))
            .method(method(
                "is_physics_processing",
                &[],
                VariantType::Bool,
                m_is_physics_processing,
            ))
            .method(method("can_process", &[], VariantType::Bool, m_can_process))
            .method(method(
                "find_child",
                &[
                    ("pattern", VariantType::String),
                    ("recursive", VariantType::Bool),
                    ("owned", VariantType::Bool),
                ],
                VariantType::Object,
                m_find_child,
            ))
            .method(method("queue_free", &[], VariantType::Nil, queue_free))
            .method(method("get_name", &[], VariantType::String, m_get_name))
            .method(method(
                "is_inside_tree",
                &[],
                VariantType::Bool,
                m_is_inside_tree,
            ))
            .method(method(
                "is_queued_for_deletion",
                &[],
                VariantType::Bool,
                m_is_queued_for_deletion,
            ))
            .method(method("get_tree", &[], VariantType::Object, m_get_tree))
            .method(method(
                "set_name",
                &[("name", VariantType::String)],
                VariantType::Nil,
                set_name_method,
            )),
    )
    .unwrap();
}

fn register_node2d_class() {
    register_class(
        ClassInfo::new("Node2D", Some("CanvasItem"))
            .constructor(|| Box::new(Node2DState::default()))
            .property(PropertyDef {
                info: PropertyInfo::new("position", VariantType::Vector2),
                getter: Some(get_position),
                setter: Some(set_position),
                default: Some(Variant::Vector2(Vector2::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("rotation", VariantType::Float),
                getter: Some(get_rotation),
                setter: Some(set_rotation),
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("scale", VariantType::Vector2),
                getter: Some(get_scale),
                setter: Some(set_scale),
                default: Some(Variant::Vector2(Vector2::ONE)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("skew", VariantType::Float),
                getter: Some(get_skew),
                setter: Some(set_skew),
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("transform", VariantType::Transform2D),
                getter: Some(get_transform),
                setter: Some(set_transform),
                default: Some(Variant::Transform2D(Transform2D::IDENTITY)),
            })
            .method(method(
                "get_position",
                &[],
                VariantType::Vector2,
                m_get_position,
            ))
            .method(method(
                "set_position",
                &[("position", VariantType::Vector2)],
                VariantType::Nil,
                m_set_position,
            ))
            .method(method(
                "translate",
                &[("offset", VariantType::Vector2)],
                VariantType::Nil,
                translate,
            ))
            .method(method(
                "get_rotation",
                &[],
                VariantType::Float,
                m_get_rotation,
            ))
            .method(method(
                "set_rotation",
                &[("radians", VariantType::Float)],
                VariantType::Nil,
                mm_m_set_rotation,
            ))
            .method(method("get_scale", &[], VariantType::Vector2, m_get_scale))
            .method(method(
                "set_scale",
                &[("scale", VariantType::Vector2)],
                VariantType::Nil,
                mm_m_set_scale,
            ))
            .method(method("get_skew", &[], VariantType::Float, m_get_skew))
            .method(method(
                "set_skew",
                &[("radians", VariantType::Float)],
                VariantType::Nil,
                mm_m_set_skew,
            ))
            .method(method(
                "get_transform",
                &[],
                VariantType::Transform2D,
                m_get_transform,
            ))
            .method(method(
                "set_transform",
                &[("transform", VariantType::Transform2D)],
                VariantType::Nil,
                mm_m_set_transform,
            ))
            .property(PropertyDef {
                info: PropertyInfo::new("global_position", VariantType::Vector2),
                getter: Some(get_global_position),
                setter: Some(set_global_position),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_rotation", VariantType::Float),
                getter: Some(get_global_rotation),
                setter: Some(set_global_rotation),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_rotation_degrees", VariantType::Float),
                getter: Some(get_global_rotation_degrees),
                setter: Some(set_global_rotation_degrees),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_scale", VariantType::Vector2),
                getter: Some(get_global_scale),
                setter: Some(set_global_scale),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_skew", VariantType::Float),
                getter: Some(get_global_skew),
                setter: Some(set_global_skew),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_transform", VariantType::Transform2D),
                getter: Some(get_global_transform),
                setter: Some(set_global_transform),
                default: None,
            })
            .method(method(
                "rotate",
                &[("radians", VariantType::Float)],
                VariantType::Nil,
                rotate,
            ))
            .method(method(
                "get_global_transform",
                &[],
                VariantType::Transform2D,
                m_get_global_transform,
            ))
            .method(method(
                "set_global_transform",
                &[("transform", VariantType::Transform2D)],
                VariantType::Nil,
                m_set_global_transform,
            ))
            .method(method(
                "get_global_position",
                &[],
                VariantType::Vector2,
                m_get_global_position,
            ))
            .method(method(
                "set_global_position",
                &[("position", VariantType::Vector2)],
                VariantType::Nil,
                m_set_global_position,
            ))
            .method(method(
                "get_global_rotation",
                &[],
                VariantType::Float,
                m_get_global_rotation,
            ))
            .method(method(
                "set_global_rotation",
                &[("radians", VariantType::Float)],
                VariantType::Nil,
                m_set_global_rotation,
            ))
            .method(method(
                "set_global_rotation_degrees",
                &[("degrees", VariantType::Float)],
                VariantType::Nil,
                m_set_global_rotation_degrees,
            ))
            .method(method(
                "get_global_scale",
                &[],
                VariantType::Vector2,
                m_get_global_scale,
            ))
            .method(method(
                "set_global_scale",
                &[("scale", VariantType::Vector2)],
                VariantType::Nil,
                m_set_global_scale,
            ))
            .method(method(
                "get_global_skew",
                &[],
                VariantType::Float,
                m_get_global_skew,
            ))
            .method(method(
                "set_global_skew",
                &[("radians", VariantType::Float)],
                VariantType::Nil,
                m_set_global_skew,
            ))
            .method(method(
                "global_translate",
                &[("offset", VariantType::Vector2)],
                VariantType::Nil,
                m_global_translate,
            ))
            .method(method(
                "apply_scale",
                &[("ratio", VariantType::Vector2)],
                VariantType::Nil,
                m_apply_scale,
            ))
            .method(method_with_defaults(
                "move_local_x",
                &[("delta", VariantType::Float), ("scaled", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_move_local_x,
            ))
            .method(method_with_defaults(
                "move_local_y",
                &[("delta", VariantType::Float), ("scaled", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_move_local_y,
            ))
            .method(method(
                "to_local",
                &[("global_point", VariantType::Vector2)],
                VariantType::Vector2,
                m_to_local,
            ))
            .method(method(
                "to_global",
                &[("local_point", VariantType::Vector2)],
                VariantType::Vector2,
                m_to_global,
            ))
            .method(method(
                "get_angle_to",
                &[("point", VariantType::Vector2)],
                VariantType::Float,
                m_get_angle_to,
            ))
            .method(method(
                "look_at",
                &[("point", VariantType::Vector2)],
                VariantType::Nil,
                m_look_at,
            )),
    )
    .unwrap();
    mark_derived_properties();
    crate::node_3d::register_node3d_class();
    crate::control::register_control_class();
    crate::containers::register_container_class();
}

macro_rules! getter_method {
    ($name:ident => $f:ident) => {
        fn $name(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
            Ok($f(object))
        }
    };
}

macro_rules! passthrough_method {
    ($name:ident => $f:ident) => {
        fn $name(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
            $f(object, args)
        }
    };
}

passthrough_method!(m_get_child => get_child);
passthrough_method!(m_get_child_count => get_child_count);
passthrough_method!(m_get_parent => get_parent);
passthrough_method!(m_has_node => has_node);
passthrough_method!(m_get_path => get_path);
passthrough_method!(m_get_index => get_index);
passthrough_method!(m_get_groups => get_groups);
passthrough_method!(m_is_in_group => is_in_group);
getter_method!(m_get_owner => get_owner);
getter_method!(m_get_name => get_name);
getter_method!(m_get_scene_file_path => get_scene_file_path);
getter_method!(m_get_process_mode => get_process_mode);
passthrough_method!(m_find_child => find_child);

fn is_inside_tree(object: &Object) -> Variant {
    Variant::Bool(object.node().map(|n| n.in_tree).unwrap_or(false))
}

fn is_queued_for_deletion(object: &Object) -> Variant {
    Variant::Bool(object.is_queued_for_deletion())
}

fn get_tree(object: &Object) -> Variant {
    let mut top_id = object.get_instance_id().get_id();
    let mut cursor = object.node().and_then(|n| n.parent);
    while let Some(id) = cursor {
        top_id = id;
        cursor =
            handle_of(id).and_then(|h| h.lock().ok().and_then(|o| o.node().and_then(|n| n.parent)));
    }
    if let Some(top) = handle_of(top_id) {
        if let Variant::Object(tree) = top
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_meta("scene_tree")
        {
            return Variant::Object(tree);
        }
    }
    Variant::Object(0)
}

getter_method!(m_is_inside_tree => is_inside_tree);
getter_method!(m_is_queued_for_deletion => is_queued_for_deletion);
getter_method!(m_get_tree => get_tree);
getter_method!(m_get_position => get_position);
getter_method!(m_get_rotation => get_rotation);
getter_method!(m_get_scale => get_scale);
getter_method!(m_get_skew => get_skew);
getter_method!(m_get_transform => get_transform);

fn m_set_position(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(value) = args.first() {
        set_position(object, value.clone());
    }
    Ok(Variant::Nil)
}

#[derive(Clone, Debug, Default)]
pub struct Node2DState {
    pub transform: Transform2D,
}

fn get_name(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(
        &node_data(object)
            .map(|n| n.name.clone())
            .unwrap_or_default(),
    ))
}

fn set_name(object: &mut Object, value: Variant) {
    let name = value.as_string().to_string();
    let parent = object.node().and_then(|n| n.parent);
    let id = object.get_instance_id().get_id();
    let changed = object.node().map(|n| n.name != name).unwrap_or(false);
    if let Ok(node) = node_data_mut(object) {
        node.name = name.clone();
    }
    if changed {
        object.emit_signal("renamed", &[]).ok();
    }
    if let Some(parent) = parent.and_then(handle_of) {
        // Non-blocking: the caller may already hold the parent's lock.
        if let Ok(mut parent_obj) = parent.try_lock() {
            if let Some(node) = parent_obj.node_mut() {
                node.child_names.insert(id, name);
            }
        }
    }
}

fn set_name_method(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_name(object, args[0].clone());
    Ok(Variant::Nil)
}

fn get_owner(object: &Object) -> Variant {
    Variant::Object(node_data(object).ok().and_then(|n| n.owner).unwrap_or(0))
}

fn set_owner_prop(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => id,
        _ => 0,
    };
    if let Ok(node) = node_data_mut(object) {
        node.owner = if id == 0 { None } else { Some(id) };
    }
}

fn set_owner(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_owner_prop(object, args[0].clone());
    Ok(Variant::Nil)
}

fn get_scene_file_path(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(
        &node_data(object)
            .map(|n| n.scene_file_path.clone())
            .unwrap_or_default(),
    ))
}

fn set_scene_file_path(object: &mut Object, value: Variant) {
    let path = value.as_string().to_string();
    if let Ok(node) = node_data_mut(object) {
        node.scene_file_path = path;
    }
}

fn set_process(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let enable = args.first().map(|value| value.as_bool()).unwrap_or(true);
    let node = node_data_mut(object).map_err(|_| "Invalid node.".to_string())?;
    node.process_disabled = !enable;
    Ok(Variant::Nil)
}

fn m_is_processing(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let node = node_data(object).map_err(|_| "Invalid node.".to_string())?;
    Ok(Variant::Bool(!node.process_disabled))
}

fn set_physics_process(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let enable = args.first().map(|value| value.as_bool()).unwrap_or(true);
    let node = node_data_mut(object).map_err(|_| "Invalid node.".to_string())?;
    node.physics_process_disabled = !enable;
    Ok(Variant::Nil)
}

fn m_is_physics_processing(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let node = node_data(object).map_err(|_| "Invalid node.".to_string())?;
    Ok(Variant::Bool(!node.physics_process_disabled))
}

/// `Node.can_process`: in the tree and its effective process mode allows
/// processing for the current pause state.
fn m_can_process(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    node_data(object).map_err(|_| "Invalid node.".to_string())?;
    Ok(Variant::Bool(crate::scene_tree::can_process_object(object)))
}

fn get_process_mode(object: &Object) -> Variant {
    Variant::Int(node_data(object).map(|n| n.process_mode).unwrap_or(0))
}

fn set_process_mode(object: &mut Object, value: Variant) {
    if let Ok(node) = node_data_mut(object) {
        node.process_mode = value.as_int();
    }
}

fn arg_object(args: &[Variant]) -> Option<ObjectHandle> {
    match args.first() {
        Some(Variant::Object(id)) if *id != 0 => handle_of(*id),
        _ => None,
    }
}

fn arg_path(args: &[Variant]) -> Option<String> {
    args.first().map(|v| match v {
        Variant::NodePath(p) => p.to_string(),
        Variant::String(s) => s.to_string(),
        Variant::StringName(s) => s.to_string(),
        _ => String::new(),
    })
}

/// Unique child name, matching `Node::_validate_child_name` (`@2`, `@3`, ...).
fn unique_child_name(parent: &Object, desired: &str) -> String {
    let Some(node) = parent.node() else {
        return desired.to_string();
    };
    let taken: Vec<String> = node.child_names.values().cloned().collect();
    if !taken.iter().any(|n| n == desired) {
        return desired.to_string();
    }
    let base = desired.trim_end_matches(|c: char| c.is_ascii_digit());
    let mut counter = 2;
    loop {
        let candidate = format!("{base}@{counter}");
        if !taken.iter().any(|n| n == &candidate) {
            return candidate;
        }
        counter += 1;
    }
}

fn add_child(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(child) = arg_object(args) else {
        return Err("add_child: invalid node".to_string());
    };
    attach_child(object, &child).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Nil)
}

/// Shared `add_child` implementation (used by the method and scene loading).
pub fn attach_child(parent: &mut Object, child: &ObjectHandle) -> Result<()> {
    let child_id = id_of(child);
    let parent_id = parent.get_instance_id().get_id();
    if child_id == parent_id {
        return Err(Error::InvalidParameter);
    }
    // Reject cycles: the new parent may not be a descendant of the child.
    {
        let mut cursor = parent.node().and_then(|n| n.parent);
        while let Some(id) = cursor {
            if id == child_id {
                return Err(Error::InvalidParameter);
            }
            cursor = handle_of(id)
                .and_then(|h| h.lock().ok().and_then(|o| o.node().and_then(|n| n.parent)));
        }
    }
    let desired = {
        let child_obj = child.lock().unwrap_or_else(|e| e.into_inner());
        child_obj
            .node()
            .map(|n| n.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Node".to_string())
    };
    let name = unique_child_name(parent, &desired);
    {
        let mut child_obj = child.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(node) = child_obj.node_mut() {
            node.parent = Some(parent_id);
            node.name = name.clone();
        }
    }
    let parent_in_tree = parent.node().map(|n| n.in_tree).unwrap_or(false);
    if let Some(node) = parent.node_mut() {
        node.children.push(child_id);
        node.child_names.insert(child_id, name.clone());
    }
    if parent_in_tree {
        set_in_tree(child, true);
        parent
            .emit_signal("child_entered_tree", &[Variant::Object(child_id)])
            .ok();
    }
    Ok(())
}

fn remove_child(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(child) = arg_object(args) else {
        return Err("remove_child: invalid node".to_string());
    };
    remove_child_handle(object, &child);
    Ok(Variant::Nil)
}

/// Shared `remove_child` implementation.
pub fn remove_child_handle(parent: &mut Object, child: &ObjectHandle) {
    let child_id = id_of(child);
    if let Some(node) = parent.node_mut() {
        if let Some(pos) = node.children.iter().position(|id| *id == child_id) {
            node.children.remove(pos);
        }
        node.child_names.remove(&child_id);
    }
    let was_in_tree = child
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .node()
        .map(|n| n.in_tree)
        .unwrap_or(false);
    set_in_tree(child, false);
    if was_in_tree {
        parent
            .emit_signal("child_exiting_tree", &[Variant::Object(child_id)])
            .ok();
    }
    let mut child_obj = child.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(node) = child_obj.node_mut() {
        node.parent = None;
    }
}

/// `NOTIFICATION_ENTER_TREE` propagation for a node whose lock the caller holds.
fn enter_tree_locked(object: &mut Object) {
    let (changed, children) = {
        let Some(node) = object.node_mut() else {
            return;
        };
        if node.in_tree {
            (false, Vec::new())
        } else {
            node.in_tree = true;
            node.tree_entered = true;
            (true, node.children.clone())
        }
    };
    if !changed {
        return;
    }
    object.notification(NOTIFICATION_ENTER_TREE);
    object.emit_signal("tree_entered", &[]).ok();
    for child in children {
        if let Some(child) = handle_of(child) {
            enter_tree_recursive(&child);
        }
    }
    ready_locked(object);
}

fn ready_locked(object: &mut Object) {
    let children = {
        let Some(node) = object.node() else {
            return;
        };
        if !node.in_tree || node.ready_sent {
            return;
        }
        node.children.clone()
    };
    for child in children {
        if let Some(child) = handle_of(child) {
            ready_recursive(&child);
        }
    }
    if object.node().map(|n| n.ready_sent).unwrap_or(true) {
        return;
    }
    if let Some(node) = object.node_mut() {
        node.ready_sent = true;
    }
    object.notification(NOTIFICATION_READY);
    object.emit_signal("ready", &[]).ok();
}

fn exit_tree_locked(object: &mut Object) {
    let (changed, children, parent_id) = {
        let Some(node) = object.node_mut() else {
            return;
        };
        let changed = node.in_tree;
        let children = node.children.clone();
        let parent_id = node.parent;
        if changed {
            node.in_tree = false;
            node.ready_sent = false;
        }
        (changed, children, parent_id)
    };
    if !changed {
        return;
    }
    object.emit_signal("tree_exiting", &[]).ok();
    object.notification(NOTIFICATION_EXIT_TREE);
    for child in children {
        if let Some(child) = handle_of(child) {
            exit_tree_recursive(&child);
        }
    }
    object.emit_signal("tree_exited", &[]).ok();
    if let Some(parent) = parent_id.and_then(handle_of) {
        if let Ok(mut parent_obj) = parent.try_lock() {
            parent_obj
                .emit_signal(
                    "child_exiting_tree",
                    &[Variant::Object(object.get_instance_id().get_id())],
                )
                .ok();
        }
    }
}

fn is_ancestor_id(ancestor: u64, node: u64) -> bool {
    let mut cursor = handle_of(node).and_then(|handle| {
        handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node()
            .and_then(|n| n.parent)
    });
    while let Some(id) = cursor {
        if id == ancestor {
            return true;
        }
        cursor = handle_of(id).and_then(|handle| {
            handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .node()
                .and_then(|n| n.parent)
        });
    }
    false
}

/// `Node.reparent(parent, keep_global_transform=true)`.
///
/// `remove_child` + `add_child` upstream, with `Node2D`/`Node3D` saving and restoring
/// the global transform around the move. The receiver's lock is held by the caller, so
/// the parent side is written directly instead of going through the handle-based
/// helpers (which would try to lock the receiver again).
fn reparent(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(new_parent) = arg_object(args) else {
        return Err("reparent: invalid parent".to_string());
    };
    let keep_global = args.get(1).map(|v| v.as_bool()).unwrap_or(true);
    let self_id = object.get_instance_id().get_id();
    // Read the id from the argument: locking the parent handle here would deadlock when
    // the parent is the receiver (which the caller already holds locked).
    let new_parent_id = match args.first() {
        Some(Variant::Object(id)) => *id,
        _ => return Err("reparent: invalid parent".to_string()),
    };
    if new_parent_id == self_id {
        return Err("Can't reparent a node to itself.".to_string());
    }
    let old_parent_id = object
        .node()
        .and_then(|n| n.parent)
        .ok_or_else(|| "Node needs a parent to be reparented.".to_string())?;
    if old_parent_id == new_parent_id {
        return Ok(Variant::Nil);
    }
    if is_ancestor_id(self_id, new_parent_id) {
        return Err("Can't reparent a node to its own descendant.".to_string());
    }

    let in_tree = object.node().map(|n| n.in_tree).unwrap_or(false);
    let global2d = if keep_global && in_tree && object.state::<Node2DState>().is_some() {
        Some(global_transform_of(object))
    } else {
        None
    };
    let global3d =
        if keep_global && in_tree && object.state::<crate::node_3d::Node3DState>().is_some() {
            Some(crate::node_3d::global_transform_of(object))
        } else {
            None
        };

    let owner = object.node().and_then(|n| n.owner);
    let preserve_owner = owner
        .map(|owner| owner == new_parent_id || is_ancestor_id(owner, new_parent_id))
        .unwrap_or(false);
    let mut owned_nodes = Vec::new();
    if preserve_owner {
        let mut stack = vec![self_id];
        while let Some(id) = stack.pop() {
            owned_nodes.push(id);
            if let Some(handle) = handle_of(id) {
                if let Some(children) = handle
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .node()
                    .map(|n| n.children.clone())
                {
                    stack.extend(children);
                }
            }
        }
        owned_nodes.retain(|id| {
            handle_of(*id)
                .and_then(|handle| {
                    handle
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .node()
                        .map(|n| n.owner)
                })
                .map(|node_owner| node_owner == owner)
                .unwrap_or(false)
        });
    }

    if in_tree {
        exit_tree_locked(object);
    }
    {
        let old_parent =
            handle_of(old_parent_id).ok_or_else(|| "reparent: old parent is gone".to_string())?;
        let mut old_parent_obj = old_parent
            .try_lock()
            .map_err(|_| "reparent: old parent is busy".to_string())?;
        if let Some(node) = old_parent_obj.node_mut() {
            node.children.retain(|id| *id != self_id);
            node.child_names.remove(&self_id);
        }
        old_parent_obj.emit_signal("child_order_changed", &[]).ok();
    }

    let desired = object
        .node()
        .map(|n| n.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Node".to_string());
    let parent_in_tree;
    {
        let mut parent_obj = new_parent
            .try_lock()
            .map_err(|_| "reparent: parent is busy".to_string())?;
        let name = unique_child_name(&parent_obj, &desired);
        if let Some(node) = object.node_mut() {
            node.parent = Some(new_parent_id);
            node.name = name.clone();
        }
        parent_in_tree = parent_obj.node().map(|n| n.in_tree).unwrap_or(false);
        if let Some(node) = parent_obj.node_mut() {
            node.children.push(self_id);
            node.child_names.insert(self_id, name);
        }
        parent_obj.emit_signal("child_order_changed", &[]).ok();
        if parent_in_tree {
            parent_obj
                .emit_signal("child_entered_tree", &[Variant::Object(self_id)])
                .ok();
        }
    }
    if parent_in_tree {
        enter_tree_locked(object);
    }

    if let Some(transform) = global2d {
        let parent = parent_global_transform(object);
        if let Some(state) = node2d_mut(object) {
            state.transform = parent.affine_inverse() * transform;
        }
    }
    if let Some(transform) = global3d {
        crate::node_3d::set_global_transform_of(object, transform);
    }

    if preserve_owner {
        for id in owned_nodes {
            if let Some(handle) = handle_of(id) {
                if let Some(node) = handle.lock().unwrap_or_else(|e| e.into_inner()).node_mut() {
                    node.owner = owner;
                }
            }
        }
    }
    Ok(Variant::Nil)
}

pub const DUPLICATE_SIGNALS: i64 = 1;
pub const DUPLICATE_GROUPS: i64 = 2;
pub const DUPLICATE_SCRIPTS: i64 = 4;
pub const DUPLICATE_USE_INSTANTIATION: i64 = 8;

/// Duplicates a node and its subtree.
///
/// Properties with `PROPERTY_USAGE_STORAGE` are copied, children keep their order, and
/// children owned by the duplicated root are re-owned by the copy. `DUPLICATE_SIGNALS`
/// is accepted but has no effect until signal connections can be enumerated.
fn duplicate_from(object: &Object, flags: i64) -> Result<ObjectHandle> {
    let class = object.get_class_name();
    let dupe = class_db().instantiate(&class).ok_or(Error::InvalidData)?;
    let root_id = object.get_instance_id().get_id();
    let dupe_id = id_of(&dupe);
    {
        let mut dupe_obj = dupe.lock().unwrap_or_else(|e| e.into_inner());
        for info in object.get_property_list() {
            if info.name.as_str() == "name" {
                continue;
            }
            if !info.usage.has(PropertyUsage::STORAGE) {
                continue;
            }
            let value = object.get(info.name.as_str());
            if !matches!(value, Variant::Nil) {
                dupe_obj.set(info.name.as_str(), value);
            }
        }
        if let (Some(source), Some(target)) = (object.node(), dupe_obj.node_mut()) {
            if !source.name.is_empty() {
                target.name = source.name.clone();
            }
            if flags & DUPLICATE_GROUPS != 0 {
                target.groups = source.groups.clone();
            }
        }
    }

    let children = object
        .node()
        .map(|n| n.children.clone())
        .unwrap_or_default();
    for child_id in children {
        let Some(child) = handle_of(child_id) else {
            continue;
        };
        let (dupe_child, child_owner) = {
            let child_obj = child.lock().unwrap_or_else(|e| e.into_inner());
            let child_owner = child_obj.node().and_then(|n| n.owner);
            (duplicate_from(&child_obj, flags)?, child_owner)
        };
        {
            let mut dupe_obj = dupe.lock().unwrap_or_else(|e| e.into_inner());
            attach_child(&mut dupe_obj, &dupe_child)?;
        }
        if child_owner == Some(root_id) {
            if let Some(node) = dupe_child
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .node_mut()
            {
                node.owner = Some(dupe_id);
            }
        }
    }
    Ok(dupe)
}

fn duplicate(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let flags = args.first().map(|v| v.as_int()).unwrap_or(
        DUPLICATE_SIGNALS | DUPLICATE_GROUPS | DUPLICATE_SCRIPTS | DUPLICATE_USE_INSTANTIATION,
    );
    let dupe = duplicate_from(object, flags).map_err(|e| format!("duplicate failed: {e:?}"))?;
    Ok(Variant::Object(id_of(&dupe)))
}

fn get_child(object: &Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let index = args.first().map(|v| v.as_int()).unwrap_or(0);
    let node = node_data(object).map_err(|_| "not a node".to_string())?;
    let id = node
        .children
        .get(index.max(0) as usize)
        .copied()
        .ok_or_else(|| format!("get_child: index {index} out of range"))?;
    Ok(Variant::Object(id))
}

fn get_child_count(object: &Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(
        node_data(object)
            .map(|n| n.children.len() as i64)
            .unwrap_or(0),
    ))
}

fn get_parent(object: &Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Object(
        node_data(object).ok().and_then(|n| n.parent).unwrap_or(0),
    ))
}

fn child_named(parent: &Object, name: &str) -> Option<ObjectHandle> {
    let node = parent.node()?;
    if let Some(id) = node.child_id(name) {
        if let Some(child) = handle_of(id) {
            // The cache can be stale when a rename happened while the parent
            // was locked, so confirm against the child itself.
            let confirmed = match child.try_lock() {
                Ok(child_obj) => child_obj.node().map(|n| n.name == name).unwrap_or(false),
                Err(_) => true,
            };
            if confirmed {
                return Some(child);
            }
        }
    }
    // The cache is skipped when a rename happens while the parent is locked,
    // so fall back to a non-blocking scan and repair the entry.
    for id in &node.children {
        let Some(child) = handle_of(*id) else {
            continue;
        };
        let matches = match child.try_lock() {
            Ok(child_obj) => child_obj.node().map(|n| n.name == name).unwrap_or(false),
            Err(_) => false,
        };
        if matches {
            return Some(child);
        }
    }
    None
}

/// Resolves a path starting at `object` without locking it again (the caller
/// usually holds its mutex).
fn resolve_from_object(object: &Object, path: &str) -> Option<ObjectHandle> {
    let object_handle = bodot_core::object::ObjectDb::get(object.get_instance_id())?;
    let absolute = path.starts_with('/');
    let mut current: ObjectHandle;
    let mut segments = path.split('/').peekable();
    if absolute {
        let mut cursor = object.node().and_then(|n| n.parent);
        let mut top = None;
        while let Some(id) = cursor {
            let handle = handle_of(id)?;
            cursor = handle
                .lock()
                .ok()
                .and_then(|o| o.node().and_then(|n| n.parent));
            top = Some(handle);
        }
        current = top.unwrap_or_else(|| {
            bodot_core::object::ObjectDb::get(object.get_instance_id()).expect("node registered")
        });
        // Skip the leading empty segment, and the top node's own name when the
        // path is the absolute path produced by `get_path`.
        segments.next();
        let top_name = if std::sync::Arc::ptr_eq(&current, &object_handle) {
            object.node().map(|n| n.name.clone())
        } else {
            current
                .lock()
                .ok()
                .and_then(|o| o.node().map(|n| n.name.clone()))
        };
        if let (Some(name), Some(first)) = (top_name, segments.peek()) {
            if first == &name {
                segments.next();
            }
        }
    } else {
        let first = segments.next()?;
        match first {
            "" | "." => current = bodot_core::object::ObjectDb::get(object.get_instance_id())?,
            ".." => {
                current = handle_of(object.node()?.parent?)?;
            }
            name => {
                let name = name.split(':').next().unwrap_or(name);
                current = child_named(object, name)?;
            }
        }
    }
    for segment in segments {
        match segment {
            "" | "." => continue,
            ".." => {
                let parent = if std::sync::Arc::ptr_eq(&current, &object_handle) {
                    object.node().and_then(|n| n.parent)
                } else {
                    current
                        .lock()
                        .ok()
                        .and_then(|o| o.node().and_then(|n| n.parent))
                }?;
                current = handle_of(parent)?;
            }
            name => {
                let name = name.split(':').next().unwrap_or(name);
                let next = if std::sync::Arc::ptr_eq(&current, &object_handle) {
                    child_named(object, name)?
                } else {
                    let obj = current.lock().unwrap_or_else(|e| e.into_inner());
                    child_named(&obj, name)?
                };
                current = next;
            }
        }
    }
    Some(current)
}

fn get_node(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let path = arg_path(args).unwrap_or_default();
    match resolve_from_object(object, &path) {
        Some(node) => Ok(Variant::Object(id_of(&node))),
        None => Err(format!("Node not found: \"{path}\".")),
    }
}

fn get_node_or_null(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let path = arg_path(args).unwrap_or_default();
    Ok(match resolve_from_object(object, &path) {
        Some(node) => Variant::Object(id_of(&node)),
        None => Variant::Object(0),
    })
}

fn has_node(object: &Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let path = arg_path(args).unwrap_or_default();
    Ok(Variant::Bool(resolve_from_object(object, &path).is_some()))
}

fn get_path(object: &Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let mut names = Vec::new();
    let node = object.node().ok_or_else(|| "not a node".to_string())?;
    names.push(node.name.clone());
    let mut cursor = node.parent;
    while let Some(id) = cursor {
        let Some(parent) = handle_of(id) else { break };
        let guard = parent.lock().unwrap_or_else(|e| e.into_inner());
        let parent_node = guard.node().ok_or_else(|| "not a node".to_string())?;
        names.push(parent_node.name.clone());
        cursor = parent_node.parent;
    }
    names.reverse();
    let mut path = String::new();
    for name in names {
        path.push('/');
        path.push_str(&name);
    }
    Ok(Variant::NodePath(bodot_core::node_path::NodePath::new(
        &path,
    )))
}

fn get_index(object: &Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(parent_id) = node_data(object).ok().and_then(|n| n.parent) else {
        return Ok(Variant::Int(-1));
    };
    let Some(parent) = handle_of(parent_id) else {
        return Ok(Variant::Int(-1));
    };
    let id = object.get_instance_id().get_id();
    let index = parent
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .node()
        .and_then(|n| n.children.iter().position(|c| *c == id))
        .map(|i| i as i64)
        .unwrap_or(-1);
    Ok(Variant::Int(index))
}

fn move_child(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(child) = arg_object(args) else {
        return Err("move_child: invalid node".to_string());
    };
    let child_id = id_of(&child);
    let to_index = args.get(1).map(|v| v.as_int()).unwrap_or(0).max(0) as usize;
    let Some(node) = object.node_mut() else {
        return Err("not a node".to_string());
    };
    let Some(from) = node.children.iter().position(|id| *id == child_id) else {
        return Err("move_child: node is not a child".to_string());
    };
    node.children.remove(from);
    let target = to_index.min(node.children.len());
    node.children.insert(target, child_id);
    Ok(Variant::Nil)
}

fn m_get_children(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let ids = object
        .node()
        .map(|n| n.children.clone())
        .unwrap_or_default();
    Ok(Variant::Array(Array::from_vec(
        ids.into_iter().map(Variant::Object).collect(),
    )))
}

fn m_is_ancestor_of(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(candidate) = arg_object(args) else {
        return Err("is_ancestor_of: invalid node".to_string());
    };
    let self_id = object.get_instance_id().get_id();
    let mut cursor = candidate
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .node()
        .and_then(|n| n.parent);
    while let Some(id) = cursor {
        if id == self_id {
            return Ok(Variant::Bool(true));
        }
        cursor = handle_of(id).and_then(|handle| {
            handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .node()
                .and_then(|n| n.parent)
        });
    }
    Ok(Variant::Bool(false))
}

fn m_add_sibling(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(sibling) = arg_object(args) else {
        return Err("add_sibling: invalid node".to_string());
    };
    let self_id = object.get_instance_id().get_id();
    let parent_id = object
        .node()
        .and_then(|n| n.parent)
        .ok_or_else(|| "add_sibling: node has no parent".to_string())?;
    let parent = handle_of(parent_id).ok_or_else(|| "add_sibling: parent is gone".to_string())?;
    let mut parent_obj = parent
        .try_lock()
        .map_err(|_| "add_sibling: parent is busy".to_string())?;
    attach_child(&mut parent_obj, &sibling).map_err(|e| format!("add_sibling: {e:?}"))?;
    if let Some(node) = parent_obj.node_mut() {
        let sibling_id = id_of(&sibling);
        node.children.retain(|id| *id != sibling_id);
        let after = node
            .children
            .iter()
            .position(|id| *id == self_id)
            .map(|index| index + 1)
            .unwrap_or(node.children.len());
        node.children.insert(after, sibling_id);
    }
    Ok(Variant::Nil)
}

fn add_to_group(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let group = args
        .first()
        .map(|v| v.as_string().to_string())
        .unwrap_or_default();
    if let Some(node) = object.node_mut() {
        let name = StringName::new(&group);
        if !node.groups.contains(&name) {
            node.groups.push(name);
        }
    }
    Ok(Variant::Nil)
}

fn remove_from_group(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let group = args
        .first()
        .map(|v| v.as_string().to_string())
        .unwrap_or_default();
    if let Some(node) = object.node_mut() {
        node.groups.retain(|g| g.as_str() != group);
    }
    Ok(Variant::Nil)
}

fn is_in_group(object: &Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let group = args
        .first()
        .map(|v| v.as_string().to_string())
        .unwrap_or_default();
    Ok(Variant::Bool(
        node_data(object)
            .map(|n| n.groups.iter().any(|g| g.as_str() == group))
            .unwrap_or(false),
    ))
}

fn get_groups(object: &Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let array = bodot_core::variant::Array::new();
    if let Ok(node) = node_data(object) {
        for group in &node.groups {
            array.push_back(Variant::StringName(*group));
        }
    }
    Ok(Variant::Array(array))
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    fn inner(p: &[char], t: &[char]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some('*'), _) => inner(&p[1..], t) || (!t.is_empty() && inner(p, &t[1..])),
            (Some('?'), Some(_)) => inner(&p[1..], &t[1..]),
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => inner(&p[1..], &t[1..]),
            _ => false,
        }
    }
    inner(
        &pattern.chars().collect::<Vec<_>>(),
        &text.chars().collect::<Vec<_>>(),
    )
}

fn find_child(object: &Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let pattern = args
        .first()
        .map(|v| v.as_string().to_string())
        .unwrap_or_default();
    let recursive = args.get(1).map(|v| v.as_bool()).unwrap_or(true);
    fn search(handle: &ObjectHandle, pattern: &str, recursive: bool) -> Option<ObjectHandle> {
        let children = handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node()
            .map(|n| n.children.clone())
            .unwrap_or_default();
        for id in &children {
            let Some(child) = handle_of(*id) else {
                continue;
            };
            let name = child
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .node()
                .map(|n| n.name.clone())
                .unwrap_or_default();
            if wildcard_match(pattern, &name) {
                return Some(child);
            }
        }
        if recursive {
            for id in &children {
                if let Some(child) = handle_of(*id) {
                    if let Some(found) = search(&child, pattern, true) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }
    let (children, names) = object
        .node()
        .map(|n| (n.children.clone(), n.child_names.clone()))
        .unwrap_or_default();
    for id in &children {
        let Some(child) = handle_of(*id) else {
            continue;
        };
        let name = names.get(id).cloned().unwrap_or_default();
        if wildcard_match(&pattern, &name) {
            return Ok(Variant::Object(id_of(&child)));
        }
    }
    if recursive {
        for id in &children {
            let Some(child) = handle_of(*id) else {
                continue;
            };
            if let Some(found) = search(&child, &pattern, true) {
                return Ok(Variant::Object(id_of(&found)));
            }
        }
    }
    Ok(Variant::Object(0))
}

fn queue_free(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    object.queue_free();
    Ok(Variant::Nil)
}

// ----- Node2D ---------------------------------------------------------------

fn node2d(object: &Object) -> Option<&Node2DState> {
    object.state::<Node2DState>()
}

fn node2d_mut(object: &mut Object) -> Option<&mut Node2DState> {
    object.state_mut::<Node2DState>()
}

/// `Transform2D(rotation, scale, skew, origin)`, matching upstream.
fn transform_from_rotation_scale_skew(
    rotation: f32,
    scale: Vector2,
    skew: f32,
    origin: Vector2,
) -> Transform2D {
    let mut transform = Transform2D::IDENTITY;
    transform.columns[0] = Vector2::new(rotation.cos(), rotation.sin()) * scale.x;
    transform.columns[1] =
        Vector2::new(-(rotation + skew).sin(), (rotation + skew).cos()) * scale.y;
    transform.columns[2] = origin;
    transform
}

fn get_position(object: &Object) -> Variant {
    Variant::Vector2(
        node2d(object)
            .map(|s| s.transform.columns[2])
            .unwrap_or(Vector2::ZERO),
    )
}

fn set_position(object: &mut Object, value: Variant) {
    if let Variant::Vector2(position) = value {
        if let Some(state) = node2d_mut(object) {
            state.transform.columns[2] = position;
        }
    }
}

fn get_rotation(object: &Object) -> Variant {
    Variant::Float(
        node2d(object)
            .map(|s| s.transform.columns[0].y.atan2(s.transform.columns[0].x) as f64)
            .unwrap_or(0.0),
    )
}

fn set_rotation(object: &mut Object, value: Variant) {
    let radians = value.as_float() as f32;
    if let Some(state) = node2d_mut(object) {
        let scale = state.transform.get_scale();
        let skew = state.transform.get_skew();
        state.transform =
            transform_from_rotation_scale_skew(radians, scale, skew, state.transform.columns[2]);
    }
}

fn get_scale(object: &Object) -> Variant {
    Variant::Vector2(
        node2d(object)
            .map(|s| s.transform.get_scale())
            .unwrap_or(Vector2::ONE),
    )
}

fn set_scale(object: &mut Object, value: Variant) {
    if let Variant::Vector2(scale) = value {
        if let Some(state) = node2d_mut(object) {
            let rotation = state.transform.columns[0]
                .y
                .atan2(state.transform.columns[0].x);
            let skew = state.transform.get_skew();
            state.transform = transform_from_rotation_scale_skew(
                rotation,
                scale,
                skew,
                state.transform.columns[2],
            );
        }
    }
}

fn get_skew(object: &Object) -> Variant {
    Variant::Float(
        node2d(object)
            .map(|s| s.transform.get_skew() as f64)
            .unwrap_or(0.0),
    )
}

fn set_skew(object: &mut Object, value: Variant) {
    let skew = value.as_float() as f32;
    if let Some(state) = node2d_mut(object) {
        let rotation = state.transform.columns[0]
            .y
            .atan2(state.transform.columns[0].x);
        let scale = state.transform.get_scale();
        state.transform =
            transform_from_rotation_scale_skew(rotation, scale, skew, state.transform.columns[2]);
    }
}

fn get_transform(object: &Object) -> Variant {
    Variant::Transform2D(
        node2d(object)
            .map(|s| s.transform)
            .unwrap_or(Transform2D::IDENTITY),
    )
}

fn set_transform(object: &mut Object, value: Variant) {
    if let Variant::Transform2D(transform) = value {
        if let Some(state) = node2d_mut(object) {
            state.transform = transform;
        }
    }
}

/// Local transform of a `Node2D`, identity for other nodes.
fn local_transform(object: &Object) -> Transform2D {
    node2d(object)
        .map(|s| s.transform)
        .unwrap_or(Transform2D::IDENTITY)
}

/// Composes the transforms of every `Node2D` ancestor, skipping non-2D parents
/// the same way `CanvasItem::get_parent_item()` stops at non-canvas nodes.
fn parent_global_transform(object: &Object) -> Transform2D {
    let mut chain = Vec::new();
    let mut cursor = object.node().and_then(|n| n.parent);
    while let Some(id) = cursor {
        let Some(parent) = handle_of(id) else { break };
        let parent_obj = parent.lock().unwrap_or_else(|e| e.into_inner());
        match parent_obj.state::<Node2DState>() {
            Some(state) => chain.push(state.transform),
            None => break,
        }
        cursor = parent_obj.node().and_then(|n| n.parent);
    }
    let mut result = Transform2D::IDENTITY;
    for transform in chain.into_iter().rev() {
        result = result * transform;
    }
    result
}

pub fn global_transform_of(object: &Object) -> Transform2D {
    parent_global_transform(object) * local_transform(object)
}

fn get_global_transform(object: &Object) -> Variant {
    Variant::Transform2D(global_transform_of(object))
}

fn set_global_transform(object: &mut Object, value: Variant) {
    if let Variant::Transform2D(transform) = value {
        let local = parent_global_transform(object).affine_inverse() * transform;
        if let Some(state) = node2d_mut(object) {
            state.transform = local;
        }
    }
}

fn get_global_position(object: &Object) -> Variant {
    Variant::Vector2(global_transform_of(object).columns[2])
}

fn set_global_position(object: &mut Object, value: Variant) {
    if let Variant::Vector2(position) = value {
        let local = parent_global_transform(object)
            .affine_inverse()
            .xform(position);
        if let Some(state) = node2d_mut(object) {
            state.transform.columns[2] = local;
        }
    }
}

fn get_global_rotation(object: &Object) -> Variant {
    Variant::Float(global_transform_of(object).get_rotation() as f64)
}

fn set_global_rotation(object: &mut Object, value: Variant) {
    let radians = value.as_float() as f32;
    let parent = parent_global_transform(object);
    let mut global = parent * local_transform(object);
    global.set_rotation(radians);
    let local = parent.affine_inverse() * global;
    set_rotation(object, Variant::Float(local.get_rotation() as f64));
}

fn get_global_rotation_degrees(object: &Object) -> Variant {
    Variant::Float(bodot_core::math::rad_to_deg(global_transform_of(object).get_rotation()) as f64)
}

fn set_global_rotation_degrees(object: &mut Object, value: Variant) {
    set_global_rotation(
        object,
        Variant::Float(bodot_core::math::deg_to_rad(value.as_float() as f32) as f64),
    );
}

fn get_global_scale(object: &Object) -> Variant {
    Variant::Vector2(global_transform_of(object).get_scale())
}

fn set_global_scale(object: &mut Object, value: Variant) {
    if let Variant::Vector2(scale) = value {
        let parent = parent_global_transform(object);
        let mut global = parent * local_transform(object);
        global.set_scale(scale);
        let local = parent.affine_inverse() * global;
        set_scale(object, Variant::Vector2(local.get_scale()));
    }
}

fn get_global_skew(object: &Object) -> Variant {
    Variant::Float(global_transform_of(object).get_skew() as f64)
}

fn set_global_skew(object: &mut Object, value: Variant) {
    let radians = value.as_float() as f32;
    let parent = parent_global_transform(object);
    let mut global = parent * local_transform(object);
    global.set_skew(radians);
    let local = parent.affine_inverse() * global;
    set_skew(object, Variant::Float(local.get_skew() as f64));
}

fn mm_m_set_rotation(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    set_rotation(
        object,
        Variant::Float(args.first().map(|v| v.as_float()).unwrap_or(0.0)),
    );
    Ok(Variant::Nil)
}

fn mm_m_set_scale(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(Variant::Vector2(scale)) = args.first() {
        set_scale(object, Variant::Vector2(*scale));
    }
    Ok(Variant::Nil)
}

fn mm_m_set_skew(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_skew(
        object,
        Variant::Float(args.first().map(|v| v.as_float()).unwrap_or(0.0)),
    );
    Ok(Variant::Nil)
}

fn mm_m_set_transform(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Transform2D(transform)) = args.first() {
        set_transform(object, Variant::Transform2D(*transform));
    }
    Ok(Variant::Nil)
}

fn m_get_global_transform(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Transform2D(global_transform_of(object)))
}

fn m_set_global_transform(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Transform2D(transform)) = args.first() {
        set_global_transform(object, Variant::Transform2D(*transform));
    }
    Ok(Variant::Nil)
}

fn m_get_global_position(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(global_transform_of(object).columns[2]))
}

fn m_set_global_position(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Vector2(position)) = args.first() {
        set_global_position(object, Variant::Vector2(*position));
    }
    Ok(Variant::Nil)
}

fn m_get_global_rotation(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Float(
        global_transform_of(object).get_rotation() as f64
    ))
}

fn m_set_global_rotation(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    set_global_rotation(
        object,
        Variant::Float(args.first().map(|v| v.as_float()).unwrap_or(0.0)),
    );
    Ok(Variant::Nil)
}

fn m_set_global_rotation_degrees(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    set_global_rotation_degrees(
        object,
        Variant::Float(args.first().map(|v| v.as_float()).unwrap_or(0.0)),
    );
    Ok(Variant::Nil)
}

fn m_get_global_scale(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(global_transform_of(object).get_scale()))
}

fn m_set_global_scale(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Vector2(scale)) = args.first() {
        set_global_scale(object, Variant::Vector2(*scale));
    }
    Ok(Variant::Nil)
}

fn m_get_global_skew(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Float(global_transform_of(object).get_skew() as f64))
}

fn m_set_global_skew(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    set_global_skew(
        object,
        Variant::Float(args.first().map(|v| v.as_float()).unwrap_or(0.0)),
    );
    Ok(Variant::Nil)
}

fn m_global_translate(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Vector2(offset)) = args.first() {
        let position = global_transform_of(object).columns[2] + *offset;
        set_global_position(object, Variant::Vector2(position));
    }
    Ok(Variant::Nil)
}

fn m_apply_scale(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(Variant::Vector2(ratio)) = args.first() {
        if let Some(state) = node2d_mut(object) {
            let scale = state.transform.get_scale() * *ratio;
            let rotation = state.transform.get_rotation();
            let skew = state.transform.get_skew();
            let position = state.transform.columns[2];
            state.transform = transform_from_rotation_scale_skew(rotation, scale, skew, position);
        }
    }
    Ok(Variant::Nil)
}

fn m_move_local_x(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let delta = args.first().map(|v| v.as_float() as f32).unwrap_or(0.0);
    let scaled = args.get(1).map(|v| v.as_bool()).unwrap_or(false);
    if let Some(state) = node2d_mut(object) {
        let mut direction = state.transform.columns[0];
        if !scaled {
            direction = direction.normalized();
        }
        state.transform.columns[2] += direction * delta;
    }
    Ok(Variant::Nil)
}

fn m_move_local_y(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let delta = args.first().map(|v| v.as_float() as f32).unwrap_or(0.0);
    let scaled = args.get(1).map(|v| v.as_bool()).unwrap_or(false);
    if let Some(state) = node2d_mut(object) {
        let mut direction = state.transform.columns[1];
        if !scaled {
            direction = direction.normalized();
        }
        state.transform.columns[2] += direction * delta;
    }
    Ok(Variant::Nil)
}

fn m_to_local(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let point = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Err("to_local: expected Vector2".to_string()),
    };
    Ok(Variant::Vector2(
        global_transform_of(object).affine_inverse().xform(point),
    ))
}

fn m_to_global(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let point = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Err("to_global: expected Vector2".to_string()),
    };
    Ok(Variant::Vector2(global_transform_of(object).xform(point)))
}

fn m_get_angle_to(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let point = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Err("get_angle_to: expected Vector2".to_string()),
    };
    let local = global_transform_of(object).affine_inverse().xform(point);
    let scale = local_transform(object).get_scale();
    Ok(Variant::Float((local * scale).angle() as f64))
}

fn m_look_at(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let point = match args.first() {
        Some(Variant::Vector2(point)) => *point,
        _ => return Err("look_at: expected Vector2".to_string()),
    };
    let angle = m_get_angle_to(object, args)?;
    rotate(object, &[Variant::Float(angle.as_float())]);
    let _ = point;
    Ok(Variant::Nil)
}

fn translate(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(Variant::Vector2(offset)) = args.first() {
        if let Some(state) = node2d_mut(object) {
            state.transform.columns[2] += *offset;
        }
    }
    Ok(Variant::Nil)
}

fn rotate(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let radians = args.first().map(|v| v.as_float() as f32).unwrap_or(0.0);
    if let Some(state) = node2d_mut(object) {
        state.transform = state.transform.rotated(radians);
    }
    Ok(Variant::Nil)
}

/// Creates a bare `Node` with a name (test and scene-building helper).
pub fn make_node(class: &str, name: &str) -> Result<ObjectHandle> {
    init_node_classes();
    let handle = class_db().instantiate(class).ok_or(Error::InvalidData)?;
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(node) = object.node_mut() {
            node.name = name.to_string();
        }
    }
    Ok(handle)
}

/// Updates `in_tree` for a subtree, sending the same notifications and signals
/// upstream sends (`_propagate_enter_tree` / `_propagate_exit_tree` /
/// `_propagate_ready`).
pub fn set_in_tree(handle: &ObjectHandle, value: bool) {
    if value {
        enter_tree_recursive(handle);
    } else {
        exit_tree_recursive(handle);
    }
}

fn enter_tree_recursive(handle: &ObjectHandle) {
    let (changed, children) = {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let Some(node) = object.node_mut() else {
            return;
        };
        let changed = !node.in_tree;
        let children = node.children.clone();
        if changed {
            node.in_tree = true;
            node.tree_entered = true;
        }
        (changed, children)
    };
    if changed {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        object.notification(NOTIFICATION_ENTER_TREE);
        object.emit_signal("tree_entered", &[]).ok();
    }
    for child in children {
        if let Some(child) = handle_of(child) {
            enter_tree_recursive(&child);
        }
    }
    ready_recursive(handle);
}

fn ready_recursive(handle: &ObjectHandle) {
    let (children, needs_ready) = {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let Some(node) = object.node_mut() else {
            return;
        };
        if !node.in_tree || node.ready_sent {
            return;
        }
        node.ready_sent = true;
        (node.children.clone(), true)
    };
    if needs_ready {
        for child in children {
            if let Some(child) = handle_of(child) {
                ready_recursive(&child);
            }
        }
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        object.notification(NOTIFICATION_READY);
        object.emit_signal("ready", &[]).ok();
    }
}

fn exit_tree_recursive(handle: &ObjectHandle) {
    let (changed, children, parent_id) = {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let Some(node) = object.node_mut() else {
            return;
        };
        let changed = node.in_tree;
        let children = node.children.clone();
        let parent_id = node.parent;
        if changed {
            node.in_tree = false;
            node.ready_sent = false;
        }
        (changed, children, parent_id)
    };
    if !changed {
        return;
    }
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        object.emit_signal("tree_exiting", &[]).ok();
        object.notification(NOTIFICATION_EXIT_TREE);
    }
    for child in children {
        if let Some(child) = handle_of(child) {
            exit_tree_recursive(&child);
        }
    }
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .emit_signal("tree_exited", &[])
        .ok();
    if let Some(parent) = parent_id.and_then(handle_of) {
        // The caller usually holds the parent's lock during removal.
        if let Ok(mut parent_obj) = parent.try_lock() {
            parent_obj
                .emit_signal("child_exiting_tree", &[Variant::Object(id_of(handle))])
                .ok();
        }
    }
}

/// Marks every node under `root` as owned by `root` (scene instantiation).
pub fn set_scene_owner(root: &ObjectHandle) {
    let root_id = id_of(root);
    fn visit(handle: &ObjectHandle, owner: u64, is_root: bool) {
        let children = {
            let mut obj = handle.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(node) = obj.node_mut() {
                node.owner = if is_root { None } else { Some(owner) };
                node.children.clone()
            } else {
                Vec::new()
            }
        };
        for id in children {
            if let Some(child) = handle_of(id) {
                visit(&child, owner, false);
            }
        }
    }
    visit(root, root_id, true);
}

/// Storage properties that must not be serialized for nodes.
pub fn is_node_meta_property(name: &str) -> bool {
    matches!(name, "name" | "owner" | "scene_file_path" | "process_mode")
}

/// Helper used by savers to mark a property as storage.
pub fn storage_usage() -> PropertyUsage {
    PropertyUsage::new(PropertyUsage::STORAGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::node_path::NodePath;
    use bodot_core::variant::Callable;
    use std::sync::atomic::{AtomicI64, Ordering};

    static EVENTS: std::sync::Mutex<Vec<(String, i32)>> = std::sync::Mutex::new(Vec::new());

    fn probe_notification(object: &mut Object, what: i32) {
        if matches!(
            what,
            NOTIFICATION_ENTER_TREE | NOTIFICATION_EXIT_TREE | NOTIFICATION_READY
        ) {
            let name = object.node().map(|n| n.name.clone()).unwrap_or_default();
            EVENTS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((name, what));
        }
    }

    fn lifecycle_serial() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn init_probe() {
        init_node_classes();
        if !class_db().class_exists("LifecycleProbe") {
            register_class(
                ClassInfo::new("LifecycleProbe", Some("Node"))
                    .constructor(|| Box::new(()))
                    .notification_handler(probe_notification),
            )
            .unwrap();
        }
        EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    fn events() -> Vec<(String, i32)> {
        EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn probe(name: &str) -> ObjectHandle {
        let node = make_node("LifecycleProbe", name).unwrap();
        node
    }

    #[test]
    fn enter_exit_and_ready_order() {
        let _guard = lifecycle_serial();
        init_probe();
        let parent = probe("P");
        let child = probe("C");
        {
            let mut parent_obj = parent.lock().unwrap();
            attach_child(&mut parent_obj, &child).unwrap();
        }
        set_in_tree(&parent, true);
        let seen = events();
        assert_eq!(
            seen,
            vec![
                ("P".to_string(), NOTIFICATION_ENTER_TREE),
                ("C".to_string(), NOTIFICATION_ENTER_TREE),
                ("C".to_string(), NOTIFICATION_READY),
                ("P".to_string(), NOTIFICATION_READY),
            ]
        );
        EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        set_in_tree(&parent, false);
        let seen = events();
        assert_eq!(
            seen,
            vec![
                ("P".to_string(), NOTIFICATION_EXIT_TREE),
                ("C".to_string(), NOTIFICATION_EXIT_TREE),
            ]
        );
    }

    #[test]
    fn lifecycle_signals_fire() {
        let _guard = lifecycle_serial();
        init_probe();
        static ENTERED: AtomicI64 = AtomicI64::new(0);
        static READY: AtomicI64 = AtomicI64::new(0);
        static RENAMED: AtomicI64 = AtomicI64::new(0);
        ENTERED.store(0, Ordering::SeqCst);
        READY.store(0, Ordering::SeqCst);
        RENAMED.store(0, Ordering::SeqCst);

        let node = probe("A");
        {
            let mut obj = node.lock().unwrap();
            obj.connect(
                "tree_entered",
                Callable::custom(|_| {
                    ENTERED.fetch_add(1, Ordering::SeqCst);
                    Variant::Nil
                }),
            )
            .unwrap();
            obj.connect(
                "ready",
                Callable::custom(|_| {
                    READY.fetch_add(1, Ordering::SeqCst);
                    Variant::Nil
                }),
            )
            .unwrap();
            obj.connect(
                "renamed",
                Callable::custom(|_| {
                    RENAMED.fetch_add(1, Ordering::SeqCst);
                    Variant::Nil
                }),
            )
            .unwrap();
        }
        set_in_tree(&node, true);
        assert_eq!(ENTERED.load(Ordering::SeqCst), 1);
        assert_eq!(READY.load(Ordering::SeqCst), 1);

        {
            let mut obj = node.lock().unwrap();
            obj.set(
                "name",
                Variant::String(bodot_core::string::GString::from_utf8("B")),
            );
        }
        assert_eq!(RENAMED.load(Ordering::SeqCst), 1);
        set_in_tree(&node, true);
        assert_eq!(ENTERED.load(Ordering::SeqCst), 1, "re-entering is a no-op");
    }

    #[test]
    fn children_and_ancestry_queries() {
        let _guard = lifecycle_serial();
        init_probe();
        let root = probe("Root");
        let a = probe("A");
        let b = probe("B");
        {
            let mut root_obj = root.lock().unwrap();
            attach_child(&mut root_obj, &a).unwrap();
            attach_child(&mut root_obj, &b).unwrap();
            let children = root_obj.call("get_children", &[]).unwrap();
            let Variant::Array(children) = children else {
                panic!("expected array")
            };
            assert_eq!(children.size(), 2);
            assert_eq!(children.get(0), Some(Variant::Object(id_of(&a))));
            assert_eq!(
                root_obj
                    .call("is_ancestor_of", &[Variant::Object(id_of(&b))])
                    .unwrap(),
                Variant::Bool(true)
            );
        }
        assert_eq!(
            b.lock()
                .unwrap()
                .call("is_ancestor_of", &[Variant::Object(id_of(&root))])
                .unwrap(),
            Variant::Bool(false)
        );
        let sibling = probe("Sibling");
        {
            let mut a_obj = a.lock().unwrap();
            a_obj
                .call("add_sibling", &[Variant::Object(id_of(&sibling))])
                .unwrap();
        }
        let root_obj = root.lock().unwrap();
        let ids: Vec<u64> = root_obj.node().unwrap().children.clone();
        assert_eq!(ids, vec![id_of(&a), id_of(&sibling), id_of(&b)]);
    }

    fn v2(x: f32, y: f32) -> Variant {
        Variant::Vector2(Vector2::new(x, y))
    }

    fn approx(a: Vector2, b: Vector2) -> bool {
        (a - b).length() < 0.001
    }

    fn approx3(a: bodot_core::math::Vector3, b: bodot_core::math::Vector3) -> bool {
        (a - b).length() < 0.001
    }

    use bodot_core::math::Vector3 as V3;

    #[test]
    fn node2d_global_transforms_compose() {
        init_node_classes();
        let parent = make_node("Node2D", "Parent").unwrap();
        let child = make_node("Node2D", "Child").unwrap();
        {
            let mut parent_obj = parent.lock().unwrap();
            parent_obj.set("position", v2(10.0, 0.0));
            attach_child(&mut parent_obj, &child).unwrap();
        }
        {
            let mut child_obj = child.lock().unwrap();
            child_obj.set("position", v2(5.0, 0.0));
            assert_eq!(
                child_obj.call("get_global_position", &[]).unwrap(),
                v2(15.0, 0.0)
            );
        }
        // Rotating the parent by 90 degrees maps child local (1, 0) to (0, 1).
        {
            let mut parent_obj = parent.lock().unwrap();
            parent_obj.set(
                "rotation",
                Variant::Float(std::f32::consts::FRAC_PI_2 as f64),
            );
        }
        {
            let mut child_obj = child.lock().unwrap();
            let global = child_obj.call("get_global_position", &[]).unwrap();
            let Variant::Vector2(global) = global else {
                panic!("expected vector")
            };
            assert!(approx(global, Vector2::new(10.0, 5.0)), "got {global:?}");
            let point = child_obj.call("to_global", &[v2(1.0, 0.0)]).unwrap();
            let Variant::Vector2(point) = point else {
                panic!("expected vector")
            };
            assert!(approx(point, Vector2::new(10.0, 6.0)), "got {point:?}");
            let back = child_obj
                .call("to_local", &[Variant::Vector2(point)])
                .unwrap();
            let Variant::Vector2(back) = back else {
                panic!("expected vector")
            };
            assert!(approx(back, Vector2::new(1.0, 0.0)), "got {back:?}");
        }
        // Setting a global position adjusts only the local offset.
        {
            let mut child_obj = child.lock().unwrap();
            child_obj
                .call("set_global_position", &[v2(20.0, 0.0)])
                .unwrap();
            let local = child_obj.call("get_position", &[]).unwrap();
            let Variant::Vector2(local) = local else {
                panic!("expected vector")
            };
            assert!(approx(local, Vector2::new(0.0, -10.0)), "got {local:?}");
        }
    }

    #[test]
    fn node2d_look_at_and_move_local() {
        init_node_classes();
        let node = make_node("Node2D", "N").unwrap();
        let mut obj = node.lock().unwrap();
        obj.call("look_at", &[v2(0.0, 5.0)]).unwrap();
        let rotation = obj.call("get_rotation", &[]).unwrap().as_float();
        assert!(
            (rotation - std::f64::consts::FRAC_PI_2).abs() < 0.001,
            "rotation {rotation}"
        );
        obj.call("move_local_x", &[Variant::Float(2.0)]).unwrap();
        let position = obj.call("get_position", &[]).unwrap();
        let Variant::Vector2(position) = position else {
            panic!("expected vector")
        };
        assert!(approx(position, Vector2::new(0.0, 2.0)), "got {position:?}");
        obj.call("move_local_y", &[Variant::Float(1.0)]).unwrap();
        let position = obj.call("get_position", &[]).unwrap();
        let Variant::Vector2(position) = position else {
            panic!("expected vector")
        };
        assert!(
            approx(position, Vector2::new(-1.0, 2.0)),
            "got {position:?}"
        );
    }

    #[test]
    fn reparent_preserves_2d_global_transform() {
        init_node_classes();
        let old_root = make_node("Node2D", "OldRoot").unwrap();
        let new_root = make_node("Node2D", "NewRoot").unwrap();
        let child = make_node("Node2D", "Child").unwrap();
        {
            let mut old_obj = old_root.lock().unwrap();
            old_obj.set("position", v2(100.0, 0.0));
            attach_child(&mut old_obj, &child).unwrap();
        }
        {
            let mut new_obj = new_root.lock().unwrap();
            new_obj.set("position", v2(0.0, 50.0));
        }
        set_in_tree(&old_root, true);
        {
            let mut child_obj = child.lock().unwrap();
            child_obj.set("position", v2(10.0, 0.0));
            child_obj
                .call("reparent", &[Variant::Object(id_of(&new_root))])
                .unwrap();
            let global = child_obj.call("get_global_position", &[]).unwrap();
            let Variant::Vector2(global) = global else {
                panic!("expected vector")
            };
            assert!(approx(global, Vector2::new(110.0, 0.0)), "got {global:?}");
            let local = child_obj.call("get_position", &[]).unwrap();
            let Variant::Vector2(local) = local else {
                panic!("expected vector")
            };
            assert!(approx(local, Vector2::new(110.0, -50.0)), "got {local:?}");
            // Without preservation the local transform stays put.
            child_obj
                .call(
                    "reparent",
                    &[Variant::Object(id_of(&old_root)), Variant::Bool(false)],
                )
                .unwrap();
            let local = child_obj.call("get_position", &[]).unwrap();
            let Variant::Vector2(local) = local else {
                panic!("expected vector")
            };
            assert!(approx(local, Vector2::new(110.0, -50.0)), "got {local:?}");
        }
        let new_children = new_root.lock().unwrap().node().unwrap().children.clone();
        assert!(new_children.is_empty());
        let old_children = old_root.lock().unwrap().node().unwrap().children.clone();
        assert_eq!(old_children, vec![id_of(&child)]);
        set_in_tree(&old_root, false);
    }

    #[test]
    fn reparent_3d_keeps_global_and_tree_state() {
        init_node_classes();
        let old_root = make_node("Node3D", "OldRoot").unwrap();
        let new_root = make_node("Node3D", "NewRoot").unwrap();
        let child = make_node("Node3D", "Child").unwrap();
        {
            let mut old_obj = old_root.lock().unwrap();
            old_obj.set("position", Variant::Vector3(V3::new(0.0, 5.0, 0.0)));
            attach_child(&mut old_obj, &child).unwrap();
        }
        {
            let mut new_obj = new_root.lock().unwrap();
            new_obj.set("position", Variant::Vector3(V3::new(0.0, 0.0, 20.0)));
        }
        set_in_tree(&old_root, true);
        {
            let mut child_obj = child.lock().unwrap();
            assert!(child_obj.node().unwrap().in_tree);
            child_obj
                .call("reparent", &[Variant::Object(id_of(&new_root))])
                .unwrap();
            let global = child_obj.call("get_global_position", &[]).unwrap();
            let Variant::Vector3(global) = global else {
                panic!("expected vector")
            };
            assert!(approx3(global, V3::new(0.0, 5.0, 0.0)), "got {global:?}");
            assert!(!child_obj.node().unwrap().in_tree);
        }
        set_in_tree(&old_root, false);
    }

    #[test]
    fn reparent_rejects_cycles_and_self() {
        init_node_classes();
        let root = make_node("Node2D", "Root").unwrap();
        let child = make_node("Node2D", "Child").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            attach_child(&mut root_obj, &child).unwrap();
        }
        let root_id = id_of(&root);
        let child_id = id_of(&child);
        let mut root_obj = root.lock().unwrap();
        assert!(root_obj
            .call("reparent", &[Variant::Object(child_id)])
            .is_err());
        let mut child_obj = child.lock().unwrap();
        assert!(child_obj
            .call("reparent", &[Variant::Object(child_id)])
            .is_err());
        drop(child_obj);
        // A parentless node cannot be reparented.
        let orphan = make_node("Node2D", "Orphan").unwrap();
        let mut orphan_obj = orphan.lock().unwrap();
        assert!(orphan_obj
            .call("reparent", &[Variant::Object(root_id)])
            .is_err());
        let _ = &mut root_obj;
    }

    #[test]
    fn duplicate_copies_properties_children_and_groups() {
        init_node_classes();
        let root = make_node("Node2D", "Root").unwrap();
        let first = make_node("Node2D", "First").unwrap();
        let second = make_node("Node2D", "Second").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            root_obj.set("position", v2(7.0, 8.0));
            root_obj
                .call(
                    "add_to_group",
                    &[Variant::String(GString::from_utf8("enemies"))],
                )
                .unwrap();
            attach_child(&mut root_obj, &first).unwrap();
            attach_child(&mut root_obj, &second).unwrap();
        }
        {
            let mut first_obj = first.lock().unwrap();
            first_obj.set("position", v2(1.0, 2.0));
            first_obj.set("owner", Variant::Object(id_of(&root)));
        }
        let dupe_id = {
            let mut root_obj = root.lock().unwrap();
            match root_obj.call("duplicate", &[]).unwrap() {
                Variant::Object(id) => id,
                other => panic!("expected object, got {other:?}"),
            }
        };
        assert_ne!(dupe_id, id_of(&root));
        let dupe = handle_of(dupe_id).unwrap();
        let mut dupe_obj = dupe.lock().unwrap();
        assert_eq!(dupe_obj.get_class_name(), "Node2D");
        let position = dupe_obj.call("get_position", &[]).unwrap();
        let Variant::Vector2(position) = position else {
            panic!("expected vector")
        };
        assert!(approx(position, Vector2::new(7.0, 8.0)), "got {position:?}");
        assert!(dupe_obj
            .call(
                "is_in_group",
                &[Variant::String(GString::from_utf8("enemies"))]
            )
            .unwrap()
            .as_bool());
        let children = dupe_obj.node().unwrap().children.clone();
        assert_eq!(children.len(), 2);
        let names: Vec<String> = children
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
        assert_eq!(names, vec!["First".to_string(), "Second".to_string()]);
        let first_owner = handle_of(children[0])
            .unwrap()
            .lock()
            .unwrap()
            .node()
            .unwrap()
            .owner;
        assert_eq!(first_owner, Some(dupe_id));
    }

    #[test]
    fn renamed_updates_the_parent_cache() {
        let _guard = lifecycle_serial();
        init_probe();
        let parent = probe("P");
        let child = probe("Old");
        {
            let mut parent_obj = parent.lock().unwrap();
            attach_child(&mut parent_obj, &child).unwrap();
            let mut child_obj = child.lock().unwrap();
            child_obj.set(
                "name",
                Variant::String(bodot_core::string::GString::from_utf8("New")),
            );
        }
        let mut parent_obj = parent.lock().unwrap();
        let found = parent_obj.call(
            "get_node",
            &[Variant::NodePath(bodot_core::node_path::NodePath::new(
                "New",
            ))],
        );
        assert_eq!(found.unwrap(), Variant::Object(id_of(&child)));
        let stale = parent_obj.call("get_node", &[Variant::NodePath(NodePath::new("Old"))]);
        assert!(stale.is_err(), "stale cached name must not resolve");
    }
}
