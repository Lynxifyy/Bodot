//! `PrimitiveMesh` and its procedural subclasses (`scene/resources/primitive_mesh.cpp`
//! and the per-shape files under `scene/resources/`).
//!
//! Each subclass generates the surface arrays upstream's `_create_mesh_array`
//! returns and stores them on the `Mesh` base state, so `get_aabb`,
//! `surface_get_arrays`, `create_trimesh_shape` and `MeshInstance3D` all work
//! without knowing about primitives.

use crate::mesh_3d::{init_mesh_3d_classes, primitive_type, MeshState, MeshSurface};
use bodot_core::math::{Aabb, Basis, Vector2, Vector3};
use bodot_core::object::{
    class_db, method, property, register_class, ClassInfo, Object, PropertyDef,
};
use bodot_core::string::GString;
use bodot_core::variant::{
    Array, Dictionary, PackedFloat32Array, PackedInt32Array, PackedVector2Array,
    PackedVector3Array, Variant, VariantType,
};

pub mod orientation {
    pub const FACE_Z: i64 = 0;
    pub const FACE_X: i64 = 1;
    pub const FACE_Y: i64 = 2;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimitiveKind {
    Base,
    Plane,
    Box,
    Sphere,
    Cylinder,
    Capsule,
    Torus,
    Prism,
    Quad,
    Point,
    Text,
}

#[derive(Clone, Debug)]
pub struct PrimitiveMeshState {
    pub kind: PrimitiveKind,
    pub add_uv2: bool,
    pub custom_aabb: Option<Aabb>,
    pub flip_faces: bool,
    pub material: Option<u64>,
    pub uv2_padding: f32,
    pub arrays: Dictionary,
    pub size: Vector3,
    pub plane_size: Vector2,
    pub center_offset: Vector3,
    pub orientation: i64,
    pub subdivide_width: i64,
    pub subdivide_height: i64,
    pub subdivide_depth: i64,
    pub radius: f32,
    pub height: f32,
    pub radial_segments: i64,
    pub rings: i64,
    pub is_hemisphere: bool,
    pub top_radius: f32,
    pub bottom_radius: f32,
    pub cap_top: bool,
    pub cap_bottom: bool,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub ring_segments: i64,
    pub left_to_right: f32,
    pub text: String,
    pub autowrap_mode: i64,
    pub curve_step: f32,
    pub depth: f32,
    pub font: Option<u64>,
    pub font_size: i64,
    pub horizontal_alignment: i64,
    pub justification_flags: i64,
    pub language: String,
    pub line_spacing: f32,
    pub offset: Vector2,
    pub pixel_size: f32,
    pub bidi_override: i64,
    pub bidi_options: Array,
    pub text_direction: i64,
    pub uppercase: bool,
    pub vertical_alignment: i64,
    pub width: f32,
}

impl Default for PrimitiveMeshState {
    fn default() -> Self {
        Self {
            kind: PrimitiveKind::Base,
            add_uv2: false,
            custom_aabb: None,
            flip_faces: false,
            material: None,
            uv2_padding: 2.0,
            arrays: Dictionary::new(),
            size: Vector3::ONE,
            plane_size: Vector2::new(2.0, 2.0),
            center_offset: Vector3::ZERO,
            orientation: orientation::FACE_Z,
            subdivide_width: 0,
            subdivide_height: 0,
            subdivide_depth: 0,
            radius: 0.5,
            height: 1.0,
            radial_segments: 64,
            rings: 32,
            is_hemisphere: false,
            top_radius: 0.5,
            bottom_radius: 0.5,
            cap_top: true,
            cap_bottom: true,
            inner_radius: 0.5,
            outer_radius: 1.0,
            ring_segments: 32,
            left_to_right: 0.5,
            text: String::new(),
            autowrap_mode: 3,
            curve_step: 0.5,
            depth: 0.05,
            font: None,
            font_size: 16,
            horizontal_alignment: 1,
            justification_flags: 3,
            language: String::new(),
            line_spacing: 0.0,
            offset: Vector2::ZERO,
            pixel_size: 0.01,
            bidi_override: 0,
            bidi_options: Array::new(),
            text_direction: 0,
            uppercase: false,
            vertical_alignment: 1,
            width: 500.0,
        }
    }
}

impl PrimitiveMeshState {
    fn of(kind: PrimitiveKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

fn primitive(object: &Object) -> Option<&PrimitiveMeshState> {
    object.state::<PrimitiveMeshState>()
}

fn set_primitive(object: &mut Object, apply: impl FnOnce(&mut PrimitiveMeshState)) {
    if let Some(state) = object.state_mut::<PrimitiveMeshState>() {
        apply(state);
    }
    rebuild(object);
}

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

fn tangent_for(normal: Vector3) -> Vector3 {
    let axis = if normal.y.abs() < 0.9 {
        Vector3::new(0.0, 1.0, 0.0)
    } else {
        Vector3::new(1.0, 0.0, 0.0)
    };
    axis.cross(normal).normalized()
}

fn orientation_basis(orientation: i64) -> Basis {
    match orientation {
        orientation::FACE_X => Basis::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), std::f32::consts::FRAC_PI_2),
        orientation::FACE_Y => Basis::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), -std::f32::consts::FRAC_PI_2),
        _ => Basis::IDENTITY,
    }
}

#[derive(Default)]
struct Builder {
    vertices: Vec<Vector3>,
    normals: Vec<Vector3>,
    uvs: Vec<Vector2>,
    indices: Vec<i32>,
}

impl Builder {
    fn vertex(&mut self, position: Vector3, normal: Vector3, uv: Vector2) -> i32 {
        let index = self.vertices.len() as i32;
        self.vertices.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        index
    }

    fn triangle(&mut self, a: i32, b: i32, c: i32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    fn quad(&mut self, a: i32, b: i32, c: i32, d: i32) {
        self.triangle(a, b, c);
        self.triangle(a, c, d);
    }

    fn into_arrays(self, state: &PrimitiveMeshState) -> Dictionary {
        let arrays = Dictionary::new();
        let mut vertices = PackedVector3Array::new();
        for vertex in &self.vertices {
            vertices.push_back(*vertex);
        }
        let mut normals = PackedVector3Array::new();
        for normal in &self.normals {
            normals.push_back(*normal);
        }
        let mut tangents = PackedFloat32Array::new();
        for normal in &self.normals {
            let tangent = tangent_for(*normal);
            tangents.push_back(tangent.x);
            tangents.push_back(tangent.y);
            tangents.push_back(tangent.z);
            tangents.push_back(1.0);
        }
        let mut uvs = PackedVector2Array::new();
        for uv in &self.uvs {
            uvs.push_back(*uv);
        }
        let mut indices = PackedInt32Array::new();
        let mut index_list = self.indices;
        if state.flip_faces {
            for triangle in index_list.chunks_mut(3) {
                triangle.reverse();
            }
        }
        for index in index_list {
            indices.push_back(index);
        }
        arrays.insert(key("vertices"), Variant::PackedVector3Array(vertices));
        arrays.insert(key("normals"), Variant::PackedVector3Array(normals));
        arrays.insert(key("tangents"), Variant::PackedFloat32Array(tangents));
        arrays.insert(key("uvs"), Variant::PackedVector2Array(uvs));
        if state.add_uv2 {
            let padding = state.uv2_padding;
            let mut uv2s = PackedVector2Array::new();
            for uv in &self.uvs {
                uv2s.push_back(Vector2::new(uv.x + padding, uv.y + padding));
            }
            arrays.insert(key("uv2s"), Variant::PackedVector2Array(uv2s));
        }
        arrays.insert(key("index"), Variant::PackedInt32Array(indices));
        arrays.insert(key("primitive"), Variant::Int(primitive_type::TRIANGLES));
        arrays
    }
}

fn build_plane(state: &PrimitiveMeshState) -> Builder {
    let mut builder = Builder::default();
    let columns = (state.subdivide_width.max(0) + 2) as usize;
    let rows = (state.subdivide_depth.max(0) + 2) as usize;
    let basis = orientation_basis(state.orientation);
    let normal = basis * Vector3::new(0.0, 0.0, 1.0);
    for row in 0..rows {
        for column in 0..columns {
            let u = column as f32 / (columns - 1) as f32;
            let v = row as f32 / (rows - 1) as f32;
            let local = Vector3::new(
                (u - 0.5) * state.plane_size.x,
                (v - 0.5) * state.plane_size.y,
                0.0,
            );
            builder.vertex(
                basis * local + state.center_offset,
                normal,
                Vector2::new(u, v),
            );
        }
    }
    for row in 0..rows - 1 {
        for column in 0..columns - 1 {
            let a = (row * columns + column) as i32;
            let b = a + 1;
            let c = a + columns as i32 + 1;
            let d = a + columns as i32;
            builder.quad(a, b, c, d);
        }
    }
    builder
}

fn build_box(state: &PrimitiveMeshState) -> Builder {
    let mut builder = Builder::default();
    let half = state.size * 0.5;
    // (normal, u axis, v axis, u subdivisions, v subdivisions) per face.
    let faces: [(Vector3, Vector3, Vector3, i64, i64); 6] = [
        (Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.0, 0.0, 1.0), Vector3::new(0.0, 1.0, 0.0), state.subdivide_depth, state.subdivide_height),
        (Vector3::new(-1.0, 0.0, 0.0), Vector3::new(0.0, 1.0, 0.0), Vector3::new(0.0, 0.0, 1.0), state.subdivide_height, state.subdivide_depth),
        (Vector3::new(0.0, 1.0, 0.0), Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.0, 0.0, 1.0), state.subdivide_width, state.subdivide_depth),
        (Vector3::new(0.0, -1.0, 0.0), Vector3::new(0.0, 0.0, 1.0), Vector3::new(1.0, 0.0, 0.0), state.subdivide_depth, state.subdivide_width),
        (Vector3::new(0.0, 0.0, 1.0), Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.0, 1.0, 0.0), state.subdivide_width, state.subdivide_height),
        (Vector3::new(0.0, 0.0, -1.0), Vector3::new(0.0, 1.0, 0.0), Vector3::new(1.0, 0.0, 0.0), state.subdivide_height, state.subdivide_width),
    ];
    for (normal, right, up, subdiv_u, subdiv_v) in faces {
        let center = Vector3::new(normal.x * half.x, normal.y * half.y, normal.z * half.z);
        let extent_right = right.x.abs() * half.x + right.y.abs() * half.y + right.z.abs() * half.z;
        let extent_up = up.x.abs() * half.x + up.y.abs() * half.y + up.z.abs() * half.z;
        let columns = (subdiv_u.max(0) + 2) as usize;
        let rows = (subdiv_v.max(0) + 2) as usize;
        for row in 0..rows {
            for column in 0..columns {
                let u = column as f32 / (columns - 1) as f32;
                let v = row as f32 / (rows - 1) as f32;
                let position =
                    center + right * ((u - 0.5) * 2.0 * extent_right) + up * ((v - 0.5) * 2.0 * extent_up);
                builder.vertex(position, normal, Vector2::new(u, v));
            }
        }
        let base = (builder.vertices.len() - columns * rows) as i32;
        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let a = base + (row * columns + column) as i32;
                let b = a + 1;
                let c = a + columns as i32 + 1;
                let d = a + columns as i32;
                builder.quad(a, b, c, d);
            }
        }
    }
    builder
}

fn build_sphere(state: &PrimitiveMeshState) -> Builder {
    let mut builder = Builder::default();
    let rings = state.rings.max(2) as usize;
    let segments = state.radial_segments.max(3) as usize;
    let half_height = state.height * 0.5;
    let end = if state.is_hemisphere {
        std::f32::consts::FRAC_PI_2
    } else {
        std::f32::consts::PI
    };
    for ring in 0..=rings {
        let phi = end * ring as f32 / rings as f32;
        for segment in 0..=segments {
            let theta = std::f32::consts::TAU * segment as f32 / segments as f32;
            let position = Vector3::new(
                phi.sin() * theta.cos() * state.radius,
                phi.cos() * half_height,
                phi.sin() * theta.sin() * state.radius,
            );
            let normal = Vector3::new(
                position.x / (state.radius * state.radius),
                position.y / (half_height * half_height),
                position.z / (state.radius * state.radius),
            )
            .normalized();
            builder.vertex(
                position,
                normal,
                Vector2::new(
                    segment as f32 / segments as f32,
                    ring as f32 / rings as f32,
                ),
            );
        }
    }
    let stride = segments + 1;
    for ring in 0..rings {
        for segment in 0..segments {
            let a = (ring * stride + segment) as i32;
            let b = a + 1;
            let c = a + stride as i32 + 1;
            let d = a + stride as i32;
            builder.quad(a, b, c, d);
        }
    }
    builder
}

fn build_cylinder(state: &PrimitiveMeshState) -> Builder {
    let mut builder = Builder::default();
    let rings = state.rings.max(1) as usize;
    let segments = state.radial_segments.max(3) as usize;
    let half_height = state.height * 0.5;
    let slope = (state.bottom_radius - state.top_radius) / state.height;
    for ring in 0..=rings {
        let t = ring as f32 / rings as f32;
        let radius = state.bottom_radius + (state.top_radius - state.bottom_radius) * t;
        let y = -half_height + state.height * t;
        for segment in 0..=segments {
            let theta = std::f32::consts::TAU * segment as f32 / segments as f32;
            let normal = Vector3::new(theta.cos(), slope, theta.sin()).normalized();
            builder.vertex(
                Vector3::new(radius * theta.cos(), y, radius * theta.sin()),
                normal,
                Vector2::new(segment as f32 / segments as f32, t),
            );
        }
    }
    let stride = segments + 1;
    for ring in 0..rings {
        for segment in 0..segments {
            let a = (ring * stride + segment) as i32;
            let b = a + 1;
            let c = a + stride as i32 + 1;
            let d = a + stride as i32;
            builder.quad(a, b, c, d);
        }
    }
    for (cap, radius, y, normal) in [
        (state.cap_top, state.top_radius, half_height, Vector3::new(0.0, 1.0, 0.0)),
        (state.cap_bottom, state.bottom_radius, -half_height, Vector3::new(0.0, -1.0, 0.0)),
    ] {
        if !cap || radius <= 0.0 {
            continue;
        }
        let center = builder.vertex(Vector3::new(0.0, y, 0.0), normal, Vector2::new(0.5, 0.5));
        let first = builder.vertex(
            Vector3::new(radius, y, 0.0),
            normal,
            Vector2::new(1.0, 0.5),
        );
        let mut previous = first;
        for segment in 1..=segments {
            let theta = std::f32::consts::TAU * segment as f32 / segments as f32;
            let current = builder.vertex(
                Vector3::new(radius * theta.cos(), y, radius * theta.sin()),
                normal,
                Vector2::new(0.5 + 0.5 * theta.cos(), 0.5 + 0.5 * theta.sin()),
            );
            builder.triangle(center, previous, current);
            previous = current;
        }
    }
    builder
}

fn build_capsule(state: &PrimitiveMeshState) -> Builder {
    let mut builder = Builder::default();
    let rings = state.rings.max(2) as usize;
    let segments = state.radial_segments.max(3) as usize;
    let radius = state.radius;
    let cylinder_height = (state.height - 2.0 * radius).max(0.0);
    let half = cylinder_height * 0.5;
    let mut row = 0;
    let total_rows = rings * 2 + 2;
    for hemisphere in 0..2 {
        for ring in 0..=rings {
            let phi = std::f32::consts::FRAC_PI_2 * ring as f32 / rings as f32;
            let (sign, base) = if hemisphere == 0 { (1.0, half) } else { (-1.0, -half) };
            let y = base + sign * phi.sin() * radius;
            let ring_radius = phi.cos() * radius;
            for segment in 0..=segments {
                let theta = std::f32::consts::TAU * segment as f32 / segments as f32;
                let normal = Vector3::new(
                    phi.cos() * theta.cos(),
                    sign * phi.sin(),
                    phi.cos() * theta.sin(),
                )
                .normalized();
                builder.vertex(
                    Vector3::new(ring_radius * theta.cos(), y, ring_radius * theta.sin()),
                    normal,
                    Vector2::new(
                        segment as f32 / segments as f32,
                        row as f32 / (total_rows - 1) as f32,
                    ),
                );
            }
            row += 1;
        }
    }
    let stride = segments + 1;
    for ring in 0..(row - 1) {
        for segment in 0..segments {
            let a = (ring * stride + segment) as i32;
            let b = a + 1;
            let c = a + stride as i32 + 1;
            let d = a + stride as i32;
            builder.quad(a, b, c, d);
        }
    }
    builder
}

fn build_torus(state: &PrimitiveMeshState) -> Builder {
    let mut builder = Builder::default();
    let rings = state.rings.max(3) as usize;
    let ring_segments = state.ring_segments.max(3) as usize;
    let center_radius = (state.inner_radius + state.outer_radius) * 0.5;
    let tube_radius = (state.outer_radius - state.inner_radius) * 0.5;
    for ring in 0..=rings {
        let u = std::f32::consts::TAU * ring as f32 / rings as f32;
        for segment in 0..=ring_segments {
            let v = std::f32::consts::TAU * segment as f32 / ring_segments as f32;
            let position = Vector3::new(
                (center_radius + tube_radius * v.cos()) * u.cos(),
                tube_radius * v.sin(),
                (center_radius + tube_radius * v.cos()) * u.sin(),
            );
            let normal = Vector3::new(v.cos() * u.cos(), v.sin(), v.cos() * u.sin()).normalized();
            builder.vertex(
                position,
                normal,
                Vector2::new(
                    ring as f32 / rings as f32,
                    segment as f32 / ring_segments as f32,
                ),
            );
        }
    }
    let stride = ring_segments + 1;
    for ring in 0..rings {
        for segment in 0..ring_segments {
            let a = (ring * stride + segment) as i32;
            let b = a + 1;
            let c = a + stride as i32 + 1;
            let d = a + stride as i32;
            builder.quad(a, b, c, d);
        }
    }
    builder
}

fn build_prism(state: &PrimitiveMeshState) -> Builder {
    let mut builder = Builder::default();
    let half = state.size * 0.5;
    let apex = state.left_to_right.clamp(0.0, 1.0) * state.size.x - half.x;
    let bottom = Vector3::new(-half.x, -half.y, 0.0);
    let bottom_right = Vector3::new(half.x, -half.y, 0.0);
    let top = Vector3::new(apex, half.y, 0.0);
    let back = Vector3::new(0.0, 0.0, -half.z);
    let front = Vector3::new(0.0, 0.0, half.z);
    let sides = [(bottom, bottom_right), (bottom_right, top), (top, bottom)];
    for (index, (start, end)) in sides.iter().enumerate() {
        let edge = *end - *start;
        let normal = Vector3::new(edge.y, -edge.x, 0.0).normalized();
        let uv = match index {
            0 => (Vector2::new(0.0, 0.0), Vector2::new(1.0, 0.0)),
            1 => (Vector2::new(1.0, 0.0), Vector2::new(0.5, 1.0)),
            _ => (Vector2::new(0.5, 1.0), Vector2::new(0.0, 0.0)),
        };
        let a = builder.vertex(*start + back, normal, uv.0);
        let b = builder.vertex(*end + back, normal, uv.1);
        let c = builder.vertex(*end + front, normal, uv.1);
        let d = builder.vertex(*start + front, normal, uv.0);
        builder.quad(a, b, c, d);
    }
    for (offset, normal, flip) in [
        (back, Vector3::new(0.0, 0.0, -1.0), false),
        (front, Vector3::new(0.0, 0.0, 1.0), true),
    ] {
        let a = builder.vertex(bottom + offset, normal, Vector2::new(0.0, 0.0));
        let b = builder.vertex(bottom_right + offset, normal, Vector2::new(1.0, 0.0));
        let c = builder.vertex(top + offset, normal, Vector2::new(apex, 1.0));
        if flip {
            builder.triangle(a, c, b);
        } else {
            builder.triangle(a, b, c);
        }
    }
    builder
}

fn generate(state: &PrimitiveMeshState) -> Builder {
    match state.kind {
        PrimitiveKind::Plane | PrimitiveKind::Quad => build_plane(state),
        PrimitiveKind::Box => build_box(state),
        PrimitiveKind::Sphere => build_sphere(state),
        PrimitiveKind::Cylinder => build_cylinder(state),
        PrimitiveKind::Capsule => build_capsule(state),
        PrimitiveKind::Torus => build_torus(state),
        PrimitiveKind::Prism => build_prism(state),
        PrimitiveKind::Point | PrimitiveKind::Text | PrimitiveKind::Base => Builder::default(),
    }
}

fn rebuild(object: &mut Object) {
    let Some(state) = object.state::<PrimitiveMeshState>() else {
        return;
    };
    let arrays = generate(state).into_arrays(state);
    let custom_aabb = state.custom_aabb;
    let material = state.material;
    if let Some(state) = object.state_mut::<PrimitiveMeshState>() {
        state.arrays = arrays.clone();
    }
    if let Some(mesh) = object.state_mut::<MeshState>() {
        mesh.surfaces.clear();
        if !arrays.is_empty() {
            mesh.surfaces.push(MeshSurface {
                arrays,
                name: "surface_0".to_string(),
                material,
            });
        }
        mesh.custom_aabb = custom_aabb;
    }
}

// ------------------------------------------------------------- PrimitiveMesh

fn m_get_mesh_arrays(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let needs_build = primitive(object).map(|state| state.arrays.is_empty()).unwrap_or(false);
    if needs_build {
        rebuild(object);
    }
    Ok(Variant::Dictionary(
        primitive(object)
            .map(|state| state.arrays.clone())
            .unwrap_or_default(),
    ))
}

fn m_create_mesh_array(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    m_get_mesh_arrays(object, &[])
}

fn m_request_update(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    rebuild(object);
    Ok(Variant::Nil)
}

fn g_add_uv2(object: &Object) -> Variant {
    Variant::Bool(primitive(object).map(|state| state.add_uv2).unwrap_or(false))
}

fn s_add_uv2(object: &mut Object, value: Variant) {
    let add_uv2 = value.as_bool();
    set_primitive(object, |state| state.add_uv2 = add_uv2);
}

fn g_flip_faces(object: &Object) -> Variant {
    Variant::Bool(primitive(object).map(|state| state.flip_faces).unwrap_or(false))
}

fn s_flip_faces(object: &mut Object, value: Variant) {
    let flip_faces = value.as_bool();
    set_primitive(object, |state| state.flip_faces = flip_faces);
}

fn g_uv2_padding(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.uv2_padding as f64).unwrap_or(2.0))
}

fn s_uv2_padding(object: &mut Object, value: Variant) {
    let padding = value.as_float() as f32;
    set_primitive(object, |state| state.uv2_padding = padding);
}

fn g_material(object: &Object) -> Variant {
    match primitive(object).and_then(|state| state.material) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_material(object: &mut Object, value: Variant) {
    let material = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    set_primitive(object, |state| state.material = material);
}

fn g_custom_aabb(object: &Object) -> Variant {
    Variant::Aabb(
        primitive(object)
            .and_then(|state| state.custom_aabb)
            .unwrap_or(Aabb::new(Vector3::ZERO, Vector3::ZERO)),
    )
}

fn s_custom_aabb(object: &mut Object, value: Variant) {
    let custom_aabb = match value {
        Variant::Aabb(aabb) if aabb.size != Vector3::ZERO => Some(aabb),
        _ => None,
    };
    set_primitive(object, |state| state.custom_aabb = custom_aabb);
}

// ------------------------------------------------------------- PlaneMesh

fn g_plane_size(object: &Object) -> Variant {
    Variant::Vector2(primitive(object).map(|state| state.plane_size).unwrap_or(Vector2::ONE))
}

fn s_plane_size(object: &mut Object, value: Variant) {
    let size = match value {
        Variant::Vector2(size) => size,
        _ => Vector2::ONE,
    };
    set_primitive(object, |state| state.plane_size = size);
}

fn g_center_offset(object: &Object) -> Variant {
    Variant::Vector3(
        primitive(object)
            .map(|state| state.center_offset)
            .unwrap_or(Vector3::ZERO),
    )
}

fn s_center_offset(object: &mut Object, value: Variant) {
    let offset = match value {
        Variant::Vector3(offset) => offset,
        _ => Vector3::ZERO,
    };
    set_primitive(object, |state| state.center_offset = offset);
}

fn g_orientation(object: &Object) -> Variant {
    Variant::Int(primitive(object).map(|state| state.orientation).unwrap_or(0))
}

fn s_orientation(object: &mut Object, value: Variant) {
    let orientation = value.as_int();
    set_primitive(object, |state| state.orientation = orientation);
}

// ------------------------------------------------------------- BoxMesh

fn g_size(object: &Object) -> Variant {
    Variant::Vector3(primitive(object).map(|state| state.size).unwrap_or(Vector3::ONE))
}

fn s_size(object: &mut Object, value: Variant) {
    let size = match value {
        Variant::Vector3(size) => size,
        _ => Vector3::ONE,
    };
    set_primitive(object, |state| state.size = size);
}

fn g_radius(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.radius as f64).unwrap_or(0.5))
}

fn s_radius(object: &mut Object, value: Variant) {
    let radius = value.as_float() as f32;
    set_primitive(object, |state| state.radius = radius.max(0.0));
}

fn g_height(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.height as f64).unwrap_or(1.0))
}

fn s_height(object: &mut Object, value: Variant) {
    let height = value.as_float() as f32;
    set_primitive(object, |state| state.height = height.max(0.0));
}

fn g_radial_segments(object: &Object) -> Variant {
    Variant::Int(primitive(object).map(|state| state.radial_segments).unwrap_or(64))
}

fn s_radial_segments(object: &mut Object, value: Variant) {
    let segments = value.as_int().max(3);
    set_primitive(object, |state| state.radial_segments = segments);
}

fn g_rings(object: &Object) -> Variant {
    Variant::Int(primitive(object).map(|state| state.rings).unwrap_or(32))
}

fn s_rings(object: &mut Object, value: Variant) {
    let rings = value.as_int().max(2);
    set_primitive(object, |state| state.rings = rings);
}

fn g_ring_segments(object: &Object) -> Variant {
    Variant::Int(primitive(object).map(|state| state.ring_segments).unwrap_or(32))
}

fn s_ring_segments(object: &mut Object, value: Variant) {
    let segments = value.as_int().max(3);
    set_primitive(object, |state| state.ring_segments = segments);
}

fn g_is_hemisphere(object: &Object) -> Variant {
    Variant::Bool(primitive(object).map(|state| state.is_hemisphere).unwrap_or(false))
}

fn s_is_hemisphere(object: &mut Object, value: Variant) {
    let hemisphere = value.as_bool();
    set_primitive(object, |state| state.is_hemisphere = hemisphere);
}

fn g_top_radius(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.top_radius as f64).unwrap_or(0.5))
}

fn s_top_radius(object: &mut Object, value: Variant) {
    let radius = value.as_float() as f32;
    set_primitive(object, |state| state.top_radius = radius.max(0.0));
}

fn g_bottom_radius(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.bottom_radius as f64).unwrap_or(0.5))
}

fn s_bottom_radius(object: &mut Object, value: Variant) {
    let radius = value.as_float() as f32;
    set_primitive(object, |state| state.bottom_radius = radius.max(0.0));
}

fn g_cap_top(object: &Object) -> Variant {
    Variant::Bool(primitive(object).map(|state| state.cap_top).unwrap_or(true))
}

fn s_cap_top(object: &mut Object, value: Variant) {
    let cap = value.as_bool();
    set_primitive(object, |state| state.cap_top = cap);
}

fn g_cap_bottom(object: &Object) -> Variant {
    Variant::Bool(primitive(object).map(|state| state.cap_bottom).unwrap_or(true))
}

fn s_cap_bottom(object: &mut Object, value: Variant) {
    let cap = value.as_bool();
    set_primitive(object, |state| state.cap_bottom = cap);
}

fn g_inner_radius(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.inner_radius as f64).unwrap_or(0.5))
}

fn s_inner_radius(object: &mut Object, value: Variant) {
    let radius = value.as_float() as f32;
    set_primitive(object, |state| state.inner_radius = radius.max(0.0));
}

fn g_outer_radius(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.outer_radius as f64).unwrap_or(1.0))
}

fn s_outer_radius(object: &mut Object, value: Variant) {
    let radius = value.as_float() as f32;
    set_primitive(object, |state| state.outer_radius = radius.max(0.0));
}

fn g_left_to_right(object: &Object) -> Variant {
    Variant::Float(primitive(object).map(|state| state.left_to_right as f64).unwrap_or(0.5))
}

fn s_left_to_right(object: &mut Object, value: Variant) {
    let value = value.as_float() as f32;
    set_primitive(object, |state| state.left_to_right = value.clamp(0.0, 1.0));
}

fn g_text(object: &Object) -> Variant {
    Variant::String(GString::from_utf8(
        primitive(object).map(|state| state.text.as_str()).unwrap_or(""),
    ))
}

fn s_text(object: &mut Object, value: Variant) {
    let text = match value {
        Variant::String(text) => text.to_string(),
        _ => String::new(),
    };
    set_primitive(object, |state| state.text = text);
}

fn int_property(
    name: &'static str,
    getter: bodot_core::object::GetterFn,
    setter: bodot_core::object::SetterFn,
) -> PropertyDef {
    property(name, VariantType::Int, getter, setter)
}

macro_rules! subdivision_property {
    ($name:literal, $field:ident) => {
        property(
            $name,
            VariantType::Int,
            |object| Variant::Int(primitive(object).map(|state| state.$field).unwrap_or(0)),
            |object, value| {
                let value = value.as_int().max(0);
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
}

macro_rules! text_prop {
    ($name:literal, $field:ident, Float, $default:expr) => {
        property(
            $name,
            VariantType::Float,
            |object| {
                Variant::Float(
                    primitive(object)
                        .map(|state| state.$field as f64)
                        .unwrap_or($default as f64),
                )
            },
            |object, value| {
                let value = value.as_float() as f32;
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
    ($name:literal, $field:ident, Int, $default:expr) => {
        property(
            $name,
            VariantType::Int,
            |object| {
                Variant::Int(primitive(object).map(|state| state.$field).unwrap_or($default))
            },
            |object, value| {
                let value = value.as_int();
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
    ($name:literal, $field:ident, Bool, $default:expr) => {
        property(
            $name,
            VariantType::Bool,
            |object| {
                Variant::Bool(primitive(object).map(|state| state.$field).unwrap_or($default))
            },
            |object, value| {
                let value = value.as_bool();
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
    ($name:literal, $field:ident, String) => {
        property(
            $name,
            VariantType::String,
            |object| {
                Variant::String(GString::from_utf8(
                    primitive(object)
                        .map(|state| state.$field.as_str())
                        .unwrap_or(""),
                ))
            },
            |object, value| {
                let value = match value {
                    Variant::String(text) => text.to_string(),
                    _ => String::new(),
                };
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
    ($name:literal, $field:ident, Object) => {
        property(
            $name,
            VariantType::Object,
            |object| match primitive(object).and_then(|state| state.$field) {
                Some(id) => Variant::Object(id),
                None => Variant::Nil,
            },
            |object, value| {
                let value = match value {
                    Variant::Object(id) => Some(id),
                    _ => None,
                };
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
    ($name:literal, $field:ident, Vector2) => {
        property(
            $name,
            VariantType::Vector2,
            |object| {
                Variant::Vector2(
                    primitive(object)
                        .map(|state| state.$field)
                        .unwrap_or(Vector2::ZERO),
                )
            },
            |object, value| {
                let value = match value {
                    Variant::Vector2(value) => value,
                    _ => Vector2::ZERO,
                };
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
    ($name:literal, $field:ident, Array) => {
        property(
            $name,
            VariantType::Array,
            |object| {
                Variant::Array(
                    primitive(object)
                        .map(|state| state.$field.clone())
                        .unwrap_or_default(),
                )
            },
            |object, value| {
                let value = match value {
                    Variant::Array(array) => array,
                    _ => Array::new(),
                };
                set_primitive(object, |state| state.$field = value);
            },
        )
    };
}

/// Registers `PrimitiveMesh` and every procedural subclass.
pub fn init_primitive_mesh_classes() {
    init_mesh_3d_classes();
    if class_db().class_exists("PrimitiveMesh") {
        return;
    }

    let base = ClassInfo::new("PrimitiveMesh", Some("Mesh"))
        .constructor(|| Box::new(PrimitiveMeshState::of(PrimitiveKind::Base)))
        .method(method("_create_mesh_array", &[], VariantType::Dictionary, m_create_mesh_array))
        .method(method("get_mesh_arrays", &[], VariantType::Dictionary, m_get_mesh_arrays))
        .method(method("request_update", &[], VariantType::Nil, m_request_update))
        .property(property("add_uv2", VariantType::Bool, g_add_uv2, s_add_uv2))
        .property(property("custom_aabb", VariantType::Aabb, g_custom_aabb, s_custom_aabb))
        .property(property("flip_faces", VariantType::Bool, g_flip_faces, s_flip_faces))
        .property(property("material", VariantType::Object, g_material, s_material))
        .property(property(
            "uv2_padding",
            VariantType::Float,
            g_uv2_padding,
            s_uv2_padding,
        ));
    register_class(base).expect("PrimitiveMesh");

    let plane = ClassInfo::new("PlaneMesh", Some("PrimitiveMesh"))
        .constructor(|| Box::new(PrimitiveMeshState::of(PrimitiveKind::Plane)))
        .property(property("center_offset", VariantType::Vector3, g_center_offset, s_center_offset))
        .property(property("orientation", VariantType::Int, g_orientation, s_orientation))
        .property(property("size", VariantType::Vector2, g_plane_size, s_plane_size))
        .property(subdivision_property!("subdivide_width", subdivide_width))
        .property(subdivision_property!("subdivide_depth", subdivide_depth));
    register_class(plane).expect("PlaneMesh");

    let quad = ClassInfo::new("QuadMesh", Some("PlaneMesh"))
        .constructor(|| {
            Box::new(PrimitiveMeshState {
                kind: PrimitiveKind::Quad,
                plane_size: Vector2::ONE,
                ..PrimitiveMeshState::default()
            })
        })
        .property(property("size", VariantType::Vector2, g_plane_size, s_plane_size))
        .property(property("orientation", VariantType::Int, g_orientation, s_orientation));
    register_class(quad).expect("QuadMesh");

    let box_mesh = ClassInfo::new("BoxMesh", Some("PrimitiveMesh"))
        .constructor(|| Box::new(PrimitiveMeshState::of(PrimitiveKind::Box)))
        .property(property("size", VariantType::Vector3, g_size, s_size))
        .property(subdivision_property!("subdivide_width", subdivide_width))
        .property(subdivision_property!("subdivide_height", subdivide_height))
        .property(subdivision_property!("subdivide_depth", subdivide_depth));
    register_class(box_mesh).expect("BoxMesh");

    let sphere = ClassInfo::new("SphereMesh", Some("PrimitiveMesh"))
        .constructor(|| Box::new(PrimitiveMeshState::of(PrimitiveKind::Sphere)))
        .property(property("height", VariantType::Float, g_height, s_height))
        .property(property("is_hemisphere", VariantType::Bool, g_is_hemisphere, s_is_hemisphere))
        .property(int_property("radial_segments", g_radial_segments, s_radial_segments))
        .property(property("radius", VariantType::Float, g_radius, s_radius))
        .property(int_property("rings", g_rings, s_rings));
    register_class(sphere).expect("SphereMesh");

    let cylinder = ClassInfo::new("CylinderMesh", Some("PrimitiveMesh"))
        .constructor(|| {
            Box::new(PrimitiveMeshState {
                kind: PrimitiveKind::Cylinder,
                rings: 4,
                height: 2.0,
                ..PrimitiveMeshState::default()
            })
        })
        .property(property("bottom_radius", VariantType::Float, g_bottom_radius, s_bottom_radius))
        .property(property("cap_bottom", VariantType::Bool, g_cap_bottom, s_cap_bottom))
        .property(property("cap_top", VariantType::Bool, g_cap_top, s_cap_top))
        .property(property("height", VariantType::Float, g_height, s_height))
        .property(int_property("radial_segments", g_radial_segments, s_radial_segments))
        .property(int_property("rings", g_rings, s_rings))
        .property(property("top_radius", VariantType::Float, g_top_radius, s_top_radius));
    register_class(cylinder).expect("CylinderMesh");

    let capsule = ClassInfo::new("CapsuleMesh", Some("PrimitiveMesh"))
        .constructor(|| {
            Box::new(PrimitiveMeshState {
                kind: PrimitiveKind::Capsule,
                rings: 8,
                height: 2.0,
                ..PrimitiveMeshState::default()
            })
        })
        .property(property("height", VariantType::Float, g_height, s_height))
        .property(int_property("radial_segments", g_radial_segments, s_radial_segments))
        .property(property("radius", VariantType::Float, g_radius, s_radius))
        .property(int_property("rings", g_rings, s_rings));
    register_class(capsule).expect("CapsuleMesh");

    let torus = ClassInfo::new("TorusMesh", Some("PrimitiveMesh"))
        .constructor(|| {
            Box::new(PrimitiveMeshState {
                kind: PrimitiveKind::Torus,
                rings: 64,
                ..PrimitiveMeshState::default()
            })
        })
        .property(property("inner_radius", VariantType::Float, g_inner_radius, s_inner_radius))
        .property(property("outer_radius", VariantType::Float, g_outer_radius, s_outer_radius))
        .property(int_property("ring_segments", g_ring_segments, s_ring_segments))
        .property(int_property("rings", g_rings, s_rings));
    register_class(torus).expect("TorusMesh");

    let prism = ClassInfo::new("PrismMesh", Some("PrimitiveMesh"))
        .constructor(|| Box::new(PrimitiveMeshState::of(PrimitiveKind::Prism)))
        .property(property("left_to_right", VariantType::Float, g_left_to_right, s_left_to_right))
        .property(property("size", VariantType::Vector3, g_size, s_size))
        .property(subdivision_property!("subdivide_width", subdivide_width))
        .property(subdivision_property!("subdivide_height", subdivide_height))
        .property(subdivision_property!("subdivide_depth", subdivide_depth));
    register_class(prism).expect("PrismMesh");

    let point = ClassInfo::new("PointMesh", Some("PrimitiveMesh"))
        .constructor(|| Box::new(PrimitiveMeshState::of(PrimitiveKind::Point)));
    register_class(point).expect("PointMesh");

    let text = ClassInfo::new("TextMesh", Some("PrimitiveMesh"))
        .constructor(|| Box::new(PrimitiveMeshState::of(PrimitiveKind::Text)))
        .property(property("text", VariantType::String, g_text, s_text))
        .property(text_prop!("autowrap_mode", autowrap_mode, Int, 3))
        .property(text_prop!("curve_step", curve_step, Float, 0.5))
        .property(text_prop!("depth", depth, Float, 0.05))
        .property(text_prop!("font", font, Object))
        .property(text_prop!("font_size", font_size, Int, 16))
        .property(text_prop!(
            "horizontal_alignment",
            horizontal_alignment,
            Int,
            1
        ))
        .property(text_prop!("justification_flags", justification_flags, Int, 3))
        .property(text_prop!("language", language, String))
        .property(text_prop!("line_spacing", line_spacing, Float, 0.0))
        .property(text_prop!("offset", offset, Vector2))
        .property(text_prop!("pixel_size", pixel_size, Float, 0.01))
        .property(text_prop!(
            "structured_text_bidi_override",
            bidi_override,
            Int,
            0
        ))
        .property(text_prop!(
            "structured_text_bidi_override_options",
            bidi_options,
            Array
        ))
        .property(text_prop!("text_direction", text_direction, Int, 0))
        .property(text_prop!("uppercase", uppercase, Bool, false))
        .property(text_prop!("vertical_alignment", vertical_alignment, Int, 1))
        .property(text_prop!("width", width, Float, 500.0));
    register_class(text).expect("TextMesh");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh_3d::{MeshState, surface_vertices};
    use bodot_core::object::ObjectHandle;

    fn setup() -> (std::sync::MutexGuard<'static, ()>, ObjectHandle) {
        let guard = crate::test_serial();
        init_primitive_mesh_classes();
        (guard, Object::new("BoxMesh").unwrap())
    }

    fn arrays_of(object: &ObjectHandle) -> Dictionary {
        let mut object = object.lock().unwrap();
        match object.call("get_mesh_arrays", &[]).unwrap() {
            Variant::Dictionary(arrays) => arrays,
            other => panic!("expected arrays, got {other:?}"),
        }
    }

    fn counts(arrays: &Dictionary) -> (usize, usize) {
        let vertices = match arrays.get(&key("vertices")) {
            Some(Variant::PackedVector3Array(vertices)) => vertices.size(),
            _ => 0,
        };
        let indices = match arrays.get(&key("index")) {
            Some(Variant::PackedInt32Array(indices)) => indices.size(),
            _ => 0,
        };
        (vertices, indices)
    }

    #[test]
    fn box_mesh_builds_six_quads_and_feeds_the_mesh_base() {
        let (_guard, mesh) = setup();
        {
            let mut object = mesh.lock().unwrap();
            object.set("size", Variant::Vector3(Vector3::new(2.0, 4.0, 6.0)));
        }
        let arrays = arrays_of(&mesh);
        assert_eq!(counts(&arrays), (24, 36));
        let Variant::PackedVector3Array(vertices) = arrays.get(&key("vertices")).unwrap() else {
            panic!("expected vertices");
        };
        let min_x = vertices.as_slice().iter().map(|v| v.x).fold(f32::INFINITY, f32::min);
        assert!((min_x + 1.0).abs() < 1e-5);
        let mut object = mesh.lock().unwrap();
        let Variant::Aabb(aabb) = object.call("get_aabb", &[]).unwrap() else {
            panic!("expected an aabb");
        };
        assert!((aabb.size.y - 4.0).abs() < 1e-5 && (aabb.size.z - 6.0).abs() < 1e-5);
        assert_eq!(object.call("get_surface_count", &[]).unwrap(), Variant::Int(1));
        let state = object.state::<MeshState>().unwrap();
        assert_eq!(surface_vertices(&state.surfaces[0]).len(), 24);
    }

    #[test]
    fn flip_faces_reverses_the_winding() {
        let (_guard, mesh) = setup();
        let before = arrays_of(&mesh);
        {
            let mut object = mesh.lock().unwrap();
            object.set("flip_faces", Variant::Bool(true));
        }
        let after = arrays_of(&mesh);
        let Variant::PackedInt32Array(before_indices) = before.get(&key("index")).unwrap() else {
            panic!("expected indices");
        };
        let Variant::PackedInt32Array(after_indices) = after.get(&key("index")).unwrap() else {
            panic!("expected indices");
        };
        let before: Vec<i32> = before_indices.as_slice().to_vec();
        let after: Vec<i32> = after_indices.as_slice().to_vec();
        assert_eq!(&before[0..3], &[after[2], after[1], after[0]]);
    }

    #[test]
    fn primitive_shapes_generate_triangle_surfaces() {
        let (_guard, _mesh) = setup();
        for (class, expected_triangles) in [
            ("PlaneMesh", 2usize),
            ("BoxMesh", 12),
            ("SphereMesh", 64 * 32 * 2),
            ("CylinderMesh", 64 * 4 * 2 + 64 * 2),
            ("CapsuleMesh", 17 * 64 * 2),
            ("TorusMesh", 64 * 32 * 2),
            ("PrismMesh", 8),
            ("QuadMesh", 2),
        ] {
            let object = Object::new(class).unwrap();
            let arrays = arrays_of(&object);
            let (vertices, indices) = counts(&arrays);
            assert_eq!(
                indices / 3,
                expected_triangles,
                "{class} generated the wrong triangle count"
            );
            assert!(vertices > 0 && indices % 3 == 0, "{class} arrays are malformed");
            let mut object = object.lock().unwrap();
            let Variant::Aabb(aabb) = object.call("get_aabb", &[]).unwrap() else {
                panic!("{class} has no aabb");
            };
            assert!(aabb.size.x > 0.0 && aabb.size.y > 0.0, "{class} has an empty aabb");
        }
    }

    #[test]
    fn text_and_point_meshes_register_without_geometry() {
        let (_guard, _mesh) = setup();
        let text = Object::new("TextMesh").unwrap();
        {
            let mut object = text.lock().unwrap();
            object.set("text", Variant::String(GString::from_utf8("hi")));
            let Variant::Dictionary(arrays) = object.call("get_mesh_arrays", &[]).unwrap() else {
                panic!("expected arrays");
            };
            assert_eq!(counts(&arrays), (0, 0));
            assert_eq!(object.get("text"), Variant::String(GString::from_utf8("hi")));
            assert_eq!(object.get("font_size"), Variant::Int(16));
        }
        let base = Object::new("PrimitiveMesh").unwrap();
        assert_eq!(
            base.lock().unwrap().call("get_mesh_arrays", &[]).unwrap(),
            Variant::Dictionary(arrays_of(&Object::new("PointMesh").unwrap()))
        );
        let point = Object::new("PointMesh").unwrap();
        assert_eq!(
            point.lock().unwrap().call("get_surface_count", &[]).unwrap(),
            Variant::Int(0)
        );
    }
}
