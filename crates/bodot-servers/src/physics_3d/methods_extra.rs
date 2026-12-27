//! `PhysicsServer3D` methods that only touch stored state: shape creation,
//! area/body shape bookkeeping, force and impulse application, joint creation
//! and `free_rid`. The stepping code stays in `mod.rs`.

use super::*;
use bodot_core::math::Plane;

fn create_shape(data: ShapeData3D) -> Variant {
    let server = physics_server_3d();
    let rid = server.shapes.allocate(data);
    server
        .shape_margins
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(rid, 0.04);
    Variant::Rid(rid)
}

macro_rules! typed_shape_create {
    ($name:ident, $data:expr) => {
        pub(crate) fn $name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
            Ok(create_shape($data))
        }
    };
}

typed_shape_create!(
    m_world_boundary_shape_create,
    ShapeData3D::WorldBoundary {
        plane: Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0)
    }
);
typed_shape_create!(
    m_separation_ray_shape_create,
    ShapeData3D::SeparationRay {
        length: 1.0,
        slide_on_slope: false
    }
);
typed_shape_create!(m_sphere_shape_create, ShapeData3D::Sphere { radius: 0.5 });
typed_shape_create!(m_box_shape_create, ShapeData3D::Box { size: Vector3::ONE });
typed_shape_create!(
    m_capsule_shape_create,
    ShapeData3D::Capsule {
        radius: 0.5,
        height: 2.0
    }
);
typed_shape_create!(
    m_cylinder_shape_create,
    ShapeData3D::Cylinder {
        radius: 0.5,
        height: 2.0
    }
);
typed_shape_create!(
    m_convex_polygon_shape_create,
    ShapeData3D::ConvexPolygon { points: Vec::new() }
);
typed_shape_create!(
    m_concave_polygon_shape_create,
    ShapeData3D::ConcavePolygon { faces: Vec::new() }
);
typed_shape_create!(
    m_heightmap_shape_create,
    ShapeData3D::Heightmap {
        width: 0,
        depth: 0,
        heights: Vec::new(),
        scale: Vector3::ONE
    }
);

pub(crate) fn m_custom_shape_create(
    _object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let server = physics_server_3d();
    let rid = server
        .shapes
        .allocate(ShapeData3D::ConvexPolygon { points: Vec::new() });
    server
        .shape_margins
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(rid, 0.04);
    server
        .custom_shapes
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(rid, Variant::Nil);
    Ok(Variant::Rid(rid))
}

pub(crate) fn m_shape_set_margin(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let shape = arg_rid(args, 0);
    let margin = arg_float(args, 1);
    physics_server_3d()
        .shape_margins
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(shape, margin);
    Ok(Variant::Nil)
}

pub(crate) fn m_shape_get_margin(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let shape = arg_rid(args, 0);
    let margin = physics_server_3d()
        .shape_margins
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&shape)
        .copied()
        .unwrap_or(0.04);
    Ok(Variant::Float(margin as f64))
}

// ------------------------------------------------------------- area shapes

pub(crate) fn m_area_get_shape_count(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let count = physics_server_3d()
        .areas
        .with(area, |slot| slot.shapes.len())
        .unwrap_or(0);
    Ok(Variant::Int(count as i64))
}

pub(crate) fn m_area_get_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let shape = physics_server_3d()
        .areas
        .with(area, |slot| {
            slot.shapes.get(index).map(|instance| instance.shape)
        })
        .flatten()
        .unwrap_or_else(Rid::none);
    Ok(Variant::Rid(shape))
}

pub(crate) fn m_area_get_shape_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let transform = physics_server_3d()
        .areas
        .with(area, |slot| {
            slot.shapes.get(index).map(|instance| instance.transform)
        })
        .flatten()
        .unwrap_or(Transform3D::IDENTITY);
    Ok(Variant::Transform3D(transform))
}

pub(crate) fn m_area_set_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let shape = arg_rid(args, 2);
    physics_server_3d().areas.with_mut(area, |slot| {
        if let Some(instance) = slot.shapes.get_mut(index) {
            instance.shape = shape;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_area_set_shape_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let transform = arg_transform(args, 2);
    physics_server_3d().areas.with_mut(area, |slot| {
        if let Some(instance) = slot.shapes.get_mut(index) {
            instance.transform = transform;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_area_remove_shape(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    physics_server_3d().areas.with_mut(area, |slot| {
        if index < slot.shapes.len() {
            slot.shapes.remove(index);
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_area_set_shape_disabled(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let disabled = arg_bool(args, 2);
    physics_server_3d().areas.with_mut(area, |slot| {
        if let Some(instance) = slot.shapes.get_mut(index) {
            instance.disabled = disabled;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_area_set_collision_layer(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let layer = arg_int(args, 1) as u32;
    physics_server_3d()
        .areas
        .with_mut(area, |slot| slot.layer = layer);
    Ok(Variant::Nil)
}

pub(crate) fn m_area_get_collision_layer(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let layer = physics_server_3d()
        .areas
        .with(area, |slot| slot.layer)
        .unwrap_or(0);
    Ok(Variant::Int(layer as i64))
}

pub(crate) fn m_area_set_collision_mask(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let mask = arg_int(args, 1) as u32;
    physics_server_3d()
        .areas
        .with_mut(area, |slot| slot.mask = mask);
    Ok(Variant::Nil)
}

pub(crate) fn m_area_get_collision_mask(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let mask = physics_server_3d()
        .areas
        .with(area, |slot| slot.mask)
        .unwrap_or(0);
    Ok(Variant::Int(mask as i64))
}

pub(crate) fn m_area_set_ray_pickable(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let pickable = arg_bool(args, 1);
    physics_server_3d()
        .areas
        .with_mut(area, |slot| slot.monitorable = pickable);
    Ok(Variant::Nil)
}

pub(crate) fn m_area_get_object_instance_id(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let area = arg_rid(args, 0);
    let id = physics_server_3d()
        .areas
        .with(area, |slot| slot.object_id)
        .unwrap_or(0);
    Ok(Variant::Int(id as i64))
}

// ------------------------------------------------------------- body shapes

pub(crate) fn m_body_get_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let shape = physics_server_3d()
        .bodies
        .with(body, |slot| {
            slot.shapes.get(index).map(|instance| instance.shape)
        })
        .flatten()
        .unwrap_or_else(Rid::none);
    Ok(Variant::Rid(shape))
}

pub(crate) fn m_body_get_shape_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let transform = physics_server_3d()
        .bodies
        .with(body, |slot| {
            slot.shapes.get(index).map(|instance| instance.transform)
        })
        .flatten()
        .unwrap_or(Transform3D::IDENTITY);
    Ok(Variant::Transform3D(transform))
}

pub(crate) fn m_body_remove_shape(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    physics_server_3d().bodies.with_mut(body, |slot| {
        if index < slot.shapes.len() {
            slot.shapes.remove(index);
            slot.recompute_inertia();
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_set_shape_disabled(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let disabled = arg_bool(args, 2);
    physics_server_3d().bodies.with_mut(body, |slot| {
        if let Some(instance) = slot.shapes.get_mut(index) {
            instance.disabled = disabled;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_set_collision_priority(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let priority = arg_float(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.collision_priority = priority);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_get_collision_priority(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let priority = physics_server_3d()
        .bodies
        .with(body, |slot| slot.collision_priority)
        .unwrap_or(1.0);
    Ok(Variant::Float(priority as f64))
}

pub(crate) fn m_body_set_max_contacts_reported(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let count = arg_int(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.max_contacts_reported = count);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_get_max_contacts_reported(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let count = physics_server_3d()
        .bodies
        .with(body, |slot| slot.max_contacts_reported)
        .unwrap_or(0);
    Ok(Variant::Int(count))
}

pub(crate) fn m_body_set_ccd(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let enabled = arg_bool(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.ccd = enabled);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_is_ccd(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    Ok(Variant::Bool(
        physics_server_3d()
            .bodies
            .with(body, |slot| slot.ccd)
            .unwrap_or(false),
    ))
}

pub(crate) fn m_body_set_axis_lock(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let axis = arg_int(args, 1) as usize;
    let locked = arg_bool(args, 2);
    physics_server_3d().bodies.with_mut(body, |slot| {
        if axis < 3 {
            slot.axis_lock[axis] = locked;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_is_axis_locked(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let axis = arg_int(args, 1) as usize;
    let locked = physics_server_3d()
        .bodies
        .with(body, |slot| {
            slot.axis_lock.get(axis).copied().unwrap_or(false)
        })
        .unwrap_or(false);
    Ok(Variant::Bool(locked))
}

pub(crate) fn m_body_set_axis_velocity(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let velocity = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        if velocity.x != 0.0 {
            slot.linear_velocity.x = velocity.x;
        }
        if velocity.y != 0.0 {
            slot.linear_velocity.y = velocity.y;
        }
        if velocity.z != 0.0 {
            slot.linear_velocity.z = velocity.z;
        }
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_set_omit_force_integration(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let omit = arg_bool(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.omit_force_integration = omit);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_is_omitting_force_integration(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    Ok(Variant::Bool(
        physics_server_3d()
            .bodies
            .with(body, |slot| slot.omit_force_integration)
            .unwrap_or(false),
    ))
}

pub(crate) fn m_body_set_force_integration_callback(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let callback = arg_callable(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.force_integration_callback = callback);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_set_state_sync_callback(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let callback = arg_callable(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.state_sync_callback = callback);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_set_ray_pickable(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let pickable = arg_bool(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.ray_pickable = pickable);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_add_collision_exception(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let other = arg_rid(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        if !slot.exceptions.contains(&other) {
            slot.exceptions.push(other);
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_remove_collision_exception(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let other = arg_rid(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.exceptions.retain(|rid| *rid != other));
    Ok(Variant::Nil)
}

pub(crate) fn m_body_reset_mass_properties(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.recompute_inertia());
    Ok(Variant::Nil)
}

pub(crate) fn m_body_apply_central_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let force = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.linear_velocity += force * slot.inverse_mass() * (1.0 / 60.0);
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_add_constant_central_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let force = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.constant_force += force;
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_apply_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let force = arg_vector(args, 1);
    let position = arg_vector(args, 2);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.linear_velocity += force * slot.inverse_mass() * (1.0 / 60.0);
        let offset = position - slot.transform.origin;
        slot.angular_velocity += slot.inverse_inertia() * offset.cross(force) * (1.0 / 60.0);
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_add_constant_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let force = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.constant_force += force;
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_apply_central_impulse(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let impulse = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.linear_velocity += impulse * slot.inverse_mass();
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_apply_impulse(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let impulse = arg_vector(args, 1);
    let position = arg_vector(args, 2);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.linear_velocity += impulse * slot.inverse_mass();
        let offset = position - slot.transform.origin;
        slot.angular_velocity += slot.inverse_inertia() * offset.cross(impulse);
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_apply_torque(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let torque = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.angular_velocity += slot.inverse_inertia() * torque * (1.0 / 60.0);
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_apply_torque_impulse(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let torque = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.angular_velocity += slot.inverse_inertia() * torque;
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_add_constant_torque(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let torque = arg_vector(args, 1);
    physics_server_3d().bodies.with_mut(body, |slot| {
        slot.constant_torque += torque;
        slot.wake_up();
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_body_set_constant_torque(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let torque = arg_vector(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(body, |slot| slot.constant_torque = torque);
    Ok(Variant::Nil)
}

pub(crate) fn m_body_get_constant_torque(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let torque = physics_server_3d()
        .bodies
        .with(body, |slot| slot.constant_torque)
        .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(torque))
}

/// Sweeps `body` along the motion described by a `PhysicsTestMotionParameters3D`
/// and fills the optional `PhysicsTestMotionResult3D`.
pub(crate) fn m_body_test_motion(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let body = arg_rid(args, 0);
    let Some(parameters) = arg_object(args, 1) else {
        return Ok(Variant::Bool(false));
    };
    let result = arg_object(args, 2);
    let read = |name: &str| {
        let mut guard = parameters.lock().unwrap_or_else(|e| e.into_inner());
        guard.call(name, &[]).unwrap_or(Variant::Nil)
    };
    let from = match read("get_from") {
        Variant::Transform3D(transform) => transform,
        _ => return Ok(Variant::Bool(false)),
    };
    let motion = match read("get_motion") {
        Variant::Vector3(motion) => motion,
        _ => return Ok(Variant::Bool(false)),
    };
    let exclude: Vec<Rid> = match read("get_exclude_bodies") {
        Variant::Array(array) => (0..array.size())
            .filter_map(|index| match array.get(index) {
                Some(Variant::Rid(rid)) => Some(rid),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let Some(mut snapshot) = body_snapshot(body) else {
        return Ok(Variant::Bool(false));
    };
    snapshot.transform = from;
    let bodies = snapshot
        .space
        .and_then(space_snapshot)
        .map(|space| space_body_list(&space))
        .unwrap_or_default();
    let hit = collide::sweep(&snapshot, motion, &bodies, &exclude);
    if let Some(result) = result {
        let mut guard = result.lock().unwrap_or_else(|e| e.into_inner());
        match hit {
            Some(hit) => {
                let _ = guard.call("set_travel", &[Variant::Vector3(motion * hit.safe)]);
                let _ = guard.call(
                    "set_remainder",
                    &[Variant::Vector3(motion * (1.0 - hit.safe))],
                );
                let _ = guard.call("set_collision_point", &[Variant::Vector3(hit.point)]);
                let _ = guard.call("set_collision_normal", &[Variant::Vector3(hit.normal)]);
                let _ = guard.call(
                    "set_collision_safe_fraction",
                    &[Variant::Float(hit.safe as f64)],
                );
                let _ = guard.call(
                    "set_collision_unsafe_fraction",
                    &[Variant::Float(hit.safe as f64)],
                );
                let _ = guard.call("set_collider_rid", &[Variant::Rid(hit.collider)]);
                let _ = guard.call("set_collision_count", &[Variant::Int(1)]);
            }
            None => {
                let _ = guard.call("set_travel", &[Variant::Vector3(motion)]);
                let _ = guard.call("set_remainder", &[Variant::Vector3(Vector3::ZERO)]);
                let _ = guard.call("set_collision_count", &[Variant::Int(0)]);
                let _ = guard.call("set_collision_safe_fraction", &[Variant::Float(1.0)]);
                let _ = guard.call("set_collision_unsafe_fraction", &[Variant::Float(1.0)]);
            }
        }
    }
    Ok(Variant::Bool(hit.is_some()))
}

// ------------------------------------------------------------ joint helpers

fn make_joint(
    joint_rid: Rid,
    kind: i64,
    body_a: Rid,
    anchor_a: Vector3,
    body_b: Rid,
    anchor_b: Vector3,
) -> Variant {
    let mut joint = joints::Joint3D {
        kind,
        body_a,
        body_b,
        ..joints::Joint3D::default()
    };
    let world = |body: Rid, anchor: Vector3| {
        body_snapshot(body)
            .map(|snapshot| snapshot.transform * anchor)
            .unwrap_or(anchor)
    };
    let point_a = world(body_a, anchor_a);
    let point_b = world(body_b, anchor_b);
    joint.transform =
        Transform3D::new(bodot_core::math::Basis::IDENTITY, (point_a + point_b) * 0.5);
    let bodies: Vec<(Rid, Body3D)> = [body_a, body_b]
        .iter()
        .filter_map(|rid| body_snapshot(*rid).map(|body| (*rid, body)))
        .collect();
    joints::rebind_anchors(&mut joint, &bodies);
    if physics_server_3d().joints.contains(joint_rid) {
        physics_server_3d()
            .joints
            .with_mut(joint_rid, |slot| *slot = joint);
        Variant::Rid(joint_rid)
    } else {
        Variant::Rid(physics_server_3d().joints.allocate(joint))
    }
}

macro_rules! joint_make {
    ($name:ident, $kind:expr) => {
        pub(crate) fn $name(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
            Ok(make_joint(
                arg_rid(args, 0),
                $kind,
                arg_rid(args, 1),
                arg_vector(args, 2),
                arg_rid(args, 3),
                arg_vector(args, 4),
            ))
        }
    };
}

joint_make!(m_joint_make_pin, joints::joint_type::PIN);
joint_make!(m_joint_make_hinge, joints::joint_type::HINGE);
joint_make!(m_joint_make_slider, joints::joint_type::SLIDER);
joint_make!(m_joint_make_cone_twist, joints::joint_type::CONE_TWIST);
joint_make!(m_joint_make_generic_6dof, joints::joint_type::GENERIC_6DOF);

pub(crate) fn m_joint_get_type(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let kind = physics_server_3d()
        .joints
        .with(joint, |slot| slot.kind)
        .unwrap_or(joints::joint_type::PIN);
    Ok(Variant::Int(kind))
}

pub(crate) fn m_joint_set_solver_priority(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let priority = arg_int(args, 1);
    physics_server_3d()
        .joints
        .with_mut(joint, |slot| slot.solver_priority = priority);
    Ok(Variant::Nil)
}

pub(crate) fn m_joint_get_solver_priority(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let priority = physics_server_3d()
        .joints
        .with(joint, |slot| slot.solver_priority)
        .unwrap_or(0);
    Ok(Variant::Int(priority))
}

pub(crate) fn m_joint_is_disabled_collisions(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    Ok(Variant::Bool(
        physics_server_3d()
            .joints
            .with(joint, |slot| slot.disabled_collisions)
            .unwrap_or(false),
    ))
}

fn pin_local(args: &[Variant], a: bool, set: bool) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    if set {
        let value = arg_vector(args, 1);
        physics_server_3d().joints.with_mut(joint, |slot| {
            if a {
                slot.anchor_a = value;
            } else {
                slot.anchor_b = value;
            }
        });
        Ok(Variant::Nil)
    } else {
        let value = physics_server_3d()
            .joints
            .with(joint, |slot| if a { slot.anchor_a } else { slot.anchor_b })
            .unwrap_or(Vector3::ZERO);
        Ok(Variant::Vector3(value))
    }
}

pub(crate) fn m_pin_joint_set_local_a(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    pin_local(args, true, true)
}

pub(crate) fn m_pin_joint_get_local_a(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    pin_local(args, true, false)
}

pub(crate) fn m_pin_joint_set_local_b(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    pin_local(args, false, true)
}

pub(crate) fn m_pin_joint_get_local_b(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    pin_local(args, false, false)
}

pub(crate) fn m_generic_6dof_joint_set_flag(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let axis = arg_int(args, 1) as usize;
    let flag = arg_int(args, 2) as usize;
    let enabled = arg_bool(args, 3);
    physics_server_3d().joints.with_mut(joint, |slot| {
        if axis < slot.generic_flags.len() && flag < slot.generic_flags[axis].len() {
            slot.generic_flags[axis][flag] = enabled;
        }
    });
    Ok(Variant::Nil)
}

pub(crate) fn m_generic_6dof_joint_get_flag(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let axis = arg_int(args, 1) as usize;
    let flag = arg_int(args, 2) as usize;
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| {
            slot.generic_flags
                .get(axis)
                .and_then(|flags| flags.get(flag))
                .copied()
                .unwrap_or(false)
        })
        .unwrap_or(false);
    Ok(Variant::Bool(value))
}

pub(crate) fn m_generic_6dof_joint_set_angular_target_rotation(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let rotation = arg_vector(args, 1);
    physics_server_3d()
        .joints
        .with_mut(joint, |slot| slot.angular_target_rotation = rotation);
    Ok(Variant::Nil)
}

pub(crate) fn m_generic_6dof_joint_get_angular_target_rotation(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let rotation = physics_server_3d()
        .joints
        .with(joint, |slot| slot.angular_target_rotation)
        .unwrap_or(Vector3::ZERO);
    Ok(Variant::Vector3(rotation))
}

// ---------------------------------------------------------------- free_rid

pub(crate) fn m_free_rid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let server = physics_server_3d();
    if server.bodies.contains(rid) {
        super::m_body_free(object, args)?;
    } else if server.areas.contains(rid) {
        super::m_area_free(object, args)?;
    } else if server.shapes.contains(rid) {
        server
            .shape_margins
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&rid);
        server
            .custom_shapes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&rid);
        server.shapes.free(rid);
    } else if server.soft_bodies.contains(rid) {
        super::soft_body::m_soft_body_free(object, args)?;
    } else if server.joints.contains(rid) {
        server.joints.free(rid);
    } else if server.spaces.contains(rid) {
        super::m_space_free(object, args)?;
    }
    Ok(Variant::Nil)
}
