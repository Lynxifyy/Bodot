//! 3D joints (`servers/physics_server_3d.cpp`, joint section).
//!
//! The 3D solver has no angular inertia yet, so the constraints here act on
//! linear velocity only: a pin holds two anchor points together, a hinge does
//! the same (rotation about the axis is free either way), and the slider,
//! cone-twist and 6DOF joints keep their parameters but are not solved. The
//! deviation is recorded in `PARITY_LOG.md`.

use super::{body_mode, Body3D};
use bodot_core::math::{Transform3D, Vector3};
use bodot_core::rid::Rid;

/// `PhysicsServer3D::JointType`.
pub mod joint_type {
    pub const PIN: i64 = 0;
    pub const HINGE: i64 = 1;
    pub const SLIDER: i64 = 2;
    pub const CONE_TWIST: i64 = 3;
    pub const GENERIC_6DOF: i64 = 4;
    pub const COUNT: usize = 5;
}

/// `PhysicsServer3D::JointParameter`.
pub mod joint_param {
    pub const BIAS: usize = 0;
    pub const MAX_BIAS: usize = 1;
    pub const MAX_FORCE: usize = 2;
    pub const COUNT: usize = 3;
}

/// `PhysicsServer3D::PinJointParam`.
pub mod pin_joint_param {
    pub const BIAS: usize = 0;
    pub const DAMPING: usize = 1;
    pub const IMPULSE_CLAMP: usize = 2;
    pub const COUNT: usize = 3;
}

/// `PhysicsServer3D::HingeJointParam`.
pub mod hinge_joint_param {
    pub const BIAS: usize = 0;
    pub const LIMIT_UPPER: usize = 1;
    pub const LIMIT_LOWER: usize = 2;
    pub const LIMIT_BIAS: usize = 3;
    pub const LIMIT_SOFTNESS: usize = 4;
    pub const LIMIT_RELAXATION: usize = 5;
    pub const MOTOR_TARGET_VELOCITY: usize = 6;
    pub const MOTOR_MAX_IMPULSE: usize = 7;
    pub const COUNT: usize = 8;
}

/// `PhysicsServer3D::HingeJointFlag`.
pub mod hinge_joint_flag {
    pub const USE_LIMIT: usize = 0;
    pub const ENABLE_MOTOR: usize = 1;
    pub const COUNT: usize = 2;
}

/// `PhysicsServer3D::SliderJointParam`.
pub mod slider_joint_param {
    pub const LINEAR_LIMIT_UPPER: usize = 0;
    pub const LINEAR_LIMIT_LOWER: usize = 1;
    pub const LINEAR_LIMIT_SOFTNESS: usize = 2;
    pub const LINEAR_LIMIT_RESTITUTION: usize = 3;
    pub const LINEAR_LIMIT_DAMPING: usize = 4;
    pub const LINEAR_MOTION_SOFTNESS: usize = 5;
    pub const LINEAR_MOTION_RESTITUTION: usize = 6;
    pub const LINEAR_MOTION_DAMPING: usize = 7;
    pub const LINEAR_ORTHOGONAL_SOFTNESS: usize = 8;
    pub const LINEAR_ORTHOGONAL_RESTITUTION: usize = 9;
    pub const LINEAR_ORTHOGONAL_DAMPING: usize = 10;
    pub const ANGULAR_LIMIT_UPPER: usize = 11;
    pub const ANGULAR_LIMIT_LOWER: usize = 12;
    pub const ANGULAR_LIMIT_SOFTNESS: usize = 13;
    pub const ANGULAR_LIMIT_RESTITUTION: usize = 14;
    pub const ANGULAR_LIMIT_DAMPING: usize = 15;
    pub const ANGULAR_MOTION_SOFTNESS: usize = 16;
    pub const ANGULAR_MOTION_RESTITUTION: usize = 17;
    pub const ANGULAR_MOTION_DAMPING: usize = 18;
    pub const ANGULAR_ORTHOGONAL_SOFTNESS: usize = 19;
    pub const ANGULAR_ORTHOGONAL_RESTITUTION: usize = 20;
    pub const ANGULAR_ORTHOGONAL_DAMPING: usize = 21;
    pub const COUNT: usize = 22;
}

#[derive(Clone, Debug)]
pub struct Joint3D {
    pub kind: i64,
    pub body_a: Rid,
    pub body_b: Rid,
    pub transform: Transform3D,
    /// Anchors in each body's local space, recomputed whenever the joint
    /// transform or the bodies change (`Joint3D::_update_joint`).
    pub anchor_a: Vector3,
    pub anchor_b: Vector3,
    pub params: [f32; joint_param::COUNT],
    pub pin_params: [f32; pin_joint_param::COUNT],
    pub pin_flags: [bool; pin_joint_param::COUNT],
    pub hinge_params: [f32; hinge_joint_param::COUNT],
    pub hinge_flags: [bool; hinge_joint_flag::COUNT],
    pub slider_params: [f32; slider_joint_param::COUNT],
    pub disabled_collisions: bool,
    pub solver_priority: i64,
    /// `Generic6DOFJoint3D` flags, indexed by axis then flag.
    pub generic_flags: [[bool; 8]; 3],
    pub angular_target_rotation: Vector3,
}

impl Default for Joint3D {
    fn default() -> Self {
        let mut params = [0.0; joint_param::COUNT];
        params[joint_param::BIAS] = 0.3;
        params[joint_param::MAX_BIAS] = 3.0;
        params[joint_param::MAX_FORCE] = f32::INFINITY;
        let mut pin_params = [0.0; pin_joint_param::COUNT];
        pin_params[pin_joint_param::BIAS] = 0.3;
        pin_params[pin_joint_param::DAMPING] = 1.0;
        let mut hinge_params = [0.0; hinge_joint_param::COUNT];
        hinge_params[hinge_joint_param::BIAS] = 0.3;
        hinge_params[hinge_joint_param::LIMIT_BIAS] = 0.3;
        hinge_params[hinge_joint_param::LIMIT_SOFTNESS] = 0.9;
        hinge_params[hinge_joint_param::LIMIT_RELAXATION] = 1.0;
        Self {
            kind: joint_type::PIN,
            body_a: Rid::none(),
            body_b: Rid::none(),
            transform: Transform3D::IDENTITY,
            anchor_a: Vector3::ZERO,
            anchor_b: Vector3::ZERO,
            params,
            pin_params,
            pin_flags: [false; pin_joint_param::COUNT],
            hinge_params,
            hinge_flags: [false; hinge_joint_flag::COUNT],
            slider_params: [0.0; slider_joint_param::COUNT],
            disabled_collisions: false,
            solver_priority: 0,
            generic_flags: [[false; 8]; 3],
            angular_target_rotation: Vector3::ZERO,
        }
    }
}

/// Solves every joint against `bodies`, which must be the bodies of one space.
pub fn solve(bodies: &mut [(Rid, Body3D)], joints: &[Joint3D], delta: f32) {
    if delta <= 0.0 {
        return;
    }
    for joint in joints {
        let a_index = bodies.iter().position(|(rid, _)| *rid == joint.body_a);
        let b_index = bodies.iter().position(|(rid, _)| *rid == joint.body_b);
        let (Some(a_index), Some(b_index)) = (a_index, b_index) else {
            continue;
        };
        if a_index == b_index {
            continue;
        }
        if !is_dynamic(&bodies[a_index].1) && !is_dynamic(&bodies[b_index].1) {
            continue;
        }
        match joint.kind {
            joint_type::PIN | joint_type::HINGE => {
                solve_point(bodies, a_index, b_index, joint, delta)
            }
            _ => {}
        }
    }
}

fn is_dynamic(body: &Body3D) -> bool {
    body.mode == body_mode::RIGID && !body.sleeping
}

fn solve_point(
    bodies: &mut [(Rid, Body3D)],
    a_index: usize,
    b_index: usize,
    joint: &Joint3D,
    delta: f32,
) {
    let pa = bodies[a_index].1.transform * joint.anchor_a;
    let pb = bodies[b_index].1.transform * joint.anchor_b;
    let error = pb - pa;
    let bias = (error * joint.params[joint_param::BIAS] / delta)
        .limit_length(Some(joint.params[joint_param::MAX_BIAS]));
    let relative = bodies[b_index].1.linear_velocity - bodies[a_index].1.linear_velocity;
    let inverse_a = bodies[a_index].1.inverse_mass();
    let inverse_b = bodies[b_index].1.inverse_mass();
    let total = inverse_a + inverse_b;
    if total <= 1.0e-9 {
        return;
    }
    let mut impulse = (-bias - relative) * (1.0 / total);
    let max_impulse = joint.params[joint_param::MAX_FORCE] * delta;
    impulse = impulse.limit_length(Some(max_impulse));
    if is_dynamic(&bodies[a_index].1) {
        bodies[a_index].1.linear_velocity -= impulse * inverse_a;
        bodies[a_index].1.wake_up();
    }
    if is_dynamic(&bodies[b_index].1) {
        bodies[b_index].1.linear_velocity += impulse * inverse_b;
        bodies[b_index].1.wake_up();
    }
}

/// Distance between the two anchors, used by the joint test.
pub fn anchor_distance(bodies: &[(Rid, Body3D)], joint: &Joint3D) -> Option<f32> {
    let a = &bodies.iter().find(|(rid, _)| *rid == joint.body_a)?.1;
    let b = &bodies.iter().find(|(rid, _)| *rid == joint.body_b)?.1;
    Some(((b.transform * joint.anchor_b) - (a.transform * joint.anchor_a)).length())
}

/// Recomputes the local anchors of `joint` from the current body transforms.
/// Bodies that are missing leave their anchor at zero.
pub fn rebind_anchors(joint: &mut Joint3D, bodies: &[(Rid, Body3D)]) {
    let anchor = joint.transform.origin;
    let local = |rid: Rid| {
        bodies
            .iter()
            .find(|(body_rid, _)| *body_rid == rid)
            .map(|(_, body)| body.transform.affine_inverse() * anchor)
            .unwrap_or(Vector3::ZERO)
    };
    joint.anchor_a = local(joint.body_a);
    joint.anchor_b = local(joint.body_b);
}

/// Unit vector of the joint axis in world space (hinge and slider).
pub fn axis_of(joint: &Joint3D) -> Vector3 {
    joint.transform.basis.rows[2].normalized()
}
