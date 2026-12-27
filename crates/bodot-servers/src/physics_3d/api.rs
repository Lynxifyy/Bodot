//! Direct (non-`Object`) access to the 3D physics server.
//!
//! Scene nodes must not create `PhysicsServer3D` objects while they hold an
//! object lock: `Object::new` takes the class-database lock, which deadlocks
//! when a property setter is already running under it. These helpers touch the
//! server structures directly, the same way the 2D nodes do.

use super::shape::{shape_type, ShapeData3D};
use super::{
    area_param, body_mode, body_param, body_snapshot, physics_server_3d, space_snapshot,
    ShapeInstance3D,
};
use bodot_core::math::{Basis, Transform3D, Vector3};
use bodot_core::rid::Rid;
use bodot_core::variant::Callable;

/// Creates a shape of `type_id` with default data.
pub fn shape_create(type_id: i64) -> Rid {
    let data = match type_id {
        shape_type::BOX => ShapeData3D::Box { size: Vector3::ONE },
        shape_type::CAPSULE => ShapeData3D::Capsule {
            radius: 0.5,
            height: 2.0,
        },
        shape_type::CYLINDER => ShapeData3D::Cylinder {
            radius: 0.5,
            height: 2.0,
        },
        shape_type::CONVEX_POLYGON => ShapeData3D::ConvexPolygon { points: Vec::new() },
        shape_type::CONCAVE_POLYGON => ShapeData3D::ConcavePolygon { faces: Vec::new() },
        shape_type::WORLD_BOUNDARY => ShapeData3D::WorldBoundary {
            plane: bodot_core::math::Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0),
        },
        shape_type::SEPARATION_RAY => ShapeData3D::SeparationRay {
            length: 1.0,
            slide_on_slope: false,
        },
        _ => ShapeData3D::Sphere { radius: 0.5 },
    };
    physics_server_3d().shapes.allocate(data)
}

/// Replaces a shape's geometry.
pub fn shape_set_data(rid: Rid, data: ShapeData3D) {
    physics_server_3d()
        .shapes
        .with_mut(rid, |slot| *slot = data);
}

/// Creates a body attached to `space`.
pub fn body_create(space: Rid, mode: i64) -> Rid {
    let server = physics_server_3d();
    let rid = server.bodies.allocate(super::Body3D::default());
    server.bodies.with_mut(rid, |body| {
        body.mode = mode;
        body.space = Some(space);
    });
    server
        .spaces
        .with_mut(space, |space| space.bodies.push(rid));
    rid
}

/// Detaches and frees a body.
pub fn body_free(rid: Rid) {
    let server = physics_server_3d();
    let space = body_snapshot(rid).and_then(|body| body.space);
    if let Some(space) = space {
        server
            .spaces
            .with_mut(space, |space| space.bodies.retain(|id| *id != rid));
    }
    server.bodies.free(rid);
}

/// Creates an area attached to `space`.
pub fn area_create(space: Rid) -> Rid {
    let server = physics_server_3d();
    let rid = server.areas.allocate(super::Area3D::default());
    server.areas.with_mut(rid, |area| area.space = Some(space));
    server.spaces.with_mut(space, |space| space.areas.push(rid));
    rid
}

/// Detaches and frees an area.
pub fn area_free(rid: Rid) {
    let server = physics_server_3d();
    let space = super::area_snapshot(rid).and_then(|area| area.space);
    if let Some(space) = space {
        server
            .spaces
            .with_mut(space, |space| space.areas.retain(|id| *id != rid));
    }
    server.areas.free(rid);
}

pub fn body_set_transform(rid: Rid, transform: Transform3D) {
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.transform = transform);
}

pub fn body_get_transform(rid: Rid) -> Transform3D {
    body_snapshot(rid)
        .map(|body| body.transform)
        .unwrap_or(Transform3D::IDENTITY)
}

pub fn body_set_linear_velocity(rid: Rid, velocity: Vector3) {
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.linear_velocity = velocity;
        body.wake_up();
    });
}

pub fn body_get_linear_velocity(rid: Rid) -> Vector3 {
    body_snapshot(rid)
        .map(|body| body.linear_velocity)
        .unwrap_or(Vector3::ZERO)
}

pub fn body_set_angular_velocity(rid: Rid, velocity: Vector3) {
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.angular_velocity = velocity;
        body.wake_up();
    });
}

pub fn body_get_angular_velocity(rid: Rid) -> Vector3 {
    body_snapshot(rid)
        .map(|body| body.angular_velocity)
        .unwrap_or(Vector3::ZERO)
}

pub fn body_set_sleeping(rid: Rid, sleeping: bool) {
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.sleeping = sleeping;
        if sleeping {
            body.linear_velocity = Vector3::ZERO;
            body.angular_velocity = Vector3::ZERO;
        }
        body.sleep_timer = 0.0;
    });
}

pub fn body_is_sleeping(rid: Rid) -> bool {
    body_snapshot(rid)
        .map(|body| body.sleeping)
        .unwrap_or(false)
}

pub fn body_set_mode(rid: Rid, mode: i64) {
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.mode = mode);
}

pub fn body_set_collision_layer(rid: Rid, layer: u32) {
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.layer = layer);
}

pub fn body_set_collision_mask(rid: Rid, mask: u32) {
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.mask = mask);
}

pub fn body_set_object_id(rid: Rid, object_id: u64) {
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.object_id = object_id);
}

pub fn body_clear_shapes(rid: Rid) {
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.shapes.clear());
}

pub fn body_add_shape(rid: Rid, shape: Rid, transform: Transform3D) {
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.shapes.push(ShapeInstance3D {
            shape,
            transform,
            disabled: false,
        })
    });
}

pub fn body_get_mass(rid: Rid) -> f32 {
    body_snapshot(rid)
        .map(|body| body.params[body_param::MASS])
        .unwrap_or(1.0)
}

pub fn body_set_mass(rid: Rid, mass: f32) {
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.params[body_param::MASS] = mass.max(0.0);
    });
}

pub fn area_set_transform(rid: Rid, transform: Transform3D) {
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.transform = transform);
}

pub fn area_set_object_id(rid: Rid, object_id: u64) {
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.object_id = object_id);
}

/// Installs (or clears) the node methods that receive area overlap events.
pub fn area_set_monitor_callbacks(rid: Rid, object_id: u64, monitoring: bool) {
    let monitor = monitoring.then(|| Callable::from_object(object_id, "_area_monitor"));
    let area_monitor = monitoring.then(|| Callable::from_object(object_id, "_area_monitor_area"));
    physics_server_3d().areas.with_mut(rid, |area| {
        area.monitor_callback = monitor;
        area.area_monitor_callback = area_monitor;
    });
}

pub fn area_set_monitorable(rid: Rid, monitorable: bool) {
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.monitorable = monitorable);
}

pub fn area_set_param(rid: Rid, param: i64, value: f32) {
    if (0..area_param::COUNT as i64).contains(&param) {
        physics_server_3d()
            .areas
            .with_mut(rid, |area| area.params[param as usize] = value);
    }
}

pub fn area_set_gravity_vector(rid: Rid, vector: Vector3) {
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.gravity_vector = vector);
}

pub fn area_clear_shapes(rid: Rid) {
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.shapes.clear());
}

pub fn area_add_shape(rid: Rid, shape: Rid, transform: Transform3D) {
    physics_server_3d().areas.with_mut(rid, |area| {
        area.shapes.push(ShapeInstance3D {
            shape,
            transform,
            disabled: false,
        })
    });
}

/// True when `space` still exists.
pub fn space_is_valid(space: Rid) -> bool {
    space_snapshot(space).is_some()
}

/// Identity basis helper for callers that only need the translation.
pub fn translated(origin: Vector3) -> Transform3D {
    Transform3D::new(Basis::IDENTITY, origin)
}

/// Convenience wrapper used by nodes: current gravity of a body's space.
pub fn body_gravity(rid: Rid) -> Vector3 {
    let Some(body) = body_snapshot(rid) else {
        return Vector3::ZERO;
    };
    let Some(space) = body.space.and_then(space_snapshot) else {
        return Vector3::ZERO;
    };
    let scale = body.params[body_param::GRAVITY_SCALE];
    if body.mode != body_mode::RIGID {
        return Vector3::ZERO;
    }
    space.gravity_vector.normalized() * space.gravity_magnitude * scale
}
