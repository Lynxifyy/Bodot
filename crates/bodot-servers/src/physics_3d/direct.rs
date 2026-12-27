//! `PhysicsDirectSpaceState3D` and `PhysicsDirectBodyState3D`.
//!
//! Both are thin wrappers over `PhysicsServer3D` that keep the RID they were
//! created for, so GDScript can run queries and read body state without going
//! through the server singleton by hand.

use super::{body_snapshot, physics_server_3d, space_snapshot, step as step_server};
use bodot_core::math::{Transform3D, Vector3};
use bodot_core::object::ObjectHandle;
use bodot_core::object::{
    class_db, init_object_classes, method, register_class, ClassInfo, Object,
};
use bodot_core::rid::Rid;
use bodot_core::variant::{Variant, VariantType};

#[derive(Clone, Copy, Debug)]
pub struct DirectSpace3DState {
    pub space: Rid,
}

#[derive(Clone, Copy, Debug)]
pub struct DirectBody3DState {
    pub body: Rid,
}

fn arg_rid(object: &Object, name: &str) -> Rid {
    object
        .state::<DirectSpace3DState>()
        .map(|state| state.space)
        .or_else(|| object.state::<DirectBody3DState>().map(|state| state.body))
        .unwrap_or_else(|| panic!("{name} called on an object without a direct-state RID"))
}

fn object_id(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

fn ok(value: Variant) -> Result<Variant, String> {
    Ok(value)
}

fn server_call(name: &str, args: &[Variant]) -> Variant {
    match Object::new("PhysicsServer3D") {
        Some(handle) => handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .call(name, args)
            .unwrap_or(Variant::Nil),
        None => Variant::Nil,
    }
}

// ------------------------------------------------------------ space state 3D

fn m_space_is_valid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "is_valid");
    ok(Variant::Bool(space_snapshot(rid).is_some()))
}

fn m_space_intersect_ray(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let space = arg_rid(object, "intersect_ray");
    let mut call_args = vec![Variant::Rid(space)];
    call_args.extend_from_slice(args);
    ok(server_call("intersect_ray", &call_args))
}

fn m_space_intersect_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let space = arg_rid(object, "intersect_point");
    let mut call_args = vec![Variant::Rid(space)];
    call_args.extend_from_slice(args);
    ok(server_call("intersect_point", &call_args))
}

fn m_space_intersect_shape(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let space = arg_rid(object, "intersect_shape");
    let mut call_args = vec![Variant::Rid(space)];
    call_args.extend_from_slice(args);
    ok(server_call("intersect_shape", &call_args))
}

fn m_space_get_gravity(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let space = arg_rid(object, "get_gravity");
    ok(server_call("get_gravity", &[Variant::Rid(space)]))
}

// ------------------------------------------------------------- body state 3D

fn m_body_get_transform(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "get_transform");
    ok(Variant::Transform3D(
        body_snapshot(rid)
            .map(|body| body.transform)
            .unwrap_or(Transform3D::IDENTITY),
    ))
}

fn m_body_set_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "set_transform");
    let transform = match args.first() {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => Transform3D::IDENTITY,
    };
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.transform = transform);
    ok(Variant::Nil)
}

fn m_body_get_linear_velocity(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "get_linear_velocity");
    ok(Variant::Vector3(
        body_snapshot(rid)
            .map(|body| body.linear_velocity)
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_body_set_linear_velocity(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "set_linear_velocity");
    let velocity = match args.first() {
        Some(Variant::Vector3(velocity)) => *velocity,
        _ => Vector3::ZERO,
    };
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.linear_velocity = velocity;
        body.wake_up();
    });
    ok(Variant::Nil)
}

fn m_body_get_angular_velocity(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "get_angular_velocity");
    ok(Variant::Vector3(
        body_snapshot(rid)
            .map(|body| body.angular_velocity)
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_body_set_angular_velocity(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "set_angular_velocity");
    let velocity = match args.first() {
        Some(Variant::Vector3(velocity)) => *velocity,
        _ => Vector3::ZERO,
    };
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.angular_velocity = velocity;
        body.wake_up();
    });
    ok(Variant::Nil)
}

fn m_body_get_inverse_mass(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "get_inverse_mass");
    ok(Variant::Float(
        body_snapshot(rid)
            .map(|body| body.inverse_mass() as f64)
            .unwrap_or(0.0),
    ))
}

fn m_body_get_total_gravity(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "get_total_gravity");
    let Some(body) = body_snapshot(rid) else {
        return ok(Variant::Vector3(Vector3::ZERO));
    };
    let Some(space) = body.space.and_then(space_snapshot) else {
        return ok(Variant::Vector3(Vector3::ZERO));
    };
    ok(server_call(
        "get_gravity",
        &[Variant::Rid(body.space.unwrap_or(Rid::none()))],
    )
    .clone()
    .into_vector_or(space.gravity_vector.normalized() * space.gravity_magnitude))
}

fn m_body_get_step(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let _ = arg_rid(object, "get_step");
    ok(Variant::Float(1.0 / 60.0))
}

fn m_body_get_space_state(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(object, "get_space_state");
    let space = body_snapshot(rid).and_then(|body| body.space);
    match space {
        Some(space) => ok(Variant::Object(object_id(&direct_space_object(space)))),
        None => ok(Variant::Nil),
    }
}

fn m_body_integrate_forces(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // Forces are applied by `step`; a scripted `_integrate_forces` is not wired yet.
    Ok(Variant::Nil)
}

// --------------------------------------------------------------- constructors

/// Builds a `PhysicsDirectSpaceState3D` bound to `space`.
pub fn direct_space_object(space: Rid) -> ObjectHandle {
    init_direct_state_classes();
    let handle = Object::new("PhysicsDirectSpaceState3D").expect("direct space state class");
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .add_state(DirectSpace3DState { space });
    handle
}

/// Builds a `PhysicsDirectBodyState3D` bound to `body`.
pub fn direct_body_object(body: Rid) -> ObjectHandle {
    init_direct_state_classes();
    let handle = Object::new("PhysicsDirectBodyState3D").expect("direct body state class");
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .add_state(DirectBody3DState { body });
    handle
}

/// Registers both direct-state classes (idempotent).
pub fn init_direct_state_classes() {
    init_object_classes();
    if class_db().class_exists("PhysicsDirectSpaceState3D") {
        return;
    }
    let mut space = ClassInfo::new("PhysicsDirectSpaceState3D", Some("Object"))
        .constructor(|| Box::new(()))
        .method(method("is_valid", &[], VariantType::Bool, m_space_is_valid))
        .method(method(
            "intersect_ray",
            &[
                ("from", VariantType::Vector3),
                ("to", VariantType::Vector3),
                ("exclude", VariantType::Array),
                ("collision_mask", VariantType::Int),
                ("collide_with_bodies", VariantType::Bool),
                ("collide_with_areas", VariantType::Bool),
                ("collide_with_faces", VariantType::Bool),
            ],
            VariantType::Dictionary,
            m_space_intersect_ray,
        ))
        .method(method(
            "intersect_point",
            &[
                ("position", VariantType::Vector3),
                ("max_results", VariantType::Int),
                ("exclude", VariantType::Array),
                ("collision_mask", VariantType::Int),
                ("collide_with_bodies", VariantType::Bool),
                ("collide_with_areas", VariantType::Bool),
            ],
            VariantType::Array,
            m_space_intersect_point,
        ))
        .method(method(
            "intersect_shape",
            &[
                ("shape", VariantType::Rid),
                ("transform", VariantType::Transform3D),
                ("motion", VariantType::Vector3),
                ("max_results", VariantType::Int),
                ("exclude", VariantType::Array),
                ("collision_mask", VariantType::Int),
                ("collide_with_bodies", VariantType::Bool),
                ("collide_with_areas", VariantType::Bool),
            ],
            VariantType::Array,
            m_space_intersect_shape,
        ))
        .method(method(
            "get_gravity",
            &[],
            VariantType::Vector3,
            m_space_get_gravity,
        ));
    let body = ClassInfo::new("PhysicsDirectBodyState3D", Some("Object"))
        .constructor(|| Box::new(()))
        .method(method(
            "get_transform",
            &[],
            VariantType::Transform3D,
            m_body_get_transform,
        ))
        .method(method(
            "set_transform",
            &[("transform", VariantType::Transform3D)],
            VariantType::Nil,
            m_body_set_transform,
        ))
        .method(method(
            "get_linear_velocity",
            &[],
            VariantType::Vector3,
            m_body_get_linear_velocity,
        ))
        .method(method(
            "set_linear_velocity",
            &[("velocity", VariantType::Vector3)],
            VariantType::Nil,
            m_body_set_linear_velocity,
        ))
        .method(method(
            "get_angular_velocity",
            &[],
            VariantType::Vector3,
            m_body_get_angular_velocity,
        ))
        .method(method(
            "set_angular_velocity",
            &[("velocity", VariantType::Vector3)],
            VariantType::Nil,
            m_body_set_angular_velocity,
        ))
        .method(method(
            "get_inverse_mass",
            &[],
            VariantType::Float,
            m_body_get_inverse_mass,
        ))
        .method(method(
            "get_total_gravity",
            &[],
            VariantType::Vector3,
            m_body_get_total_gravity,
        ))
        .method(method("get_step", &[], VariantType::Float, m_body_get_step))
        .method(method(
            "get_space_state",
            &[],
            VariantType::Object,
            m_body_get_space_state,
        ))
        .method(method(
            "integrate_forces",
            &[],
            VariantType::Nil,
            m_body_integrate_forces,
        ));
    let _ = &mut space;
    register_class(space).unwrap();
    register_class(body).unwrap();
}

trait IntoVector {
    fn into_vector_or(self, fallback: Vector3) -> Variant;
}

impl IntoVector for Variant {
    fn into_vector_or(self, fallback: Vector3) -> Variant {
        match self {
            Variant::Vector3(vector) => Variant::Vector3(vector),
            _ => Variant::Vector3(fallback),
        }
    }
}

// Keep the imported helper reachable for future direct-state stepping.
#[allow(dead_code)]
fn step_space_now(delta: f32) {
    step_server(delta);
}
