//! `PhysicsServer2D` method implementations.

use super::shape::{shape_type, ShapeData};
use super::*;

fn body_with<R>(rid: Rid, f: impl FnOnce(&mut Body) -> R) -> Option<R> {
    physics_server().bodies.with_mut(rid, f)
}

fn area_with<R>(rid: Rid, f: impl FnOnce(&mut Area) -> R) -> Option<R> {
    physics_server().areas.with_mut(rid, f)
}

fn space_with<R>(rid: Rid, f: impl FnOnce(&mut Space) -> R) -> Option<R> {
    physics_server().spaces.with_mut(rid, f)
}

pub fn m_space_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server().spaces.allocate(Space::default()),
    ))
}

pub fn m_space_set_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let active = bool_arg(args, 1);
    space_with(rid_arg(args, 0), |space| space.active = active);
    ok()
}

pub fn m_space_is_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        space_with(rid_arg(args, 0), |space| space.active).unwrap_or(false),
    ))
}

pub fn m_space_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= space_param::COUNT {
        return Err("space_set_param: invalid parameter".to_string());
    }
    let value = real_arg(args, 2);
    space_with(rid_arg(args, 0), |space| space.params[index] = value);
    ok()
}

pub fn m_space_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= space_param::COUNT {
        return Err("space_get_param: invalid parameter".to_string());
    }
    Ok(Variant::Float(
        space_with(rid_arg(args, 0), |space| space.params[index]).unwrap_or(0.0) as f64,
    ))
}

pub fn m_free_rid(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = rid_arg(args, 0);
    let server = physics_server();
    if let Some(body) = server.bodies.free(rid) {
        if let Some(space) = body.space {
            space_with(space, |space| space.bodies.retain(|id| *id != rid));
        }
        return ok();
    }
    if let Some(area) = server.areas.free(rid) {
        if let Some(space) = area.space {
            space_with(space, |space| space.areas.retain(|id| *id != rid));
        }
        return ok();
    }
    if server.spaces.free(rid).is_some() {
        return ok();
    }
    if server.shapes.free(rid).is_some() {
        return ok();
    }
    ok()
}

pub fn m_set_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    physics_server()
        .active
        .store(bool_arg(args, 0), Ordering::SeqCst);
    ok()
}

pub fn m_get_process_info(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let server = physics_server();
    let value = match int_arg(args, 0) {
        0 => server.spaces.len() as i64,
        1 => server.bodies.len() as i64,
        2 => server.areas.len() as i64,
        3 => server.shapes.len() as i64,
        _ => 0,
    };
    Ok(Variant::Int(value))
}

fn create_shape(kind: i64) -> Result<Variant, String> {
    let data = ShapeData::from_variant(kind, &Variant::Nil)?;
    Ok(Variant::Rid(physics_server().shapes.allocate(data)))
}

macro_rules! shape_create {
    ($name:ident, $kind:expr) => {
        pub fn $name(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
            create_shape($kind)
        }
    };
}

shape_create!(m_shape_create_world_boundary, shape_type::WORLD_BOUNDARY);
shape_create!(m_shape_create_separation_ray, shape_type::SEPARATION_RAY);
shape_create!(m_shape_create_segment, shape_type::SEGMENT);
shape_create!(m_shape_create_circle, shape_type::CIRCLE);
shape_create!(m_shape_create_rectangle, shape_type::RECTANGLE);
shape_create!(m_shape_create_capsule, shape_type::CAPSULE);
shape_create!(m_shape_create_convex, shape_type::CONVEX_POLYGON);
shape_create!(m_shape_create_concave, shape_type::CONCAVE_POLYGON);

pub fn m_shape_set_data(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = rid_arg(args, 0);
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    let kind = physics_server()
        .shapes
        .with(rid, |data| data.shape_type())
        .ok_or_else(|| "shape_set_data: invalid shape".to_string())?;
    let data = ShapeData::from_variant(kind, &value)?;
    physics_server().shapes.with_mut(rid, |slot| *slot = data);
    ok()
}

pub fn m_shape_get_type(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .shapes
            .with(rid_arg(args, 0), |data| data.shape_type())
            .unwrap_or(-1),
    ))
}

pub fn m_shape_get_data(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(physics_server()
        .shapes
        .with(rid_arg(args, 0), |data| data.to_variant())
        .unwrap_or_else(|| Variant::Dictionary(Dictionary::new())))
}

pub fn m_body_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server().bodies.allocate(Body::default()),
    ))
}

pub fn m_body_set_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let body_rid = rid_arg(args, 0);
    let space_rid = rid_arg(args, 1);
    let valid = space_rid.is_valid() && physics_server().spaces.contains(space_rid);
    let previous = body_with(body_rid, |body| {
        let previous = body.space;
        body.space = if valid { Some(space_rid) } else { None };
        previous
    });
    if let Some(previous) = previous.flatten() {
        space_with(previous, |space| space.bodies.retain(|id| *id != body_rid));
    }
    if valid {
        space_with(space_rid, |space| {
            if !space.bodies.contains(&body_rid) {
                space.bodies.push(body_rid);
            }
        });
    }
    ok()
}

pub fn m_body_get_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.space)
            .flatten()
            .unwrap_or_else(Rid::none),
    ))
}

pub fn m_body_set_mode(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mode = int_arg(args, 1).clamp(0, 2);
    body_with(rid_arg(args, 0), |body| {
        body.mode = mode;
        if mode != body_mode::RIGID {
            body.sleeping = false;
        }
    });
    ok()
}

pub fn m_body_get_mode(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.mode)
            .unwrap_or(body_mode::STATIC),
    ))
}

pub fn m_body_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = param_index(int_arg(args, 1).max(0) as usize);
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    body_with(rid_arg(args, 0), |body| {
        if index == body_param::CENTER_OF_MASS {
            if let Variant::Vector2(center) = value {
                body.center_of_mass = center;
            }
        } else {
            body.params[index] = value.as_float() as real;
        }
    });
    ok()
}

pub fn m_body_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = param_index(int_arg(args, 1).max(0) as usize);
    let Some(body) = body_snapshot(rid_arg(args, 0)) else {
        return Ok(Variant::Nil);
    };
    if index == body_param::CENTER_OF_MASS {
        return Ok(Variant::Vector2(body.center_of_mass));
    }
    Ok(Variant::Float(body.params[index] as f64))
}

pub fn m_body_set_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = int_arg(args, 1);
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    body_with(rid_arg(args, 0), |body| match state {
        body_state::TRANSFORM => {
            if let Variant::Transform2D(transform) = value {
                body.transform = transform;
            }
        }
        body_state::LINEAR_VELOCITY => {
            if let Variant::Vector2(velocity) = value {
                body.linear_velocity = velocity;
            }
            body.wake_up();
        }
        body_state::ANGULAR_VELOCITY => {
            body.angular_velocity = value.as_float() as real;
            body.wake_up();
        }
        body_state::SLEEPING => {
            body.sleeping = value.as_bool();
            body.sleep_timer = 0.0;
            if body.sleeping {
                body.linear_velocity = Vector2::ZERO;
                body.angular_velocity = 0.0;
            }
        }
        body_state::CAN_SLEEP => body.can_sleep = value.as_bool(),
        _ => {}
    });
    ok()
}

pub fn m_body_get_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = int_arg(args, 1);
    let Some(body) = body_snapshot(rid_arg(args, 0)) else {
        return Err("body_get_state: invalid body".to_string());
    };
    Ok(match state {
        body_state::TRANSFORM => Variant::Transform2D(body.transform),
        body_state::LINEAR_VELOCITY => Variant::Vector2(body.linear_velocity),
        body_state::ANGULAR_VELOCITY => Variant::Float(body.angular_velocity as f64),
        body_state::SLEEPING => Variant::Bool(body.sleeping),
        body_state::CAN_SLEEP => Variant::Bool(body.can_sleep),
        _ => Variant::Nil,
    })
}

pub fn m_body_set_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let shape = rid_arg(args, 2);
    let index = int_arg(args, 1).max(0) as usize;
    body_with(rid_arg(args, 0), |body| {
        if index < body.shapes.len() {
            body.shapes[index].shape = shape;
        } else {
            body.shapes.push(ShapeInstance {
                shape,
                ..ShapeInstance::default()
            });
        }
    });
    ok()
}

pub fn m_body_add_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let instance = ShapeInstance {
        shape: rid_arg(args, 1),
        transform: transform_arg(args, 2),
        disabled: bool_arg(args, 3),
        ..ShapeInstance::default()
    };
    body_with(rid_arg(args, 0), |body| body.shapes.push(instance));
    ok()
}

pub fn m_body_get_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    Ok(Variant::Rid(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| {
                body.shapes.get(index).map(|s| s.shape)
            })
            .flatten()
            .unwrap_or_else(Rid::none),
    ))
}

pub fn m_body_get_shape_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.shapes.len() as i64)
            .unwrap_or(0),
    ))
}

pub fn m_body_set_shape_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    let transform = transform_arg(args, 2);
    body_with(rid_arg(args, 0), |body| {
        if let Some(instance) = body.shapes.get_mut(index) {
            instance.transform = transform;
        }
    });
    ok()
}

pub fn m_body_get_shape_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    Ok(Variant::Transform2D(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| {
                body.shapes
                    .get(index)
                    .map(|s| s.transform)
                    .unwrap_or(Transform2D::IDENTITY)
            })
            .unwrap_or(Transform2D::IDENTITY),
    ))
}

pub fn m_body_set_shape_disabled(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    let disabled = bool_arg(args, 2);
    body_with(rid_arg(args, 0), |body| {
        if let Some(instance) = body.shapes.get_mut(index) {
            instance.disabled = disabled;
        }
    });
    ok()
}

pub fn m_body_clear_shapes(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    body_with(rid_arg(args, 0), |body| body.shapes.clear());
    ok()
}

pub fn m_body_remove_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    body_with(rid_arg(args, 0), |body| {
        if index < body.shapes.len() {
            body.shapes.remove(index);
        }
    });
    ok()
}

pub fn m_body_set_layer(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let layer = int_arg(args, 1) as u32;
    body_with(rid_arg(args, 0), |body| body.layer = layer);
    ok()
}

pub fn m_body_get_layer(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.layer as i64)
            .unwrap_or(1),
    ))
}

pub fn m_body_set_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mask = int_arg(args, 1) as u32;
    body_with(rid_arg(args, 0), |body| body.mask = mask);
    ok()
}

pub fn m_body_get_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.mask as i64)
            .unwrap_or(1),
    ))
}

pub fn m_body_set_priority(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let priority = real_arg(args, 1);
    body_with(rid_arg(args, 0), |body| body.priority = priority);
    ok()
}

pub fn m_body_get_priority(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.priority)
            .unwrap_or(1.0) as f64,
    ))
}

pub fn m_body_attach_object(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = int_arg(args, 1) as u64;
    body_with(rid_arg(args, 0), |body| body.object_id = id);
    ok()
}

pub fn m_body_get_object(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.object_id as i64)
            .unwrap_or(0),
    ))
}

pub fn m_body_attach_canvas(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = int_arg(args, 1) as u64;
    body_with(rid_arg(args, 0), |body| body.canvas_instance_id = id);
    ok()
}

pub fn m_body_get_canvas(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.canvas_instance_id as i64)
            .unwrap_or(0),
    ))
}

pub fn m_body_set_max_contacts(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let amount = int_arg(args, 1);
    body_with(rid_arg(args, 0), |body| body.max_contacts = amount);
    ok()
}

pub fn m_body_get_max_contacts(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.max_contacts)
            .unwrap_or(0),
    ))
}

pub fn m_body_apply_central_impulse(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let impulse = vec2_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        if body.mode == body_mode::RIGID {
            body.linear_velocity += impulse * body.inverse_mass();
            body.wake_up();
        }
    });
    ok()
}

pub fn m_body_apply_impulse(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let impulse = vec2_arg(args, 1);
    let position = vec2_arg(args, 2);
    let shapes = &physics_server().shapes;
    body_with(rid_arg(args, 0), |body| {
        if body.mode == body_mode::RIGID {
            body.linear_velocity += impulse * body.inverse_mass();
            let center = body.transform.get_origin();
            body.angular_velocity +=
                (position - center).cross(impulse) * body.inverse_inertia(shapes);
            body.wake_up();
        }
    });
    ok()
}

pub fn m_body_apply_central_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let force = vec2_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.applied_force += force;
        body.wake_up();
    });
    ok()
}

pub fn m_body_apply_force(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let force = vec2_arg(args, 1);
    let position = vec2_arg(args, 2);
    body_with(rid_arg(args, 0), |body| {
        body.applied_force += force;
        let center = body.transform.get_origin();
        body.applied_torque += (position - center).cross(force);
        body.wake_up();
    });
    ok()
}

pub fn m_body_apply_torque(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let torque = real_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.applied_torque += torque;
        body.wake_up();
    });
    ok()
}

pub fn m_body_apply_torque_impulse(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let impulse = real_arg(args, 1);
    let shapes = &physics_server().shapes;
    body_with(rid_arg(args, 0), |body| {
        if body.mode == body_mode::RIGID {
            body.angular_velocity += impulse * body.inverse_inertia(shapes);
            body.wake_up();
        }
    });
    ok()
}

pub fn m_body_add_constant_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let force = vec2_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.constant_force += force;
        body.wake_up();
    });
    ok()
}

pub fn m_body_add_constant_torque(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let torque = real_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.constant_torque += torque;
        body.wake_up();
    });
    ok()
}

pub fn m_body_set_constant_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let force = vec2_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.constant_force = force;
        body.wake_up();
    });
    ok()
}

pub fn m_body_get_constant_force(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Vector2(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.constant_force)
            .unwrap_or(Vector2::ZERO),
    ))
}

pub fn m_body_set_constant_torque(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let torque = real_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.constant_torque = torque;
        body.wake_up();
    });
    ok()
}

pub fn m_body_get_constant_torque(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Float(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.constant_torque)
            .unwrap_or(0.0) as f64,
    ))
}

pub fn m_body_set_axis_velocity(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let axis_velocity = vec2_arg(args, 1);
    if axis_velocity.length_squared() <= 0.0 {
        return ok();
    }
    let axis = axis_velocity.normalized();
    body_with(rid_arg(args, 0), |body| {
        let mut velocity = body.linear_velocity;
        velocity -= axis * axis.dot(velocity);
        velocity += axis_velocity;
        body.linear_velocity = velocity;
        body.wake_up();
    });
    ok()
}

pub fn m_body_add_exception(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let other = rid_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        if !body.exceptions.contains(&other.get_id()) {
            body.exceptions.push(other.get_id());
        }
    });
    ok()
}

pub fn m_body_remove_exception(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let other = rid_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.exceptions.retain(|id| *id != other.get_id());
    });
    ok()
}

pub fn m_body_set_omit(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let enable = bool_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.omit_force_integration = enable
    });
    ok()
}

pub fn m_body_get_omit(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.omit_force_integration)
            .unwrap_or(false),
    ))
}

pub fn m_body_set_ccd(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mode = int_arg(args, 1).clamp(0, 2);
    body_with(rid_arg(args, 0), |body| body.ccd = mode);
    ok()
}

pub fn m_body_get_ccd(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .bodies
            .with(rid_arg(args, 0), |body| body.ccd)
            .unwrap_or(0),
    ))
}

pub fn m_body_reset_mass(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    body_with(rid_arg(args, 0), |body| {
        body.params[body_param::INERTIA] = 0.0;
    });
    ok()
}

pub fn m_area_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server().areas.allocate(Area::default()),
    ))
}

pub fn m_area_set_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let area_rid = rid_arg(args, 0);
    let space_rid = rid_arg(args, 1);
    let valid = space_rid.is_valid() && physics_server().spaces.contains(space_rid);
    let previous = area_with(area_rid, |area| {
        let previous = area.space;
        area.space = if valid { Some(space_rid) } else { None };
        previous
    });
    if let Some(previous) = previous.flatten() {
        space_with(previous, |space| space.areas.retain(|id| *id != area_rid));
    }
    if valid {
        space_with(space_rid, |space| {
            if !space.areas.contains(&area_rid) {
                space.areas.push(area_rid);
            }
        });
    }
    ok()
}

pub fn m_area_get_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| area.space)
            .flatten()
            .unwrap_or_else(Rid::none),
    ))
}

pub fn m_area_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let transform = transform_arg(args, 1);
    area_with(rid_arg(args, 0), |area| area.transform = transform);
    ok()
}

pub fn m_area_get_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Transform2D(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| area.transform)
            .unwrap_or(Transform2D::IDENTITY),
    ))
}

pub fn m_area_add_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let instance = ShapeInstance {
        shape: rid_arg(args, 1),
        transform: transform_arg(args, 2),
        disabled: bool_arg(args, 3),
        ..ShapeInstance::default()
    };
    area_with(rid_arg(args, 0), |area| area.shapes.push(instance));
    ok()
}

pub fn m_area_set_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let shape = rid_arg(args, 2);
    let index = int_arg(args, 1).max(0) as usize;
    area_with(rid_arg(args, 0), |area| {
        if index < area.shapes.len() {
            area.shapes[index].shape = shape;
        } else {
            area.shapes.push(ShapeInstance {
                shape,
                ..ShapeInstance::default()
            });
        }
    });
    ok()
}

pub fn m_area_get_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    Ok(Variant::Rid(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| {
                area.shapes.get(index).map(|s| s.shape)
            })
            .flatten()
            .unwrap_or_else(Rid::none),
    ))
}

pub fn m_area_get_shape_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| area.shapes.len() as i64)
            .unwrap_or(0),
    ))
}

pub fn m_area_set_shape_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    let transform = transform_arg(args, 2);
    area_with(rid_arg(args, 0), |area| {
        if let Some(instance) = area.shapes.get_mut(index) {
            instance.transform = transform;
        }
    });
    ok()
}

pub fn m_area_get_shape_transform(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    Ok(Variant::Transform2D(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| {
                area.shapes
                    .get(index)
                    .map(|s| s.transform)
                    .unwrap_or(Transform2D::IDENTITY)
            })
            .unwrap_or(Transform2D::IDENTITY),
    ))
}

pub fn m_area_set_shape_disabled(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    let disabled = bool_arg(args, 2);
    area_with(rid_arg(args, 0), |area| {
        if let Some(instance) = area.shapes.get_mut(index) {
            instance.disabled = disabled;
        }
    });
    ok()
}

pub fn m_area_remove_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    area_with(rid_arg(args, 0), |area| {
        if index < area.shapes.len() {
            area.shapes.remove(index);
        }
    });
    ok()
}

pub fn m_area_clear_shapes(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    area_with(rid_arg(args, 0), |area| area.shapes.clear());
    ok()
}

pub fn m_area_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= area_param::COUNT {
        return Err("area_set_param: invalid parameter".to_string());
    }
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    area_with(rid_arg(args, 0), |area| {
        if index == area_param::GRAVITY_VECTOR {
            if let Variant::Vector2(vector) = value {
                area.gravity_vector_value = vector;
            }
        } else if let Variant::Bool(flag) = value {
            area.params[index] = if flag { 1.0 } else { 0.0 };
        } else {
            area.params[index] = value.as_float() as real;
        }
    });
    ok()
}

pub fn m_area_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= area_param::COUNT {
        return Err("area_get_param: invalid parameter".to_string());
    }
    let Some(area) = area_snapshot(rid_arg(args, 0)) else {
        return Err("area_get_param: invalid area".to_string());
    };
    Ok(match index {
        area_param::GRAVITY_VECTOR => Variant::Vector2(area.gravity_vector_value),
        area_param::GRAVITY_IS_POINT => Variant::Bool(area.params[index] != 0.0),
        _ => Variant::Float(area.params[index] as f64),
    })
}

pub fn m_area_set_layer(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let layer = int_arg(args, 1) as u32;
    area_with(rid_arg(args, 0), |area| area.layer = layer);
    ok()
}

pub fn m_area_get_layer(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| area.layer as i64)
            .unwrap_or(1),
    ))
}

pub fn m_area_set_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mask = int_arg(args, 1) as u32;
    area_with(rid_arg(args, 0), |area| area.mask = mask);
    ok()
}

pub fn m_area_get_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| area.mask as i64)
            .unwrap_or(1),
    ))
}

pub fn m_area_set_monitorable(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let monitorable = bool_arg(args, 1);
    area_with(rid_arg(args, 0), |area| area.monitorable = monitorable);
    ok()
}

pub fn m_area_attach_object(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = int_arg(args, 1) as u64;
    area_with(rid_arg(args, 0), |area| area.object_id = id);
    ok()
}

pub fn m_area_get_object(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| area.object_id as i64)
            .unwrap_or(0),
    ))
}

pub fn m_area_attach_canvas(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = int_arg(args, 1) as u64;
    area_with(rid_arg(args, 0), |area| area.canvas_instance_id = id);
    ok()
}

pub fn m_area_get_canvas(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .areas
            .with(rid_arg(args, 0), |area| area.canvas_instance_id as i64)
            .unwrap_or(0),
    ))
}

pub fn m_area_set_monitor_callback(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let callback = match args.get(1) {
        Some(Variant::Callable(callable)) => callable.clone(),
        _ => Callable::Invalid,
    };
    area_with(rid_arg(args, 0), |area| {
        area.monitor_callback = if callback.is_valid() {
            Some(callback.clone())
        } else {
            None
        };
    });
    ok()
}

pub fn m_area_set_area_monitor_callback(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let callback = match args.get(1) {
        Some(Variant::Callable(callable)) => callable.clone(),
        _ => Callable::Invalid,
    };
    area_with(rid_arg(args, 0), |area| {
        area.area_monitor_callback = if callback.is_valid() {
            Some(callback.clone())
        } else {
            None
        };
    });
    ok()
}

pub fn m_joint_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server().joints.allocate(joints::Joint::default()),
    ))
}

pub fn m_joint_clear(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = rid_arg(args, 0);
    physics_server().joints.with_mut(rid, |joint| joint.clear());
    ok()
}

pub fn m_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::joint_param::COUNT {
        return Err("joint_set_param: invalid parameter".to_string());
    }
    let value = real_arg(args, 2);
    physics_server()
        .joints
        .with_mut(rid_arg(args, 0), |joint| joint.params[index] = value);
    ok()
}

pub fn m_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::joint_param::COUNT {
        return Err("joint_get_param: invalid parameter".to_string());
    }
    Ok(Variant::Float(
        physics_server()
            .joints
            .with(rid_arg(args, 0), |joint| joint.params[index])
            .unwrap_or(0.0) as f64,
    ))
}

pub fn m_joint_get_type(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        physics_server()
            .joints
            .with(rid_arg(args, 0), |joint| joint.kind)
            .unwrap_or(-1),
    ))
}

pub fn m_joint_disable_collisions(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let disabled = bool_arg(args, 1);
    physics_server().joints.with_mut(rid_arg(args, 0), |joint| {
        joint.disabled_collisions = disabled
    });
    ok()
}

pub fn m_joint_is_disabled_collisions(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Bool(
        physics_server()
            .joints
            .with(rid_arg(args, 0), |joint| joint.disabled_collisions)
            .unwrap_or(false),
    ))
}

fn local_anchor(body: Rid, world: Vector2) -> Vector2 {
    body_snapshot(body)
        .map(|body| body.transform.affine_inverse() * world)
        .unwrap_or(world)
}

pub fn m_joint_make_pin(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = rid_arg(args, 0);
    let anchor = vec2_arg(args, 1);
    let body_a = rid_arg(args, 2);
    let body_b = rid_arg(args, 3);
    physics_server().joints.with_mut(joint, |joint| {
        joint.kind = joints::joint_type::PIN;
        joint.body_a = body_a;
        joint.body_b = body_b;
        joint.anchor_a = local_anchor(body_a, anchor);
        joint.anchor_b = local_anchor(body_b, anchor);
    });
    ok()
}

pub fn m_joint_make_groove(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = rid_arg(args, 0);
    let groove1 = vec2_arg(args, 1);
    let groove2 = vec2_arg(args, 2);
    let anchor = vec2_arg(args, 3);
    let body_a = rid_arg(args, 4);
    let body_b = rid_arg(args, 5);
    physics_server().joints.with_mut(joint, |joint| {
        joint.kind = joints::joint_type::GROOVE;
        joint.body_a = body_a;
        joint.body_b = body_b;
        joint.groove_a = local_anchor(body_a, groove1);
        joint.groove_b = local_anchor(body_a, groove2);
        joint.anchor_a = Vector2::ZERO;
        joint.anchor_b = local_anchor(body_b, anchor);
    });
    ok()
}

pub fn m_joint_make_damped_spring(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = rid_arg(args, 0);
    let anchor_a = vec2_arg(args, 1);
    let anchor_b = vec2_arg(args, 2);
    let body_a = rid_arg(args, 3);
    let body_b = rid_arg(args, 4);
    physics_server().joints.with_mut(joint, |joint| {
        joint.kind = joints::joint_type::DAMPED_SPRING;
        joint.body_a = body_a;
        joint.body_b = body_b;
        joint.anchor_a = local_anchor(body_a, anchor_a);
        joint.anchor_b = local_anchor(body_b, anchor_b);
        let rest = anchor_a.distance_to(anchor_b);
        joint.spring_params[joints::damped_spring_joint_param::REST_LENGTH] = rest;
    });
    ok()
}

pub fn m_pin_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::pin_joint_param::COUNT {
        return Err("pin_joint_set_param: invalid parameter".to_string());
    }
    let value = real_arg(args, 2);
    physics_server()
        .joints
        .with_mut(rid_arg(args, 0), |joint| joint.pin_params[index] = value);
    ok()
}

pub fn m_pin_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::pin_joint_param::COUNT {
        return Err("pin_joint_get_param: invalid parameter".to_string());
    }
    Ok(Variant::Float(
        physics_server()
            .joints
            .with(rid_arg(args, 0), |joint| joint.pin_params[index])
            .unwrap_or(0.0) as f64,
    ))
}

pub fn m_pin_joint_set_flag(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::pin_joint_flag::COUNT {
        return Err("pin_joint_set_flag: invalid flag".to_string());
    }
    let enabled = bool_arg(args, 2);
    physics_server()
        .joints
        .with_mut(rid_arg(args, 0), |joint| joint.pin_flags[index] = enabled);
    ok()
}

pub fn m_pin_joint_get_flag(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::pin_joint_flag::COUNT {
        return Err("pin_joint_get_flag: invalid flag".to_string());
    }
    Ok(Variant::Bool(
        physics_server()
            .joints
            .with(rid_arg(args, 0), |joint| joint.pin_flags[index])
            .unwrap_or(false),
    ))
}

pub fn m_spring_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::damped_spring_joint_param::COUNT {
        return Err("damped_spring_joint_set_param: invalid parameter".to_string());
    }
    let value = real_arg(args, 2);
    physics_server()
        .joints
        .with_mut(rid_arg(args, 0), |joint| joint.spring_params[index] = value);
    ok()
}

pub fn m_spring_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    if index >= joints::damped_spring_joint_param::COUNT {
        return Err("damped_spring_joint_get_param: invalid parameter".to_string());
    }
    Ok(Variant::Float(
        physics_server()
            .joints
            .with(rid_arg(args, 0), |joint| joint.spring_params[index])
            .unwrap_or(0.0) as f64,
    ))
}

pub fn m_body_set_one_way(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = int_arg(args, 1).max(0) as usize;
    let one_way = bool_arg(args, 2);
    let margin = real_arg(args, 3);
    body_with(rid_arg(args, 0), |body| {
        if let Some(instance) = body.shapes.get_mut(index) {
            instance.one_way = one_way;
            instance.one_way_margin = margin;
        }
    });
    ok()
}

fn callback_arg(args: &[Variant], index: usize) -> Option<Callable> {
    match args.get(index) {
        Some(Variant::Callable(callable)) if callable.is_valid() => Some(callable.clone()),
        _ => None,
    }
}

pub fn m_body_set_force_integration_callback(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let callback = callback_arg(args, 1);
    body_with(rid_arg(args, 0), |body| {
        body.force_integration_callback = callback
    });
    ok()
}

pub fn m_body_set_state_sync_callback(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let callback = callback_arg(args, 1);
    body_with(rid_arg(args, 0), |body| body.state_sync_callback = callback);
    ok()
}
