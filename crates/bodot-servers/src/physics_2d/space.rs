//! The per-space stepping loop, contact solver, area monitoring and queries.
//!
//! Mirrors `modules/godot_physics_2d/godot_step_2d.cpp` and
//! `modules/godot_physics_2d/godot_body_pair_2d.cpp`.

use super::collide::{collide, ray_cast};
use super::shape::aabb_for;
use super::*;
use bodot_core::math::Rect2;
use bodot_core::object::{ObjectDb, ObjectId};
use bodot_core::variant::Array;

/// State attached to a `PhysicsDirectSpaceState2D` object.
#[derive(Clone, Copy, Debug, Default)]
pub struct SpaceState {
    pub space: Rid,
}

/// State attached to a `PhysicsDirectBodyState2D` object.
#[derive(Clone, Copy, Debug, Default)]
pub struct BodyState {
    pub body: Rid,
    pub step: real,
}

pub fn step(delta: real) {
    if delta <= 0.0 {
        return;
    }
    let server = physics_server();
    let _guard = server.step_lock.lock().unwrap_or_else(|e| e.into_inner());
    if !server.active.load(Ordering::SeqCst) {
        return;
    }
    for space_rid in server.spaces.iter_live() {
        let Some(space) = space_snapshot(space_rid) else {
            continue;
        };
        if !space.active {
            continue;
        }
        step_space(space_rid, &space, delta);
    }
}

pub(crate) struct DynamicBody {
    pub(crate) rid: Rid,
    pub(crate) body: Body,
    pub(crate) inverse_mass: real,
    pub(crate) inverse_inertia: real,
    pub(crate) gravity: Vector2,
    pub(crate) linear_damp: real,
    pub(crate) angular_damp: real,
}

fn gravity_of(space: &Space, area: &Area) -> Vector2 {
    let magnitude = area.params[area_param::GRAVITY];
    let direction = if area.gravity_vector_value.length_squared() > 0.0 {
        area.gravity_vector_value.normalized()
    } else {
        space.gravity_vector
    };
    direction * magnitude
}

fn area_contains_body(area: &Area, body: &Body) -> bool {
    for area_shape in &area.shapes {
        if area_shape.disabled {
            continue;
        }
        let Some(area_data) = shape_data(area_shape.shape) else {
            continue;
        };
        let area_transform = area.transform * area_shape.transform;
        for body_shape in &body.shapes {
            if body_shape.disabled {
                continue;
            }
            let Some(body_data) = shape_data(body_shape.shape) else {
                continue;
            };
            let body_transform = body.transform * body_shape.transform;
            if collide(&area_data, area_transform, &body_data, body_transform).is_some() {
                return true;
            }
        }
    }
    false
}

fn step_space(space_rid: Rid, space: &Space, delta: real) {
    let server = physics_server();
    let mut bodies: Vec<DynamicBody> = Vec::new();
    let areas: Vec<Area> = space
        .areas
        .iter()
        .filter_map(|area_rid| area_snapshot(*area_rid))
        .collect();
    for rid in &space.bodies {
        let Some(body) = body_snapshot(*rid) else {
            continue;
        };
        let inverse_mass = body.inverse_mass();
        let inverse_inertia = body.inverse_inertia(&server.shapes);
        let scale = body.params[body_param::GRAVITY_SCALE];
        let mut gravity = space.gravity_vector * space.gravity_magnitude;
        let mut linear_damp = space.default_linear_damp;
        let mut angular_damp = space.default_angular_damp;
        let mut gravity_done = false;
        let mut linear_damp_done = false;
        let mut angular_damp_done = false;
        let mut areas: Vec<&Area> = areas
            .iter()
            .filter(|area| {
                (area.params[area_param::GRAVITY_OVERRIDE_MODE] as i64
                    != area_space_override::DISABLED
                    || area.params[area_param::LINEAR_DAMP_OVERRIDE_MODE] as i64
                        != area_space_override::DISABLED
                    || area.params[area_param::ANGULAR_DAMP_OVERRIDE_MODE] as i64
                        != area_space_override::DISABLED)
                    && area_contains_body(area, &body)
            })
            .collect();
        // Highest priority wins; equal priorities are applied in insertion order.
        areas.sort_by(|a, b| {
            a.params[area_param::PRIORITY]
                .partial_cmp(&b.params[area_param::PRIORITY])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for area in areas.into_iter().rev() {
            if !gravity_done {
                match area.params[area_param::GRAVITY_OVERRIDE_MODE] as i64 {
                    area_space_override::COMBINE => gravity += gravity_of(space, area),
                    area_space_override::COMBINE_REPLACE => {
                        gravity += gravity_of(space, area);
                        gravity_done = true;
                    }
                    area_space_override::REPLACE => {
                        gravity = gravity_of(space, area);
                        gravity_done = true;
                    }
                    area_space_override::REPLACE_COMBINE => {
                        gravity = gravity_of(space, area);
                    }
                    _ => {}
                }
            }
            if !linear_damp_done {
                match area.params[area_param::LINEAR_DAMP_OVERRIDE_MODE] as i64 {
                    area_space_override::COMBINE => {
                        linear_damp += area.params[area_param::LINEAR_DAMP];
                    }
                    area_space_override::COMBINE_REPLACE => {
                        linear_damp += area.params[area_param::LINEAR_DAMP];
                        linear_damp_done = true;
                    }
                    area_space_override::REPLACE => {
                        linear_damp = area.params[area_param::LINEAR_DAMP];
                        linear_damp_done = true;
                    }
                    area_space_override::REPLACE_COMBINE => {
                        linear_damp = area.params[area_param::LINEAR_DAMP];
                    }
                    _ => {}
                }
            }
            if !angular_damp_done {
                match area.params[area_param::ANGULAR_DAMP_OVERRIDE_MODE] as i64 {
                    area_space_override::COMBINE => {
                        angular_damp += area.params[area_param::ANGULAR_DAMP];
                    }
                    area_space_override::COMBINE_REPLACE => {
                        angular_damp += area.params[area_param::ANGULAR_DAMP];
                        angular_damp_done = true;
                    }
                    area_space_override::REPLACE => {
                        angular_damp = area.params[area_param::ANGULAR_DAMP];
                        angular_damp_done = true;
                    }
                    area_space_override::REPLACE_COMBINE => {
                        angular_damp = area.params[area_param::ANGULAR_DAMP];
                    }
                    _ => {}
                }
            }
            if gravity_done && linear_damp_done && angular_damp_done {
                break;
            }
        }
        gravity *= scale;
        linear_damp = if body.params[body_param::LINEAR_DAMP_MODE] as i64 == body_damp_mode::REPLACE
        {
            body.params[body_param::LINEAR_DAMP]
        } else {
            linear_damp + body.params[body_param::LINEAR_DAMP]
        };
        angular_damp =
            if body.params[body_param::ANGULAR_DAMP_MODE] as i64 == body_damp_mode::REPLACE {
                body.params[body_param::ANGULAR_DAMP]
            } else {
                angular_damp + body.params[body_param::ANGULAR_DAMP]
            };
        let inverse_inertia = if body.lock_rotation {
            0.0
        } else {
            inverse_inertia
        };
        bodies.push(DynamicBody {
            rid: *rid,
            body,
            inverse_mass,
            inverse_inertia,
            gravity,
            linear_damp,
            angular_damp,
        });
    }

    for entry in &mut bodies {
        if let Some(callback) = entry.body.force_integration_callback.clone() {
            if let Some(id) = state_object(entry.rid) {
                invoke(&callback, &[Variant::Object(id)]);
            }
            entry.body.applied_force = Vector2::ZERO;
            entry.body.applied_torque = 0.0;
            continue;
        }
        if entry.body.mode != body_mode::RIGID
            || entry.body.sleeping
            || entry.body.omit_force_integration
        {
            entry.body.applied_force = Vector2::ZERO;
            entry.body.applied_torque = 0.0;
            continue;
        }
        let mass = entry.body.params[body_param::MASS].max(0.0001);
        let force = entry.gravity * mass + entry.body.constant_force + entry.body.applied_force;
        entry.body.linear_velocity *= (1.0 - entry.linear_damp * delta).max(0.0);
        entry.body.angular_velocity *= (1.0 - entry.angular_damp * delta).max(0.0);
        entry.body.linear_velocity += force / mass * delta;
        let torque = entry.body.constant_torque + entry.body.applied_torque;
        entry.body.angular_velocity += torque * entry.inverse_inertia * delta;
        entry.body.applied_force = Vector2::ZERO;
        entry.body.applied_torque = 0.0;
    }

    let joint_list: Vec<joints::Joint> = physics_server()
        .joints
        .iter_live()
        .into_iter()
        .filter_map(|rid| physics_server().joints.with(rid, |joint| joint.clone()))
        .filter(|joint| {
            bodies.iter().any(|entry| entry.rid == joint.body_a)
                && bodies.iter().any(|entry| entry.rid == joint.body_b)
        })
        .collect();

    let aabbs: Vec<Rect2> = bodies.iter().map(|entry| body_aabb(&entry.body)).collect();
    let mut order: Vec<usize> = (0..bodies.len()).collect();
    order.sort_by(|a, b| aabbs[*a].position.x.total_cmp(&aabbs[*b].position.x));

    let mut contacts: Vec<ContactPoint> = Vec::new();
    for position in 0..order.len() {
        let a = order[position];
        let aabb_a = aabbs[a];
        for b in order.iter().skip(position + 1).copied() {
            if aabbs[b].position.x > aabb_a.position.x + aabb_a.size.x {
                break;
            }
            if !aabbs[b].intersects(aabb_a, true) {
                continue;
            }
            let first = &bodies[a];
            let second = &bodies[b];
            if !first.body.is_dynamic() && !second.body.is_dynamic() {
                continue;
            }
            if first.body.exceptions.contains(&second.rid.get_id())
                || second.body.exceptions.contains(&first.rid.get_id())
            {
                continue;
            }
            if !collision_mask_matches(
                first.body.layer,
                first.body.mask,
                second.body.layer,
                second.body.mask,
            ) {
                continue;
            }
            if joint_list.iter().any(|joint| {
                joint.disabled_collisions
                    && ((joint.body_a == first.rid && joint.body_b == second.rid)
                        || (joint.body_a == second.rid && joint.body_b == first.rid))
            }) {
                continue;
            }
            collect_pair_contacts(&mut contacts, a, b, first, second, space, delta);
        }
    }

    solve(&mut bodies, &mut contacts, space);
    joints::solve(&mut bodies, &joint_list, delta);

    for entry in &mut bodies {
        entry.body.contacts.clear();
    }
    let mut recorded: Vec<(usize, BodyContact)> = Vec::new();
    for contact in &contacts {
        let a = &bodies[contact.a];
        let b = &bodies[contact.b];
        if a.body.max_contacts <= 0 && b.body.max_contacts <= 0 {
            continue;
        }
        let impulse = contact.normal * contact.normal_impulse
            + contact.normal.orthogonal() * contact.tangent_impulse;
        if a.body.max_contacts > 0 {
            recorded.push((
                contact.a,
                BodyContact {
                    collider_id: b.body.object_id,
                    collider_rid: b.rid,
                    position: contact.point,
                    collider_position: contact.point,
                    normal: -contact.normal,
                    impulse: -impulse,
                    local_shape: contact.a_shape as i64,
                    collider_shape: contact.b_shape as i64,
                    collider_velocity: b.body.linear_velocity,
                },
            ));
        }
        if b.body.max_contacts > 0 {
            recorded.push((
                contact.b,
                BodyContact {
                    collider_id: a.body.object_id,
                    collider_rid: a.rid,
                    position: contact.point,
                    collider_position: contact.point,
                    normal: contact.normal,
                    impulse,
                    local_shape: contact.b_shape as i64,
                    collider_shape: contact.a_shape as i64,
                    collider_velocity: a.body.linear_velocity,
                },
            ));
        }
    }
    for (index, contact) in recorded {
        bodies[index].body.contacts.push(contact);
    }

    for entry in &mut bodies {
        if entry.body.max_contacts > 0 {
            let cap = entry.body.max_contacts as usize;
            entry.body.contacts.truncate(cap);
        }
        if entry.body.mode == body_mode::KINEMATIC {
            if entry.body.lock_rotation {
                entry.body.angular_velocity = 0.0;
            }
            let origin = entry.body.transform.get_origin() + entry.body.linear_velocity * delta;
            let rotation =
                entry.body.transform.get_rotation() + entry.body.angular_velocity * delta;
            entry.body.transform = Transform2D::new(rotation, origin);
            continue;
        }
        if entry.body.mode != body_mode::RIGID || entry.body.sleeping {
            continue;
        }
        if entry.body.ccd != ccd_mode::DISABLED {
            let motion = entry.body.linear_velocity * delta;
            if motion.length_squared() > 1.0e-8 {
                if let Some(hit) = motion::sweep(
                    space,
                    &entry.body.shapes,
                    entry.body.transform,
                    motion,
                    &[entry.rid],
                    &[],
                ) {
                    if hit.safe < 1.0 {
                        entry.body.transform = entry.body.transform.translated(motion * hit.safe);
                        let normal_velocity = entry.body.linear_velocity.dot(hit.normal);
                        if normal_velocity < 0.0 {
                            entry.body.linear_velocity -= hit.normal * normal_velocity;
                        }
                        continue;
                    }
                }
            }
        }
        if entry.body.lock_rotation {
            entry.body.angular_velocity = 0.0;
        }
        let origin = entry.body.transform.get_origin() + entry.body.linear_velocity * delta;
        let rotation = entry.body.transform.get_rotation() + entry.body.angular_velocity * delta;
        entry.body.transform = Transform2D::new(rotation, origin);
        let linear = entry.body.linear_velocity.length();
        let angular = entry.body.angular_velocity.abs();
        if entry.body.can_sleep
            && linear < space.params[space_param::BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD]
            && angular < space.params[space_param::BODY_ANGULAR_VELOCITY_SLEEP_THRESHOLD]
        {
            entry.body.sleep_timer += delta;
            if entry.body.sleep_timer > space.params[space_param::BODY_TIME_TO_SLEEP] {
                entry.body.sleeping = true;
                entry.body.linear_velocity = Vector2::ZERO;
                entry.body.angular_velocity = 0.0;
            }
        } else {
            entry.body.sleep_timer = 0.0;
        }
    }

    let sync_callbacks: Vec<(Rid, Callable)> = bodies
        .iter()
        .filter_map(|entry| {
            entry
                .body
                .state_sync_callback
                .clone()
                .map(|callback| (entry.rid, callback))
        })
        .collect();
    for entry in bodies {
        set_body(entry.rid, entry.body);
    }
    for (rid, callback) in sync_callbacks {
        if let Some(id) = state_object(rid) {
            invoke(&callback, &[Variant::Object(id)]);
        }
    }

    update_areas(space);
    physics_server().spaces.with_mut(space_rid, |slot| {
        slot.steps += 1;
        slot.last_contacts = contacts.len();
    });
}

fn update_areas(space: &Space) {
    for area_rid in &space.areas {
        let Some(area) = area_snapshot(*area_rid) else {
            continue;
        };
        let mut body_overlaps: Vec<(Rid, i64, i64)> = Vec::new();
        for body_rid in &space.bodies {
            let Some(body) = body_snapshot(*body_rid) else {
                continue;
            };
            if !collision_mask_matches(area.layer, area.mask, body.layer, body.mask) {
                continue;
            }
            for (area_shape_index, area_shape) in area.shapes.iter().enumerate() {
                if area_shape.disabled {
                    continue;
                }
                let Some(area_data) = shape_data(area_shape.shape) else {
                    continue;
                };
                let area_transform = area.transform * area_shape.transform;
                for (body_shape_index, body_shape) in body.shapes.iter().enumerate() {
                    if body_shape.disabled {
                        continue;
                    }
                    let Some(body_data) = shape_data(body_shape.shape) else {
                        continue;
                    };
                    let body_transform = body.transform * body_shape.transform;
                    if collide(&area_data, area_transform, &body_data, body_transform).is_some() {
                        body_overlaps.push((
                            *body_rid,
                            area_shape_index as i64,
                            body_shape_index as i64,
                        ));
                        break;
                    }
                }
            }
        }
        for overlap in &body_overlaps {
            if !area.previous_bodies.contains(overlap) {
                emit_monitor(&area, area_body_status::ADDED, *overlap);
            }
        }
        for previous in &area.previous_bodies {
            if !body_overlaps.contains(previous) {
                emit_monitor(&area, area_body_status::REMOVED, *previous);
            }
        }

        let mut area_overlaps: Vec<(Rid, i64, i64)> = Vec::new();
        for other_rid in &space.areas {
            if other_rid == area_rid {
                continue;
            }
            let Some(other) = area_snapshot(*other_rid) else {
                continue;
            };
            if !other.monitorable
                || !collision_mask_matches(area.layer, area.mask, other.layer, other.mask)
            {
                continue;
            }
            'outer: for (i, shape) in area.shapes.iter().enumerate() {
                let Some(data) = shape_data(shape.shape) else {
                    continue;
                };
                let transform = area.transform * shape.transform;
                for (j, other_shape) in other.shapes.iter().enumerate() {
                    let Some(other_data) = shape_data(other_shape.shape) else {
                        continue;
                    };
                    let other_transform = other.transform * other_shape.transform;
                    if collide(&data, transform, &other_data, other_transform).is_some() {
                        area_overlaps.push((*other_rid, i as i64, j as i64));
                        break 'outer;
                    }
                }
            }
        }
        for overlap in &area_overlaps {
            if !area.previous_areas.contains(overlap) {
                emit_area_monitor(&area, area_body_status::ADDED, *overlap);
            }
        }
        for previous in &area.previous_areas {
            if !area_overlaps.contains(previous) {
                emit_area_monitor(&area, area_body_status::REMOVED, *previous);
            }
        }
        physics_server().areas.with_mut(*area_rid, |slot| {
            slot.previous_bodies = body_overlaps;
            slot.previous_areas = area_overlaps;
        });
    }
}

fn collision_mask_matches(a_layer: u32, a_mask: u32, b_layer: u32, b_mask: u32) -> bool {
    (a_layer & b_mask) != 0 || (b_layer & a_mask) != 0
}

fn body_aabb(body: &Body) -> Rect2 {
    let mut result: Option<Rect2> = None;
    for instance in &body.shapes {
        if instance.disabled {
            continue;
        }
        if let Some(data) = shape_data(instance.shape) {
            let aabb = aabb_for(&data, body.transform * instance.transform);
            result = Some(match result {
                Some(current) => current.merge(aabb),
                None => aabb,
            });
        }
    }
    result.unwrap_or_else(|| Rect2::new(body.transform.get_origin(), Vector2::ZERO))
}

struct ContactPoint {
    a: usize,
    b: usize,
    a_shape: usize,
    b_shape: usize,
    point: Vector2,
    normal: Vector2,
    normal_mass: real,
    tangent_mass: real,
    bias: real,
    restitution: real,
    friction: real,
    normal_impulse: real,
    tangent_impulse: real,
}

fn collect_pair_contacts(
    contacts: &mut Vec<ContactPoint>,
    a_index: usize,
    b_index: usize,
    a: &DynamicBody,
    b: &DynamicBody,
    space: &Space,
    delta: real,
) {
    for (a_shape_index, a_shape) in a.body.shapes.iter().enumerate() {
        if a_shape.disabled {
            continue;
        }
        let Some(a_data) = shape_data(a_shape.shape) else {
            continue;
        };
        let a_transform = a.body.transform * a_shape.transform;
        let a_aabb = aabb_for(&a_data, a_transform);
        for (b_shape_index, b_shape) in b.body.shapes.iter().enumerate() {
            if b_shape.disabled {
                continue;
            }
            let Some(b_data) = shape_data(b_shape.shape) else {
                continue;
            };
            let b_transform = b.body.transform * b_shape.transform;
            if !a_aabb.intersects(aabb_for(&b_data, b_transform), true) {
                continue;
            }
            let Some(manifold) = collide(&a_data, a_transform, &b_data, b_transform) else {
                continue;
            };
            if a_shape.one_way {
                let up = a_transform
                    .basis_xform(Vector2::new(0.0, -1.0))
                    .normalized();
                if manifold.normal.dot(up) <= 0.0 {
                    continue;
                }
            }
            if b_shape.one_way {
                let up = b_transform
                    .basis_xform(Vector2::new(0.0, -1.0))
                    .normalized();
                if (-manifold.normal).dot(up) <= 0.0 {
                    continue;
                }
            }
            let friction = a.body.params[body_param::FRICTION]
                .abs()
                .min(b.body.params[body_param::FRICTION].abs());
            let bounce = (a.body.params[body_param::BOUNCE] + b.body.params[body_param::BOUNCE])
                .clamp(0.0, 1.0);
            for contact in manifold.contacts {
                let ra = contact.point - a.body.transform.get_origin();
                let rb = contact.point - b.body.transform.get_origin();
                let rn_a = ra.cross(manifold.normal);
                let rn_b = rb.cross(manifold.normal);
                let normal_k = a.inverse_mass
                    + b.inverse_mass
                    + a.inverse_inertia * rn_a * rn_a
                    + b.inverse_inertia * rn_b * rn_b;
                if normal_k <= 0.0 {
                    continue;
                }
                let tangent = manifold.normal.orthogonal();
                let rt_a = ra.cross(tangent);
                let rt_b = rb.cross(tangent);
                let tangent_k = a.inverse_mass
                    + b.inverse_mass
                    + a.inverse_inertia * rt_a * rt_a
                    + b.inverse_inertia * rt_b * rt_b;
                let relative = velocity_at(b, rb) - velocity_at(a, ra);
                let normal_velocity = relative.dot(manifold.normal);
                let restitution = if normal_velocity < -1.0 {
                    -bounce * normal_velocity
                } else {
                    0.0
                };
                let slop = space.params[space_param::CONTACT_MAX_ALLOWED_PENETRATION];
                let bias = (space.params[space_param::CONTACT_DEFAULT_BIAS]
                    * (contact.depth - slop).max(0.0)
                    / delta)
                    .min(10.0);
                contacts.push(ContactPoint {
                    a: a_index,
                    b: b_index,
                    a_shape: a_shape_index,
                    b_shape: b_shape_index,
                    point: contact.point,
                    normal: manifold.normal,
                    normal_mass: 1.0 / normal_k,
                    tangent_mass: if tangent_k > 0.0 {
                        1.0 / tangent_k
                    } else {
                        0.0
                    },
                    bias,
                    restitution,
                    friction,
                    normal_impulse: 0.0,
                    tangent_impulse: 0.0,
                });
            }
        }
    }
}

fn velocity_at(body: &DynamicBody, r: Vector2) -> Vector2 {
    body.body.linear_velocity
        + Vector2::new(
            -body.body.angular_velocity * r.y,
            body.body.angular_velocity * r.x,
        )
}

fn apply_impulse(body: &mut DynamicBody, impulse: Vector2, r: Vector2) {
    body.body.linear_velocity += impulse * body.inverse_mass;
    body.body.angular_velocity += r.cross(impulse) * body.inverse_inertia;
}

fn solve(bodies: &mut [DynamicBody], contacts: &mut [ContactPoint], space: &Space) {
    for contact in contacts.iter() {
        let a_awake = !bodies[contact.a].body.sleeping;
        let b_awake = !bodies[contact.b].body.sleeping;
        if a_awake != b_awake {
            let moving = if a_awake {
                bodies[contact.a].body.linear_velocity.length()
            } else {
                bodies[contact.b].body.linear_velocity.length()
            };
            if moving > 0.1 {
                bodies[contact.a].body.wake_up();
                bodies[contact.b].body.wake_up();
            }
        }
    }
    let iterations = space.params[space_param::SOLVER_ITERATIONS].max(1.0) as usize;
    for _ in 0..iterations {
        for contact in contacts.iter_mut() {
            let (a_index, b_index) = (contact.a, contact.b);
            let ra = contact.point - bodies[a_index].body.transform.get_origin();
            let rb = contact.point - bodies[b_index].body.transform.get_origin();
            let relative = velocity_at(&bodies[b_index], rb) - velocity_at(&bodies[a_index], ra);
            let normal_velocity = relative.dot(contact.normal);
            let lambda =
                (contact.restitution + contact.bias - normal_velocity) * contact.normal_mass;
            let new_impulse = (contact.normal_impulse + lambda).max(0.0);
            let delta_impulse = new_impulse - contact.normal_impulse;
            contact.normal_impulse = new_impulse;
            let impulse = contact.normal * delta_impulse;
            apply_impulse(&mut bodies[b_index], impulse, rb);
            apply_impulse(&mut bodies[a_index], -impulse, ra);

            let tangent = contact.normal.orthogonal();
            let relative = velocity_at(&bodies[b_index], rb) - velocity_at(&bodies[a_index], ra);
            let tangent_velocity = relative.dot(tangent);
            let limit = contact.friction * contact.normal_impulse;
            let new_tangent = (contact.tangent_impulse - tangent_velocity * contact.tangent_mass)
                .clamp(-limit, limit);
            let delta_tangent = new_tangent - contact.tangent_impulse;
            contact.tangent_impulse = new_tangent;
            let impulse = tangent * delta_tangent;
            apply_impulse(&mut bodies[b_index], impulse, rb);
            apply_impulse(&mut bodies[a_index], -impulse, ra);
        }
    }
}

fn emit_monitor(area: &Area, status: i64, overlap: (Rid, i64, i64)) {
    let Some(callback) = &area.monitor_callback else {
        return;
    };
    let (body, area_shape, body_shape) = overlap;
    let args = [
        Variant::Int(status),
        Variant::Int(area.object_id as i64),
        Variant::Int(area_shape),
        Variant::Int(body_shape),
        Variant::Rid(body),
    ];
    invoke(callback, &args);
}

fn emit_area_monitor(area: &Area, status: i64, overlap: (Rid, i64, i64)) {
    let Some(callback) = &area.area_monitor_callback else {
        return;
    };
    let (other, area_shape, other_shape) = overlap;
    let args = [
        Variant::Int(status),
        Variant::Int(area.object_id as i64),
        Variant::Int(area_shape),
        Variant::Int(other_shape),
        Variant::Rid(other),
    ];
    invoke(callback, &args);
}

fn invoke(callable: &Callable, args: &[Variant]) {
    match callable {
        Callable::Custom(_) => {
            let _ = callable.call(args);
        }
        Callable::Object { object, method } => {
            if let Some(handle) = ObjectDb::get(ObjectId::from_raw(*object)) {
                if let Ok(mut target) = handle.lock() {
                    let _ = target.call(method.as_str(), args);
                }
            }
        }
        Callable::Invalid => {}
    }
}

fn state_object(rid: Rid) -> Option<u64> {
    let handle = Object::new("PhysicsDirectBodyState2D")?;
    let id = {
        let mut state = handle.lock().unwrap();
        state.add_state(BodyState {
            body: rid,
            step: 1.0 / 60.0,
        });
        state.get_instance_id().get_id()
    };
    Some(id)
}

fn new_state_object(class: &str, space: Rid) -> Result<Variant, String> {
    let Some(handle) = Object::new(class) else {
        return Ok(Variant::Object(0));
    };
    let id = {
        let mut state = handle.lock().unwrap();
        state.add_state(SpaceState { space });
        state.get_instance_id()
    };
    Ok(Variant::Object(id.get_id()))
}

pub fn m_space_get_direct_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let space = rid_arg(args, 0);
    if !physics_server().spaces.contains(space) {
        return Ok(Variant::Object(0));
    }
    new_state_object("PhysicsDirectSpaceState2D", space)
}

pub fn m_body_get_direct_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let body = rid_arg(args, 0);
    if !physics_server().bodies.contains(body) {
        return Ok(Variant::Object(0));
    }
    let Some(handle) = Object::new("PhysicsDirectBodyState2D") else {
        return Ok(Variant::Object(0));
    };
    let id = {
        let mut state = handle.lock().unwrap();
        state.add_state(BodyState {
            body,
            step: 1.0 / 60.0,
        });
        state.get_instance_id()
    };
    Ok(Variant::Object(id.get_id()))
}

fn space_of(object: &Object) -> Option<Rid> {
    object.state::<SpaceState>().map(|state| state.space)
}

fn dict_get(dict: &Dictionary, name: &str) -> Option<Variant> {
    dict.get(&Variant::String(GString::from_utf8(name)))
}

fn query_mask(dict: &Dictionary) -> u32 {
    dict_get(dict, "collision_mask")
        .map(|v| v.as_int() as u32)
        .unwrap_or(u32::MAX)
}

fn query_exclude(dict: &Dictionary) -> Vec<Rid> {
    match dict_get(dict, "exclude") {
        Some(Variant::Array(array)) => array
            .to_vec()
            .iter()
            .filter_map(|v| match v {
                Variant::Rid(rid) => Some(*rid),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn query_flag(dict: &Dictionary, name: &str, default: bool) -> bool {
    dict_get(dict, name).map(|v| v.as_bool()).unwrap_or(default)
}

fn hit_dictionary(rid: Rid, object_id: u64, shape: usize) -> Dictionary {
    let dict = Dictionary::new();
    dict.insert(key("rid"), Variant::Rid(rid));
    dict.insert(key("collider_id"), Variant::Int(object_id as i64));
    dict.insert(
        key("collider"),
        if object_id != 0 {
            Variant::Object(object_id)
        } else {
            Variant::Nil
        },
    );
    dict.insert(key("shape"), Variant::Int(shape as i64));
    dict
}

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

pub fn m_intersect_ray(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let empty = Variant::Dictionary(Dictionary::new());
    let Some(space_rid) = space_of(object) else {
        return Ok(empty);
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(empty);
    };
    let dict = match args.first() {
        Some(Variant::Dictionary(dict)) => dict.clone(),
        _ => Dictionary::new(),
    };
    let from = match dict_get(&dict, "from") {
        Some(Variant::Vector2(v)) => v,
        _ => return Ok(empty),
    };
    let to = match dict_get(&dict, "to") {
        Some(Variant::Vector2(v)) => v,
        _ => return Ok(empty),
    };
    let mask = query_mask(&dict);
    let exclude = query_exclude(&dict);
    let with_bodies = query_flag(&dict, "collide_with_bodies", true);
    let with_areas = query_flag(&dict, "collide_with_areas", false);
    let hit_from_inside = query_flag(&dict, "hit_from_inside", false);
    let mut best: Option<(real, Rid, u64, usize, Vector2)> = None;
    let mut consider =
        |rid: Rid, object_id: u64, layer: u32, shapes: &[ShapeInstance], base: Transform2D| {
            if layer & mask == 0 || exclude.contains(&rid) {
                return;
            }
            for (index, instance) in shapes.iter().enumerate() {
                if instance.disabled {
                    continue;
                }
                let Some(data) = shape_data(instance.shape) else {
                    continue;
                };
                let transform = base * instance.transform;
                if hit_from_inside && data.contains_point(transform.affine_inverse() * from) {
                    if best.map(|(t, _, _, _, _)| t > 0.0).unwrap_or(true) {
                        best = Some((0.0, rid, object_id, index, -(to - from).normalized()));
                    }
                    continue;
                }
                if let Some((t, normal)) = ray_cast(&data, transform, from, to) {
                    if best.map(|(bt, _, _, _, _)| t < bt).unwrap_or(true) {
                        best = Some((t, rid, object_id, index, normal));
                    }
                }
            }
        };
    if with_bodies {
        for body_rid in &space.bodies {
            let Some(body) = body_snapshot(*body_rid) else {
                continue;
            };
            consider(
                *body_rid,
                body.object_id,
                body.layer,
                &body.shapes,
                body.transform,
            );
        }
    }
    if with_areas {
        for area_rid in &space.areas {
            let Some(area) = area_snapshot(*area_rid) else {
                continue;
            };
            consider(
                *area_rid,
                area.object_id,
                area.layer,
                &area.shapes,
                area.transform,
            );
        }
    }
    let Some((t, rid, object_id, shape, normal)) = best else {
        return Ok(empty);
    };
    let result = hit_dictionary(rid, object_id, shape);
    result.insert(key("normal"), Variant::Vector2(normal));
    result.insert(key("position"), Variant::Vector2(from + (to - from) * t));
    Ok(Variant::Dictionary(result))
}

pub fn m_intersect_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let results = Array::new();
    let Some(space_rid) = space_of(object) else {
        return Ok(Variant::Array(results));
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Array(results));
    };
    let dict = match args.first() {
        Some(Variant::Dictionary(dict)) => dict.clone(),
        _ => Dictionary::new(),
    };
    let position = match dict_get(&dict, "position") {
        Some(Variant::Vector2(v)) => v,
        _ => return Ok(Variant::Array(results)),
    };
    let mask = query_mask(&dict);
    let exclude = query_exclude(&dict);
    let with_bodies = query_flag(&dict, "collide_with_bodies", true);
    let with_areas = query_flag(&dict, "collide_with_areas", false);
    let collect =
        |rid: Rid, object_id: u64, layer: u32, shapes: &[ShapeInstance], base: Transform2D| {
            if layer & mask == 0 || exclude.contains(&rid) {
                return;
            }
            for (index, instance) in shapes.iter().enumerate() {
                if instance.disabled {
                    continue;
                }
                let Some(data) = shape_data(instance.shape) else {
                    continue;
                };
                let transform = base * instance.transform;
                if data.contains_point(transform.affine_inverse() * position) {
                    results.push_back(Variant::Dictionary(hit_dictionary(rid, object_id, index)));
                    return;
                }
            }
        };
    if with_bodies {
        for body_rid in &space.bodies {
            let Some(body) = body_snapshot(*body_rid) else {
                continue;
            };
            collect(
                *body_rid,
                body.object_id,
                body.layer,
                &body.shapes,
                body.transform,
            );
        }
    }
    if with_areas {
        for area_rid in &space.areas {
            let Some(area) = area_snapshot(*area_rid) else {
                continue;
            };
            collect(
                *area_rid,
                area.object_id,
                area.layer,
                &area.shapes,
                area.transform,
            );
        }
    }
    Ok(Variant::Array(results))
}

pub fn m_intersect_shape(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let results = Array::new();
    let Some(space_rid) = space_of(object) else {
        return Ok(Variant::Array(results));
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Array(results));
    };
    let dict = match args.first() {
        Some(Variant::Dictionary(dict)) => dict.clone(),
        _ => Dictionary::new(),
    };
    let shape_rid = match dict_get(&dict, "shape") {
        Some(Variant::Rid(rid)) => rid,
        _ => return Ok(Variant::Array(results)),
    };
    let Some(shape) = shape_data(shape_rid) else {
        return Ok(Variant::Array(results));
    };
    let transform = match dict_get(&dict, "transform") {
        Some(Variant::Transform2D(t)) => t,
        _ => Transform2D::IDENTITY,
    };
    let mask = query_mask(&dict);
    let exclude = query_exclude(&dict);
    let with_bodies = query_flag(&dict, "collide_with_bodies", true);
    let with_areas = query_flag(&dict, "collide_with_areas", false);
    let max_results = args.get(1).map(|v| v.as_int()).unwrap_or(32).max(1) as usize;
    let collect =
        |rid: Rid, object_id: u64, layer: u32, shapes: &[ShapeInstance], base: Transform2D| {
            if layer & mask == 0 || exclude.contains(&rid) {
                return;
            }
            for (index, instance) in shapes.iter().enumerate() {
                if instance.disabled {
                    continue;
                }
                let Some(data) = shape_data(instance.shape) else {
                    continue;
                };
                let other = base * instance.transform;
                if collide(&shape, transform, &data, other).is_some() {
                    results.push_back(Variant::Dictionary(hit_dictionary(rid, object_id, index)));
                    return;
                }
            }
        };
    if with_bodies {
        for body_rid in &space.bodies {
            if results.size() >= max_results {
                break;
            }
            let Some(body) = body_snapshot(*body_rid) else {
                continue;
            };
            collect(
                *body_rid,
                body.object_id,
                body.layer,
                &body.shapes,
                body.transform,
            );
        }
    }
    if with_areas {
        for area_rid in &space.areas {
            if results.size() >= max_results {
                break;
            }
            let Some(area) = area_snapshot(*area_rid) else {
                continue;
            };
            collect(
                *area_rid,
                area.object_id,
                area.layer,
                &area.shapes,
                area.transform,
            );
        }
    }
    Ok(Variant::Array(results))
}

pub fn m_get_rest_info(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let empty = Variant::Dictionary(Dictionary::new());
    let Some(space_rid) = space_of(object) else {
        return Ok(empty);
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(empty);
    };
    let dict = match args.first() {
        Some(Variant::Dictionary(dict)) => dict.clone(),
        _ => Dictionary::new(),
    };
    let shape_rid = match dict_get(&dict, "shape") {
        Some(Variant::Rid(rid)) => rid,
        _ => return Ok(empty),
    };
    let Some(shape) = shape_data(shape_rid) else {
        return Ok(empty);
    };
    let transform = match dict_get(&dict, "transform") {
        Some(Variant::Transform2D(t)) => t,
        _ => Transform2D::IDENTITY,
    };
    let mask = query_mask(&dict);
    let mut best: Option<(real, Rid, u64, usize, Vector2, Vector2)> = None;
    for body_rid in &space.bodies {
        let Some(body) = body_snapshot(*body_rid) else {
            continue;
        };
        if body.layer & mask == 0 {
            continue;
        }
        for (index, instance) in body.shapes.iter().enumerate() {
            if instance.disabled {
                continue;
            }
            let Some(data) = shape_data(instance.shape) else {
                continue;
            };
            let other = body.transform * instance.transform;
            if let Some(manifold) = collide(&shape, transform, &data, other) {
                for contact in manifold.contacts {
                    if best
                        .map(|(depth, _, _, _, _, _)| contact.depth > depth)
                        .unwrap_or(true)
                    {
                        best = Some((
                            contact.depth,
                            *body_rid,
                            body.object_id,
                            index,
                            manifold.normal,
                            contact.point,
                        ));
                    }
                }
            }
        }
    }
    let Some((depth, rid, object_id, shape_index, normal, point)) = best else {
        return Ok(empty);
    };
    let result = hit_dictionary(rid, object_id, shape_index);
    result.insert(key("normal"), Variant::Vector2(normal));
    result.insert(key("point"), Variant::Vector2(point));
    result.insert(key("linear_velocity"), Variant::Vector2(Vector2::ZERO));
    result.insert(key("collider_velocity"), Variant::Vector2(Vector2::ZERO));
    result.insert(key("distance"), Variant::Float(depth as f64));
    Ok(Variant::Dictionary(result))
}

fn body_of(object: &Object) -> Option<Rid> {
    object.state::<BodyState>().map(|state| state.body)
}

fn body_mut<R>(object: &mut Object, f: impl FnOnce(&mut Body) -> R) -> Option<R> {
    let rid = body_of(object)?;
    physics_server().bodies.with_mut(rid, f)
}

pub fn m_state_get_transform(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(body_mut(object, |body| Variant::Transform2D(body.transform)).unwrap_or(Variant::Nil))
}

pub fn m_state_set_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Transform2D(transform)) = args.first() {
        body_mut(object, |body| body.transform = *transform);
    }
    Ok(Variant::Nil)
}

pub fn m_state_get_linear_velocity(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(body_mut(object, |body| Variant::Vector2(body.linear_velocity)).unwrap_or(Variant::Nil))
}

pub fn m_state_set_linear_velocity(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    if let Some(Variant::Vector2(velocity)) = args.first() {
        body_mut(object, |body| {
            body.linear_velocity = *velocity;
            body.wake_up();
        });
    }
    Ok(Variant::Nil)
}

pub fn m_state_get_angular_velocity(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(
        body_mut(object, |body| Variant::Float(body.angular_velocity as f64))
            .unwrap_or(Variant::Nil),
    )
}

pub fn m_state_set_angular_velocity(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    if let Some(value) = args.first() {
        let angular = value.as_float() as real;
        body_mut(object, |body| {
            body.angular_velocity = angular;
            body.wake_up();
        });
    }
    Ok(Variant::Nil)
}

pub fn m_state_inverse_mass(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(body_mut(object, |body| Variant::Float(body.inverse_mass() as f64)).unwrap_or(Variant::Nil))
}

pub fn m_state_inverse_inertia(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let shapes = &physics_server().shapes;
    Ok(body_mut(object, |body| {
        Variant::Float(body.inverse_inertia(shapes) as f64)
    })
    .unwrap_or(Variant::Nil))
}

pub fn m_state_center_of_mass(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(
        body_mut(object, |body| Variant::Vector2(body.transform.get_origin()))
            .unwrap_or(Variant::Nil),
    )
}

pub fn m_state_space_state(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(space) = body_mut(object, |body| body.space).flatten() else {
        return Ok(Variant::Object(0));
    };
    new_state_object("PhysicsDirectSpaceState2D", space)
}

pub fn m_state_apply_central_impulse(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    if let Some(Variant::Vector2(impulse)) = args.first() {
        body_mut(object, |body| {
            if body.mode == body_mode::RIGID {
                body.linear_velocity += *impulse * body.inverse_mass();
                body.wake_up();
            }
        });
    }
    Ok(Variant::Nil)
}

pub fn m_state_apply_impulse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let impulse = match args.first() {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    let position = match args.get(1) {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    let shapes = &physics_server().shapes;
    body_mut(object, |body| {
        if body.mode == body_mode::RIGID {
            body.linear_velocity += impulse * body.inverse_mass();
            let center = body.transform.get_origin();
            body.angular_velocity +=
                (position - center).cross(impulse) * body.inverse_inertia(shapes);
            body.wake_up();
        }
    });
    Ok(Variant::Nil)
}

pub fn m_state_apply_torque_impulse(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let impulse = args.first().map(|v| v.as_float() as real).unwrap_or(0.0);
    let shapes = &physics_server().shapes;
    body_mut(object, |body| {
        if body.mode == body_mode::RIGID {
            body.angular_velocity += impulse * body.inverse_inertia(shapes);
            body.wake_up();
        }
    });
    Ok(Variant::Nil)
}

pub fn m_state_contact_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        body_of(object)
            .and_then(|rid| {
                physics_server()
                    .bodies
                    .with(rid, |body| body.contacts.len() as i64)
            })
            .unwrap_or(0),
    ))
}

// ---------------------------------------------------------------- direct body

fn state_contact(object: &Object, args: &[Variant]) -> Option<BodyContact> {
    let index = args.first().map(|v| v.as_int()).unwrap_or(0).max(0) as usize;
    let rid = body_of(object)?;
    physics_server()
        .bodies
        .with(rid, |body| body.contacts.get(index).cloned())
        .flatten()
}

pub fn state_get_transform(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Transform2D(body.transform))
        .unwrap_or(Variant::Nil)
}

pub fn state_set_transform(object: &mut Object, value: Variant) {
    if let Variant::Transform2D(transform) = value {
        body_mut(object, |body| body.transform = transform);
    }
}

pub fn state_get_linear_velocity(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Vector2(body.linear_velocity))
        .unwrap_or(Variant::Nil)
}

pub fn state_set_linear_velocity(object: &mut Object, value: Variant) {
    if let Variant::Vector2(velocity) = value {
        body_mut(object, |body| {
            body.linear_velocity = velocity;
            body.wake_up();
        });
    }
}

pub fn state_get_angular_velocity(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Float(body.angular_velocity as f64))
        .unwrap_or(Variant::Nil)
}

pub fn state_set_angular_velocity(object: &mut Object, value: Variant) {
    let angular = value.as_float() as real;
    body_mut(object, |body| {
        body.angular_velocity = angular;
        body.wake_up();
    });
}

pub fn state_get_sleeping(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Bool(body.sleeping))
        .unwrap_or(Variant::Nil)
}

pub fn state_set_sleeping(object: &mut Object, value: Variant) {
    let sleeping = value.as_bool();
    body_mut(object, |body| {
        body.sleeping = sleeping;
        if sleeping {
            body.linear_velocity = Vector2::ZERO;
            body.angular_velocity = 0.0;
        } else {
            body.wake_up();
        }
    });
}

pub fn state_get_layer(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Int(body.layer as i64))
        .unwrap_or(Variant::Nil)
}

pub fn state_set_layer(object: &mut Object, value: Variant) {
    let layer = value.as_int() as u32;
    body_mut(object, |body| body.layer = layer);
}

pub fn state_get_mask(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Int(body.mask as i64))
        .unwrap_or(Variant::Nil)
}

pub fn state_set_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int() as u32;
    body_mut(object, |body| body.mask = mask);
}

pub fn state_get_inverse_mass(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Float(body.inverse_mass() as f64))
        .unwrap_or(Variant::Nil)
}

pub fn state_get_inverse_inertia(object: &Object) -> Variant {
    let shapes = &physics_server().shapes;
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Float(body.inverse_inertia(shapes) as f64))
        .unwrap_or(Variant::Nil)
}

pub fn state_get_center_of_mass(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Vector2(body.transform.get_origin()))
        .unwrap_or(Variant::Nil)
}

pub fn state_get_center_of_mass_local(_object: &Object) -> Variant {
    Variant::Vector2(Vector2::ZERO)
}

pub fn state_get_total_gravity(object: &Object) -> Variant {
    let Some(body) = body_of(object).and_then(body_snapshot) else {
        return Variant::Nil;
    };
    let Some(space) = body.space.and_then(space_snapshot) else {
        return Variant::Vector2(Vector2::ZERO);
    };
    Variant::Vector2(
        space.gravity_vector * space.gravity_magnitude * body.params[body_param::GRAVITY_SCALE],
    )
}

pub fn state_get_total_linear_damp(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Float(body.params[body_param::LINEAR_DAMP] as f64))
        .unwrap_or(Variant::Nil)
}

pub fn state_get_total_angular_damp(object: &Object) -> Variant {
    body_of(object)
        .and_then(body_snapshot)
        .map(|body| Variant::Float(body.params[body_param::ANGULAR_DAMP] as f64))
        .unwrap_or(Variant::Nil)
}

pub fn state_get_step(object: &Object) -> Variant {
    object
        .state::<BodyState>()
        .map(|state| Variant::Float(state.step as f64))
        .unwrap_or(Variant::Float(1.0 / 60.0))
}

pub fn m_state_add_constant_force(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let force = match args.first() {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    body_mut(object, |body| {
        body.constant_force += force;
        body.wake_up();
    });
    Ok(Variant::Nil)
}

pub fn m_state_add_constant_torque(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let torque = args.first().map(|v| v.as_float() as real).unwrap_or(0.0);
    body_mut(object, |body| {
        body.constant_torque += torque;
        body.wake_up();
    });
    Ok(Variant::Nil)
}

pub fn m_state_set_constant_force(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let force = match args.first() {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    body_mut(object, |body| {
        body.constant_force = force;
        body.wake_up();
    });
    Ok(Variant::Nil)
}

pub fn m_state_get_constant_force(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(body_mut(object, |body| Variant::Vector2(body.constant_force)).unwrap_or(Variant::Nil))
}

pub fn m_state_set_constant_torque(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let torque = args.first().map(|v| v.as_float() as real).unwrap_or(0.0);
    body_mut(object, |body| {
        body.constant_torque = torque;
        body.wake_up();
    });
    Ok(Variant::Nil)
}

pub fn m_state_get_constant_torque(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(
        body_mut(object, |body| Variant::Float(body.constant_torque as f64))
            .unwrap_or(Variant::Nil),
    )
}

pub fn m_state_apply_force(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let force = match args.first() {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    let position = match args.get(1) {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    body_mut(object, |body| {
        body.applied_force += force;
        let center = body.transform.get_origin();
        body.applied_torque += (position - center).cross(force);
        body.wake_up();
    });
    Ok(Variant::Nil)
}

pub fn m_state_apply_central_force(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let force = match args.first() {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    body_mut(object, |body| {
        body.applied_force += force;
        body.wake_up();
    });
    Ok(Variant::Nil)
}

pub fn m_state_apply_torque(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let torque = args.first().map(|v| v.as_float() as real).unwrap_or(0.0);
    body_mut(object, |body| {
        body.applied_torque += torque;
        body.wake_up();
    });
    Ok(Variant::Nil)
}

pub fn m_state_integrate_forces(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

pub fn m_state_contact_collider(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(state_contact(object, args)
        .filter(|contact| contact.collider_id != 0)
        .map(|contact| Variant::Object(contact.collider_id))
        .unwrap_or(Variant::Nil))
}

pub fn m_state_contact_collider_id(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_contact(object, args)
            .map(|contact| contact.collider_id as i64)
            .unwrap_or(0),
    ))
}

pub fn m_state_contact_collider_object(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    m_state_contact_collider(object, args)
}

pub fn m_state_contact_collider_position(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let Some(contact) = state_contact(object, args) else {
        return Ok(Variant::Vector2(Vector2::ZERO));
    };
    let position = body_snapshot(contact.collider_rid)
        .map(|body| body.transform.affine_inverse() * contact.position)
        .unwrap_or(contact.position);
    Ok(Variant::Vector2(position))
}

pub fn m_state_contact_collider_shape(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_contact(object, args)
            .map(|contact| contact.collider_shape)
            .unwrap_or(0),
    ))
}

pub fn m_state_contact_collider_velocity(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Vector2(
        state_contact(object, args)
            .map(|contact| contact.collider_velocity)
            .unwrap_or(Vector2::ZERO),
    ))
}

pub fn m_state_contact_local_normal(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let Some(contact) = state_contact(object, args) else {
        return Ok(Variant::Vector2(Vector2::ZERO));
    };
    let normal = body_of(object)
        .and_then(body_snapshot)
        .map(|body| body.transform.basis_xform(contact.normal))
        .unwrap_or(contact.normal);
    Ok(Variant::Vector2(normal))
}

pub fn m_state_contact_local_position(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let Some(contact) = state_contact(object, args) else {
        return Ok(Variant::Vector2(Vector2::ZERO));
    };
    let position = body_of(object)
        .and_then(body_snapshot)
        .map(|body| body.transform.affine_inverse() * contact.position)
        .unwrap_or(contact.position);
    Ok(Variant::Vector2(position))
}

pub fn m_state_contact_local_shape(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        state_contact(object, args)
            .map(|contact| contact.local_shape)
            .unwrap_or(0),
    ))
}

pub fn m_state_contact_local_velocity(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let Some(contact) = state_contact(object, args) else {
        return Ok(Variant::Vector2(Vector2::ZERO));
    };
    let velocity = body_of(object)
        .and_then(body_snapshot)
        .map(|body| {
            let r = contact.position - body.transform.get_origin();
            body.linear_velocity
                + Vector2::new(-body.angular_velocity * r.y, body.angular_velocity * r.x)
        })
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(velocity))
}

pub fn m_state_contact_impulse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2(
        state_contact(object, args)
            .map(|contact| contact.impulse)
            .unwrap_or(Vector2::ZERO),
    ))
}

pub fn m_state_velocity_at_local_position(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let local = match args.first() {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    };
    let velocity = body_of(object)
        .and_then(body_snapshot)
        .map(|body| {
            let r = body.transform.basis_xform(local);
            body.linear_velocity
                + Vector2::new(-body.angular_velocity * r.y, body.angular_velocity * r.x)
        })
        .unwrap_or(Vector2::ZERO);
    Ok(Variant::Vector2(velocity))
}

// --------------------------------------------------------------- space state

fn query_shape(dict: &Dictionary) -> Option<(ShapeData, Transform2D)> {
    let rid = match dict_get(dict, "shape") {
        Some(Variant::Rid(rid)) => rid,
        _ => return None,
    };
    let transform = match dict_get(dict, "transform") {
        Some(Variant::Transform2D(transform)) => transform,
        _ => Transform2D::IDENTITY,
    };
    Some((shape_data(rid)?, transform))
}

fn query_motion(dict: &Dictionary) -> Vector2 {
    match dict_get(dict, "motion") {
        Some(Variant::Vector2(motion)) => motion,
        _ => Vector2::ZERO,
    }
}

pub fn m_cast_motion(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let result = Array::new();
    result.push_back(Variant::Float(1.0));
    result.push_back(Variant::Float(1.0));
    let Some(space_rid) = space_of(object) else {
        return Ok(Variant::Array(result));
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Array(result));
    };
    let dict = match args.first() {
        Some(Variant::Dictionary(dict)) => dict.clone(),
        _ => Dictionary::new(),
    };
    let Some((shape, transform)) = query_shape(&dict) else {
        return Ok(Variant::Array(result));
    };
    let scratch = physics_server().shapes.allocate(shape);
    let shapes = [ShapeInstance {
        shape: scratch,
        ..ShapeInstance::default()
    }];
    let hit = motion::sweep(
        &space,
        &shapes,
        transform,
        query_motion(&dict),
        &query_exclude(&dict),
        &[],
    );
    physics_server().shapes.free(scratch);
    if let Some(hit) = hit {
        result.set(0, Variant::Float(hit.safe as f64));
        result.set(1, Variant::Float(hit.unsafe_fraction as f64));
    }
    Ok(Variant::Array(result))
}

pub fn m_collide_shape(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let results = Array::new();
    let Some(space_rid) = space_of(object) else {
        return Ok(Variant::Array(results));
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Array(results));
    };
    let dict = match args.first() {
        Some(Variant::Dictionary(dict)) => dict.clone(),
        _ => Dictionary::new(),
    };
    let Some((shape, transform)) = query_shape(&dict) else {
        return Ok(Variant::Array(results));
    };
    let mask = query_mask(&dict);
    let exclude = query_exclude(&dict);
    let max_results = args.get(1).map(|v| v.as_int()).unwrap_or(32).max(1) as usize;
    let with_bodies = query_flag(&dict, "collide_with_bodies", true);
    let with_areas = query_flag(&dict, "collide_with_areas", false);
    let collect = |rid: Rid, layer: u32, shapes: &[ShapeInstance], base: Transform2D| {
        if layer & mask == 0 || exclude.contains(&rid) {
            return;
        }
        for instance in shapes {
            if instance.disabled {
                continue;
            }
            let Some(data) = shape_data(instance.shape) else {
                continue;
            };
            let other = base * instance.transform;
            if let Some(manifold) = collide(&shape, transform, &data, other) {
                for contact in manifold.contacts {
                    let mut pair = bodot_core::variant::PackedVector2Array::new();
                    pair.push_back(contact.point);
                    pair.push_back(contact.point - manifold.normal * contact.depth);
                    results.push_back(Variant::PackedVector2Array(pair));
                    if results.size() >= max_results {
                        return;
                    }
                }
            }
        }
    };
    if with_bodies {
        for body_rid in &space.bodies {
            let Some(body) = body_snapshot(*body_rid) else {
                continue;
            };
            collect(*body_rid, body.layer, &body.shapes, body.transform);
            if results.size() >= max_results {
                break;
            }
        }
    }
    if with_areas {
        for area_rid in &space.areas {
            let Some(area) = area_snapshot(*area_rid) else {
                continue;
            };
            collect(*area_rid, area.layer, &area.shapes, area.transform);
            if results.size() >= max_results {
                break;
            }
        }
    }
    Ok(Variant::Array(results))
}

fn copy_dictionary(source: &Dictionary, target: &Dictionary) -> bool {
    if source.is_empty() {
        return false;
    }
    for (key, value) in source.entries() {
        target.insert(key, value);
    }
    true
}

fn copy_into_array(source: &Array, target: &Array, max_results: usize) -> i64 {
    let mut copied: i64 = 0;
    for index in 0..source.size() {
        if copied as usize >= max_results {
            break;
        }
        if let Some(value) = source.get(index) {
            target.push_back(value);
            copied += 1;
        }
    }
    copied
}

pub fn m_intersect_ray_into(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let hit = m_intersect_ray(object, &args[..1.min(args.len())])?;
    let Some(Variant::Dictionary(target)) = args.get(1) else {
        return Ok(Variant::Bool(false));
    };
    match hit {
        Variant::Dictionary(source) => Ok(Variant::Bool(copy_dictionary(&source, target))),
        _ => Ok(Variant::Bool(false)),
    }
}

pub fn m_intersect_point_into(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let found = m_intersect_point(object, &args[..1.min(args.len())])?;
    let Some(Variant::Array(target)) = args.get(1) else {
        return Ok(Variant::Int(0));
    };
    let Variant::Array(found) = found else {
        return Ok(Variant::Int(0));
    };
    let max_results = args.get(2).map(|v| v.as_int()).unwrap_or(32).max(1) as usize;
    Ok(Variant::Int(copy_into_array(&found, target, max_results)))
}

pub fn m_intersect_shape_into(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let found = m_intersect_shape(object, &args[..1.min(args.len())])?;
    let Some(Variant::Array(target)) = args.get(1) else {
        return Ok(Variant::Int(0));
    };
    let Variant::Array(found) = found else {
        return Ok(Variant::Int(0));
    };
    let max_results = args.get(2).map(|v| v.as_int()).unwrap_or(32).max(1) as usize;
    Ok(Variant::Int(copy_into_array(&found, target, max_results)))
}

pub fn m_collide_shape_into(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let found = m_collide_shape(object, &args[..1.min(args.len())])?;
    let Some(Variant::Array(target)) = args.get(1) else {
        return Ok(Variant::Int(0));
    };
    let Variant::Array(found) = found else {
        return Ok(Variant::Int(0));
    };
    let max_results = args.get(2).map(|v| v.as_int()).unwrap_or(32).max(1) as usize;
    Ok(Variant::Int(copy_into_array(&found, target, max_results)))
}

pub fn m_get_rest_info_into(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let info = m_get_rest_info(object, &args[..1.min(args.len())])?;
    let Some(Variant::Dictionary(target)) = args.get(1) else {
        return Ok(Variant::Bool(false));
    };
    match info {
        Variant::Dictionary(source) => Ok(Variant::Bool(copy_dictionary(&source, target))),
        _ => Ok(Variant::Bool(false)),
    }
}

pub fn m_cast_motion_into(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let fractions = m_cast_motion(object, &args[..1.min(args.len())])?;
    let Some(Variant::Array(target)) = args.get(1) else {
        return Ok(Variant::Int(0));
    };
    let Variant::Array(fractions) = fractions else {
        return Ok(Variant::Int(0));
    };
    target.clear();
    let mut copied = 0;
    for index in 0..fractions.size() {
        if let Some(value) = fractions.get(index) {
            target.push_back(value);
            copied += 1;
        }
    }
    Ok(Variant::Int(copied))
}
