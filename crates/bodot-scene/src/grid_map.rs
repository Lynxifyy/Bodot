//! `GridMap` (`scene/3d/grid_map.cpp`).
//!
//! Cells map to `MeshLibrary` items with one of the 24 cube rotations. The
//! orientation table is generated (axis permutation + sign, determinant +1) in a
//! fixed order; upstream's table order is not reproduced, so a saved scene's
//! orientation index can name a different, equally valid rotation. See
//! `PARITY_LOG.md`.

use crate::node_3d::init_node3d_class;
use bodot_core::math::{Basis, Color, Transform3D, Vector3, Vector3i};
use bodot_core::object::{
    class_db, method, method_with_defaults, property, register_class, ClassInfo, Object, ObjectDb,
    ObjectId,
};
use bodot_core::rid::Rid;
use bodot_core::variant::{Array, Variant, VariantType};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct GridMapState {
    pub cells: BTreeMap<Vector3i, (i64, i64)>,
    pub mesh_library: Option<u64>,
    pub physics_material: Option<u64>,
    pub cell_size: Vector3,
    pub cell_octant_size: i64,
    pub cell_center: [bool; 3],
    pub cell_scale: f32,
    pub collision_layer: u32,
    pub collision_mask: u32,
    pub collision_priority: f32,
    pub collision_visibility_mode: i64,
    pub debug_show_octants: bool,
    pub debug_octant_color: Color,
    pub bake_navigation: bool,
    pub navigation_map: Option<Rid>,
    pub baked_meshes: Vec<(Transform3D, u64)>,
}

impl Default for GridMapState {
    fn default() -> Self {
        Self {
            cells: BTreeMap::new(),
            mesh_library: None,
            physics_material: None,
            cell_size: Vector3::new(2.0, 2.0, 2.0),
            cell_octant_size: 8,
            cell_center: [true, true, true],
            cell_scale: 1.0,
            collision_layer: 1,
            collision_mask: 1,
            collision_priority: 1.0,
            collision_visibility_mode: 0,
            debug_show_octants: false,
            debug_octant_color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            bake_navigation: false,
            navigation_map: None,
            baked_meshes: Vec::new(),
        }
    }
}

fn grid(object: &Object) -> Option<&GridMapState> {
    object.state::<GridMapState>()
}

fn grid_mut(object: &mut Object) -> Option<&mut GridMapState> {
    object.state_mut::<GridMapState>()
}

/// The 24 rotations of the cube, in the order `+X/-X/+Y/-Y/+Z/-Z` for the first
/// axis and the same order for the second, keeping right-handed triples.
pub fn orthogonal_bases() -> Vec<Basis> {
    let axes = [
        Vector3::RIGHT,
        Vector3::LEFT,
        Vector3::UP,
        Vector3::DOWN,
        Vector3::BACK,
        Vector3::FORWARD,
    ];
    let mut bases = Vec::with_capacity(24);
    for x in axes {
        for y in axes {
            let z = x.cross(y);
            if z.length_squared() > 0.5 {
                bases.push(Basis::from_columns(x, y, z));
            }
        }
    }
    bases
}

pub fn basis_for_orientation(index: i64) -> Basis {
    let bases = orthogonal_bases();
    let index = index.rem_euclid(24) as usize;
    bases[index]
}

pub fn orientation_for_basis(basis: Basis) -> i64 {
    let bases = orthogonal_bases();
    let mut best = 0;
    let mut best_score = f32::NEG_INFINITY;
    for (index, candidate) in bases.iter().enumerate() {
        let score = (candidate.rows[0].dot(basis.rows[0])
            + candidate.rows[1].dot(basis.rows[1])
            + candidate.rows[2].dot(basis.rows[2]));
        if score > best_score {
            best_score = score;
            best = index;
        }
    }
    best as i64
}

fn arg_cell(args: &[Variant], index: usize) -> Vector3i {
    match args.get(index) {
        Some(Variant::Vector3i(cell)) => *cell,
        Some(Variant::Vector3(position)) => Vector3i::new(
            position.x.floor() as i32,
            position.y.floor() as i32,
            position.z.floor() as i32,
        ),
        _ => Vector3i::ZERO,
    }
}

fn arg_int(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|value| value.as_int()).unwrap_or(0)
}

fn map_to_local(state: &GridMapState, cell: Vector3i) -> Vector3 {
    let mut local = Vector3::new(cell.x as f32, cell.y as f32, cell.z as f32);
    for (axis, centered) in state.cell_center.iter().enumerate() {
        if *centered {
            match axis {
                0 => local.x += 0.5,
                1 => local.y += 0.5,
                _ => local.z += 0.5,
            }
        }
    }
    local = Vector3::new(
        local.x * state.cell_size.x,
        local.y * state.cell_size.y,
        local.z * state.cell_size.z,
    );
    local * state.cell_scale
}

fn local_to_map(state: &GridMapState, position: Vector3) -> Vector3i {
    let scale = if state.cell_scale != 0.0 {
        state.cell_scale
    } else {
        1.0
    };
    let mut pos = Vector3::new(
        position.x / scale / state.cell_size.x,
        position.y / scale / state.cell_size.y,
        position.z / scale / state.cell_size.z,
    );
    for (axis, centered) in state.cell_center.iter().enumerate() {
        if *centered {
            match axis {
                0 => pos.x -= 0.5,
                1 => pos.y -= 0.5,
                _ => pos.z -= 0.5,
            }
        }
    }
    Vector3i::new(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    )
}

fn library_object(state: &GridMapState) -> Option<bodot_core::object::ObjectHandle> {
    let id = state.mesh_library?;
    ObjectDb::get(ObjectId::from_raw(id))
}

fn library_item_mesh(state: &GridMapState, item: i64) -> (Option<u64>, Transform3D) {
    let Some(handle) = library_object(state) else {
        return (None, Transform3D::IDENTITY);
    };
    let mut library = handle.lock().unwrap_or_else(|error| error.into_inner());
    let mesh = match library.call("get_item_mesh", &[Variant::Int(item)]) {
        Ok(Variant::Object(id)) => Some(id),
        _ => None,
    };
    let transform = match library.call("get_item_mesh_transform", &[Variant::Int(item)]) {
        Ok(Variant::Transform3D(transform)) => transform,
        _ => Transform3D::IDENTITY,
    };
    (mesh, transform)
}

fn octant_of(cell: Vector3i, size: i64) -> Vector3i {
    let size = size.max(1);
    Vector3i::new(
        cell.x.div_euclid(size as i32),
        cell.y.div_euclid(size as i32),
        cell.z.div_euclid(size as i32),
    )
}

fn cells_in_octant(state: &GridMapState, octant: Vector3i) -> Vec<Vector3i> {
    state
        .cells
        .keys()
        .copied()
        .filter(|cell| octant_of(*cell, state.cell_octant_size) == octant)
        .collect()
}

fn vector3i_array(cells: impl IntoIterator<Item = Vector3i>) -> Variant {
    let array = Array::new();
    for cell in cells {
        array.push_back(Variant::Vector3i(cell));
    }
    Variant::Array(array)
}

fn m_set_cell_item(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let cell = arg_cell(args, 0);
    let item = arg_int(args, 1);
    let orientation = arg_int(args, 2);
    if let Some(state) = grid_mut(object) {
        if item == -1 {
            state.cells.remove(&cell);
        } else {
            state.cells
                .insert(cell, (item, orientation.rem_euclid(24)));
        }
    }
    Ok(Variant::Nil)
}

fn m_get_cell_item(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let cell = arg_cell(args, 0);
    Ok(Variant::Int(
        grid(object)
            .and_then(|state| state.cells.get(&cell).map(|(item, _)| *item))
            .unwrap_or(-1),
    ))
}

fn m_get_cell_item_orientation(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let cell = arg_cell(args, 0);
    Ok(Variant::Int(
        grid(object)
            .and_then(|state| state.cells.get(&cell).map(|(_, orientation)| *orientation))
            .unwrap_or(-1),
    ))
}

fn m_get_cell_item_basis(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let cell = arg_cell(args, 0);
    let orientation = grid(object)
        .and_then(|state| state.cells.get(&cell).map(|(_, orientation)| *orientation))
        .unwrap_or(-1);
    Ok(Variant::Basis(basis_for_orientation(orientation)))
}

fn m_get_basis_with_orthogonal_index(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let _ = object;
    Ok(Variant::Basis(basis_for_orientation(arg_int(args, 0))))
}

fn m_get_orthogonal_index_from_basis(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let _ = object;
    let basis = match args.first() {
        Some(Variant::Basis(basis)) => *basis,
        _ => Basis::IDENTITY,
    };
    Ok(Variant::Int(orientation_for_basis(basis)))
}

fn m_local_to_map(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = match args.first() {
        Some(Variant::Vector3(position)) => *position,
        _ => Vector3::ZERO,
    };
    let cell = grid(object)
        .map(|state| local_to_map(state, position))
        .unwrap_or(Vector3i::ZERO);
    Ok(Variant::Vector3i(cell))
}

fn m_map_to_local(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let cell = arg_cell(args, 0);
    let position = grid(object)
        .map(|state| map_to_local(state, cell))
        .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(position))
}

fn m_get_used_cells(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let cells = grid(object)
        .map(|state| state.cells.keys().copied().collect::<Vec<_>>())
        .unwrap_or_default();
    Ok(vector3i_array(cells))
}

fn m_get_used_cells_by_item(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let item = arg_int(args, 0);
    let cells = grid(object)
        .map(|state| {
            state
                .cells
                .iter()
                .filter(|(_, (cell_item, _))| *cell_item == item)
                .map(|(cell, _)| *cell)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(vector3i_array(cells))
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = grid_mut(object) {
        state.cells.clear();
        state.baked_meshes.clear();
    }
    Ok(Variant::Nil)
}

fn m_get_meshes(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let entries: Vec<(Vector3i, i64)> = grid(object)
        .map(|state| {
            state
                .cells
                .iter()
                .map(|(cell, (item, _))| (*cell, *item))
                .collect()
        })
        .unwrap_or_default();
    let result = Array::new();
    for (cell, item) in entries {
        let Some(state) = grid(object) else {
            break;
        };
        let (mesh, item_transform) = library_item_mesh(state, item);
        let Some(mesh) = mesh else {
            continue;
        };
        let origin = map_to_local(state, cell);
        let transform = Transform3D::new(item_transform.basis, origin + item_transform.origin);
        result.push_back(Variant::Transform3D(transform));
        result.push_back(Variant::Object(mesh));
    }
    Ok(Variant::Array(result))
}

fn m_make_baked_meshes(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let _ = (arg_int(args, 0), arg_int(args, 1));
    let entries: Vec<(Vector3i, i64)> = grid(object)
        .map(|state| {
            state
                .cells
                .iter()
                .map(|(cell, (item, _))| (*cell, *item))
                .collect()
        })
        .unwrap_or_default();
    let mut baked = Vec::new();
    for (cell, item) in entries {
        let Some(state) = grid(object) else {
            break;
        };
        let (mesh, item_transform) = library_item_mesh(state, item);
        let Some(mesh) = mesh else {
            continue;
        };
        let origin = map_to_local(state, cell);
        baked.push((
            Transform3D::new(item_transform.basis, origin + item_transform.origin),
            mesh,
        ));
    }
    if let Some(state) = grid_mut(object) {
        state.baked_meshes = baked;
    }
    Ok(Variant::Nil)
}

fn m_clear_baked_meshes(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = grid_mut(object) {
        state.baked_meshes.clear();
    }
    Ok(Variant::Nil)
}

fn m_get_bake_meshes(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let result = Array::new();
    if let Some(state) = grid(object) {
        for (transform, mesh) in &state.baked_meshes {
            result.push_back(Variant::Transform3D(*transform));
            result.push_back(Variant::Object(*mesh));
        }
    }
    Ok(Variant::Array(result))
}

fn m_get_bake_mesh_instance(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = arg_int(args, 0).max(0) as usize;
    let entry = grid(object).and_then(|state| state.baked_meshes.get(index).copied());
    let result = Array::new();
    match entry {
        Some((transform, _)) => {
            result.push_back(Variant::Rid(Rid::none()));
            result.push_back(Variant::Transform3D(transform));
        }
        None => {
            result.push_back(Variant::Rid(Rid::none()));
            result.push_back(Variant::Transform3D(Transform3D::IDENTITY));
        }
    }
    Ok(Variant::Array(result))
}

fn m_get_octant_coords_from_cell_coords(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let cell = arg_cell(args, 0);
    let size = grid(object).map(|state| state.cell_octant_size).unwrap_or(8);
    Ok(Variant::Vector3i(octant_of(cell, size)))
}

fn m_get_octants_in_bounds(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = arg_cell(args, 0);
    let to = arg_cell(args, 1);
    let size = grid(object).map(|state| state.cell_octant_size).unwrap_or(8).max(1);
    let mut octants = BTreeSet::new();
    for x in from.x..=to.x {
        for y in from.y..=to.y {
            for z in from.z..=to.z {
                octants.insert(octant_of(Vector3i::new(x, y, z), size));
            }
        }
    }
    Ok(vector3i_array(octants))
}

fn m_get_used_octants(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let octants = grid(object)
        .map(|state| {
            state
                .cells
                .keys()
                .map(|cell| octant_of(*cell, state.cell_octant_size))
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();
    Ok(vector3i_array(octants))
}

fn m_get_used_octants_by_item(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let item = arg_int(args, 0);
    let octants = grid(object)
        .map(|state| {
            state
                .cells
                .iter()
                .filter(|(_, (cell_item, _))| *cell_item == item)
                .map(|(cell, _)| octant_of(*cell, state.cell_octant_size))
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();
    Ok(vector3i_array(octants))
}

fn m_get_used_octants_in_bounds(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = arg_cell(args, 0);
    let to = arg_cell(args, 1);
    let octants = grid(object)
        .map(|state| {
            state
                .cells
                .keys()
                .filter(|cell| {
                    (from.x..=to.x).contains(&cell.x)
                        && (from.y..=to.y).contains(&cell.y)
                        && (from.z..=to.z).contains(&cell.z)
                })
                .map(|cell| octant_of(*cell, state.cell_octant_size))
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();
    Ok(vector3i_array(octants))
}

fn m_get_used_cells_in_octant(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let octant = arg_cell(args, 0);
    let cells = grid(object)
        .map(|state| cells_in_octant(state, octant))
        .unwrap_or_default();
    Ok(vector3i_array(cells))
}

fn m_get_used_cells_in_octant_by_item(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let octant = arg_cell(args, 0);
    let item = arg_int(args, 1);
    let cells = grid(object)
        .map(|state| {
            cells_in_octant(state, octant)
                .into_iter()
                .filter(|cell| state.cells.get(cell).map(|(cell_item, _)| *cell_item) == Some(item))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(vector3i_array(cells))
}

fn m_get_collision_layer_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = arg_int(args, 0);
    if !(1..=32).contains(&bit) {
        return Ok(Variant::Bool(false));
    }
    let layer = grid(object).map(|state| state.collision_layer).unwrap_or(0);
    Ok(Variant::Bool(layer & (1 << (bit - 1)) != 0))
}

fn m_set_collision_layer_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = arg_int(args, 0);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if !(1..=32).contains(&bit) {
        return Ok(Variant::Nil);
    }
    if let Some(state) = grid_mut(object) {
        let flag = 1u32 << (bit - 1);
        if enabled {
            state.collision_layer |= flag;
        } else {
            state.collision_layer &= !flag;
        }
    }
    Ok(Variant::Nil)
}

fn m_get_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = arg_int(args, 0);
    if !(1..=32).contains(&bit) {
        return Ok(Variant::Bool(false));
    }
    let mask = grid(object).map(|state| state.collision_mask).unwrap_or(0);
    Ok(Variant::Bool(mask & (1 << (bit - 1)) != 0))
}

fn m_set_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = arg_int(args, 0);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if !(1..=32).contains(&bit) {
        return Ok(Variant::Nil);
    }
    if let Some(state) = grid_mut(object) {
        let flag = 1u32 << (bit - 1);
        if enabled {
            state.collision_mask |= flag;
        } else {
            state.collision_mask &= !flag;
        }
    }
    Ok(Variant::Nil)
}

fn m_set_navigation_map(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let map = match args.first() {
        Some(Variant::Rid(rid)) => Some(*rid),
        _ => None,
    };
    if let Some(state) = grid_mut(object) {
        state.navigation_map = map;
    }
    Ok(Variant::Nil)
}

fn m_get_navigation_map(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        grid(object)
            .and_then(|state| state.navigation_map)
            .unwrap_or_else(Rid::none),
    ))
}

fn m_resource_changed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = grid_mut(object) {
        state.baked_meshes.clear();
    }
    Ok(Variant::Nil)
}

fn g_mesh_library(object: &Object) -> Variant {
    match grid(object).and_then(|state| state.mesh_library) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_mesh_library(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = grid_mut(object) {
        state.mesh_library = id;
    }
}

fn g_physics_material(object: &Object) -> Variant {
    match grid(object).and_then(|state| state.physics_material) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_physics_material(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = grid_mut(object) {
        state.physics_material = id;
    }
}

fn g_cell_size(object: &Object) -> Variant {
    Variant::Vector3(
        grid(object)
            .map(|state| state.cell_size)
            .unwrap_or(Vector3::new(2.0, 2.0, 2.0)),
    )
}

fn s_cell_size(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector3(size)) = (grid_mut(object), value) {
        state.cell_size = size;
    }
}

fn g_cell_octant_size(object: &Object) -> Variant {
    Variant::Int(grid(object).map(|state| state.cell_octant_size).unwrap_or(8))
}

fn s_cell_octant_size(object: &mut Object, value: Variant) {
    let size = value.as_int().max(1);
    if let Some(state) = grid_mut(object) {
        state.cell_octant_size = size;
    }
}

macro_rules! bool_prop {
    ($getter:ident, $setter:ident, $field:ident, $default:expr) => {
        fn $getter(object: &Object) -> Variant {
            Variant::Bool(grid(object).map(|state| state.$field).unwrap_or($default))
        }

        fn $setter(object: &mut Object, value: Variant) {
            let value = value.as_bool();
            if let Some(state) = grid_mut(object) {
                state.$field = value;
            }
        }
    };
}

bool_prop!(g_bake_navigation, s_bake_navigation, bake_navigation, false);
bool_prop!(g_debug_show_octants, s_debug_show_octants, debug_show_octants, false);

fn g_cell_center_x(object: &Object) -> Variant {
    Variant::Bool(grid(object).map(|state| state.cell_center[0]).unwrap_or(true))
}

fn s_cell_center_x(object: &mut Object, value: Variant) {
    let value = value.as_bool();
    if let Some(state) = grid_mut(object) {
        state.cell_center[0] = value;
    }
}

fn g_cell_center_y(object: &Object) -> Variant {
    Variant::Bool(grid(object).map(|state| state.cell_center[1]).unwrap_or(true))
}

fn s_cell_center_y(object: &mut Object, value: Variant) {
    let value = value.as_bool();
    if let Some(state) = grid_mut(object) {
        state.cell_center[1] = value;
    }
}

fn g_cell_center_z(object: &Object) -> Variant {
    Variant::Bool(grid(object).map(|state| state.cell_center[2]).unwrap_or(true))
}

fn s_cell_center_z(object: &mut Object, value: Variant) {
    let value = value.as_bool();
    if let Some(state) = grid_mut(object) {
        state.cell_center[2] = value;
    }
}

fn g_cell_scale(object: &Object) -> Variant {
    Variant::Float(grid(object).map(|state| state.cell_scale).unwrap_or(1.0) as f64)
}

fn s_cell_scale(object: &mut Object, value: Variant) {
    let scale = value.as_float() as f32;
    if let Some(state) = grid_mut(object) {
        state.cell_scale = scale;
    }
}

fn g_collision_layer(object: &Object) -> Variant {
    Variant::Int(grid(object).map(|state| state.collision_layer as i64).unwrap_or(1))
}

fn s_collision_layer(object: &mut Object, value: Variant) {
    let layer = value.as_int() as u32;
    if let Some(state) = grid_mut(object) {
        state.collision_layer = layer;
    }
}

fn g_collision_mask(object: &Object) -> Variant {
    Variant::Int(grid(object).map(|state| state.collision_mask as i64).unwrap_or(1))
}

fn s_collision_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int() as u32;
    if let Some(state) = grid_mut(object) {
        state.collision_mask = mask;
    }
}

fn g_collision_priority(object: &Object) -> Variant {
    Variant::Float(
        grid(object)
            .map(|state| state.collision_priority)
            .unwrap_or(1.0) as f64,
    )
}

fn s_collision_priority(object: &mut Object, value: Variant) {
    let priority = value.as_float() as f32;
    if let Some(state) = grid_mut(object) {
        state.collision_priority = priority;
    }
}

fn g_collision_visibility_mode(object: &Object) -> Variant {
    Variant::Int(
        grid(object)
            .map(|state| state.collision_visibility_mode)
            .unwrap_or(0),
    )
}

fn s_collision_visibility_mode(object: &mut Object, value: Variant) {
    let mode = value.as_int();
    if let Some(state) = grid_mut(object) {
        state.collision_visibility_mode = mode;
    }
}

fn g_debug_octant_color(object: &Object) -> Variant {
    Variant::Color(
        grid(object)
            .map(|state| state.debug_octant_color)
            .unwrap_or(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }),
    )
}

fn s_debug_octant_color(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Color(color)) = (grid_mut(object), value) {
        state.debug_octant_color = color;
    }
}

/// Registers `GridMap`.
pub fn init_grid_map_class() {
    init_node3d_class();
    crate::mesh_library::init_mesh_library_class();
    if class_db().class_exists("GridMap") {
        return;
    }
    let info = ClassInfo::new("GridMap", Some("Node3D"))
        .constructor(|| Box::new(GridMapState::default()))
        .method(method_with_defaults(
            "set_cell_item",
            &[
                ("position", VariantType::Vector3i),
                ("item", VariantType::Int),
                ("orientation", VariantType::Int),
            ],
            &[Variant::Int(0)],
            VariantType::Nil,
            m_set_cell_item,
        ))
        .method(method(
            "get_cell_item",
            &[("position", VariantType::Vector3i)],
            VariantType::Int,
            m_get_cell_item,
        ))
        .method(method(
            "get_cell_item_orientation",
            &[("position", VariantType::Vector3i)],
            VariantType::Int,
            m_get_cell_item_orientation,
        ))
        .method(method(
            "get_cell_item_basis",
            &[("position", VariantType::Vector3i)],
            VariantType::Basis,
            m_get_cell_item_basis,
        ))
        .method(method(
            "get_basis_with_orthogonal_index",
            &[("index", VariantType::Int)],
            VariantType::Basis,
            m_get_basis_with_orthogonal_index,
        ))
        .method(method(
            "get_orthogonal_index_from_basis",
            &[("basis", VariantType::Basis)],
            VariantType::Int,
            m_get_orthogonal_index_from_basis,
        ))
        .method(method(
            "local_to_map",
            &[("local_position", VariantType::Vector3)],
            VariantType::Vector3i,
            m_local_to_map,
        ))
        .method(method(
            "map_to_local",
            &[("map_position", VariantType::Vector3i)],
            VariantType::Vector3,
            m_map_to_local,
        ))
        .method(method("get_used_cells", &[], VariantType::Array, m_get_used_cells))
        .method(method(
            "get_used_cells_by_item",
            &[("item", VariantType::Int)],
            VariantType::Array,
            m_get_used_cells_by_item,
        ))
        .method(method("clear", &[], VariantType::Nil, m_clear))
        .method(method("get_meshes", &[], VariantType::Array, m_get_meshes))
        .method(method_with_defaults(
            "make_baked_meshes",
            &[
                ("gen_light_uv", VariantType::Bool),
                ("gen_light_uv", VariantType::Bool),
                ("light_uv_texel_size", VariantType::Float),
            ],
            &[Variant::Bool(false), Variant::Bool(false), Variant::Float(0.1)],
            VariantType::Nil,
            m_make_baked_meshes,
        ))
        .method(method(
            "get_bake_meshes",
            &[],
            VariantType::Array,
            m_get_bake_meshes,
        ))
        .method(method(
            "get_bake_mesh_instance",
            &[("idx", VariantType::Int)],
            VariantType::Array,
            m_get_bake_mesh_instance,
        ))
        .method(method(
            "clear_baked_meshes",
            &[],
            VariantType::Nil,
            m_clear_baked_meshes,
        ))
        .method(method(
            "get_octant_coords_from_cell_coords",
            &[("cell_coords", VariantType::Vector3i)],
            VariantType::Vector3i,
            m_get_octant_coords_from_cell_coords,
        ))
        .method(method(
            "get_octants_in_bounds",
            &[("from", VariantType::Vector3i), ("to", VariantType::Vector3i)],
            VariantType::Array,
            m_get_octants_in_bounds,
        ))
        .method(method(
            "get_used_octants",
            &[],
            VariantType::Array,
            m_get_used_octants,
        ))
        .method(method(
            "get_used_octants_by_item",
            &[("item", VariantType::Int)],
            VariantType::Array,
            m_get_used_octants_by_item,
        ))
        .method(method(
            "get_used_octants_in_bounds",
            &[("from", VariantType::Vector3i), ("to", VariantType::Vector3i)],
            VariantType::Array,
            m_get_used_octants_in_bounds,
        ))
        .method(method(
            "get_used_cells_in_octant",
            &[("octant", VariantType::Vector3i)],
            VariantType::Array,
            m_get_used_cells_in_octant,
        ))
        .method(method(
            "get_used_cells_in_octant_by_item",
            &[("octant", VariantType::Vector3i), ("item", VariantType::Int)],
            VariantType::Array,
            m_get_used_cells_in_octant_by_item,
        ))
        .method(method(
            "get_collision_layer_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            m_get_collision_layer_value,
        ))
        .method(method(
            "set_collision_layer_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            m_set_collision_layer_value,
        ))
        .method(method(
            "get_collision_mask_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            m_get_collision_mask_value,
        ))
        .method(method(
            "set_collision_mask_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            m_set_collision_mask_value,
        ))
        .method(method(
            "set_navigation_map",
            &[("map", VariantType::Rid)],
            VariantType::Nil,
            m_set_navigation_map,
        ))
        .method(method(
            "get_navigation_map",
            &[],
            VariantType::Rid,
            m_get_navigation_map,
        ))
        .method(method(
            "resource_changed",
            &[("resource", VariantType::Object)],
            VariantType::Nil,
            m_resource_changed,
        ))
        .property(property(
            "bake_navigation",
            VariantType::Bool,
            g_bake_navigation,
            s_bake_navigation,
        ))
        .property(property(
            "cell_center_x",
            VariantType::Bool,
            g_cell_center_x,
            s_cell_center_x,
        ))
        .property(property(
            "cell_center_y",
            VariantType::Bool,
            g_cell_center_y,
            s_cell_center_y,
        ))
        .property(property(
            "cell_center_z",
            VariantType::Bool,
            g_cell_center_z,
            s_cell_center_z,
        ))
        .property(property(
            "cell_octant_size",
            VariantType::Int,
            g_cell_octant_size,
            s_cell_octant_size,
        ))
        .property(property(
            "cell_scale",
            VariantType::Float,
            g_cell_scale,
            s_cell_scale,
        ))
        .property(property(
            "cell_size",
            VariantType::Vector3,
            g_cell_size,
            s_cell_size,
        ))
        .property(property(
            "collision_layer",
            VariantType::Int,
            g_collision_layer,
            s_collision_layer,
        ))
        .property(property(
            "collision_mask",
            VariantType::Int,
            g_collision_mask,
            s_collision_mask,
        ))
        .property(property(
            "collision_priority",
            VariantType::Float,
            g_collision_priority,
            s_collision_priority,
        ))
        .property(property(
            "collision_visibility_mode",
            VariantType::Int,
            g_collision_visibility_mode,
            s_collision_visibility_mode,
        ))
        .property(property(
            "debug_octant_color",
            VariantType::Color,
            g_debug_octant_color,
            s_debug_octant_color,
        ))
        .property(property(
            "debug_show_octants",
            VariantType::Bool,
            g_debug_show_octants,
            s_debug_show_octants,
        ))
        .property(property(
            "mesh_library",
            VariantType::Object,
            g_mesh_library,
            s_mesh_library,
        ))
        .property(property(
            "physics_material",
            VariantType::Object,
            g_physics_material,
            s_physics_material,
        ));
    register_class(info).expect("GridMap");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_grid_map_class();
        crate::mesh_3d::init_mesh_3d_classes();
        guard
    }

    #[test]
    fn orientation_table_has_24_unique_rotations() {
        let _guard = setup();
        let bases = orthogonal_bases();
        assert_eq!(bases.len(), 24);
        for (index, basis) in bases.iter().enumerate() {
            assert!((basis.determinant() - 1.0).abs() < 1e-5, "basis {index} not a rotation");
            assert_eq!(orientation_for_basis(*basis), index as i64);
        }
    }

    #[test]
    fn cells_round_trip_and_convert() {
        let _guard = setup();
        let node = Object::new("GridMap").unwrap();
        let mut object = node.lock().unwrap();
        let cell = Vector3i::new(1, 2, 3);
        object
            .call(
                "set_cell_item",
                &[Variant::Vector3i(cell), Variant::Int(5), Variant::Int(2)],
            )
            .unwrap();
        assert_eq!(
            object.call("get_cell_item", &[Variant::Vector3i(cell)]).unwrap(),
            Variant::Int(5)
        );
        assert_eq!(
            object
                .call("get_cell_item_orientation", &[Variant::Vector3i(cell)])
                .unwrap(),
            Variant::Int(2)
        );
        let local = match object.call("map_to_local", &[Variant::Vector3i(cell)]).unwrap() {
            Variant::Vector3(local) => local,
            other => panic!("expected a point, got {other:?}"),
        };
        assert!((local.x - 3.0).abs() < 1e-5, "cell centre x {local:?}");
        assert!((local.y - 5.0).abs() < 1e-5);
        assert!((local.z - 7.0).abs() < 1e-5);
        let back = object
            .call("local_to_map", &[Variant::Vector3(local)])
            .unwrap();
        assert_eq!(back, Variant::Vector3i(cell));
        let Variant::Array(used) = object.call("get_used_cells", &[]).unwrap() else {
            panic!("expected used cells");
        };
        assert_eq!(used.size(), 1);
        object
            .call(
                "set_cell_item",
                &[Variant::Vector3i(cell), Variant::Int(-1)],
            )
            .unwrap();
        assert_eq!(
            object.call("get_cell_item", &[Variant::Vector3i(cell)]).unwrap(),
            Variant::Int(-1)
        );
    }

    #[test]
    fn meshes_come_from_the_library() {
        let _guard = setup();
        let library = Object::new("MeshLibrary").unwrap();
        let mesh = Object::new("ArrayMesh").unwrap();
        let mesh_id = {
            let handle = mesh.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        let library_id = {
            let mut handle = library.lock().unwrap();
            handle.call("create_item", &[Variant::Int(1)]).unwrap();
            handle
                .call("set_item_mesh", &[Variant::Int(1), Variant::Object(mesh_id)])
                .unwrap();
            handle.get_instance_id().get_id()
        };
        let node = Object::new("GridMap").unwrap();
        let mut object = node.lock().unwrap();
        object.set("mesh_library", Variant::Object(library_id));
        object
            .call(
                "set_cell_item",
                &[
                    Variant::Vector3i(Vector3i::new(0, 0, 0)),
                    Variant::Int(1),
                    Variant::Int(0),
                ],
            )
            .unwrap();
        object
            .call(
                "set_cell_item",
                &[
                    Variant::Vector3i(Vector3i::new(9, 0, 0)),
                    Variant::Int(1),
                    Variant::Int(0),
                ],
            )
            .unwrap();
        let Variant::Array(meshes) = object.call("get_meshes", &[]).unwrap() else {
            panic!("expected meshes");
        };
        assert_eq!(meshes.size(), 4);
        let Variant::Array(octants) = object.call("get_used_octants", &[]).unwrap() else {
            panic!("expected octants");
        };
        assert_eq!(octants.size(), 2);
        let Variant::Array(in_octant) = object
            .call(
                "get_used_cells_in_octant",
                &[Variant::Vector3i(Vector3i::new(0, 0, 0))],
            )
            .unwrap()
        else {
            panic!("expected cells");
        };
        assert_eq!(in_octant.size(), 1);
        object
            .call(
                "make_baked_meshes",
                &[Variant::Bool(false), Variant::Bool(false), Variant::Float(0.1)],
            )
            .unwrap();
        let Variant::Array(baked) = object.call("get_bake_meshes", &[]).unwrap() else {
            panic!("expected baked meshes");
        };
        assert_eq!(baked.size(), 4);
    }

    #[test]
    fn layer_bits_and_defaults() {
        let _guard = setup();
        let node = Object::new("GridMap").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("cell_size"), Variant::Vector3(Vector3::new(2.0, 2.0, 2.0)));
        assert_eq!(object.get("cell_octant_size"), Variant::Int(8));
        assert_eq!(object.get("collision_layer"), Variant::Int(1));
        assert_eq!(object.get("cell_center_x"), Variant::Bool(true));
        object
            .call(
                "set_collision_layer_value",
                &[Variant::Int(3), Variant::Bool(true)],
            )
            .unwrap();
        assert_eq!(object.get("collision_layer"), Variant::Int(5));
        assert_eq!(
            object
                .call("get_collision_mask_value", &[Variant::Int(1)])
                .unwrap(),
            Variant::Bool(true)
        );
    }
}
