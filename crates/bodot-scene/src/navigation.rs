//! Navigation nodes and `NavigationMesh`.
//!
//! There is no `NavigationServer3D` yet, so no map or pathfinding runs: regions
//! and links only carry their configuration and a synthetic RID, and
//! `NavigationAgent3D` treats the target as directly reachable, reporting a
//! straight line as its path. `PARITY_LOG.md` records this.

use crate::node_3d::init_node3d_class;
use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::{Aabb, Vector3};
use bodot_core::object::{class_db, method, method_with_defaults, register_class, ClassInfo, Object};
use bodot_core::rid::{Rid, RidAllocator};
use bodot_core::variant::{Array, PackedInt32Array, PackedVector3Array, Variant, VariantType};

crate::prop_class! {
    NavigationRegion3DState,
    "enabled", Bool, Variant::Bool(true);
    "enter_cost", Float, Variant::Float(0.0);
    "navigation_layers", Int, Variant::Int(1);
    "navigation_mesh", Object, Variant::Nil;
    "travel_cost", Float, Variant::Float(1.0);
    "use_edge_connections", Bool, Variant::Bool(true);
}

crate::prop_class! {
    NavigationMeshState,
    "agent_height", Float, Variant::Float(1.5);
    "agent_max_climb", Float, Variant::Float(0.25);
    "agent_max_slope", Float, Variant::Float(45.0);
    "agent_radius", Float, Variant::Float(0.5);
    "border_size", Float, Variant::Float(0.0);
    "cell_height", Float, Variant::Float(0.25);
    "cell_size", Float, Variant::Float(0.25);
    "detail_sample_distance", Float, Variant::Float(6.0);
    "detail_sample_max_error", Float, Variant::Float(1.0);
    "edge_max_error", Float, Variant::Float(1.3);
    "edge_max_length", Float, Variant::Float(0.0);
    "filter_baking_aabb", Aabb, Variant::Aabb(Aabb::new(Vector3::ZERO, Vector3::ZERO));
    "filter_baking_aabb_offset", Vector3, Variant::Vector3(Vector3::ZERO);
    "filter_ledge_spans", Bool, Variant::Bool(false);
    "filter_low_hanging_obstacles", Bool, Variant::Bool(false);
    "filter_walkable_low_height_spans", Bool, Variant::Bool(false);
    "geometry_collision_mask", Int, Variant::Int(4294967295);
    "geometry_parsed_geometry_type", Int, Variant::Int(0);
    "geometry_source_geometry_mode", Int, Variant::Int(0);
    "geometry_source_group_name", String, Variant::String(bodot_core::string::GString::from_utf8("navigation_mesh_source_group"));
    "region_merge_size", Float, Variant::Float(20.0);
    "region_min_size", Float, Variant::Float(2.0);
    "sample_partition_type", Int, Variant::Int(0);
    "vertices_per_polygon", Float, Variant::Float(6.0);
}

crate::prop_class! {
    NavigationLink3DState,
    "bidirectional", Bool, Variant::Bool(true);
    "enabled", Bool, Variant::Bool(true);
    "end_position", Vector3, Variant::Vector3(Vector3::ZERO);
    "enter_cost", Float, Variant::Float(0.0);
    "navigation_layers", Int, Variant::Int(1);
    "start_position", Vector3, Variant::Vector3(Vector3::ZERO);
    "travel_cost", Float, Variant::Float(1.0);
}

crate::prop_class! {
    NavigationObstacle3DState,
    "affect_navigation_mesh", Bool, Variant::Bool(false);
    "avoidance_enabled", Bool, Variant::Bool(true);
    "avoidance_layers", Int, Variant::Int(1);
    "carve_navigation_mesh", Bool, Variant::Bool(true);
    "height", Float, Variant::Float(1.0);
    "radius", Float, Variant::Float(1.0);
    "use_3d_avoidance", Bool, Variant::Bool(false);
    "velocity", Vector3, Variant::Vector3(Vector3::ZERO);
    "vertices", PackedVector3Array, Variant::PackedVector3Array(PackedVector3Array::new());
}

crate::prop_class! {
    NavigationAgent3DState,
    "avoidance_enabled", Bool, Variant::Bool(false);
    "avoidance_layers", Int, Variant::Int(1);
    "avoidance_mask", Int, Variant::Int(1);
    "avoidance_priority", Float, Variant::Float(1.0);
    "debug_enabled", Bool, Variant::Bool(false);
    "debug_path_custom_color", Color, Variant::Color(bodot_core::math::Color::WHITE);
    "debug_path_custom_point_size", Float, Variant::Float(4.0);
    "debug_use_custom", Bool, Variant::Bool(false);
    "height", Float, Variant::Float(1.0);
    "keep_y_velocity", Bool, Variant::Bool(true);
    "max_neighbors", Int, Variant::Int(10);
    "max_speed", Float, Variant::Float(10.0);
    "navigation_layers", Int, Variant::Int(1);
    "neighbor_distance", Float, Variant::Float(50.0);
    "path_desired_distance", Float, Variant::Float(1.0);
    "path_height_offset", Float, Variant::Float(0.0);
    "path_max_distance", Float, Variant::Float(3.0);
    "path_metadata_flags", Int, Variant::Int(7);
    "path_postprocessing", Int, Variant::Int(0);
    "path_return_max_length", Float, Variant::Float(0.0);
    "path_return_max_radius", Float, Variant::Float(0.0);
    "path_search_max_distance", Float, Variant::Float(0.0);
    "path_search_max_polygons", Int, Variant::Int(4096);
    "pathfinding_algorithm", Int, Variant::Int(0);
    "radius", Float, Variant::Float(0.5);
    "simplify_epsilon", Float, Variant::Float(0.25);
    "simplify_path", Bool, Variant::Bool(false);
    "target_desired_distance", Float, Variant::Float(1.0);
    "target_position", Vector3, Variant::Vector3(Vector3::ZERO);
    "time_horizon_agents", Float, Variant::Float(1.0);
    "time_horizon_obstacles", Float, Variant::Float(0.0);
    "use_3d_avoidance", Bool, Variant::Bool(false);
    "velocity", Vector3, Variant::Vector3(Vector3::ZERO);
}

fn nav_rid_allocator() -> &'static RidAllocator<()> {
    static ALLOCATOR: std::sync::OnceLock<RidAllocator<()>> = std::sync::OnceLock::new();
    ALLOCATOR.get_or_init(RidAllocator::new)
}

fn rid_for<S>(object: &mut Object, slot: &str) -> Rid
where
    S: 'static + Send + Sync + HasValues,
{
    if let Some(rid) = object
        .state::<S>()
        .and_then(|state| state.values().get(slot))
        .and_then(|value| match value {
            Variant::Rid(rid) => Some(*rid),
            _ => None,
        })
    {
        return rid;
    }
    let rid = nav_rid_allocator().allocate(());
    set_value::<S>(object, slot, Variant::Rid(rid));
    rid
}

fn get_value<S>(object: &Object, name: &str) -> Variant
where
    S: 'static + Send + Sync + HasValues,
{
    object
        .state::<S>()
        .and_then(|state| state.values().get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_value<S>(object: &mut Object, name: &str, value: Variant)
where
    S: 'static + Send + Sync + HasValues,
{
    if let Some(state) = object.state_mut::<S>() {
        state.values_mut().insert(name.to_string(), value);
    }
}

pub trait HasValues {
    fn values(&self) -> &std::collections::BTreeMap<String, Variant>;
    fn values_mut(&mut self) -> &mut std::collections::BTreeMap<String, Variant>;
}

macro_rules! impl_has_values {
    ($($state:ident),*) => {
        $(
            impl HasValues for $state {
                fn values(&self) -> &std::collections::BTreeMap<String, Variant> {
                    &self.values
                }

                fn values_mut(&mut self) -> &mut std::collections::BTreeMap<String, Variant> {
                    &mut self.values
                }
            }
        )*
    };
}

impl_has_values!(
    NavigationRegion3DState,
    NavigationMeshState,
    NavigationLink3DState,
    NavigationObstacle3DState,
    NavigationAgent3DState
);

fn layer_value<S>(object: &mut Object, args: &[Variant]) -> Result<Variant, String>
where
    S: 'static + Send + Sync + HasValues,
{
    let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
    let layers = get_value::<S>(object, "navigation_layers").as_int();
    if !(1..=32).contains(&layer) {
        return Ok(Variant::Bool(false));
    }
    Ok(Variant::Bool(layers & (1 << (layer - 1)) != 0))
}

fn set_layer_value<S>(object: &mut Object, args: &[Variant]) -> Result<Variant, String>
where
    S: 'static + Send + Sync + HasValues,
{
    let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if !(1..=32).contains(&layer) {
        return Ok(Variant::Nil);
    }
    let mut layers = get_value::<S>(object, "navigation_layers").as_int();
    if enabled {
        layers |= 1 << (layer - 1);
    } else {
        layers &= !(1 << (layer - 1));
    }
    set_value::<S>(object, "navigation_layers", Variant::Int(layers));
    Ok(Variant::Nil)
}

fn m_region_bake(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    sync_region(object);
    Ok(Variant::Nil)
}

/// Publishes the region's mesh, transform and costs to the navigation server.
/// Called when the region is baked or queried, since the property setters are
/// generic and cannot observe `navigation_mesh` assignments.
pub fn sync_region(object: &mut Object) {
    let mesh_id = match get_value::<NavigationRegion3DState>(object, "navigation_mesh") {
        Variant::Object(id) => id,
        _ => 0,
    };
    let (vertices, polygons) = if mesh_id == 0 {
        (Vec::new(), Vec::new())
    } else {
        bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(mesh_id))
            .and_then(|handle| {
                let mesh = handle.lock().unwrap_or_else(|error| error.into_inner());
                let state = mesh.state::<NavigationMeshState>()?;
                let vertices = match state.values.get("vertices") {
                    Some(Variant::PackedVector3Array(array)) => array.as_slice().to_vec(),
                    _ => Vec::new(),
                };
                let polygons = match state.values.get("polygons") {
                    Some(Variant::Array(array)) => (0..array.size())
                        .filter_map(|index| array.get(index))
                        .filter_map(|value| match value {
                            Variant::PackedInt32Array(indices) => Some(indices.as_slice().to_vec()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                Some((vertices, polygons))
            })
            .unwrap_or_default()
    };
    let map = match get_value::<NavigationRegion3DState>(object, "navigation_map") {
        Variant::Rid(rid) if rid.is_valid() => rid,
        _ => {
            let rid = crate::navigation_server::create_map();
            set_value::<NavigationRegion3DState>(object, "navigation_map", Variant::Rid(rid));
            rid
        }
    };
    let region = match get_value::<NavigationRegion3DState>(object, "region_rid") {
        Variant::Rid(rid) if rid.is_valid() => rid,
        _ => {
            let rid = crate::navigation_server::add_region(
                map,
                vertices.clone(),
                polygons.clone(),
            );
            set_value::<NavigationRegion3DState>(object, "region_rid", Variant::Rid(rid));
            rid
        }
    };
    crate::navigation_server::set_region_mesh(region, vertices, polygons);
    let transform = crate::node_3d::global_transform_of(object);
    crate::navigation_server::set_region_geometry(
        region,
        transform,
        get_value::<NavigationRegion3DState>(object, "enabled").as_bool(),
        get_value::<NavigationRegion3DState>(object, "navigation_layers").as_int(),
        get_value::<NavigationRegion3DState>(object, "travel_cost").as_float() as f32,
        get_value::<NavigationRegion3DState>(object, "enter_cost").as_float() as f32,
    );
}

fn m_region_bounds(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let vertices = m_mesh_vertices(object, &[])?;
    let mut min = Vector3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut max = Vector3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    if let Variant::PackedVector3Array(points) = vertices {
        for point in points.as_slice() {
            min = Vector3::new(min.x.min(point.x), min.y.min(point.y), min.z.min(point.z));
            max = Vector3::new(max.x.max(point.x), max.y.max(point.y), max.z.max(point.z));
        }
    }
    if !min.x.is_finite() {
        min = Vector3::ZERO;
        max = Vector3::ZERO;
    }
    Ok(Variant::Aabb(Aabb::new(min, max - min)))
}

fn m_region_get_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(rid_for::<NavigationRegion3DState>(object, "region_rid")))
}

fn m_region_is_baking(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = object;
    Ok(Variant::Bool(false))
}

fn m_region_get_map(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if object.state::<NavigationRegion3DState>().is_some() {
        return Ok(Variant::Rid(rid_for::<NavigationRegion3DState>(object, "navigation_map")));
    }
    if object.state::<NavigationLink3DState>().is_some() {
        return Ok(Variant::Rid(rid_for::<NavigationLink3DState>(object, "navigation_map")));
    }
    if object.state::<NavigationObstacle3DState>().is_some() {
        return Ok(Variant::Rid(rid_for::<NavigationObstacle3DState>(object, "navigation_map")));
    }
    Ok(Variant::Rid(rid_for::<NavigationAgent3DState>(object, "navigation_map")))
}

fn m_region_set_map(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Rid(rid)) = args.first() {
        if let Some(state) = object.state_mut::<NavigationRegion3DState>() {
            state
                .values
                .insert("navigation_map".to_string(), Variant::Rid(*rid));
        } else if let Some(state) = object.state_mut::<NavigationLink3DState>() {
            state
                .values
                .insert("navigation_map".to_string(), Variant::Rid(*rid));
        } else if let Some(state) = object.state_mut::<NavigationObstacle3DState>() {
            state
                .values
                .insert("navigation_map".to_string(), Variant::Rid(*rid));
        } else if let Some(state) = object.state_mut::<NavigationAgent3DState>() {
            state
                .values
                .insert("navigation_map".to_string(), Variant::Rid(*rid));
        }
    }
    Ok(Variant::Nil)
}

fn m_link_get_global_start(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let local = get_value::<NavigationLink3DState>(object, "start_position");
    let start = match local {
        Variant::Vector3(position) => position,
        _ => Vector3::ZERO,
    };
    Ok(Variant::Vector3(
        crate::node_3d::global_transform_of(object).origin + start,
    ))
}

fn m_link_get_global_end(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let local = get_value::<NavigationLink3DState>(object, "end_position");
    let end = match local {
        Variant::Vector3(position) => position,
        _ => Vector3::ZERO,
    };
    Ok(Variant::Vector3(
        crate::node_3d::global_transform_of(object).origin + end,
    ))
}

fn m_link_set_global_start(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = match args.first() {
        Some(Variant::Vector3(position)) => *position,
        _ => return Ok(Variant::Nil),
    };
    let origin = crate::node_3d::global_transform_of(object).origin;
    set_value::<NavigationLink3DState>(
        object,
        "start_position",
        Variant::Vector3(position - origin),
    );
    Ok(Variant::Nil)
}

fn m_link_set_global_end(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let position = match args.first() {
        Some(Variant::Vector3(position)) => *position,
        _ => return Ok(Variant::Nil),
    };
    let origin = crate::node_3d::global_transform_of(object).origin;
    set_value::<NavigationLink3DState>(
        object,
        "end_position",
        Variant::Vector3(position - origin),
    );
    Ok(Variant::Nil)
}

fn m_link_get_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(rid_for::<NavigationLink3DState>(object, "link_rid")))
}

fn m_obstacle_get_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(rid_for::<NavigationObstacle3DState>(object, "obstacle_rid")))
}

fn m_mesh_vertices(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(get_value::<NavigationMeshState>(object, "vertices"))
}

fn m_mesh_set_vertices(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let vertices = args.first().cloned().unwrap_or(Variant::Nil);
    set_value::<NavigationMeshState>(object, "vertices", vertices);
    Ok(Variant::Nil)
}

fn polygons(object: &Object) -> Array {
    match object
        .state::<NavigationMeshState>()
        .and_then(|state| state.values.get("polygons").cloned())
    {
        Some(Variant::Array(polygons)) => polygons,
        _ => Array::new(),
    }
}

fn set_polygons(object: &mut Object, polygons: Array) {
    if let Some(state) = object.state_mut::<NavigationMeshState>() {
        state
            .values
            .insert("polygons".to_string(), Variant::Array(polygons));
    }
}

fn m_mesh_add_polygon(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let indices = match args.first() {
        Some(Variant::PackedInt32Array(indices)) => indices.clone(),
        _ => PackedInt32Array::new(),
    };
    let list = polygons(object);
    list.push_back(Variant::PackedInt32Array(indices));
    set_polygons(object, list);
    Ok(Variant::Nil)
}

fn m_mesh_get_polygon(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(-1);
    let polygon = usize::try_from(index)
        .ok()
        .and_then(|index| polygons(object).get(index))
        .unwrap_or(Variant::PackedInt32Array(PackedInt32Array::new()));
    Ok(polygon)
}

fn m_mesh_get_polygon_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(polygons(object).size() as i64))
}

fn m_mesh_clear_polygons(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_polygons(object, Array::new());
    Ok(Variant::Nil)
}

fn m_mesh_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_polygons(object, Array::new());
    set_value::<NavigationMeshState>(
        object,
        "vertices",
        Variant::PackedVector3Array(PackedVector3Array::new()),
    );
    Ok(Variant::Nil)
}

fn m_mesh_create_from_mesh(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    // Without a bake pipeline the best we can do is adopt the mesh surfaces as
    // a single empty navigation mesh.
    let _ = args;
    set_polygons(object, Array::new());
    set_value::<NavigationMeshState>(
        object,
        "vertices",
        Variant::PackedVector3Array(PackedVector3Array::new()),
    );
    Ok(Variant::Nil)
}

fn m_mesh_get_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
    let mask = get_value::<NavigationMeshState>(object, "geometry_collision_mask").as_int();
    if !(1..=32).contains(&layer) {
        return Ok(Variant::Bool(false));
    }
    Ok(Variant::Bool(mask & (1 << (layer - 1)) != 0))
}

fn m_mesh_set_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if !(1..=32).contains(&layer) {
        return Ok(Variant::Nil);
    }
    let mut mask = get_value::<NavigationMeshState>(object, "geometry_collision_mask").as_int();
    if enabled {
        mask |= 1 << (layer - 1);
    } else {
        mask &= !(1 << (layer - 1));
    }
    set_value::<NavigationMeshState>(
        object,
        "geometry_collision_mask",
        Variant::Int(mask),
    );
    Ok(Variant::Nil)
}

fn agent_position(object: &Object) -> Vector3 {
    match get_value::<NavigationAgent3DState>(object, "agent_position") {
        Variant::Vector3(position) => position,
        _ => Vector3::ZERO,
    }
}

fn agent_target(object: &Object) -> Vector3 {
    match get_value::<NavigationAgent3DState>(object, "target_position") {
        Variant::Vector3(position) => position,
        _ => Vector3::ZERO,
    }
}

fn m_agent_distance_to_target(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        agent_position(object).distance_to(agent_target(object)) as f64,
    ))
}

fn agent_server_path(object: &Object) -> Vec<Vector3> {
    let from = agent_position(object);
    let to = agent_target(object);
    let map = match get_value::<NavigationAgent3DState>(object, "navigation_map") {
        Variant::Rid(rid) if rid.is_valid() => rid,
        _ => return vec![from, to],
    };
    let layers = get_value::<NavigationAgent3DState>(object, "navigation_layers").as_int();
    crate::navigation_server::query_path(map, from, to, layers)
}

fn m_agent_path(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut path = PackedVector3Array::new();
    for point in agent_server_path(object) {
        path.push_back(point);
    }
    Ok(Variant::PackedVector3Array(path))
}

fn m_agent_path_index(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        get_value::<NavigationAgent3DState>(object, "path_index").as_int(),
    ))
}

fn m_agent_next_path_position(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let path = agent_server_path(object);
    let index = usize::try_from(get_value::<NavigationAgent3DState>(object, "path_index").as_int())
        .unwrap_or(0)
        .min(path.len().saturating_sub(1));
    let desired = get_value::<NavigationAgent3DState>(object, "path_desired_distance").as_float() as f32;
    let position = agent_position(object);
    if position.distance_to(path[index]) <= desired && index + 1 < path.len() {
        set_value::<NavigationAgent3DState>(object, "path_index", Variant::Int((index + 1) as i64));
    }
    Ok(Variant::Vector3(path[index]))
}

fn m_agent_final_position(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector3(agent_target(object)))
}

fn m_agent_path_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        agent_position(object).distance_to(agent_target(object)) as f64,
    ))
}

fn m_agent_is_finished(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        get_value::<NavigationAgent3DState>(object, "path_index").as_int() >= 1,
    ))
}

fn m_agent_is_target_reachable(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(true))
}

fn m_agent_is_target_reached(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let desired =
        get_value::<NavigationAgent3DState>(object, "target_desired_distance").as_float();
    Ok(Variant::Bool(
        agent_position(object).distance_to(agent_target(object)) <= desired as f32,
    ))
}

fn m_agent_set_velocity_forced(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let velocity = match args.first() {
        Some(Variant::Vector3(velocity)) => *velocity,
        _ => Vector3::ZERO,
    };
    set_value::<NavigationAgent3DState>(
        object,
        "velocity_forced",
        Variant::Vector3(velocity),
    );
    Ok(Variant::Nil)
}

fn m_agent_navigation_result(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut path = PackedVector3Array::new();
    path.push_back(agent_position(object));
    path.push_back(agent_target(object));
    Ok(Variant::PackedVector3Array(path))
}

/// Registers the navigation nodes and `NavigationMesh`.
pub fn init_navigation_classes() {
    init_node3d_class();
    init_resource_classes();
    if class_db().class_exists("NavigationMesh") {
        return;
    }
    let mesh = NavigationMeshState::register(ClassInfo::new("NavigationMesh", Some("Resource")))
        .constructor(|| Box::new(NavigationMeshState::default()))
        .method(method("get_vertices", &[], VariantType::PackedVector3Array, m_mesh_vertices))
        .method(method(
            "set_vertices",
            &[("vertices", VariantType::PackedVector3Array)],
            VariantType::Nil,
            m_mesh_set_vertices,
        ))
        .method(method(
            "add_polygon",
            &[("polygon", VariantType::PackedInt32Array)],
            VariantType::Nil,
            m_mesh_add_polygon,
        ))
        .method(method(
            "get_polygon",
            &[("idx", VariantType::Int)],
            VariantType::PackedInt32Array,
            m_mesh_get_polygon,
        ))
        .method(method(
            "get_polygon_count",
            &[],
            VariantType::Int,
            m_mesh_get_polygon_count,
        ))
        .method(method(
            "clear_polygons",
            &[],
            VariantType::Nil,
            m_mesh_clear_polygons,
        ))
        .method(method("clear", &[], VariantType::Nil, m_mesh_clear))
        .method(method(
            "create_from_mesh",
            &[("mesh", VariantType::Object)],
            VariantType::Nil,
            m_mesh_create_from_mesh,
        ))
        .method(method(
            "get_collision_mask_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            m_mesh_get_collision_mask_value,
        ))
        .method(method(
            "set_collision_mask_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            m_mesh_set_collision_mask_value,
        ));
    register_class(mesh).expect("NavigationMesh");

    let region = NavigationRegion3DState::register(ClassInfo::new("NavigationRegion3D", Some("Node3D")))
        .constructor(|| Box::new(NavigationRegion3DState::default()))
        .method(method_with_defaults(
            "bake_navigation_mesh",
            &[("on_thread", VariantType::Bool)],
            &[Variant::Bool(true)],
            VariantType::Nil,
            m_region_bake,
        ))
        .method(method("get_bounds", &[], VariantType::Aabb, m_region_bounds))
        .method(method(
            "get_navigation_layer_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            layer_value::<NavigationRegion3DState>,
        ))
        .method(method(
            "set_navigation_layer_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            set_layer_value::<NavigationRegion3DState>,
        ))
        .method(method(
            "get_navigation_map",
            &[],
            VariantType::Rid,
            m_region_get_map,
        ))
        .method(method(
            "set_navigation_map",
            &[("navigation_map", VariantType::Rid)],
            VariantType::Nil,
            m_region_set_map,
        ))
        .method(method("get_region_rid", &[], VariantType::Rid, m_region_get_rid))
        .method(method("get_rid", &[], VariantType::Rid, m_region_get_rid))
        .method(method("is_baking", &[], VariantType::Bool, m_region_is_baking));
    register_class(region).expect("NavigationRegion3D");

    let link = NavigationLink3DState::register(ClassInfo::new("NavigationLink3D", Some("Node3D")))
        .constructor(|| Box::new(NavigationLink3DState::default()))
        .method(method(
            "get_global_start_position",
            &[],
            VariantType::Vector3,
            m_link_get_global_start,
        ))
        .method(method(
            "set_global_start_position",
            &[("position", VariantType::Vector3)],
            VariantType::Nil,
            m_link_set_global_start,
        ))
        .method(method(
            "get_global_end_position",
            &[],
            VariantType::Vector3,
            m_link_get_global_end,
        ))
        .method(method(
            "set_global_end_position",
            &[("position", VariantType::Vector3)],
            VariantType::Nil,
            m_link_set_global_end,
        ))
        .method(method(
            "get_navigation_layer_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            layer_value::<NavigationLink3DState>,
        ))
        .method(method(
            "set_navigation_layer_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            set_layer_value::<NavigationLink3DState>,
        ))
        .method(method(
            "get_navigation_map",
            &[],
            VariantType::Rid,
            m_region_get_map,
        ))
        .method(method(
            "set_navigation_map",
            &[("navigation_map", VariantType::Rid)],
            VariantType::Nil,
            m_region_set_map,
        ))
        .method(method("get_rid", &[], VariantType::Rid, m_link_get_rid));
    register_class(link).expect("NavigationLink3D");

    let obstacle = NavigationObstacle3DState::register(ClassInfo::new(
        "NavigationObstacle3D",
        Some("Node3D"),
    ))
    .constructor(|| Box::new(NavigationObstacle3DState::default()))
    .method(method(
        "get_avoidance_layer_value",
        &[("layer_number", VariantType::Int)],
        VariantType::Bool,
        |object, args| {
            let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
            let layers = get_value::<NavigationObstacle3DState>(object, "avoidance_layers").as_int();
            if !(1..=32).contains(&layer) {
                return Ok(Variant::Bool(false));
            }
            Ok(Variant::Bool(layers & (1 << (layer - 1)) != 0))
        },
    ))
    .method(method(
        "set_avoidance_layer_value",
        &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
        VariantType::Nil,
        |object, args| {
            let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
            let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
            if !(1..=32).contains(&layer) {
                return Ok(Variant::Nil);
            }
            let mut layers = get_value::<NavigationObstacle3DState>(object, "avoidance_layers").as_int();
            if enabled {
                layers |= 1 << (layer - 1);
            } else {
                layers &= !(1 << (layer - 1));
            }
            set_value::<NavigationObstacle3DState>(object, "avoidance_layers", Variant::Int(layers));
            Ok(Variant::Nil)
        },
    ))
    .method(method(
        "get_navigation_map",
        &[],
        VariantType::Rid,
        m_region_get_map,
    ))
    .method(method(
        "set_navigation_map",
        &[("navigation_map", VariantType::Rid)],
        VariantType::Nil,
        m_region_set_map,
    ))
    .method(method(
        "get_rid",
        &[],
        VariantType::Rid,
        m_obstacle_get_rid,
    ));
    register_class(obstacle).expect("NavigationObstacle3D");

    let agent = NavigationAgent3DState::register(ClassInfo::new("NavigationAgent3D", Some("Node")))
        .constructor(|| Box::new(NavigationAgent3DState::default()))
        .method(method(
            "distance_to_target",
            &[],
            VariantType::Float,
            m_agent_distance_to_target,
        ))
        .method(method(
            "get_current_navigation_path",
            &[],
            VariantType::PackedVector3Array,
            m_agent_path,
        ))
        .method(method(
            "get_current_navigation_path_index",
            &[],
            VariantType::Int,
            m_agent_path_index,
        ))
        .method(method(
            "get_current_navigation_result",
            &[],
            VariantType::PackedVector3Array,
            m_agent_navigation_result,
        ))
        .method(method(
            "get_final_position",
            &[],
            VariantType::Vector3,
            m_agent_final_position,
        ))
        .method(method(
            "get_next_path_position",
            &[],
            VariantType::Vector3,
            m_agent_next_path_position,
        ))
        .method(method(
            "get_path_length",
            &[],
            VariantType::Float,
            m_agent_path_length,
        ))
        .method(method(
            "is_navigation_finished",
            &[],
            VariantType::Bool,
            m_agent_is_finished,
        ))
        .method(method(
            "is_target_reachable",
            &[],
            VariantType::Bool,
            m_agent_is_target_reachable,
        ))
        .method(method(
            "is_target_reached",
            &[],
            VariantType::Bool,
            m_agent_is_target_reached,
        ))
        .method(method(
            "get_navigation_layer_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            layer_value::<NavigationAgent3DState>,
        ))
        .method(method(
            "set_navigation_layer_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            set_layer_value::<NavigationAgent3DState>,
        ))
        .method(method(
            "get_avoidance_layer_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            |object, args| {
                let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
                let layers = get_value::<NavigationAgent3DState>(object, "avoidance_layers").as_int();
                if !(1..=32).contains(&layer) {
                    return Ok(Variant::Bool(false));
                }
                Ok(Variant::Bool(layers & (1 << (layer - 1)) != 0))
            },
        ))
        .method(method(
            "set_avoidance_layer_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            |object, args| {
                let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
                let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
                if !(1..=32).contains(&layer) {
                    return Ok(Variant::Nil);
                }
                let mut layers = get_value::<NavigationAgent3DState>(object, "avoidance_layers").as_int();
                if enabled {
                    layers |= 1 << (layer - 1);
                } else {
                    layers &= !(1 << (layer - 1));
                }
                set_value::<NavigationAgent3DState>(object, "avoidance_layers", Variant::Int(layers));
                Ok(Variant::Nil)
            },
        ))
        .method(method(
            "get_avoidance_mask_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            |object, args| {
                let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
                let layers = get_value::<NavigationAgent3DState>(object, "avoidance_mask").as_int();
                if !(1..=32).contains(&layer) {
                    return Ok(Variant::Bool(false));
                }
                Ok(Variant::Bool(layers & (1 << (layer - 1)) != 0))
            },
        ))
        .method(method(
            "set_avoidance_mask_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            |object, args| {
                let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
                let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
                if !(1..=32).contains(&layer) {
                    return Ok(Variant::Nil);
                }
                let mut layers = get_value::<NavigationAgent3DState>(object, "avoidance_mask").as_int();
                if enabled {
                    layers |= 1 << (layer - 1);
                } else {
                    layers &= !(1 << (layer - 1));
                }
                set_value::<NavigationAgent3DState>(object, "avoidance_mask", Variant::Int(layers));
                Ok(Variant::Nil)
            },
        ))
        .method(method(
            "get_navigation_map",
            &[],
            VariantType::Rid,
            m_region_get_map,
        ))
        .method(method(
            "set_navigation_map",
            &[("navigation_map", VariantType::Rid)],
            VariantType::Nil,
            m_region_set_map,
        ))
        .method(method("get_rid", &[], VariantType::Rid, m_obstacle_get_rid))
        .method(method(
            "set_velocity_forced",
            &[("velocity", VariantType::Vector3)],
            VariantType::Nil,
            m_agent_set_velocity_forced,
        ));
    register_class(agent).expect("NavigationAgent3D");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_navigation_classes();
        guard
    }

    #[test]
    fn navigation_mesh_polygons() {
        let _guard = setup();
        let node = Object::new("NavigationMesh").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("agent_radius"), Variant::Float(0.5));
        assert_eq!(object.get("cell_size"), Variant::Float(0.25));
        assert_eq!(
            object.call("get_polygon_count", &[]).unwrap(),
            Variant::Int(0)
        );
        let mut polygon = PackedInt32Array::new();
        polygon.push_back(0);
        polygon.push_back(1);
        polygon.push_back(2);
        object
            .call(
                "add_polygon",
                &[Variant::PackedInt32Array(polygon.clone())],
            )
            .unwrap();
        assert_eq!(
            object.call("get_polygon_count", &[]).unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            object.call("get_polygon", &[Variant::Int(0)]).unwrap(),
            Variant::PackedInt32Array(polygon)
        );
        object.call("clear", &[]).unwrap();
        assert_eq!(
            object.call("get_polygon_count", &[]).unwrap(),
            Variant::Int(0)
        );
    }

    #[test]
    fn region_layers_and_bounds() {
        let _guard = setup();
        let node = Object::new("NavigationRegion3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("enabled"), Variant::Bool(true));
        assert_eq!(object.get("travel_cost"), Variant::Float(1.0));
        assert_eq!(
            object
                .call("get_navigation_layer_value", &[Variant::Int(1)])
                .unwrap(),
            Variant::Bool(true)
        );
        object
            .call(
                "set_navigation_layer_value",
                &[Variant::Int(3), Variant::Bool(true)],
            )
            .unwrap();
        assert_eq!(object.get("navigation_layers"), Variant::Int(5));
        let bounds = object.call("get_bounds", &[]).unwrap();
        assert!(matches!(bounds, Variant::Aabb(_)));
        let rid = object.call("get_region_rid", &[]).unwrap();
        assert!(matches!(rid, Variant::Rid(rid) if rid.is_valid()));
        assert_eq!(
            object.call("is_baking", &[]).unwrap(),
            Variant::Bool(false)
        );
    }

    #[test]
    fn link_positions_and_agent_path() {
        let _guard = setup();
        let link = Object::new("NavigationLink3D").unwrap();
        let mut object = link.lock().unwrap();
        object.set("start_position", Variant::Vector3(Vector3::new(1.0, 0.0, 0.0)));
        object.set("end_position", Variant::Vector3(Vector3::new(2.0, 0.0, 0.0)));
        assert_eq!(
            object.call("get_global_start_position", &[]).unwrap(),
            Variant::Vector3(Vector3::new(1.0, 0.0, 0.0))
        );
        object
            .call(
                "set_global_end_position",
                &[Variant::Vector3(Vector3::new(4.0, 0.0, 0.0))],
            )
            .unwrap();
        assert_eq!(
            object.get("end_position"),
            Variant::Vector3(Vector3::new(4.0, 0.0, 0.0))
        );
        drop(object);

        let agent = Object::new("NavigationAgent3D").unwrap();
        let mut object = agent.lock().unwrap();
        object.set("agent_position", Variant::Vector3(Vector3::new(0.0, 0.0, 0.0)));
        object.set("target_position", Variant::Vector3(Vector3::new(3.0, 4.0, 0.0)));
        assert_eq!(
            object.call("distance_to_target", &[]).unwrap(),
            Variant::Float(5.0)
        );
        assert_eq!(
            object.call("get_path_length", &[]).unwrap(),
            Variant::Float(5.0)
        );
        assert_eq!(
            object.call("is_target_reached", &[]).unwrap(),
            Variant::Bool(false)
        );
        assert_eq!(
            object.call("is_navigation_finished", &[]).unwrap(),
            Variant::Bool(false)
        );
        match object.call("get_current_navigation_path", &[]).unwrap() {
            Variant::PackedVector3Array(path) => assert_eq!(path.size(), 2),
            other => panic!("unexpected path {other:?}"),
        }
        object
            .call(
                "set_velocity_forced",
                &[Variant::Vector3(Vector3::new(1.0, 0.0, 0.0))],
            )
            .unwrap();
    }
}
