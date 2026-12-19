//! `SurfaceTool` and `ImmediateMesh` (`scene/resources/surface_tool.cpp`,
//! `scene/resources/immediate_mesh.cpp`).
//!
//! Both are builders that end up producing the same surface-array dictionaries
//! `ArrayMesh::add_surface_from_arrays` consumes.

use crate::mesh_3d::{init_mesh_3d_classes, primitive_type, MeshState, MeshSurface};
use bodot_core::math::{Aabb, Color, Plane, Vector2, Vector3};
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, Object, ObjectDb, ObjectId,
};
use bodot_core::string::GString;
use bodot_core::variant::{
    Array, Dictionary, PackedColorArray, PackedFloat32Array, PackedInt32Array, PackedVector2Array,
    PackedVector3Array, Variant, VariantType,
};

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

fn push_vertices(arrays: &mut Dictionary, vertices: &[Vector3]) {
    let mut packed = PackedVector3Array::new();
    for vertex in vertices {
        packed.push_back(*vertex);
    }
    arrays.insert(key("vertices"), Variant::PackedVector3Array(packed));
}

fn push_normals(arrays: &mut Dictionary, normals: &[Vector3]) {
    if normals.is_empty() {
        return;
    }
    let mut packed = PackedVector3Array::new();
    for normal in normals {
        packed.push_back(*normal);
    }
    arrays.insert(key("normals"), Variant::PackedVector3Array(packed));
}

fn push_tangents(arrays: &mut Dictionary, tangents: &[Plane]) {
    if tangents.is_empty() {
        return;
    }
    let mut packed = PackedFloat32Array::new();
    for tangent in tangents {
        packed.push_back(tangent.normal.x);
        packed.push_back(tangent.normal.y);
        packed.push_back(tangent.normal.z);
        packed.push_back(tangent.d);
    }
    arrays.insert(key("tangents"), Variant::PackedFloat32Array(packed));
}

fn push_colors(arrays: &mut Dictionary, colors: &[Color]) {
    if colors.is_empty() {
        return;
    }
    let mut packed = PackedColorArray::new();
    for color in colors {
        packed.push_back(*color);
    }
    arrays.insert(key("colors"), Variant::PackedColorArray(packed));
}

fn push_uvs(arrays: &mut Dictionary, uvs: &[Vector2], name: &str) {
    if uvs.is_empty() {
        return;
    }
    let mut packed = PackedVector2Array::new();
    for uv in uvs {
        packed.push_back(*uv);
    }
    arrays.insert(key(name), Variant::PackedVector2Array(packed));
}

fn push_indices(arrays: &mut Dictionary, indices: &[i32]) {
    if indices.is_empty() {
        return;
    }
    let mut packed = PackedInt32Array::new();
    for index in indices {
        packed.push_back(*index);
    }
    arrays.insert(key("index"), Variant::PackedInt32Array(packed));
}

// ---------------------------------------------------------------- SurfaceTool

#[derive(Clone, Debug)]
pub struct SurfaceToolState {
    primitive: i64,
    vertices: Vec<Vector3>,
    normals: Vec<Vector3>,
    tangents: Vec<Plane>,
    colors: Vec<Color>,
    uvs: Vec<Vector2>,
    uv2s: Vec<Vector2>,
    indices: Vec<i32>,
    material: Option<u64>,
    smooth_group: i64,
    pending_color: Color,
    pending_normal: Vector3,
    pending_tangent: Plane,
    pending_uv: Vector2,
    pending_uv2: Vector2,
    has_color: bool,
    has_normal: bool,
    has_tangent: bool,
    has_uv: bool,
    has_uv2: bool,
}

impl Default for SurfaceToolState {
    fn default() -> Self {
        Self {
            primitive: primitive_type::TRIANGLES,
            vertices: Vec::new(),
            normals: Vec::new(),
            tangents: Vec::new(),
            colors: Vec::new(),
            uvs: Vec::new(),
            uv2s: Vec::new(),
            indices: Vec::new(),
            material: None,
            smooth_group: 0,
            pending_color: Color::default(),
            pending_normal: Vector3::new(0.0, 0.0, 1.0),
            pending_tangent: Plane::default(),
            pending_uv: Vector2::ZERO,
            pending_uv2: Vector2::ZERO,
            has_color: false,
            has_normal: false,
            has_tangent: false,
            has_uv: false,
            has_uv2: false,
        }
    }
}

fn tool(object: &Object) -> Option<&SurfaceToolState> {
    object.state::<SurfaceToolState>()
}

fn tool_mut(object: &mut Object) -> Option<&mut SurfaceToolState> {
    object.state_mut::<SurfaceToolState>()
}

fn m_begin(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let primitive = args.first().map(|value| value.as_int()).unwrap_or(primitive_type::TRIANGLES);
    if let Some(state) = tool_mut(object) {
        *state = SurfaceToolState {
            primitive,
            ..SurfaceToolState::default()
        };
    }
    Ok(Variant::Nil)
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = tool_mut(object) {
        let primitive = state.primitive;
        *state = SurfaceToolState {
            primitive,
            ..SurfaceToolState::default()
        };
    }
    Ok(Variant::Nil)
}

fn m_add_vertex(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let vertex = match args.first() {
        Some(Variant::Vector3(vertex)) => *vertex,
        _ => Vector3::ZERO,
    };
    if let Some(state) = tool_mut(object) {
        state.vertices.push(vertex);
        state.normals.push(state.pending_normal);
        state.tangents.push(state.pending_tangent);
        state.colors.push(state.pending_color);
        state.uvs.push(state.pending_uv);
        state.uv2s.push(state.pending_uv2);
    }
    Ok(Variant::Nil)
}

fn m_set_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let color = match args.first() {
        Some(Variant::Color(color)) => *color,
        _ => Color::default(),
    };
    if let Some(state) = tool_mut(object) {
        state.pending_color = color;
        state.has_color = true;
    }
    Ok(Variant::Nil)
}

fn m_set_normal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let normal = match args.first() {
        Some(Variant::Vector3(normal)) => *normal,
        _ => Vector3::new(0.0, 0.0, 1.0),
    };
    if let Some(state) = tool_mut(object) {
        state.pending_normal = normal;
        state.has_normal = true;
    }
    Ok(Variant::Nil)
}

fn m_set_tangent(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let tangent = match args.first() {
        Some(Variant::Plane(tangent)) => *tangent,
        _ => Plane::default(),
    };
    if let Some(state) = tool_mut(object) {
        state.pending_tangent = tangent;
        state.has_tangent = true;
    }
    Ok(Variant::Nil)
}

fn m_set_uv(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let uv = match args.first() {
        Some(Variant::Vector2(uv)) => *uv,
        _ => Vector2::ZERO,
    };
    if let Some(state) = tool_mut(object) {
        state.pending_uv = uv;
        state.has_uv = true;
    }
    Ok(Variant::Nil)
}

fn m_set_uv2(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let uv = match args.first() {
        Some(Variant::Vector2(uv)) => *uv,
        _ => Vector2::ZERO,
    };
    if let Some(state) = tool_mut(object) {
        state.pending_uv2 = uv;
        state.has_uv2 = true;
    }
    Ok(Variant::Nil)
}

fn m_set_smooth_group(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let group = args.first().map(|value| value.as_int()).unwrap_or(0);
    if let Some(state) = tool_mut(object) {
        state.smooth_group = group;
    }
    Ok(Variant::Nil)
}

fn m_set_material(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let material = match args.first() {
        Some(Variant::Object(id)) => Some(*id),
        _ => None,
    };
    if let Some(state) = tool_mut(object) {
        state.material = material;
    }
    Ok(Variant::Nil)
}

fn m_index(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = tool_mut(object) {
        state.indices = (0..state.vertices.len() as i32).collect();
    }
    Ok(Variant::Nil)
}

fn m_add_index(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0) as i32;
    if let Some(state) = tool_mut(object) {
        state.indices.push(index);
    }
    Ok(Variant::Nil)
}

fn m_deindex(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = tool_mut(object) {
        let indices = std::mem::take(&mut state.indices);
        if !indices.is_empty() {
            let vertices = state.vertices.clone();
            let normals = state.normals.clone();
            let tangents = state.tangents.clone();
            let colors = state.colors.clone();
            let uvs = state.uvs.clone();
            let uv2s = state.uv2s.clone();
            state.vertices.clear();
            state.normals.clear();
            state.tangents.clear();
            state.colors.clear();
            state.uvs.clear();
            state.uv2s.clear();
            for index in indices {
                let index = index.max(0) as usize;
                if let Some(vertex) = vertices.get(index) {
                    state.vertices.push(*vertex);
                }
                if let Some(normal) = normals.get(index) {
                    state.normals.push(*normal);
                }
                if let Some(tangent) = tangents.get(index) {
                    state.tangents.push(*tangent);
                }
                if let Some(color) = colors.get(index) {
                    state.colors.push(*color);
                }
                if let Some(uv) = uvs.get(index) {
                    state.uvs.push(*uv);
                }
                if let Some(uv) = uv2s.get(index) {
                    state.uv2s.push(*uv);
                }
            }
        }
    }
    Ok(Variant::Nil)
}

fn m_generate_normals(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flip = args.first().map(|value| value.as_bool()).unwrap_or(false);
    if let Some(state) = tool_mut(object) {
        let mut normals = vec![Vector3::ZERO; state.vertices.len()];
        let indices: Vec<i32> = if state.indices.is_empty() {
            (0..state.vertices.len() as i32).collect()
        } else {
            state.indices.clone()
        };
        for triangle in indices.chunks(3) {
            if triangle.len() < 3 {
                continue;
            }
            let (a, b, c) = (triangle[0] as usize, triangle[1] as usize, triangle[2] as usize);
            let (Some(va), Some(vb), Some(vc)) = (
                state.vertices.get(a),
                state.vertices.get(b),
                state.vertices.get(c),
            ) else {
                continue;
            };
            let mut normal = (*vc - *va).cross(*vb - *va);
            if flip {
                normal = -normal;
            }
            for index in [a, b, c] {
                if let Some(slot) = normals.get_mut(index) {
                    *slot += normal;
                }
            }
        }
        for normal in &mut normals {
            *normal = normal.normalized();
        }
        state.normals = normals;
        state.has_normal = true;
    }
    Ok(Variant::Nil)
}

fn m_generate_tangents(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = tool_mut(object) {
        let mut tangents = vec![Plane::default(); state.vertices.len()];
        let indices: Vec<i32> = if state.indices.is_empty() {
            (0..state.vertices.len() as i32).collect()
        } else {
            state.indices.clone()
        };
        for triangle in indices.chunks(3) {
            if triangle.len() < 3 {
                continue;
            }
            let (a, b, c) = (triangle[0] as usize, triangle[1] as usize, triangle[2] as usize);
            let (Some(va), Some(vb), Some(vc)) = (
                state.vertices.get(a),
                state.vertices.get(b),
                state.vertices.get(c),
            ) else {
                continue;
            };
            let normal = (*vc - *va).cross(*vb - *va).normalized();
            let mut tangent = (state.uvs.get(b).copied().unwrap_or(Vector2::ZERO)
                - state.uvs.get(a).copied().unwrap_or(Vector2::ZERO))
            .x;
            if tangent.abs() < 1e-6 {
                tangent = 1.0;
            }
            let direction = (*vb - *va).normalized();
            for index in [a, b, c] {
                if let Some(slot) = tangents.get_mut(index) {
                    *slot = Plane::new(direction, tangent);
                }
            }
            let _ = normal;
        }
        state.tangents = tangents;
        state.has_tangent = true;
    }
    Ok(Variant::Nil)
}

fn m_create_from(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mesh_id = match args.first() {
        Some(Variant::Object(id)) => *id,
        _ => return Ok(Variant::Nil),
    };
    let surface = args.get(1).map(|value| value.as_int()).unwrap_or(0) as usize;
    let Some(mesh) = ObjectDb::get(ObjectId::from_raw(mesh_id)) else {
        return Ok(Variant::Nil);
    };
    let arrays = {
        let mesh = mesh.lock().unwrap_or_else(|e| e.into_inner());
        mesh.state::<MeshState>()
            .and_then(|state| state.surfaces.get(surface))
            .map(|surface| surface.arrays.clone())
    };
    if let (Some(arrays), Some(state)) = (arrays, tool_mut(object)) {
        *state = SurfaceToolState::from_arrays(arrays);
    }
    Ok(Variant::Nil)
}

fn m_create_from_arrays(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let arrays = match args.first() {
        Some(Variant::Dictionary(arrays)) => arrays.clone(),
        _ => Dictionary::new(),
    };
    let primitive = args.get(1).map(|value| value.as_int()).unwrap_or(primitive_type::TRIANGLES);
    if let Some(state) = tool_mut(object) {
        *state = SurfaceToolState::from_arrays(arrays);
        state.primitive = primitive;
    }
    Ok(Variant::Nil)
}

fn m_create_from_blend_shape(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mut forwarded = vec![args.first().cloned().unwrap_or(Variant::Nil)];
    forwarded.push(args.get(1).cloned().unwrap_or(Variant::Int(0)));
    m_create_from(object, &forwarded)
}

fn m_commit_to_arrays(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(state) = tool(object) else {
        return Ok(Variant::Array(Array::new()));
    };
    let result = Array::new();
    let mut vertices = PackedVector3Array::new();
    for vertex in &state.vertices {
        vertices.push_back(*vertex);
    }
    let mut normals = PackedVector3Array::new();
    for normal in &state.normals {
        normals.push_back(*normal);
    }
    let mut tangents = PackedFloat32Array::new();
    for tangent in &state.tangents {
        tangents.push_back(tangent.normal.x);
        tangents.push_back(tangent.normal.y);
        tangents.push_back(tangent.normal.z);
        tangents.push_back(tangent.d);
    }
    let mut colors = PackedColorArray::new();
    for color in &state.colors {
        colors.push_back(*color);
    }
    let mut uvs = PackedVector2Array::new();
    for uv in &state.uvs {
        uvs.push_back(*uv);
    }
    let mut uv2s = PackedVector2Array::new();
    for uv in &state.uv2s {
        uv2s.push_back(*uv);
    }
    let mut indices = PackedInt32Array::new();
    for index in &state.indices {
        indices.push_back(*index);
    }
    result.push_back(Variant::PackedVector3Array(vertices));
    result.push_back(Variant::PackedVector3Array(normals));
    result.push_back(Variant::PackedFloat32Array(tangents));
    result.push_back(Variant::PackedColorArray(colors));
    result.push_back(Variant::PackedVector2Array(uvs));
    result.push_back(Variant::PackedVector2Array(uv2s));
    result.push_back(Variant::Array(Array::new()));
    result.push_back(Variant::Array(Array::new()));
    result.push_back(Variant::PackedInt32Array(indices));
    Ok(Variant::Array(result))
}

fn m_commit(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let arrays = {
        let Some(state) = tool(object) else {
            return Ok(Variant::Nil);
        };
        state.to_arrays()
    };
    let target = match args.first() {
        Some(Variant::Object(id)) if *id != 0 => Some(*id),
        _ => None,
    };
    let mesh = match target.and_then(|id| ObjectDb::get(ObjectId::from_raw(id))) {
        Some(mesh) => mesh,
        None => class_db()
            .instantiate("ArrayMesh")
            .ok_or_else(|| "ArrayMesh is not registered".to_string())?,
    };
    {
        let mut mesh_object = mesh.lock().unwrap_or_else(|e| e.into_inner());
        mesh_object.call("add_surface_from_arrays", &[Variant::Dictionary(arrays)])?;
    }
    let id = mesh
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id();
    Ok(Variant::Object(id))
}

fn m_get_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(state) = tool(object) else {
        return Ok(Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ZERO)));
    };
    let mut min = Vector3::splat(f32::INFINITY);
    let mut max = Vector3::splat(f32::NEG_INFINITY);
    for vertex in &state.vertices {
        min = Vector3::new(min.x.min(vertex.x), min.y.min(vertex.y), min.z.min(vertex.z));
        max = Vector3::new(max.x.max(vertex.x), max.y.max(vertex.y), max.z.max(vertex.z));
    }
    if state.vertices.is_empty() {
        return Ok(Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ZERO)));
    }
    Ok(Variant::Aabb(Aabb::new(min, max - min)))
}

fn m_get_primitive_type(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        tool(object).map(|state| state.primitive).unwrap_or(primitive_type::TRIANGLES),
    ))
}

fn m_noop(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = object;
    Ok(Variant::Nil)
}

fn m_optimize_indices_for_cache(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = tool_mut(object) {
        state.indices = optimize_for_cache(&state.indices);
    }
    Ok(Variant::Nil)
}

fn optimize_for_cache(indices: &[i32]) -> Vec<i32> {
    // Small FIFO cache, the same idea as upstream's `_optimize_indices_for_cache`.
    let mut result = Vec::with_capacity(indices.len());
    let mut cache: Vec<i32> = Vec::with_capacity(16);
    for triangle in indices.chunks(3) {
        let mut best = triangle.to_vec();
        for rotation in 0..triangle.len() {
            let mut candidate = triangle.to_vec();
            candidate.rotate_left(rotation);
            let hits = candidate.iter().filter(|index| cache.contains(index)).count();
            let best_hits = best.iter().filter(|index| cache.contains(index)).count();
            if hits > best_hits {
                best = candidate;
            }
        }
        for index in &best {
            cache.push(*index);
            if cache.len() > 16 {
                cache.remove(0);
            }
        }
        result.extend_from_slice(&best);
    }
    result
}

impl SurfaceToolState {
    fn from_arrays(arrays: Dictionary) -> Self {
        let mut state = SurfaceToolState {
            primitive: match arrays.get(&key("primitive")) {
                Some(Variant::Int(primitive)) => primitive,
                _ => primitive_type::TRIANGLES,
            },
            ..SurfaceToolState::default()
        };
        if let Some(Variant::PackedVector3Array(vertices)) = arrays.get(&key("vertices")) {
            state.vertices = vertices.as_slice().to_vec();
        }
        if let Some(Variant::PackedVector3Array(normals)) = arrays.get(&key("normals")) {
            state.normals = normals.as_slice().to_vec();
        }
        if let Some(Variant::PackedVector2Array(uvs)) = arrays.get(&key("uvs")) {
            state.uvs = uvs.as_slice().to_vec();
        }
        if let Some(Variant::PackedVector2Array(uv2s)) = arrays.get(&key("uv2s")) {
            state.uv2s = uv2s.as_slice().to_vec();
        }
        if let Some(Variant::PackedColorArray(colors)) = arrays.get(&key("colors")) {
            state.colors = colors.as_slice().to_vec();
        }
        if let Some(Variant::PackedInt32Array(indices)) = arrays.get(&key("index")) {
            state.indices = indices.as_slice().to_vec();
        }
        if let Some(Variant::PackedFloat32Array(tangents)) = arrays.get(&key("tangents")) {
            let floats = tangents.as_slice();
            state.tangents = floats
                .chunks(4)
                .filter(|chunk| chunk.len() == 4)
                .map(|chunk| {
                    Plane::new(
                        Vector3::new(chunk[0], chunk[1], chunk[2]),
                        chunk[3],
                    )
                })
                .collect();
        }
        state.has_normal = !state.normals.is_empty();
        state.has_uv = !state.uvs.is_empty();
        state.has_uv2 = !state.uv2s.is_empty();
        state.has_color = !state.colors.is_empty();
        state.has_tangent = !state.tangents.is_empty();
        state
    }

    fn to_arrays(&self) -> Dictionary {
        let mut arrays = Dictionary::new();
        push_vertices(&mut arrays, &self.vertices);
        push_normals(&mut arrays, &self.normals);
        push_tangents(&mut arrays, &self.tangents);
        push_colors(&mut arrays, &self.colors);
        push_uvs(&mut arrays, &self.uvs, "uvs");
        push_uvs(&mut arrays, &self.uv2s, "uv2s");
        push_indices(&mut arrays, &self.indices);
        arrays.insert(key("primitive"), Variant::Int(self.primitive));
        arrays
    }
}

// -------------------------------------------------------------- ImmediateMesh

#[derive(Clone, Debug, Default)]
pub struct ImmediateMeshState {
    primitive: i64,
    vertices: Vec<Vector3>,
    normals: Vec<Vector3>,
    colors: Vec<Color>,
    uvs: Vec<Vector2>,
    uv2s: Vec<Vector2>,
    pending_color: Option<Color>,
    pending_normal: Option<Vector3>,
    pending_uv: Option<Vector2>,
    pending_uv2: Option<Vector2>,
    open: bool,
}

fn immediate(object: &Object) -> Option<&ImmediateMeshState> {
    object.state::<ImmediateMeshState>()
}

fn immediate_mut(object: &mut Object) -> Option<&mut ImmediateMeshState> {
    object.state_mut::<ImmediateMeshState>()
}

fn im_surface_begin(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let primitive = args.first().map(|value| value.as_int()).unwrap_or(primitive_type::TRIANGLES);
    if let Some(state) = immediate_mut(object) {
        state.primitive = primitive;
        state.vertices.clear();
        state.normals.clear();
        state.colors.clear();
        state.uvs.clear();
        state.uv2s.clear();
        state.open = true;
    }
    Ok(Variant::Nil)
}

fn im_surface_end(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let arrays = {
        let Some(state) = immediate(object) else {
            return Ok(Variant::Nil);
        };
        let mut arrays = Dictionary::new();
        push_vertices(&mut arrays, &state.vertices);
        push_normals(&mut arrays, &state.normals);
        push_colors(&mut arrays, &state.colors);
        push_uvs(&mut arrays, &state.uvs, "uvs");
        push_uvs(&mut arrays, &state.uv2s, "uv2s");
        arrays.insert(key("primitive"), Variant::Int(state.primitive));
        arrays
    };
    if let Some(state) = immediate_mut(object) {
        state.open = false;
    }
    if let Some(mesh) = object.state_mut::<MeshState>() {
        mesh.surfaces.push(MeshSurface {
            arrays,
            name: format!("surface_{}", mesh.surfaces.len()),
            material: None,
        });
    }
    Ok(Variant::Nil)
}

fn im_set_color(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let color = match args.first() {
        Some(Variant::Color(color)) => *color,
        _ => Color::default(),
    };
    if let Some(state) = immediate_mut(object) {
        state.pending_color = Some(color);
    }
    Ok(Variant::Nil)
}

fn im_set_normal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let normal = match args.first() {
        Some(Variant::Vector3(normal)) => *normal,
        _ => Vector3::new(0.0, 0.0, 1.0),
    };
    if let Some(state) = immediate_mut(object) {
        state.pending_normal = Some(normal);
    }
    Ok(Variant::Nil)
}

fn im_set_uv(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let uv = match args.first() {
        Some(Variant::Vector2(uv)) => *uv,
        _ => Vector2::ZERO,
    };
    if let Some(state) = immediate_mut(object) {
        state.pending_uv = Some(uv);
    }
    Ok(Variant::Nil)
}

fn im_set_uv2(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let uv = match args.first() {
        Some(Variant::Vector2(uv)) => *uv,
        _ => Vector2::ZERO,
    };
    if let Some(state) = immediate_mut(object) {
        state.pending_uv2 = Some(uv);
    }
    Ok(Variant::Nil)
}

fn im_add_vertex(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let vertex = match args.first() {
        Some(Variant::Vector3(vertex)) => *vertex,
        _ => Vector3::ZERO,
    };
    if let Some(state) = immediate_mut(object) {
        state.vertices.push(vertex);
        state.normals.push(state.pending_normal.unwrap_or(Vector3::new(0.0, 0.0, 1.0)));
        state.colors.push(state.pending_color.unwrap_or_default());
        state.uvs.push(state.pending_uv.unwrap_or(Vector2::ZERO));
        state.uv2s.push(state.pending_uv2.unwrap_or(Vector2::ZERO));
    }
    Ok(Variant::Nil)
}

fn im_add_vertex_2d(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let vertex = match args.first() {
        Some(Variant::Vector2(vertex)) => Vector3::new(vertex.x, vertex.y, 0.0),
        _ => Vector3::ZERO,
    };
    im_add_vertex(object, &[Variant::Vector3(vertex)])
}

fn im_clear_surfaces(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = immediate_mut(object) {
        state.open = false;
    }
    if let Some(mesh) = object.state_mut::<MeshState>() {
        mesh.surfaces.clear();
    }
    Ok(Variant::Nil)
}

/// Registers `SurfaceTool` and `ImmediateMesh`.
pub fn init_surface_tool_classes() {
    init_mesh_3d_classes();
    if class_db().class_exists("SurfaceTool") {
        return;
    }
    register_class(
        ClassInfo::new("SurfaceTool", Some("RefCounted"))
            .constructor(|| Box::new(SurfaceToolState::default()))
            .method(method("begin", &[("primitive", VariantType::Int)], VariantType::Nil, m_begin))
            .method(method("clear", &[], VariantType::Nil, m_clear))
            .method(method("add_vertex", &[("vertex", VariantType::Vector3)], VariantType::Nil, m_add_vertex))
            .method(method("set_color", &[("color", VariantType::Color)], VariantType::Nil, m_set_color))
            .method(method("set_normal", &[("normal", VariantType::Vector3)], VariantType::Nil, m_set_normal))
            .method(method("set_tangent", &[("tangent", VariantType::Plane)], VariantType::Nil, m_set_tangent))
            .method(method("set_uv", &[("uv", VariantType::Vector2)], VariantType::Nil, m_set_uv))
            .method(method("set_uv2", &[("uv2", VariantType::Vector2)], VariantType::Nil, m_set_uv2))
            .method(method("set_smooth_group", &[("index", VariantType::Int)], VariantType::Nil, m_set_smooth_group))
            .method(method("set_material", &[("material", VariantType::Object)], VariantType::Nil, m_set_material))
            .method(method("index", &[], VariantType::Nil, m_index))
            .method(method("add_index", &[("index", VariantType::Int)], VariantType::Nil, m_add_index))
            .method(method("deindex", &[], VariantType::Nil, m_deindex))
            .method(method("generate_normals", &[], VariantType::Nil, m_generate_normals))
            .method(method("generate_tangents", &[], VariantType::Nil, m_generate_tangents))
            .method(method("create_from", &[("existing", VariantType::Object), ("surface", VariantType::Int)], VariantType::Nil, m_create_from))
            .method(method("create_from_arrays", &[("arrays", VariantType::Array), ("primitive_type", VariantType::Int)], VariantType::Nil, m_create_from_arrays))
            .method(method("create_from_blend_shape", &[("existing", VariantType::Object), ("surface", VariantType::Int), ("blend_shape", VariantType::String)], VariantType::Nil, m_create_from_blend_shape))
            .method(method("commit_to_arrays", &[], VariantType::Array, m_commit_to_arrays))
            .method(method_with_defaults("commit", &[("existing", VariantType::Object), ("flags", VariantType::Int)], &[Variant::Nil, Variant::Int(0)], VariantType::Object, m_commit))
            .method(method("get_aabb", &[], VariantType::Aabb, m_get_aabb))
            .method(method("get_primitive_type", &[], VariantType::Int, m_get_primitive_type))
            .method(method("optimize_indices_for_cache", &[], VariantType::Nil, m_optimize_indices_for_cache))
            .method(method("generate_lod", &[("index_array", VariantType::PackedInt32Array), ("target_index_count", VariantType::Int)], VariantType::PackedInt32Array, m_generate_lod))
            .method(method("set_custom_format", &[("channel_index", VariantType::Int), ("format", VariantType::Int)], VariantType::Nil, m_noop))
            .method(method("get_custom_format", &[("channel_index", VariantType::Int)], VariantType::Int, m_get_custom_format))
            .method(method("set_custom", &[("channel_index", VariantType::Int), ("custom_ptr", VariantType::Int)], VariantType::Nil, m_noop))
            .method(method("set_skin_weight_count", &[("count", VariantType::Int)], VariantType::Nil, m_noop))
            .method(method("get_skin_weight_count", &[], VariantType::Int, m_get_skin_weight_count))
            .method(method("set_bones", &[("bones", VariantType::Array)], VariantType::Nil, m_noop))
            .method(method("set_weights", &[("weights", VariantType::Array)], VariantType::Nil, m_noop))
            .method(method_with_defaults(
                "add_triangle_fan",
                &[
                    ("vertices", VariantType::PackedVector3Array),
                    ("uvs", VariantType::PackedVector2Array),
                    ("colors", VariantType::PackedColorArray),
                    ("uv2s", VariantType::PackedVector2Array),
                    ("normals", VariantType::PackedVector3Array),
                    ("tangents", VariantType::Array),
                ],
                &[
                    Variant::PackedVector2Array(PackedVector2Array::new()),
                    Variant::PackedColorArray(PackedColorArray::new()),
                    Variant::PackedVector2Array(PackedVector2Array::new()),
                    Variant::PackedVector3Array(PackedVector3Array::new()),
                    Variant::Array(Array::new()),
                ],
                VariantType::Nil,
                m_add_triangle_fan,
            ))
            .method(method("append_from", &[("existing", VariantType::Object), ("surface", VariantType::Int), ("transform", VariantType::Transform3D)], VariantType::Nil, m_append_from)),
    )
    .expect("SurfaceTool");

    register_class(
        ClassInfo::new("ImmediateMesh", Some("Mesh"))
            .constructor(|| Box::new(ImmediateMeshState::default()))
            .method(method("surface_begin", &[("primitive", VariantType::Int), ("material", VariantType::Object)], VariantType::Nil, im_surface_begin))
            .method(method("surface_end", &[], VariantType::Nil, im_surface_end))
            .method(method("surface_set_color", &[("color", VariantType::Color)], VariantType::Nil, im_set_color))
            .method(method("surface_set_normal", &[("normal", VariantType::Vector3)], VariantType::Nil, im_set_normal))
            .method(method("surface_set_tangent", &[("tangent", VariantType::Plane)], VariantType::Nil, m_noop))
            .method(method("surface_set_uv", &[("uv", VariantType::Vector2)], VariantType::Nil, im_set_uv))
            .method(method("surface_set_uv2", &[("uv2", VariantType::Vector2)], VariantType::Nil, im_set_uv2))
            .method(method("surface_add_vertex", &[("vertex", VariantType::Vector3)], VariantType::Nil, im_add_vertex))
            .method(method("surface_add_vertex_2d", &[("vertex", VariantType::Vector2)], VariantType::Nil, im_add_vertex_2d))
            .method(method("clear_surfaces", &[], VariantType::Nil, im_clear_surfaces)),
    )
    .expect("ImmediateMesh");
}

fn m_add_triangle_fan(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let vertices = match args.first() {
        Some(Variant::PackedVector3Array(vertices)) => vertices.as_slice().to_vec(),
        _ => Vec::new(),
    };
    let uvs = match args.get(1) {
        Some(Variant::PackedVector2Array(uvs)) => uvs.as_slice().to_vec(),
        _ => Vec::new(),
    };
    if let Some(state) = tool_mut(object) {
        for (index, vertex) in vertices.iter().enumerate() {
            state.vertices.push(*vertex);
            state.normals.push(Vector3::new(0.0, 0.0, 1.0));
            state.tangents.push(Plane::default());
            state.colors.push(Color::default());
            state.uvs.push(uvs.get(index).copied().unwrap_or(Vector2::ZERO));
            state.uv2s.push(Vector2::ZERO);
        }
        for index in 1..vertices.len().saturating_sub(1) {
            state.indices.push(0);
            state.indices.push(index as i32);
            state.indices.push(index as i32 + 1);
        }
    }
    Ok(Variant::Nil)
}

fn m_generate_lod(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    match args.first() {
        Some(Variant::PackedInt32Array(indices)) => {
            Ok(Variant::PackedInt32Array(indices.clone()))
        }
        _ => Ok(Variant::PackedInt32Array(PackedInt32Array::new())),
    }
}

fn m_get_custom_format(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_get_skin_weight_count(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_append_from(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    m_create_from(object, &args[..args.len().min(2)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_surface_tool_classes();
        guard
    }

    #[test]
    fn surface_tool_builds_an_indexed_quad() {
        let _guard = setup();
        let tool = Object::new("SurfaceTool").unwrap();
        {
            let mut object = tool.lock().unwrap();
            object.call("begin", &[Variant::Int(primitive_type::TRIANGLES)]).unwrap();
            object.call("set_normal", &[Variant::Vector3(Vector3::new(0.0, 1.0, 0.0))]).unwrap();
            for (x, z) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                object
                    .call("add_vertex", &[Variant::Vector3(Vector3::new(x, 0.0, z))])
                    .unwrap();
            }
            for index in [0, 1, 2, 0, 2, 3] {
                object.call("add_index", &[Variant::Int(index)]).unwrap();
            }
            let Variant::Aabb(aabb) = object.call("get_aabb", &[]).unwrap() else {
                panic!("expected an aabb");
            };
            assert!((aabb.size.x - 1.0).abs() < 1e-5);
            assert_eq!(object.call("get_primitive_type", &[]).unwrap(), Variant::Int(primitive_type::TRIANGLES));
            let mesh = object.call("commit", &[]).unwrap();
            let Variant::Object(mesh_id) = mesh else {
                panic!("commit must return a mesh");
            };
            let mesh = ObjectDb::get(ObjectId::from_raw(mesh_id)).unwrap();
            let mut mesh_object = mesh.lock().unwrap();
            assert_eq!(mesh_object.call("get_surface_count", &[]).unwrap(), Variant::Int(1));
            let Variant::PackedVector3Array(faces) = mesh_object.call("get_faces", &[]).unwrap() else {
                panic!("expected faces");
            };
            assert_eq!(faces.size(), 6);
        }
    }

    #[test]
    fn surface_tool_generates_normals_and_deindexes() {
        let _guard = setup();
        let tool = Object::new("SurfaceTool").unwrap();
        let mut object = tool.lock().unwrap();
        object.call("begin", &[Variant::Int(primitive_type::TRIANGLES)]).unwrap();
        for (x, z) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
            object
                .call("add_vertex", &[Variant::Vector3(Vector3::new(x, 0.0, z))])
                .unwrap();
        }
        object.call("generate_normals", &[]).unwrap();
        let Variant::Array(arrays) = object.call("commit_to_arrays", &[]).unwrap() else {
            panic!("expected arrays");
        };
        let Some(Variant::PackedVector3Array(normals)) = arrays.get(1) else {
            panic!("expected normals");
        };
        let normal = normals.as_slice()[0];
        assert!((normal.y.abs() - 1.0).abs() < 1e-5, "flat triangle normal: {normal:?}");
        object.call("index", &[]).unwrap();
        object.call("deindex", &[]).unwrap();
        let Variant::Array(arrays) = object.call("commit_to_arrays", &[]).unwrap() else {
            panic!("expected arrays");
        };
        let Some(Variant::PackedInt32Array(indices)) = arrays.get(8) else {
            panic!("expected indices");
        };
        assert_eq!(indices.size(), 0, "deindex must drop the index array");
        let Some(Variant::PackedVector3Array(vertices)) = arrays.get(0) else {
            panic!("expected vertices");
        };
        assert_eq!(vertices.size(), 3);
    }

    #[test]
    fn immediate_mesh_commits_surfaces() {
        let _guard = setup();
        let mesh = Object::new("ImmediateMesh").unwrap();
        let mut object = mesh.lock().unwrap();
        object
            .call(
                "surface_begin",
                &[Variant::Int(primitive_type::TRIANGLES), Variant::Nil],
            )
            .unwrap();
        object.call("surface_set_normal", &[Variant::Vector3(Vector3::new(0.0, 1.0, 0.0))]).unwrap();
        for (x, z) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
            object
                .call("surface_add_vertex", &[Variant::Vector3(Vector3::new(x, 0.0, z))])
                .unwrap();
        }
        object.call("surface_end", &[]).unwrap();
        assert_eq!(object.call("get_surface_count", &[]).unwrap(), Variant::Int(1));
        let Variant::PackedVector3Array(faces) = object.call("get_faces", &[]).unwrap() else {
            panic!("expected faces");
        };
        assert_eq!(faces.size(), 3);
        object.call("clear_surfaces", &[]).unwrap();
        assert_eq!(object.call("get_surface_count", &[]).unwrap(), Variant::Int(0));
    }
}
