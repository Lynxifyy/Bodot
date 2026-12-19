//! `MultiMesh` and `MultiMeshInstance3D` (`scene/resources/multimesh.cpp`,
//! `scene/3d/multimesh_instance_3d.cpp`).
//!
//! Instances live in flat `f32` buffers, as upstream stores them on the GPU:
//! 12 floats per 3D transform (the three basis columns then the origin) and 4
//! per color/custom-data entry.

use crate::mesh_3d::{init_mesh_3d_classes, MeshState};
use crate::node_3d::init_node3d_class;
use crate::visual_instance_3d::init_visual_instance_3d_classes;
use bodot_core::math::{Aabb, Basis, Color, Transform2D, Transform3D, Vector2, Vector3};
use bodot_core::object::{
    class_db, method, property, register_class, ClassInfo, Object, ObjectDb, ObjectId,
};
use bodot_core::variant::{
    PackedColorArray, PackedFloat32Array, PackedVector2Array, Variant, VariantType,
};

pub mod transform_format {
    pub const TRANSFORM_2D: i64 = 0;
    pub const TRANSFORM_3D: i64 = 1;
}

#[derive(Clone, Debug)]
pub struct MultiMeshState {
    pub transforms: Vec<Transform3D>,
    pub colors: Vec<Color>,
    pub custom_data: Vec<Color>,
    pub mesh: Option<u64>,
    pub instance_count: i64,
    pub visible_instance_count: i64,
    pub use_colors: bool,
    pub use_custom_data: bool,
    pub transform_format: i64,
    pub custom_aabb: Option<Aabb>,
    pub physics_interpolation_quality: i64,
}

impl Default for MultiMeshState {
    fn default() -> Self {
        Self {
            transforms: Vec::new(),
            colors: Vec::new(),
            custom_data: Vec::new(),
            mesh: None,
            instance_count: 0,
            visible_instance_count: -1,
            use_colors: false,
            use_custom_data: false,
            transform_format: transform_format::TRANSFORM_3D,
            custom_aabb: None,
            physics_interpolation_quality: 1,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MultiMeshInstance3DState {
    pub multimesh: Option<u64>,
}

#[cfg(test)]
fn object_id(handle: &bodot_core::object::ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get_instance_id()
        .get_id()
}

fn multimesh(object: &Object) -> Option<&MultiMeshState> {
    object.state::<MultiMeshState>()
}

fn multimesh_mut(object: &mut Object) -> Option<&mut MultiMeshState> {
    object.state_mut::<MultiMeshState>()
}

fn default_color() -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    }
}

pub fn transform_to_floats(transform: Transform3D) -> [f32; 12] {
    let rows = &transform.basis.rows;
    [
        rows[0].x,
        rows[1].x,
        rows[2].x,
        transform.origin.x,
        rows[0].y,
        rows[1].y,
        rows[2].y,
        transform.origin.y,
        rows[0].z,
        rows[1].z,
        rows[2].z,
        transform.origin.z,
    ]
}

pub fn transform_from_floats(floats: &[f32]) -> Transform3D {
    if floats.len() < 12 {
        return Transform3D::IDENTITY;
    }
    let basis = Basis::from_rows(
        Vector3::new(floats[0], floats[4], floats[8]),
        Vector3::new(floats[1], floats[5], floats[9]),
        Vector3::new(floats[2], floats[6], floats[10]),
    );
    Transform3D::new(
        basis,
        Vector3::new(floats[3], floats[7], floats[11]),
    )
}

fn transform_2d_to_floats(transform: Transform2D) -> [f32; 8] {
    [
        transform.columns[0].x,
        transform.columns[0].y,
        transform.columns[1].x,
        transform.columns[1].y,
        transform.columns[2].x,
        transform.columns[2].y,
        0.0,
        0.0,
    ]
}

fn transform_2d_from_floats(floats: &[f32]) -> Transform2D {
    if floats.len() < 6 {
        return Transform2D::IDENTITY;
    }
    Transform2D::from_columns(
        Vector2::new(floats[0], floats[1]),
        Vector2::new(floats[2], floats[3]),
        Vector2::new(floats[4], floats[5]),
    )
}

fn floats_per_transform(format: i64) -> usize {
    if format == transform_format::TRANSFORM_2D {
        8
    } else {
        12
    }
}

fn resize_instances(state: &mut MultiMeshState, count: usize) {
    state.instance_count = count as i64;
    state.transforms.resize(count, Transform3D::IDENTITY);
    if state.use_colors {
        state.colors.resize(count, default_color());
    }
    if state.use_custom_data {
        state.custom_data.resize(count, Color::default());
    }
    if state.visible_instance_count > count as i64 {
        state.visible_instance_count = -1;
    }
}

fn m_set_instance_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let transform = match args.get(1) {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => Transform3D::IDENTITY,
    };
    if let Some(state) = multimesh_mut(object) {
        if index >= 0 && (index as usize) < state.transforms.len() {
            state.transforms[index as usize] = transform;
        }
    }
    Ok(Variant::Nil)
}

fn m_get_instance_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let transform = multimesh(object)
        .and_then(|state| state.transforms.get(index.max(0) as usize).copied())
        .unwrap_or(Transform3D::IDENTITY);
    Ok(Variant::Transform3D(transform))
}

fn m_set_instance_transform_2d(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let transform = match args.get(1) {
        Some(Variant::Transform2D(transform)) => *transform,
        _ => Transform2D::IDENTITY,
    };
    if let Some(state) = multimesh_mut(object) {
        if index >= 0 && (index as usize) < state.transforms.len() {
            let mut floats = [0.0f32; 12];
            floats[..8].copy_from_slice(&transform_2d_to_floats(transform));
            state.transforms[index as usize] = transform_from_floats(&floats);
        }
    }
    Ok(Variant::Nil)
}

fn m_get_instance_transform_2d(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let transform = multimesh(object)
        .and_then(|state| state.transforms.get(index.max(0) as usize).copied())
        .unwrap_or(Transform3D::IDENTITY);
    Ok(Variant::Transform2D(transform_2d_from_floats(&transform_to_floats(
        transform,
    ))))
}

fn m_set_instance_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let color = match args.get(1) {
        Some(Variant::Color(color)) => *color,
        _ => default_color(),
    };
    if let Some(state) = multimesh_mut(object) {
        if index >= 0 && (index as usize) < state.colors.len() {
            state.colors[index as usize] = color;
        }
    }
    Ok(Variant::Nil)
}

fn m_get_instance_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Color(
        multimesh(object)
            .and_then(|state| state.colors.get(index.max(0) as usize).copied())
            .unwrap_or_else(default_color),
    ))
}

fn m_set_instance_custom_data(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    let color = match args.get(1) {
        Some(Variant::Color(color)) => *color,
        _ => Color::default(),
    };
    if let Some(state) = multimesh_mut(object) {
        if index >= 0 && (index as usize) < state.custom_data.len() {
            state.custom_data[index as usize] = color;
        }
    }
    Ok(Variant::Nil)
}

fn m_get_instance_custom_data(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Color(
        multimesh(object)
            .and_then(|state| state.custom_data.get(index.max(0) as usize).copied())
            .unwrap_or_default(),
    ))
}

fn m_reset_instance_physics_interpolation(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_reset_instances_physics_interpolation(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_set_buffer_interpolated(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    // Only the target buffer matters: there is no physics interpolation state
    // to blend from in this implementation.
    let Some(Variant::PackedFloat32Array(buffer)) = args.first() else {
        return Ok(Variant::Nil);
    };
    let floats = buffer.as_slice().to_vec();
    set_buffer(object, &floats);
    Ok(Variant::Nil)
}

fn set_buffer(object: &mut Object, floats: &[f32]) {
    let Some(state) = multimesh_mut(object) else {
        return;
    };
    let stride = floats_per_transform(state.transform_format)
        + if state.use_colors { 4 } else { 0 }
        + if state.use_custom_data { 4 } else { 0 };
    if stride == 0 || floats.len() % stride != 0 {
        return;
    }
    let count = floats.len() / stride;
    state.instance_count = count as i64;
    state.transforms.clear();
    state.colors.clear();
    state.custom_data.clear();
    let transform_len = floats_per_transform(state.transform_format);
    for instance in 0..count {
        let base = instance * stride;
        state
            .transforms
            .push(transform_from_floats(&floats[base..base + transform_len]));
        let mut cursor = base + transform_len;
        if state.use_colors {
            state.colors.push(Color {
                r: floats[cursor],
                g: floats[cursor + 1],
                b: floats[cursor + 2],
                a: floats[cursor + 3],
            });
            cursor += 4;
        }
        if state.use_custom_data {
            state.custom_data.push(Color {
                r: floats[cursor],
                g: floats[cursor + 1],
                b: floats[cursor + 2],
                a: floats[cursor + 3],
            });
        }
    }
}

fn buffer_floats(state: &MultiMeshState) -> Vec<f32> {
    let mut floats = Vec::with_capacity(state.transforms.len() * 12);
    for (index, transform) in state.transforms.iter().enumerate() {
        if state.transform_format == transform_format::TRANSFORM_2D {
            floats.extend_from_slice(&transform_2d_to_floats(transform_2d_from_floats(
                &transform_to_floats(*transform),
            )));
        } else {
            floats.extend_from_slice(&transform_to_floats(*transform));
        }
        if state.use_colors {
            let color = state.colors.get(index).copied().unwrap_or_else(default_color);
            floats.extend_from_slice(&[
                color.r,
                color.g,
                color.b,
                color.a,
            ]);
        }
        if state.use_custom_data {
            let color = state.custom_data.get(index).copied().unwrap_or_default();
            floats.extend_from_slice(&[
                color.r,
                color.g,
                color.b,
                color.a,
            ]);
        }
    }
    floats
}

fn mesh_aabb_of(mesh: Option<u64>) -> Aabb {
    let Some(mesh) = mesh else {
        return Aabb::new(Vector3::ZERO, Vector3::ZERO);
    };
    let Some(handle) = ObjectDb::get(ObjectId::from_raw(mesh)) else {
        return Aabb::new(Vector3::ZERO, Vector3::ZERO);
    };
    let state = handle
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .state::<MeshState>()
        .cloned();
    state
        .map(|state| crate::mesh_3d::mesh_aabb(&state))
        .unwrap_or_else(|| Aabb::new(Vector3::ZERO, Vector3::ZERO))
}

fn m_get_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(state) = multimesh(object) else {
        return Ok(Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ZERO)));
    };
    if let Some(aabb) = state.custom_aabb {
        return Ok(Variant::Aabb(aabb));
    }
    let mesh_aabb = mesh_aabb_of(state.mesh);
    let mut result: Option<Aabb> = None;
    for transform in &state.transforms {
        let transformed = mesh_aabb.transformed(*transform);
        result = Some(match result {
            Some(existing) => existing.merge(transformed),
            None => transformed,
        });
    }
    Ok(Variant::Aabb(
        result.unwrap_or_else(|| Aabb::new(Vector3::ZERO, Vector3::ZERO)),
    ))
}

fn g_instance_count(object: &Object) -> Variant {
    Variant::Int(multimesh(object).map(|state| state.instance_count).unwrap_or(0))
}

fn s_instance_count(object: &mut Object, value: Variant) {
    let count = value.as_int().max(0) as usize;
    if let Some(state) = multimesh_mut(object) {
        resize_instances(state, count);
    }
}

fn g_visible_instance_count(object: &Object) -> Variant {
    Variant::Int(
        multimesh(object)
            .map(|state| state.visible_instance_count)
            .unwrap_or(-1),
    )
}

fn s_visible_instance_count(object: &mut Object, value: Variant) {
    let count = value.as_int();
    if let Some(state) = multimesh_mut(object) {
        state.visible_instance_count = if count < 0 {
            -1
        } else {
            count.min(state.instance_count)
        };
    }
}

fn g_mesh(object: &Object) -> Variant {
    match multimesh(object).and_then(|state| state.mesh) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_mesh(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = multimesh_mut(object) {
        state.mesh = id;
    }
}

fn g_use_colors(object: &Object) -> Variant {
    Variant::Bool(multimesh(object).map(|state| state.use_colors).unwrap_or(false))
}

fn s_use_colors(object: &mut Object, value: Variant) {
    let use_colors = value.as_bool();
    if let Some(state) = multimesh_mut(object) {
        state.use_colors = use_colors;
        if use_colors {
            state.colors.resize(state.transforms.len(), default_color());
        } else {
            state.colors.clear();
        }
    }
}

fn g_use_custom_data(object: &Object) -> Variant {
    Variant::Bool(
        multimesh(object)
            .map(|state| state.use_custom_data)
            .unwrap_or(false),
    )
}

fn s_use_custom_data(object: &mut Object, value: Variant) {
    let use_custom_data = value.as_bool();
    if let Some(state) = multimesh_mut(object) {
        state.use_custom_data = use_custom_data;
        if use_custom_data {
            state.custom_data.resize(state.transforms.len(), Color::default());
        } else {
            state.custom_data.clear();
        }
    }
}

fn g_transform_format(object: &Object) -> Variant {
    Variant::Int(
        multimesh(object)
            .map(|state| state.transform_format)
            .unwrap_or(transform_format::TRANSFORM_3D),
    )
}

fn s_transform_format(object: &mut Object, value: Variant) {
    let format = value.as_int();
    if let Some(state) = multimesh_mut(object) {
        state.transform_format = format;
    }
}

fn g_custom_aabb(object: &Object) -> Variant {
    Variant::Aabb(
        multimesh(object)
            .and_then(|state| state.custom_aabb)
            .unwrap_or_else(|| Aabb::new(Vector3::ZERO, Vector3::ZERO)),
    )
}

fn s_custom_aabb(object: &mut Object, value: Variant) {
    let aabb = match value {
        Variant::Aabb(aabb) if aabb.size != Vector3::ZERO => Some(aabb),
        _ => None,
    };
    if let Some(state) = multimesh_mut(object) {
        state.custom_aabb = aabb;
    }
}

fn g_physics_interpolation_quality(object: &Object) -> Variant {
    Variant::Int(
        multimesh(object)
            .map(|state| state.physics_interpolation_quality)
            .unwrap_or(1),
    )
}

fn s_physics_interpolation_quality(object: &mut Object, value: Variant) {
    let quality = value.as_int();
    if let Some(state) = multimesh_mut(object) {
        state.physics_interpolation_quality = quality;
    }
}

fn g_transform_array(object: &Object) -> Variant {
    let floats: Vec<f32> = multimesh(object)
        .map(|state| {
            state
                .transforms
                .iter()
                .flat_map(|transform| {
                    if state.transform_format == transform_format::TRANSFORM_2D {
                        transform_2d_to_floats(transform_2d_from_floats(&transform_to_floats(
                            *transform,
                        )))
                        .to_vec()
                    } else {
                        transform_to_floats(*transform).to_vec()
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Variant::PackedFloat32Array(PackedFloat32Array::from_slice(&floats))
}

fn s_transform_array(object: &mut Object, value: Variant) {
    let Variant::PackedFloat32Array(array) = value else {
        return;
    };
    let floats = array.as_slice().to_vec();
    let Some(state) = multimesh_mut(object) else {
        return;
    };
    let stride = floats_per_transform(state.transform_format);
    if stride == 0 || floats.len() % stride != 0 {
        return;
    }
    state.transforms = floats
        .chunks_exact(stride)
        .map(transform_from_floats)
        .collect();
    state.instance_count = state.transforms.len() as i64;
}

fn g_transform_2d_array(object: &Object) -> Variant {
    let mut points = Vec::new();
    if let Some(state) = multimesh(object) {
        for transform in &state.transforms {
            let floats = transform_2d_to_floats(transform_2d_from_floats(&transform_to_floats(
                *transform,
            )));
            points.push(Vector2::new(floats[4], floats[5]));
        }
    }
    Variant::PackedVector2Array(PackedVector2Array::from_slice(&points))
}

fn s_transform_2d_array(object: &mut Object, value: Variant) {
    let Variant::PackedVector2Array(array) = value else {
        return;
    };
    let origins = array.as_slice().to_vec();
    if let Some(state) = multimesh_mut(object) {
        state.transform_format = transform_format::TRANSFORM_2D;
        state.transforms = origins
            .iter()
            .map(|origin| {
                Transform3D::new(Basis::IDENTITY, Vector3::new(origin.x, origin.y, 0.0))
            })
            .collect();
        state.instance_count = state.transforms.len() as i64;
    }
}

fn g_color_array(object: &Object) -> Variant {
    let colors = multimesh(object)
        .map(|state| state.colors.clone())
        .unwrap_or_default();
    Variant::PackedColorArray(PackedColorArray::from_slice(&colors))
}

fn s_color_array(object: &mut Object, value: Variant) {
    let Variant::PackedColorArray(array) = value else {
        return;
    };
    let colors = array.as_slice().to_vec();
    if let Some(state) = multimesh_mut(object) {
        state.colors = colors;
        state.use_colors = true;
    }
}

fn g_custom_data_array(object: &Object) -> Variant {
    let mut floats = Vec::new();
    if let Some(state) = multimesh(object) {
        for color in &state.custom_data {
            floats.extend_from_slice(&[
                color.r,
                color.g,
                color.b,
                color.a,
            ]);
        }
    }
    Variant::PackedFloat32Array(PackedFloat32Array::from_slice(&floats))
}

fn s_custom_data_array(object: &mut Object, value: Variant) {
    let Variant::PackedFloat32Array(array) = value else {
        return;
    };
    let floats = array.as_slice().to_vec();
    if let Some(state) = multimesh_mut(object) {
        state.custom_data = floats
            .chunks_exact(4)
            .map(|chunk| Color {
                r: chunk[0],
                g: chunk[1],
                b: chunk[2],
                a: chunk[3],
            })
            .collect();
        state.use_custom_data = true;
    }
}

fn g_buffer(object: &Object) -> Variant {
    let floats = multimesh(object).map(buffer_floats).unwrap_or_default();
    Variant::PackedFloat32Array(PackedFloat32Array::from_slice(&floats))
}

fn s_buffer(object: &mut Object, value: Variant) {
    if let Variant::PackedFloat32Array(array) = value {
        let floats = array.as_slice().to_vec();
        set_buffer(object, &floats);
    }
}

fn g_multimesh(object: &Object) -> Variant {
    match object.state::<MultiMeshInstance3DState>().and_then(|state| state.multimesh) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_multimesh(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = object.state_mut::<MultiMeshInstance3DState>() {
        state.multimesh = id;
    }
}

fn m_instance_get_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(multimesh_id) = object
        .state::<MultiMeshInstance3DState>()
        .and_then(|state| state.multimesh)
    else {
        return Ok(Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ZERO)));
    };
    let Some(handle) = ObjectDb::get(ObjectId::from_raw(multimesh_id)) else {
        return Ok(Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ZERO)));
    };
    let aabb = handle
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .call("get_aabb", &[])
        .ok()
        .and_then(|value| match value {
            Variant::Aabb(aabb) => Some(aabb),
            _ => None,
        })
        .unwrap_or_else(|| Aabb::new(Vector3::ZERO, Vector3::ZERO));
    Ok(Variant::Aabb(aabb))
}

/// Registers `MultiMesh` and `MultiMeshInstance3D`.
pub fn init_multimesh_classes() {
    init_mesh_3d_classes();
    init_visual_instance_3d_classes();
    init_node3d_class();
    if class_db().class_exists("MultiMesh") {
        return;
    }
    register_class(
        ClassInfo::new("MultiMesh", Some("Resource"))
            .constructor(|| Box::new(MultiMeshState::default()))
            .method(method("get_aabb", &[], VariantType::Aabb, m_get_aabb))
            .method(method(
                "set_instance_transform",
                &[("instance", VariantType::Int), ("transform", VariantType::Transform3D)],
                VariantType::Nil,
                m_set_instance_transform,
            ))
            .method(method(
                "get_instance_transform",
                &[("instance", VariantType::Int)],
                VariantType::Transform3D,
                m_get_instance_transform,
            ))
            .method(method(
                "set_instance_transform_2d",
                &[("instance", VariantType::Int), ("transform", VariantType::Transform2D)],
                VariantType::Nil,
                m_set_instance_transform_2d,
            ))
            .method(method(
                "get_instance_transform_2d",
                &[("instance", VariantType::Int)],
                VariantType::Transform2D,
                m_get_instance_transform_2d,
            ))
            .method(method(
                "set_instance_color",
                &[("instance", VariantType::Int), ("color", VariantType::Color)],
                VariantType::Nil,
                m_set_instance_color,
            ))
            .method(method(
                "get_instance_color",
                &[("instance", VariantType::Int)],
                VariantType::Color,
                m_get_instance_color,
            ))
            .method(method(
                "set_instance_custom_data",
                &[("instance", VariantType::Int), ("custom_data", VariantType::Color)],
                VariantType::Nil,
                m_set_instance_custom_data,
            ))
            .method(method(
                "get_instance_custom_data",
                &[("instance", VariantType::Int)],
                VariantType::Color,
                m_get_instance_custom_data,
            ))
            .method(method(
                "reset_instance_physics_interpolation",
                &[("instance", VariantType::Int)],
                VariantType::Nil,
                m_reset_instance_physics_interpolation,
            ))
            .method(method(
                "reset_instances_physics_interpolation",
                &[],
                VariantType::Nil,
                m_reset_instances_physics_interpolation,
            ))
            .method(method(
                "set_buffer_interpolated",
                &[
                    ("buffer_curr", VariantType::PackedFloat32Array),
                    ("buffer_prev", VariantType::PackedFloat32Array),
                ],
                VariantType::Nil,
                m_set_buffer_interpolated,
            ))
            .property(property("buffer", VariantType::PackedFloat32Array, g_buffer, s_buffer))
            .property(property(
                "color_array",
                VariantType::PackedColorArray,
                g_color_array,
                s_color_array,
            ))
            .property(property("custom_aabb", VariantType::Aabb, g_custom_aabb, s_custom_aabb))
            .property(property(
                "custom_data_array",
                VariantType::PackedFloat32Array,
                g_custom_data_array,
                s_custom_data_array,
            ))
            .property(property("instance_count", VariantType::Int, g_instance_count, s_instance_count))
            .property(property("mesh", VariantType::Object, g_mesh, s_mesh))
            .property(property(
                "physics_interpolation_quality",
                VariantType::Int,
                g_physics_interpolation_quality,
                s_physics_interpolation_quality,
            ))
            .property(property(
                "transform_2d_array",
                VariantType::PackedVector2Array,
                g_transform_2d_array,
                s_transform_2d_array,
            ))
            .property(property(
                "transform_array",
                VariantType::PackedFloat32Array,
                g_transform_array,
                s_transform_array,
            ))
            .property(property(
                "transform_format",
                VariantType::Int,
                g_transform_format,
                s_transform_format,
            ))
            .property(property("use_colors", VariantType::Bool, g_use_colors, s_use_colors))
            .property(property(
                "use_custom_data",
                VariantType::Bool,
                g_use_custom_data,
                s_use_custom_data,
            ))
            .property(property(
                "visible_instance_count",
                VariantType::Int,
                g_visible_instance_count,
                s_visible_instance_count,
            )),
    )
    .expect("MultiMesh");

    register_class(
        ClassInfo::new("MultiMeshInstance3D", Some("GeometryInstance3D"))
            .constructor(|| Box::new(MultiMeshInstance3DState::default()))
            .method(method("_get_aabb", &[], VariantType::Aabb, m_instance_get_aabb))
            .property(property("multimesh", VariantType::Object, g_multimesh, s_multimesh)),
    )
    .expect("MultiMeshInstance3D");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::primitive_mesh::init_primitive_mesh_classes();
        crate::mesh_3d::init_mesh_3d_classes();
        init_multimesh_classes();
        guard
    }

    #[test]
    fn instance_count_resizes_and_round_trips_transforms() {
        let _guard = setup();
        let node = Object::new("MultiMesh").unwrap();
        let mut object = node.lock().unwrap();
        object.set("instance_count", Variant::Int(3));
        assert_eq!(object.get("instance_count"), Variant::Int(3));
        let transform = Transform3D::new(
            Basis::IDENTITY,
            Vector3::new(1.0, 2.0, 3.0),
        );
        object
            .call(
                "set_instance_transform",
                &[Variant::Int(1), Variant::Transform3D(transform)],
            )
            .unwrap();
        assert_eq!(
            object.call("get_instance_transform", &[Variant::Int(1)]).unwrap(),
            Variant::Transform3D(transform)
        );
        let Variant::PackedFloat32Array(array) = object.get("transform_array") else {
            panic!("expected a float array");
        };
        assert_eq!(array.size(), 36);
        assert!((array.as_slice()[15] - 1.0).abs() < 1e-6, "instance 1 origin.x");
        assert!((array.as_slice()[19] - 2.0).abs() < 1e-6, "instance 1 origin.y");
    }

    #[test]
    fn colors_and_custom_data_follow_instance_count() {
        let _guard = setup();
        let node = Object::new("MultiMesh").unwrap();
        let mut object = node.lock().unwrap();
        object.set("use_colors", Variant::Bool(true));
        object.set("instance_count", Variant::Int(2));
        let red = Color {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        object
            .call("set_instance_color", &[Variant::Int(0), Variant::Color(red)])
            .unwrap();
        assert_eq!(
            object.call("get_instance_color", &[Variant::Int(0)]).unwrap(),
            Variant::Color(red)
        );
        let Variant::PackedColorArray(colors) = object.get("color_array") else {
            panic!("expected a color array");
        };
        assert_eq!(colors.size(), 2);
        object.set("use_custom_data", Variant::Bool(true));
        let custom = Color {
            r: 0.25,
            g: 0.5,
            b: 0.75,
            a: 1.0,
        };
        object
            .call(
                "set_instance_custom_data",
                &[Variant::Int(1), Variant::Color(custom)],
            )
            .unwrap();
        assert_eq!(
            object
                .call("get_instance_custom_data", &[Variant::Int(1)])
                .unwrap(),
            Variant::Color(custom)
        );
        let Variant::PackedFloat32Array(data) = object.get("custom_data_array") else {
            panic!("expected a float array");
        };
        assert_eq!(data.size(), 8);
    }

    #[test]
    fn buffer_and_aabb_reflect_instances() {
        let _guard = setup();
        let mesh_object = Object::new("BoxMesh").unwrap();
        {
            let mut mesh = mesh_object.lock().unwrap();
            mesh.set("size", Variant::Vector3(Vector3::new(2.0, 2.0, 2.0)));
        }
        let mesh_id = object_id(&mesh_object);
        let node = Object::new("MultiMesh").unwrap();
        let mut object = node.lock().unwrap();
        object.set("mesh", Variant::Object(mesh_id));
        object.set("instance_count", Variant::Int(2));
        object
            .call(
                "set_instance_transform",
                &[
                    Variant::Int(0),
                    Variant::Transform3D(Transform3D::new(
                        Basis::IDENTITY,
                        Vector3::new(0.0, 0.0, 0.0),
                    )),
                ],
            )
            .unwrap();
        object
            .call(
                "set_instance_transform",
                &[
                    Variant::Int(1),
                    Variant::Transform3D(Transform3D::new(
                        Basis::IDENTITY,
                        Vector3::new(10.0, 0.0, 0.0),
                    )),
                ],
            )
            .unwrap();
        let Variant::Aabb(aabb) = object.call("get_aabb", &[]).unwrap() else {
            panic!("expected an aabb");
        };
        assert!((aabb.size.x - 12.0).abs() < 0.1, "merged aabb spans both instances: {aabb:?}");
        let Variant::PackedFloat32Array(buffer) = object.get("buffer") else {
            panic!("expected a buffer");
        };
        assert_eq!(buffer.size(), 24);
        object.set("buffer", Variant::PackedFloat32Array(buffer));
        assert_eq!(object.get("instance_count"), Variant::Int(2));
    }

    #[test]
    fn multimesh_instance_aabb_comes_from_the_resource() {
        let _guard = setup();
        let node = Object::new("MultiMeshInstance3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(
            object.call("get_aabb", &[]).unwrap(),
            Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ZERO))
        );
        assert_eq!(object.get("layers"), Variant::Int(1));
    }
}
