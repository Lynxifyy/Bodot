//! `NavigationServer3D` (servers/navigation_server_3d.cpp), scoped to the map,
//! region, agent, link and obstacle lifecycle plus path queries.
//!
//! Regions publish a `NavigationMesh`; `map_get_path` runs A* over the polygons
//! of every enabled region of the map, stitching regions together by matching
//! vertex positions, and returns polygon centroids between origin and
//! destination. Paths are therefore mesh-accurate but not portal-exact, and
//! avoidance is not simulated: agents only store their avoidance settings.
//! The avoidance/debug/bake entry points of upstream are not registered yet;
//! `PARITY_LOG.md` lists them.

use crate::navigation::init_navigation_classes;
use bodot_core::math::{Aabb, Transform3D, Vector3};
use bodot_core::object::{class_db, method, register_class, ClassInfo, Object, ObjectDb, ObjectId};
use bodot_core::rid::{Rid, RidAllocator};
use bodot_core::variant::{PackedInt32Array, PackedInt64Array, PackedVector3Array, Variant, VariantType};
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct NavMap {
    pub active: bool,
    pub cell_size: f32,
    pub cell_height: f32,
    pub edge_connection_margin: f32,
    pub link_connection_radius: f32,
    pub merge_rasterizer_cell_scale: f32,
    pub up: Vector3,
    pub use_edge_connections: bool,
    pub use_async_iterations: bool,
    pub iteration_id: i64,
    pub regions: Vec<u64>,
    pub links: Vec<u64>,
    pub agents: Vec<u64>,
    pub obstacles: Vec<u64>,
}

impl Default for NavMap {
    fn default() -> Self {
        Self {
            active: true,
            cell_size: 0.25,
            cell_height: 0.25,
            edge_connection_margin: 0.25,
            link_connection_radius: 1.0,
            merge_rasterizer_cell_scale: 1.0,
            up: Vector3::new(0.0, 1.0, 0.0),
            use_edge_connections: true,
            use_async_iterations: false,
            iteration_id: 1,
            regions: Vec::new(),
            links: Vec::new(),
            agents: Vec::new(),
            obstacles: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct NavRegion {
    pub map: u64,
    pub enabled: bool,
    pub use_edge_connections: bool,
    pub use_async_iterations: bool,
    pub enter_cost: f32,
    pub travel_cost: f32,
    pub navigation_layers: i64,
    pub owner_id: u64,
    pub iteration_id: i64,
    pub transform: Transform3D,
    pub vertices: Vec<Vector3>,
    pub polygons: Vec<Vec<i32>>,
}

impl Default for NavRegion {
    fn default() -> Self {
        Self {
            map: 0,
            enabled: true,
            use_edge_connections: true,
            use_async_iterations: false,
            enter_cost: 0.0,
            travel_cost: 1.0,
            navigation_layers: 1,
            owner_id: 0,
            iteration_id: 1,
            transform: Transform3D::default(),
            vertices: Vec::new(),
            polygons: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct NavAgent {
    pub map: u64,
    pub paused: bool,
    pub avoidance_enabled: bool,
    pub avoidance_layers: i64,
    pub avoidance_mask: i64,
    pub avoidance_priority: f32,
    pub height: f32,
    pub radius: f32,
    pub max_neighbors: i64,
    pub max_speed: f32,
    pub neighbor_distance: f32,
    pub time_horizon_agents: f32,
    pub time_horizon_obstacles: f32,
    pub use_3d_avoidance: bool,
    pub velocity_forced: Vector3,
    pub position: Vector3,
    pub velocity: Vector3,
    pub map_changed: bool,
}

impl Default for NavAgent {
    fn default() -> Self {
        Self {
            map: 0,
            paused: false,
            avoidance_enabled: false,
            avoidance_layers: 1,
            avoidance_mask: 1,
            avoidance_priority: 1.0,
            height: 1.0,
            radius: 0.5,
            max_neighbors: 10,
            max_speed: 10.0,
            neighbor_distance: 50.0,
            time_horizon_agents: 1.0,
            time_horizon_obstacles: 0.0,
            use_3d_avoidance: false,
            velocity_forced: Vector3::ZERO,
            position: Vector3::ZERO,
            velocity: Vector3::ZERO,
            map_changed: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct NavLink {
    pub map: u64,
    pub enabled: bool,
    pub bidirectional: bool,
    pub start_position: Vector3,
    pub end_position: Vector3,
    pub enter_cost: f32,
    pub travel_cost: f32,
    pub navigation_layers: i64,
    pub owner_id: u64,
    pub iteration_id: i64,
}

#[derive(Clone, Debug)]
pub struct NavObstacle {
    pub map: u64,
    pub paused: bool,
    pub avoidance_enabled: bool,
    pub avoidance_layers: i64,
    pub height: f32,
    pub radius: f32,
    pub use_3d_avoidance: bool,
    pub position: Vector3,
    pub velocity: Vector3,
    pub vertices: Vec<Vector3>,
}

impl Default for NavObstacle {
    fn default() -> Self {
        Self {
            map: 0,
            paused: false,
            avoidance_enabled: true,
            avoidance_layers: 1,
            height: 1.0,
            radius: 1.0,
            use_3d_avoidance: false,
            position: Vector3::ZERO,
            velocity: Vector3::ZERO,
            vertices: Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
pub struct NavigationServer3DState {
    pub maps: BTreeMap<u64, NavMap>,
    pub regions: BTreeMap<u64, NavRegion>,
    pub agents: BTreeMap<u64, NavAgent>,
    pub links: BTreeMap<u64, NavLink>,
    pub obstacles: BTreeMap<u64, NavObstacle>,
    pub debug_enabled: bool,
    pub baking: bool,
    #[allow(dead_code)]
    singleton: Option<u64>,
}

pub fn navigation_server_state() -> &'static Mutex<NavigationServer3DState> {
    static STATE: OnceLock<Mutex<NavigationServer3DState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(NavigationServer3DState::default()))
}

fn with_state<T>(action: impl FnOnce(&mut NavigationServer3DState) -> T) -> T {
    let mut state = navigation_server_state()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    action(&mut state)
}

fn allocator() -> &'static RidAllocator<()> {
    static ALLOC: OnceLock<RidAllocator<()>> = OnceLock::new();
    ALLOC.get_or_init(RidAllocator::new)
}

fn rid_arg(args: &[Variant]) -> Rid {
    match args.first() {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    }
}

fn rid_at(args: &[Variant], index: usize) -> Rid {
    match args.get(index) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    }
}

fn vector_arg(args: &[Variant], index: usize) -> Vector3 {
    match args.get(index) {
        Some(Variant::Vector3(vector)) => *vector,
        _ => Vector3::ZERO,
    }
}

fn float_arg(args: &[Variant], index: usize) -> f32 {
    args.get(index).map(|value| value.as_float() as f32).unwrap_or(0.0)
}

fn int_arg(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|value| value.as_int()).unwrap_or(0)
}

fn bool_arg(args: &[Variant], index: usize) -> bool {
    args.get(index).map(|value| value.as_bool()).unwrap_or(false)
}

fn with_map<R>(rid: Rid, action: impl FnOnce(&mut NavMap) -> R) -> Option<R> {
    with_state(|state| state.maps.get_mut(&rid.get_id()).map(action))
}

fn with_region<R>(rid: Rid, action: impl FnOnce(&mut NavRegion) -> R) -> Option<R> {
    with_state(|state| state.regions.get_mut(&rid.get_id()).map(action))
}

fn with_agent<R>(rid: Rid, action: impl FnOnce(&mut NavAgent) -> R) -> Option<R> {
    with_state(|state| state.agents.get_mut(&rid.get_id()).map(action))
}

fn with_link<R>(rid: Rid, action: impl FnOnce(&mut NavLink) -> R) -> Option<R> {
    with_state(|state| state.links.get_mut(&rid.get_id()).map(action))
}

fn with_obstacle<R>(rid: Rid, action: impl FnOnce(&mut NavObstacle) -> R) -> Option<R> {
    with_state(|state| state.obstacles.get_mut(&rid.get_id()).map(action))
}

fn rid_list(ids: &[u64]) -> Variant {
    let array = bodot_core::variant::Array::new();
    for id in ids {
        array.push_back(Variant::Rid(Rid::from(*id)));
    }
    Variant::Array(array)
}

#[derive(Clone, Debug)]
struct NavPoly {
    points: Vec<Vector3>,
    centroid: Vector3,
    travel_cost: f32,
    enter_cost: f32,
}

fn quantize(point: Vector3) -> (i64, i64, i64) {
    (
        (point.x * 1000.0).round() as i64,
        (point.y * 1000.0).round() as i64,
        (point.z * 1000.0).round() as i64,
    )
}

fn collect_polygons(state: &NavigationServer3DState, map: u64, layers: i64) -> Vec<NavPoly> {
    let mut polygons = Vec::new();
    let Some(map_data) = state.maps.get(&map) else {
        return polygons;
    };
    for region_id in &map_data.regions {
        let Some(region) = state.regions.get(region_id) else {
            continue;
        };
        if !region.enabled || (region.navigation_layers & layers) == 0 {
            continue;
        }
        for indices in &region.polygons {
            let mut points = Vec::with_capacity(indices.len());
            for index in indices {
                let Ok(index) = usize::try_from(*index) else {
                    continue;
                };
                if let Some(vertex) = region.vertices.get(index) {
                    points.push(region.transform.basis.xform(*vertex) + region.transform.origin);
                }
            }
            if points.len() < 3 {
                continue;
            }
            let mut sum = Vector3::ZERO;
            for point in &points {
                sum += *point;
            }
            polygons.push(NavPoly {
                centroid: sum / points.len() as f32,
                points,
                travel_cost: region.travel_cost,
                enter_cost: region.enter_cost,
            });
        }
    }
    polygons
}

fn build_adjacency(polygons: &[NavPoly]) -> Vec<Vec<(usize, f32)>> {
    let mut owners: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (index, polygon) in polygons.iter().enumerate() {
        for point in &polygon.points {
            owners.entry(quantize(*point)).or_default().push(index);
        }
    }
    let mut shared: HashMap<(usize, usize), usize> = HashMap::new();
    for list in owners.values() {
        for (position, first) in list.iter().enumerate() {
            for second in &list[position + 1..] {
                if first != second {
                    *shared.entry((*first.min(second), *first.max(second))).or_insert(0) += 1;
                }
            }
        }
    }
    let mut adjacency = vec![Vec::new(); polygons.len()];
    for ((a, b), count) in shared {
        if count < 2 {
            continue;
        }
        let cost = polygons[a].centroid.distance_to(polygons[b].centroid);
        adjacency[a].push((b, cost * polygons[b].travel_cost + polygons[b].enter_cost));
        adjacency[b].push((a, cost * polygons[a].travel_cost + polygons[a].enter_cost));
    }
    adjacency
}

fn closest_point_on_triangle(a: Vector3, b: Vector3, c: Vector3, point: Vector3) -> Vector3 {
    let ab = b - a;
    let ac = c - a;
    let ap = point - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = point - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = point - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

fn closest_point_on_polygon(points: &[Vector3], point: Vector3) -> Vector3 {
    let mut best = points[0];
    let mut best_distance = f32::INFINITY;
    for index in 1..points.len().saturating_sub(1) {
        let candidate = closest_point_on_triangle(points[0], points[index], points[index + 1], point);
        let distance = candidate.distance_to(point);
        if distance < best_distance {
            best = candidate;
            best_distance = distance;
        }
    }
    best
}

fn nearest_polygon(polygons: &[NavPoly], point: Vector3) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for (index, polygon) in polygons.iter().enumerate() {
        let distance = closest_point_on_polygon(&polygon.points, point).distance_to(point);
        if best.map(|(best, _)| distance < best).unwrap_or(true) {
            best = Some((distance, index));
        }
    }
    best.map(|(_, index)| index)
}

#[derive(PartialEq)]
struct QueueEntry {
    estimate: f32,
    index: usize,
}

impl Eq for QueueEntry {}

impl Ord for QueueEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        self.estimate
            .partial_cmp(&other.estimate)
            .unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for QueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn find_path(polygons: &[NavPoly], from: Vector3, to: Vector3) -> Vec<Vector3> {
    let (Some(start), Some(goal)) = (nearest_polygon(polygons, from), nearest_polygon(polygons, to))
    else {
        return vec![from, to];
    };
    let adjacency = build_adjacency(polygons);
    let mut cost = vec![f32::INFINITY; polygons.len()];
    let mut previous: Vec<Option<usize>> = vec![None; polygons.len()];
    let mut visited = vec![false; polygons.len()];
    let mut queue = BinaryHeap::new();
    cost[start] = 0.0;
    queue.push(Reverse(QueueEntry {
        estimate: polygons[start].centroid.distance_to(polygons[goal].centroid),
        index: start,
    }));
    while let Some(Reverse(entry)) = queue.pop() {
        if visited[entry.index] {
            continue;
        }
        visited[entry.index] = true;
        if entry.index == goal {
            break;
        }
        for (neighbor, edge) in &adjacency[entry.index] {
            let candidate = cost[entry.index] + edge;
            if candidate < cost[*neighbor] {
                cost[*neighbor] = candidate;
                previous[*neighbor] = Some(entry.index);
                queue.push(Reverse(QueueEntry {
                    estimate: candidate
                        + polygons[*neighbor].centroid.distance_to(polygons[goal].centroid),
                    index: *neighbor,
                }));
            }
        }
    }
    if !visited[goal] {
        return vec![from, to];
    }
    let mut chain = Vec::new();
    let mut current = goal;
    loop {
        chain.push(current);
        match previous[current] {
            Some(parent) => current = parent,
            None => break,
        }
    }
    chain.reverse();
    let mut path = vec![from];
    for index in chain {
        let centroid = polygons[index].centroid;
        if path
            .last()
            .map(|last: &Vector3| last.distance_to(centroid) > 0.001)
            .unwrap_or(true)
        {
            path.push(centroid);
        }
    }
    if path.last().map(|last| last.distance_to(to) > 0.001).unwrap_or(true) {
        path.push(to);
    }
    path
}

fn simplify_path(points: &[Vector3], epsilon: f32) -> Vec<Vector3> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let first = points[0];
    let last = points[points.len() - 1];
    let direction = last - first;
    let length = direction.length();
    let mut max_distance = 0.0;
    let mut max_index = 0;
    for (index, point) in points.iter().enumerate().take(points.len() - 1).skip(1) {
        let distance = if length <= f32::EPSILON {
            point.distance_to(first)
        } else {
            let t = ((*point - first).dot(direction) / (length * length)).clamp(0.0, 1.0);
            (*point - (first + direction * t)).length()
        };
        if distance > max_distance {
            max_distance = distance;
            max_index = index;
        }
    }
    if max_distance <= epsilon {
        return vec![first, last];
    }
    let mut left = simplify_path(&points[..=max_index], epsilon);
    let right = simplify_path(&points[max_index..], epsilon);
    left.pop();
    left.extend(right);
    left
}

fn vector_array(points: &[Vector3]) -> Variant {
    let mut array = PackedVector3Array::new();
    for point in points {
        array.push_back(*point);
    }
    Variant::PackedVector3Array(array)
}

fn path_of(args: &[Variant]) -> Vec<Vector3> {
    match args.first() {
        Some(Variant::PackedVector3Array(array)) => array.as_slice().to_vec(),
        _ => Vec::new(),
    }
}

fn map_path(map: Rid, from: Vector3, to: Vector3, optimize: bool, layers: i64) -> Vec<Vector3> {
    let polygons = with_state(|state| collect_polygons(state, map.get_id(), layers));
    if polygons.is_empty() {
        return vec![from, to];
    }
    let path = find_path(&polygons, from, to);
    if optimize {
        simplify_path(&path, 0.0)
    } else {
        path
    }
}

fn create_with(insert: impl FnOnce(&mut NavigationServer3DState, u64)) -> Rid {
    let rid = allocator().allocate(());
    with_state(|state| insert(state, rid.get_id()));
    rid
}

fn m_create_map(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(create_with(|state, id| {
        state.maps.insert(id, NavMap::default());
    })))
}

fn m_create_region(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(create_with(|state, id| {
        state.regions.insert(id, NavRegion::default());
    })))
}

fn m_create_agent(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(create_with(|state, id| {
        state.agents.insert(id, NavAgent::default());
    })))
}

fn m_create_link(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(create_with(|state, id| {
        state.links.insert(id, NavLink::default());
    })))
}

fn m_create_obstacle(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(create_with(|state, id| {
        state.obstacles.insert(id, NavObstacle::default());
    })))
}

fn m_free_rid(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let key = rid_arg(args).get_id();
    with_state(|state| {
        if state.maps.remove(&key).is_some() {
            state.regions.retain(|_, region| region.map != key);
            state.links.retain(|_, link| link.map != key);
            state.agents.retain(|_, agent| agent.map != key);
            state.obstacles.retain(|_, obstacle| obstacle.map != key);
        }
        if state.regions.remove(&key).is_some() {
            for map in state.maps.values_mut() {
                map.regions.retain(|id| *id != key);
            }
        }
        if state.agents.remove(&key).is_some() {
            for map in state.maps.values_mut() {
                map.agents.retain(|id| *id != key);
            }
        }
        if state.links.remove(&key).is_some() {
            for map in state.maps.values_mut() {
                map.links.retain(|id| *id != key);
            }
        }
        if state.obstacles.remove(&key).is_some() {
            for map in state.maps.values_mut() {
                map.obstacles.retain(|id| *id != key);
            }
        }
    });
    Ok(Variant::Nil)
}

fn m_get_maps(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(with_state(|state| {
        rid_list(&state.maps.keys().copied().collect::<Vec<_>>())
    }))
}

fn m_set_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    with_state(|state| {
        for map in state.maps.values_mut() {
            map.active = bool_arg(args, 0);
        }
    });
    Ok(Variant::Nil)
}

fn m_get_debug_enabled(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(with_state(|state| state.debug_enabled)))
}

fn m_set_debug_enabled(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    with_state(|state| state.debug_enabled = bool_arg(args, 0));
    Ok(Variant::Nil)
}

fn m_get_process_info(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let info = bodot_core::variant::Dictionary::new();
    info.insert(
        Variant::String(bodot_core::string::GString::from_utf8("map_count")),
        Variant::Int(with_state(|state| state.maps.len() as i64)),
    );
    info.insert(
        Variant::String(bodot_core::string::GString::from_utf8("region_count")),
        Variant::Int(with_state(|state| state.regions.len() as i64)),
    );
    info.insert(
        Variant::String(bodot_core::string::GString::from_utf8("agent_count")),
        Variant::Int(with_state(|state| state.agents.len() as i64)),
    );
    Ok(Variant::Dictionary(info))
}

fn m_is_baking(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(with_state(|state| state.baking)))
}

fn m_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_map_get_path(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(vector_array(&map_path(
        rid_arg(args),
        vector_arg(args, 1),
        vector_arg(args, 2),
        args.get(3).map(|value| value.as_bool()).unwrap_or(true),
        args.get(4).map(|value| value.as_int()).unwrap_or(1),
    )))
}

fn m_map_get_closest_point(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = vector_arg(args, 1);
    let polygons = with_state(|state| collect_polygons(state, rid_arg(args).get_id(), i64::MAX));
    match nearest_polygon(&polygons, point) {
        Some(index) => Ok(Variant::Vector3(closest_point_on_polygon(
            &polygons[index].points,
            point,
        ))),
        None => Ok(Variant::Vector3(point)),
    }
}

fn m_map_get_closest_point_normal(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = vector_arg(args, 1);
    let polygons = with_state(|state| collect_polygons(state, rid_arg(args).get_id(), i64::MAX));
    match nearest_polygon(&polygons, point) {
        Some(index) => {
            let points = &polygons[index].points;
            let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalized();
            Ok(Variant::Vector3(normal))
        }
        None => Ok(Variant::Vector3(Vector3::new(0.0, 1.0, 0.0))),
    }
}

fn m_map_get_closest_point_owner(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = vector_arg(args, 1);
    let owner = with_state(|state| {
        let map = rid_arg(args).get_id();
        let Some(map_data) = state.maps.get(&map) else {
            return 0;
        };
        let mut best: Option<(f32, u64)> = None;
        for region_id in &map_data.regions {
            let Some(region) = state.regions.get(region_id) else {
                continue;
            };
            if !region.enabled {
                continue;
            }
            for indices in &region.polygons {
                let points: Vec<Vector3> = indices
                    .iter()
                    .filter_map(|index| usize::try_from(*index).ok())
                    .filter_map(|index| region.vertices.get(index))
                    .map(|vertex| region.transform.basis.xform(*vertex) + region.transform.origin)
                    .collect();
                if points.len() < 3 {
                    continue;
                }
                let distance = closest_point_on_polygon(&points, point).distance_to(point);
                if best.map(|(best, _)| distance < best).unwrap_or(true) {
                    best = Some((distance, region.owner_id));
                }
            }
        }
        best.map(|(_, owner)| owner).unwrap_or(0)
    });
    Ok(Variant::Int(owner as i64))
}

fn m_map_get_closest_point_to_segment(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let map = rid_arg(args);
    let from = vector_arg(args, 1);
    let to = vector_arg(args, 2);
    let polygons = with_state(|state| collect_polygons(state, map.get_id(), i64::MAX));
    let mut best = from;
    let mut best_distance = f32::INFINITY;
    for step in 0..=16 {
        let sample = from + (to - from) * (step as f32 / 16.0);
        if let Some(index) = nearest_polygon(&polygons, sample) {
            let candidate = closest_point_on_polygon(&polygons[index].points, sample);
            let distance = candidate.distance_to(sample);
            if distance < best_distance {
                best = candidate;
                best_distance = distance;
            }
        }
    }
    Ok(Variant::Vector3(best))
}

fn m_map_get_random_point(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let polygons = with_state(|state| collect_polygons(state, rid_arg(args).get_id(), i64::MAX));
    Ok(Variant::Vector3(
        polygons
            .first()
            .map(|polygon| polygon.centroid)
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_map_force_update(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    with_map(rid_arg(args), |map| map.iteration_id += 1);
    Ok(Variant::Nil)
}

fn m_region_set_navigation_mesh(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = rid_arg(args);
    let mesh_id = match args.get(1) {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    let mut vertices = Vec::new();
    let mut polygons = Vec::new();
    if mesh_id != 0 {
        if let Some(handle) = ObjectDb::get(ObjectId::from_raw(mesh_id)) {
            let object = handle.lock().unwrap_or_else(|error| error.into_inner());
            if let Some(state) = object.state::<crate::navigation::NavigationMeshState>() {
                if let Some(Variant::PackedVector3Array(array)) = state.values.get("vertices") {
                    vertices = array.as_slice().to_vec();
                }
                if let Some(Variant::Array(array)) = state.values.get("polygons") {
                    for index in 0..array.size() {
                        if let Some(Variant::PackedInt32Array(indices)) = array.get(index) {
                            polygons.push(indices.as_slice().to_vec());
                        }
                    }
                }
            }
        }
    }
    with_region(rid, |region| {
        region.vertices = vertices;
        region.polygons = polygons;
        region.iteration_id += 1;
    });
    Ok(Variant::Nil)
}

fn region_world_vertices(region: &NavRegion) -> Vec<Vector3> {
    region
        .vertices
        .iter()
        .map(|vertex| region.transform.basis.xform(*vertex) + region.transform.origin)
        .collect()
}

fn m_region_get_bounds(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bounds = with_region(rid_arg(args), |region| {
        let mut min = Vector3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut max = Vector3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for point in region_world_vertices(region) {
            min = Vector3::new(min.x.min(point.x), min.y.min(point.y), min.z.min(point.z));
            max = Vector3::new(max.x.max(point.x), max.y.max(point.y), max.z.max(point.z));
        }
        if min.x.is_finite() {
            Aabb::new(min, max - min)
        } else {
            Aabb::new(Vector3::ZERO, Vector3::ZERO)
        }
    })
    .unwrap_or(Aabb::new(Vector3::ZERO, Vector3::ZERO));
    Ok(Variant::Aabb(bounds))
}

fn m_region_owns_point(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = vector_arg(args, 1);
    let owns = with_region(rid_arg(args), |region| {
        let vertices = region_world_vertices(region);
        vertices.iter().any(|vertex| vertex.distance_to(point) < region.travel_cost.max(0.001) * 1000.0)
    })
    .unwrap_or(false);
    Ok(Variant::Bool(owns))
}

fn m_region_get_closest_point(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = vector_arg(args, 1);
    let closest = with_region(rid_arg(args), |region| {
        let mut best = point;
        let mut best_distance = f32::INFINITY;
        for indices in &region.polygons {
            let points: Vec<Vector3> = indices
                .iter()
                .filter_map(|index| usize::try_from(*index).ok())
                .filter_map(|index| region.vertices.get(index))
                .map(|vertex| region.transform.basis.xform(*vertex) + region.transform.origin)
                .collect();
            if points.len() < 3 {
                continue;
            }
            let candidate = closest_point_on_polygon(&points, point);
            let distance = candidate.distance_to(point);
            if distance < best_distance {
                best = candidate;
                best_distance = distance;
            }
        }
        best
    })
    .unwrap_or(point);
    Ok(Variant::Vector3(closest))
}

fn m_region_get_closest_point_normal(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Vector3(Vector3::new(0.0, 1.0, 0.0)))
}

fn m_region_get_closest_point_to_segment(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = rid_arg(args);
    let from = vector_arg(args, 1);
    let to = vector_arg(args, 2);
    let mut best = from;
    let mut best_distance = f32::INFINITY;
    for step in 0..=16 {
        let sample = from + (to - from) * (step as f32 / 16.0);
        let candidate = m_region_get_closest_point(_object, &[Variant::Rid(rid), Variant::Vector3(sample)])?;
        if let Variant::Vector3(candidate) = candidate {
            let distance = candidate.distance_to(sample);
            if distance < best_distance {
                best = candidate;
                best_distance = distance;
            }
        }
    }
    Ok(Variant::Vector3(best))
}

fn m_region_get_random_point(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = with_region(rid_arg(args), |region| {
        region_world_vertices(region)
            .first()
            .copied()
            .unwrap_or(Vector3::ZERO)
    })
    .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(point))
}

fn m_region_get_connections_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let map = with_region(rid_arg(args), |region| region.map).unwrap_or(0);
    let count = with_state(|state| {
        state
            .maps
            .get(&map)
            .map(|map_data| map_data.regions.len().saturating_sub(1) as i64)
            .unwrap_or(0)
    });
    Ok(Variant::Int(count))
}

fn m_region_pathway(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let point = with_region(rid_arg(args), |region| {
        region_world_vertices(region)
            .first()
            .copied()
            .unwrap_or(Vector3::ZERO)
    })
    .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(point))
}

fn m_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let transform = match args.get(1) {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => Transform3D::default(),
    };
    with_region(rid_arg(args), |region| {
        region.transform = transform;
        region.iteration_id += 1;
    });
    Ok(Variant::Nil)
}

fn m_get_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(with_region(rid_arg(args), |region| Variant::Transform3D(region.transform))
        .unwrap_or(Variant::Transform3D(Transform3D::default())))
}

fn assign_map(kind: &str, key: u64, map: u64) {
    with_state(|state| {
        match kind {
            "region" => {
                for map_data in state.maps.values_mut() {
                    map_data.regions.retain(|id| *id != key);
                }
                if let Some(region) = state.regions.get_mut(&key) {
                    region.map = map;
                    region.iteration_id += 1;
                }
                if let Some(map_data) = state.maps.get_mut(&map) {
                    map_data.regions.push(key);
                    map_data.iteration_id += 1;
                }
            }
            "agent" => {
                for map_data in state.maps.values_mut() {
                    map_data.agents.retain(|id| *id != key);
                }
                if let Some(agent) = state.agents.get_mut(&key) {
                    agent.map = map;
                    agent.map_changed = true;
                }
                if let Some(map_data) = state.maps.get_mut(&map) {
                    map_data.agents.push(key);
                }
            }
            "link" => {
                for map_data in state.maps.values_mut() {
                    map_data.links.retain(|id| *id != key);
                }
                if let Some(link) = state.links.get_mut(&key) {
                    link.map = map;
                }
                if let Some(map_data) = state.maps.get_mut(&map) {
                    map_data.links.push(key);
                }
            }
            _ => {
                for map_data in state.maps.values_mut() {
                    map_data.obstacles.retain(|id| *id != key);
                }
                if let Some(obstacle) = state.obstacles.get_mut(&key) {
                    obstacle.map = map;
                }
                if let Some(map_data) = state.maps.get_mut(&map) {
                    map_data.obstacles.push(key);
                }
            }
        }
    });
}


fn m_agent_is_map_changed(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let changed = with_agent(rid_arg(args), |agent| std::mem::take(&mut agent.map_changed))
        .unwrap_or(false);
    Ok(Variant::Bool(changed))
}

fn m_agent_set_avoidance_callback(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_agent_has_avoidance_callback(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_simplify_path(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let epsilon = args.get(1).map(|value| value.as_float() as f32).unwrap_or(0.25);
    Ok(vector_array(&simplify_path(&path_of(args), epsilon)))
}

fn m_query_path(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let parameters_id = match args.first() {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    let result_id = match args.get(1) {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    };
    if parameters_id == 0 || result_id == 0 {
        return Ok(Variant::Nil);
    }
    let (map, from, to, layers, simplify, epsilon) =
        ObjectDb::get(ObjectId::from_raw(parameters_id))
            .map(|handle| {
                let object = handle.lock().unwrap_or_else(|error| error.into_inner());
                let map = match object.get("map") {
                    Variant::Rid(rid) => rid,
                    _ => Rid::none(),
                };
                let from = match object.get("start_position") {
                    Variant::Vector3(vector) => vector,
                    _ => Vector3::ZERO,
                };
                let to = match object.get("target_position") {
                    Variant::Vector3(vector) => vector,
                    _ => Vector3::ZERO,
                };
                (
                    map,
                    from,
                    to,
                    object.get("navigation_layers").as_int(),
                    object.get("simplify_path").as_bool(),
                    object.get("simplify_epsilon").as_float() as f32,
                )
            })
            .unwrap_or((Rid::none(), Vector3::ZERO, Vector3::ZERO, 1, false, 0.25));
    let mut path = map_path(map, from, to, false, layers);
    if simplify {
        path = simplify_path(&path, epsilon);
    }
    let length: f32 = path.windows(2).map(|pair| pair[0].distance_to(pair[1])).sum();
    if let Some(handle) = ObjectDb::get(ObjectId::from_raw(result_id)) {
        let mut object = handle.lock().unwrap_or_else(|error| error.into_inner());
        object.set("path", vector_array(&path));
        object.set("path_length", Variant::Float(length as f64));
    }
    Ok(Variant::Nil)
}

fn m_source_geometry_parser_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(allocator().allocate(())))
}

fn m_region_set_map(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    assign_map("region", rid_arg(args).get_id(), rid_at(args, 1).get_id());
    Ok(Variant::Nil)
}

fn m_agent_set_map(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    assign_map("agent", rid_arg(args).get_id(), rid_at(args, 1).get_id());
    Ok(Variant::Nil)
}

fn m_link_set_map(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    assign_map("link", rid_arg(args).get_id(), rid_at(args, 1).get_id());
    Ok(Variant::Nil)
}

fn m_obstacle_set_map(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    assign_map("obstacle", rid_arg(args).get_id(), rid_at(args, 1).get_id());
    Ok(Variant::Nil)
}

fn packed_vectors(points: &[Vector3]) -> PackedVector3Array {
    let mut array = PackedVector3Array::new();
    for point in points {
        array.push_back(*point);
    }
    array
}

fn unpack_vectors(args: &[Variant], index: usize) -> Vec<Vector3> {
    match args.get(index) {
        Some(Variant::PackedVector3Array(array)) => array.as_slice().to_vec(),
        _ => Vec::new(),
    }
}

fn map_get(args: &[Variant], get: impl Fn(&NavMap) -> Variant) -> Result<Variant, String> {
    Ok(with_map(rid_arg(args), |x| get(x)).unwrap_or(Variant::Nil))
}

fn map_set(args: &[Variant], set: impl FnOnce(&mut NavMap, &[Variant])) -> Result<Variant, String> {
    with_map(rid_arg(args), |map| set(map, args));
    Ok(Variant::Nil)
}

fn region_get(args: &[Variant], get: impl Fn(&NavRegion) -> Variant) -> Result<Variant, String> {
    Ok(with_region(rid_arg(args), |x| get(x)).unwrap_or(Variant::Nil))
}

fn region_set(args: &[Variant], set: impl FnOnce(&mut NavRegion, &[Variant])) -> Result<Variant, String> {
    with_region(rid_arg(args), |region| set(region, args));
    Ok(Variant::Nil)
}

fn agent_get(args: &[Variant], get: impl Fn(&NavAgent) -> Variant) -> Result<Variant, String> {
    Ok(with_agent(rid_arg(args), |x| get(x)).unwrap_or(Variant::Nil))
}

fn agent_set(args: &[Variant], set: impl FnOnce(&mut NavAgent, &[Variant])) -> Result<Variant, String> {
    with_agent(rid_arg(args), |agent| set(agent, args));
    Ok(Variant::Nil)
}

fn link_get(args: &[Variant], get: impl Fn(&NavLink) -> Variant) -> Result<Variant, String> {
    Ok(with_link(rid_arg(args), |x| get(x)).unwrap_or(Variant::Nil))
}

fn link_set(args: &[Variant], set: impl FnOnce(&mut NavLink, &[Variant])) -> Result<Variant, String> {
    with_link(rid_arg(args), |link| set(link, args));
    Ok(Variant::Nil)
}

fn obstacle_get(args: &[Variant], get: impl Fn(&NavObstacle) -> Variant) -> Result<Variant, String> {
    Ok(with_obstacle(rid_arg(args), |x| get(x)).unwrap_or(Variant::Nil))
}

fn obstacle_set(args: &[Variant], set: impl FnOnce(&mut NavObstacle, &[Variant])) -> Result<Variant, String> {
    with_obstacle(rid_arg(args), |obstacle| set(obstacle, args));
    Ok(Variant::Nil)
}

crate::prop_class! {
    NavigationPathQueryParameters3DState,
    "excluded_regions", Array, Variant::Array(bodot_core::variant::Array::new());
    "included_regions", Array, Variant::Array(bodot_core::variant::Array::new());
    "map", Rid, Variant::Rid(Rid::none());
    "metadata_flags", Int, Variant::Int(7);
    "navigation_layers", Int, Variant::Int(1);
    "path_postprocessing", Int, Variant::Int(0);
    "path_return_max_length", Float, Variant::Float(0.0);
    "path_return_max_radius", Float, Variant::Float(0.0);
    "path_search_max_distance", Float, Variant::Float(0.0);
    "path_search_max_polygons", Int, Variant::Int(4096);
    "pathfinding_algorithm", Int, Variant::Int(0);
    "simplify_epsilon", Float, Variant::Float(0.25);
    "simplify_path", Bool, Variant::Bool(false);
    "start_position", Vector3, Variant::Vector3(Vector3::ZERO);
    "target_position", Vector3, Variant::Vector3(Vector3::ZERO);
}

crate::prop_class! {
    NavigationPathQueryResult3DState,
    "path", PackedVector3Array, Variant::PackedVector3Array(PackedVector3Array::new());
    "path_length", Float, Variant::Float(0.0);
    "path_owner_ids", PackedInt64Array, Variant::PackedInt64Array(PackedInt64Array::new());
    "path_rids", Array, Variant::Array(bodot_core::variant::Array::new());
    "path_types", PackedInt32Array, Variant::PackedInt32Array(PackedInt32Array::new());
}

fn m_result_reset(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = object.state_mut::<NavigationPathQueryResult3DState>() {
        for (key, value) in NavigationPathQueryResult3DState::default().values {
            state.values.insert(key, value);
        }
    }
    Ok(Variant::Nil)
}

fn m_map_get_regions(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(with_map(rid_arg(args), |map| rid_list(&map.regions)).unwrap_or_else(|| rid_list(&[])))
}

fn m_map_get_agents(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(with_map(rid_arg(args), |map| rid_list(&map.agents)).unwrap_or_else(|| rid_list(&[])))
}

fn m_map_get_links(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(with_map(rid_arg(args), |map| rid_list(&map.links)).unwrap_or_else(|| rid_list(&[])))
}

fn m_map_get_obstacles(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(with_map(rid_arg(args), |map| rid_list(&map.obstacles)).unwrap_or_else(|| rid_list(&[])))
}

/// Registers `NavigationServer3D` and the path query classes.
pub fn init_navigation_server_classes() {
    init_navigation_classes();
    if class_db().class_exists("NavigationServer3D") {
        return;
    }
    let mut builder = ClassInfo::new("NavigationServer3D", Some("Object")).constructor(|| Box::new(()));
    builder = builder.method(method("agent_create", &[], VariantType::Rid, m_create_agent));
    builder = builder.method(method("agent_get_avoidance_enabled", &[("agent", VariantType::Rid)], VariantType::Bool, |_, args| agent_get(args, |x| Variant::Bool(x.avoidance_enabled))));
    builder = builder.method(method("agent_get_avoidance_layers", &[("agent", VariantType::Rid)], VariantType::Int, |_, args| agent_get(args, |x| Variant::Int(x.avoidance_layers))));
    builder = builder.method(method("agent_get_avoidance_mask", &[("agent", VariantType::Rid)], VariantType::Int, |_, args| agent_get(args, |x| Variant::Int(x.avoidance_mask))));
    builder = builder.method(method("agent_get_avoidance_priority", &[("agent", VariantType::Rid)], VariantType::Float, |_, args| agent_get(args, |x| Variant::Float(x.avoidance_priority as f64))));
    builder = builder.method(method("agent_get_height", &[("agent", VariantType::Rid)], VariantType::Float, |_, args| agent_get(args, |x| Variant::Float(x.height as f64))));
    builder = builder.method(method("agent_get_map", &[("agent", VariantType::Rid)], VariantType::Rid, |_, args| agent_get(args, |x| Variant::Rid(Rid::from(x.map)))));
    builder = builder.method(method("agent_get_max_neighbors", &[("agent", VariantType::Rid)], VariantType::Int, |_, args| agent_get(args, |x| Variant::Int(x.max_neighbors))));
    builder = builder.method(method("agent_get_max_speed", &[("agent", VariantType::Rid)], VariantType::Float, |_, args| agent_get(args, |x| Variant::Float(x.max_speed as f64))));
    builder = builder.method(method("agent_get_neighbor_distance", &[("agent", VariantType::Rid)], VariantType::Float, |_, args| agent_get(args, |x| Variant::Float(x.neighbor_distance as f64))));
    builder = builder.method(method("agent_get_paused", &[("agent", VariantType::Rid)], VariantType::Bool, |_, args| agent_get(args, |x| Variant::Bool(x.paused))));
    builder = builder.method(method("agent_get_position", &[("agent", VariantType::Rid)], VariantType::Vector3, |_, args| agent_get(args, |x| Variant::Vector3(x.position))));
    builder = builder.method(method("agent_get_radius", &[("agent", VariantType::Rid)], VariantType::Float, |_, args| agent_get(args, |x| Variant::Float(x.radius as f64))));
    builder = builder.method(method("agent_get_time_horizon_agents", &[("agent", VariantType::Rid)], VariantType::Float, |_, args| agent_get(args, |x| Variant::Float(x.time_horizon_agents as f64))));
    builder = builder.method(method("agent_get_time_horizon_obstacles", &[("agent", VariantType::Rid)], VariantType::Float, |_, args| agent_get(args, |x| Variant::Float(x.time_horizon_obstacles as f64))));
    builder = builder.method(method("agent_get_use_3d_avoidance", &[("agent", VariantType::Rid)], VariantType::Bool, |_, args| agent_get(args, |x| Variant::Bool(x.use_3d_avoidance))));
    builder = builder.method(method("agent_get_velocity", &[("agent", VariantType::Rid)], VariantType::Vector3, |_, args| agent_get(args, |x| Variant::Vector3(x.velocity))));
    builder = builder.method(method("agent_has_avoidance_callback", &[("agent", VariantType::Rid)], VariantType::Bool, m_agent_has_avoidance_callback));
    builder = builder.method(method("agent_is_map_changed", &[("agent", VariantType::Rid)], VariantType::Bool, m_agent_is_map_changed));
    builder = builder.method(method("agent_set_avoidance_callback", &[("agent", VariantType::Rid), ("callback", VariantType::Callable)], VariantType::Nil, m_agent_set_avoidance_callback));
    builder = builder.method(method("agent_set_avoidance_enabled", &[("agent", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.avoidance_enabled = bool_arg(a, 1))));
    builder = builder.method(method("agent_set_avoidance_layers", &[("agent", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.avoidance_layers = int_arg(a, 1))));
    builder = builder.method(method("agent_set_avoidance_mask", &[("agent", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.avoidance_mask = int_arg(a, 1))));
    builder = builder.method(method("agent_set_avoidance_priority", &[("agent", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.avoidance_priority = float_arg(a, 1))));
    builder = builder.method(method("agent_set_height", &[("agent", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.height = float_arg(a, 1))));
    builder = builder.method(method("agent_set_map", &[("agent", VariantType::Rid), ("map", VariantType::Rid)], VariantType::Nil, m_agent_set_map));
    builder = builder.method(method("agent_set_max_neighbors", &[("agent", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.max_neighbors = int_arg(a, 1))));
    builder = builder.method(method("agent_set_max_speed", &[("agent", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.max_speed = float_arg(a, 1))));
    builder = builder.method(method("agent_set_neighbor_distance", &[("agent", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.neighbor_distance = float_arg(a, 1))));
    builder = builder.method(method("agent_set_paused", &[("agent", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.paused = bool_arg(a, 1))));
    builder = builder.method(method("agent_set_position", &[("agent", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.position = vector_arg(a, 1))));
    builder = builder.method(method("agent_set_radius", &[("agent", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.radius = float_arg(a, 1))));
    builder = builder.method(method("agent_set_time_horizon_agents", &[("agent", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.time_horizon_agents = float_arg(a, 1))));
    builder = builder.method(method("agent_set_time_horizon_obstacles", &[("agent", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.time_horizon_obstacles = float_arg(a, 1))));
    builder = builder.method(method("agent_set_use_3d_avoidance", &[("agent", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.use_3d_avoidance = bool_arg(a, 1))));
    builder = builder.method(method("agent_set_velocity", &[("agent", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.velocity = vector_arg(a, 1))));
    builder = builder.method(method("agent_set_velocity_forced", &[("agent", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| agent_set(args, |x, a| x.velocity_forced = vector_arg(a, 1))));
    builder = builder.method(method("bake_from_source_geometry_data", &[("navigation_mesh", VariantType::Object), ("source_geometry_data", VariantType::Object), ("callback", VariantType::Callable)], VariantType::Nil, m_nil));
    builder = builder.method(method("bake_from_source_geometry_data_async", &[("navigation_mesh", VariantType::Object), ("source_geometry_data", VariantType::Object), ("callback", VariantType::Callable)], VariantType::Nil, m_nil));
    builder = builder.method(method("free_rid", &[("rid", VariantType::Rid)], VariantType::Nil, m_free_rid));
    builder = builder.method(method("get_debug_enabled", &[], VariantType::Bool, m_get_debug_enabled));
    builder = builder.method(method("get_maps", &[], VariantType::Array, m_get_maps));
    builder = builder.method(method("get_process_info", &[], VariantType::Dictionary, m_get_process_info));
    builder = builder.method(method("is_baking_navigation_mesh", &[], VariantType::Bool, m_is_baking));
    builder = builder.method(method("link_create", &[], VariantType::Rid, m_create_link));
    builder = builder.method(method("link_get_enabled", &[("link", VariantType::Rid)], VariantType::Bool, |_, args| link_get(args, |x| Variant::Bool(x.enabled))));
    builder = builder.method(method("link_get_end_position", &[("link", VariantType::Rid)], VariantType::Vector3, |_, args| link_get(args, |x| Variant::Vector3(x.end_position))));
    builder = builder.method(method("link_get_enter_cost", &[("link", VariantType::Rid)], VariantType::Float, |_, args| link_get(args, |x| Variant::Float(x.enter_cost as f64))));
    builder = builder.method(method("link_get_iteration_id", &[("link", VariantType::Rid)], VariantType::Int, |_, args| link_get(args, |x| Variant::Int(x.iteration_id))));
    builder = builder.method(method("link_get_map", &[("link", VariantType::Rid)], VariantType::Rid, |_, args| link_get(args, |x| Variant::Rid(Rid::from(x.map)))));
    builder = builder.method(method("link_get_navigation_layers", &[("link", VariantType::Rid)], VariantType::Int, |_, args| link_get(args, |x| Variant::Int(x.navigation_layers))));
    builder = builder.method(method("link_get_owner_id", &[("link", VariantType::Rid)], VariantType::Int, |_, args| link_get(args, |x| Variant::Int(x.owner_id as i64))));
    builder = builder.method(method("link_get_start_position", &[("link", VariantType::Rid)], VariantType::Vector3, |_, args| link_get(args, |x| Variant::Vector3(x.start_position))));
    builder = builder.method(method("link_get_travel_cost", &[("link", VariantType::Rid)], VariantType::Float, |_, args| link_get(args, |x| Variant::Float(x.travel_cost as f64))));
    builder = builder.method(method("link_is_bidirectional", &[("link", VariantType::Rid)], VariantType::Bool, |_, args| link_get(args, |x| Variant::Bool(x.bidirectional))));
    builder = builder.method(method("link_set_bidirectional", &[("link", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| link_set(args, |x, a| x.bidirectional = bool_arg(a, 1))));
    builder = builder.method(method("link_set_enabled", &[("link", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| link_set(args, |x, a| x.enabled = bool_arg(a, 1))));
    builder = builder.method(method("link_set_end_position", &[("link", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| link_set(args, |x, a| x.end_position = vector_arg(a, 1))));
    builder = builder.method(method("link_set_enter_cost", &[("link", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| link_set(args, |x, a| x.enter_cost = float_arg(a, 1))));
    builder = builder.method(method("link_set_map", &[("link", VariantType::Rid), ("map", VariantType::Rid)], VariantType::Nil, m_link_set_map));
    builder = builder.method(method("link_set_navigation_layers", &[("link", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| link_set(args, |x, a| x.navigation_layers = int_arg(a, 1))));
    builder = builder.method(method("link_set_owner_id", &[("link", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| link_set(args, |x, a| x.owner_id = int_arg(a, 1) as u64)));
    builder = builder.method(method("link_set_start_position", &[("link", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| link_set(args, |x, a| x.start_position = vector_arg(a, 1))));
    builder = builder.method(method("link_set_travel_cost", &[("link", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| link_set(args, |x, a| x.travel_cost = float_arg(a, 1))));
    builder = builder.method(method("map_create", &[], VariantType::Rid, m_create_map));
    builder = builder.method(method("map_force_update", &[("map", VariantType::Rid)], VariantType::Nil, m_map_force_update));
    builder = builder.method(method("map_get_agents", &[("map", VariantType::Rid)], VariantType::Array, m_map_get_agents));
    builder = builder.method(method("map_get_cell_height", &[("map", VariantType::Rid)], VariantType::Float, |_, args| map_get(args, |x| Variant::Float(x.cell_height as f64))));
    builder = builder.method(method("map_get_cell_size", &[("map", VariantType::Rid)], VariantType::Float, |_, args| map_get(args, |x| Variant::Float(x.cell_size as f64))));
    builder = builder.method(method("map_get_closest_point", &[("map", VariantType::Rid), ("point", VariantType::Vector3)], VariantType::Vector3, m_map_get_closest_point));
    builder = builder.method(method("map_get_closest_point_normal", &[("map", VariantType::Rid), ("point", VariantType::Vector3)], VariantType::Vector3, m_map_get_closest_point_normal));
    builder = builder.method(method("map_get_closest_point_owner", &[("map", VariantType::Rid), ("point", VariantType::Vector3)], VariantType::Int, m_map_get_closest_point_owner));
    builder = builder.method(method("map_get_closest_point_to_segment", &[("map", VariantType::Rid), ("start", VariantType::Vector3), ("end", VariantType::Vector3)], VariantType::Vector3, m_map_get_closest_point_to_segment));
    builder = builder.method(method("map_get_edge_connection_margin", &[("map", VariantType::Rid)], VariantType::Float, |_, args| map_get(args, |x| Variant::Float(x.edge_connection_margin as f64))));
    builder = builder.method(method("map_get_iteration_id", &[("map", VariantType::Rid)], VariantType::Int, |_, args| map_get(args, |x| Variant::Int(x.iteration_id))));
    builder = builder.method(method("map_get_link_connection_radius", &[("map", VariantType::Rid)], VariantType::Float, |_, args| map_get(args, |x| Variant::Float(x.link_connection_radius as f64))));
    builder = builder.method(method("map_get_links", &[("map", VariantType::Rid)], VariantType::Array, m_map_get_links));
    builder = builder.method(method("map_get_merge_rasterizer_cell_scale", &[("map", VariantType::Rid)], VariantType::Float, |_, args| map_get(args, |x| Variant::Float(x.merge_rasterizer_cell_scale as f64))));
    builder = builder.method(method("map_get_obstacles", &[("map", VariantType::Rid)], VariantType::Array, m_map_get_obstacles));
    builder = builder.method(method("map_get_path", &[("map", VariantType::Rid), ("origin", VariantType::Vector3), ("destination", VariantType::Vector3), ("optimize", VariantType::Bool), ("navigation_layers", VariantType::Int)], VariantType::PackedVector3Array, m_map_get_path));
    builder = builder.method(method("map_get_random_point", &[("map", VariantType::Rid), ("navigation_layers", VariantType::Int)], VariantType::Vector3, m_map_get_random_point));
    builder = builder.method(method("map_get_regions", &[("map", VariantType::Rid)], VariantType::Array, m_map_get_regions));
    builder = builder.method(method("map_get_up", &[("map", VariantType::Rid)], VariantType::Vector3, |_, args| map_get(args, |x| Variant::Vector3(x.up))));
    builder = builder.method(method("map_get_use_async_iterations", &[("map", VariantType::Rid)], VariantType::Bool, |_, args| map_get(args, |x| Variant::Bool(x.use_async_iterations))));
    builder = builder.method(method("map_get_use_edge_connections", &[("map", VariantType::Rid)], VariantType::Bool, |_, args| map_get(args, |x| Variant::Bool(x.use_edge_connections))));
    builder = builder.method(method("map_is_active", &[("map", VariantType::Rid)], VariantType::Bool, |_, args| map_get(args, |x| Variant::Bool(x.active))));
    builder = builder.method(method("map_set_active", &[("map", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| map_set(args, |x, a| x.active = bool_arg(a, 1))));
    builder = builder.method(method("map_set_cell_height", &[("map", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| map_set(args, |x, a| x.cell_height = float_arg(a, 1))));
    builder = builder.method(method("map_set_cell_size", &[("map", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| map_set(args, |x, a| x.cell_size = float_arg(a, 1))));
    builder = builder.method(method("map_set_edge_connection_margin", &[("map", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| map_set(args, |x, a| x.edge_connection_margin = float_arg(a, 1))));
    builder = builder.method(method("map_set_link_connection_radius", &[("map", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| map_set(args, |x, a| x.link_connection_radius = float_arg(a, 1))));
    builder = builder.method(method("map_set_merge_rasterizer_cell_scale", &[("map", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| map_set(args, |x, a| x.merge_rasterizer_cell_scale = float_arg(a, 1))));
    builder = builder.method(method("map_set_up", &[("map", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| map_set(args, |x, a| x.up = vector_arg(a, 1))));
    builder = builder.method(method("map_set_use_async_iterations", &[("map", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| map_set(args, |x, a| x.use_async_iterations = bool_arg(a, 1))));
    builder = builder.method(method("map_set_use_edge_connections", &[("map", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| map_set(args, |x, a| x.use_edge_connections = bool_arg(a, 1))));
    builder = builder.method(method("obstacle_create", &[], VariantType::Rid, m_create_obstacle));
    builder = builder.method(method("obstacle_get_avoidance_enabled", &[("obstacle", VariantType::Rid)], VariantType::Bool, |_, args| obstacle_get(args, |x| Variant::Bool(x.avoidance_enabled))));
    builder = builder.method(method("obstacle_get_avoidance_layers", &[("obstacle", VariantType::Rid)], VariantType::Int, |_, args| obstacle_get(args, |x| Variant::Int(x.avoidance_layers))));
    builder = builder.method(method("obstacle_get_height", &[("obstacle", VariantType::Rid)], VariantType::Float, |_, args| obstacle_get(args, |x| Variant::Float(x.height as f64))));
    builder = builder.method(method("obstacle_get_map", &[("obstacle", VariantType::Rid)], VariantType::Rid, |_, args| obstacle_get(args, |x| Variant::Rid(Rid::from(x.map)))));
    builder = builder.method(method("obstacle_get_paused", &[("obstacle", VariantType::Rid)], VariantType::Bool, |_, args| obstacle_get(args, |x| Variant::Bool(x.paused))));
    builder = builder.method(method("obstacle_get_position", &[("obstacle", VariantType::Rid)], VariantType::Vector3, |_, args| obstacle_get(args, |x| Variant::Vector3(x.position))));
    builder = builder.method(method("obstacle_get_radius", &[("obstacle", VariantType::Rid)], VariantType::Float, |_, args| obstacle_get(args, |x| Variant::Float(x.radius as f64))));
    builder = builder.method(method("obstacle_get_use_3d_avoidance", &[("obstacle", VariantType::Rid)], VariantType::Bool, |_, args| obstacle_get(args, |x| Variant::Bool(x.use_3d_avoidance))));
    builder = builder.method(method("obstacle_get_velocity", &[("obstacle", VariantType::Rid)], VariantType::Vector3, |_, args| obstacle_get(args, |x| Variant::Vector3(x.velocity))));
    builder = builder.method(method("obstacle_get_vertices", &[("obstacle", VariantType::Rid)], VariantType::PackedVector3Array, |_, args| obstacle_get(args, |x| Variant::PackedVector3Array(packed_vectors(&x.vertices)))));
    builder = builder.method(method("obstacle_set_avoidance_enabled", &[("obstacle", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.avoidance_enabled = bool_arg(a, 1))));
    builder = builder.method(method("obstacle_set_avoidance_layers", &[("obstacle", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.avoidance_layers = int_arg(a, 1))));
    builder = builder.method(method("obstacle_set_height", &[("obstacle", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.height = float_arg(a, 1))));
    builder = builder.method(method("obstacle_set_map", &[("obstacle", VariantType::Rid), ("map", VariantType::Rid)], VariantType::Nil, m_obstacle_set_map));
    builder = builder.method(method("obstacle_set_paused", &[("obstacle", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.paused = bool_arg(a, 1))));
    builder = builder.method(method("obstacle_set_position", &[("obstacle", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.position = vector_arg(a, 1))));
    builder = builder.method(method("obstacle_set_radius", &[("obstacle", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.radius = float_arg(a, 1))));
    builder = builder.method(method("obstacle_set_use_3d_avoidance", &[("obstacle", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.use_3d_avoidance = bool_arg(a, 1))));
    builder = builder.method(method("obstacle_set_velocity", &[("obstacle", VariantType::Rid), ("value", VariantType::Vector3)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.velocity = vector_arg(a, 1))));
    builder = builder.method(method("obstacle_set_vertices", &[("obstacle", VariantType::Rid), ("value", VariantType::PackedVector3Array)], VariantType::Nil, |_, args| obstacle_set(args, |x, a| x.vertices = unpack_vectors(a, 1))));
    builder = builder.method(method("parse_source_geometry_data", &[("navigation_mesh", VariantType::Object), ("source_geometry_data", VariantType::Object), ("callback", VariantType::Callable)], VariantType::Nil, m_nil));
    builder = builder.method(method("query_path", &[("parameters", VariantType::Object), ("result", VariantType::Object)], VariantType::Nil, m_query_path));
    builder = builder.method(method("region_bake_navigation_mesh", &[("on_thread", VariantType::Bool)], VariantType::Nil, m_nil));
    builder = builder.method(method("region_create", &[], VariantType::Rid, m_create_region));
    builder = builder.method(method("region_get_bounds", &[("region", VariantType::Rid)], VariantType::Aabb, m_region_get_bounds));
    builder = builder.method(method("region_get_closest_point", &[("region", VariantType::Rid), ("to_point", VariantType::Vector3)], VariantType::Vector3, m_region_get_closest_point));
    builder = builder.method(method("region_get_closest_point_normal", &[("region", VariantType::Rid), ("to_point", VariantType::Vector3)], VariantType::Vector3, m_region_get_closest_point_normal));
    builder = builder.method(method("region_get_closest_point_to_segment", &[("region", VariantType::Rid), ("start", VariantType::Vector3), ("end", VariantType::Vector3)], VariantType::Vector3, m_region_get_closest_point_to_segment));
    builder = builder.method(method("region_get_connection_pathway_end", &[("region", VariantType::Rid), ("connection", VariantType::Int)], VariantType::Vector3, m_region_pathway));
    builder = builder.method(method("region_get_connection_pathway_start", &[("region", VariantType::Rid), ("connection", VariantType::Int)], VariantType::Vector3, m_region_pathway));
    builder = builder.method(method("region_get_connections_count", &[("region", VariantType::Rid)], VariantType::Int, m_region_get_connections_count));
    builder = builder.method(method("region_get_enabled", &[("region", VariantType::Rid)], VariantType::Bool, |_, args| region_get(args, |x| Variant::Bool(x.enabled))));
    builder = builder.method(method("region_get_enter_cost", &[("region", VariantType::Rid)], VariantType::Float, |_, args| region_get(args, |x| Variant::Float(x.enter_cost as f64))));
    builder = builder.method(method("region_get_iteration_id", &[("region", VariantType::Rid)], VariantType::Int, |_, args| region_get(args, |x| Variant::Int(x.iteration_id))));
    builder = builder.method(method("region_get_map", &[("region", VariantType::Rid)], VariantType::Rid, |_, args| region_get(args, |x| Variant::Rid(Rid::from(x.map)))));
    builder = builder.method(method("region_get_navigation_layers", &[("region", VariantType::Rid)], VariantType::Int, |_, args| region_get(args, |x| Variant::Int(x.navigation_layers))));
    builder = builder.method(method("region_get_owner_id", &[("region", VariantType::Rid)], VariantType::Int, |_, args| region_get(args, |x| Variant::Int(x.owner_id as i64))));
    builder = builder.method(method("region_get_random_point", &[("region", VariantType::Rid), ("navigation_layers", VariantType::Int)], VariantType::Vector3, m_region_get_random_point));
    builder = builder.method(method("region_get_transform", &[("region", VariantType::Rid)], VariantType::Transform3D, m_get_transform));
    builder = builder.method(method("region_get_travel_cost", &[("region", VariantType::Rid)], VariantType::Float, |_, args| region_get(args, |x| Variant::Float(x.travel_cost as f64))));
    builder = builder.method(method("region_get_use_async_iterations", &[("region", VariantType::Rid)], VariantType::Bool, |_, args| region_get(args, |x| Variant::Bool(x.use_async_iterations))));
    builder = builder.method(method("region_get_use_edge_connections", &[("region", VariantType::Rid)], VariantType::Bool, |_, args| region_get(args, |x| Variant::Bool(x.use_edge_connections))));
    builder = builder.method(method("region_owns_point", &[("region", VariantType::Rid), ("point", VariantType::Vector3)], VariantType::Bool, m_region_owns_point));
    builder = builder.method(method("region_set_enabled", &[("region", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| region_set(args, |x, a| x.enabled = bool_arg(a, 1))));
    builder = builder.method(method("region_set_enter_cost", &[("region", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| region_set(args, |x, a| x.enter_cost = float_arg(a, 1))));
    builder = builder.method(method("region_set_map", &[("region", VariantType::Rid), ("map", VariantType::Rid)], VariantType::Nil, m_region_set_map));
    builder = builder.method(method("region_set_navigation_layers", &[("region", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| region_set(args, |x, a| x.navigation_layers = int_arg(a, 1))));
    builder = builder.method(method("region_set_navigation_mesh", &[("region", VariantType::Rid), ("navigation_mesh", VariantType::Object)], VariantType::Nil, m_region_set_navigation_mesh));
    builder = builder.method(method("region_set_owner_id", &[("region", VariantType::Rid), ("value", VariantType::Int)], VariantType::Nil, |_, args| region_set(args, |x, a| x.owner_id = int_arg(a, 1) as u64)));
    builder = builder.method(method("region_set_transform", &[("region", VariantType::Rid), ("transform", VariantType::Transform3D)], VariantType::Nil, m_set_transform));
    builder = builder.method(method("region_set_travel_cost", &[("region", VariantType::Rid), ("value", VariantType::Float)], VariantType::Nil, |_, args| region_set(args, |x, a| x.travel_cost = float_arg(a, 1))));
    builder = builder.method(method("region_set_use_async_iterations", &[("region", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| region_set(args, |x, a| x.use_async_iterations = bool_arg(a, 1))));
    builder = builder.method(method("region_set_use_edge_connections", &[("region", VariantType::Rid), ("value", VariantType::Bool)], VariantType::Nil, |_, args| region_set(args, |x, a| x.use_edge_connections = bool_arg(a, 1))));
    builder = builder.method(method("set_active", &[("active", VariantType::Bool)], VariantType::Nil, m_set_active));
    builder = builder.method(method("set_debug_enabled", &[("enabled", VariantType::Bool)], VariantType::Nil, m_set_debug_enabled));
    builder = builder.method(method("simplify_path", &[("path", VariantType::PackedVector3Array), ("epsilon", VariantType::Float)], VariantType::PackedVector3Array, m_simplify_path));
    builder = builder.method(method("source_geometry_parser_create", &[], VariantType::Rid, m_source_geometry_parser_create));
    builder = builder.method(method("source_geometry_parser_set_callback", &[("parser", VariantType::Rid), ("callback", VariantType::Callable)], VariantType::Nil, m_nil));
    register_class(builder).expect("NavigationServer3D");

    let parameters = NavigationPathQueryParameters3DState::register(ClassInfo::new(
        "NavigationPathQueryParameters3D",
        Some("RefCounted"),
    ))
    .constructor(|| Box::new(NavigationPathQueryParameters3DState::default()));
    register_class(parameters).expect("NavigationPathQueryParameters3D");

    let result = NavigationPathQueryResult3DState::register(ClassInfo::new(
        "NavigationPathQueryResult3D",
        Some("RefCounted"),
    ))
    .constructor(|| Box::new(NavigationPathQueryResult3DState::default()))
    .method(method("reset", &[], VariantType::Nil, m_result_reset));
    register_class(result).expect("NavigationPathQueryResult3D");
}

/// Creates a map and returns its RID (used by nodes and tests).
pub fn create_map() -> Rid {
    let rid = allocator().allocate(());
    with_state(|state| {
        state.maps.insert(rid.get_id(), NavMap::default());
    });
    rid
}

/// Registers a region with vertices/polygons on `map`.
pub fn add_region(map: Rid, vertices: Vec<Vector3>, polygons: Vec<Vec<i32>>) -> Rid {
    let rid = allocator().allocate(());
    with_state(|state| {
        let mut region = NavRegion {
            vertices,
            polygons,
            ..NavRegion::default()
        };
        region.map = map.get_id();
        region.iteration_id = 1;
        state.regions.insert(rid.get_id(), region);
        if let Some(map_data) = state.maps.get_mut(&map.get_id()) {
            map_data.regions.push(rid.get_id());
            map_data.iteration_id += 1;
        }
    });
    rid
}

/// Removes every map, region, agent, link and obstacle (tests).
pub fn clear() {
    with_state(|state| {
        state.maps.clear();
        state.regions.clear();
        state.agents.clear();
        state.links.clear();
        state.obstacles.clear();
    });
}

/// Replaces a region's vertices and polygons.
pub fn set_region_mesh(region: Rid, vertices: Vec<Vector3>, polygons: Vec<Vec<i32>>) {
    with_region(region, |data| {
        data.vertices = vertices;
        data.polygons = polygons;
        data.iteration_id += 1;
    });
}

/// Updates a region's geometry and settings after `sync_region`.
pub fn set_region_geometry(
    region: Rid,
    transform: Transform3D,
    enabled: bool,
    layers: i64,
    travel_cost: f32,
    enter_cost: f32,
) {
    with_region(region, |data| {
        data.transform = transform;
        data.enabled = enabled;
        data.navigation_layers = layers;
        data.travel_cost = travel_cost;
        data.enter_cost = enter_cost;
        data.iteration_id += 1;
    });
}

/// A path query straight from Rust.
pub fn query_path(map: Rid, from: Vector3, to: Vector3, layers: i64) -> Vec<Vector3> {
    map_path(map, from, to, false, layers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_navigation_server_classes();
        clear();
        guard
    }

    fn server() -> bodot_core::object::ObjectHandle {
        Object::new("NavigationServer3D").unwrap()
    }

    fn grid_mesh() -> (Vec<Vector3>, Vec<Vec<i32>>) {
        // A 2x2 grid of unit quads: four polygons sharing full edges.
        let vertices = vec![
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(2.0, 0.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
            Vector3::new(1.0, 0.0, 1.0),
            Vector3::new(2.0, 0.0, 1.0),
            Vector3::new(0.0, 0.0, 2.0),
            Vector3::new(1.0, 0.0, 2.0),
            Vector3::new(2.0, 0.0, 2.0),
        ];
        let polygons = vec![
            vec![0, 1, 4, 3],
            vec![1, 2, 5, 4],
            vec![3, 4, 7, 6],
            vec![4, 5, 8, 7],
        ];
        (vertices, polygons)
    }

    #[test]
    fn path_follows_polygons() {
        let _guard = setup();
        let map = create_map();
        let (vertices, polygons) = grid_mesh();
        add_region(map, vertices, polygons);
        let path = query_path(
            map,
            Vector3::new(0.5, 0.0, 0.5),
            Vector3::new(1.5, 0.0, 1.5),
            1,
        );
        assert!(path.len() >= 3, "path {path:?}");
        assert_eq!(path.first(), Some(&Vector3::new(0.5, 0.0, 0.5)));
        assert_eq!(path.last(), Some(&Vector3::new(1.5, 0.0, 1.5)));
    }

    #[test]
    fn layers_filter_regions() {
        let _guard = setup();
        let map = create_map();
        let (vertices, polygons) = grid_mesh();
        let region = add_region(map, vertices, polygons);
        let handle = server();
        let mut object = handle.lock().unwrap();
        object
            .call(
                "region_set_navigation_layers",
                &[Variant::Rid(region), Variant::Int(2)],
            )
            .unwrap();
        let from = Variant::Vector3(Vector3::new(0.5, 0.0, 0.5));
        let to = Variant::Vector3(Vector3::new(1.5, 0.0, 1.5));
        let filtered = object
            .call(
                "map_get_path",
                &[
                    Variant::Rid(map),
                    from.clone(),
                    to.clone(),
                    Variant::Bool(false),
                    Variant::Int(1),
                ],
            )
            .unwrap();
        match filtered {
            Variant::PackedVector3Array(path) => assert_eq!(path.size(), 2),
            other => panic!("unexpected {other:?}"),
        }
        let included = object
            .call(
                "map_get_path",
                &[
                    Variant::Rid(map),
                    from,
                    to,
                    Variant::Bool(false),
                    Variant::Int(2),
                ],
            )
            .unwrap();
        match included {
            Variant::PackedVector3Array(path) => assert!(path.size() >= 3),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn closest_point_and_bounds() {
        let _guard = setup();
        let map = create_map();
        let (vertices, polygons) = grid_mesh();
        let region = add_region(map, vertices, polygons);
        let handle = server();
        let mut object = handle.lock().unwrap();
        let closest = object
            .call(
                "map_get_closest_point",
                &[Variant::Rid(map), Variant::Vector3(Vector3::new(0.5, 1.0, 0.5))],
            )
            .unwrap();
        match closest {
            Variant::Vector3(point) => {
                assert!((point.y - 0.0).abs() < 0.001);
                assert!((point.x - 0.5).abs() < 0.001);
            }
            other => panic!("unexpected {other:?}"),
        }
        let bounds = object
            .call("region_get_bounds", &[Variant::Rid(region)])
            .unwrap();
        match bounds {
            Variant::Aabb(aabb) => {
                assert!((aabb.size.x - 2.0).abs() < 0.001);
                assert!((aabb.size.z - 2.0).abs() < 0.001);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn query_path_objects() {
        let _guard = setup();
        let map = create_map();
        let (vertices, polygons) = grid_mesh();
        add_region(map, vertices, polygons);
        let parameters = Object::new("NavigationPathQueryParameters3D").unwrap();
        {
            let mut object = parameters.lock().unwrap();
            object.set("map", Variant::Rid(map));
            object.set("start_position", Variant::Vector3(Vector3::new(0.5, 0.0, 0.5)));
            object.set("target_position", Variant::Vector3(Vector3::new(1.5, 0.0, 1.5)));
        }
        let result = Object::new("NavigationPathQueryResult3D").unwrap();
        let parameters_id = parameters.lock().unwrap().get_instance_id().get_id();
        let result_id = result.lock().unwrap().get_instance_id().get_id();
        let handle = server();
        let mut object = handle.lock().unwrap();
        object
            .call(
                "query_path",
                &[Variant::Object(parameters_id), Variant::Object(result_id)],
            )
            .unwrap();
        let result = result.lock().unwrap();
        match result.get("path") {
            Variant::PackedVector3Array(path) => assert!(path.size() >= 3),
            other => panic!("unexpected {other:?}"),
        }
        match result.get("path_length") {
            Variant::Float(length) => assert!(length >= 1.0),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn agent_and_link_registry() {
        let _guard = setup();
        let map = create_map();
        let handle = server();
        let mut object = handle.lock().unwrap();
        let agent = match object.call("agent_create", &[]).unwrap() {
            Variant::Rid(rid) => rid,
            other => panic!("unexpected {other:?}"),
        };
        object
            .call(
                "agent_set_map",
                &[Variant::Rid(agent), Variant::Rid(map)],
            )
            .unwrap();
        object
            .call(
                "agent_set_position",
                &[Variant::Rid(agent), Variant::Vector3(Vector3::new(1.0, 2.0, 3.0))],
            )
            .unwrap();
        assert_eq!(
            object
                .call("agent_get_position", &[Variant::Rid(agent)])
                .unwrap(),
            Variant::Vector3(Vector3::new(1.0, 2.0, 3.0))
        );
        assert_eq!(
            object
                .call("agent_get_map", &[Variant::Rid(agent)])
                .unwrap(),
            Variant::Rid(map)
        );
        assert_eq!(
            object
                .call("agent_is_map_changed", &[Variant::Rid(agent)])
                .unwrap(),
            Variant::Bool(true)
        );
        match object.call("map_get_agents", &[Variant::Rid(map)]).unwrap() {
            Variant::Array(agents) => assert_eq!(agents.size(), 1),
            other => panic!("unexpected {other:?}"),
        }
        let link = match object.call("link_create", &[]).unwrap() {
            Variant::Rid(rid) => rid,
            other => panic!("unexpected {other:?}"),
        };
        object
            .call(
                "link_set_start_position",
                &[Variant::Rid(link), Variant::Vector3(Vector3::new(1.0, 0.0, 0.0))],
            )
            .unwrap();
        object
            .call("link_set_bidirectional", &[Variant::Rid(link), Variant::Bool(false)])
            .unwrap();
        assert_eq!(
            object
                .call("link_get_start_position", &[Variant::Rid(link)])
                .unwrap(),
            Variant::Vector3(Vector3::new(1.0, 0.0, 0.0))
        );
        assert_eq!(
            object
                .call("link_is_bidirectional", &[Variant::Rid(link)])
                .unwrap(),
            Variant::Bool(false)
        );
        object.call("free_rid", &[Variant::Rid(link)]).unwrap();
        object.call("free_rid", &[Variant::Rid(agent)]).unwrap();
        object.call("free_rid", &[Variant::Rid(map)]).unwrap();
        assert_eq!(object.call("get_maps", &[]).unwrap(), {
            let array = bodot_core::variant::Array::new();
            Variant::Array(array)
        });
    }
}

