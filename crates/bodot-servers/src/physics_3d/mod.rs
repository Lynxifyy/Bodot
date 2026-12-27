//! `PhysicsServer3D`: spaces, bodies, areas, shapes and joints.
//!
//! Upstream references: `servers/physics_3d/physics_server_3d_enums.h`,
//! `modules/godot_physics_3d/godot_step_3d.cpp` and
//! `modules/godot_physics_3d/godot_body_pair_3d.cpp`. The step pipeline follows
//! their order: integrate forces, collect AABB pairs, build contacts, solve
//! joints, solve contacts and apply position correction. Sphere/box and box/box
//! contacts are narrow phase; other shape pairs use their world AABBs. Intentional
//! differences are listed in `PARITY_LOG.md`.

pub mod api;
pub mod collide;
pub mod direct;
pub mod joints;
pub mod shape;

use bodot_core::math::{Basis, Transform3D, Vector3};
use bodot_core::object::{class_db, method, register_class, ClassInfo, Object};
use bodot_core::rid::{Rid, RidAllocator};
use bodot_core::variant::{Callable, Dictionary, Variant, VariantType};

mod methods_extra;
mod soft_body;
use methods_extra::*;
use shape::ShapeData3D;
use soft_body::*;
pub use soft_body::{soft_body_snapshot, SoftBody3D};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub mod body_mode {
    pub const STATIC: i64 = 0;
    pub const KINEMATIC: i64 = 1;
    pub const RIGID: i64 = 2;
}

pub mod body_param {
    pub const BOUNCE: usize = 0;
    pub const FRICTION: usize = 1;
    pub const MASS: usize = 2;
    pub const INERTIA: usize = 3;
    pub const CENTER_OF_MASS: usize = 4;
    pub const GRAVITY_SCALE: usize = 5;
    pub const LINEAR_DAMP_MODE: usize = 6;
    pub const ANGULAR_DAMP_MODE: usize = 7;
    pub const LINEAR_DAMP: usize = 8;
    pub const ANGULAR_DAMP: usize = 9;
    pub const COUNT: usize = 10;
}

/// `PhysicsServer3D::BodyDampMode`.
pub mod body_damp_mode {
    pub const COMBINE: i64 = 0;
    pub const REPLACE: i64 = 1;
}

pub mod body_state {
    pub const TRANSFORM: i64 = 0;
    pub const LINEAR_VELOCITY: i64 = 1;
    pub const ANGULAR_VELOCITY: i64 = 2;
    pub const SLEEPING: i64 = 3;
    pub const CAN_SLEEP: i64 = 4;
}

pub mod area_param {
    pub const GRAVITY_OVERRIDE_MODE: usize = 0;
    pub const GRAVITY: usize = 1;
    pub const GRAVITY_VECTOR: usize = 2;
    pub const GRAVITY_IS_POINT: usize = 3;
    pub const LINEAR_DAMP: usize = 4;
    pub const ANGULAR_DAMP: usize = 5;
    pub const PRIORITY: usize = 6;
    pub const COUNT: usize = 7;
}

pub mod space_param {
    pub const CONTACT_RECYCLE_RADIUS: usize = 0;
    pub const CONTACT_MAX_SEPARATION: usize = 1;
    pub const CONTACT_MAX_ALLOWED_PENETRATION: usize = 2;
    pub const CONTACT_DEFAULT_BIAS: usize = 3;
    pub const BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD: usize = 4;
    pub const BODY_ANGULAR_VELOCITY_SLEEP_THRESHOLD: usize = 5;
    pub const BODY_TIME_TO_SLEEP: usize = 6;
    pub const SOLVER_ITERATIONS: usize = 7;
    pub const COUNT: usize = 8;
}

pub mod process_info {
    pub const ACTIVE_OBJECTS: i64 = 0;
    pub const COLLISION_PAIRS: i64 = 1;
    pub const ISLAND_COUNT: i64 = 2;
}

#[derive(Clone, Debug)]
pub struct ShapeInstance3D {
    pub shape: Rid,
    pub transform: Transform3D,
    pub disabled: bool,
}

impl Default for ShapeInstance3D {
    fn default() -> Self {
        Self {
            shape: Rid::none(),
            transform: Transform3D::IDENTITY,
            disabled: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Body3D {
    pub mode: i64,
    pub transform: Transform3D,
    pub linear_velocity: Vector3,
    pub angular_velocity: Vector3,
    pub constant_force: Vector3,
    pub params: [f32; body_param::COUNT],
    pub shapes: Vec<ShapeInstance3D>,
    pub space: Option<Rid>,
    pub layer: u32,
    pub mask: u32,
    pub object_id: u64,
    pub sleeping: bool,
    pub can_sleep: bool,
    pub sleep_timer: f32,
    pub lock_rotation: bool,
    pub constant_torque: Vector3,
    pub collision_priority: f32,
    pub max_contacts_reported: i64,
    pub ccd: bool,
    /// Per-axis motion locks (`body_set_axis_lock`).
    pub axis_lock: [bool; 3],
    pub omit_force_integration: bool,
    pub exceptions: Vec<Rid>,
    /// Diagonal inertia in the body's local space, derived from its shapes.
    pub inertia: Vector3,
    /// `BODY_PARAM_CENTER_OF_MASS`, in the body's local frame.
    pub center_of_mass: Vector3,
    pub force_integration_callback: Option<Callable>,
    pub state_sync_callback: Option<Callable>,
    pub ray_pickable: bool,
    /// Contacts reported to `RigidBody3D` after the last step.
    pub contact_count: i64,
}

impl Default for Body3D {
    fn default() -> Self {
        let mut params = [0.0; body_param::COUNT];
        params[body_param::MASS] = 1.0;
        params[body_param::GRAVITY_SCALE] = 1.0;
        Self {
            mode: body_mode::RIGID,
            transform: Transform3D::IDENTITY,
            linear_velocity: Vector3::ZERO,
            angular_velocity: Vector3::ZERO,
            constant_force: Vector3::ZERO,
            params,
            shapes: Vec::new(),
            space: None,
            layer: 1,
            mask: 1,
            object_id: 0,
            sleeping: false,
            can_sleep: true,
            sleep_timer: 0.0,
            lock_rotation: false,
            constant_torque: Vector3::ZERO,
            collision_priority: 1.0,
            max_contacts_reported: 0,
            ccd: false,
            axis_lock: [false; 3],
            omit_force_integration: false,
            exceptions: Vec::new(),
            inertia: Vector3::ZERO,
            center_of_mass: Vector3::ZERO,
            force_integration_callback: None,
            state_sync_callback: None,
            ray_pickable: true,
            contact_count: 0,
        }
    }
}

impl Body3D {
    pub fn mass(&self) -> f32 {
        self.params[body_param::MASS].max(0.0)
    }

    pub fn inverse_mass(&self) -> f32 {
        if self.mode != body_mode::RIGID || self.mass() <= 0.0 {
            0.0
        } else {
            1.0 / self.mass()
        }
    }

    pub fn wake_up(&mut self) {
        self.sleeping = false;
        self.sleep_timer = 0.0;
    }

    /// Inverse diagonal inertia, zero on locked axes and for static bodies.
    pub fn inverse_inertia(&self) -> Vector3 {
        if self.mode != body_mode::RIGID || self.mass() <= 0.0 {
            return Vector3::ZERO;
        }
        let lock = self.lock_rotation;
        Vector3::new(
            if lock || self.axis_lock[0] || self.inertia.x <= 0.0 {
                0.0
            } else {
                1.0 / self.inertia.x
            },
            if lock || self.axis_lock[1] || self.inertia.y <= 0.0 {
                0.0
            } else {
                1.0 / self.inertia.y
            },
            if lock || self.axis_lock[2] || self.inertia.z <= 0.0 {
                0.0
            } else {
                1.0 / self.inertia.z
            },
        )
    }

    /// World-space inverse inertia applied to a world-space torque. The stored
    /// inertia tensor is diagonal in local space, so the torque is rotated into
    /// the body frame and the result back out.
    pub fn apply_inverse_inertia(&self, torque: Vector3) -> Vector3 {
        let local = self.transform.basis.xform_inv(torque) * self.inverse_inertia();
        self.transform.basis.xform(local)
    }

    /// Diagonal inertia from the body's shapes, split evenly across them.
    pub fn recompute_inertia(&mut self) {
        let mass = self.mass();
        let count = self.shapes.len().max(1) as f32;
        let share = mass / count;
        let mut inertia = Vector3::ZERO;
        for instance in &self.shapes {
            if let Some(data) = shape_data(instance.shape) {
                inertia += shape_inertia(&data, share);
            }
        }
        if self.shapes.is_empty() {
            inertia = Vector3::new(share, share, share);
        }
        self.inertia = inertia;
    }
}

/// Diagonal inertia of a uniform shape of `mass` about its centre.
fn shape_inertia(shape: &ShapeData3D, mass: f32) -> Vector3 {
    match shape {
        ShapeData3D::Sphere { radius } => {
            let value = 0.4 * mass * radius * radius;
            Vector3::new(value, value, value)
        }
        ShapeData3D::Box { size } => Vector3::new(
            mass / 12.0 * (size.y * size.y + size.z * size.z),
            mass / 12.0 * (size.x * size.x + size.z * size.z),
            mass / 12.0 * (size.x * size.x + size.y * size.y),
        ),
        ShapeData3D::Capsule { radius, height } => {
            let radial = mass / 12.0 * (3.0 * radius * radius + height * height);
            Vector3::new(radial, 0.5 * mass * radius * radius, radial)
        }
        ShapeData3D::Cylinder { radius, height } => {
            let radial = mass / 12.0 * (3.0 * radius * radius + height * height);
            Vector3::new(radial, 0.5 * mass * radius * radius, radial)
        }
        _ => {
            let (min, max) = collide::shape_aabb(shape, Transform3D::IDENTITY);
            let size = max - min;
            Vector3::new(
                mass / 12.0 * (size.y * size.y + size.z * size.z),
                mass / 12.0 * (size.x * size.x + size.z * size.z),
                mass / 12.0 * (size.x * size.x + size.y * size.y),
            )
        }
    }
}

#[derive(Clone, Debug)]
pub struct Area3D {
    pub transform: Transform3D,
    pub shapes: Vec<ShapeInstance3D>,
    pub params: [f32; area_param::COUNT],
    pub gravity_vector: Vector3,
    pub layer: u32,
    pub mask: u32,
    pub monitorable: bool,
    pub object_id: u64,
    pub space: Option<Rid>,
    pub monitor_callback: Option<Callable>,
    pub area_monitor_callback: Option<Callable>,
    pub previous_bodies: Vec<(Rid, i64, i64)>,
    pub previous_areas: Vec<(Rid, i64, i64)>,
}

impl Default for Area3D {
    fn default() -> Self {
        let mut params = [0.0; area_param::COUNT];
        params[area_param::GRAVITY] = 9.8;
        params[area_param::LINEAR_DAMP] = 0.1;
        params[area_param::ANGULAR_DAMP] = 0.1;
        Self {
            transform: Transform3D::IDENTITY,
            shapes: Vec::new(),
            params,
            gravity_vector: Vector3::new(0.0, -1.0, 0.0),
            layer: 1,
            mask: 1,
            monitorable: false,
            object_id: 0,
            space: None,
            monitor_callback: None,
            area_monitor_callback: None,
            previous_bodies: Vec::new(),
            previous_areas: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Space3D {
    pub active: bool,
    pub gravity_vector: Vector3,
    pub gravity_magnitude: f32,
    pub params: [f32; space_param::COUNT],
    /// Upstream's default gravity area damping; explicit areas add to it.
    pub default_linear_damp: f32,
    pub default_angular_damp: f32,
    pub bodies: Vec<Rid>,
    pub areas: Vec<Rid>,
    pub soft_bodies: Vec<Rid>,
    pub steps: u64,
    pub last_contacts: usize,
}

impl Default for Space3D {
    fn default() -> Self {
        let mut params = [0.0; space_param::COUNT];
        params[space_param::CONTACT_RECYCLE_RADIUS] = 0.01;
        params[space_param::CONTACT_MAX_SEPARATION] = 0.05;
        params[space_param::CONTACT_MAX_ALLOWED_PENETRATION] = 0.01;
        params[space_param::CONTACT_DEFAULT_BIAS] = 0.8;
        params[space_param::BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD] = 0.1;
        params[space_param::BODY_ANGULAR_VELOCITY_SLEEP_THRESHOLD] =
            8.0 * std::f32::consts::PI / 180.0;
        params[space_param::BODY_TIME_TO_SLEEP] = 0.5;
        params[space_param::SOLVER_ITERATIONS] = 16.0;
        Self {
            active: true,
            gravity_vector: Vector3::new(0.0, -1.0, 0.0),
            gravity_magnitude: 9.8,
            params,
            default_linear_damp: 0.1,
            default_angular_damp: 0.1,
            bodies: Vec::new(),
            areas: Vec::new(),
            soft_bodies: Vec::new(),
            steps: 0,
            last_contacts: 0,
        }
    }
}

pub struct PhysicsServer3D {
    pub spaces: RidAllocator<Space3D>,
    pub bodies: RidAllocator<Body3D>,
    pub areas: RidAllocator<Area3D>,
    pub shapes: RidAllocator<ShapeData3D>,
    pub joints: RidAllocator<joints::Joint3D>,
    pub soft_bodies: RidAllocator<SoftBody3D>,
    /// `shape_set_margin` values, keyed by the shape rid.
    pub shape_margins: Mutex<std::collections::HashMap<Rid, f32>>,
    /// Raw data of `custom_shape_create` shapes, keyed by the shape rid.
    pub custom_shapes: Mutex<std::collections::HashMap<Rid, Variant>>,
    pub active: AtomicBool,
    pub step_lock: Mutex<()>,
}

impl Default for PhysicsServer3D {
    fn default() -> Self {
        Self {
            spaces: RidAllocator::new(),
            bodies: RidAllocator::new(),
            areas: RidAllocator::new(),
            shapes: RidAllocator::new(),
            joints: RidAllocator::new(),
            soft_bodies: RidAllocator::new(),
            shape_margins: Mutex::new(std::collections::HashMap::new()),
            custom_shapes: Mutex::new(std::collections::HashMap::new()),
            active: AtomicBool::new(true),
            step_lock: Mutex::new(()),
        }
    }
}

pub fn physics_server_3d() -> &'static PhysicsServer3D {
    static SERVER: OnceLock<PhysicsServer3D> = OnceLock::new();
    SERVER.get_or_init(PhysicsServer3D::default)
}

/// Test helper: drop every resource so tests do not share state.
pub fn reset_physics_server_3d() {
    let server = physics_server_3d();
    let _guard = server.step_lock.lock().unwrap_or_else(|e| e.into_inner());
    for rid in server.bodies.iter_live() {
        server.bodies.free(rid);
    }
    for rid in server.areas.iter_live() {
        server.areas.free(rid);
    }
    for rid in server.spaces.iter_live() {
        server.spaces.free(rid);
    }
    for rid in server.shapes.iter_live() {
        server.shapes.free(rid);
    }
    for rid in server.joints.iter_live() {
        server.joints.free(rid);
    }
    for rid in server.soft_bodies.iter_live() {
        server.soft_bodies.free(rid);
    }
}

pub fn body_snapshot(rid: Rid) -> Option<Body3D> {
    physics_server_3d().bodies.get(rid)
}

pub fn area_snapshot(rid: Rid) -> Option<Area3D> {
    physics_server_3d().areas.get(rid)
}

pub fn space_snapshot(rid: Rid) -> Option<Space3D> {
    physics_server_3d().spaces.get(rid)
}

pub fn shape_data(rid: Rid) -> Option<ShapeData3D> {
    physics_server_3d().shapes.get(rid)
}

pub fn set_body(rid: Rid, body: Body3D) {
    physics_server_3d()
        .bodies
        .with_mut(rid, |slot| *slot = body);
}

/// Advances every active space by `delta` seconds.
pub fn step(delta: f32) {
    if delta <= 0.0 {
        return;
    }
    let server = physics_server_3d();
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
        soft_body::step_soft_bodies(space_rid, &space, delta);
    }
}

fn gravity_of(space: &Space3D, area: Option<&Area3D>) -> Vector3 {
    match area {
        Some(area) => {
            let magnitude = area.params[area_param::GRAVITY];
            let direction = if area.gravity_vector.length_squared() > 0.0 {
                area.gravity_vector.normalized()
            } else {
                space.gravity_vector.normalized()
            };
            direction * magnitude
        }
        None => space.gravity_vector.normalized() * space.gravity_magnitude,
    }
}

fn area_for_body(space: &Space3D, position: Vector3) -> Option<Area3D> {
    let mut best: Option<Area3D> = None;
    for area_rid in &space.areas {
        let Some(area) = area_snapshot(*area_rid) else {
            continue;
        };
        if area.params[area_param::GRAVITY_OVERRIDE_MODE] as i64 == 0 {
            continue;
        }
        let inside = area.shapes.is_empty()
            || area.shapes.iter().any(|instance| {
                shape_data(instance.shape)
                    .map(|data| data.contains_point(area.transform * instance.transform, position))
                    .unwrap_or(false)
            });
        if !inside {
            continue;
        }
        let better = best
            .as_ref()
            .map(|current| {
                area.params[area_param::PRIORITY] >= current.params[area_param::PRIORITY]
            })
            .unwrap_or(true);
        if better {
            best = Some(area);
        }
    }
    best
}

fn step_space(space_rid: Rid, space: &Space3D, delta: f32) {
    let mut entries: Vec<(Rid, Body3D)> = space
        .bodies
        .iter()
        .filter_map(|rid| body_snapshot(*rid).map(|body| (*rid, body)))
        .collect();
    let snapshot = entries.clone();

    for (rid, body) in entries.iter_mut() {
        let rid = *rid;
        if body.mode != body_mode::RIGID || body.sleeping {
            continue;
        }
        if body.omit_force_integration {
            continue;
        }
        let area = area_for_body(space, body.transform.origin);
        let gravity = gravity_of(space, area.as_ref());
        let body_linear = body.params[body_param::LINEAR_DAMP];
        let body_angular = body.params[body_param::ANGULAR_DAMP];
        let linear_damp =
            if body.params[body_param::LINEAR_DAMP_MODE] as i64 == body_damp_mode::REPLACE {
                body_linear
            } else {
                space.default_linear_damp
                    + body_linear
                    + area
                        .as_ref()
                        .map(|area| area.params[area_param::LINEAR_DAMP])
                        .unwrap_or(0.0)
            };
        let angular_damp =
            if body.params[body_param::ANGULAR_DAMP_MODE] as i64 == body_damp_mode::REPLACE {
                body_angular
            } else {
                space.default_angular_damp
                    + body_angular
                    + area
                        .as_ref()
                        .map(|area| area.params[area_param::ANGULAR_DAMP])
                        .unwrap_or(0.0)
            };
        let scale = body.params[body_param::GRAVITY_SCALE];

        // Upstream damps existing velocity first, then applies acceleration.
        body.linear_velocity *= (1.0 - linear_damp * delta).max(0.0);
        body.angular_velocity *= (1.0 - angular_damp * delta).max(0.0);
        body.linear_velocity +=
            (gravity * scale + body.constant_force * body.inverse_mass()) * delta;
        if !body.lock_rotation {
            body.angular_velocity += body.apply_inverse_inertia(body.constant_torque) * delta;
        }
        for axis in 0..3 {
            if body.axis_lock[axis] {
                body.linear_velocity[axis] = 0.0;
                body.angular_velocity[axis] = 0.0;
            }
        }

        let motion = body.linear_velocity * delta;
        if body.ccd && motion.length_squared() > 1.0e-8 {
            if let Some(hit) = collide::sweep(body, motion, &snapshot, &[rid]) {
                if hit.safe < 1.0 {
                    body.transform.origin += motion * hit.safe.max(0.0);
                    let normal_velocity = body.linear_velocity.dot(hit.normal);
                    if normal_velocity < 0.0 {
                        body.linear_velocity -= hit.normal * normal_velocity;
                    }
                    continue;
                }
            }
        }

        let origin = body.transform.origin + motion;
        let basis = if body.angular_velocity.length_squared() > 0.0 {
            let axis = body.angular_velocity.normalized();
            let angle = body.angular_velocity.length() * delta;
            (Basis::from_axis_angle(axis, angle) * body.transform.basis).orthonormalized()
        } else {
            body.transform.basis
        };
        body.transform = Transform3D::new(basis, origin);
    }

    let mut order: Vec<usize> = (0..entries.len()).collect();
    let aabbs: Vec<Option<(Vector3, Vector3)>> = entries
        .iter()
        .map(|(_, body)| collide::body_aabb(body))
        .collect();
    order.sort_by(|a, b| {
        let key_a = aabbs[*a].map(|(min, _)| min.x).unwrap_or(f32::INFINITY);
        let key_b = aabbs[*b].map(|(min, _)| min.x).unwrap_or(f32::INFINITY);
        key_a.total_cmp(&key_b).then_with(|| a.cmp(b))
    });

    let mut contacts: Vec<(usize, usize, collide::Contact3D)> = Vec::new();
    for position in 0..order.len() {
        let a = order[position];
        let Some((a_min, a_max)) = aabbs[a] else {
            continue;
        };
        for &b in order.iter().skip(position + 1) {
            let Some((b_min, b_max)) = aabbs[b] else {
                continue;
            };
            if b_min.x > a_max.x {
                break;
            }
            if b_min.y > a_max.y || a_min.y > b_max.y || b_min.z > a_max.z || a_min.z > b_max.z {
                continue;
            }
            let (first, second) = (&entries[a].1, &entries[b].1);
            if first.mode != body_mode::RIGID && second.mode != body_mode::RIGID {
                continue;
            }
            if first.mode == body_mode::RIGID
                && second.mode == body_mode::RIGID
                && first.sleeping
                && second.sleeping
            {
                continue;
            }
            if first.layer & second.mask == 0 && second.layer & first.mask == 0 {
                continue;
            }
            if first.exceptions.contains(&entries[b].0) || second.exceptions.contains(&entries[a].0)
            {
                continue;
            }
            if let Some(contact) = collide::body_contact(first, second) {
                contacts.push((a, b, contact));
            }
        }
    }

    // A sleeping body behaves as static until an awake neighbour wakes it.
    let wake_speed2 = space.params[space_param::BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD].powi(2);
    for (a, b, _) in &contacts {
        for (awake, sleeping) in [(*a, *b), (*b, *a)] {
            if entries[awake].1.mode == body_mode::RIGID
                && !entries[awake].1.sleeping
                && entries[sleeping].1.mode == body_mode::RIGID
                && entries[sleeping].1.sleeping
                && entries[awake].1.linear_velocity.length_squared() > wake_speed2
            {
                entries[sleeping].1.wake_up();
            }
        }
    }

    let slop = space.params[space_param::CONTACT_MAX_ALLOWED_PENETRATION];
    let contact_bias = space.params[space_param::CONTACT_DEFAULT_BIAS];
    let mut states: Vec<ContactState> = contacts
        .iter()
        .filter_map(|(a, b, contact)| {
            contact_state(
                &entries,
                *a,
                *b,
                contact,
                contact_bias / delta.max(0.0001),
                slop,
            )
        })
        .collect();
    let iterations = space.params[space_param::SOLVER_ITERATIONS].max(1.0) as usize;
    solve_contacts(&mut entries, &mut states, iterations);
    let joint_list: Vec<joints::Joint3D> = physics_server_3d()
        .joints
        .iter_live()
        .into_iter()
        .filter_map(|rid| physics_server_3d().joints.with(rid, |joint| joint.clone()))
        .filter(|joint| {
            entries
                .iter()
                .any(|(rid, _)| *rid == joint.body_a || *rid == joint.body_b)
        })
        .collect();
    joints::solve(&mut entries, &joint_list, delta);
    for (rid, body) in entries {
        set_body(rid, body);
    }
    let contact_count = contacts.len();
    update_areas_3d(space_rid);
    physics_server_3d().spaces.with_mut(space_rid, |space| {
        space.steps += 1;
        space.last_contacts = contact_count;
    });
}

fn solver_inverse_mass(body: &Body3D) -> f32 {
    if body.mode == body_mode::RIGID && !body.sleeping {
        body.inverse_mass()
    } else {
        0.0
    }
}

fn solver_inverse_inertia(body: &Body3D, torque: Vector3) -> Vector3 {
    if body.mode == body_mode::RIGID && !body.sleeping {
        body.apply_inverse_inertia(torque)
    } else {
        Vector3::ZERO
    }
}

fn velocity_at(body: &Body3D, r: Vector3) -> Vector3 {
    body.linear_velocity + body.angular_velocity.cross(r)
}

fn apply_contact_impulse(body: &mut Body3D, impulse: Vector3, r: Vector3) {
    if body.mode != body_mode::RIGID || body.sleeping {
        return;
    }
    body.linear_velocity += impulse * body.inverse_mass();
    body.angular_velocity += body.apply_inverse_inertia(r.cross(impulse));
}

struct ContactState {
    a: usize,
    b: usize,
    normal: Vector3,
    r_a: Vector3,
    r_b: Vector3,
    normal_mass: f32,
    restitution: f32,
    bias: f32,
    friction: f32,
    normal_impulse: f32,
    tangent_impulse: Vector3,
}

fn contact_state(
    entries: &[(Rid, Body3D)],
    a: usize,
    b: usize,
    contact: &collide::Contact3D,
    bias_factor: f32,
    slop: f32,
) -> Option<ContactState> {
    let inverse_a = solver_inverse_mass(&entries[a].1);
    let inverse_b = solver_inverse_mass(&entries[b].1);
    if inverse_a + inverse_b <= 0.0 {
        return None;
    }
    let normal = contact.normal;
    let r_a = contact.point - entries[a].1.transform.origin;
    let r_b = contact.point - entries[b].1.transform.origin;
    let inertia_a = solver_inverse_inertia(&entries[a].1, r_a.cross(normal));
    let inertia_b = solver_inverse_inertia(&entries[b].1, r_b.cross(normal));
    let normal_k = inverse_a + inverse_b + normal.dot(inertia_a.cross(r_a) + inertia_b.cross(r_b));
    if normal_k <= 1.0e-9 {
        return None;
    }
    let relative = velocity_at(&entries[b].1, r_b) - velocity_at(&entries[a].1, r_a);
    let normal_velocity = relative.dot(normal);
    let bounce = (entries[a].1.params[body_param::BOUNCE]
        + entries[b].1.params[body_param::BOUNCE])
        .clamp(0.0, 1.0);
    let restitution = if normal_velocity < -1.0 {
        -bounce * normal_velocity
    } else {
        0.0
    };
    let friction = entries[a].1.params[body_param::FRICTION]
        .abs()
        .min(entries[b].1.params[body_param::FRICTION].abs());
    let bias = bias_factor * (contact.depth - slop).clamp(0.0, 0.05);
    Some(ContactState {
        a,
        b,
        normal,
        r_a,
        r_b,
        normal_mass: 1.0 / normal_k,
        restitution,
        bias,
        friction,
        normal_impulse: 0.0,
        tangent_impulse: Vector3::ZERO,
    })
}

fn solve_contacts(entries: &mut [(Rid, Body3D)], contacts: &mut [ContactState], iterations: usize) {
    for _ in 0..iterations {
        for contact in contacts.iter_mut() {
            let (a, b) = (contact.a, contact.b);
            let relative =
                velocity_at(&entries[b].1, contact.r_b) - velocity_at(&entries[a].1, contact.r_a);
            let normal_velocity = relative.dot(contact.normal);
            let lambda =
                (contact.restitution + contact.bias - normal_velocity) * contact.normal_mass;
            let new_impulse = (contact.normal_impulse + lambda).max(0.0);
            let delta = new_impulse - contact.normal_impulse;
            contact.normal_impulse = new_impulse;
            let impulse = contact.normal * delta;
            apply_contact_impulse(&mut entries[b].1, impulse, contact.r_b);
            apply_contact_impulse(&mut entries[a].1, -impulse, contact.r_a);

            let relative =
                velocity_at(&entries[b].1, contact.r_b) - velocity_at(&entries[a].1, contact.r_a);
            let tangent_velocity = relative - contact.normal * relative.dot(contact.normal);
            let tangent_speed = tangent_velocity.length();
            if tangent_speed <= 1.0e-6 || contact.friction <= 0.0 {
                continue;
            }
            let tangent = tangent_velocity / tangent_speed;
            let inertia_a = entries[a]
                .1
                .apply_inverse_inertia(contact.r_a.cross(tangent));
            let inertia_b = entries[b]
                .1
                .apply_inverse_inertia(contact.r_b.cross(tangent));
            let tangent_k = solver_inverse_mass(&entries[a].1)
                + solver_inverse_mass(&entries[b].1)
                + tangent.dot(inertia_a.cross(contact.r_a) + inertia_b.cross(contact.r_b));
            if tangent_k <= 1.0e-9 {
                continue;
            }
            let mut candidate = contact.tangent_impulse + tangent * (-tangent_speed / tangent_k);
            let limit = contact.friction * contact.normal_impulse;
            let length = candidate.length();
            if length > limit {
                candidate *= limit / length;
            }
            let delta = candidate - contact.tangent_impulse;
            contact.tangent_impulse = candidate;
            apply_contact_impulse(&mut entries[b].1, delta, contact.r_b);
            apply_contact_impulse(&mut entries[a].1, -delta, contact.r_a);
        }
    }
}

/// Emits `area_set_monitor_callback` / `area_set_area_monitor_callback` for
/// overlaps that appeared or disappeared since the previous step.
fn update_areas_3d(space_rid: Rid) {
    let Some(space) = space_snapshot(space_rid) else {
        return;
    };
    for area_rid in space.areas.clone() {
        let Some(area) = area_snapshot(area_rid) else {
            continue;
        };
        let mut body_overlaps: Vec<(Rid, i64, i64)> = Vec::new();
        for body_rid in space.bodies.clone() {
            let Some(body) = body_snapshot(body_rid) else {
                continue;
            };
            if area.layer & body.mask == 0 || body.layer & area.mask == 0 {
                continue;
            }
            'shapes: for (area_shape_index, area_shape) in area.shapes.iter().enumerate() {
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
                    if collide::collide(&area_data, area_transform, &body_data, body_transform)
                        .is_some()
                    {
                        body_overlaps.push((
                            body_rid,
                            area_shape_index as i64,
                            body_shape_index as i64,
                        ));
                        break 'shapes;
                    }
                }
            }
        }
        for overlap in &body_overlaps {
            if !area.previous_bodies.contains(overlap) {
                emit_area_monitor(&area, 0, *overlap, false);
            }
        }
        for previous in &area.previous_bodies {
            if !body_overlaps.contains(previous) {
                emit_area_monitor(&area, 1, *previous, false);
            }
        }

        let mut area_overlaps: Vec<(Rid, i64, i64)> = Vec::new();
        if area.monitorable {
            for other_rid in space.areas.clone() {
                if other_rid == area_rid {
                    continue;
                }
                let Some(other) = area_snapshot(other_rid) else {
                    continue;
                };
                if area.layer & other.mask == 0 || other.layer & area.mask == 0 {
                    continue;
                }
                'others: for (area_shape_index, area_shape) in area.shapes.iter().enumerate() {
                    if area_shape.disabled {
                        continue;
                    }
                    let Some(area_data) = shape_data(area_shape.shape) else {
                        continue;
                    };
                    let area_transform = area.transform * area_shape.transform;
                    for (other_shape_index, other_shape) in other.shapes.iter().enumerate() {
                        if other_shape.disabled {
                            continue;
                        }
                        let Some(other_data) = shape_data(other_shape.shape) else {
                            continue;
                        };
                        let other_transform = other.transform * other_shape.transform;
                        if collide::collide(
                            &area_data,
                            area_transform,
                            &other_data,
                            other_transform,
                        )
                        .is_some()
                        {
                            area_overlaps.push((
                                other_rid,
                                area_shape_index as i64,
                                other_shape_index as i64,
                            ));
                            break 'others;
                        }
                    }
                }
            }
        }
        for overlap in &area_overlaps {
            if !area.previous_areas.contains(overlap) {
                emit_area_monitor(&area, 0, *overlap, true);
            }
        }
        for previous in &area.previous_areas {
            if !area_overlaps.contains(previous) {
                emit_area_monitor(&area, 1, *previous, true);
            }
        }
        physics_server_3d().areas.with_mut(area_rid, |area| {
            area.previous_bodies = body_overlaps;
            area.previous_areas = area_overlaps;
        });
    }
}

fn emit_area_monitor(area: &Area3D, status: i64, overlap: (Rid, i64, i64), is_area: bool) {
    let callback = if is_area {
        area.area_monitor_callback.as_ref()
    } else {
        area.monitor_callback.as_ref()
    };
    let Some(callback) = callback else {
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
    match callback {
        Callable::Custom(_) => {
            let _ = callback.call(&args);
        }
        Callable::Object { object, method } => {
            if let Some(handle) =
                bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*object))
            {
                if let Ok(mut target) = handle.lock() {
                    let _ = target.call(method.as_str(), &args);
                }
            }
        }
        Callable::Invalid => {}
    }
}

// ------------------------------------------------------------------ arguments

fn arg_rid(args: &[Variant], index: usize) -> Rid {
    match args.get(index) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    }
}

fn arg_int(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|value| value.as_int()).unwrap_or(0)
}

fn arg_float(args: &[Variant], index: usize) -> f32 {
    args.get(index)
        .map(|value| value.as_float() as f32)
        .unwrap_or(0.0)
}

fn arg_bool(args: &[Variant], index: usize) -> bool {
    args.get(index)
        .map(|value| value.as_bool())
        .unwrap_or(false)
}

fn arg_vector(args: &[Variant], index: usize) -> Vector3 {
    match args.get(index) {
        Some(Variant::Vector3(vector)) => *vector,
        _ => Vector3::ZERO,
    }
}

fn arg_callable(args: &[Variant], index: usize) -> Option<Callable> {
    match args.get(index) {
        Some(Variant::Callable(callable)) => Some(callable.clone()),
        _ => None,
    }
}

fn arg_object(args: &[Variant], index: usize) -> Option<bodot_core::object::ObjectHandle> {
    match args.get(index) {
        Some(Variant::Object(id)) if *id != 0 => {
            bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(*id))
        }
        _ => None,
    }
}

fn arg_transform(args: &[Variant], index: usize) -> Transform3D {
    match args.get(index) {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => Transform3D::IDENTITY,
    }
}

fn detach_from_space(body: Option<Rid>, area: Option<Rid>, rid: Rid) {
    let server = physics_server_3d();
    if let Some(space) = body {
        server
            .spaces
            .with_mut(space, |space| space.bodies.retain(|entry| *entry != rid));
    }
    if let Some(space) = area {
        server
            .spaces
            .with_mut(space, |space| space.areas.retain(|entry| *entry != rid));
    }
}

// ------------------------------------------------------------------ methods

fn m_space_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = physics_server_3d().spaces.allocate(Space3D::default());
    Ok(Variant::Rid(rid))
}

fn m_space_free(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    if let Some(space) = physics_server_3d().spaces.free(rid) {
        for body in space.bodies {
            physics_server_3d()
                .bodies
                .with_mut(body, |body| body.space = None);
        }
        for area in space.areas {
            physics_server_3d()
                .areas
                .with_mut(area, |area| area.space = None);
        }
    }
    Ok(Variant::Nil)
}

fn m_space_set_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let active = arg_bool(args, 1);
    physics_server_3d()
        .spaces
        .with_mut(rid, |space| space.active = active);
    Ok(Variant::Nil)
}

fn m_space_is_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Bool(
        space_snapshot(rid)
            .map(|space| space.active)
            .unwrap_or(false),
    ))
}

fn m_space_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = arg_int(args, 1);
    let Ok(index) = usize::try_from(param) else {
        return Ok(Variant::Nil);
    };
    if index >= space_param::COUNT {
        return Ok(Variant::Nil);
    }
    let value = arg_float(args, 2);
    physics_server_3d()
        .spaces
        .with_mut(arg_rid(args, 0), |space| space.params[index] = value);
    Ok(Variant::Nil)
}

fn m_space_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = arg_int(args, 1);
    let Ok(index) = usize::try_from(param) else {
        return Ok(Variant::Nil);
    };
    let Some(space) = space_snapshot(arg_rid(args, 0)) else {
        return Ok(Variant::Nil);
    };
    space
        .params
        .get(index)
        .map(|value| Variant::Float(*value as f64))
        .ok_or_else(|| "space_get_param: invalid parameter".to_string())
}

fn m_get_gravity(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let Some(space) = space_snapshot(rid) else {
        return Ok(Variant::Vector3(Vector3::ZERO));
    };
    Ok(Variant::Vector3(
        space.gravity_vector.normalized() * space.gravity_magnitude,
    ))
}

fn m_area_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = physics_server_3d().areas.allocate(Area3D::default());
    Ok(Variant::Rid(rid))
}

fn m_area_free(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    if let Some(area) = physics_server_3d().areas.free(rid) {
        detach_from_space(None, area.space, rid);
        for instance in &area.shapes {
            physics_server_3d().shapes.free(instance.shape);
        }
    }
    Ok(Variant::Nil)
}

fn m_area_set_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let space = arg_rid(args, 1);
    let previous = area_snapshot(rid).and_then(|area| area.space);
    detach_from_space(None, previous, rid);
    if space.is_valid() {
        physics_server_3d()
            .spaces
            .with_mut(space, |space| space.areas.push(rid));
    }
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.space = space.is_valid().then_some(space));
    Ok(Variant::Nil)
}

fn m_area_get_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Rid(
        area_snapshot(rid)
            .and_then(|area| area.space)
            .unwrap_or(Rid::none()),
    ))
}

fn m_area_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let transform = arg_transform(args, 1);
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.transform = transform);
    Ok(Variant::Nil)
}

fn m_area_get_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Transform3D(
        area_snapshot(rid)
            .map(|area| area.transform)
            .unwrap_or(Transform3D::IDENTITY),
    ))
}

fn m_area_add_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let instance = ShapeInstance3D {
        shape: arg_rid(args, 1),
        transform: arg_transform(args, 2),
        disabled: false,
    };
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.shapes.push(instance));
    Ok(Variant::Nil)
}

fn m_area_clear_shapes(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    physics_server_3d().areas.with_mut(rid, |area| {
        for instance in &area.shapes {
            physics_server_3d().shapes.free(instance.shape);
        }
        area.shapes.clear();
    });
    Ok(Variant::Nil)
}

fn m_area_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    match args.get(2) {
        Some(Variant::Vector3(vector)) => {
            if index == area_param::GRAVITY_VECTOR {
                physics_server_3d()
                    .areas
                    .with_mut(rid, |area| area.gravity_vector = *vector);
            }
        }
        Some(value) => {
            let value = value.as_float() as f32;
            physics_server_3d().areas.with_mut(rid, |area| {
                if index < area_param::COUNT {
                    area.params[index] = value;
                }
            });
        }
        None => {}
    }
    Ok(Variant::Nil)
}

fn m_area_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let Some(area) = area_snapshot(rid) else {
        return Ok(Variant::Nil);
    };
    if index == area_param::GRAVITY_VECTOR {
        return Ok(Variant::Vector3(area.gravity_vector));
    }
    if index < area_param::COUNT {
        return Ok(Variant::Float(area.params[index] as f64));
    }
    Ok(Variant::Nil)
}

fn m_area_attach_object_instance_id(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let id = arg_int(args, 1) as u64;
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.object_id = id);
    Ok(Variant::Nil)
}

fn m_area_set_area_monitor_callback(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let callable = match args.get(1) {
        Some(Variant::Callable(callable)) => Some(callable.clone()),
        _ => None,
    };
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.area_monitor_callback = callable);
    Ok(Variant::Nil)
}

fn m_area_set_monitor_callback(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let callable = match args.get(1) {
        Some(Variant::Callable(callable)) => Some(callable.clone()),
        _ => None,
    };
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.monitor_callback = callable);
    Ok(Variant::Nil)
}

fn m_body_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let rid = physics_server_3d().bodies.allocate(Body3D::default());
    Ok(Variant::Rid(rid))
}

fn m_body_free(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    if let Some(body) = physics_server_3d().bodies.free(rid) {
        detach_from_space(body.space, None, rid);
        for instance in &body.shapes {
            physics_server_3d().shapes.free(instance.shape);
        }
    }
    Ok(Variant::Nil)
}

fn m_body_set_mode(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let mode = arg_int(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.mode = mode);
    Ok(Variant::Nil)
}

fn m_body_get_mode(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Int(
        body_snapshot(rid).map(|body| body.mode).unwrap_or(0),
    ))
}

fn m_body_set_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let space = arg_rid(args, 1);
    let previous = body_snapshot(rid).and_then(|body| body.space);
    detach_from_space(previous, None, rid);
    if space.is_valid() {
        physics_server_3d()
            .spaces
            .with_mut(space, |space| space.bodies.push(rid));
    }
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.space = space.is_valid().then_some(space));
    Ok(Variant::Nil)
}

fn m_body_get_space(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Rid(
        body_snapshot(rid)
            .and_then(|body| body.space)
            .unwrap_or(Rid::none()),
    ))
}

fn m_body_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let transform = arg_transform(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.transform = transform);
    Ok(Variant::Nil)
}

fn m_body_get_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Transform3D(
        body_snapshot(rid)
            .map(|body| body.transform)
            .unwrap_or(Transform3D::IDENTITY),
    ))
}

fn m_body_set_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let state = arg_int(args, 1);
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| match state {
            body_state::TRANSFORM => {
                if let Variant::Transform3D(transform) = value {
                    body.transform = transform;
                }
            }
            body_state::LINEAR_VELOCITY => {
                if let Variant::Vector3(vector) = value {
                    body.linear_velocity = vector;
                    body.wake_up();
                }
            }
            body_state::ANGULAR_VELOCITY => {
                if let Variant::Vector3(vector) = value {
                    body.angular_velocity = vector;
                    body.wake_up();
                }
            }
            body_state::SLEEPING => {
                body.sleeping = value.as_bool();
                if !body.sleeping {
                    body.wake_up();
                }
            }
            body_state::CAN_SLEEP => body.can_sleep = value.as_bool(),
            _ => {}
        });
    Ok(Variant::Nil)
}

fn m_body_get_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let state = arg_int(args, 1);
    let Some(body) = body_snapshot(rid) else {
        return Ok(Variant::Nil);
    };
    match state {
        body_state::TRANSFORM => Ok(Variant::Transform3D(body.transform)),
        body_state::LINEAR_VELOCITY => Ok(Variant::Vector3(body.linear_velocity)),
        body_state::ANGULAR_VELOCITY => Ok(Variant::Vector3(body.angular_velocity)),
        body_state::SLEEPING => Ok(Variant::Bool(body.sleeping)),
        body_state::CAN_SLEEP => Ok(Variant::Bool(body.can_sleep)),
        _ => Ok(Variant::Nil),
    }
}

fn m_body_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    if index >= body_param::COUNT {
        return Ok(Variant::Nil);
    }
    let value = args.get(2).cloned().unwrap_or(Variant::Nil);
    physics_server_3d().bodies.with_mut(rid, |body| {
        if index == body_param::CENTER_OF_MASS {
            if let Variant::Vector3(center) = value {
                body.center_of_mass = center;
            }
            return;
        }
        body.params[index] = value.as_float() as f32;
        if index == body_param::MASS {
            body.recompute_inertia();
        }
    });
    Ok(Variant::Nil)
}

fn m_body_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let Some(body) = body_snapshot(rid) else {
        return Ok(Variant::Nil);
    };
    if index == body_param::CENTER_OF_MASS {
        return Ok(Variant::Vector3(body.center_of_mass));
    }
    if index < body_param::COUNT {
        return Ok(Variant::Float(body.params[index] as f64));
    }
    Ok(Variant::Nil)
}

fn m_body_add_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let instance = ShapeInstance3D {
        shape: arg_rid(args, 1),
        transform: arg_transform(args, 2),
        disabled: false,
    };
    physics_server_3d().bodies.with_mut(rid, |body| {
        body.shapes.push(instance);
        body.recompute_inertia();
    });
    Ok(Variant::Nil)
}

fn m_body_set_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let shape = arg_rid(args, 2);
    let transform = arg_transform(args, 3);
    physics_server_3d().bodies.with_mut(rid, |body| {
        if let Some(instance) = body.shapes.get_mut(index) {
            instance.shape = shape;
            instance.transform = transform;
        }
        body.recompute_inertia();
    });
    Ok(Variant::Nil)
}

fn m_body_set_shape_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let index = arg_int(args, 1) as usize;
    let transform = arg_transform(args, 2);
    physics_server_3d().bodies.with_mut(rid, |body| {
        if let Some(instance) = body.shapes.get_mut(index) {
            instance.transform = transform;
        }
    });
    Ok(Variant::Nil)
}

fn m_body_clear_shapes(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    physics_server_3d()
        .bodies
        .with_mut(arg_rid(args, 0), |body| {
            body.shapes.clear();
            body.recompute_inertia();
        });
    Ok(Variant::Nil)
}

fn m_body_get_shape_count(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Int(
        body_snapshot(rid)
            .map(|body| body.shapes.len() as i64)
            .unwrap_or(0),
    ))
}

fn m_body_set_collision_layer(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let layer = arg_int(args, 1) as u32;
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.layer = layer);
    Ok(Variant::Nil)
}

fn m_body_get_collision_layer(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Int(
        body_snapshot(rid)
            .map(|body| body.layer as i64)
            .unwrap_or(0),
    ))
}

fn m_body_set_collision_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let mask = arg_int(args, 1) as u32;
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.mask = mask);
    Ok(Variant::Nil)
}

fn m_body_get_collision_mask(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Int(
        body_snapshot(rid).map(|body| body.mask as i64).unwrap_or(0),
    ))
}

fn m_body_attach_object_instance_id(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let id = arg_int(args, 1) as u64;
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.object_id = id);
    Ok(Variant::Nil)
}

fn m_body_get_object_instance_id(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Int(
        body_snapshot(rid)
            .map(|body| body.object_id as i64)
            .unwrap_or(0),
    ))
}

fn m_body_set_constant_force(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let force = arg_vector(args, 1);
    physics_server_3d()
        .bodies
        .with_mut(rid, |body| body.constant_force = force);
    Ok(Variant::Nil)
}

fn m_body_get_constant_force(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Vector3(
        body_snapshot(rid)
            .map(|body| body.constant_force)
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_shape_create(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let type_id = arg_int(args, 0);
    let data = match type_id {
        shape::shape_type::SPHERE => ShapeData3D::Sphere { radius: 0.5 },
        shape::shape_type::BOX => ShapeData3D::Box { size: Vector3::ONE },
        shape::shape_type::CAPSULE => ShapeData3D::Capsule {
            radius: 0.5,
            height: 2.0,
        },
        shape::shape_type::CYLINDER => ShapeData3D::Cylinder {
            radius: 0.5,
            height: 2.0,
        },
        shape::shape_type::CONVEX_POLYGON => ShapeData3D::ConvexPolygon { points: Vec::new() },
        shape::shape_type::CONCAVE_POLYGON => ShapeData3D::ConcavePolygon { faces: Vec::new() },
        shape::shape_type::WORLD_BOUNDARY => ShapeData3D::WorldBoundary {
            plane: bodot_core::math::Plane::new(Vector3::new(0.0, 1.0, 0.0), 0.0),
        },
        _ => ShapeData3D::Sphere { radius: 0.5 },
    };
    let rid = physics_server_3d().shapes.allocate(data);
    Ok(Variant::Rid(rid))
}

fn m_shape_free(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    physics_server_3d()
        .shape_margins
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&rid);
    physics_server_3d()
        .custom_shapes
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&rid);
    physics_server_3d().shapes.free(rid);
    Ok(Variant::Nil)
}

fn m_shape_set_data(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let data = args.get(1).cloned().unwrap_or(Variant::Nil);
    if let Some(shape) = ShapeData3D::from_variant(&data) {
        physics_server_3d()
            .shapes
            .with_mut(rid, |slot| *slot = shape);
    }
    Ok(Variant::Nil)
}

fn m_shape_get_data(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(shape_data(rid)
        .map(|shape| shape.to_variant())
        .unwrap_or(Variant::Nil))
}

fn m_shape_get_type(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    Ok(Variant::Int(
        shape_data(rid).map(|shape| shape.shape_type()).unwrap_or(0),
    ))
}

pub fn space_body_list(space: &Space3D) -> Vec<(Rid, Body3D)> {
    space
        .bodies
        .iter()
        .filter_map(|rid| body_snapshot(*rid).map(|body| (*rid, body)))
        .collect()
}

fn arg_rid_list(args: &[Variant], index: usize) -> Vec<Rid> {
    match args.get(index) {
        Some(Variant::Array(array)) => (0..array.size())
            .filter_map(|index| match array.get(index) {
                Some(Variant::Rid(rid)) => Some(rid),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn hit_dictionary(hit: &collide::RayHit3D, rid: Rid, object_id: u64) -> Dictionary {
    let dict = Dictionary::new();
    dict.insert(key("position"), Variant::Vector3(hit.position));
    dict.insert(key("normal"), Variant::Vector3(hit.normal));
    dict.insert(key("collider_id"), Variant::Int(object_id as i64));
    dict.insert(key("rid"), Variant::Rid(rid));
    dict.insert(key("shape"), Variant::Int(0));
    dict
}

fn key(name: &str) -> Variant {
    Variant::String(bodot_core::string::GString::from_utf8(name))
}

fn m_intersect_ray(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let space_rid = arg_rid(args, 0);
    let from = arg_vector(args, 1);
    let to = arg_vector(args, 2);
    let exclude = arg_rid_list(args, 3);
    let mask = arg_int(args, 4) as u32;
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Nil);
    };
    let bodies: Vec<(Rid, Body3D)> = space_body_list(&space)
        .into_iter()
        .filter(|(_, body)| body.layer & mask != 0)
        .collect();
    match collide::ray_bodies(&bodies, from, to - from, &exclude) {
        Some((hit, rid)) => {
            let object_id = body_snapshot(rid).map(|body| body.object_id).unwrap_or(0);
            Ok(Variant::Dictionary(hit_dictionary(&hit, rid, object_id)))
        }
        None => Ok(Variant::Nil),
    }
}

fn m_intersect_point(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let space_rid = arg_rid(args, 0);
    let point = arg_vector(args, 1);
    let max_results = arg_int(args, 2).max(0) as usize;
    let exclude = arg_rid_list(args, 3);
    let mask = arg_int(args, 4) as u32;
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Array(bodot_core::variant::Array::new()));
    };
    let result = bodot_core::variant::Array::new();
    for (rid, body) in space_body_list(&space) {
        if exclude.contains(&rid) || body.layer & mask == 0 {
            continue;
        }
        for instance in &body.shapes {
            if instance.disabled {
                continue;
            }
            let Some(shape) = shape_data(instance.shape) else {
                continue;
            };
            if !shape.contains_point(body.transform * instance.transform, point) {
                continue;
            }
            let dict = Dictionary::new();
            dict.insert(key("rid"), Variant::Rid(rid));
            dict.insert(key("collider_id"), Variant::Int(body.object_id as i64));
            dict.insert(key("shape"), Variant::Int(0));
            result.push_back(Variant::Dictionary(dict));
            if max_results > 0 && result.size() >= max_results {
                return Ok(Variant::Array(result));
            }
        }
    }
    Ok(Variant::Array(result))
}

fn m_intersect_shape(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let space_rid = arg_rid(args, 0);
    let shape_rid = arg_rid(args, 1);
    let transform = arg_transform(args, 2);
    let max_results = arg_int(args, 4).max(0) as usize;
    let exclude = arg_rid_list(args, 5);
    let mask = arg_int(args, 6) as u32;
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Array(bodot_core::variant::Array::new()));
    };
    let Some(query) = shape_data(shape_rid) else {
        return Ok(Variant::Array(bodot_core::variant::Array::new()));
    };
    let (query_min, query_max) = collide::shape_aabb(&query, transform);
    let result = bodot_core::variant::Array::new();
    for (rid, body) in space_body_list(&space) {
        if exclude.contains(&rid) || body.layer & mask == 0 {
            continue;
        }
        let Some((body_min, body_max)) = collide::body_aabb(&body) else {
            continue;
        };
        if query_min.x > body_max.x
            || body_min.x > query_max.x
            || query_min.y > body_max.y
            || body_min.y > query_max.y
            || query_min.z > body_max.z
            || body_min.z > query_max.z
        {
            continue;
        }
        let dict = Dictionary::new();
        dict.insert(key("rid"), Variant::Rid(rid));
        dict.insert(key("collider_id"), Variant::Int(body.object_id as i64));
        dict.insert(key("shape"), Variant::Int(0));
        result.push_back(Variant::Dictionary(dict));
        if max_results > 0 && result.size() >= max_results {
            break;
        }
    }
    Ok(Variant::Array(result))
}

fn aabb_overlaps(a: (Vector3, Vector3), b: (Vector3, Vector3)) -> bool {
    let (a_min, a_max) = a;
    let (b_min, b_max) = b;
    a_min.x <= b_max.x
        && b_min.x <= a_max.x
        && a_min.y <= b_max.y
        && b_min.y <= a_max.y
        && a_min.z <= b_max.z
        && b_min.z <= a_max.z
}

fn motion_overlaps(
    space: &Space3D,
    query: &ShapeData3D,
    transform: Transform3D,
    exclude: &[Rid],
    mask: u32,
) -> bool {
    let query_box = collide::shape_aabb(query, transform);
    for (rid, body) in space_body_list(space) {
        if exclude.contains(&rid) || body.layer & mask == 0 {
            continue;
        }
        let Some(body_box) = collide::body_aabb(&body) else {
            continue;
        };
        if aabb_overlaps(query_box, body_box) {
            return true;
        }
    }
    false
}

/// Sampled sweep. The server has no exact shape-cast solver yet, so the motion
/// is tested at `CAST_MOTION_STEPS` positions and the last free sample is
/// reported as the safe fraction. See `PARITY_LOG.md`.
fn m_cast_motion(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    const CAST_MOTION_STEPS: usize = 32;
    let space_rid = arg_rid(args, 0);
    let shape_rid = arg_rid(args, 1);
    let transform = arg_transform(args, 2);
    let motion = match args.get(3) {
        Some(Variant::Vector3(motion)) => *motion,
        _ => Vector3::ZERO,
    };
    let exclude = arg_rid_list(args, 5);
    let mask = arg_int(args, 6) as u32;
    let mut fractions = bodot_core::variant::PackedFloat32Array::new();
    let Some(space) = space_snapshot(space_rid) else {
        fractions.push_back(1.0);
        fractions.push_back(1.0);
        return Ok(Variant::PackedFloat32Array(fractions));
    };
    let Some(query) = shape_data(shape_rid) else {
        fractions.push_back(1.0);
        fractions.push_back(1.0);
        return Ok(Variant::PackedFloat32Array(fractions));
    };
    let mut safe = 1.0f32;
    let mut unsafe_fraction = 1.0f32;
    for step in 0..=CAST_MOTION_STEPS {
        let t = step as f32 / CAST_MOTION_STEPS as f32;
        let sample = Transform3D::new(transform.basis, transform.origin + motion * t);
        if motion_overlaps(&space, &query, sample, &exclude, mask) {
            unsafe_fraction = t;
            break;
        }
        safe = t;
    }
    fractions.push_back(safe);
    fractions.push_back(unsafe_fraction);
    Ok(Variant::PackedFloat32Array(fractions))
}

fn object_id(handle: &bodot_core::object::ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

fn m_space_get_direct_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    if space_snapshot(rid).is_none() {
        return Ok(Variant::Nil);
    }
    Ok(Variant::Object(object_id(&direct::direct_space_object(
        rid,
    ))))
}

fn m_body_get_direct_state(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    if body_snapshot(rid).is_none() {
        return Ok(Variant::Nil);
    }
    Ok(Variant::Object(object_id(&direct::direct_body_object(rid))))
}

fn m_area_set_monitorable(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let monitorable = arg_bool(args, 1);
    physics_server_3d()
        .areas
        .with_mut(rid, |area| area.monitorable = monitorable);
    Ok(Variant::Nil)
}

fn m_body_test_motion_sweep(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let from = arg_transform(args, 1);
    let motion = arg_vector(args, 2);
    let exclude = arg_rid_list(args, 3);
    let Some(body) = body_snapshot(rid) else {
        return Ok(Variant::Nil);
    };
    let Some(space) = body.space.and_then(space_snapshot) else {
        return Ok(Variant::Nil);
    };
    let mut probe = body.clone();
    probe.transform = from;
    let bodies = space_body_list(&space);
    match collide::sweep(&probe, motion, &bodies, &exclude) {
        Some(hit) => {
            let dict = Dictionary::new();
            dict.insert(key("safe"), Variant::Float(hit.safe as f64));
            dict.insert(key("normal"), Variant::Vector3(hit.normal));
            dict.insert(key("position"), Variant::Vector3(hit.point));
            dict.insert(key("rid"), Variant::Rid(hit.collider));
            Ok(Variant::Dictionary(dict))
        }
        None => Ok(Variant::Nil),
    }
}

fn m_step(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    step(arg_float(args, 0));
    Ok(Variant::Nil)
}

fn m_set_active(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let active = arg_bool(args, 0);
    physics_server_3d().active.store(active, Ordering::SeqCst);
    Ok(Variant::Nil)
}

fn m_is_active(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        physics_server_3d().active.load(Ordering::SeqCst),
    ))
}

fn m_get_process_info(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let info = arg_int(args, 0);
    let server = physics_server_3d();
    let mut active_bodies = 0i64;
    let mut pairs = 0i64;
    let mut islands = 0i64;
    for rid in server.spaces.iter_live() {
        if let Some(space) = space_snapshot(rid) {
            active_bodies += space.bodies.len() as i64;
            pairs += space.last_contacts as i64;
            islands += i64::from(!space.bodies.is_empty());
        }
    }
    match info {
        process_info::ACTIVE_OBJECTS => Ok(Variant::Int(active_bodies)),
        process_info::COLLISION_PAIRS => Ok(Variant::Int(pairs)),
        process_info::ISLAND_COUNT => Ok(Variant::Int(islands)),
        _ => Ok(Variant::Int(0)),
    }
}

type MethodEntry = (
    &'static str,
    Vec<(&'static str, VariantType)>,
    VariantType,
    fn(&mut Object, &[Variant]) -> Result<Variant, String>,
);

fn method_table() -> Vec<MethodEntry> {
    let rid = VariantType::Rid;
    let nil = VariantType::Nil;
    vec![
        ("space_create", vec![], rid, m_space_create),
        ("space_free", vec![("space", rid)], nil, m_space_free),
        (
            "space_set_active",
            vec![("space", rid), ("active", VariantType::Bool)],
            nil,
            m_space_set_active,
        ),
        (
            "space_is_active",
            vec![("space", rid)],
            VariantType::Bool,
            m_space_is_active,
        ),
        (
            "space_set_param",
            vec![("space", rid), ("param", VariantType::Int), ("value", nil)],
            nil,
            m_space_set_param,
        ),
        (
            "space_get_param",
            vec![("space", rid), ("param", VariantType::Int)],
            nil,
            m_space_get_param,
        ),
        (
            "get_gravity",
            vec![("space", rid)],
            VariantType::Vector3,
            m_get_gravity,
        ),
        ("area_create", vec![], rid, m_area_create),
        ("area_free", vec![("area", rid)], nil, m_area_free),
        (
            "area_set_space",
            vec![("area", rid), ("space", rid)],
            nil,
            m_area_set_space,
        ),
        ("area_get_space", vec![("area", rid)], rid, m_area_get_space),
        (
            "area_set_transform",
            vec![("area", rid), ("transform", VariantType::Transform3D)],
            nil,
            m_area_set_transform,
        ),
        (
            "area_get_transform",
            vec![("area", rid)],
            VariantType::Transform3D,
            m_area_get_transform,
        ),
        (
            "area_add_shape",
            vec![
                ("area", rid),
                ("shape", rid),
                ("transform", VariantType::Transform3D),
            ],
            nil,
            m_area_add_shape,
        ),
        (
            "area_clear_shapes",
            vec![("area", rid)],
            nil,
            m_area_clear_shapes,
        ),
        (
            "area_set_param",
            vec![("area", rid), ("param", VariantType::Int), ("value", nil)],
            nil,
            m_area_set_param,
        ),
        (
            "area_get_param",
            vec![("area", rid), ("param", VariantType::Int)],
            nil,
            m_area_get_param,
        ),
        (
            "area_attach_object_instance_id",
            vec![("area", rid), ("id", VariantType::Int)],
            nil,
            m_area_attach_object_instance_id,
        ),
        (
            "area_set_area_monitor_callback",
            vec![("area", rid), ("callback", VariantType::Callable)],
            nil,
            m_area_set_area_monitor_callback,
        ),
        (
            "area_set_monitor_callback",
            vec![("area", rid), ("callback", VariantType::Callable)],
            nil,
            m_area_set_monitor_callback,
        ),
        ("body_create", vec![], rid, m_body_create),
        ("body_free", vec![("body", rid)], nil, m_body_free),
        (
            "body_set_mode",
            vec![("body", rid), ("mode", VariantType::Int)],
            nil,
            m_body_set_mode,
        ),
        (
            "body_get_mode",
            vec![("body", rid)],
            VariantType::Int,
            m_body_get_mode,
        ),
        (
            "body_set_space",
            vec![("body", rid), ("space", rid)],
            nil,
            m_body_set_space,
        ),
        ("body_get_space", vec![("body", rid)], rid, m_body_get_space),
        (
            "body_set_transform",
            vec![("body", rid), ("transform", VariantType::Transform3D)],
            nil,
            m_body_set_transform,
        ),
        (
            "body_get_transform",
            vec![("body", rid)],
            VariantType::Transform3D,
            m_body_get_transform,
        ),
        (
            "body_set_state",
            vec![("body", rid), ("state", VariantType::Int), ("value", nil)],
            nil,
            m_body_set_state,
        ),
        (
            "body_get_state",
            vec![("body", rid), ("state", VariantType::Int)],
            nil,
            m_body_get_state,
        ),
        (
            "body_set_param",
            vec![("body", rid), ("param", VariantType::Int), ("value", nil)],
            nil,
            m_body_set_param,
        ),
        (
            "body_get_param",
            vec![("body", rid), ("param", VariantType::Int)],
            nil,
            m_body_get_param,
        ),
        (
            "body_add_shape",
            vec![
                ("body", rid),
                ("shape", rid),
                ("transform", VariantType::Transform3D),
            ],
            nil,
            m_body_add_shape,
        ),
        (
            "body_set_shape",
            vec![
                ("body", rid),
                ("shape_idx", VariantType::Int),
                ("shape", rid),
                ("transform", VariantType::Transform3D),
            ],
            nil,
            m_body_set_shape,
        ),
        (
            "body_set_shape_transform",
            vec![
                ("body", rid),
                ("shape_idx", VariantType::Int),
                ("transform", VariantType::Transform3D),
            ],
            nil,
            m_body_set_shape_transform,
        ),
        (
            "body_clear_shapes",
            vec![("body", rid)],
            nil,
            m_body_clear_shapes,
        ),
        (
            "body_get_shape_count",
            vec![("body", rid)],
            VariantType::Int,
            m_body_get_shape_count,
        ),
        (
            "body_set_collision_layer",
            vec![("body", rid), ("layer", VariantType::Int)],
            nil,
            m_body_set_collision_layer,
        ),
        (
            "body_get_collision_layer",
            vec![("body", rid)],
            VariantType::Int,
            m_body_get_collision_layer,
        ),
        (
            "body_set_collision_mask",
            vec![("body", rid), ("mask", VariantType::Int)],
            nil,
            m_body_set_collision_mask,
        ),
        (
            "body_get_collision_mask",
            vec![("body", rid)],
            VariantType::Int,
            m_body_get_collision_mask,
        ),
        (
            "body_attach_object_instance_id",
            vec![("body", rid), ("id", VariantType::Int)],
            nil,
            m_body_attach_object_instance_id,
        ),
        (
            "body_get_object_instance_id",
            vec![("body", rid)],
            VariantType::Int,
            m_body_get_object_instance_id,
        ),
        (
            "body_set_constant_force",
            vec![("body", rid), ("force", VariantType::Vector3)],
            nil,
            m_body_set_constant_force,
        ),
        (
            "body_get_constant_force",
            vec![("body", rid)],
            VariantType::Vector3,
            m_body_get_constant_force,
        ),
        (
            "world_boundary_shape_create",
            vec![],
            rid,
            m_world_boundary_shape_create,
        ),
        (
            "separation_ray_shape_create",
            vec![],
            rid,
            m_separation_ray_shape_create,
        ),
        ("sphere_shape_create", vec![], rid, m_sphere_shape_create),
        ("box_shape_create", vec![], rid, m_box_shape_create),
        ("capsule_shape_create", vec![], rid, m_capsule_shape_create),
        (
            "cylinder_shape_create",
            vec![],
            rid,
            m_cylinder_shape_create,
        ),
        (
            "convex_polygon_shape_create",
            vec![],
            rid,
            m_convex_polygon_shape_create,
        ),
        (
            "concave_polygon_shape_create",
            vec![],
            rid,
            m_concave_polygon_shape_create,
        ),
        (
            "heightmap_shape_create",
            vec![],
            rid,
            m_heightmap_shape_create,
        ),
        ("custom_shape_create", vec![], rid, m_custom_shape_create),
        (
            "shape_set_margin",
            vec![("shape", rid), ("margin", VariantType::Float)],
            nil,
            m_shape_set_margin,
        ),
        (
            "shape_get_margin",
            vec![("shape", rid)],
            VariantType::Float,
            m_shape_get_margin,
        ),
        (
            "area_get_shape_count",
            vec![("area", rid)],
            VariantType::Int,
            m_area_get_shape_count,
        ),
        (
            "area_get_shape",
            vec![("area", rid), ("shape_idx", VariantType::Int)],
            rid,
            m_area_get_shape,
        ),
        (
            "area_get_shape_transform",
            vec![("area", rid), ("shape_idx", VariantType::Int)],
            VariantType::Transform3D,
            m_area_get_shape_transform,
        ),
        (
            "area_set_shape",
            vec![
                ("area", rid),
                ("shape_idx", VariantType::Int),
                ("shape", rid),
            ],
            nil,
            m_area_set_shape,
        ),
        (
            "area_set_shape_transform",
            vec![
                ("area", rid),
                ("shape_idx", VariantType::Int),
                ("transform", VariantType::Transform3D),
            ],
            nil,
            m_area_set_shape_transform,
        ),
        (
            "area_remove_shape",
            vec![("area", rid), ("shape_idx", VariantType::Int)],
            nil,
            m_area_remove_shape,
        ),
        (
            "area_set_shape_disabled",
            vec![
                ("area", rid),
                ("shape_idx", VariantType::Int),
                ("disabled", VariantType::Bool),
            ],
            nil,
            m_area_set_shape_disabled,
        ),
        (
            "area_set_collision_layer",
            vec![("area", rid), ("layer", VariantType::Int)],
            nil,
            m_area_set_collision_layer,
        ),
        (
            "area_get_collision_layer",
            vec![("area", rid)],
            VariantType::Int,
            m_area_get_collision_layer,
        ),
        (
            "area_set_collision_mask",
            vec![("area", rid), ("mask", VariantType::Int)],
            nil,
            m_area_set_collision_mask,
        ),
        (
            "area_get_collision_mask",
            vec![("area", rid)],
            VariantType::Int,
            m_area_get_collision_mask,
        ),
        (
            "area_set_ray_pickable",
            vec![("area", rid), ("enable", VariantType::Bool)],
            nil,
            m_area_set_ray_pickable,
        ),
        (
            "area_get_object_instance_id",
            vec![("area", rid)],
            VariantType::Int,
            m_area_get_object_instance_id,
        ),
        (
            "body_get_shape",
            vec![("body", rid), ("shape_idx", VariantType::Int)],
            rid,
            m_body_get_shape,
        ),
        (
            "body_remove_shape",
            vec![("body", rid), ("shape_idx", VariantType::Int)],
            nil,
            m_body_remove_shape,
        ),
        (
            "body_set_shape_disabled",
            vec![
                ("body", rid),
                ("shape_idx", VariantType::Int),
                ("disabled", VariantType::Bool),
            ],
            nil,
            m_body_set_shape_disabled,
        ),
        (
            "body_set_collision_priority",
            vec![("body", rid), ("priority", VariantType::Float)],
            nil,
            m_body_set_collision_priority,
        ),
        (
            "body_get_collision_priority",
            vec![("body", rid)],
            VariantType::Float,
            m_body_get_collision_priority,
        ),
        (
            "body_set_max_contacts_reported",
            vec![("body", rid), ("amount", VariantType::Int)],
            nil,
            m_body_set_max_contacts_reported,
        ),
        (
            "body_get_max_contacts_reported",
            vec![("body", rid)],
            VariantType::Int,
            m_body_get_max_contacts_reported,
        ),
        (
            "body_set_enable_continuous_collision_detection",
            vec![("body", rid), ("enable", VariantType::Bool)],
            nil,
            m_body_set_ccd,
        ),
        (
            "body_is_continuous_collision_detection_enabled",
            vec![("body", rid)],
            VariantType::Bool,
            m_body_is_ccd,
        ),
        (
            "body_set_axis_lock",
            vec![
                ("body", rid),
                ("axis", VariantType::Int),
                ("lock", VariantType::Bool),
            ],
            nil,
            m_body_set_axis_lock,
        ),
        (
            "body_is_axis_locked",
            vec![("body", rid), ("axis", VariantType::Int)],
            VariantType::Bool,
            m_body_is_axis_locked,
        ),
        (
            "body_set_axis_velocity",
            vec![("body", rid), ("axis_velocity", VariantType::Vector3)],
            nil,
            m_body_set_axis_velocity,
        ),
        (
            "body_set_omit_force_integration",
            vec![("body", rid), ("enable", VariantType::Bool)],
            nil,
            m_body_set_omit_force_integration,
        ),
        (
            "body_is_omitting_force_integration",
            vec![("body", rid)],
            VariantType::Bool,
            m_body_is_omitting_force_integration,
        ),
        (
            "body_set_force_integration_callback",
            vec![
                ("body", rid),
                ("callable", VariantType::Callable),
                ("userdata", nil),
            ],
            nil,
            m_body_set_force_integration_callback,
        ),
        (
            "body_set_state_sync_callback",
            vec![("body", rid), ("callable", VariantType::Callable)],
            nil,
            m_body_set_state_sync_callback,
        ),
        (
            "body_set_ray_pickable",
            vec![("body", rid), ("enable", VariantType::Bool)],
            nil,
            m_body_set_ray_pickable,
        ),
        (
            "body_add_collision_exception",
            vec![("body", rid), ("excepted_body", rid)],
            nil,
            m_body_add_collision_exception,
        ),
        (
            "body_remove_collision_exception",
            vec![("body", rid), ("excepted_body", rid)],
            nil,
            m_body_remove_collision_exception,
        ),
        (
            "body_reset_mass_properties",
            vec![("body", rid)],
            nil,
            m_body_reset_mass_properties,
        ),
        (
            "body_apply_central_force",
            vec![("body", rid), ("force", VariantType::Vector3)],
            nil,
            m_body_apply_central_force,
        ),
        (
            "body_add_constant_central_force",
            vec![("body", rid), ("force", VariantType::Vector3)],
            nil,
            m_body_add_constant_central_force,
        ),
        (
            "body_apply_force",
            vec![
                ("body", rid),
                ("force", VariantType::Vector3),
                ("position", VariantType::Vector3),
            ],
            nil,
            m_body_apply_force,
        ),
        (
            "body_add_constant_force",
            vec![("body", rid), ("force", VariantType::Vector3)],
            nil,
            m_body_add_constant_force,
        ),
        (
            "body_apply_central_impulse",
            vec![("body", rid), ("impulse", VariantType::Vector3)],
            nil,
            m_body_apply_central_impulse,
        ),
        (
            "body_apply_impulse",
            vec![
                ("body", rid),
                ("impulse", VariantType::Vector3),
                ("position", VariantType::Vector3),
            ],
            nil,
            m_body_apply_impulse,
        ),
        (
            "body_apply_torque",
            vec![("body", rid), ("torque", VariantType::Vector3)],
            nil,
            m_body_apply_torque,
        ),
        (
            "body_apply_torque_impulse",
            vec![("body", rid), ("torque", VariantType::Vector3)],
            nil,
            m_body_apply_torque_impulse,
        ),
        (
            "body_add_constant_torque",
            vec![("body", rid), ("torque", VariantType::Vector3)],
            nil,
            m_body_add_constant_torque,
        ),
        (
            "body_set_constant_torque",
            vec![("body", rid), ("torque", VariantType::Vector3)],
            nil,
            m_body_set_constant_torque,
        ),
        (
            "body_get_constant_torque",
            vec![("body", rid)],
            VariantType::Vector3,
            m_body_get_constant_torque,
        ),
        (
            "body_test_motion",
            vec![
                ("body", rid),
                ("parameters", VariantType::Object),
                ("result", VariantType::Object),
            ],
            VariantType::Bool,
            m_body_test_motion,
        ),
        (
            "joint_make_pin",
            vec![
                ("joint", rid),
                ("body_a", rid),
                ("local_a", VariantType::Vector3),
                ("body_b", rid),
                ("local_b", VariantType::Vector3),
            ],
            nil,
            m_joint_make_pin,
        ),
        (
            "joint_make_hinge",
            vec![
                ("joint", rid),
                ("body_a", rid),
                ("hinge_axis_a", VariantType::Vector3),
                ("body_b", rid),
                ("hinge_axis_b", VariantType::Vector3),
            ],
            nil,
            m_joint_make_hinge,
        ),
        (
            "joint_make_slider",
            vec![
                ("joint", rid),
                ("body_a", rid),
                ("local_ref_a", VariantType::Vector3),
                ("body_b", rid),
                ("local_ref_b", VariantType::Vector3),
            ],
            nil,
            m_joint_make_slider,
        ),
        (
            "joint_make_cone_twist",
            vec![
                ("joint", rid),
                ("body_a", rid),
                ("local_ref_a", VariantType::Vector3),
                ("body_b", rid),
                ("local_ref_b", VariantType::Vector3),
            ],
            nil,
            m_joint_make_cone_twist,
        ),
        (
            "joint_make_generic_6dof",
            vec![
                ("joint", rid),
                ("body_a", rid),
                ("local_ref_a", VariantType::Vector3),
                ("body_b", rid),
                ("local_ref_b", VariantType::Vector3),
            ],
            nil,
            m_joint_make_generic_6dof,
        ),
        (
            "joint_get_type",
            vec![("joint", rid)],
            VariantType::Int,
            m_joint_get_type,
        ),
        (
            "joint_set_solver_priority",
            vec![("joint", rid), ("priority", VariantType::Int)],
            nil,
            m_joint_set_solver_priority,
        ),
        (
            "joint_get_solver_priority",
            vec![("joint", rid)],
            VariantType::Int,
            m_joint_get_solver_priority,
        ),
        (
            "joint_is_disabled_collisions_between_bodies",
            vec![("joint", rid)],
            VariantType::Bool,
            m_joint_is_disabled_collisions,
        ),
        (
            "pin_joint_set_local_a",
            vec![("joint", rid), ("local_a", VariantType::Vector3)],
            nil,
            m_pin_joint_set_local_a,
        ),
        (
            "pin_joint_get_local_a",
            vec![("joint", rid)],
            VariantType::Vector3,
            m_pin_joint_get_local_a,
        ),
        (
            "pin_joint_set_local_b",
            vec![("joint", rid), ("local_b", VariantType::Vector3)],
            nil,
            m_pin_joint_set_local_b,
        ),
        (
            "pin_joint_get_local_b",
            vec![("joint", rid)],
            VariantType::Vector3,
            m_pin_joint_get_local_b,
        ),
        (
            "generic_6dof_joint_set_flag",
            vec![
                ("joint", rid),
                ("axis", VariantType::Int),
                ("flag", VariantType::Int),
                ("enabled", VariantType::Bool),
            ],
            nil,
            m_generic_6dof_joint_set_flag,
        ),
        (
            "generic_6dof_joint_get_flag",
            vec![
                ("joint", rid),
                ("axis", VariantType::Int),
                ("flag", VariantType::Int),
            ],
            VariantType::Bool,
            m_generic_6dof_joint_get_flag,
        ),
        (
            "generic_6dof_joint_set_angular_target_rotation",
            vec![("joint", rid), ("rotation", VariantType::Vector3)],
            nil,
            m_generic_6dof_joint_set_angular_target_rotation,
        ),
        (
            "generic_6dof_joint_get_angular_target_rotation",
            vec![("joint", rid)],
            VariantType::Vector3,
            m_generic_6dof_joint_get_angular_target_rotation,
        ),
        (
            "body_get_shape_transform",
            vec![("body", rid), ("shape_idx", VariantType::Int)],
            VariantType::Transform3D,
            m_body_get_shape_transform,
        ),
        ("soft_body_create", vec![], rid, m_soft_body_create),
        ("soft_body_free", vec![("body", rid)], nil, m_soft_body_free),
        (
            "soft_body_set_space",
            vec![("body", rid), ("space", rid)],
            nil,
            m_soft_body_set_space,
        ),
        (
            "soft_body_get_space",
            vec![("body", rid)],
            rid,
            m_soft_body_get_space,
        ),
        (
            "soft_body_set_mesh",
            vec![("body", rid), ("mesh", nil)],
            nil,
            m_soft_body_set_mesh,
        ),
        (
            "soft_body_set_transform",
            vec![("body", rid), ("transform", VariantType::Transform3D)],
            nil,
            m_soft_body_set_transform,
        ),
        (
            "soft_body_get_state",
            vec![("body", rid)],
            VariantType::Int,
            m_soft_body_get_state,
        ),
        (
            "soft_body_set_state",
            vec![("body", rid), ("state", VariantType::Int)],
            nil,
            m_soft_body_set_state,
        ),
        (
            "soft_body_get_bounds",
            vec![("body", rid)],
            VariantType::Aabb,
            m_soft_body_get_bounds,
        ),
        (
            "soft_body_get_point_global_position",
            vec![("body", rid), ("point_index", VariantType::Int)],
            VariantType::Vector3,
            m_soft_body_get_point_global_position,
        ),
        (
            "soft_body_move_point",
            vec![
                ("body", rid),
                ("point_index", VariantType::Int),
                ("global_position", VariantType::Vector3),
            ],
            nil,
            m_soft_body_move_point,
        ),
        (
            "soft_body_pin_point",
            vec![
                ("body", rid),
                ("point_index", VariantType::Int),
                ("pin", VariantType::Bool),
            ],
            nil,
            m_soft_body_pin_point,
        ),
        (
            "soft_body_is_point_pinned",
            vec![("body", rid), ("point_index", VariantType::Int)],
            VariantType::Bool,
            m_soft_body_is_point_pinned,
        ),
        (
            "soft_body_remove_all_pinned_points",
            vec![("body", rid)],
            nil,
            m_soft_body_remove_all_pinned_points,
        ),
        (
            "soft_body_apply_central_force",
            vec![("body", rid), ("force", VariantType::Vector3)],
            nil,
            m_soft_body_apply_central_force,
        ),
        (
            "soft_body_apply_central_impulse",
            vec![("body", rid), ("impulse", VariantType::Vector3)],
            nil,
            m_soft_body_apply_central_impulse,
        ),
        (
            "soft_body_apply_point_force",
            vec![
                ("body", rid),
                ("point_index", VariantType::Int),
                ("force", VariantType::Vector3),
            ],
            nil,
            m_soft_body_apply_point_force,
        ),
        (
            "soft_body_apply_point_impulse",
            vec![
                ("body", rid),
                ("point_index", VariantType::Int),
                ("impulse", VariantType::Vector3),
            ],
            nil,
            m_soft_body_apply_point_impulse,
        ),
        (
            "soft_body_add_collision_exception",
            vec![("body", rid), ("body_b", rid)],
            nil,
            m_soft_body_add_collision_exception,
        ),
        (
            "soft_body_remove_collision_exception",
            vec![("body", rid), ("body_b", rid)],
            nil,
            m_soft_body_remove_collision_exception,
        ),
        (
            "soft_body_update_rendering_server",
            vec![
                ("body", rid),
                ("rendering_server_handler", VariantType::Object),
            ],
            nil,
            m_soft_body_update_rendering_server,
        ),
        (
            "soft_body_set_total_mass",
            vec![("body", rid), ("mass", VariantType::Float)],
            nil,
            m_soft_body_set_total_mass,
        ),
        (
            "soft_body_get_total_mass",
            vec![("body", rid)],
            VariantType::Float,
            m_soft_body_get_total_mass,
        ),
        (
            "soft_body_set_simulation_precision",
            vec![("body", rid), ("precision", VariantType::Int)],
            nil,
            m_soft_body_set_simulation_precision,
        ),
        (
            "soft_body_get_simulation_precision",
            vec![("body", rid)],
            VariantType::Int,
            m_soft_body_get_simulation_precision,
        ),
        (
            "soft_body_set_pressure_coefficient",
            vec![("body", rid), ("coefficient", VariantType::Float)],
            nil,
            m_soft_body_set_pressure_coefficient,
        ),
        (
            "soft_body_get_pressure_coefficient",
            vec![("body", rid)],
            VariantType::Float,
            m_soft_body_get_pressure_coefficient,
        ),
        (
            "soft_body_set_drag_coefficient",
            vec![("body", rid), ("coefficient", VariantType::Float)],
            nil,
            m_soft_body_set_drag_coefficient,
        ),
        (
            "soft_body_get_drag_coefficient",
            vec![("body", rid)],
            VariantType::Float,
            m_soft_body_get_drag_coefficient,
        ),
        (
            "soft_body_set_damping_coefficient",
            vec![("body", rid), ("coefficient", VariantType::Float)],
            nil,
            m_soft_body_set_damping_coefficient,
        ),
        (
            "soft_body_get_damping_coefficient",
            vec![("body", rid)],
            VariantType::Float,
            m_soft_body_get_damping_coefficient,
        ),
        (
            "soft_body_set_linear_stiffness",
            vec![("body", rid), ("stiffness", VariantType::Float)],
            nil,
            m_soft_body_set_linear_stiffness,
        ),
        (
            "soft_body_get_linear_stiffness",
            vec![("body", rid)],
            VariantType::Float,
            m_soft_body_get_linear_stiffness,
        ),
        (
            "soft_body_set_shrinking_factor",
            vec![("body", rid), ("factor", VariantType::Float)],
            nil,
            m_soft_body_set_shrinking_factor,
        ),
        (
            "soft_body_get_shrinking_factor",
            vec![("body", rid)],
            VariantType::Float,
            m_soft_body_get_shrinking_factor,
        ),
        (
            "soft_body_set_collision_layer",
            vec![("body", rid), ("layer", VariantType::Int)],
            nil,
            m_soft_body_set_collision_layer,
        ),
        (
            "soft_body_get_collision_layer",
            vec![("body", rid)],
            VariantType::Int,
            m_soft_body_get_collision_layer,
        ),
        (
            "soft_body_set_collision_mask",
            vec![("body", rid), ("mask", VariantType::Int)],
            nil,
            m_soft_body_set_collision_mask,
        ),
        (
            "soft_body_get_collision_mask",
            vec![("body", rid)],
            VariantType::Int,
            m_soft_body_get_collision_mask,
        ),
        (
            "soft_body_set_ray_pickable",
            vec![("body", rid), ("enable", VariantType::Bool)],
            nil,
            m_soft_body_set_ray_pickable,
        ),
        ("free_rid", vec![("rid", rid)], nil, m_free_rid),
        (
            "shape_create",
            vec![("type", VariantType::Int)],
            rid,
            m_shape_create,
        ),
        ("shape_free", vec![("shape", rid)], nil, m_shape_free),
        (
            "shape_set_data",
            vec![("shape", rid), ("data", nil)],
            nil,
            m_shape_set_data,
        ),
        (
            "shape_get_data",
            vec![("shape", rid)],
            nil,
            m_shape_get_data,
        ),
        (
            "shape_get_type",
            vec![("shape", rid)],
            VariantType::Int,
            m_shape_get_type,
        ),
        (
            "intersect_ray",
            vec![
                ("space", rid),
                ("from", VariantType::Vector3),
                ("to", VariantType::Vector3),
                ("exclude", VariantType::Array),
                ("collision_mask", VariantType::Int),
                ("collide_with_bodies", VariantType::Bool),
                ("collide_with_areas", VariantType::Bool),
                ("collide_with_faces", VariantType::Bool),
            ],
            nil,
            m_intersect_ray,
        ),
        (
            "intersect_point",
            vec![
                ("space", rid),
                ("position", VariantType::Vector3),
                ("max_results", VariantType::Int),
                ("exclude", VariantType::Array),
                ("collision_mask", VariantType::Int),
                ("collide_with_bodies", VariantType::Bool),
                ("collide_with_areas", VariantType::Bool),
            ],
            VariantType::Array,
            m_intersect_point,
        ),
        (
            "intersect_shape",
            vec![
                ("space", rid),
                ("shape", rid),
                ("transform", VariantType::Transform3D),
                ("motion", VariantType::Vector3),
                ("max_results", VariantType::Int),
                ("exclude", VariantType::Array),
                ("collision_mask", VariantType::Int),
                ("collide_with_bodies", VariantType::Bool),
                ("collide_with_areas", VariantType::Bool),
            ],
            VariantType::Array,
            m_intersect_shape,
        ),
        (
            "cast_motion",
            vec![
                ("space", rid),
                ("shape", rid),
                ("transform", VariantType::Transform3D),
                ("motion", VariantType::Vector3),
                ("margin", VariantType::Float),
                ("exclude", VariantType::Array),
                ("collision_mask", VariantType::Int),
                ("collide_with_bodies", VariantType::Bool),
                ("collide_with_areas", VariantType::Bool),
            ],
            VariantType::PackedFloat32Array,
            m_cast_motion,
        ),
        (
            "space_get_direct_state",
            vec![("space", rid)],
            VariantType::Object,
            m_space_get_direct_state,
        ),
        (
            "body_get_direct_state",
            vec![("body", rid)],
            VariantType::Object,
            m_body_get_direct_state,
        ),
        (
            "area_set_monitorable",
            vec![("area", rid), ("monitorable", VariantType::Bool)],
            nil,
            m_area_set_monitorable,
        ),
        (
            "body_test_motion_sweep",
            vec![
                ("body", rid),
                ("from", VariantType::Transform3D),
                ("motion", VariantType::Vector3),
                ("exclude", VariantType::Array),
            ],
            nil,
            m_body_test_motion_sweep,
        ),
        ("joint_create", vec![], rid, m_joint_create),
        ("joint_clear", vec![("joint", rid)], nil, m_joint_clear),
        ("joint_free", vec![("joint", rid)], nil, m_joint_free),
        (
            "joint_set_param",
            vec![
                ("joint", rid),
                ("param", VariantType::Int),
                ("value", VariantType::Float),
            ],
            nil,
            m_joint_set_param,
        ),
        (
            "joint_get_param",
            vec![("joint", rid), ("param", VariantType::Int)],
            VariantType::Float,
            m_joint_get_param,
        ),
        (
            "joint_set_transform",
            vec![("joint", rid), ("transform", VariantType::Transform3D)],
            nil,
            m_joint_set_transform,
        ),
        (
            "joint_rebind_anchors",
            vec![("joint", rid)],
            nil,
            m_joint_rebind_anchors,
        ),
        (
            "joint_get_transform",
            vec![("joint", rid)],
            VariantType::Transform3D,
            m_joint_get_transform,
        ),
        (
            "joint_set_body_a",
            vec![("joint", rid), ("body", rid)],
            nil,
            m_joint_set_body_a,
        ),
        (
            "joint_set_body_b",
            vec![("joint", rid), ("body", rid)],
            nil,
            m_joint_set_body_b,
        ),
        (
            "joint_get_body_a",
            vec![("joint", rid)],
            rid,
            m_joint_get_body_a,
        ),
        (
            "joint_get_body_b",
            vec![("joint", rid)],
            rid,
            m_joint_get_body_b,
        ),
        (
            "joint_disable_collisions_between_bodies",
            vec![("joint", rid), ("disabled", VariantType::Bool)],
            nil,
            m_joint_disable_collisions_between_bodies,
        ),
        (
            "pin_joint_set_param",
            vec![
                ("joint", rid),
                ("param", VariantType::Int),
                ("value", VariantType::Float),
            ],
            nil,
            m_pin_joint_set_param,
        ),
        (
            "pin_joint_get_param",
            vec![("joint", rid), ("param", VariantType::Int)],
            VariantType::Float,
            m_pin_joint_get_param,
        ),
        (
            "pin_joint_set_flag",
            vec![
                ("joint", rid),
                ("flag", VariantType::Int),
                ("enabled", VariantType::Bool),
            ],
            nil,
            m_pin_joint_set_flag,
        ),
        (
            "pin_joint_get_flag",
            vec![("joint", rid), ("flag", VariantType::Int)],
            VariantType::Bool,
            m_pin_joint_get_flag,
        ),
        (
            "hinge_joint_set_param",
            vec![
                ("joint", rid),
                ("param", VariantType::Int),
                ("value", VariantType::Float),
            ],
            nil,
            m_hinge_joint_set_param,
        ),
        (
            "hinge_joint_get_param",
            vec![("joint", rid), ("param", VariantType::Int)],
            VariantType::Float,
            m_hinge_joint_get_param,
        ),
        (
            "hinge_joint_set_flag",
            vec![
                ("joint", rid),
                ("flag", VariantType::Int),
                ("enabled", VariantType::Bool),
            ],
            nil,
            m_hinge_joint_set_flag,
        ),
        (
            "hinge_joint_get_flag",
            vec![("joint", rid), ("flag", VariantType::Int)],
            VariantType::Bool,
            m_hinge_joint_get_flag,
        ),
        (
            "slider_joint_set_param",
            vec![
                ("joint", rid),
                ("param", VariantType::Int),
                ("value", VariantType::Float),
            ],
            nil,
            m_slider_joint_set_param,
        ),
        (
            "slider_joint_get_param",
            vec![("joint", rid), ("param", VariantType::Int)],
            VariantType::Float,
            m_slider_joint_get_param,
        ),
        (
            "cone_twist_joint_set_param",
            vec![
                ("joint", rid),
                ("param", VariantType::Int),
                ("value", VariantType::Float),
            ],
            nil,
            m_cone_twist_joint_set_param,
        ),
        (
            "cone_twist_joint_get_param",
            vec![("joint", rid), ("param", VariantType::Int)],
            VariantType::Float,
            m_cone_twist_joint_get_param,
        ),
        (
            "generic_6dof_joint_set_param",
            vec![
                ("joint", rid),
                ("axis", VariantType::Int),
                ("param", VariantType::Int),
                ("value", VariantType::Float),
            ],
            nil,
            m_generic_6dof_joint_set_param,
        ),
        (
            "generic_6dof_joint_get_param",
            vec![
                ("joint", rid),
                ("axis", VariantType::Int),
                ("param", VariantType::Int),
            ],
            VariantType::Float,
            m_generic_6dof_joint_get_param,
        ),
        ("step", vec![("delta", VariantType::Float)], nil, m_step),
        (
            "set_active",
            vec![("active", VariantType::Bool)],
            nil,
            m_set_active,
        ),
        ("is_active", vec![], VariantType::Bool, m_is_active),
        (
            "get_process_info",
            vec![("process_info", VariantType::Int)],
            VariantType::Int,
            m_get_process_info,
        ),
    ]
}

// ------------------------------------------------------------------ joints

fn m_joint_create(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        physics_server_3d()
            .joints
            .allocate(joints::Joint3D::default()),
    ))
}

fn m_joint_clear(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    physics_server_3d()
        .joints
        .with_mut(joint, |slot| *slot = joints::Joint3D::default());
    Ok(Variant::Nil)
}

fn m_joint_free(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    physics_server_3d().joints.free(arg_rid(args, 0));
    Ok(Variant::Nil)
}

fn m_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let param = arg_int(args, 1) as usize;
    let value = arg_float(args, 2);
    physics_server_3d().joints.with_mut(joint, |slot| {
        if param < joints::joint_param::COUNT {
            slot.params[param] = value;
        }
    });
    Ok(Variant::Nil)
}

fn m_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let param = arg_int(args, 1) as usize;
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| slot.params.get(param).copied().unwrap_or(0.0))
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_joint_set_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let transform = arg_transform(args, 1);
    physics_server_3d()
        .joints
        .with_mut(joint, |slot| slot.transform = transform);
    Ok(Variant::Nil)
}

fn m_joint_get_transform(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let transform = physics_server_3d()
        .joints
        .with(joint, |slot| slot.transform)
        .unwrap_or(Transform3D::IDENTITY);
    Ok(Variant::Transform3D(transform))
}

fn m_joint_rebind_anchors(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let (body_a, body_b, transform) = match physics_server_3d()
        .joints
        .with(joint, |slot| (slot.body_a, slot.body_b, slot.transform))
    {
        Some(values) => values,
        None => return Ok(Variant::Nil),
    };
    let bodies: Vec<(Rid, Body3D)> = [body_a, body_b]
        .iter()
        .filter_map(|rid| body_snapshot(*rid).map(|body| (*rid, body)))
        .collect();
    physics_server_3d().joints.with_mut(joint, |slot| {
        slot.transform = transform;
        joints::rebind_anchors(slot, &bodies);
    });
    Ok(Variant::Nil)
}

fn m_joint_set_body_a(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let body = arg_rid(args, 1);
    physics_server_3d()
        .joints
        .with_mut(joint, |slot| slot.body_a = body);
    Ok(Variant::Nil)
}

fn m_joint_set_body_b(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let body = arg_rid(args, 1);
    physics_server_3d()
        .joints
        .with_mut(joint, |slot| slot.body_b = body);
    Ok(Variant::Nil)
}

fn m_joint_get_body_a(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    Ok(Variant::Rid(
        physics_server_3d()
            .joints
            .with(joint, |slot| slot.body_a)
            .unwrap_or(Rid::none()),
    ))
}

fn m_joint_get_body_b(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    Ok(Variant::Rid(
        physics_server_3d()
            .joints
            .with(joint, |slot| slot.body_b)
            .unwrap_or(Rid::none()),
    ))
}

fn m_joint_disable_collisions_between_bodies(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let disabled = arg_bool(args, 1);
    physics_server_3d()
        .joints
        .with_mut(joint, |slot| slot.disabled_collisions = disabled);
    Ok(Variant::Nil)
}

fn set_joint_array(
    args: &[Variant],
    slot: &mut joints::Joint3D,
    pick: fn(&mut joints::Joint3D) -> &mut [f32],
) {
    let param = arg_int(args, 1) as usize;
    let value = arg_float(args, 2);
    let array = pick(slot);
    if param < array.len() {
        array[param] = value;
    }
}

fn get_joint_array(
    args: &[Variant],
    slot: &joints::Joint3D,
    pick: fn(&joints::Joint3D) -> &[f32],
) -> f32 {
    let param = arg_int(args, 1) as usize;
    pick(slot).get(param).copied().unwrap_or(0.0)
}

fn m_pin_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    physics_server_3d().joints.with_mut(joint, |slot| {
        slot.kind = joints::joint_type::PIN;
        set_joint_array(args, slot, |slot| &mut slot.pin_params);
    });
    Ok(Variant::Nil)
}

fn m_pin_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| {
            get_joint_array(args, slot, |slot| &slot.pin_params)
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_pin_joint_set_flag(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let flag = arg_int(args, 1) as usize;
    let enabled = arg_bool(args, 2);
    physics_server_3d().joints.with_mut(joint, |slot| {
        if flag < slot.pin_flags.len() {
            slot.pin_flags[flag] = enabled;
        }
    });
    Ok(Variant::Nil)
}

fn m_pin_joint_get_flag(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let flag = arg_int(args, 1) as usize;
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| {
            slot.pin_flags.get(flag).copied().unwrap_or(false)
        })
        .unwrap_or(false);
    Ok(Variant::Bool(value))
}

fn m_hinge_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    physics_server_3d().joints.with_mut(joint, |slot| {
        slot.kind = joints::joint_type::HINGE;
        set_joint_array(args, slot, |slot| &mut slot.hinge_params);
    });
    Ok(Variant::Nil)
}

fn m_hinge_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| {
            get_joint_array(args, slot, |slot| &slot.hinge_params)
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_hinge_joint_set_flag(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let flag = arg_int(args, 1) as usize;
    let enabled = arg_bool(args, 2);
    physics_server_3d().joints.with_mut(joint, |slot| {
        if flag < slot.hinge_flags.len() {
            slot.hinge_flags[flag] = enabled;
        }
    });
    Ok(Variant::Nil)
}

fn m_hinge_joint_get_flag(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let flag = arg_int(args, 1) as usize;
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| {
            slot.hinge_flags.get(flag).copied().unwrap_or(false)
        })
        .unwrap_or(false);
    Ok(Variant::Bool(value))
}

fn m_slider_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    physics_server_3d().joints.with_mut(joint, |slot| {
        slot.kind = joints::joint_type::SLIDER;
        set_joint_array(args, slot, |slot| &mut slot.slider_params);
    });
    Ok(Variant::Nil)
}

fn m_slider_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| {
            get_joint_array(args, slot, |slot| &slot.slider_params)
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_cone_twist_joint_set_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    physics_server_3d().joints.with_mut(joint, |slot| {
        slot.kind = joints::joint_type::CONE_TWIST;
    });
    Ok(Variant::Nil)
}

fn m_cone_twist_joint_get_param(_object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let _ = args;
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| slot.params[joints::joint_param::BIAS])
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_generic_6dof_joint_set_param(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    physics_server_3d().joints.with_mut(joint, |slot| {
        slot.kind = joints::joint_type::GENERIC_6DOF;
    });
    Ok(Variant::Nil)
}

fn m_generic_6dof_joint_get_param(
    _object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let joint = arg_rid(args, 0);
    let _ = args;
    let value = physics_server_3d()
        .joints
        .with(joint, |slot| slot.params[joints::joint_param::BIAS])
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

/// Registers `PhysicsServer3D` with `ClassDB` (idempotent).
fn server_object() -> &'static bodot_core::object::ObjectHandle {
    static SERVER: OnceLock<bodot_core::object::ObjectHandle> = OnceLock::new();
    SERVER.get_or_init(|| {
        init_physics_3d_classes();
        Object::new("PhysicsServer3D").expect("PhysicsServer3D")
    })
}

/// Invokes a server method by name, as the scene nodes do.
pub fn call_method(name: &str, args: &[Variant]) -> Result<Variant, String> {
    let handle = server_object();
    let mut object = handle.lock().unwrap_or_else(|error| error.into_inner());
    object.call(name, args)
}

pub fn init_physics_3d_classes() {
    bodot_core::object::init_object_classes();
    if class_db().class_exists("PhysicsServer3D") {
        return;
    }
    direct::init_direct_state_classes();
    let mut info = ClassInfo::new("PhysicsServer3D", Some("Object")).constructor(|| Box::new(()));
    for (name, args, return_type, function) in method_table() {
        info = info.method(method(name, &args, return_type, function));
    }
    register_class(info).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        init_physics_3d_classes();
        reset_physics_server_3d();
        guard
    }

    fn server() -> bodot_core::object::ObjectHandle {
        Object::new("PhysicsServer3D").expect("server")
    }

    fn call(name: &str, args: &[Variant]) -> Variant {
        server()
            .lock()
            .unwrap()
            .call(name, args)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    fn rid_of(value: Variant) -> Rid {
        match value {
            Variant::Rid(rid) => rid,
            other => panic!("expected a RID, got {other:?}"),
        }
    }

    #[test]
    fn bodies_fall_with_space_gravity() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(body), Variant::Int(body_mode::RIGID)],
        );
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        call(
            "body_set_transform",
            &[
                Variant::Rid(body),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 10.0, 0.0),
                )),
            ],
        );
        for _ in 0..60 {
            call("step", &[Variant::Float(1.0 / 60.0)]);
        }
        let state = call(
            "body_get_state",
            &[Variant::Rid(body), Variant::Int(body_state::TRANSFORM)],
        );
        let Variant::Transform3D(transform) = state else {
            panic!("expected a transform");
        };
        // 9.8 m/s^2 for one second: about -4.9 m, minus damping.
        assert!(transform.origin.y < 5.5, "fell to {:?}", transform.origin);
        assert!(
            transform.origin.y > 2.0,
            "fell too far: {:?}",
            transform.origin
        );
    }

    #[test]
    fn area_gravity_override_wins_by_priority() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let area = rid_of(call("area_create", &[]));
        let shape = rid_of(call(
            "shape_create",
            &[Variant::Int(shape::shape_type::SPHERE)],
        ));
        call(
            "shape_set_data",
            &[
                Variant::Rid(shape),
                Variant::Dictionary({
                    let dict = bodot_core::variant::Dictionary::new();
                    dict.insert(
                        Variant::String(bodot_core::string::GString::from_utf8("type")),
                        Variant::String(bodot_core::string::GString::from_utf8("Sphere")),
                    );
                    dict.insert(
                        Variant::String(bodot_core::string::GString::from_utf8("radius")),
                        Variant::Float(100.0),
                    );
                    dict
                }),
            ],
        );
        call("area_set_space", &[Variant::Rid(area), Variant::Rid(space)]);
        call(
            "area_add_shape",
            &[
                Variant::Rid(area),
                Variant::Rid(shape),
                Variant::Transform3D(Transform3D::IDENTITY),
            ],
        );
        call(
            "area_set_param",
            &[
                Variant::Rid(area),
                Variant::Int(area_param::GRAVITY_OVERRIDE_MODE as i64),
                Variant::Float(1.0),
            ],
        );
        call(
            "area_set_param",
            &[
                Variant::Rid(area),
                Variant::Int(area_param::GRAVITY as i64),
                Variant::Float(100.0),
            ],
        );
        let body = rid_of(call("body_create", &[]));
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        for _ in 0..30 {
            call("step", &[Variant::Float(1.0 / 60.0)]);
        }
        let Variant::Vector3(velocity) = call(
            "body_get_state",
            &[
                Variant::Rid(body),
                Variant::Int(body_state::LINEAR_VELOCITY),
            ],
        ) else {
            panic!("expected a velocity");
        };
        assert!(velocity.y < -30.0, "area gravity not applied: {velocity:?}");
    }

    #[test]
    fn static_bodies_do_not_integrate() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(body), Variant::Int(body_mode::STATIC)],
        );
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        for _ in 0..10 {
            call("step", &[Variant::Float(1.0 / 60.0)]);
        }
        let Variant::Transform3D(transform) = call(
            "body_get_state",
            &[Variant::Rid(body), Variant::Int(body_state::TRANSFORM)],
        ) else {
            panic!("expected a transform");
        };
        assert_eq!(transform.origin, Vector3::ZERO);
    }

    #[test]
    fn freeing_a_space_detaches_its_bodies() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        call("space_free", &[Variant::Rid(space)]);
        assert!(space_snapshot(space).is_none());
        assert_eq!(body_snapshot(body).unwrap().space, None);
    }

    fn add_shape(body: Rid, type_id: i64, params: &[(&str, Variant)]) {
        let shape = rid_of(call("shape_create", &[Variant::Int(type_id)]));
        let dict = Dictionary::new();
        dict.insert(
            key("type"),
            Variant::String(bodot_core::string::GString::from_utf8(match type_id {
                shape::shape_type::SPHERE => "Sphere",
                shape::shape_type::BOX => "Box",
                shape::shape_type::WORLD_BOUNDARY => "WorldBoundary",
                shape::shape_type::SEPARATION_RAY => "SeparationRay",
                _ => "Sphere",
            })),
        );
        for (name, value) in params {
            dict.insert(key(name), value.clone());
        }
        call(
            "shape_set_data",
            &[Variant::Rid(shape), Variant::Dictionary(dict)],
        );
        call(
            "body_add_shape",
            &[
                Variant::Rid(body),
                Variant::Rid(shape),
                Variant::Transform3D(Transform3D::IDENTITY),
            ],
        );
    }

    #[test]
    fn sphere_rests_on_a_static_box() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let floor = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(floor), Variant::Int(body_mode::STATIC)],
        );
        call(
            "body_set_space",
            &[Variant::Rid(floor), Variant::Rid(space)],
        );
        call(
            "body_set_transform",
            &[
                Variant::Rid(floor),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, -0.5, 0.0),
                )),
            ],
        );
        add_shape(
            floor,
            shape::shape_type::BOX,
            &[("size", Variant::Vector3(Vector3::new(4.0, 1.0, 4.0)))],
        );
        let ball = rid_of(call("body_create", &[]));
        call("body_set_space", &[Variant::Rid(ball), Variant::Rid(space)]);
        call(
            "body_set_transform",
            &[
                Variant::Rid(ball),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 3.0, 0.0),
                )),
            ],
        );
        add_shape(
            ball,
            shape::shape_type::SPHERE,
            &[("radius", Variant::Float(0.5))],
        );
        for _ in 0..180 {
            call("step", &[Variant::Float(1.0 / 60.0)]);
        }
        let Variant::Transform3D(transform) = call(
            "body_get_state",
            &[Variant::Rid(ball), Variant::Int(body_state::TRANSFORM)],
        ) else {
            panic!("expected a transform");
        };
        assert!(
            transform.origin.y > 0.3 && transform.origin.y < 0.8,
            "sphere did not rest on the box: {:?}",
            transform.origin
        );
    }

    #[test]
    fn space_parameters_and_center_of_mass_round_trip() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let Variant::Float(default_iterations) = call(
            "space_get_param",
            &[
                Variant::Rid(space),
                Variant::Int(space_param::SOLVER_ITERATIONS as i64),
            ],
        ) else {
            panic!("expected iterations");
        };
        assert_eq!(default_iterations, 16.0);
        let Variant::Float(default_bias) = call(
            "space_get_param",
            &[
                Variant::Rid(space),
                Variant::Int(space_param::CONTACT_DEFAULT_BIAS as i64),
            ],
        ) else {
            panic!("expected a bias");
        };
        assert!((default_bias - 0.8).abs() < 1e-6);
        call(
            "space_set_param",
            &[
                Variant::Rid(space),
                Variant::Int(space_param::SOLVER_ITERATIONS as i64),
                Variant::Float(8.0),
            ],
        );
        let Variant::Float(iterations) = call(
            "space_get_param",
            &[
                Variant::Rid(space),
                Variant::Int(space_param::SOLVER_ITERATIONS as i64),
            ],
        ) else {
            panic!("expected iterations");
        };
        assert_eq!(iterations, 8.0);

        let body = rid_of(call("body_create", &[]));
        call(
            "body_set_param",
            &[
                Variant::Rid(body),
                Variant::Int(body_param::CENTER_OF_MASS as i64),
                Variant::Vector3(Vector3::new(1.0, 2.0, 3.0)),
            ],
        );
        let Variant::Vector3(center) = call(
            "body_get_param",
            &[
                Variant::Rid(body),
                Variant::Int(body_param::CENTER_OF_MASS as i64),
            ],
        ) else {
            panic!("expected a center of mass");
        };
        assert_eq!(center, Vector3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn box_rests_on_a_world_boundary() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let floor = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(floor), Variant::Int(body_mode::STATIC)],
        );
        call(
            "body_set_space",
            &[Variant::Rid(floor), Variant::Rid(space)],
        );
        add_shape(floor, shape::shape_type::WORLD_BOUNDARY, &[]);
        let box_body = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(box_body), Variant::Int(body_mode::RIGID)],
        );
        call(
            "body_set_space",
            &[Variant::Rid(box_body), Variant::Rid(space)],
        );
        call(
            "body_set_transform",
            &[
                Variant::Rid(box_body),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 3.0, 0.0),
                )),
            ],
        );
        add_shape(
            box_body,
            shape::shape_type::BOX,
            &[("size", Variant::Vector3(Vector3::ONE))],
        );
        for _ in 0..180 {
            call("step", &[Variant::Float(1.0 / 60.0)]);
        }
        let Variant::Transform3D(transform) = call(
            "body_get_state",
            &[Variant::Rid(box_body), Variant::Int(body_state::TRANSFORM)],
        ) else {
            panic!("expected a transform");
        };
        assert!(
            transform.origin.y > 0.4 && transform.origin.y < 0.7,
            "box did not rest on the world boundary: {:?}",
            transform.origin
        );
    }

    #[test]
    fn ccd_stops_a_fast_box_at_a_thin_floor() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let floor = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(floor), Variant::Int(body_mode::STATIC)],
        );
        call(
            "body_set_space",
            &[Variant::Rid(floor), Variant::Rid(space)],
        );
        call(
            "body_set_transform",
            &[
                Variant::Rid(floor),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 200.0, 0.0),
                )),
            ],
        );
        add_shape(
            floor,
            shape::shape_type::BOX,
            &[("size", Variant::Vector3(Vector3::new(100.0, 1.0, 100.0)))],
        );
        let fast = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(fast), Variant::Int(body_mode::RIGID)],
        );
        call("body_set_space", &[Variant::Rid(fast), Variant::Rid(space)]);
        call(
            "body_set_param",
            &[
                Variant::Rid(fast),
                Variant::Int(body_param::GRAVITY_SCALE as i64),
                Variant::Float(0.0),
            ],
        );
        call(
            "body_set_state",
            &[
                Variant::Rid(fast),
                Variant::Int(body_state::LINEAR_VELOCITY),
                Variant::Vector3(Vector3::new(0.0, 5000.0, 0.0)),
            ],
        );
        call(
            "body_set_enable_continuous_collision_detection",
            &[Variant::Rid(fast), Variant::Bool(true)],
        );
        add_shape(
            fast,
            shape::shape_type::BOX,
            &[("size", Variant::Vector3(Vector3::ONE))],
        );
        for _ in 0..30 {
            call("step", &[Variant::Float(1.0 / 60.0)]);
        }
        let Variant::Transform3D(transform) = call(
            "body_get_state",
            &[Variant::Rid(fast), Variant::Int(body_state::TRANSFORM)],
        ) else {
            panic!("expected a transform");
        };
        assert!(
            transform.origin.y < 200.0,
            "ccd body tunnelled to {:?}",
            transform.origin
        );
    }

    #[test]
    fn intersect_ray_hits_a_sphere() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(body), Variant::Int(body_mode::STATIC)],
        );
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        call(
            "body_set_transform",
            &[
                Variant::Rid(body),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 0.0, -5.0),
                )),
            ],
        );
        add_shape(
            body,
            shape::shape_type::SPHERE,
            &[("radius", Variant::Float(1.0))],
        );
        let hit = call(
            "intersect_ray",
            &[
                Variant::Rid(space),
                Variant::Vector3(Vector3::ZERO),
                Variant::Vector3(Vector3::new(0.0, 0.0, -10.0)),
                Variant::Array(bodot_core::variant::Array::new()),
                Variant::Int(1),
                Variant::Bool(true),
                Variant::Bool(false),
                Variant::Bool(false),
            ],
        );
        let Variant::Dictionary(dict) = hit else {
            panic!("expected a ray hit, got {hit:?}");
        };
        let Some(Variant::Vector3(position)) = dict.get(&key("position")) else {
            panic!("expected a position");
        };
        assert!((position.z + 4.0).abs() < 0.05, "hit at {position:?}");
    }

    #[test]
    fn intersect_point_reports_containing_bodies() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(body), Variant::Int(body_mode::STATIC)],
        );
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        add_shape(
            body,
            shape::shape_type::SPHERE,
            &[("radius", Variant::Float(2.0))],
        );
        let hits = |point: Vector3| match call(
            "intersect_point",
            &[
                Variant::Rid(space),
                Variant::Vector3(point),
                Variant::Int(8),
                Variant::Array(bodot_core::variant::Array::new()),
                Variant::Int(1),
                Variant::Bool(true),
                Variant::Bool(false),
            ],
        ) {
            Variant::Array(array) => array.size(),
            _ => 0,
        };
        assert_eq!(hits(Vector3::new(0.5, 0.0, 0.0)), 1);
        assert_eq!(hits(Vector3::new(3.0, 0.0, 0.0)), 0);
    }

    #[test]
    fn direct_states_expose_queries_and_body_state() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(body), Variant::Int(body_mode::STATIC)],
        );
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        call(
            "body_set_transform",
            &[
                Variant::Rid(body),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 0.0, -5.0),
                )),
            ],
        );
        add_shape(
            body,
            shape::shape_type::SPHERE,
            &[("radius", Variant::Float(1.0))],
        );

        let Variant::Object(space_state_id) =
            call("space_get_direct_state", &[Variant::Rid(space)])
        else {
            panic!("expected a direct space state object");
        };
        let space_state = bodot_core::object::ObjectDb::get(
            bodot_core::object::ObjectId::from_raw(space_state_id),
        )
        .expect("space state object");
        let hit = space_state
            .lock()
            .unwrap()
            .call(
                "intersect_ray",
                &[
                    Variant::Vector3(Vector3::ZERO),
                    Variant::Vector3(Vector3::new(0.0, 0.0, -10.0)),
                    Variant::Array(bodot_core::variant::Array::new()),
                    Variant::Int(1),
                    Variant::Bool(true),
                    Variant::Bool(false),
                    Variant::Bool(false),
                ],
            )
            .unwrap();
        assert!(matches!(hit, Variant::Dictionary(_)), "ray missed: {hit:?}");

        let Variant::Object(body_state_id) = call("body_get_direct_state", &[Variant::Rid(body)])
        else {
            panic!("expected a direct body state object");
        };
        let body_state = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(
            body_state_id,
        ))
        .expect("body state object");
        let transform = body_state
            .lock()
            .unwrap()
            .call("get_transform", &[])
            .unwrap();
        assert_eq!(
            transform,
            Variant::Transform3D(Transform3D::new(
                Basis::IDENTITY,
                Vector3::new(0.0, 0.0, -5.0)
            ))
        );
    }

    #[test]
    fn shapes_round_trip_their_data() {
        let _guard = lock();
        let shape = rid_of(call(
            "shape_create",
            &[Variant::Int(shape::shape_type::SPHERE)],
        ));
        let data = call("shape_get_data", &[Variant::Rid(shape)]);
        let Variant::Dictionary(dict) = data else {
            panic!("expected a dictionary");
        };
        assert_eq!(
            dict.get(&Variant::String(bodot_core::string::GString::from_utf8(
                "type"
            ))),
            Some(Variant::String(bodot_core::string::GString::from_utf8(
                "Sphere"
            )))
        );
        assert_eq!(
            call("shape_get_type", &[Variant::Rid(shape)]),
            Variant::Int(shape::shape_type::SPHERE)
        );
    }

    #[test]
    fn typed_shape_creates_and_margins() {
        let _guard = lock();
        for (name, expected) in [
            ("sphere_shape_create", shape::shape_type::SPHERE),
            ("box_shape_create", shape::shape_type::BOX),
            ("capsule_shape_create", shape::shape_type::CAPSULE),
            ("cylinder_shape_create", shape::shape_type::CYLINDER),
            (
                "convex_polygon_shape_create",
                shape::shape_type::CONVEX_POLYGON,
            ),
            (
                "concave_polygon_shape_create",
                shape::shape_type::CONCAVE_POLYGON,
            ),
            ("heightmap_shape_create", shape::shape_type::HEIGHTMAP),
            (
                "separation_ray_shape_create",
                shape::shape_type::SEPARATION_RAY,
            ),
            (
                "world_boundary_shape_create",
                shape::shape_type::WORLD_BOUNDARY,
            ),
        ] {
            let shape = rid_of(call(name, &[]));
            assert_eq!(
                call("shape_get_type", &[Variant::Rid(shape)]),
                Variant::Int(expected),
                "{name} must report its type"
            );
            let Variant::Float(margin) = call("shape_get_margin", &[Variant::Rid(shape)]) else {
                panic!("expected a margin");
            };
            assert!((margin - 0.04).abs() < 1e-6, "default margin, got {margin}");
            call(
                "shape_set_margin",
                &[Variant::Rid(shape), Variant::Float(0.1)],
            );
            let Variant::Float(margin) = call("shape_get_margin", &[Variant::Rid(shape)]) else {
                panic!("expected a margin");
            };
            assert!((margin - 0.1).abs() < 1e-6, "stored margin, got {margin}");
            call("free_rid", &[Variant::Rid(shape)]);
            assert!(
                shape_data(shape).is_none(),
                "{name} must free through free_rid"
            );
        }
    }

    fn settle_hundred_boxes() -> (Vec<Vector3>, Vec<f32>) {
        let space = rid_of(call("space_create", &[]));
        let ground_shape = rid_of(call("box_shape_create", &[]));
        call(
            "shape_set_data",
            &[
                Variant::Rid(ground_shape),
                shape_variant_box(Vector3::new(40.0, 1.0, 40.0)),
            ],
        );
        let ground = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(ground), Variant::Int(body_mode::STATIC)],
        );
        call(
            "body_set_space",
            &[Variant::Rid(ground), Variant::Rid(space)],
        );
        call(
            "body_set_transform",
            &[
                Variant::Rid(ground),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, -0.5, 0.0),
                )),
            ],
        );
        call(
            "body_add_shape",
            &[
                Variant::Rid(ground),
                Variant::Rid(ground_shape),
                Variant::Transform3D(Transform3D::IDENTITY),
            ],
        );
        let mut boxes = Vec::new();
        for row in 0..10 {
            for column in 0..10 {
                let shape = rid_of(call("box_shape_create", &[]));
                call(
                    "shape_set_data",
                    &[
                        Variant::Rid(shape),
                        shape_variant_box(Vector3::new(1.0, 1.0, 1.0)),
                    ],
                );
                let body = rid_of(call("body_create", &[]));
                call(
                    "body_set_mode",
                    &[Variant::Rid(body), Variant::Int(body_mode::RIGID)],
                );
                call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
                call(
                    "body_set_transform",
                    &[
                        Variant::Rid(body),
                        Variant::Transform3D(Transform3D::new(
                            Basis::IDENTITY,
                            Vector3::new(column as f32 * 1.5 - 6.75, 0.5 + row as f32 * 1.5, 0.0),
                        )),
                    ],
                );
                call(
                    "body_add_shape",
                    &[
                        Variant::Rid(body),
                        Variant::Rid(shape),
                        Variant::Transform3D(Transform3D::IDENTITY),
                    ],
                );
                boxes.push(body);
            }
        }
        for _ in 0..600 {
            step(1.0 / 60.0);
        }
        let positions: Vec<Vector3> = boxes
            .iter()
            .map(|body| {
                let Variant::Transform3D(transform) = call(
                    "body_get_state",
                    &[Variant::Rid(*body), Variant::Int(body_state::TRANSFORM)],
                ) else {
                    panic!("expected a transform");
                };
                transform.origin
            })
            .collect();
        let speeds = boxes
            .iter()
            .map(|body| {
                let Variant::Vector3(velocity) = call(
                    "body_get_state",
                    &[
                        Variant::Rid(*body),
                        Variant::Int(body_state::LINEAR_VELOCITY),
                    ],
                ) else {
                    panic!("expected a velocity");
                };
                velocity.length()
            })
            .collect();
        (positions, speeds)
    }

    #[test]
    fn hundred_boxes_settle_on_a_plane() {
        let first = {
            let _guard = lock();
            settle_hundred_boxes()
        };
        let lowest = first
            .0
            .iter()
            .map(|origin| origin.y)
            .fold(f32::INFINITY, f32::min);
        assert!(lowest > 0.4, "a box tunnelled through the plane: {lowest}");
        let slowest = first.1.iter().copied().fold(0.0, f32::max);
        assert!(slowest < 0.5, "boxes still moving at {slowest} m/s");
        let second = {
            let _guard = lock();
            settle_hundred_boxes()
        };
        let mut worst = 0.0f32;
        for (a, b) in first.0.iter().zip(second.0.iter()) {
            worst = worst.max((*a - *b).length());
        }
        assert!(
            worst < 1e-3,
            "settling must be deterministic, drift {worst:e}"
        );

        let golden = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/golden/physics3d_hundred_boxes.txt"
        ));
        let expected: Vec<Vector3> = golden
            .lines()
            .map(|line| {
                let values: Vec<f32> = line
                    .split_whitespace()
                    .map(|value| value.parse().expect("golden coordinate"))
                    .collect();
                assert_eq!(values.len(), 3, "bad golden line: {line}");
                Vector3::new(values[0], values[1], values[2])
            })
            .collect();
        assert_eq!(expected.len(), first.0.len());
        for (index, (actual, expected)) in first.0.iter().zip(&expected).enumerate() {
            assert!(
                (*actual - *expected).length() < 1e-3,
                "box {index} settled at {actual:?}, golden {expected:?}"
            );
        }
    }

    #[test]
    fn body_impulses_and_torques_change_motion() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        let shape = rid_of(call("box_shape_create", &[]));
        call(
            "shape_set_data",
            &[
                Variant::Rid(shape),
                shape_variant_box(Vector3::new(1.0, 1.0, 1.0)),
            ],
        );
        call(
            "body_add_shape",
            &[
                Variant::Rid(body),
                Variant::Rid(shape),
                Variant::Transform3D(Transform3D::IDENTITY),
            ],
        );
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        call(
            "body_set_param",
            &[
                Variant::Rid(body),
                Variant::Int(body_param::MASS as i64),
                Variant::Float(2.0),
            ],
        );

        call(
            "body_apply_central_impulse",
            &[
                Variant::Rid(body),
                Variant::Vector3(Vector3::new(4.0, 0.0, 0.0)),
            ],
        );
        let Variant::Vector3(velocity) = call(
            "body_get_state",
            &[
                Variant::Rid(body),
                Variant::Int(body_state::LINEAR_VELOCITY),
            ],
        ) else {
            panic!("expected a velocity");
        };
        assert!(
            (velocity.x - 2.0).abs() < 1e-4,
            "impulse / mass, got {velocity:?}"
        );

        call(
            "body_set_state",
            &[
                Variant::Rid(body),
                Variant::Int(body_state::LINEAR_VELOCITY),
                Variant::Vector3(Vector3::ZERO),
            ],
        );
        call(
            "body_apply_impulse",
            &[
                Variant::Rid(body),
                Variant::Vector3(Vector3::new(0.0, 0.0, 2.0)),
                Variant::Vector3(Vector3::new(1.0, 0.0, 0.0)),
            ],
        );
        let Variant::Vector3(spin) = call(
            "body_get_state",
            &[
                Variant::Rid(body),
                Variant::Int(body_state::ANGULAR_VELOCITY),
            ],
        ) else {
            panic!("expected an angular velocity");
        };
        assert!(
            spin.y.abs() > 1e-3,
            "an offset impulse must spin the body, got {spin:?}"
        );

        call(
            "body_apply_torque_impulse",
            &[
                Variant::Rid(body),
                Variant::Vector3(Vector3::new(0.0, 1.0, 0.0)),
            ],
        );
        let Variant::Vector3(spin) = call(
            "body_get_state",
            &[
                Variant::Rid(body),
                Variant::Int(body_state::ANGULAR_VELOCITY),
            ],
        ) else {
            panic!("expected an angular velocity");
        };
        assert!(spin.y.abs() > 1e-3);

        call(
            "body_set_constant_torque",
            &[
                Variant::Rid(body),
                Variant::Vector3(Vector3::new(0.0, 2.0, 0.0)),
            ],
        );
        assert_eq!(
            call("body_get_constant_torque", &[Variant::Rid(body)]),
            Variant::Vector3(Vector3::new(0.0, 2.0, 0.0))
        );
    }

    #[test]
    fn body_axis_locks_and_omit_force_integration() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let body = rid_of(call("body_create", &[]));
        let shape = rid_of(call("sphere_shape_create", &[]));
        call(
            "body_add_shape",
            &[
                Variant::Rid(body),
                Variant::Rid(shape),
                Variant::Transform3D(Transform3D::IDENTITY),
            ],
        );
        call("body_set_space", &[Variant::Rid(body), Variant::Rid(space)]);
        call(
            "body_set_axis_lock",
            &[Variant::Rid(body), Variant::Int(1), Variant::Bool(true)],
        );
        assert_eq!(
            call(
                "body_is_axis_locked",
                &[Variant::Rid(body), Variant::Int(1)]
            ),
            Variant::Bool(true)
        );
        step(1.0 / 60.0);
        let Variant::Transform3D(transform) = call(
            "body_get_state",
            &[Variant::Rid(body), Variant::Int(body_state::TRANSFORM)],
        ) else {
            panic!("expected a transform");
        };
        assert!(
            transform.origin.y.abs() < 1e-6,
            "a locked Y axis must not fall, got {:?}",
            transform.origin
        );

        call(
            "body_set_omit_force_integration",
            &[Variant::Rid(body), Variant::Bool(true)],
        );
        assert_eq!(
            call("body_is_omitting_force_integration", &[Variant::Rid(body)]),
            Variant::Bool(true)
        );
    }

    #[test]
    fn collision_exceptions_skip_contacts() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let floor = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(floor), Variant::Int(body_mode::STATIC)],
        );
        let floor_shape = rid_of(call("box_shape_create", &[]));
        call(
            "shape_set_data",
            &[
                Variant::Rid(floor_shape),
                shape_variant_box(Vector3::new(10.0, 1.0, 10.0)),
            ],
        );
        call(
            "body_add_shape",
            &[
                Variant::Rid(floor),
                Variant::Rid(floor_shape),
                Variant::Transform3D(Transform3D::IDENTITY),
            ],
        );
        call(
            "body_set_space",
            &[Variant::Rid(floor), Variant::Rid(space)],
        );

        let ball = rid_of(call("body_create", &[]));
        let ball_shape = rid_of(call("sphere_shape_create", &[]));
        call(
            "body_add_shape",
            &[
                Variant::Rid(ball),
                Variant::Rid(ball_shape),
                Variant::Transform3D(Transform3D::IDENTITY),
            ],
        );
        call("body_set_space", &[Variant::Rid(ball), Variant::Rid(space)]);
        call(
            "body_set_transform",
            &[
                Variant::Rid(ball),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 3.0, 0.0),
                )),
            ],
        );
        call(
            "body_add_collision_exception",
            &[Variant::Rid(ball), Variant::Rid(floor)],
        );

        for _ in 0..120 {
            step(1.0 / 60.0);
        }
        let Variant::Transform3D(transform) = call(
            "body_get_state",
            &[Variant::Rid(ball), Variant::Int(body_state::TRANSFORM)],
        ) else {
            panic!("expected a transform");
        };
        assert!(
            transform.origin.y < 0.0,
            "the exception must let the ball fall through, got {:?}",
            transform.origin
        );
    }

    #[test]
    fn joints_are_made_and_reported() {
        let _guard = lock();
        let anchor = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(anchor), Variant::Int(body_mode::STATIC)],
        );
        let bob = rid_of(call("body_create", &[]));
        let joint = rid_of(call("joint_create", &[]));
        call(
            "joint_make_pin",
            &[
                Variant::Rid(joint),
                Variant::Rid(anchor),
                Variant::Vector3(Vector3::ZERO),
                Variant::Rid(bob),
                Variant::Vector3(Vector3::ZERO),
            ],
        );
        assert_eq!(
            call("joint_get_type", &[Variant::Rid(joint)]),
            Variant::Int(joints::joint_type::PIN)
        );
        assert_eq!(
            call("joint_get_body_a", &[Variant::Rid(joint)]),
            Variant::Rid(anchor)
        );
        assert_eq!(
            call("joint_get_body_b", &[Variant::Rid(joint)]),
            Variant::Rid(bob)
        );
        call(
            "joint_set_solver_priority",
            &[Variant::Rid(joint), Variant::Int(3)],
        );
        assert_eq!(
            call("joint_get_solver_priority", &[Variant::Rid(joint)]),
            Variant::Int(3)
        );
        call(
            "joint_disable_collisions_between_bodies",
            &[Variant::Rid(joint), Variant::Bool(true)],
        );
        assert_eq!(
            call(
                "joint_is_disabled_collisions_between_bodies",
                &[Variant::Rid(joint)]
            ),
            Variant::Bool(true)
        );
        call(
            "pin_joint_set_local_a",
            &[
                Variant::Rid(joint),
                Variant::Vector3(Vector3::new(0.0, 1.0, 0.0)),
            ],
        );
        assert_eq!(
            call("pin_joint_get_local_a", &[Variant::Rid(joint)]),
            Variant::Vector3(Vector3::new(0.0, 1.0, 0.0))
        );
        call("free_rid", &[Variant::Rid(joint)]);
        assert_eq!(
            call("joint_get_type", &[Variant::Rid(joint)]),
            Variant::Int(joints::joint_type::PIN)
        );
    }

    #[test]
    fn pin_joint_holds_a_hanging_body() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let anchor = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(anchor), Variant::Int(body_mode::STATIC)],
        );
        call(
            "body_set_space",
            &[Variant::Rid(anchor), Variant::Rid(space)],
        );
        let bob = rid_of(call("body_create", &[]));
        call(
            "body_set_mode",
            &[Variant::Rid(bob), Variant::Int(body_mode::RIGID)],
        );
        call("body_set_space", &[Variant::Rid(bob), Variant::Rid(space)]);
        call(
            "body_set_transform",
            &[
                Variant::Rid(bob),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, -1.0, 0.0),
                )),
            ],
        );
        let joint = rid_of(call("joint_create", &[]));
        call(
            "joint_make_pin",
            &[
                Variant::Rid(joint),
                Variant::Rid(anchor),
                Variant::Vector3(Vector3::new(0.0, -1.0, 0.0)),
                Variant::Rid(bob),
                Variant::Vector3(Vector3::ZERO),
            ],
        );
        for _ in 0..120 {
            call("step", &[Variant::Float(1.0 / 60.0)]);
        }
        let Variant::Transform3D(transform) = call(
            "body_get_state",
            &[Variant::Rid(bob), Variant::Int(body_state::TRANSFORM)],
        ) else {
            panic!("expected a transform");
        };
        assert!(
            (transform.origin.length() - 1.0).abs() < 0.2,
            "pin joint let the bob reach {:?}",
            transform.origin
        );
    }

    fn shape_variant_box(size: Vector3) -> Variant {
        let dict = Dictionary::new();
        dict.insert(
            Variant::String(bodot_core::string::GString::from_utf8("type")),
            Variant::String(bodot_core::string::GString::from_utf8("Box")),
        );
        dict.insert(
            Variant::String(bodot_core::string::GString::from_utf8("size")),
            Variant::Vector3(size),
        );
        Variant::Dictionary(dict)
    }

    #[test]
    fn soft_body_falls_pins_and_impulses() {
        let _guard = lock();
        let space = rid_of(call("space_create", &[]));
        let soft = rid_of(call("soft_body_create", &[]));
        let mut vertices = bodot_core::variant::PackedVector3Array::new();
        for (x, z) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            vertices.push_back(Vector3::new(x, 0.0, z));
        }
        let mut indices = bodot_core::variant::PackedInt32Array::new();
        for index in [0, 1, 2, 0, 2, 3] {
            indices.push_back(index);
        }
        let mesh = Dictionary::new();
        mesh.insert(
            Variant::String(bodot_core::string::GString::from_utf8("vertices")),
            Variant::PackedVector3Array(vertices),
        );
        mesh.insert(
            Variant::String(bodot_core::string::GString::from_utf8("indices")),
            Variant::PackedInt32Array(indices),
        );
        call(
            "soft_body_set_mesh",
            &[Variant::Rid(soft), Variant::Dictionary(mesh)],
        );
        call(
            "soft_body_set_space",
            &[Variant::Rid(soft), Variant::Rid(space)],
        );
        call(
            "soft_body_set_transform",
            &[
                Variant::Rid(soft),
                Variant::Transform3D(Transform3D::new(
                    Basis::IDENTITY,
                    Vector3::new(0.0, 5.0, 0.0),
                )),
            ],
        );
        call(
            "soft_body_pin_point",
            &[Variant::Rid(soft), Variant::Int(0), Variant::Bool(true)],
        );
        assert_eq!(
            call(
                "soft_body_is_point_pinned",
                &[Variant::Rid(soft), Variant::Int(0)]
            ),
            Variant::Bool(true)
        );

        for _ in 0..30 {
            step(1.0 / 60.0);
        }
        let Variant::Vector3(pinned) = call(
            "soft_body_get_point_global_position",
            &[Variant::Rid(soft), Variant::Int(0)],
        ) else {
            panic!("expected a position");
        };
        let Variant::Vector3(free) = call(
            "soft_body_get_point_global_position",
            &[Variant::Rid(soft), Variant::Int(2)],
        ) else {
            panic!("expected a position");
        };
        assert!(
            (pinned.y - 5.0).abs() < 1e-3,
            "a pinned point must not fall, got {pinned:?}"
        );
        assert!(free.y < 4.9, "an unpinned point must fall, got {free:?}");
        let Variant::Aabb(bounds) = call("soft_body_get_bounds", &[Variant::Rid(soft)]) else {
            panic!("expected bounds");
        };
        assert!(bounds.size.y > 0.0);

        call(
            "soft_body_apply_point_impulse",
            &[
                Variant::Rid(soft),
                Variant::Int(2),
                Variant::Vector3(Vector3::new(0.0, 100.0, 0.0)),
            ],
        );
        step(1.0 / 60.0);
        let Variant::Vector3(after) = call(
            "soft_body_get_point_global_position",
            &[Variant::Rid(soft), Variant::Int(2)],
        ) else {
            panic!("expected a position");
        };
        assert!(
            after.y > free.y,
            "the impulse must lift the point, got {after:?}"
        );

        call("soft_body_remove_all_pinned_points", &[Variant::Rid(soft)]);
        assert_eq!(
            call(
                "soft_body_is_point_pinned",
                &[Variant::Rid(soft), Variant::Int(0)]
            ),
            Variant::Bool(false)
        );
        call("free_rid", &[Variant::Rid(soft)]);
        assert!(soft_body_snapshot(soft).is_none());
    }

    #[test]
    fn soft_body_scalar_parameters_round_trip() {
        let _guard = lock();
        let soft = rid_of(call("soft_body_create", &[]));
        call(
            "soft_body_set_total_mass",
            &[Variant::Rid(soft), Variant::Float(3.0)],
        );
        let Variant::Float(mass) = call("soft_body_get_total_mass", &[Variant::Rid(soft)]) else {
            panic!("expected a mass");
        };
        assert!((mass - 3.0).abs() < 1e-6);
        call(
            "soft_body_set_simulation_precision",
            &[Variant::Rid(soft), Variant::Int(8)],
        );
        assert_eq!(
            call("soft_body_get_simulation_precision", &[Variant::Rid(soft)]),
            Variant::Int(8)
        );
        call(
            "soft_body_set_collision_layer",
            &[Variant::Rid(soft), Variant::Int(4)],
        );
        assert_eq!(
            call("soft_body_get_collision_layer", &[Variant::Rid(soft)]),
            Variant::Int(4)
        );
        call(
            "soft_body_set_state",
            &[
                Variant::Rid(soft),
                Variant::Int(soft_body::soft_body_state::INACTIVE),
            ],
        );
        assert_eq!(
            call("soft_body_get_state", &[Variant::Rid(soft)]),
            Variant::Int(soft_body::soft_body_state::INACTIVE)
        );
    }
}
