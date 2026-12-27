//! `PhysicsTestMotionParameters2D` / `PhysicsTestMotionResult2D` and the shape
//! sweep behind `body_test_motion` and `PhysicsDirectSpaceState2D.cast_motion`.

use super::collide::collide;
use super::shape::aabb_for;
use super::*;
use bodot_core::math::Rect2;
use bodot_core::object::{ObjectDb, ObjectId};

#[derive(Clone, Debug)]
pub struct MotionParameters {
    pub from: Transform2D,
    pub motion: Vector2,
    pub margin: real,
    pub collide_separation_ray: bool,
    pub exclude_bodies: Vec<Rid>,
    pub exclude_objects: Vec<i64>,
    pub recovery_as_collision: bool,
    /// Set by `body_test_motion`; not exposed as a property.
    pub body: Rid,
}

impl Default for MotionParameters {
    fn default() -> Self {
        Self {
            from: Transform2D::IDENTITY,
            motion: Vector2::ZERO,
            margin: 0.08,
            collide_separation_ray: false,
            exclude_bodies: Vec::new(),
            exclude_objects: Vec::new(),
            recovery_as_collision: false,
            body: Rid::none(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MotionResult {
    pub collided: bool,
    pub travel: Vector2,
    pub remainder: Vector2,
    pub collision_point: Vector2,
    pub collision_normal: Vector2,
    pub collider_velocity: Vector2,
    pub collider_id: u64,
    pub collider_rid: Rid,
    pub collider_shape: i64,
    pub local_shape: i64,
    pub safe_fraction: real,
    pub unsafe_fraction: real,
    pub depth: real,
}

#[derive(Clone, Debug)]
pub struct SweepHit {
    pub safe: real,
    pub unsafe_fraction: real,
    pub point: Vector2,
    pub normal: Vector2,
    pub collider: Rid,
    pub collider_id: u64,
    pub collider_shape: i64,
    pub local_shape: i64,
    pub collider_velocity: Vector2,
    pub depth: real,
}

struct Candidate {
    rid: Rid,
    object_id: u64,
    aabb: Rect2,
    transform: Transform2D,
    velocity: Vector2,
    shapes: Vec<ShapeInstance>,
}

fn candidates(space: &Space, exclude_bodies: &[Rid], exclude_objects: &[i64]) -> Vec<Candidate> {
    let mut result = Vec::new();
    for rid in &space.bodies {
        if exclude_bodies.contains(rid) {
            continue;
        }
        let Some(body) = body_snapshot(*rid) else {
            continue;
        };
        if exclude_objects.contains(&(body.object_id as i64)) {
            continue;
        }
        let aabb = body.shapes.iter().fold(None::<Rect2>, |acc, instance| {
            let data = shape_data(instance.shape)?;
            let aabb = aabb_for(&data, body.transform * instance.transform);
            Some(match acc {
                Some(current) => current.merge(aabb),
                None => aabb,
            })
        });
        let Some(aabb) = aabb else {
            continue;
        };
        result.push(Candidate {
            rid: *rid,
            object_id: body.object_id,
            aabb,
            transform: body.transform,
            velocity: body.linear_velocity,
            shapes: body.shapes.clone(),
        });
    }
    for rid in &space.areas {
        if exclude_bodies.contains(rid) {
            continue;
        }
        let Some(area) = area_snapshot(*rid) else {
            continue;
        };
        if exclude_objects.contains(&(area.object_id as i64)) {
            continue;
        }
        let aabb = area.shapes.iter().fold(None::<Rect2>, |acc, instance| {
            let data = shape_data(instance.shape)?;
            let aabb = aabb_for(&data, area.transform * instance.transform);
            Some(match acc {
                Some(current) => current.merge(aabb),
                None => aabb,
            })
        });
        let Some(aabb) = aabb else {
            continue;
        };
        result.push(Candidate {
            rid: *rid,
            object_id: area.object_id,
            aabb,
            transform: area.transform,
            velocity: Vector2::ZERO,
            shapes: area.shapes.clone(),
        });
    }
    result
}

fn swept_bounds(shapes: &[ShapeInstance], from: Transform2D, motion: Vector2) -> Option<Rect2> {
    let mut bounds: Option<Rect2> = None;
    for instance in shapes {
        let Some(data) = shape_data(instance.shape) else {
            continue;
        };
        let start = aabb_for(&data, from * instance.transform);
        let end = aabb_for(&data, (from.translated(motion)) * instance.transform);
        let merged = start.merge(end);
        bounds = Some(match bounds {
            Some(current) => current.merge(merged),
            None => merged,
        });
    }
    bounds
}

/// First contact of `shapes` swept from `from` along `motion`, or `None`.
pub fn sweep(
    space: &Space,
    shapes: &[ShapeInstance],
    from: Transform2D,
    motion: Vector2,
    exclude_bodies: &[Rid],
    exclude_objects: &[i64],
) -> Option<SweepHit> {
    let bounds = swept_bounds(shapes, from, motion)?;
    let candidates = candidates(space, exclude_bodies, exclude_objects);
    let mut candidates: Vec<Candidate> = candidates
        .into_iter()
        .filter(|candidate| candidate.aabb.intersects(bounds, true))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|a, b| {
        a.aabb
            .position
            .distance_squared_to(bounds.position)
            .total_cmp(&b.aabb.position.distance_squared_to(bounds.position))
    });

    let test = |fraction: real| -> Option<SweepHit> {
        let transform = from.translated(motion * fraction);
        for candidate in &candidates {
            for (local_index, instance) in shapes.iter().enumerate() {
                if instance.disabled {
                    continue;
                }
                let Some(data) = shape_data(instance.shape) else {
                    continue;
                };
                let our_transform = transform * instance.transform;
                for (collider_index, other) in candidate.shapes.iter().enumerate() {
                    if other.disabled {
                        continue;
                    }
                    let Some(other_data) = shape_data(other.shape) else {
                        continue;
                    };
                    let other_transform = candidate.transform * other.transform;
                    if let Some(manifold) =
                        collide(&data, our_transform, &other_data, other_transform)
                    {
                        let contact = manifold.contacts.first()?;
                        return Some(SweepHit {
                            safe: fraction,
                            unsafe_fraction: fraction,
                            point: contact.point,
                            normal: manifold.normal,
                            collider: candidate.rid,
                            collider_id: candidate.object_id,
                            collider_shape: collider_index as i64,
                            local_shape: local_index as i64,
                            collider_velocity: candidate.velocity,
                            depth: contact.depth,
                        });
                    }
                }
            }
        }
        None
    };

    if let Some(hit) = test(0.0) {
        return Some(hit);
    }
    let steps = 24;
    let mut previous = 0.0;
    for step in 1..=steps {
        let fraction = step as real / steps as real;
        if let Some(mut hit) = test(fraction) {
            let mut low = previous;
            let mut high = fraction;
            for _ in 0..16 {
                let middle = (low + high) * 0.5;
                if test(middle).is_some() {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            if let Some(contact) = test(high) {
                hit = contact;
            }
            hit.safe = low;
            hit.unsafe_fraction = high;
            return Some(hit);
        }
        previous = fraction;
    }
    None
}

pub fn body_shapes(body: &Body) -> Vec<ShapeInstance> {
    body.shapes.clone()
}

pub fn m_body_test_motion(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let body_rid = rid_arg(args, 0);
    let Some(body) = body_snapshot(body_rid) else {
        return Ok(Variant::Bool(false));
    };
    let Some(space_rid) = body.space else {
        return Ok(Variant::Bool(false));
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Bool(false));
    };
    let parameters = match args.get(1) {
        Some(Variant::Object(id)) => ObjectDb::get(ObjectId::from_raw(*id)),
        _ => None,
    };
    let Some(parameters) = parameters else {
        return Err("body_test_motion: parameters object is invalid".to_string());
    };
    let parameters = parameters.lock().unwrap();
    let Some(mut params) = parameters.state::<MotionParameters>().cloned() else {
        return Err("body_test_motion: expected PhysicsTestMotionParameters2D".to_string());
    };
    params.body = body_rid;
    let mut exclude = params.exclude_bodies.clone();
    exclude.push(body_rid);
    let hit = sweep(
        &space,
        &body.shapes,
        params.from,
        params.motion,
        &exclude,
        &params.exclude_objects,
    );
    drop(parameters);

    if let Some(Variant::Object(id)) = args.get(2) {
        if let Some(result) = ObjectDb::get(ObjectId::from_raw(*id)) {
            let mut result = result.lock().unwrap();
            if let Some(slot) = result.state_mut::<MotionResult>() {
                *slot = hit
                    .as_ref()
                    .map(|hit| MotionResult {
                        collided: true,
                        travel: params.motion * hit.safe,
                        remainder: params.motion * (1.0 - hit.safe),
                        collision_point: hit.point,
                        collision_normal: hit.normal,
                        collider_velocity: hit.collider_velocity,
                        collider_id: hit.collider_id,
                        collider_rid: hit.collider,
                        collider_shape: hit.collider_shape,
                        local_shape: hit.local_shape,
                        safe_fraction: hit.safe,
                        unsafe_fraction: hit.unsafe_fraction,
                        depth: hit.depth,
                    })
                    .unwrap_or_else(|| MotionResult {
                        travel: params.motion,
                        safe_fraction: 1.0,
                        unsafe_fraction: 1.0,
                        ..MotionResult::default()
                    });
            }
        }
    }
    Ok(Variant::Bool(hit.is_some()))
}

pub fn param_get_from(object: &Object) -> Variant {
    object
        .state::<MotionParameters>()
        .map(|p| Variant::Transform2D(p.from))
        .unwrap_or(Variant::Nil)
}

pub fn param_set_from(object: &mut Object, value: Variant) {
    if let Variant::Transform2D(from) = value {
        if let Some(params) = object.state_mut::<MotionParameters>() {
            params.from = from;
        }
    }
}

pub fn param_get_motion(object: &Object) -> Variant {
    object
        .state::<MotionParameters>()
        .map(|p| Variant::Vector2(p.motion))
        .unwrap_or(Variant::Nil)
}

pub fn param_set_motion(object: &mut Object, value: Variant) {
    if let Variant::Vector2(motion) = value {
        if let Some(params) = object.state_mut::<MotionParameters>() {
            params.motion = motion;
        }
    }
}

pub fn param_get_margin(object: &Object) -> Variant {
    object
        .state::<MotionParameters>()
        .map(|p| Variant::Float(p.margin as f64))
        .unwrap_or(Variant::Nil)
}

pub fn param_set_margin(object: &mut Object, value: Variant) {
    if let Some(params) = object.state_mut::<MotionParameters>() {
        params.margin = value.as_float() as real;
    }
}

pub fn param_get_separation_ray(object: &Object) -> Variant {
    object
        .state::<MotionParameters>()
        .map(|p| Variant::Bool(p.collide_separation_ray))
        .unwrap_or(Variant::Nil)
}

pub fn param_set_separation_ray(object: &mut Object, value: Variant) {
    if let Some(params) = object.state_mut::<MotionParameters>() {
        params.collide_separation_ray = value.as_bool();
    }
}

pub fn param_get_recovery(object: &Object) -> Variant {
    object
        .state::<MotionParameters>()
        .map(|p| Variant::Bool(p.recovery_as_collision))
        .unwrap_or(Variant::Nil)
}

pub fn param_set_recovery(object: &mut Object, value: Variant) {
    if let Some(params) = object.state_mut::<MotionParameters>() {
        params.recovery_as_collision = value.as_bool();
    }
}

fn rid_array(values: &[Rid]) -> Variant {
    Variant::Array(bodot_core::variant::Array::from_vec(
        values.iter().map(|rid| Variant::Rid(*rid)).collect(),
    ))
}

fn int_array(values: &[i64]) -> Variant {
    Variant::Array(bodot_core::variant::Array::from_vec(
        values.iter().map(|value| Variant::Int(*value)).collect(),
    ))
}

pub fn param_get_exclude_bodies(object: &Object) -> Variant {
    object
        .state::<MotionParameters>()
        .map(|p| rid_array(&p.exclude_bodies))
        .unwrap_or(Variant::Nil)
}

pub fn param_set_exclude_bodies(object: &mut Object, value: Variant) {
    if let Variant::Array(array) = value {
        let rids: Vec<Rid> = array
            .to_vec()
            .iter()
            .filter_map(|entry| match entry {
                Variant::Rid(rid) => Some(*rid),
                _ => None,
            })
            .collect();
        if let Some(params) = object.state_mut::<MotionParameters>() {
            params.exclude_bodies = rids;
        }
    }
}

pub fn param_get_exclude_objects(object: &Object) -> Variant {
    object
        .state::<MotionParameters>()
        .map(|p| int_array(&p.exclude_objects))
        .unwrap_or(Variant::Nil)
}

pub fn param_set_exclude_objects(object: &mut Object, value: Variant) {
    if let Variant::Array(array) = value {
        let ids: Vec<i64> = array
            .to_vec()
            .iter()
            .filter_map(|entry| match entry {
                Variant::Int(id) => Some(*id),
                _ => None,
            })
            .collect();
        if let Some(params) = object.state_mut::<MotionParameters>() {
            params.exclude_objects = ids;
        }
    }
}

fn result_getter(
    object: &Object,
    get: impl Fn(&MotionResult) -> Variant,
) -> Result<Variant, String> {
    Ok(object
        .state::<MotionResult>()
        .map(get)
        .unwrap_or(Variant::Nil))
}

pub fn res_get_collider(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| {
        if r.collider_id != 0 {
            Variant::Object(r.collider_id)
        } else {
            Variant::Nil
        }
    })
}

pub fn res_get_collider_id(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Int(r.collider_id as i64))
}

pub fn res_get_collider_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Rid(r.collider_rid))
}

pub fn res_get_collider_shape(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Int(r.collider_shape))
}

pub fn res_get_collider_velocity(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Vector2(r.collider_velocity))
}

pub fn res_get_collision_depth(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Float(r.depth as f64))
}

pub fn res_get_local_shape(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Int(r.local_shape))
}

pub fn res_get_normal(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Vector2(r.collision_normal))
}

pub fn res_get_point(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Vector2(r.collision_point))
}

pub fn res_get_safe_fraction(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Float(r.safe_fraction as f64))
}

pub fn res_get_unsafe_fraction(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Float(r.unsafe_fraction as f64))
}

pub fn res_get_remainder(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Vector2(r.remainder))
}

pub fn res_get_travel(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    result_getter(object, |r| Variant::Vector2(r.travel))
}
