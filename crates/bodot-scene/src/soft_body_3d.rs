//! `SoftBody3D` (`scene/3d/soft_body_3d.cpp`) on top of the 3D soft-body
//! server.

use crate::mesh_3d::{init_mesh_3d_classes, MeshInstance3DState, MeshState};
use crate::physics_3d_nodes::global_transform_3d;
use crate::node::{ NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE,
    NOTIFICATION_PHYSICS_PROCESS,
};
use bodot_core::math::{Basis, Transform3D, Vector3};
use bodot_core::object::{
    class_db, method, method_with_defaults, property, register_class, ClassInfo, Object, ObjectDb,
    ObjectId,
};
use bodot_core::rid::Rid;
use bodot_core::variant::{Array, Dictionary, PackedInt32Array, PackedVector3Array, Variant, VariantType};
use std::collections::BTreeSet;

pub mod disable_mode {
    pub const DISABLED: i64 = 0;
    pub const STATIC: i64 = 1;
    pub const KINEMATIC: i64 = 2;
}

#[derive(Clone, Debug)]
pub struct SoftBody3DState {
    pub rid: Option<Rid>,
    pub total_mass: f32,
    pub simulation_precision: i64,
    pub pressure_coefficient: f32,
    pub drag_coefficient: f32,
    pub damping_coefficient: f32,
    pub linear_stiffness: f32,
    pub shrinking_factor: f32,
    pub layer: u32,
    pub mask: u32,
    pub ray_pickable: bool,
    pub disable_mode: i64,
    pub parent_collision_ignore: String,
    pub exceptions: Vec<u64>,
    pub pinned: BTreeSet<i64>,
}

impl Default for SoftBody3DState {
    fn default() -> Self {
        Self {
            rid: None,
            total_mass: 1.0,
            simulation_precision: 5,
            pressure_coefficient: 0.0,
            drag_coefficient: 0.0,
            damping_coefficient: 0.01,
            linear_stiffness: 0.5,
            shrinking_factor: 0.0,
            layer: 1,
            mask: 1,
            ray_pickable: true,
            disable_mode: disable_mode::DISABLED,
            parent_collision_ignore: String::new(),
            exceptions: Vec::new(),
            pinned: BTreeSet::new(),
        }
    }
}

fn soft_state(object: &Object) -> Option<&SoftBody3DState> {
    object.state::<SoftBody3DState>()
}

fn server_call(name: &str, args: &[Variant]) -> Variant {
    bodot_servers::physics_3d::call_method(name, args).unwrap_or(Variant::Nil)
}

/// Vertices and triangle indices of the instance's mesh surfaces, merged.
fn mesh_point_cloud(object: &Object) -> (Vec<Vector3>, Vec<i32>) {
    let Some(mesh) = object
        .state::<MeshInstance3DState>()
        .and_then(|state| state.mesh)
    else {
        return (Vec::new(), Vec::new());
    };
    let Some(handle) = ObjectDb::get(ObjectId::from_raw(mesh)) else {
        return (Vec::new(), Vec::new());
    };
    let state = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<MeshState>()
        .cloned();
    let Some(state) = state else {
        return (Vec::new(), Vec::new());
    };
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for surface in &state.surfaces {
        let base = vertices.len() as i32;
        vertices.extend(crate::mesh_3d::surface_vertices(surface));
        let surface_indices = crate::mesh_3d::surface_indices(surface);
        if surface_indices.is_empty() {
            for triangle in (0..vertices.len() as i32 - base).step_by(3) {
                indices.push(base + triangle);
            }
        } else {
            indices.extend(surface_indices.iter().map(|index| base + index));
        }
    }
    (vertices, indices)
}

fn upload_mesh(object: &Object) {
    let Some(rid) = soft_state(object).and_then(|state| state.rid) else {
        return;
    };
    let (vertices, indices) = mesh_point_cloud(object);
    if vertices.is_empty() {
        return;
    }
    let mesh = Dictionary::new();
    mesh.insert(
        Variant::String(bodot_core::string::GString::from_utf8("vertices")),
        Variant::PackedVector3Array(PackedVector3Array::from_slice(&vertices)),
    );
    mesh.insert(
        Variant::String(bodot_core::string::GString::from_utf8("indices")),
        Variant::PackedInt32Array(PackedInt32Array::from_slice(&indices)),
    );
    server_call("soft_body_set_mesh", &[Variant::Rid(rid), Variant::Dictionary(mesh)]);
}

fn push_scalars(object: &Object) {
    let Some(state) = soft_state(object) else {
        return;
    };
    let Some(rid) = state.rid else {
        return;
    };
    let scalars = [
        ("soft_body_set_total_mass", state.total_mass),
        ("soft_body_set_pressure_coefficient", state.pressure_coefficient),
        ("soft_body_set_drag_coefficient", state.drag_coefficient),
        ("soft_body_set_damping_coefficient", state.damping_coefficient),
        ("soft_body_set_linear_stiffness", state.linear_stiffness),
        ("soft_body_set_shrinking_factor", state.shrinking_factor),
    ];
    for (name, value) in scalars {
        server_call(name, &[Variant::Rid(rid), Variant::Float(value as f64)]);
    }
    server_call(
        "soft_body_set_simulation_precision",
        &[Variant::Rid(rid), Variant::Int(state.simulation_precision)],
    );
    server_call(
        "soft_body_set_collision_layer",
        &[Variant::Rid(rid), Variant::Int(state.layer as i64)],
    );
    server_call(
        "soft_body_set_collision_mask",
        &[Variant::Rid(rid), Variant::Int(state.mask as i64)],
    );
    server_call(
        "soft_body_set_ray_pickable",
        &[Variant::Rid(rid), Variant::Bool(state.ray_pickable)],
    );
    for pinned in &state.pinned {
        server_call(
            "soft_body_pin_point",
            &[Variant::Rid(rid), Variant::Int(*pinned), Variant::Bool(true)],
        );
    }
}

fn enter_soft_body(object: &mut Object) {
    if soft_state(object).and_then(|state| state.rid).is_some() {
        return;
    }
    let space = crate::scene_tree::default_3d_space();
    let rid = match server_call("soft_body_create", &[]) {
        Variant::Rid(rid) => rid,
        _ => return,
    };
    server_call(
        "soft_body_set_space",
        &[Variant::Rid(rid), Variant::Rid(space)],
    );
    // Entering the tree happens with the new parent locked, so only the local
    // transform may be read here; the physics tick composes the ancestors.
    let local = object
        .state::<crate::Node3DState>()
        .map(|state| state.transform)
        .unwrap_or(Transform3D::IDENTITY);
    server_call(
        "soft_body_set_transform",
        &[Variant::Rid(rid), Variant::Transform3D(local)],
    );
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.rid = Some(rid);
    }
    upload_mesh(object);
    push_scalars(object);
}

fn exit_soft_body(object: &mut Object) {
    let Some(rid) = soft_state(object).and_then(|state| state.rid) else {
        return;
    };
    server_call("free_rid", &[Variant::Rid(rid)]);
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.rid = None;
    }
}

fn sync_transform(object: &mut Object) {
    let Some(rid) = soft_state(object).and_then(|state| state.rid) else {
        return;
    };
    server_call(
        "soft_body_set_transform",
        &[
            Variant::Rid(rid),
            Variant::Transform3D(global_transform_3d(object)),
        ],
    );
}

fn m_set_point_pinned(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let pinned = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    let rid = soft_state(object).and_then(|state| state.rid);
    if let Some(rid) = rid {
        server_call(
            "soft_body_pin_point",
            &[Variant::Rid(rid), Variant::Int(index), Variant::Bool(pinned)],
        );
    }
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        if pinned {
            state.pinned.insert(index);
        } else {
            state.pinned.remove(&index);
        }
    }
    Ok(Variant::Nil)
}

fn m_is_point_pinned(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let pinned = soft_state(object)
        .map(|state| state.pinned.contains(&index))
        .unwrap_or(false);
    Ok(Variant::Bool(pinned))
}

fn m_get_point_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let rid = soft_state(object).and_then(|state| state.rid);
    let origin = rid
        .map(|rid| {
            match server_call(
                "soft_body_get_point_global_position",
                &[Variant::Rid(rid), Variant::Int(index)],
            ) {
                Variant::Vector3(position) => position,
                _ => Vector3::ZERO,
            }
        })
        .unwrap_or(Vector3::ZERO);
    // A point cloud has no per-point orientation; the transform carries the
    // point's world position with an identity basis.
    Ok(Variant::Transform3D(Transform3D::new(Basis::IDENTITY, origin)))
}

fn m_get_physics_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        soft_state(object).and_then(|state| state.rid).unwrap_or(Rid::none()),
    ))
}

fn m_add_collision_exception_with(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let Some(Variant::Object(other)) = args.first() else {
        return Ok(Variant::Nil);
    };
    let other_rid = ObjectDb::get(ObjectId::from_raw(*other))
        .and_then(|handle| handle.lock().unwrap_or_else(|e| e.into_inner()).call("get_rid", &[]).ok());
    let Some(Variant::Rid(other_rid)) = other_rid else {
        return Ok(Variant::Nil);
    };
    if let Some(rid) = soft_state(object).and_then(|state| state.rid) {
        server_call(
            "soft_body_add_collision_exception",
            &[Variant::Rid(rid), Variant::Rid(other_rid)],
        );
    }
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        if !state.exceptions.contains(other) {
            state.exceptions.push(*other);
        }
    }
    Ok(Variant::Nil)
}

fn m_remove_collision_exception_with(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let Some(Variant::Object(other)) = args.first() else {
        return Ok(Variant::Nil);
    };
    let other_rid = ObjectDb::get(ObjectId::from_raw(*other))
        .and_then(|handle| handle.lock().unwrap_or_else(|e| e.into_inner()).call("get_rid", &[]).ok());
    let Some(Variant::Rid(other_rid)) = other_rid else {
        return Ok(Variant::Nil);
    };
    if let Some(rid) = soft_state(object).and_then(|state| state.rid) {
        server_call(
            "soft_body_remove_collision_exception",
            &[Variant::Rid(rid), Variant::Rid(other_rid)],
        );
    }
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.exceptions.retain(|id| id != other);
    }
    Ok(Variant::Nil)
}

fn m_get_collision_exceptions(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let result = Array::new();
    if let Some(state) = soft_state(object) {
        for id in &state.exceptions {
            result.push_back(Variant::Object(*id));
        }
    }
    Ok(Variant::Array(result))
}

fn bit_value(layer: u32, bit: i64) -> bool {
    bit > 0 && bit <= 32 && layer & (1 << (bit - 1)) != 0
}

fn set_bit(layer: &mut u32, bit: i64, value: bool) {
    if bit <= 0 || bit > 32 {
        return;
    }
    if value {
        *layer |= 1 << (bit - 1);
    } else {
        *layer &= !(1 << (bit - 1));
    }
}

fn m_get_collision_layer_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Bool(
        soft_state(object)
            .map(|state| bit_value(state.layer, bit))
            .unwrap_or(false),
    ))
}

fn m_set_collision_layer_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = args.first().map(|value| value.as_int()).unwrap_or(0);
    let value = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        set_bit(&mut state.layer, bit, value);
        let layer = state.layer;
        if let Some(rid) = state.rid {
            server_call(
                "soft_body_set_collision_layer",
                &[Variant::Rid(rid), Variant::Int(layer as i64)],
            );
        }
    }
    Ok(Variant::Nil)
}

fn m_get_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Bool(
        soft_state(object)
            .map(|state| bit_value(state.mask, bit))
            .unwrap_or(false),
    ))
}

fn m_set_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = args.first().map(|value| value.as_int()).unwrap_or(0);
    let value = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        set_bit(&mut state.mask, bit, value);
        let mask = state.mask;
        if let Some(rid) = state.rid {
            server_call(
                "soft_body_set_collision_mask",
                &[Variant::Rid(rid), Variant::Int(mask as i64)],
            );
        }
    }
    Ok(Variant::Nil)
}

fn m_apply_central_force(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::Vector3(force)) = args.first() else {
        return Ok(Variant::Nil);
    };
    if let Some(rid) = soft_state(object).and_then(|state| state.rid) {
        server_call(
            "soft_body_apply_central_force",
            &[Variant::Rid(rid), Variant::Vector3(*force)],
        );
    }
    Ok(Variant::Nil)
}

fn m_apply_central_impulse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::Vector3(impulse)) = args.first() else {
        return Ok(Variant::Nil);
    };
    if let Some(rid) = soft_state(object).and_then(|state| state.rid) {
        server_call(
            "soft_body_apply_central_impulse",
            &[Variant::Rid(rid), Variant::Vector3(*impulse)],
        );
    }
    Ok(Variant::Nil)
}

fn m_apply_point_force(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let Some(Variant::Vector3(force)) = args.get(1) else {
        return Ok(Variant::Nil);
    };
    if let Some(rid) = soft_state(object).and_then(|state| state.rid) {
        server_call(
            "soft_body_apply_point_force",
            &[Variant::Rid(rid), Variant::Int(index), Variant::Vector3(*force)],
        );
    }
    Ok(Variant::Nil)
}

fn m_apply_point_impulse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let Some(Variant::Vector3(impulse)) = args.get(1) else {
        return Ok(Variant::Nil);
    };
    if let Some(rid) = soft_state(object).and_then(|state| state.rid) {
        server_call(
            "soft_body_apply_point_impulse",
            &[Variant::Rid(rid), Variant::Int(index), Variant::Vector3(*impulse)],
        );
    }
    Ok(Variant::Nil)
}

fn notify(object: &mut Object, what: i32) {
    match what {
        NOTIFICATION_ENTER_TREE => enter_soft_body(object),
        NOTIFICATION_EXIT_TREE => exit_soft_body(object),
        NOTIFICATION_PHYSICS_PROCESS => sync_transform(object),
        _ => {}
    }
}

fn m_get_point_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let (vertices, _) = mesh_point_cloud(object);
    Ok(Variant::Int(vertices.len() as i64))
}

macro_rules! float_property {
    ($getter:ident, $setter:ident, $name:literal, $field:ident, $default:expr) => {
        fn $getter(object: &Object) -> Variant {
            Variant::Float(
                soft_state(object)
                    .map(|state| state.$field as f64)
                    .unwrap_or($default as f64),
            )
        }

        fn $setter(object: &mut Object, value: Variant) {
            let value = value.as_float() as f32;
            if let Some(state) = object.state_mut::<SoftBody3DState>() {
                state.$field = value;
                if let Some(rid) = state.rid {
                    let call = match $name {
                        "total_mass" => "soft_body_set_total_mass",
                        "pressure_coefficient" => "soft_body_set_pressure_coefficient",
                        "drag_coefficient" => "soft_body_set_drag_coefficient",
                        "damping_coefficient" => "soft_body_set_damping_coefficient",
                        "linear_stiffness" => "soft_body_set_linear_stiffness",
                        "shrinking_factor" => "soft_body_set_shrinking_factor",
                        _ => "",
                    };
                    if !call.is_empty() {
                        server_call(call, &[Variant::Rid(rid), Variant::Float(value as f64)]);
                    }
                }
            }
        }
    };
}

float_property!(g_total_mass, s_total_mass, "total_mass", total_mass, 1.0);
float_property!(g_pressure, s_pressure, "pressure_coefficient", pressure_coefficient, 0.0);
float_property!(g_drag, s_drag, "drag_coefficient", drag_coefficient, 0.0);
float_property!(g_damping, s_damping, "damping_coefficient", damping_coefficient, 0.01);
float_property!(g_stiffness, s_stiffness, "linear_stiffness", linear_stiffness, 0.5);
float_property!(g_shrinking, s_shrinking, "shrinking_factor", shrinking_factor, 0.0);

fn g_layer(object: &Object) -> Variant {
    Variant::Int(soft_state(object).map(|state| state.layer).unwrap_or(1) as i64)
}

fn s_layer(object: &mut Object, value: Variant) {
    let layer = value.as_int().max(0) as u32;
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.layer = layer;
        if let Some(rid) = state.rid {
            server_call(
                "soft_body_set_collision_layer",
                &[Variant::Rid(rid), Variant::Int(layer as i64)],
            );
        }
    }
}

fn g_mask(object: &Object) -> Variant {
    Variant::Int(soft_state(object).map(|state| state.mask).unwrap_or(1) as i64)
}

fn s_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int().max(0) as u32;
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.mask = mask;
        if let Some(rid) = state.rid {
            server_call(
                "soft_body_set_collision_mask",
                &[Variant::Rid(rid), Variant::Int(mask as i64)],
            );
        }
    }
}

fn g_precision(object: &Object) -> Variant {
    Variant::Int(
        soft_state(object)
            .map(|state| state.simulation_precision)
            .unwrap_or(5),
    )
}

fn s_precision(object: &mut Object, value: Variant) {
    let precision = value.as_int();
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.simulation_precision = precision;
        if let Some(rid) = state.rid {
            server_call(
                "soft_body_set_simulation_precision",
                &[Variant::Rid(rid), Variant::Int(precision)],
            );
        }
    }
}

fn g_disable_mode(object: &Object) -> Variant {
    Variant::Int(
        soft_state(object)
            .map(|state| state.disable_mode)
            .unwrap_or(disable_mode::DISABLED),
    )
}

fn s_disable_mode(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.disable_mode = value.as_int();
    }
}

fn g_ray_pickable(object: &Object) -> Variant {
    Variant::Bool(
        soft_state(object)
            .map(|state| state.ray_pickable)
            .unwrap_or(true),
    )
}

fn s_ray_pickable(object: &mut Object, value: Variant) {
    let pickable = value.as_bool();
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.ray_pickable = pickable;
        if let Some(rid) = state.rid {
            server_call(
                "soft_body_set_ray_pickable",
                &[Variant::Rid(rid), Variant::Bool(pickable)],
            );
        }
    }
}

fn g_parent_ignore(object: &Object) -> Variant {
    Variant::String(bodot_core::string::GString::from_utf8(
        soft_state(object)
            .map(|state| state.parent_collision_ignore.as_str())
            .unwrap_or(""),
    ))
}

fn s_parent_ignore(object: &mut Object, value: Variant) {
    let path = match value {
        Variant::String(path) => path.to_string(),
        Variant::NodePath(path) => path.to_string(),
        _ => String::new(),
    };
    if let Some(state) = object.state_mut::<SoftBody3DState>() {
        state.parent_collision_ignore = path;
    }
}

fn g_point_count(object: &Object) -> Variant {
    let (vertices, _) = mesh_point_cloud(object);
    let _ = vertices;
    Variant::Int(point_count(object) as i64)
}

fn point_count(object: &Object) -> usize {
    mesh_point_cloud(object).0.len()
}

pub fn init_soft_body_3d_classes() {
    init_mesh_3d_classes();
    if class_db().class_exists("SoftBody3D") {
        return;
    }
    register_class(
        ClassInfo::new("SoftBody3D", Some("MeshInstance3D"))
            .constructor(|| Box::new(SoftBody3DState::default()))
            .notification_handler(notify)
            .method(method_with_defaults(
                "set_point_pinned",
                &[
                    ("point_index", VariantType::Int),
                    ("pinned", VariantType::Bool),
                    ("attach", VariantType::Bool),
                ],
                &[Variant::Bool(true)],
                VariantType::Nil,
                m_set_point_pinned,
            ))
            .method(method(
                "is_point_pinned",
                &[("point_index", VariantType::Int)],
                VariantType::Bool,
                m_is_point_pinned,
            ))
            .method(method(
                "get_point_transform",
                &[("point_index", VariantType::Int)],
                VariantType::Transform3D,
                m_get_point_transform,
            ))
            .method(method("get_point_count", &[], VariantType::Int, m_get_point_count))
            .method(method("get_physics_rid", &[], VariantType::Rid, m_get_physics_rid))
            .method(method(
                "add_collision_exception_with",
                &[("body", VariantType::Object)],
                VariantType::Nil,
                m_add_collision_exception_with,
            ))
            .method(method(
                "remove_collision_exception_with",
                &[("body", VariantType::Object)],
                VariantType::Nil,
                m_remove_collision_exception_with,
            ))
            .method(method(
                "get_collision_exceptions",
                &[],
                VariantType::Array,
                m_get_collision_exceptions,
            ))
            .method(method(
                "set_collision_layer_value",
                &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
                VariantType::Nil,
                m_set_collision_layer_value,
            ))
            .method(method(
                "get_collision_layer_value",
                &[("layer_number", VariantType::Int)],
                VariantType::Bool,
                m_get_collision_layer_value,
            ))
            .method(method(
                "set_collision_mask_value",
                &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
                VariantType::Nil,
                m_set_collision_mask_value,
            ))
            .method(method(
                "get_collision_mask_value",
                &[("layer_number", VariantType::Int)],
                VariantType::Bool,
                m_get_collision_mask_value,
            ))
            .method(method(
                "apply_central_force",
                &[("force", VariantType::Vector3)],
                VariantType::Nil,
                m_apply_central_force,
            ))
            .method(method(
                "apply_central_impulse",
                &[("impulse", VariantType::Vector3)],
                VariantType::Nil,
                m_apply_central_impulse,
            ))
            .method(method(
                "apply_force",
                &[("point_index", VariantType::Int), ("force", VariantType::Vector3)],
                VariantType::Nil,
                m_apply_point_force,
            ))
            .method(method(
                "apply_impulse",
                &[("point_index", VariantType::Int), ("impulse", VariantType::Vector3)],
                VariantType::Nil,
                m_apply_point_impulse,
            ))
            .property(property("total_mass", VariantType::Float, g_total_mass, s_total_mass))
            .property(property(
                "pressure_coefficient",
                VariantType::Float,
                g_pressure,
                s_pressure,
            ))
            .property(property("drag_coefficient", VariantType::Float, g_drag, s_drag))
            .property(property(
                "damping_coefficient",
                VariantType::Float,
                g_damping,
                s_damping,
            ))
            .property(property(
                "linear_stiffness",
                VariantType::Float,
                g_stiffness,
                s_stiffness,
            ))
            .property(property(
                "shrinking_factor",
                VariantType::Float,
                g_shrinking,
                s_shrinking,
            ))
            .property(property("collision_layer", VariantType::Int, g_layer, s_layer))
            .property(property("collision_mask", VariantType::Int, g_mask, s_mask))
            .property(property(
                "simulation_precision",
                VariantType::Int,
                g_precision,
                s_precision,
            ))
            .property(property(
                "disable_mode",
                VariantType::Int,
                g_disable_mode,
                s_disable_mode,
            ))
            .property(property("ray_pickable", VariantType::Bool, g_ray_pickable, s_ray_pickable))
            .property(property(
                "parent_collision_ignore",
                VariantType::NodePath,
                g_parent_ignore,
                s_parent_ignore,
            ))
            .property(property("point_count", VariantType::Int, g_point_count, |_, _| {})),
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::make_node;
    use bodot_core::object::{Object, ObjectHandle};

    fn setup() -> (std::sync::MutexGuard<'static, ()>, ObjectHandle) {
        let guard = crate::test_serial();
        init_soft_body_3d_classes();
        bodot_servers::physics_3d::reset_physics_server_3d();
        (guard, crate::scene_tree::create_scene_tree().unwrap())
    }

    fn root_of(tree: &ObjectHandle) -> ObjectHandle {
        let id = tree
            .lock()
            .unwrap()
            .state::<crate::SceneTreeState>()
            .unwrap()
            .root;
        crate::node::handle_of(id).unwrap()
    }

    fn quad_mesh() -> ObjectHandle {
        let mut vertices = PackedVector3Array::new();
        for (x, z) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            vertices.push_back(Vector3::new(x, 0.0, z));
        }
        let mut indices = PackedInt32Array::new();
        for index in [0, 1, 2, 0, 2, 3] {
            indices.push_back(index);
        }
        let arrays = Dictionary::new();
        arrays.insert(
            Variant::String(bodot_core::string::GString::from_utf8("vertices")),
            Variant::PackedVector3Array(vertices),
        );
        arrays.insert(
            Variant::String(bodot_core::string::GString::from_utf8("index")),
            Variant::PackedInt32Array(indices),
        );
        let mesh = Object::new("ArrayMesh").unwrap();
        mesh.lock()
            .unwrap()
            .call("add_surface_from_arrays", &[Variant::Dictionary(arrays)])
            .unwrap();
        mesh
    }

    #[test]
    fn soft_body_node_pins_and_falls() {
        let (_guard, tree) = setup();
        let mesh = quad_mesh();
        let body = make_node("SoftBody3D", "Cloth").unwrap();
        {
            let mut object = body.lock().unwrap();
            object.set(
                "mesh",
                Variant::Object(mesh.lock().unwrap().get_instance_id().get_id()),
            );
            if let Some(state) = object.state_mut::<crate::Node3DState>() {
                state.transform = Transform3D::new(Basis::IDENTITY, Vector3::new(0.0, 5.0, 0.0));
            }
        }
        {
            let root_handle = root_of(&tree);
            let mut root = root_handle.lock().unwrap();
            crate::node::attach_child(&mut root, &body).unwrap();
        }
        let rid = {
            let mut object = body.lock().unwrap();
            assert_eq!(object.call("get_point_count", &[]).unwrap(), Variant::Int(4));
            object
                .call("set_point_pinned", &[Variant::Int(0), Variant::Bool(true)])
                .unwrap();
            assert_eq!(
                object.call("is_point_pinned", &[Variant::Int(0)]).unwrap(),
                Variant::Bool(true)
            );
            match object.call("get_physics_rid", &[]).unwrap() {
                Variant::Rid(rid) => rid,
                other => panic!("expected a RID, got {other:?}"),
            }
        };
        assert!(bodot_servers::physics_3d::soft_body_snapshot(rid).is_some());

        for _ in 0..30 {
            bodot_servers::physics_3d::step(1.0 / 60.0);
        }
        let pinned = match bodot_servers::physics_3d::call_method(
            "soft_body_get_point_global_position",
            &[Variant::Rid(rid), Variant::Int(0)],
        )
        .unwrap()
        {
            Variant::Vector3(position) => position,
            other => panic!("expected a position, got {other:?}"),
        };
        let free = match bodot_servers::physics_3d::call_method(
            "soft_body_get_point_global_position",
            &[Variant::Rid(rid), Variant::Int(2)],
        )
        .unwrap()
        {
            Variant::Vector3(position) => position,
            other => panic!("expected a position, got {other:?}"),
        };
        assert!((pinned.y - 5.0).abs() < 1e-3, "pinned point moved: {pinned:?}");
        assert!(free.y < 4.9, "free point did not fall: {free:?}");
        let Variant::Transform3D(transform) = body
            .lock()
            .unwrap()
            .call("get_point_transform", &[Variant::Int(2)])
            .unwrap()
        else {
            panic!("expected a transform");
        };
        assert!((transform.origin.y - free.y).abs() < 1e-4);

        // Leaving the tree frees the server body.
        {
            let root_handle = root_of(&tree);
            let mut root = root_handle.lock().unwrap();
            crate::node::remove_child_handle(&mut root, &body);
        }
        assert!(bodot_servers::physics_3d::soft_body_snapshot(rid).is_none());
    }
}
