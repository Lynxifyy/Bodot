//! `Mesh`, `ArrayMesh` and `MeshInstance3D` (`scene/resources/mesh.cpp`,
//! `scene/3d/mesh_instance_3d.cpp`).
//!
//! Surfaces are stored as the array dictionaries the engine's surface format
//! uses (`vertices`, `normals`, `index`, ...), so `.tscn`/`.tres` data and the
//! `surface_get_arrays` contract match upstream. Drawing is the renderer's job;
//! these classes only own the data.

use crate::node::{attach_child, make_node};
use crate::node_3d::Node3DState;
use crate::shape_3d::init_shape_3d_classes;
use bodot_core::math::{Aabb, Vector3};
use bodot_core::object::{
    class_db, method, method_with_defaults, property, register_class, ClassInfo, Object,
    PropertyDef, PropertyInfo,
};
use bodot_core::object::NodeData;
use bodot_core::variant::{
    Array, Dictionary, PackedInt32Array, PackedVector3Array, Variant, VariantType,
};
use bodot_core::string::GString;

pub mod primitive_type {
    pub const POINTS: i64 = 0;
    pub const LINES: i64 = 1;
    pub const LINE_STRIP: i64 = 2;
    pub const TRIANGLES: i64 = 3;
    pub const TRIANGLE_STRIP: i64 = 4;
}

#[derive(Clone, Debug, Default)]
pub struct MeshSurface {
    pub arrays: Dictionary,
    pub name: String,
    pub material: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct MeshState {
    pub surfaces: Vec<MeshSurface>,
    pub blend_shapes: Vec<String>,
    pub blend_shape_mode: i64,
    pub custom_aabb: Option<Aabb>,
    pub lightmap_size_hint: (i32, i32),
}

fn object_id(handle: &bodot_core::object::ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get_instance_id()
        .get_id()
}

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

fn array_vertices(arrays: &Dictionary) -> Vec<Vector3> {
    match arrays.get(&key("vertices")) {
        Some(Variant::PackedVector3Array(vertices)) => vertices.as_slice().to_vec(),
        _ => Vec::new(),
    }
}

fn array_indices(arrays: &Dictionary) -> Vec<i32> {
    match arrays.get(&key("index")) {
        Some(Variant::PackedInt32Array(indices)) => indices.as_slice().to_vec(),
        _ => Vec::new(),
    }
}

pub fn surface_vertices(surface: &MeshSurface) -> Vec<Vector3> {
    array_vertices(&surface.arrays)
}

pub fn surface_indices(surface: &MeshSurface) -> Vec<i32> {
    array_indices(&surface.arrays)
}

pub fn surface_primitive(surface: &MeshSurface) -> i64 {
    match surface.arrays.get(&key("primitive")) {
        Some(Variant::Int(primitive)) => primitive,
        _ => primitive_type::TRIANGLES,
    }
}

pub(crate) fn mesh_aabb(state: &MeshState) -> Aabb {
    if let Some(aabb) = state.custom_aabb {
        return aabb;
    }
    let mut min = Vector3::splat(f32::INFINITY);
    let mut max = Vector3::splat(f32::NEG_INFINITY);
    let mut any = false;
    for surface in &state.surfaces {
        for vertex in surface_vertices(surface) {
            any = true;
            min = Vector3::new(min.x.min(vertex.x), min.y.min(vertex.y), min.z.min(vertex.z));
            max = Vector3::new(max.x.max(vertex.x), max.y.max(vertex.y), max.z.max(vertex.z));
        }
    }
    if !any {
        return Aabb::new(Vector3::ZERO, Vector3::ZERO);
    }
    Aabb::new(min, max - min)
}

/// Faces (three vertices per triangle) of every triangle surface.
fn mesh_faces(state: &MeshState) -> Vec<Vector3> {
    let mut faces = Vec::new();
    for surface in &state.surfaces {
        if surface_primitive(surface) != primitive_type::TRIANGLES {
            continue;
        }
        let vertices = surface_vertices(surface);
        let indices = surface_indices(surface);
        if indices.is_empty() {
            faces.extend(vertices);
            continue;
        }
        for index in indices {
            if let Some(vertex) = vertices.get(index.max(0) as usize) {
                faces.push(*vertex);
            }
        }
    }
    faces
}

fn mesh_state(object: &Object) -> Option<&MeshState> {
    object.state::<MeshState>()
}

// ---------------------------------------------------------------- Mesh base

fn m_mesh_get_surface_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        mesh_state(object).map(|state| state.surfaces.len()).unwrap_or(0) as i64,
    ))
}

fn m_mesh_surface_get_arrays(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let arrays = mesh_state(object)
        .and_then(|state| state.surfaces.get(index))
        .map(|surface| Variant::Dictionary(surface.arrays.clone()))
        .unwrap_or(Variant::Nil);
    Ok(arrays)
}

fn m_mesh_surface_get_blend_shape_arrays(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let count = mesh_state(object)
        .and_then(|state| state.surfaces.get(index))
        .map(|surface| surface.name.len().min(1))
        .unwrap_or(0);
    let result = Array::new();
    for _ in 0..count {
        result.push_back(Variant::Nil);
    }
    Ok(Variant::Array(result))
}

fn m_mesh_surface_get_material(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let material = mesh_state(object)
        .and_then(|state| state.surfaces.get(index))
        .and_then(|surface| surface.material)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil);
    Ok(material)
}

fn m_mesh_surface_set_material(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let material = match args.get(1) {
        Some(Variant::Object(id)) if *id != 0 => Some(*id),
        _ => None,
    };
    if let Some(state) = object.state_mut::<MeshState>() {
        if let Some(surface) = state.surfaces.get_mut(index) {
            surface.material = material;
        }
    }
    Ok(Variant::Nil)
}

fn m_mesh_get_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Aabb(
        mesh_state(object).map(mesh_aabb).unwrap_or(Aabb::new(Vector3::ZERO, Vector3::ZERO)),
    ))
}

fn m_mesh_get_faces(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let faces = mesh_state(object).map(mesh_faces).unwrap_or_default();
    Ok(Variant::PackedVector3Array(PackedVector3Array::from_slice(
        &faces,
    )))
}

fn m_mesh_create_trimesh_shape(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    init_shape_3d_classes();
    let faces = mesh_state(object).map(mesh_faces).unwrap_or_default();
    let handle = class_db()
        .instantiate("ConcavePolygonShape3D")
        .ok_or("ConcavePolygonShape3D is not registered")?;
    {
        let mut shape = handle.lock().unwrap_or_else(|e| e.into_inner());
        shape.set(
            "faces",
            Variant::PackedVector3Array(PackedVector3Array::from_slice(&faces)),
        );
    }
    Ok(Variant::Object(object_id(&handle)))
}

fn m_mesh_create_convex_shape(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    init_shape_3d_classes();
    let faces = mesh_state(object).map(mesh_faces).unwrap_or_default();
    let handle = class_db()
        .instantiate("ConvexPolygonShape3D")
        .ok_or("ConvexPolygonShape3D is not registered")?;
    {
        let mut shape = handle.lock().unwrap_or_else(|e| e.into_inner());
        shape.set(
            "points",
            Variant::PackedVector3Array(PackedVector3Array::from_slice(&faces)),
        );
    }
    Ok(Variant::Object(object_id(&handle)))
}

fn m_mesh_create_placeholder(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let surfaces = mesh_state(object)
        .map(|state| state.surfaces.clone())
        .unwrap_or_default();
    let handle = class_db()
        .instantiate("ArrayMesh")
        .ok_or("ArrayMesh is not registered")?;
    if let Some(state) = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state_mut::<MeshState>()
    {
        state.surfaces = surfaces;
    }
    Ok(Variant::Object(object_id(&handle)))
}

fn m_mesh_generate_triangle_mesh(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // A `TriangleMesh` is the baked collision form; the mesh itself is the data.
    Ok(Variant::Object(object.get_instance_id().get_id()))
}

fn m_mesh_create_outline(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let _margin = args.first().map(|value| value.as_float()).unwrap_or(0.04);
    let surfaces = mesh_state(object)
        .map(|state| state.surfaces.clone())
        .unwrap_or_default();
    let handle = class_db()
        .instantiate("ArrayMesh")
        .ok_or("ArrayMesh is not registered")?;
    if let Some(state) = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state_mut::<MeshState>()
    {
        state.surfaces = surfaces;
    }
    Ok(Variant::Object(object_id(&handle)))
}

fn g_lightmap_size_hint(object: &Object) -> Variant {
    let (x, y) = mesh_state(object)
        .map(|state| state.lightmap_size_hint)
        .unwrap_or((0, 0));
    Variant::Vector2i(bodot_core::math::Vector2i::new(x, y))
}

fn s_lightmap_size_hint(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<MeshState>() {
        let (x, y) = match value {
            Variant::Vector2i(vector) => (vector.x, vector.y),
            _ => (0, 0),
        };
        state.lightmap_size_hint = (x, y);
    }
}

// -------------------------------------------------------------- ArrayMesh

fn m_arraymesh_add_surface_from_arrays(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let arrays = match args.first() {
        Some(Variant::Dictionary(arrays)) => arrays.clone(),
        _ => Dictionary::new(),
    };
    let Some(state) = object.state_mut::<MeshState>() else {
        return Ok(Variant::Int(-1));
    };
    state.surfaces.push(MeshSurface {
        arrays,
        name: String::new(),
        material: None,
    });
    Ok(Variant::Int(state.surfaces.len() as i64 - 1))
}

fn m_arraymesh_clear_surfaces(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<MeshState>() {
        state.surfaces.clear();
    }
    Ok(Variant::Nil)
}

fn m_arraymesh_surface_remove(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    if let Some(state) = object.state_mut::<MeshState>() {
        if index < state.surfaces.len() {
            state.surfaces.remove(index);
        }
    }
    Ok(Variant::Nil)
}

fn surface_index(object: &Object, args: &[Variant]) -> Option<usize> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let state = mesh_state(object)?;
    (index < state.surfaces.len()).then_some(index)
}

fn m_arraymesh_surface_get_array_len(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let len = surface_index(object, args)
        .map(|index| surface_vertices(&object.state::<MeshState>().unwrap().surfaces[index]).len())
        .unwrap_or(0);
    Ok(Variant::Int(len as i64))
}

fn m_arraymesh_surface_get_array_index_len(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let len = surface_index(object, args)
        .map(|index| surface_indices(&object.state::<MeshState>().unwrap().surfaces[index]).len())
        .unwrap_or(0);
    Ok(Variant::Int(len as i64))
}

fn m_arraymesh_surface_get_format(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let format = surface_index(object, args)
        .and_then(|index| {
            object.state::<MeshState>().unwrap().surfaces[index]
                .arrays
                .get(&key("format"))
        })
        .map(|value| value.as_int())
        .unwrap_or(0);
    Ok(Variant::Int(format))
}

fn m_arraymesh_surface_get_primitive_type(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let primitive = surface_index(object, args)
        .map(|index| surface_primitive(&object.state::<MeshState>().unwrap().surfaces[index]))
        .unwrap_or(primitive_type::TRIANGLES);
    Ok(Variant::Int(primitive))
}

fn m_arraymesh_surface_get_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = surface_index(object, args)
        .map(|index| object.state::<MeshState>().unwrap().surfaces[index].name.clone())
        .unwrap_or_default();
    Ok(Variant::String(GString::from_utf8(&name)))
}

fn m_arraymesh_surface_set_name(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(index) = surface_index(object, args) else {
        return Ok(Variant::Nil);
    };
    let name = match args.get(1) {
        Some(Variant::String(name)) => name.to_string(),
        _ => String::new(),
    };
    if let Some(state) = object.state_mut::<MeshState>() {
        state.surfaces[index].name = name;
    }
    Ok(Variant::Nil)
}

fn m_arraymesh_surface_find_by_name(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let name = match args.first() {
        Some(Variant::String(name)) => name.to_string(),
        _ => return Ok(Variant::Int(-1)),
    };
    let found = mesh_state(object)
        .and_then(|state| state.surfaces.iter().position(|surface| surface.name == name))
        .map(|index| index as i64)
        .unwrap_or(-1);
    Ok(Variant::Int(found))
}

fn m_arraymesh_add_blend_shape(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = match args.first() {
        Some(Variant::String(name)) => name.to_string(),
        _ => String::new(),
    };
    if let Some(state) = object.state_mut::<MeshState>() {
        state.blend_shapes.push(name);
    }
    Ok(Variant::Nil)
}

fn m_arraymesh_clear_blend_shapes(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<MeshState>() {
        state.blend_shapes.clear();
    }
    Ok(Variant::Nil)
}

fn m_arraymesh_get_blend_shape_count(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        mesh_state(object).map(|state| state.blend_shapes.len()).unwrap_or(0) as i64,
    ))
}

fn m_arraymesh_get_blend_shape_name(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let name = mesh_state(object)
        .and_then(|state| state.blend_shapes.get(index))
        .cloned()
        .unwrap_or_default();
    Ok(Variant::String(GString::from_utf8(&name)))
}

fn m_arraymesh_set_blend_shape_name(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let name = match args.get(1) {
        Some(Variant::String(name)) => name.to_string(),
        _ => String::new(),
    };
    if let Some(state) = object.state_mut::<MeshState>() {
        if let Some(slot) = state.blend_shapes.get_mut(index) {
            *slot = name;
        }
    }
    Ok(Variant::Nil)
}

fn m_arraymesh_lightmap_unwrap(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_arraymesh_regen_normal_maps(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_arraymesh_surface_update_region(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn g_blend_shape_mode(object: &Object) -> Variant {
    Variant::Int(mesh_state(object).map(|state| state.blend_shape_mode).unwrap_or(0))
}

fn s_blend_shape_mode(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<MeshState>() {
        state.blend_shape_mode = value.as_int();
    }
}

fn g_custom_aabb(object: &Object) -> Variant {
    Variant::Aabb(
        mesh_state(object)
            .and_then(|state| state.custom_aabb)
            .unwrap_or(Aabb::new(Vector3::ZERO, Vector3::ZERO)),
    )
}

fn s_custom_aabb(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<MeshState>() {
        state.custom_aabb = match value {
            Variant::Aabb(aabb) if aabb.size != Vector3::ZERO => Some(aabb),
            _ => None,
        };
    }
}

fn g_shadow_mesh(object: &Object) -> Variant {
    let _ = object;
    Variant::Nil
}

fn s_shadow_mesh(_object: &mut Object, _value: Variant) {}

// --------------------------------------------------------- MeshInstance3D

#[derive(Clone, Debug, Default)]
pub struct MeshInstance3DState {
    pub mesh: Option<u64>,
    pub skeleton: Option<u64>,
    pub skin: Option<u64>,
    pub surface_overrides: Vec<Option<u64>>,
    pub blend_shape_values: Vec<f32>,
}

fn mesh_instance_state(object: &Object) -> Option<&MeshInstance3DState> {
    object.state::<MeshInstance3DState>()
}

/// Surface list of the instance's mesh, read through the object registry.
fn instance_mesh_state(object: &Object) -> Option<MeshState> {
    let mesh = mesh_instance_state(object)?.mesh?;
    let handle = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(mesh))?;
    let state = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<MeshState>()
        .cloned();
    state
}

fn g_mesh(object: &Object) -> Variant {
    mesh_instance_state(object)
        .and_then(|state| state.mesh)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil)
}

fn s_mesh(object: &mut Object, value: Variant) {
    let mesh = match value {
        Variant::Object(id) if id != 0 => Some(id),
        _ => None,
    };
    if let Some(state) = object.state_mut::<MeshInstance3DState>() {
        state.mesh = mesh;
    }
}

fn g_skeleton(object: &Object) -> Variant {
    mesh_instance_state(object)
        .and_then(|state| state.skeleton)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil)
}

fn s_skeleton(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<MeshInstance3DState>() {
        state.skeleton = match value {
            Variant::Object(id) if id != 0 => Some(id),
            _ => None,
        };
    }
}

fn g_skin(object: &Object) -> Variant {
    mesh_instance_state(object)
        .and_then(|state| state.skin)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil)
}

fn s_skin(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<MeshInstance3DState>() {
        state.skin = match value {
            Variant::Object(id) if id != 0 => Some(id),
            _ => None,
        };
    }
}

fn m_mesh_instance_surface_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        instance_mesh_state(object)
            .map(|state| state.surfaces.len())
            .unwrap_or(0) as i64,
    ))
}

fn m_mesh_instance_get_surface_override_material(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let material = mesh_instance_state(object)
        .and_then(|state| state.surface_overrides.get(index).copied().flatten())
        .map(Variant::Object)
        .unwrap_or(Variant::Nil);
    Ok(material)
}

fn m_mesh_instance_set_surface_override_material(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let material = match args.get(1) {
        Some(Variant::Object(id)) if *id != 0 => Some(*id),
        _ => None,
    };
    if let Some(state) = object.state_mut::<MeshInstance3DState>() {
        if state.surface_overrides.len() <= index {
            state.surface_overrides.resize(index + 1, None);
        }
        state.surface_overrides[index] = material;
    }
    Ok(Variant::Nil)
}

fn m_mesh_instance_get_active_material(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let override_material = mesh_instance_state(object)
        .and_then(|state| state.surface_overrides.get(index).copied().flatten());
    if let Some(material) = override_material {
        return Ok(Variant::Object(material));
    }
    let material = instance_mesh_state(object)
        .and_then(|state| state.surfaces.get(index).and_then(|surface| surface.material))
        .map(Variant::Object)
        .unwrap_or(Variant::Nil);
    Ok(material)
}

fn m_mesh_instance_get_blend_shape_count(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        instance_mesh_state(object)
            .map(|state| state.blend_shapes.len())
            .unwrap_or(0) as i64,
    ))
}

fn m_mesh_instance_get_blend_shape_value(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let value = mesh_instance_state(object)
        .and_then(|state| state.blend_shape_values.get(index).copied())
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_mesh_instance_set_blend_shape_value(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as usize;
    let value = args.get(1).map(|value| value.as_float() as f32).unwrap_or(0.0);
    if let Some(state) = object.state_mut::<MeshInstance3DState>() {
        if state.blend_shape_values.len() <= index {
            state.blend_shape_values.resize(index + 1, 0.0);
        }
        state.blend_shape_values[index] = value;
    }
    Ok(Variant::Nil)
}

fn m_mesh_instance_find_blend_shape_by_name(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let name = match args.first() {
        Some(Variant::String(name)) => name.to_string(),
        _ => return Ok(Variant::Int(-1)),
    };
    let found = instance_mesh_state(object)
        .and_then(|state| state.blend_shapes.iter().position(|shape| *shape == name))
        .map(|index| index as i64)
        .unwrap_or(-1);
    Ok(Variant::Int(found))
}

/// Adds a `StaticBody3D` child with a `CollisionShape3D` holding `shape`.
fn attach_collision_child(object: &mut Object, shape: Variant) -> Result<Variant, String> {
    crate::physics_3d_nodes::init_physics_3d_node_classes();
    let body = make_node("StaticBody3D", "col")
        .map_err(|error| format!("{error:?}"))?;
    let collision_shape = make_node("CollisionShape3D", "CollisionShape3D")
        .map_err(|error| format!("{error:?}"))?;
    {
        let mut collision = collision_shape.lock().unwrap_or_else(|e| e.into_inner());
        collision.set("shape", shape);
    }
    {
        let mut body_object = body.lock().unwrap_or_else(|e| e.into_inner());
        attach_child(&mut body_object, &collision_shape).map_err(|error| format!("{error:?}"))?;
    }
    attach_child(object, &body).map_err(|error| format!("{error:?}"))?;
    Ok(Variant::Object(object_id(&body)))
}

fn m_mesh_instance_create_trimesh_collision(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    init_shape_3d_classes();
    let Some(mesh) = mesh_instance_state(object).and_then(|state| state.mesh) else {
        return Ok(Variant::Nil);
    };
    let handle =
        bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(mesh));
    let Some(handle) = handle else {
        return Ok(Variant::Nil);
    };
    let shape = {
        let mut mesh_object = handle.lock().unwrap_or_else(|e| e.into_inner());
        mesh_object.call("create_trimesh_shape", &[])?
    };
    attach_collision_child(object, shape)
}

fn m_mesh_instance_create_convex_collision(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    init_shape_3d_classes();
    let Some(mesh) = mesh_instance_state(object).and_then(|state| state.mesh) else {
        return Ok(Variant::Nil);
    };
    let handle =
        bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(mesh));
    let Some(handle) = handle else {
        return Ok(Variant::Nil);
    };
    let shape = {
        let mut mesh_object = handle.lock().unwrap_or_else(|e| e.into_inner());
        mesh_object.call("create_convex_shape", &[])?
    };
    attach_collision_child(object, shape)
}

fn m_mesh_instance_noop(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_mesh_instance_get_mesh(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_mesh(object))
}

fn m_mesh_instance_bake_mesh(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let surfaces = instance_mesh_state(object)
        .map(|state| state.surfaces.clone())
        .unwrap_or_default();
    let handle = class_db()
        .instantiate("ArrayMesh")
        .ok_or("ArrayMesh is not registered")?;
    if let Some(state) = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state_mut::<MeshState>()
    {
        state.surfaces = surfaces;
    }
    Ok(Variant::Object(object_id(&handle)))
}

fn m_mesh_instance_get_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Aabb(
        instance_mesh_state(object)
            .map(|state| mesh_aabb(&state))
            .unwrap_or(Aabb::new(Vector3::ZERO, Vector3::ZERO)),
    ))
}

pub fn init_mesh_3d_classes() {
    bodot_core::io::resource_loader::init_resource_classes();
    init_shape_3d_classes();
    crate::visual_instance_3d::init_visual_instance_3d_classes();
    crate::node_3d::init_node3d_class();
    if class_db().class_exists("MeshInstance3D") {
        return;
    }
    register_class(
        ClassInfo::new("Mesh", Some("Resource"))
            .abstract_class()
            .constructor(|| Box::new(MeshState::default()))
            .method(method("get_surface_count", &[], VariantType::Int, m_mesh_get_surface_count))
            .method(method(
                "surface_get_arrays",
                &[("surf_idx", VariantType::Int)],
                VariantType::Array,
                m_mesh_surface_get_arrays,
            ))
            .method(method(
                "surface_get_blend_shape_arrays",
                &[("surf_idx", VariantType::Int)],
                VariantType::Array,
                m_mesh_surface_get_blend_shape_arrays,
            ))
            .method(method(
                "surface_get_material",
                &[("surf_idx", VariantType::Int)],
                VariantType::Object,
                m_mesh_surface_get_material,
            ))
            .method(method(
                "surface_set_material",
                &[("surf_idx", VariantType::Int), ("material", VariantType::Object)],
                VariantType::Nil,
                m_mesh_surface_set_material,
            ))
            .method(method("get_aabb", &[], VariantType::Aabb, m_mesh_get_aabb))
            .method(method("get_faces", &[], VariantType::PackedVector3Array, m_mesh_get_faces))
            .method(method(
                "create_trimesh_shape",
                &[],
                VariantType::Object,
                m_mesh_create_trimesh_shape,
            ))
            .method(method(
                "create_convex_shape",
                &[],
                VariantType::Object,
                m_mesh_create_convex_shape,
            ))
            .method(method(
                "create_placeholder",
                &[],
                VariantType::Object,
                m_mesh_create_placeholder,
            ))
            .method(method(
                "generate_triangle_mesh",
                &[],
                VariantType::Object,
                m_mesh_generate_triangle_mesh,
            ))
            .method(method_with_defaults(
                "create_outline",
                &[("margin", VariantType::Float)],
                &[Variant::Float(0.04)],
                VariantType::Object,
                m_mesh_create_outline,
            ))
            .property(property(
                "lightmap_size_hint",
                VariantType::Vector2i,
                g_lightmap_size_hint,
                s_lightmap_size_hint,
            )),
    )
    .unwrap();

    register_class(
        ClassInfo::new("ArrayMesh", Some("Mesh"))
            .constructor(|| Box::new(MeshState::default()))
            .method(method_with_defaults(
                "add_surface_from_arrays",
                &[
                    ("arrays", VariantType::Array),
                    ("blend_shapes", VariantType::Array),
                    ("lods", VariantType::Dictionary),
                    ("flags", VariantType::Int),
                ],
                &[
                    Variant::Array(Array::new()),
                    Variant::Dictionary(Dictionary::new()),
                    Variant::Int(0),
                ],
                VariantType::Int,
                m_arraymesh_add_surface_from_arrays,
            ))
            .method(method("clear_surfaces", &[], VariantType::Nil, m_arraymesh_clear_surfaces))
            .method(method(
                "surface_remove",
                &[("surf_idx", VariantType::Int)],
                VariantType::Nil,
                m_arraymesh_surface_remove,
            ))
            .method(method(
                "surface_get_array_len",
                &[("surf_idx", VariantType::Int)],
                VariantType::Int,
                m_arraymesh_surface_get_array_len,
            ))
            .method(method(
                "surface_get_array_index_len",
                &[("surf_idx", VariantType::Int)],
                VariantType::Int,
                m_arraymesh_surface_get_array_index_len,
            ))
            .method(method(
                "surface_get_format",
                &[("surf_idx", VariantType::Int)],
                VariantType::Int,
                m_arraymesh_surface_get_format,
            ))
            .method(method(
                "surface_get_primitive_type",
                &[("surf_idx", VariantType::Int)],
                VariantType::Int,
                m_arraymesh_surface_get_primitive_type,
            ))
            .method(method(
                "surface_get_name",
                &[("surf_idx", VariantType::Int)],
                VariantType::String,
                m_arraymesh_surface_get_name,
            ))
            .method(method(
                "surface_set_name",
                &[("surf_idx", VariantType::Int), ("name", VariantType::String)],
                VariantType::Nil,
                m_arraymesh_surface_set_name,
            ))
            .method(method(
                "surface_find_by_name",
                &[("name", VariantType::String)],
                VariantType::Int,
                m_arraymesh_surface_find_by_name,
            ))
            .method(method(
                "surface_update_vertex_region",
                &[
                    ("surf_idx", VariantType::Int),
                    ("offset", VariantType::Int),
                    ("data", VariantType::PackedByteArray),
                ],
                VariantType::Nil,
                m_arraymesh_surface_update_region,
            ))
            .method(method(
                "surface_update_attribute_region",
                &[
                    ("surf_idx", VariantType::Int),
                    ("offset", VariantType::Int),
                    ("data", VariantType::PackedByteArray),
                ],
                VariantType::Nil,
                m_arraymesh_surface_update_region,
            ))
            .method(method(
                "surface_update_skin_region",
                &[
                    ("surf_idx", VariantType::Int),
                    ("offset", VariantType::Int),
                    ("data", VariantType::PackedByteArray),
                ],
                VariantType::Nil,
                m_arraymesh_surface_update_region,
            ))
            .method(method("add_blend_shape", &[("name", VariantType::String)], VariantType::Nil, m_arraymesh_add_blend_shape))
            .method(method("clear_blend_shapes", &[], VariantType::Nil, m_arraymesh_clear_blend_shapes))
            .method(method("get_blend_shape_count", &[], VariantType::Int, m_arraymesh_get_blend_shape_count))
            .method(method(
                "get_blend_shape_name",
                &[("index", VariantType::Int)],
                VariantType::String,
                m_arraymesh_get_blend_shape_name,
            ))
            .method(method(
                "set_blend_shape_name",
                &[("index", VariantType::Int), ("name", VariantType::String)],
                VariantType::Nil,
                m_arraymesh_set_blend_shape_name,
            ))
            .method(method(
                "lightmap_unwrap",
                &[("transform", VariantType::Transform3D), ("texel_size", VariantType::Float)],
                VariantType::Int,
                m_arraymesh_lightmap_unwrap,
            ))
            .method(method("regen_normal_maps", &[], VariantType::Nil, m_arraymesh_regen_normal_maps))
            .property(property(
                "blend_shape_mode",
                VariantType::Int,
                g_blend_shape_mode,
                s_blend_shape_mode,
            ))
            .property(property("custom_aabb", VariantType::Aabb, g_custom_aabb, s_custom_aabb))
            .property(property("shadow_mesh", VariantType::Object, g_shadow_mesh, s_shadow_mesh)),
    )
    .unwrap();

    register_class(
        ClassInfo::new("MeshInstance3D", Some("GeometryInstance3D"))
            .constructor(|| Box::new(MeshInstance3DState::default()))
            .method(method("_get_aabb", &[], VariantType::Aabb, m_mesh_instance_get_aabb))
            .property(property("mesh", VariantType::Object, g_mesh, s_mesh))
            .property(property("skeleton", VariantType::Object, g_skeleton, s_skeleton))
            .property(property("skin", VariantType::Object, g_skin, s_skin))
            .method(method("get_mesh", &[], VariantType::Object, m_mesh_instance_get_mesh))
            .method(method(
                "get_surface_override_material_count",
                &[],
                VariantType::Int,
                m_mesh_instance_surface_count,
            ))
            .method(method(
                "get_surface_override_material",
                &[("surface", VariantType::Int)],
                VariantType::Object,
                m_mesh_instance_get_surface_override_material,
            ))
            .method(method(
                "set_surface_override_material",
                &[("surface", VariantType::Int), ("material", VariantType::Object)],
                VariantType::Nil,
                m_mesh_instance_set_surface_override_material,
            ))
            .method(method(
                "get_active_material",
                &[("surface", VariantType::Int)],
                VariantType::Object,
                m_mesh_instance_get_active_material,
            ))
            .method(method(
                "get_blend_shape_count",
                &[],
                VariantType::Int,
                m_mesh_instance_get_blend_shape_count,
            ))
            .method(method(
                "get_blend_shape_value",
                &[("blend_shape_idx", VariantType::Int)],
                VariantType::Float,
                m_mesh_instance_get_blend_shape_value,
            ))
            .method(method(
                "set_blend_shape_value",
                &[("blend_shape_idx", VariantType::Int), ("value", VariantType::Float)],
                VariantType::Nil,
                m_mesh_instance_set_blend_shape_value,
            ))
            .method(method(
                "find_blend_shape_by_name",
                &[("name", VariantType::String)],
                VariantType::Int,
                m_mesh_instance_find_blend_shape_by_name,
            ))
            .method(method(
                "create_trimesh_collision",
                &[],
                VariantType::Nil,
                m_mesh_instance_create_trimesh_collision,
            ))
            .method(method(
                "create_convex_collision",
                &[],
                VariantType::Nil,
                m_mesh_instance_create_convex_collision,
            ))
            .method(method(
                "create_multiple_convex_collisions",
                &[],
                VariantType::Nil,
                m_mesh_instance_noop,
            ))
            .method(method(
                "create_debug_tangents",
                &[],
                VariantType::Nil,
                m_mesh_instance_noop,
            ))
            .method(method(
                "bake_mesh_from_current_blend_shape_mix",
                &[],
                VariantType::Object,
                m_mesh_instance_bake_mesh,
            ))
            .method(method(
                "bake_mesh_from_current_skeleton_pose",
                &[],
                VariantType::Object,
                m_mesh_instance_bake_mesh,
            ))
            .method(method("get_skin_reference", &[], VariantType::Object, m_mesh_instance_noop))
            .method(method("get_aabb", &[], VariantType::Aabb, m_mesh_instance_get_aabb))
            .property(PropertyDef {
                info: PropertyInfo::new("mesh", VariantType::Object),
                getter: Some(g_mesh),
                setter: Some(s_mesh),
                default: Some(Variant::Nil),
            }),
    )
    .unwrap();
    let _ = std::mem::size_of::<Node3DState>();
    let _ = std::mem::size_of::<NodeData>();
    let _ = PackedInt32Array::new();
    let _ = PackedVector3Array::new();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::make_node;
    use bodot_core::object::{Object, ObjectDb, ObjectHandle, ObjectId};
    use bodot_core::variant::Array;

    fn setup() -> (std::sync::MutexGuard<'static, ()>, ObjectHandle) {
        let guard = crate::test_serial();
        init_mesh_3d_classes();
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

    fn attach(parent: &ObjectHandle, child: &ObjectHandle) {
        let mut parent_object = parent.lock().unwrap();
        crate::node::attach_child(&mut parent_object, child).unwrap();
    }

    fn quad_arrays() -> Dictionary {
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
        arrays
    }

    fn quad_mesh() -> ObjectHandle {
        let mesh = Object::new("ArrayMesh").unwrap();
        {
            let mut object = mesh.lock().unwrap();
            object
                .call(
                    "add_surface_from_arrays",
                    &[Variant::Dictionary(quad_arrays())],
                )
                .unwrap();
        }
        mesh
    }

    #[test]
    fn array_mesh_stores_surfaces_and_reports_arrays() {
        let (_guard, _tree) = setup();
        let mesh = quad_mesh();
        let mut object = mesh.lock().unwrap();
        assert_eq!(object.call("get_surface_count", &[]).unwrap(), Variant::Int(1));
        assert_eq!(
            object.call("surface_get_array_len", &[Variant::Int(0)]).unwrap(),
            Variant::Int(4)
        );
        assert_eq!(
            object
                .call("surface_get_array_index_len", &[Variant::Int(0)])
                .unwrap(),
            Variant::Int(6)
        );
        let Variant::Aabb(aabb) = object.call("get_aabb", &[]).unwrap() else {
            panic!("expected an AABB");
        };
        assert!((aabb.size.x - 1.0).abs() < 1e-5 && (aabb.size.z - 1.0).abs() < 1e-5);
        object.call("surface_set_name", &[Variant::Int(0), Variant::String(bodot_core::string::GString::from_utf8("floor"))]).unwrap();
        assert_eq!(
            object
                .call("surface_find_by_name", &[Variant::String(bodot_core::string::GString::from_utf8("floor"))])
                .unwrap(),
            Variant::Int(0)
        );
        let Variant::PackedVector3Array(faces) = object.call("get_faces", &[]).unwrap() else {
            panic!("expected faces");
        };
        assert_eq!(faces.size(), 6);
        object.call("clear_surfaces", &[]).unwrap();
        assert_eq!(object.call("get_surface_count", &[]).unwrap(), Variant::Int(0));
    }

    #[test]
    fn mesh_creates_trimesh_shape_from_faces() {
        let (_guard, _tree) = setup();
        let mesh = quad_mesh();
        let shape = {
            let mut object = mesh.lock().unwrap();
            object.call("create_trimesh_shape", &[]).unwrap()
        };
        let Variant::Object(id) = shape else {
            panic!("expected a shape object");
        };
        let shape = ObjectDb::get(ObjectId::from_raw(id)).unwrap();
        let faces_value = shape
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get("faces");
        let Variant::PackedVector3Array(faces) = faces_value else {
            panic!("expected faces on the shape");
        };
        assert_eq!(faces.size(), 6);
    }

    #[test]
    fn mesh_instance_reports_mesh_and_creates_collision_body() {
        let (_guard, tree) = setup();
        let mesh = quad_mesh();
        let instance = make_node("MeshInstance3D", "Floor").unwrap();
        {
            let mut object = instance.lock().unwrap();
            object.set(
                "mesh",
                Variant::Object(mesh.lock().unwrap().get_instance_id().get_id()),
            );
        }
        attach(&root_of(&tree), &instance);
        {
            let mut object = instance.lock().unwrap();
            assert_eq!(
                object.call("get_surface_override_material_count", &[]).unwrap(),
                Variant::Int(1)
            );
            assert_eq!(
                object.call("get_active_material", &[Variant::Int(0)]).unwrap(),
                Variant::Nil
            );
            object.call("create_trimesh_collision", &[]).unwrap();
        }
        let children = {
            let mut object = instance.lock().unwrap();
            match object.call("get_children", &[]).unwrap() {
                Variant::Array(array) => (0..array.size())
                    .filter_map(|index| array.get(index))
                    .filter_map(|value| match value {
                        Variant::Object(id) => ObjectDb::get(ObjectId::from_raw(id)),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            }
        };
        assert_eq!(children.len(), 1);
        let body = children[0].clone();
        assert!(body.lock().unwrap().is_class("StaticBody3D"));
        let body_children = {
            let mut object = body.lock().unwrap();
            match object.call("get_children", &[]).unwrap() {
                Variant::Array(array) => (0..array.size())
                    .filter_map(|index| array.get(index))
                    .filter_map(|value| match value {
                        Variant::Object(id) => ObjectDb::get(ObjectId::from_raw(id)),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            }
        };
        assert_eq!(body_children.len(), 1);
        let collision = body_children[0].clone();
        assert!(collision.lock().unwrap().is_class("CollisionShape3D"));
        let shape_value = collision.lock().unwrap().get("shape");
        let Variant::Object(shape_id) = shape_value else {
            panic!("expected a shape");
        };
        let shape = ObjectDb::get(ObjectId::from_raw(shape_id)).unwrap();
        assert!(shape.lock().unwrap().is_class("ConcavePolygonShape3D"));
        // Leaving the tree releases the server bodies the collision helpers made.
        let root_handle = root_of(&tree);
        crate::node::remove_child_handle(&mut root_handle.lock().unwrap(), &instance);
        let _ = Array::new();
    }
}
