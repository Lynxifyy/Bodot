//! A* pathfinding for `AStar2D` and `AStar3D` (`core/math/a_star.h`).
//!
//! Both classes share this solver; the only difference is the position type and
//! the `distance_to` used by the default `_estimate_cost`/`_compute_cost`.
//! Upstream's `_filter_neighbor`/`_estimate_cost`/`_compute_cost` GDExtension
//! virtuals cannot be overridden without scripting, so the default (Euclidean)
//! costs are always used here; the `neighbor_filter_enabled` property is stored
//! and reported faithfully.

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Ordering;

use crate::error::{Error, Result};
use crate::math::{Vector2, Vector3};
use crate::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, Object, PropertyDef,
    PropertyInfo,
};
use crate::variant::{Variant, VariantType};

const FORWARD: u8 = 1;
const BACKWARD: u8 = 2;
const BIDIRECTIONAL: u8 = FORWARD | BACKWARD;

/// The position type an A* graph stores.
pub trait AStarPosition: Copy + PartialEq + std::fmt::Debug + Send + Sync + 'static {
    fn distance_to(self, other: Self) -> f32;
    fn distance_squared_to(self, other: Self) -> f32;
    fn closest_point_on_segment(self, a: Self, b: Self) -> Self;
    fn to_variant(self) -> Variant;
    fn from_variant(value: &Variant) -> Option<Self>;
    const POINT_PATH_TYPE: VariantType;
    fn point_path_variant(points: Vec<Self>) -> Variant;
    fn id_path_variant(ids: Vec<i64>) -> Variant {
        Variant::PackedInt64Array(crate::variant::PackedInt64Array(ids))
    }
}

impl AStarPosition for Vector2 {
    fn distance_to(self, other: Self) -> f32 {
        (self - other).length()
    }
    fn distance_squared_to(self, other: Self) -> f32 {
        (self - other).length_squared()
    }
    fn closest_point_on_segment(self, a: Self, b: Self) -> Self {
        let ab = b - a;
        let denom = ab.length_squared();
        if denom == 0.0 {
            return a;
        }
        let t = ((self - a).dot(ab) / denom).clamp(0.0, 1.0);
        a + ab * t
    }
    fn to_variant(self) -> Variant {
        Variant::Vector2(self)
    }
    fn from_variant(value: &Variant) -> Option<Self> {
        match value {
            Variant::Vector2(v) => Some(*v),
            _ => None,
        }
    }
    const POINT_PATH_TYPE: VariantType = VariantType::PackedVector2Array;
    fn point_path_variant(points: Vec<Self>) -> Variant {
        Variant::PackedVector2Array(crate::variant::PackedVector2Array(points))
    }
}

impl AStarPosition for Vector3 {
    fn distance_to(self, other: Self) -> f32 {
        (self - other).length()
    }
    fn distance_squared_to(self, other: Self) -> f32 {
        (self - other).length_squared()
    }
    fn closest_point_on_segment(self, a: Self, b: Self) -> Self {
        let ab = b - a;
        let denom = ab.length_squared();
        if denom == 0.0 {
            return a;
        }
        let t = ((self - a).dot(ab) / denom).clamp(0.0, 1.0);
        a + ab * t
    }
    fn to_variant(self) -> Variant {
        Variant::Vector3(self)
    }
    fn from_variant(value: &Variant) -> Option<Self> {
        match value {
            Variant::Vector3(v) => Some(*v),
            _ => None,
        }
    }
    const POINT_PATH_TYPE: VariantType = VariantType::PackedVector3Array;
    fn point_path_variant(points: Vec<Self>) -> Variant {
        Variant::PackedVector3Array(crate::variant::PackedVector3Array(points))
    }
}

#[derive(Clone, Debug)]
struct Point<P> {
    pos: P,
    weight_scale: f32,
    enabled: bool,
    neighbors: HashSet<i64>,
    unlinked_neighbors: HashSet<i64>,
    prev: Option<i64>,
    g_score: f32,
    f_score: f32,
    abs_g_score: f32,
    abs_f_score: f32,
    open_pass: u64,
    closed_pass: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OpenEntry {
    f_score: OrderedF32,
    g_score: OrderedF32,
    id: i64,
}

#[derive(Clone, Copy, Debug)]
struct OrderedF32(f32);

impl PartialEq for OrderedF32 {
    fn eq(&self, other: &Self) -> bool {
        self.0.total_cmp(&other.0) == Ordering::Equal
    }
}
impl Eq for OrderedF32 {}
impl PartialOrd for OrderedF32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for OrderedF32 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Ord for OpenEntry {
    /// `BinaryHeap` pops the greatest entry, so "greatest" means "best":
    /// lower `f`, and on ties the larger `g` (upstream `SortPoints`).
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f_score
            .cmp(&self.f_score)
            .then_with(|| self.g_score.cmp(&other.g_score))
    }
}
impl PartialOrd for OpenEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Shared graph state; stored inside the `AStar2D`/`AStar3D` objects.
pub struct AStar<P: AStarPosition> {
    points: HashMap<i64, Point<P>>,
    segments: HashMap<(i64, i64), u8>,
    last_free_id: i64,
    pass: u64,
    last_closest: Option<i64>,
    neighbor_filter_enabled: bool,
    reserved: usize,
}

impl<P: AStarPosition> Default for AStar<P> {
    fn default() -> Self {
        Self {
            points: HashMap::new(),
            segments: HashMap::new(),
            last_free_id: 0,
            pass: 1,
            last_closest: None,
            neighbor_filter_enabled: false,
            reserved: 0,
        }
    }
}

fn segment_key(a: i64, b: i64) -> ((i64, i64), u8) {
    if a < b {
        ((a, b), FORWARD)
    } else {
        ((b, a), BACKWARD)
    }
}

impl<P: AStarPosition> AStar<P> {
    pub fn get_available_point_id(&mut self) -> i64 {
        if self.points.contains_key(&self.last_free_id) {
            let mut candidate = self.last_free_id + 1;
            while self.points.contains_key(&candidate) {
                candidate += 1;
            }
            self.last_free_id = candidate;
        }
        self.last_free_id
    }

    pub fn add_point(&mut self, id: i64, pos: P, weight_scale: f32) -> Result<()> {
        if id < 0 || weight_scale < 0.0 {
            return Err(Error::InvalidParameter);
        }
        match self.points.get_mut(&id) {
            Some(point) => {
                point.pos = pos;
                point.weight_scale = weight_scale;
            }
            None => {
                self.points.insert(
                    id,
                    Point {
                        pos,
                        weight_scale,
                        enabled: true,
                        neighbors: HashSet::new(),
                        unlinked_neighbors: HashSet::new(),
                        prev: None,
                        g_score: 0.0,
                        f_score: 0.0,
                        abs_g_score: 0.0,
                        abs_f_score: 0.0,
                        open_pass: 0,
                        closed_pass: 0,
                    },
                );
            }
        }
        Ok(())
    }

    pub fn remove_point(&mut self, id: i64) -> Result<()> {
        let Some(point) = self.points.remove(&id) else {
            return Err(Error::InvalidParameter);
        };
        let linked: Vec<i64> = point
            .neighbors
            .iter()
            .chain(point.unlinked_neighbors.iter())
            .copied()
            .collect();
        for other in linked {
            let (key, _) = segment_key(id, other);
            self.segments.remove(&key);
            if let Some(neighbor) = self.points.get_mut(&other) {
                neighbor.neighbors.remove(&id);
                neighbor.unlinked_neighbors.remove(&id);
            }
        }
        self.last_free_id = id;
        Ok(())
    }

    pub fn has_point(&self, id: i64) -> bool {
        self.points.contains_key(&id)
    }

    pub fn get_point_position(&self, id: i64) -> Result<P> {
        self.points.get(&id).map(|p| p.pos).ok_or(Error::InvalidParameter)
    }

    pub fn set_point_position(&mut self, id: i64, pos: P) -> Result<()> {
        self.points
            .get_mut(&id)
            .map(|p| p.pos = pos)
            .ok_or(Error::InvalidParameter)
    }

    pub fn get_point_weight_scale(&self, id: i64) -> Result<f32> {
        self.points
            .get(&id)
            .map(|p| p.weight_scale)
            .ok_or(Error::InvalidParameter)
    }

    pub fn set_point_weight_scale(&mut self, id: i64, weight_scale: f32) -> Result<()> {
        if weight_scale < 0.0 {
            return Err(Error::InvalidParameter);
        }
        self.points
            .get_mut(&id)
            .map(|p| p.weight_scale = weight_scale)
            .ok_or(Error::InvalidParameter)
    }

    pub fn set_point_disabled(&mut self, id: i64, disabled: bool) -> Result<()> {
        self.points
            .get_mut(&id)
            .map(|p| p.enabled = !disabled)
            .ok_or(Error::InvalidParameter)
    }

    pub fn is_point_disabled(&self, id: i64) -> Result<bool> {
        self.points.get(&id).map(|p| !p.enabled).ok_or(Error::InvalidParameter)
    }

    pub fn get_point_connections(&self, id: i64) -> Result<Vec<i64>> {
        self.points
            .get(&id)
            .map(|p| p.neighbors.iter().copied().collect())
            .ok_or(Error::InvalidParameter)
    }

    pub fn get_point_ids(&self) -> Vec<i64> {
        self.points.keys().copied().collect()
    }

    pub fn connect_points(&mut self, id: i64, with_id: i64, bidirectional: bool) -> Result<()> {
        if id == with_id {
            return Err(Error::InvalidParameter);
        }
        if !self.points.contains_key(&id) || !self.points.contains_key(&with_id) {
            return Err(Error::InvalidParameter);
        }
        if let Some(a) = self.points.get_mut(&id) {
            a.neighbors.insert(with_id);
        }
        if let Some(b) = self.points.get_mut(&with_id) {
            if bidirectional {
                b.neighbors.insert(id);
            } else {
                b.unlinked_neighbors.insert(id);
            }
        }
        let (key, direction) = segment_key(id, with_id);
        let direction = if bidirectional { BIDIRECTIONAL } else { direction };
        let merged = self.segments.get(&key).copied().unwrap_or(0) | direction;
        self.segments.insert(key, merged);
        if merged == BIDIRECTIONAL {
            if let Some(a) = self.points.get_mut(&id) {
                a.unlinked_neighbors.remove(&with_id);
            }
            if let Some(b) = self.points.get_mut(&with_id) {
                b.unlinked_neighbors.remove(&id);
            }
        }
        Ok(())
    }

    pub fn disconnect_points(&mut self, id: i64, with_id: i64, bidirectional: bool) -> Result<()> {
        if !self.points.contains_key(&id) || !self.points.contains_key(&with_id) {
            return Err(Error::InvalidParameter);
        }
        let (key, own_direction) = segment_key(id, with_id);
        let remove_direction = if bidirectional { BIDIRECTIONAL } else { own_direction };
        let Some(current) = self.segments.get(&key).copied() else {
            return Ok(());
        };
        let remaining = current & !remove_direction;
        if remaining == 0 {
            self.segments.remove(&key);
        } else {
            self.segments.insert(key, remaining);
        }
        if let Some(a) = self.points.get_mut(&id) {
            a.neighbors.remove(&with_id);
        }
        if bidirectional {
            if let Some(b) = self.points.get_mut(&with_id) {
                b.neighbors.remove(&id);
            }
            if current != BIDIRECTIONAL {
                if let Some(a) = self.points.get_mut(&id) {
                    a.unlinked_neighbors.remove(&with_id);
                }
                if let Some(b) = self.points.get_mut(&with_id) {
                    b.unlinked_neighbors.remove(&id);
                }
            }
        } else if remaining == 0 {
            if let Some(b) = self.points.get_mut(&with_id) {
                b.unlinked_neighbors.remove(&id);
            }
        } else if let Some(a) = self.points.get_mut(&id) {
            a.unlinked_neighbors.insert(with_id);
        }
        Ok(())
    }

    pub fn are_points_connected(&self, id: i64, with_id: i64, bidirectional: bool) -> bool {
        let (key, own_direction) = segment_key(id, with_id);
        match self.segments.get(&key) {
            Some(direction) => {
                bidirectional || (direction & own_direction) == own_direction
            }
            None => false,
        }
    }

    pub fn clear(&mut self) {
        self.points.clear();
        self.segments.clear();
        self.last_free_id = 0;
        self.last_closest = None;
    }

    pub fn get_point_count(&self) -> usize {
        self.points.len()
    }

    pub fn get_point_capacity(&self) -> usize {
        self.points.capacity().max(self.reserved)
    }

    pub fn reserve_space(&mut self, num_nodes: i64) -> Result<()> {
        if num_nodes <= 0 {
            return Err(Error::InvalidParameter);
        }
        self.reserved = num_nodes as usize;
        self.points.reserve(self.reserved);
        Ok(())
    }

    pub fn set_neighbor_filter_enabled(&mut self, enabled: bool) {
        self.neighbor_filter_enabled = enabled;
    }

    pub fn is_neighbor_filter_enabled(&self) -> bool {
        self.neighbor_filter_enabled
    }

    pub fn get_closest_point(&self, to: P, include_disabled: bool) -> i64 {
        let mut closest_id = -1;
        let mut closest_dist = 1e20f32;
        for (id, point) in &self.points {
            if !include_disabled && !point.enabled {
                continue;
            }
            let d = to.distance_squared_to(point.pos);
            if d <= closest_dist {
                if d == closest_dist && *id > closest_id {
                    continue;
                }
                closest_dist = d;
                closest_id = *id;
            }
        }
        closest_id
    }

    pub fn get_closest_position_in_segment(&self, to: P) -> P {
        let mut closest_dist = 1e20f32;
        let mut closest = self
            .points
            .values()
            .next()
            .map(|p| p.pos)
            .unwrap_or(to);
        for key in self.segments.keys() {
            let (Some(from), Some(to_point)) = (self.points.get(&key.0), self.points.get(&key.1))
            else {
                continue;
            };
            if !(from.enabled && to_point.enabled) {
                continue;
            }
            let p = to.closest_point_on_segment(from.pos, to_point.pos);
            let d = to.distance_squared_to(p);
            if d < closest_dist {
                closest = p;
                closest_dist = d;
            }
        }
        closest
    }

    fn estimate_cost(&self, from: i64, to: i64) -> f32 {
        match (self.points.get(&from), self.points.get(&to)) {
            (Some(a), Some(b)) => a.pos.distance_to(b.pos),
            _ => 0.0,
        }
    }

    fn compute_cost(&self, from: i64, to: i64) -> f32 {
        self.estimate_cost(from, to)
    }

    fn solve(&mut self, begin: i64, end: i64, allow_partial: bool) -> bool {
        self.last_closest = None;
        self.pass += 1;
        let pass = self.pass;

        let Some(begin_point) = self.points.get(&begin) else {
            return false;
        };
        if !begin_point.enabled {
            return false;
        }
        if begin == end {
            return true;
        }
        let Some(end_point) = self.points.get(&end) else {
            return false;
        };
        if !end_point.enabled && !allow_partial {
            return false;
        }

        let start_cost = self.estimate_cost(begin, end);
        {
            let point = self.points.get_mut(&begin).unwrap();
            point.g_score = 0.0;
            point.f_score = start_cost;
            point.abs_g_score = 0.0;
            point.abs_f_score = start_cost;
        }
        let mut open: BinaryHeap<OpenEntry> = BinaryHeap::new();
        open.push(OpenEntry {
            f_score: OrderedF32(start_cost),
            g_score: OrderedF32(0.0),
            id: begin,
        });

        while let Some(entry) = open.pop() {
            let id = entry.id;
            let Some(point) = self.points.get(&id) else {
                continue;
            };
            if point.closed_pass == pass {
                continue;
            }
            if entry.g_score.0 != point.g_score {
                continue; // stale heap entry
            }
            let abs_f = point.abs_f_score;
            let abs_g = point.abs_g_score;
            match self.last_closest {
                None => self.last_closest = Some(id),
                Some(previous) => {
                    let prev = &self.points[&previous];
                    if prev.abs_f_score > abs_f
                        || (prev.abs_f_score >= abs_f && prev.abs_g_score > abs_g)
                    {
                        self.last_closest = Some(id);
                    }
                }
            }
            if id == end {
                return true;
            }
            if let Some(point) = self.points.get_mut(&id) {
                point.closed_pass = pass;
            }
            let neighbors: Vec<i64> = self.points[&id].neighbors.iter().copied().collect();
            for neighbor_id in neighbors {
                let Some(neighbor) = self.points.get(&neighbor_id) else {
                    continue;
                };
                if !neighbor.enabled || neighbor.closed_pass == pass {
                    continue;
                }
                let tentative_g =
                    self.points[&id].g_score + self.compute_cost(id, neighbor_id) * neighbor.weight_scale;
                let open_pass = neighbor.open_pass;
                if open_pass == pass && tentative_g >= neighbor.g_score {
                    continue;
                }
                let estimate = self.estimate_cost(neighbor_id, end);
                {
                    let neighbor = self.points.get_mut(&neighbor_id).unwrap();
                    neighbor.prev = Some(id);
                    neighbor.g_score = tentative_g;
                    neighbor.f_score = tentative_g + estimate;
                    neighbor.abs_g_score = tentative_g;
                    neighbor.abs_f_score = estimate;
                    neighbor.open_pass = pass;
                }
                open.push(OpenEntry {
                    f_score: OrderedF32(tentative_g + estimate),
                    g_score: OrderedF32(tentative_g),
                    id: neighbor_id,
                });
            }
        }
        false
    }

    fn build_path(&mut self, begin: i64, end: i64, allow_partial: bool) -> Result<Vec<i64>> {
        if !self.points.contains_key(&begin) || !self.points.contains_key(&end) {
            return Err(Error::InvalidParameter);
        }
        let found = self.solve(begin, end, allow_partial);
        let end = if !found {
            match self.last_closest {
                Some(closest) if allow_partial => closest,
                _ => return Ok(Vec::new()),
            }
        } else {
            end
        };
        let mut path = Vec::new();
        let mut cursor = end;
        loop {
            path.push(cursor);
            if cursor == begin {
                break;
            }
            match self.points.get(&cursor).and_then(|p| p.prev) {
                Some(prev) => cursor = prev,
                None => break,
            }
        }
        path.reverse();
        Ok(path)
    }

    pub fn get_id_path(&mut self, from: i64, to: i64, allow_partial: bool) -> Result<Vec<i64>> {
        self.build_path(from, to, allow_partial)
    }

    pub fn get_point_path(&mut self, from: i64, to: i64, allow_partial: bool) -> Result<Vec<P>> {
        let ids = self.build_path(from, to, allow_partial)?;
        Ok(ids
            .into_iter()
            .filter_map(|id| self.points.get(&id).map(|p| p.pos))
            .collect())
    }
}

fn astar_of<P: AStarPosition>(object: &Object) -> Result<&AStar<P>> {
    object.state::<AStar<P>>().ok_or(Error::InvalidParameter)
}

fn astar_of_mut<P: AStarPosition>(object: &mut Object) -> Result<&mut AStar<P>> {
    object.state_mut::<AStar<P>>().ok_or(Error::InvalidParameter)
}

fn pos_arg<P: AStarPosition>(args: &[Variant], index: usize) -> std::result::Result<P, String> {
    args.get(index)
        .and_then(P::from_variant)
        .ok_or_else(|| format!("argument {index} is not the expected vector type"))
}

fn id_arg(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|v| v.as_int()).unwrap_or(0)
}

fn bool_arg(args: &[Variant], index: usize, default: bool) -> bool {
    args.get(index).map(|v| v.as_bool()).unwrap_or(default)
}

fn f32_arg(args: &[Variant], index: usize, default: f32) -> f32 {
    args.get(index).map(|v| v.as_float() as f32).unwrap_or(default)
}

/// Registers `AStar2D` and `AStar3D` (idempotent).
pub fn init_astar_classes() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        crate::object::init_object_classes();
        register_astar::<Vector2>("AStar2D");
        register_astar::<Vector3>("AStar3D");
    });
}

fn register_astar<P: AStarPosition>(name: &str) {
    if class_db().class_exists(name) {
        return;
    }
    let builder = ClassInfo::new(name, Some("RefCounted"))
        .constructor(|| Box::new(AStar::<P>::default()))
        .property(PropertyDef {
            info: PropertyInfo::new("neighbor_filter_enabled", VariantType::Bool),
            getter: Some(|object: &Object| {
                Variant::Bool(astar_of::<P>(object).map(|a| a.is_neighbor_filter_enabled()).unwrap_or(false))
            }),
            setter: Some(|object: &mut Object, value: Variant| {
                if let Ok(astar) = astar_of_mut::<P>(object) {
                    astar.set_neighbor_filter_enabled(value.as_bool());
                }
            }),
            default: Some(Variant::Bool(false)),
        })
        .method(method("get_available_point_id", &[], VariantType::Int, |object, _| {
            Ok(Variant::Int(astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.get_available_point_id()))
        }))
        .method(method_with_defaults(
            "add_point",
            &[("id", VariantType::Int), ("position", VariantType::Vector2), ("weight_scale", VariantType::Float)],
            &[Variant::Float(1.0)],
            VariantType::Nil,
            |object, args| {
                let id = id_arg(args, 0);
                let pos = pos_arg::<P>(args, 1)?;
                let weight = f32_arg(args, 2, 1.0);
                astar_of_mut::<P>(object)
                    .map_err(|e| format!("{e:?}"))?
                    .add_point(id, pos, weight)
                    .map_err(|e| format!("{e:?}"))?;
                Ok(Variant::Nil)
            },
        ))
        .method(method("get_point_position", &[("id", VariantType::Int)], VariantType::Vector2, |object, args| {
            let pos = astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_point_position(id_arg(args, 0)).map_err(|e| format!("{e:?}"))?;
            Ok(pos.to_variant())
        }))
        .method(method("set_point_position", &[("id", VariantType::Int), ("position", VariantType::Vector2)], VariantType::Nil, |object, args| {
            let pos = pos_arg::<P>(args, 1)?;
            astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.set_point_position(id_arg(args, 0), pos).map_err(|e| format!("{e:?}"))?;
            Ok(Variant::Nil)
        }))
        .method(method("get_point_weight_scale", &[("id", VariantType::Int)], VariantType::Float, |object, args| {
            let weight = astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_point_weight_scale(id_arg(args, 0)).map_err(|e| format!("{e:?}"))?;
            Ok(Variant::Float(weight as f64))
        }))
        .method(method("set_point_weight_scale", &[("id", VariantType::Int), ("weight_scale", VariantType::Float)], VariantType::Nil, |object, args| {
            astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.set_point_weight_scale(id_arg(args, 0), f32_arg(args, 1, 1.0)).map_err(|e| format!("{e:?}"))?;
            Ok(Variant::Nil)
        }))
        .method(method("remove_point", &[("id", VariantType::Int)], VariantType::Nil, |object, args| {
            astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.remove_point(id_arg(args, 0)).map_err(|e| format!("{e:?}"))?;
            Ok(Variant::Nil)
        }))
        .method(method("has_point", &[("id", VariantType::Int)], VariantType::Bool, |object, args| {
            Ok(Variant::Bool(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.has_point(id_arg(args, 0))))
        }))
        .method(method("get_point_connections", &[("id", VariantType::Int)], VariantType::Array, |object, args| {
            let ids = astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_point_connections(id_arg(args, 0)).map_err(|e| format!("{e:?}"))?;
            Ok(Variant::Array(crate::variant::Array::from_vec(ids.into_iter().map(Variant::Int).collect())))
        }))
        .method(method("get_point_ids", &[], VariantType::Array, |object, _| {
            let ids = astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_point_ids();
            Ok(Variant::Array(crate::variant::Array::from_vec(ids.into_iter().map(Variant::Int).collect())))
        }))
        .method(method_with_defaults(
            "set_point_disabled",
            &[("id", VariantType::Int), ("disabled", VariantType::Bool)],
            &[Variant::Bool(true)],
            VariantType::Nil,
            |object, args| {
                astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.set_point_disabled(id_arg(args, 0), bool_arg(args, 1, true)).map_err(|e| format!("{e:?}"))?;
                Ok(Variant::Nil)
            },
        ))
        .method(method("is_point_disabled", &[("id", VariantType::Int)], VariantType::Bool, |object, args| {
            Ok(Variant::Bool(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.is_point_disabled(id_arg(args, 0)).map_err(|e| format!("{e:?}"))?))
        }))
        .method(method("set_neighbor_filter_enabled", &[("enabled", VariantType::Bool)], VariantType::Nil, |object, args| {
            astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.set_neighbor_filter_enabled(bool_arg(args, 0, false));
            Ok(Variant::Nil)
        }))
        .method(method("is_neighbor_filter_enabled", &[], VariantType::Bool, |object, _| {
            Ok(Variant::Bool(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.is_neighbor_filter_enabled()))
        }))
        .method(method_with_defaults(
            "connect_points",
            &[("id", VariantType::Int), ("to_id", VariantType::Int), ("bidirectional", VariantType::Bool)],
            &[Variant::Bool(true)],
            VariantType::Nil,
            |object, args| {
                astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.connect_points(id_arg(args, 0), id_arg(args, 1), bool_arg(args, 2, true)).map_err(|e| format!("{e:?}"))?;
                Ok(Variant::Nil)
            },
        ))
        .method(method_with_defaults(
            "disconnect_points",
            &[("id", VariantType::Int), ("to_id", VariantType::Int), ("bidirectional", VariantType::Bool)],
            &[Variant::Bool(true)],
            VariantType::Nil,
            |object, args| {
                astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.disconnect_points(id_arg(args, 0), id_arg(args, 1), bool_arg(args, 2, true)).map_err(|e| format!("{e:?}"))?;
                Ok(Variant::Nil)
            },
        ))
        .method(method_with_defaults(
            "are_points_connected",
            &[("id", VariantType::Int), ("to_id", VariantType::Int), ("bidirectional", VariantType::Bool)],
            &[Variant::Bool(true)],
            VariantType::Bool,
            |object, args| {
                Ok(Variant::Bool(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.are_points_connected(id_arg(args, 0), id_arg(args, 1), bool_arg(args, 2, true))))
            },
        ))
        .method(method("get_point_count", &[], VariantType::Int, |object, _| {
            Ok(Variant::Int(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_point_count() as i64))
        }))
        .method(method("get_point_capacity", &[], VariantType::Int, |object, _| {
            Ok(Variant::Int(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_point_capacity() as i64))
        }))
        .method(method("reserve_space", &[("num_nodes", VariantType::Int)], VariantType::Nil, |object, args| {
            astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.reserve_space(id_arg(args, 0)).map_err(|e| format!("{e:?}"))?;
            Ok(Variant::Nil)
        }))
        .method(method("clear", &[], VariantType::Nil, |object, _| {
            astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.clear();
            Ok(Variant::Nil)
        }))
        .method(method_with_defaults(
            "get_closest_point",
            &[("to_position", VariantType::Vector2), ("include_disabled", VariantType::Bool)],
            &[Variant::Bool(false)],
            VariantType::Int,
            |object, args| {
                let pos = pos_arg::<P>(args, 0)?;
                let include = bool_arg(args, 1, false);
                Ok(Variant::Int(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_closest_point(pos, include)))
            },
        ))
        .method(method("get_closest_position_in_segment", &[("to_position", VariantType::Vector2)], VariantType::Vector2, |object, args| {
            let pos = pos_arg::<P>(args, 0)?;
            Ok(astar_of::<P>(object).map_err(|e| format!("{e:?}"))?.get_closest_position_in_segment(pos).to_variant())
        }))
        .method(method_with_defaults(
            "get_point_path",
            &[("from_id", VariantType::Int), ("to_id", VariantType::Int), ("allow_partial_path", VariantType::Bool)],
            &[Variant::Bool(false)],
            P::POINT_PATH_TYPE,
            |object, args| {
                let path = astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.get_point_path(id_arg(args, 0), id_arg(args, 1), bool_arg(args, 2, false)).map_err(|e| format!("{e:?}"))?;
                Ok(P::point_path_variant(path))
            },
        ))
        .method(method_with_defaults(
            "get_id_path",
            &[("from_id", VariantType::Int), ("to_id", VariantType::Int), ("allow_partial_path", VariantType::Bool)],
            &[Variant::Bool(false)],
            VariantType::PackedInt64Array,
            |object, args| {
                let path = astar_of_mut::<P>(object).map_err(|e| format!("{e:?}"))?.get_id_path(id_arg(args, 0), id_arg(args, 1), bool_arg(args, 2, false)).map_err(|e| format!("{e:?}"))?;
                Ok(P::id_path_variant(path))
            },
        ));
    register_class(builder).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_2d() -> std::sync::Arc<std::sync::Mutex<Object>> {
        init_astar_classes();
        class_db().instantiate("AStar2D").unwrap()
    }

    fn v2(x: f32, y: f32) -> Variant {
        Variant::Vector2(Vector2::new(x, y))
    }

    #[test]
    fn path_follows_connected_points() {
        let star = new_2d();
        let mut obj = star.lock().unwrap();
        for (id, x) in [(0, 0.0), (1, 1.0), (2, 2.0), (3, 3.0)] {
            obj.call("add_point", &[Variant::Int(id), v2(x, 0.0)]).unwrap();
        }
        obj.call("connect_points", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        obj.call("connect_points", &[Variant::Int(1), Variant::Int(2)]).unwrap();
        obj.call("connect_points", &[Variant::Int(2), Variant::Int(3)]).unwrap();
        let ids = obj.call("get_id_path", &[Variant::Int(0), Variant::Int(3)]).unwrap();
        let Variant::PackedInt64Array(ids) = ids else { panic!("expected packed ids") };
        assert_eq!(ids.0, vec![0, 1, 2, 3]);

        let points = obj.call("get_point_path", &[Variant::Int(0), Variant::Int(3)]).unwrap();
        let Variant::PackedVector2Array(points) = points else { panic!("expected packed points") };
        assert_eq!(points.0.len(), 4);
        assert_eq!(points.0[3], Vector2::new(3.0, 0.0));
    }

    #[test]
    fn shortest_path_wins() {
        let star = new_2d();
        let mut obj = star.lock().unwrap();
        // A direct detour through a far point costs more than the straight chain.
        for (id, pos) in [
            (0, (0.0, 0.0)),
            (1, (1.0, 0.0)),
            (2, (2.0, 0.0)),
            (3, (1.0, 10.0)),
        ] {
            obj.call("add_point", &[Variant::Int(id), v2(pos.0, pos.1)]).unwrap();
        }
        obj.call("connect_points", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        obj.call("connect_points", &[Variant::Int(1), Variant::Int(2)]).unwrap();
        obj.call("connect_points", &[Variant::Int(0), Variant::Int(3)]).unwrap();
        obj.call("connect_points", &[Variant::Int(3), Variant::Int(2)]).unwrap();
        let ids = obj.call("get_id_path", &[Variant::Int(0), Variant::Int(2)]).unwrap();
        let Variant::PackedInt64Array(ids) = ids else { panic!("expected packed ids") };
        assert_eq!(ids.0, vec![0, 1, 2]);
    }

    #[test]
    fn disabled_points_block_paths_and_partial_paths_help() {
        let star = new_2d();
        let mut obj = star.lock().unwrap();
        for id in 0..3 {
            obj.call("add_point", &[Variant::Int(id), v2(id as f32, 0.0)]).unwrap();
        }
        obj.call("connect_points", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        obj.call("connect_points", &[Variant::Int(1), Variant::Int(2)]).unwrap();
        obj.call("set_point_disabled", &[Variant::Int(2)]).unwrap();
        let none = obj.call("get_id_path", &[Variant::Int(0), Variant::Int(2)]).unwrap();
        let Variant::PackedInt64Array(none) = none else { panic!("expected packed ids") };
        assert!(none.0.is_empty());

        let partial = obj
            .call(
                "get_id_path",
                &[Variant::Int(0), Variant::Int(2), Variant::Bool(true)],
            )
            .unwrap();
        let Variant::PackedInt64Array(partial) = partial else { panic!("expected packed ids") };
        assert_eq!(partial.0, vec![0, 1]);
    }

    #[test]
    fn one_way_connections_respect_direction() {
        let star = new_2d();
        let mut obj = star.lock().unwrap();
        obj.call("add_point", &[Variant::Int(0), v2(0.0, 0.0)]).unwrap();
        obj.call("add_point", &[Variant::Int(1), v2(1.0, 0.0)]).unwrap();
        obj.call(
            "connect_points",
            &[Variant::Int(0), Variant::Int(1), Variant::Bool(false)],
        )
        .unwrap();
        assert_eq!(
            obj.call("are_points_connected", &[Variant::Int(0), Variant::Int(1)]).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            obj.call(
                "are_points_connected",
                &[Variant::Int(1), Variant::Int(0), Variant::Bool(false)]
            )
            .unwrap(),
            Variant::Bool(false)
        );
        let forward = obj.call("get_id_path", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        let Variant::PackedInt64Array(forward) = forward else { panic!("expected packed ids") };
        assert_eq!(forward.0, vec![0, 1]);
        let backward = obj.call("get_id_path", &[Variant::Int(1), Variant::Int(0)]).unwrap();
        let Variant::PackedInt64Array(backward) = backward else { panic!("expected packed ids") };
        assert!(backward.0.is_empty());
        obj.call("disconnect_points", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        assert_eq!(
            obj.call("are_points_connected", &[Variant::Int(0), Variant::Int(1)]).unwrap(),
            Variant::Bool(false)
        );
    }

    #[test]
    fn ids_are_reused_after_removal() {
        let star = new_2d();
        let mut obj = star.lock().unwrap();
        let first = obj.call("get_available_point_id", &[]).unwrap().as_int();
        assert_eq!(first, 0);
        obj.call("add_point", &[Variant::Int(first), v2(0.0, 0.0)]).unwrap();
        let next = obj.call("get_available_point_id", &[]).unwrap().as_int();
        assert_eq!(next, 1);
        obj.call("remove_point", &[Variant::Int(1)]).unwrap_err();
        obj.call("add_point", &[Variant::Int(1), v2(1.0, 0.0)]).unwrap();
        obj.call("remove_point", &[Variant::Int(1)]).unwrap();
        assert_eq!(obj.call("get_available_point_id", &[]).unwrap().as_int(), 1);
    }

    #[test]
    fn closest_point_and_segment_queries() {
        let star = new_2d();
        let mut obj = star.lock().unwrap();
        obj.call("add_point", &[Variant::Int(0), v2(0.0, 0.0)]).unwrap();
        obj.call("add_point", &[Variant::Int(1), v2(10.0, 0.0)]).unwrap();
        obj.call("connect_points", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        assert_eq!(
            obj.call("get_closest_point", &[v2(9.0, 0.0)]).unwrap(),
            Variant::Int(1)
        );
        assert_eq!(
            obj.call("get_closest_position_in_segment", &[v2(5.0, 4.0)]).unwrap(),
            v2(5.0, 0.0)
        );
    }

    #[test]
    fn a_star_3d_is_registered() {
        init_astar_classes();
        let star = class_db().instantiate("AStar3D").unwrap();
        let mut obj = star.lock().unwrap();
        obj.call("add_point", &[Variant::Int(0), Variant::Vector3(Vector3::new(0.0, 0.0, 0.0))])
            .unwrap();
        obj.call("add_point", &[Variant::Int(1), Variant::Vector3(Vector3::new(1.0, 2.0, 3.0))])
            .unwrap();
        obj.call("connect_points", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        let path = obj.call("get_id_path", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        let Variant::PackedInt64Array(path) = path else { panic!("expected packed ids") };
        assert_eq!(path.0, vec![0, 1]);
    }

    #[test]
    fn empty_arrays_for_unreachable_goals() {
        let star = new_2d();
        let mut obj = star.lock().unwrap();
        obj.call("add_point", &[Variant::Int(0), v2(0.0, 0.0)]).unwrap();
        obj.call("add_point", &[Variant::Int(1), v2(1.0, 0.0)]).unwrap();
        let path = obj.call("get_id_path", &[Variant::Int(0), Variant::Int(1)]).unwrap();
        assert_eq!(path, Variant::PackedInt64Array(crate::variant::PackedInt64Array::new()));
    }
}
