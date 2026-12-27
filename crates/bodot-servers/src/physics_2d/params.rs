//! Query parameter objects: `PhysicsShapeQueryParameters2D`,
//! `PhysicsRayQueryParameters2D` and `PhysicsPointQueryParameters2D`.
//!
//! The server methods accept either these objects or a plain `Dictionary` with
//! the same keys, exactly like upstream.

use super::real;
use bodot_core::math::{Transform2D, Vector2};
use bodot_core::object::Object;
use bodot_core::rid::Rid;
use bodot_core::string::GString;
use bodot_core::variant::{Array, Variant};

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

fn rid_list(value: &Variant) -> Vec<Rid> {
    match value {
        Variant::Array(array) => array
            .to_vec()
            .iter()
            .filter_map(|entry| match entry {
                Variant::Rid(rid) => Some(*rid),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn rids_to_variant(rids: &[Rid]) -> Variant {
    Variant::Array(Array::from_vec(
        rids.iter().map(|rid| Variant::Rid(*rid)).collect(),
    ))
}

#[derive(Clone, Debug)]
pub struct QueryParams {
    pub shape: Rid,
    pub transform: Transform2D,
    pub motion: Vector2,
    pub margin: real,
    pub mask: u32,
    pub exclude: Vec<Rid>,
    pub bodies: bool,
    pub areas: bool,
}

impl Default for QueryParams {
    fn default() -> Self {
        Self {
            shape: Rid::none(),
            transform: Transform2D::IDENTITY,
            motion: Vector2::ZERO,
            margin: 0.0,
            mask: u32::MAX,
            exclude: Vec::new(),
            bodies: true,
            areas: false,
        }
    }
}

impl QueryParams {
    pub fn to_dict(&self) -> Variant {
        let dict = bodot_core::variant::Dictionary::new();
        dict.insert(key("shape"), Variant::Rid(self.shape));
        dict.insert(key("transform"), Variant::Transform2D(self.transform));
        dict.insert(key("motion"), Variant::Vector2(self.motion));
        dict.insert(key("margin"), Variant::Float(self.margin as f64));
        dict.insert(key("collision_mask"), Variant::Int(self.mask as i64));
        dict.insert(key("exclude"), rids_to_variant(&self.exclude));
        dict.insert(key("collide_with_bodies"), Variant::Bool(self.bodies));
        dict.insert(key("collide_with_areas"), Variant::Bool(self.areas));
        Variant::Dictionary(dict)
    }
}

#[derive(Clone, Debug)]
pub struct RayQuery {
    pub from: Vector2,
    pub to: Vector2,
    pub mask: u32,
    pub exclude: Vec<Rid>,
    pub bodies: bool,
    pub areas: bool,
    pub hit_from_inside: bool,
}

impl Default for RayQuery {
    fn default() -> Self {
        Self {
            from: Vector2::ZERO,
            to: Vector2::ZERO,
            mask: u32::MAX,
            exclude: Vec::new(),
            bodies: true,
            areas: false,
            hit_from_inside: false,
        }
    }
}

impl RayQuery {
    pub fn to_dict(&self) -> Variant {
        let dict = bodot_core::variant::Dictionary::new();
        dict.insert(key("from"), Variant::Vector2(self.from));
        dict.insert(key("to"), Variant::Vector2(self.to));
        dict.insert(key("collision_mask"), Variant::Int(self.mask as i64));
        dict.insert(key("exclude"), rids_to_variant(&self.exclude));
        dict.insert(key("collide_with_bodies"), Variant::Bool(self.bodies));
        dict.insert(key("collide_with_areas"), Variant::Bool(self.areas));
        dict.insert(key("hit_from_inside"), Variant::Bool(self.hit_from_inside));
        Variant::Dictionary(dict)
    }
}

#[derive(Clone, Debug)]
pub struct PointQuery {
    pub position: Vector2,
    pub mask: u32,
    pub exclude: Vec<Rid>,
    pub bodies: bool,
    pub areas: bool,
    pub canvas_instance_id: i64,
}

impl Default for PointQuery {
    fn default() -> Self {
        Self {
            position: Vector2::ZERO,
            mask: u32::MAX,
            exclude: Vec::new(),
            bodies: true,
            areas: false,
            canvas_instance_id: 0,
        }
    }
}

impl PointQuery {
    pub fn to_dict(&self) -> Variant {
        let dict = bodot_core::variant::Dictionary::new();
        dict.insert(key("position"), Variant::Vector2(self.position));
        dict.insert(key("collision_mask"), Variant::Int(self.mask as i64));
        dict.insert(key("exclude"), rids_to_variant(&self.exclude));
        dict.insert(key("collide_with_bodies"), Variant::Bool(self.bodies));
        dict.insert(key("collide_with_areas"), Variant::Bool(self.areas));
        dict.insert(
            key("canvas_instance_id"),
            Variant::Int(self.canvas_instance_id),
        );
        Variant::Dictionary(dict)
    }
}

pub fn query_get_shape(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| Variant::Rid(q.shape))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_shape(object: &mut Object, value: Variant) {
    let rid = match value {
        Variant::Rid(rid) => rid,
        _ => Rid::none(),
    };
    if let Some(query) = object.state_mut::<QueryParams>() {
        query.shape = rid;
    }
}

pub fn query_get_transform(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| Variant::Transform2D(q.transform))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_transform(object: &mut Object, value: Variant) {
    if let Variant::Transform2D(transform) = value {
        if let Some(query) = object.state_mut::<QueryParams>() {
            query.transform = transform;
        }
    }
}

pub fn query_get_motion(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| Variant::Vector2(q.motion))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_motion(object: &mut Object, value: Variant) {
    if let Variant::Vector2(motion) = value {
        if let Some(query) = object.state_mut::<QueryParams>() {
            query.motion = motion;
        }
    }
}

pub fn query_get_margin(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| Variant::Float(q.margin as f64))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_margin(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<QueryParams>() {
        query.margin = value.as_float() as real;
    }
}

pub fn query_get_mask(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| Variant::Int(q.mask as i64))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_mask(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<QueryParams>() {
        query.mask = value.as_int() as u32;
    }
}

pub fn query_get_exclude(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| rids_to_variant(&q.exclude))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_exclude(object: &mut Object, value: Variant) {
    let exclude = rid_list(&value);
    if let Some(query) = object.state_mut::<QueryParams>() {
        query.exclude = exclude;
    }
}

pub fn query_get_bodies(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| Variant::Bool(q.bodies))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_bodies(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<QueryParams>() {
        query.bodies = value.as_bool();
    }
}

pub fn query_get_areas(object: &Object) -> Variant {
    object
        .state::<QueryParams>()
        .map(|q| Variant::Bool(q.areas))
        .unwrap_or(Variant::Nil)
}

pub fn query_set_areas(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<QueryParams>() {
        query.areas = value.as_bool();
    }
}

pub fn query_get_shape_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(object
        .state::<QueryParams>()
        .map(|q| Variant::Rid(q.shape))
        .unwrap_or(Variant::Nil))
}

pub fn ray_get_from(object: &Object) -> Variant {
    object
        .state::<RayQuery>()
        .map(|q| Variant::Vector2(q.from))
        .unwrap_or(Variant::Nil)
}

pub fn ray_set_from(object: &mut Object, value: Variant) {
    if let Variant::Vector2(from) = value {
        if let Some(query) = object.state_mut::<RayQuery>() {
            query.from = from;
        }
    }
}

pub fn ray_get_to(object: &Object) -> Variant {
    object
        .state::<RayQuery>()
        .map(|q| Variant::Vector2(q.to))
        .unwrap_or(Variant::Nil)
}

pub fn ray_set_to(object: &mut Object, value: Variant) {
    if let Variant::Vector2(to) = value {
        if let Some(query) = object.state_mut::<RayQuery>() {
            query.to = to;
        }
    }
}

pub fn ray_get_mask(object: &Object) -> Variant {
    object
        .state::<RayQuery>()
        .map(|q| Variant::Int(q.mask as i64))
        .unwrap_or(Variant::Nil)
}

pub fn ray_set_mask(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<RayQuery>() {
        query.mask = value.as_int() as u32;
    }
}

pub fn ray_get_exclude(object: &Object) -> Variant {
    object
        .state::<RayQuery>()
        .map(|q| rids_to_variant(&q.exclude))
        .unwrap_or(Variant::Nil)
}

pub fn ray_set_exclude(object: &mut Object, value: Variant) {
    let exclude = rid_list(&value);
    if let Some(query) = object.state_mut::<RayQuery>() {
        query.exclude = exclude;
    }
}

pub fn ray_get_bodies(object: &Object) -> Variant {
    object
        .state::<RayQuery>()
        .map(|q| Variant::Bool(q.bodies))
        .unwrap_or(Variant::Nil)
}

pub fn ray_set_bodies(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<RayQuery>() {
        query.bodies = value.as_bool();
    }
}

pub fn ray_get_areas(object: &Object) -> Variant {
    object
        .state::<RayQuery>()
        .map(|q| Variant::Bool(q.areas))
        .unwrap_or(Variant::Nil)
}

pub fn ray_set_areas(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<RayQuery>() {
        query.areas = value.as_bool();
    }
}

pub fn ray_get_inside(object: &Object) -> Variant {
    object
        .state::<RayQuery>()
        .map(|q| Variant::Bool(q.hit_from_inside))
        .unwrap_or(Variant::Nil)
}

pub fn ray_set_inside(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<RayQuery>() {
        query.hit_from_inside = value.as_bool();
    }
}

pub fn ray_create(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = match args.first() {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    let to = match args.get(1) {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    let Some(handle) = Object::new("PhysicsRayQueryParameters2D") else {
        return Err("PhysicsRayQueryParameters2D is not registered".to_string());
    };
    let id = {
        let mut query = handle.lock().unwrap();
        if let Some(state) = query.state_mut::<RayQuery>() {
            state.from = from;
            state.to = to;
        }
        query.get_instance_id()
    };
    Ok(Variant::Object(id.get_id()))
}

pub fn point_get_position(object: &Object) -> Variant {
    object
        .state::<PointQuery>()
        .map(|q| Variant::Vector2(q.position))
        .unwrap_or(Variant::Nil)
}

pub fn point_set_position(object: &mut Object, value: Variant) {
    if let Variant::Vector2(position) = value {
        if let Some(query) = object.state_mut::<PointQuery>() {
            query.position = position;
        }
    }
}

pub fn point_get_mask(object: &Object) -> Variant {
    object
        .state::<PointQuery>()
        .map(|q| Variant::Int(q.mask as i64))
        .unwrap_or(Variant::Nil)
}

pub fn point_set_mask(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<PointQuery>() {
        query.mask = value.as_int() as u32;
    }
}

pub fn point_get_exclude(object: &Object) -> Variant {
    object
        .state::<PointQuery>()
        .map(|q| rids_to_variant(&q.exclude))
        .unwrap_or(Variant::Nil)
}

pub fn point_set_exclude(object: &mut Object, value: Variant) {
    let exclude = rid_list(&value);
    if let Some(query) = object.state_mut::<PointQuery>() {
        query.exclude = exclude;
    }
}

pub fn point_get_bodies(object: &Object) -> Variant {
    object
        .state::<PointQuery>()
        .map(|q| Variant::Bool(q.bodies))
        .unwrap_or(Variant::Nil)
}

pub fn point_set_bodies(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<PointQuery>() {
        query.bodies = value.as_bool();
    }
}

pub fn point_get_areas(object: &Object) -> Variant {
    object
        .state::<PointQuery>()
        .map(|q| Variant::Bool(q.areas))
        .unwrap_or(Variant::Nil)
}

pub fn point_set_areas(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<PointQuery>() {
        query.areas = value.as_bool();
    }
}

pub fn point_get_canvas(object: &Object) -> Variant {
    object
        .state::<PointQuery>()
        .map(|q| Variant::Int(q.canvas_instance_id))
        .unwrap_or(Variant::Nil)
}

pub fn point_set_canvas(object: &mut Object, value: Variant) {
    if let Some(query) = object.state_mut::<PointQuery>() {
        query.canvas_instance_id = value.as_int();
    }
}
