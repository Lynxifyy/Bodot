//! 2D joints: pin, groove and damped spring, solved as velocity constraints
//! after the contact solver. Upstream's joint set also has 3D-only types; the
//! 2D server exposes exactly these three.

use super::space::DynamicBody;
use super::*;

/// `PhysicsServer2D::JointType`.
pub mod joint_type {
    pub const PIN: i64 = 0;
    pub const GROOVE: i64 = 1;
    pub const DAMPED_SPRING: i64 = 2;
}

/// `PhysicsServer2D::JointParameter`.
pub mod joint_param {
    pub const BIAS: usize = 0;
    pub const MAX_BIAS: usize = 1;
    pub const MAX_FORCE: usize = 2;
    pub const COUNT: usize = 3;
}

/// `PhysicsServer2D::PinJointParam`.
pub mod pin_joint_param {
    pub const SOFTNESS: usize = 0;
    pub const LIMIT_UPPER: usize = 1;
    pub const LIMIT_LOWER: usize = 2;
    pub const MOTOR_TARGET_VELOCITY: usize = 3;
    pub const COUNT: usize = 4;
}

/// `PhysicsServer2D::PinJointFlag`.
pub mod pin_joint_flag {
    pub const ANGULAR_LIMIT_ENABLED: usize = 0;
    pub const COUNT: usize = 1;
}

/// `PhysicsServer2D::DampedSpringParam`.
pub mod damped_spring_joint_param {
    pub const REST_LENGTH: usize = 0;
    pub const STIFFNESS: usize = 1;
    pub const DAMPING: usize = 2;
    pub const COUNT: usize = 3;
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub kind: i64,
    pub body_a: Rid,
    pub body_b: Rid,
    pub anchor_a: Vector2,
    pub anchor_b: Vector2,
    pub groove_a: Vector2,
    pub groove_b: Vector2,
    pub params: [real; joint_param::COUNT],
    pub pin_params: [real; pin_joint_param::COUNT],
    pub pin_flags: [bool; pin_joint_flag::COUNT],
    pub spring_params: [real; damped_spring_joint_param::COUNT],
    pub disabled_collisions: bool,
}

impl Default for Joint {
    fn default() -> Self {
        let mut params = [0.0; joint_param::COUNT];
        params[joint_param::BIAS] = 0.3;
        params[joint_param::MAX_BIAS] = 3.0;
        params[joint_param::MAX_FORCE] = real::INFINITY;
        let mut spring_params = [0.0; damped_spring_joint_param::COUNT];
        spring_params[damped_spring_joint_param::STIFFNESS] = 20.0;
        spring_params[damped_spring_joint_param::DAMPING] = 1.5;
        Self {
            kind: joint_type::PIN,
            body_a: Rid::none(),
            body_b: Rid::none(),
            anchor_a: Vector2::ZERO,
            anchor_b: Vector2::ZERO,
            groove_a: Vector2::ZERO,
            groove_b: Vector2::ZERO,
            params,
            pin_params: [0.0; pin_joint_param::COUNT],
            pin_flags: [false; pin_joint_flag::COUNT],
            spring_params,
            disabled_collisions: false,
        }
    }
}

impl Joint {
    pub fn clear(&mut self) {
        *self = Joint::default();
    }
}

pub(crate) fn solve(bodies: &mut [DynamicBody], joints: &[Joint], delta: real) {
    for joint in joints {
        let Some(a_index) = bodies.iter().position(|entry| entry.rid == joint.body_a) else {
            continue;
        };
        let Some(b_index) = bodies.iter().position(|entry| entry.rid == joint.body_b) else {
            continue;
        };
        if a_index == b_index {
            continue;
        }
        match joint.kind {
            joint_type::PIN => solve_pin(bodies, a_index, b_index, joint, delta),
            joint_type::GROOVE => solve_groove(bodies, a_index, b_index, joint, delta),
            joint_type::DAMPED_SPRING => solve_spring(bodies, a_index, b_index, joint, delta),
            _ => {}
        }
    }
}

fn solve_pin(
    bodies: &mut [DynamicBody],
    a_index: usize,
    b_index: usize,
    joint: &Joint,
    delta: real,
) {
    let (pa, pb, ra, rb, inverse_mass_a, inverse_mass_b, inverse_inertia_a, inverse_inertia_b) = {
        let a = &bodies[a_index];
        let b = &bodies[b_index];
        let pa = a.body.transform * joint.anchor_a;
        let pb = b.body.transform * joint.anchor_b;
        (
            pa,
            pb,
            pa - a.body.transform.get_origin(),
            pb - b.body.transform.get_origin(),
            a.inverse_mass,
            b.inverse_mass,
            a.inverse_inertia,
            b.inverse_inertia,
        )
    };
    let error = pb - pa;
    let bias = (error * joint.params[joint_param::BIAS] / delta)
        .limit_length(Some(joint.params[joint_param::MAX_BIAS]));
    let relative = anchor_velocity(&bodies[b_index], rb) - anchor_velocity(&bodies[a_index], ra);
    let target = -bias;
    let k11 = inverse_mass_a
        + inverse_mass_b
        + inverse_inertia_a * ra.y * ra.y
        + inverse_inertia_b * rb.y * rb.y;
    let k12 = -inverse_inertia_a * ra.x * ra.y - inverse_inertia_b * rb.x * rb.y;
    let k22 = inverse_mass_a
        + inverse_mass_b
        + inverse_inertia_a * ra.x * ra.x
        + inverse_inertia_b * rb.x * rb.x;
    let determinant = k11 * k22 - k12 * k12;
    if determinant.abs() <= 1.0e-12 {
        return;
    }
    let rhs = target - relative;
    let mut impulse = Vector2::new(
        (k22 * rhs.x - k12 * rhs.y) / determinant,
        (k11 * rhs.y - k12 * rhs.x) / determinant,
    );
    let max_impulse = joint.params[joint_param::MAX_FORCE] * delta;
    impulse = impulse.limit_length(Some(max_impulse));
    apply_anchor_impulse(&mut bodies[b_index], impulse, rb);
    apply_anchor_impulse(&mut bodies[a_index], -impulse, ra);
}

fn solve_groove(
    bodies: &mut [DynamicBody],
    a_index: usize,
    b_index: usize,
    joint: &Joint,
    delta: real,
) {
    let (axis, pa, pb, ra, rb) = {
        let a = &bodies[a_index];
        let b = &bodies[b_index];
        let axis = (a.body.transform.basis_xform(joint.groove_b)
            - a.body.transform.basis_xform(joint.groove_a))
        .normalized();
        let pa = a.body.transform * joint.anchor_a;
        let pb = b.body.transform * joint.anchor_b;
        (
            axis,
            pa,
            pb,
            pa - a.body.transform.get_origin(),
            pb - b.body.transform.get_origin(),
        )
    };
    if axis.length_squared() <= 0.0 {
        return;
    }
    let normal = axis.orthogonal();
    let error = (pb - pa).dot(normal);
    let bias = (error * joint.params[joint_param::BIAS] / delta).clamp(
        -joint.params[joint_param::MAX_BIAS],
        joint.params[joint_param::MAX_BIAS],
    );
    let relative = anchor_velocity(&bodies[b_index], rb) - anchor_velocity(&bodies[a_index], ra);
    let rn_a = ra.cross(normal);
    let rn_b = rb.cross(normal);
    let k = bodies[a_index].inverse_mass
        + bodies[b_index].inverse_mass
        + bodies[a_index].inverse_inertia * rn_a * rn_a
        + bodies[b_index].inverse_inertia * rn_b * rn_b;
    if k <= 1.0e-12 {
        return;
    }
    let lambda = (-bias - relative.dot(normal)) / k;
    let max_impulse = joint.params[joint_param::MAX_FORCE] * delta;
    let lambda = lambda.clamp(-max_impulse, max_impulse);
    let impulse = normal * lambda;
    apply_anchor_impulse(&mut bodies[b_index], impulse, rb);
    apply_anchor_impulse(&mut bodies[a_index], -impulse, ra);
}

fn solve_spring(
    bodies: &mut [DynamicBody],
    a_index: usize,
    b_index: usize,
    joint: &Joint,
    delta: real,
) {
    let (pa, pb, ra, rb) = {
        let a = &bodies[a_index];
        let b = &bodies[b_index];
        let pa = a.body.transform * joint.anchor_a;
        let pb = b.body.transform * joint.anchor_b;
        (
            pa,
            pb,
            pa - a.body.transform.get_origin(),
            pb - b.body.transform.get_origin(),
        )
    };
    let delta_position = pb - pa;
    let length = delta_position.length();
    if length <= 1.0e-9 {
        return;
    }
    let direction = delta_position * (1.0 / length);
    let relative = anchor_velocity(&bodies[b_index], rb) - anchor_velocity(&bodies[a_index], ra);
    let along = relative.dot(direction);
    let rest = joint.spring_params[damped_spring_joint_param::REST_LENGTH];
    let stiffness = joint.spring_params[damped_spring_joint_param::STIFFNESS];
    let damping = joint.spring_params[damped_spring_joint_param::DAMPING];
    let force = stiffness * (rest - length) - damping * along;
    let impulse = direction * (force * delta);
    apply_anchor_impulse(&mut bodies[b_index], impulse, rb);
    apply_anchor_impulse(&mut bodies[a_index], -impulse, ra);
}

fn anchor_velocity(body: &DynamicBody, r: Vector2) -> Vector2 {
    body.body.linear_velocity
        + Vector2::new(
            -body.body.angular_velocity * r.y,
            body.body.angular_velocity * r.x,
        )
}

fn apply_anchor_impulse(body: &mut DynamicBody, impulse: Vector2, r: Vector2) {
    body.body.linear_velocity += impulse * body.inverse_mass;
    body.body.angular_velocity += r.cross(impulse) * body.inverse_inertia;
}
