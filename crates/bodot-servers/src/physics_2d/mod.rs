//! `PhysicsServer2D`: spaces, rigid/kinematic/static bodies, areas, convex and
//! concave shapes, joints, the contact solver, queries and area monitoring.
//!
//! Upstream references: `servers/physics_2d/physics_server_2d_enums.h` and
//! `modules/godot_physics_2d/godot_body_pair_2d.cpp`. The solver uses sequential
//! impulses with Baumgarte bias and Coulomb friction. CCD, pin/groove/damped
//! springs, sleeping and one-sided concave segments are implemented; exact
//! deviations are recorded in `PARITY_LOG.md`.

pub mod collide;
pub mod joints;
pub mod methods;
pub mod motion;
pub mod params;
pub mod shape;
pub mod space;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use bodot_core::math::{Transform2D, Vector2};
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, GetterFn, Object,
    PropertyDef, PropertyInfo, SetterFn,
};
use bodot_core::rid::{Rid, RidAllocator};
use bodot_core::string::GString;
use bodot_core::variant::{Callable, Dictionary, Variant, VariantType};

use methods::*;
use params::*;
use shape::{shape_type, ShapeData};

/// Godot's `real_t` in a single-precision build.
#[allow(non_camel_case_types)]
pub type real = f32;

/// `PhysicsServer2D::BodyMode`.
pub mod body_mode {
    pub const STATIC: i64 = 0;
    pub const KINEMATIC: i64 = 1;
    pub const RIGID: i64 = 2;
}

/// `PhysicsServer2D::BodyParameter`.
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

/// `PhysicsServer2D::BodyState`.
pub mod body_state {
    pub const TRANSFORM: i64 = 0;
    pub const LINEAR_VELOCITY: i64 = 1;
    pub const ANGULAR_VELOCITY: i64 = 2;
    pub const SLEEPING: i64 = 3;
    pub const CAN_SLEEP: i64 = 4;
}

/// `PhysicsServer2D::SpaceParameter`.
pub mod space_param {
    pub const CONTACT_RECYCLE_RADIUS: usize = 0;
    pub const CONTACT_MAX_SEPARATION: usize = 1;
    pub const CONTACT_MAX_ALLOWED_PENETRATION: usize = 2;
    pub const CONTACT_DEFAULT_BIAS: usize = 3;
    pub const BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD: usize = 4;
    pub const BODY_ANGULAR_VELOCITY_SLEEP_THRESHOLD: usize = 5;
    pub const BODY_TIME_TO_SLEEP: usize = 6;
    pub const CONSTRAINT_DEFAULT_BIAS: usize = 7;
    pub const SOLVER_ITERATIONS: usize = 8;
    pub const COUNT: usize = 9;
}

/// `PhysicsServer2D::AreaParameter`.
pub mod area_param {
    pub const GRAVITY_OVERRIDE_MODE: usize = 0;
    pub const GRAVITY: usize = 1;
    pub const GRAVITY_VECTOR: usize = 2;
    pub const GRAVITY_IS_POINT: usize = 3;
    pub const GRAVITY_POINT_UNIT_DISTANCE: usize = 4;
    pub const LINEAR_DAMP_OVERRIDE_MODE: usize = 5;
    pub const LINEAR_DAMP: usize = 6;
    pub const ANGULAR_DAMP_OVERRIDE_MODE: usize = 7;
    pub const ANGULAR_DAMP: usize = 8;
    pub const PRIORITY: usize = 9;
    pub const COUNT: usize = 10;
}

/// `PhysicsServer2D::AreaSpaceOverrideMode`.
pub mod area_space_override {
    pub const DISABLED: i64 = 0;
    pub const COMBINE: i64 = 1;
    pub const COMBINE_REPLACE: i64 = 2;
    pub const REPLACE: i64 = 3;
    pub const REPLACE_COMBINE: i64 = 4;
}

/// `PhysicsServer2D::AreaBodyStatus`.
pub mod area_body_status {
    pub const ADDED: i64 = 0;
    pub const REMOVED: i64 = 1;
}

/// `PhysicsServer2D::BodyDampMode`.
pub mod body_damp_mode {
    pub const COMBINE: i64 = 0;
    pub const REPLACE: i64 = 1;
}

/// `PhysicsServer2D::CCDMode`.
pub mod ccd_mode {
    pub const DISABLED: i64 = 0;
    pub const CAST_RAY: i64 = 1;
    pub const CAST_SHAPE: i64 = 2;
}

#[derive(Clone, Debug)]
pub struct ShapeInstance {
    pub shape: Rid,
    pub transform: Transform2D,
    pub disabled: bool,
    /// `body_set_shape_as_one_way_collision`: contacts are only generated on
    /// the shape's local up side.
    pub one_way: bool,
    pub one_way_margin: real,
}

impl Default for ShapeInstance {
    fn default() -> Self {
        Self {
            shape: Rid::none(),
            transform: Transform2D::IDENTITY,
            disabled: false,
            one_way: false,
            one_way_margin: 1.0,
        }
    }
}

/// One recorded contact, in world space. The direct body state converts the
/// positions and normals to the body's local frame when they are read.
#[derive(Clone, Debug, Default)]
pub struct BodyContact {
    pub collider_id: u64,
    pub collider_rid: Rid,
    pub position: Vector2,
    pub collider_position: Vector2,
    pub normal: Vector2,
    pub impulse: Vector2,
    pub local_shape: i64,
    pub collider_shape: i64,
    pub collider_velocity: Vector2,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub mode: i64,
    pub transform: Transform2D,
    pub linear_velocity: Vector2,
    pub angular_velocity: real,
    pub params: [real; body_param::COUNT],
    /// `BODY_PARAM_CENTER_OF_MASS`, in the body's local frame.
    pub center_of_mass: Vector2,
    pub shapes: Vec<ShapeInstance>,
    pub space: Option<Rid>,
    pub layer: u32,
    pub mask: u32,
    pub priority: real,
    pub object_id: u64,
    pub canvas_instance_id: u64,
    pub max_contacts: i64,
    pub constant_force: Vector2,
    pub constant_torque: real,
    pub applied_force: Vector2,
    pub applied_torque: real,
    pub exceptions: Vec<u64>,
    pub omit_force_integration: bool,
    pub ccd: i64,
    /// `RigidBody2D.lock_rotation`: the solver ignores the body's inertia.
    pub lock_rotation: bool,
    pub sleeping: bool,
    pub can_sleep: bool,
    pub sleep_timer: real,
    pub contacts: Vec<BodyContact>,
    pub force_integration_callback: Option<Callable>,
    pub state_sync_callback: Option<Callable>,
}

impl Default for Body {
    fn default() -> Self {
        let mut params = [0.0; body_param::COUNT];
        params[body_param::FRICTION] = 1.0;
        params[body_param::MASS] = 1.0;
        params[body_param::GRAVITY_SCALE] = 1.0;
        Self {
            mode: body_mode::STATIC,
            transform: Transform2D::IDENTITY,
            linear_velocity: Vector2::ZERO,
            angular_velocity: 0.0,
            params,
            center_of_mass: Vector2::ZERO,
            shapes: Vec::new(),
            space: None,
            layer: 1,
            mask: 1,
            priority: 1.0,
            object_id: 0,
            canvas_instance_id: 0,
            max_contacts: 0,
            constant_force: Vector2::ZERO,
            constant_torque: 0.0,
            applied_force: Vector2::ZERO,
            applied_torque: 0.0,
            exceptions: Vec::new(),
            omit_force_integration: false,
            ccd: ccd_mode::DISABLED,
            lock_rotation: false,
            sleeping: false,
            can_sleep: true,
            sleep_timer: 0.0,
            contacts: Vec::new(),
            force_integration_callback: None,
            state_sync_callback: None,
        }
    }
}

impl Body {
    pub fn inverse_mass(&self) -> real {
        if self.mode != body_mode::RIGID || self.params[body_param::MASS] <= 0.0 {
            0.0
        } else {
            1.0 / self.params[body_param::MASS]
        }
    }

    /// `BODY_PARAM_INERTIA == 0` means "compute from the shapes".
    pub fn inertia(&self, shapes: &RidAllocator<ShapeData>) -> real {
        if self.params[body_param::INERTIA] > 0.0 {
            return self.params[body_param::INERTIA];
        }
        let mut total = 0.0;
        for instance in &self.shapes {
            if let Some(shape) = shapes.with(instance.shape, |data| data.clone()) {
                total += shape.inertia_per_mass() * self.params[body_param::MASS];
            }
        }
        total.max(0.0001)
    }

    pub fn inverse_inertia(&self, shapes: &RidAllocator<ShapeData>) -> real {
        if self.mode != body_mode::RIGID {
            return 0.0;
        }
        let inertia = self.inertia(shapes);
        if inertia <= 0.0 {
            0.0
        } else {
            1.0 / inertia
        }
    }

    pub fn is_dynamic(&self) -> bool {
        self.mode == body_mode::RIGID
    }

    pub fn wake_up(&mut self) {
        self.sleeping = false;
        self.sleep_timer = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct Area {
    pub transform: Transform2D,
    pub shapes: Vec<ShapeInstance>,
    pub gravity_vector_value: Vector2,
    pub params: [real; area_param::COUNT],
    pub layer: u32,
    pub mask: u32,
    pub monitorable: bool,
    pub object_id: u64,
    pub canvas_instance_id: u64,
    pub space: Option<Rid>,
    pub monitor_callback: Option<Callable>,
    pub area_monitor_callback: Option<Callable>,
    pub previous_bodies: Vec<(Rid, i64, i64)>,
    pub previous_areas: Vec<(Rid, i64, i64)>,
}

impl Default for Area {
    fn default() -> Self {
        let mut params = [0.0; area_param::COUNT];
        params[area_param::GRAVITY] = 980.0;
        params[area_param::GRAVITY_IS_POINT] = 0.0;
        params[area_param::GRAVITY_POINT_UNIT_DISTANCE] = 1.0;
        params[area_param::LINEAR_DAMP] = 0.1;
        params[area_param::ANGULAR_DAMP] = 1.0;
        Self {
            transform: Transform2D::IDENTITY,
            shapes: Vec::new(),
            gravity_vector_value: Vector2::new(0.0, 1.0),
            params,
            layer: 1,
            mask: 1,
            monitorable: false,
            object_id: 0,
            canvas_instance_id: 0,
            space: None,
            monitor_callback: None,
            area_monitor_callback: None,
            previous_bodies: Vec::new(),
            previous_areas: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Space {
    pub active: bool,
    pub params: [real; space_param::COUNT],
    pub gravity_vector: Vector2,
    pub gravity_magnitude: real,
    /// Upstream's default gravity area damping; explicit areas add to it.
    pub default_linear_damp: real,
    pub default_angular_damp: real,
    pub bodies: Vec<Rid>,
    pub areas: Vec<Rid>,
    pub steps: u64,
    pub last_contacts: usize,
}

impl Default for Space {
    fn default() -> Self {
        let mut params = [0.0; space_param::COUNT];
        params[space_param::CONTACT_RECYCLE_RADIUS] = 1.0;
        params[space_param::CONTACT_MAX_SEPARATION] = 1.5;
        params[space_param::CONTACT_MAX_ALLOWED_PENETRATION] = 0.3;
        params[space_param::CONTACT_DEFAULT_BIAS] = 0.8;
        params[space_param::BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD] = 2.0;
        params[space_param::BODY_ANGULAR_VELOCITY_SLEEP_THRESHOLD] =
            8.0 * std::f32::consts::PI / 180.0;
        params[space_param::BODY_TIME_TO_SLEEP] = 0.5;
        params[space_param::CONSTRAINT_DEFAULT_BIAS] = 0.2;
        params[space_param::SOLVER_ITERATIONS] = 16.0;
        Self {
            active: true,
            params,
            gravity_vector: Vector2::new(0.0, 1.0),
            gravity_magnitude: 980.0,
            default_linear_damp: 0.1,
            default_angular_damp: 1.0,
            bodies: Vec::new(),
            areas: Vec::new(),
            steps: 0,
            last_contacts: 0,
        }
    }
}

pub struct PhysicsServer2D {
    pub spaces: RidAllocator<Space>,
    pub bodies: RidAllocator<Body>,
    pub areas: RidAllocator<Area>,
    pub shapes: RidAllocator<ShapeData>,
    pub joints: RidAllocator<joints::Joint>,
    pub active: AtomicBool,
    pub step_lock: Mutex<()>,
}

impl Default for PhysicsServer2D {
    fn default() -> Self {
        Self {
            spaces: RidAllocator::new(),
            bodies: RidAllocator::new(),
            areas: RidAllocator::new(),
            shapes: RidAllocator::new(),
            joints: RidAllocator::new(),
            active: AtomicBool::new(true),
            step_lock: Mutex::new(()),
        }
    }
}

pub fn physics_server() -> &'static PhysicsServer2D {
    static SERVER: OnceLock<PhysicsServer2D> = OnceLock::new();
    SERVER.get_or_init(PhysicsServer2D::default)
}

/// Test helper: drop every resource so tests do not share state.
pub fn reset_physics_server() {
    let server = physics_server();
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
}

pub fn shape_data(rid: Rid) -> Option<ShapeData> {
    physics_server().shapes.with(rid, |data| data.clone())
}

pub fn body_snapshot(rid: Rid) -> Option<Body> {
    physics_server().bodies.with(rid, |body| body.clone())
}

pub fn set_body(rid: Rid, body: Body) {
    physics_server().bodies.with_mut(rid, |slot| *slot = body);
}

pub fn area_snapshot(rid: Rid) -> Option<Area> {
    physics_server().areas.with(rid, |area| area.clone())
}

pub fn space_snapshot(rid: Rid) -> Option<Space> {
    physics_server().spaces.with(rid, |space| space.clone())
}

fn rid_arg(args: &[Variant], index: usize) -> Rid {
    match args.get(index) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    }
}

fn real_arg(args: &[Variant], index: usize) -> real {
    args.get(index).map(|v| v.as_float() as real).unwrap_or(0.0)
}

fn int_arg(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|v| v.as_int()).unwrap_or(0)
}

fn bool_arg(args: &[Variant], index: usize) -> bool {
    args.get(index).map(|v| v.as_bool()).unwrap_or(false)
}

fn vec2_arg(args: &[Variant], index: usize) -> Vector2 {
    match args.get(index) {
        Some(Variant::Vector2(v)) => *v,
        _ => Vector2::ZERO,
    }
}

fn transform_arg(args: &[Variant], index: usize) -> Transform2D {
    match args.get(index) {
        Some(Variant::Transform2D(t)) => *t,
        _ => Transform2D::IDENTITY,
    }
}

fn ok() -> std::result::Result<Variant, String> {
    Ok(Variant::Nil)
}

fn param_index(index: usize) -> usize {
    index.min(body_param::COUNT - 1)
}

fn prop(
    name: &str,
    type_: VariantType,
    getter: GetterFn,
    setter: SetterFn,
    default: Variant,
) -> PropertyDef {
    PropertyDef {
        info: PropertyInfo::new(name, type_),
        getter: Some(getter),
        setter: Some(setter),
        default: Some(default),
    }
}

fn constants() -> Vec<(&'static str, i64)> {
    vec![
        ("BODY_MODE_STATIC", body_mode::STATIC),
        ("BODY_MODE_KINEMATIC", body_mode::KINEMATIC),
        ("BODY_MODE_RIGID", body_mode::RIGID),
        ("BODY_PARAM_BOUNCE", body_param::BOUNCE as i64),
        ("BODY_PARAM_FRICTION", body_param::FRICTION as i64),
        ("BODY_PARAM_MASS", body_param::MASS as i64),
        ("BODY_PARAM_INERTIA", body_param::INERTIA as i64),
        (
            "BODY_PARAM_CENTER_OF_MASS",
            body_param::CENTER_OF_MASS as i64,
        ),
        ("BODY_PARAM_GRAVITY_SCALE", body_param::GRAVITY_SCALE as i64),
        (
            "BODY_PARAM_LINEAR_DAMP_MODE",
            body_param::LINEAR_DAMP_MODE as i64,
        ),
        (
            "BODY_PARAM_ANGULAR_DAMP_MODE",
            body_param::ANGULAR_DAMP_MODE as i64,
        ),
        ("BODY_PARAM_LINEAR_DAMP", body_param::LINEAR_DAMP as i64),
        ("BODY_PARAM_ANGULAR_DAMP", body_param::ANGULAR_DAMP as i64),
        ("BODY_STATE_TRANSFORM", body_state::TRANSFORM),
        ("BODY_STATE_LINEAR_VELOCITY", body_state::LINEAR_VELOCITY),
        ("BODY_STATE_ANGULAR_VELOCITY", body_state::ANGULAR_VELOCITY),
        ("BODY_STATE_SLEEPING", body_state::SLEEPING),
        ("BODY_STATE_CAN_SLEEP", body_state::CAN_SLEEP),
        (
            "SPACE_PARAM_CONTACT_RECYCLE_RADIUS",
            space_param::CONTACT_RECYCLE_RADIUS as i64,
        ),
        (
            "SPACE_PARAM_CONTACT_MAX_SEPARATION",
            space_param::CONTACT_MAX_SEPARATION as i64,
        ),
        (
            "SPACE_PARAM_CONTACT_MAX_ALLOWED_PENETRATION",
            space_param::CONTACT_MAX_ALLOWED_PENETRATION as i64,
        ),
        (
            "SPACE_PARAM_BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD",
            space_param::BODY_LINEAR_VELOCITY_SLEEP_THRESHOLD as i64,
        ),
        (
            "SPACE_PARAM_BODY_ANGULAR_VELOCITY_SLEEP_THRESHOLD",
            space_param::BODY_ANGULAR_VELOCITY_SLEEP_THRESHOLD as i64,
        ),
        (
            "SPACE_PARAM_BODY_TIME_TO_SLEEP",
            space_param::BODY_TIME_TO_SLEEP as i64,
        ),
        (
            "SPACE_PARAM_CONTACT_DEFAULT_BIAS",
            space_param::CONTACT_DEFAULT_BIAS as i64,
        ),
        (
            "SPACE_PARAM_CONSTRAINT_DEFAULT_BIAS",
            space_param::CONSTRAINT_DEFAULT_BIAS as i64,
        ),
        (
            "SPACE_PARAM_SOLVER_ITERATIONS",
            space_param::SOLVER_ITERATIONS as i64,
        ),
        (
            "AREA_PARAM_GRAVITY_OVERRIDE_MODE",
            area_param::GRAVITY_OVERRIDE_MODE as i64,
        ),
        ("AREA_PARAM_GRAVITY", area_param::GRAVITY as i64),
        (
            "AREA_PARAM_GRAVITY_VECTOR",
            area_param::GRAVITY_VECTOR as i64,
        ),
        (
            "AREA_PARAM_GRAVITY_IS_POINT",
            area_param::GRAVITY_IS_POINT as i64,
        ),
        (
            "AREA_PARAM_GRAVITY_POINT_UNIT_DISTANCE",
            area_param::GRAVITY_POINT_UNIT_DISTANCE as i64,
        ),
        (
            "AREA_PARAM_LINEAR_DAMP_OVERRIDE_MODE",
            area_param::LINEAR_DAMP_OVERRIDE_MODE as i64,
        ),
        ("AREA_PARAM_LINEAR_DAMP", area_param::LINEAR_DAMP as i64),
        (
            "AREA_PARAM_ANGULAR_DAMP_OVERRIDE_MODE",
            area_param::ANGULAR_DAMP_OVERRIDE_MODE as i64,
        ),
        ("AREA_PARAM_ANGULAR_DAMP", area_param::ANGULAR_DAMP as i64),
        ("AREA_PARAM_PRIORITY", area_param::PRIORITY as i64),
        ("AREA_BODY_ADDED", area_body_status::ADDED),
        ("AREA_BODY_REMOVED", area_body_status::REMOVED),
        (
            "AREA_SPACE_OVERRIDE_DISABLED",
            area_space_override::DISABLED,
        ),
        ("AREA_SPACE_OVERRIDE_COMBINE", area_space_override::COMBINE),
        (
            "AREA_SPACE_OVERRIDE_COMBINE_REPLACE",
            area_space_override::COMBINE_REPLACE,
        ),
        ("AREA_SPACE_OVERRIDE_REPLACE", area_space_override::REPLACE),
        (
            "AREA_SPACE_OVERRIDE_REPLACE_COMBINE",
            area_space_override::REPLACE_COMBINE,
        ),
        ("SHAPE_WORLD_BOUNDARY", shape_type::WORLD_BOUNDARY),
        ("SHAPE_SEPARATION_RAY", shape_type::SEPARATION_RAY),
        ("SHAPE_SEGMENT", shape_type::SEGMENT),
        ("SHAPE_CIRCLE", shape_type::CIRCLE),
        ("SHAPE_RECTANGLE", shape_type::RECTANGLE),
        ("SHAPE_CAPSULE", shape_type::CAPSULE),
        ("SHAPE_CONVEX_POLYGON", shape_type::CONVEX_POLYGON),
        ("SHAPE_CONCAVE_POLYGON", shape_type::CONCAVE_POLYGON),
        ("SHAPE_CUSTOM", shape_type::CUSTOM),
        ("JOINT_TYPE_PIN", joints::joint_type::PIN),
        ("JOINT_TYPE_GROOVE", joints::joint_type::GROOVE),
        (
            "JOINT_TYPE_DAMPED_SPRING",
            joints::joint_type::DAMPED_SPRING,
        ),
        ("JOINT_PARAM_BIAS", joints::joint_param::BIAS as i64),
        ("JOINT_PARAM_MAX_BIAS", joints::joint_param::MAX_BIAS as i64),
        (
            "JOINT_PARAM_MAX_FORCE",
            joints::joint_param::MAX_FORCE as i64,
        ),
        (
            "PIN_JOINT_SOFTNESS",
            joints::pin_joint_param::SOFTNESS as i64,
        ),
        (
            "PIN_JOINT_LIMIT_UPPER",
            joints::pin_joint_param::LIMIT_UPPER as i64,
        ),
        (
            "PIN_JOINT_LIMIT_LOWER",
            joints::pin_joint_param::LIMIT_LOWER as i64,
        ),
        (
            "PIN_JOINT_MOTOR_TARGET_VELOCITY",
            joints::pin_joint_param::MOTOR_TARGET_VELOCITY as i64,
        ),
        (
            "PIN_JOINT_FLAG_ANGULAR_LIMIT_ENABLED",
            joints::pin_joint_flag::ANGULAR_LIMIT_ENABLED as i64,
        ),
        (
            "DAMPED_SPRING_REST_LENGTH",
            joints::damped_spring_joint_param::REST_LENGTH as i64,
        ),
        (
            "DAMPED_SPRING_STIFFNESS",
            joints::damped_spring_joint_param::STIFFNESS as i64,
        ),
        (
            "DAMPED_SPRING_DAMPING",
            joints::damped_spring_joint_param::DAMPING as i64,
        ),
    ]
}

pub fn init_physics_2d_classes() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        bodot_core::object::init_object_classes();
        let mut builder =
            ClassInfo::new("PhysicsServer2D", Some("Object")).constructor(|| Box::new(()));
        for (name, value) in constants() {
            builder = builder.constant(name, value);
        }
        let builder = builder
            .method(method(
                "space_create",
                &[],
                VariantType::Rid,
                m_space_create,
            ))
            .method(method(
                "space_set_active",
                &[("active", VariantType::Bool)],
                VariantType::Nil,
                m_space_set_active,
            ))
            .method(method(
                "space_is_active",
                &[],
                VariantType::Bool,
                m_space_is_active,
            ))
            .method(method(
                "space_set_param",
                &[("param", VariantType::Int), ("value", VariantType::Float)],
                VariantType::Nil,
                m_space_set_param,
            ))
            .method(method(
                "space_get_param",
                &[("param", VariantType::Int)],
                VariantType::Float,
                m_space_get_param,
            ))
            .method(method(
                "space_get_direct_state",
                &[],
                VariantType::Object,
                space::m_space_get_direct_state,
            ))
            .method(method(
                "free_rid",
                &[("rid", VariantType::Rid)],
                VariantType::Nil,
                m_free_rid,
            ))
            .method(method(
                "set_active",
                &[("active", VariantType::Bool)],
                VariantType::Nil,
                m_set_active,
            ))
            .method(method(
                "get_process_info",
                &[("process_info", VariantType::Int)],
                VariantType::Int,
                m_get_process_info,
            ))
            .method(method(
                "world_boundary_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_world_boundary,
            ))
            .method(method(
                "separation_ray_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_separation_ray,
            ))
            .method(method(
                "segment_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_segment,
            ))
            .method(method(
                "circle_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_circle,
            ))
            .method(method(
                "rectangle_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_rectangle,
            ))
            .method(method(
                "capsule_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_capsule,
            ))
            .method(method(
                "convex_polygon_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_convex,
            ))
            .method(method(
                "concave_polygon_shape_create",
                &[],
                VariantType::Rid,
                m_shape_create_concave,
            ))
            .method(method(
                "shape_set_data",
                &[("shape", VariantType::Rid), ("data", VariantType::Nil)],
                VariantType::Nil,
                m_shape_set_data,
            ))
            .method(method(
                "shape_get_type",
                &[("shape", VariantType::Rid)],
                VariantType::Int,
                m_shape_get_type,
            ))
            .method(method(
                "shape_get_data",
                &[("shape", VariantType::Rid)],
                VariantType::Dictionary,
                m_shape_get_data,
            ))
            .method(method("body_create", &[], VariantType::Rid, m_body_create))
            .method(method(
                "body_set_space",
                &[("body", VariantType::Rid), ("space", VariantType::Rid)],
                VariantType::Nil,
                m_body_set_space,
            ))
            .method(method(
                "body_get_space",
                &[("body", VariantType::Rid)],
                VariantType::Rid,
                m_body_get_space,
            ))
            .method(method(
                "body_set_mode",
                &[("body", VariantType::Rid), ("mode", VariantType::Int)],
                VariantType::Nil,
                m_body_set_mode,
            ))
            .method(method(
                "body_get_mode",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_mode,
            ))
            .method(method(
                "body_set_param",
                &[
                    ("body", VariantType::Rid),
                    ("param", VariantType::Int),
                    ("value", VariantType::Float),
                ],
                VariantType::Nil,
                m_body_set_param,
            ))
            .method(method(
                "body_get_param",
                &[("body", VariantType::Rid), ("param", VariantType::Int)],
                VariantType::Float,
                m_body_get_param,
            ))
            .method(method(
                "body_set_state",
                &[
                    ("body", VariantType::Rid),
                    ("state", VariantType::Int),
                    ("value", VariantType::Nil),
                ],
                VariantType::Nil,
                m_body_set_state,
            ))
            .method(method(
                "body_get_state",
                &[("body", VariantType::Rid), ("state", VariantType::Int)],
                VariantType::Nil,
                m_body_get_state,
            ))
            .method(method(
                "body_set_shape",
                &[
                    ("body", VariantType::Rid),
                    ("shape_idx", VariantType::Int),
                    ("shape", VariantType::Rid),
                ],
                VariantType::Nil,
                m_body_set_shape,
            ))
            .method(method_with_defaults(
                "body_add_shape",
                &[
                    ("body", VariantType::Rid),
                    ("shape", VariantType::Rid),
                    ("transform", VariantType::Transform2D),
                    ("disabled", VariantType::Bool),
                ],
                &[
                    Variant::Transform2D(Transform2D::IDENTITY),
                    Variant::Bool(false),
                ],
                VariantType::Nil,
                m_body_add_shape,
            ))
            .method(method(
                "body_get_shape",
                &[("body", VariantType::Rid), ("shape_idx", VariantType::Int)],
                VariantType::Rid,
                m_body_get_shape,
            ))
            .method(method(
                "body_get_shape_count",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_shape_count,
            ))
            .method(method(
                "body_set_shape_transform",
                &[
                    ("body", VariantType::Rid),
                    ("shape_idx", VariantType::Int),
                    ("transform", VariantType::Transform2D),
                ],
                VariantType::Nil,
                m_body_set_shape_transform,
            ))
            .method(method(
                "body_get_shape_transform",
                &[("body", VariantType::Rid), ("shape_idx", VariantType::Int)],
                VariantType::Transform2D,
                m_body_get_shape_transform,
            ))
            .method(method(
                "body_set_shape_disabled",
                &[
                    ("body", VariantType::Rid),
                    ("shape_idx", VariantType::Int),
                    ("disabled", VariantType::Bool),
                ],
                VariantType::Nil,
                m_body_set_shape_disabled,
            ))
            .method(method(
                "body_clear_shapes",
                &[("body", VariantType::Rid)],
                VariantType::Nil,
                m_body_clear_shapes,
            ))
            .method(method(
                "body_remove_shape",
                &[("body", VariantType::Rid), ("shape_idx", VariantType::Int)],
                VariantType::Nil,
                m_body_remove_shape,
            ))
            .method(method(
                "body_set_collision_layer",
                &[("body", VariantType::Rid), ("layer", VariantType::Int)],
                VariantType::Nil,
                m_body_set_layer,
            ))
            .method(method(
                "body_get_collision_layer",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_layer,
            ))
            .method(method(
                "body_set_collision_mask",
                &[("body", VariantType::Rid), ("mask", VariantType::Int)],
                VariantType::Nil,
                m_body_set_mask,
            ))
            .method(method(
                "body_get_collision_mask",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_mask,
            ))
            .method(method(
                "body_set_collision_priority",
                &[("body", VariantType::Rid), ("priority", VariantType::Float)],
                VariantType::Nil,
                m_body_set_priority,
            ))
            .method(method(
                "body_get_collision_priority",
                &[("body", VariantType::Rid)],
                VariantType::Float,
                m_body_get_priority,
            ))
            .method(method(
                "body_attach_object_instance_id",
                &[("body", VariantType::Rid), ("id", VariantType::Int)],
                VariantType::Nil,
                m_body_attach_object,
            ))
            .method(method(
                "body_get_object_instance_id",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_object,
            ))
            .method(method(
                "body_attach_canvas_instance_id",
                &[("body", VariantType::Rid), ("id", VariantType::Int)],
                VariantType::Nil,
                m_body_attach_canvas,
            ))
            .method(method(
                "body_get_canvas_instance_id",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_canvas,
            ))
            .method(method(
                "body_set_max_contacts_reported",
                &[("body", VariantType::Rid), ("amount", VariantType::Int)],
                VariantType::Nil,
                m_body_set_max_contacts,
            ))
            .method(method(
                "body_get_max_contacts_reported",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_max_contacts,
            ))
            .method(method(
                "body_apply_central_impulse",
                &[
                    ("body", VariantType::Rid),
                    ("impulse", VariantType::Vector2),
                ],
                VariantType::Nil,
                m_body_apply_central_impulse,
            ))
            .method(method(
                "body_apply_impulse",
                &[
                    ("body", VariantType::Rid),
                    ("impulse", VariantType::Vector2),
                    ("position", VariantType::Vector2),
                ],
                VariantType::Nil,
                m_body_apply_impulse,
            ))
            .method(method(
                "body_apply_central_force",
                &[("body", VariantType::Rid), ("force", VariantType::Vector2)],
                VariantType::Nil,
                m_body_apply_central_force,
            ))
            .method(method(
                "body_apply_force",
                &[
                    ("body", VariantType::Rid),
                    ("force", VariantType::Vector2),
                    ("position", VariantType::Vector2),
                ],
                VariantType::Nil,
                m_body_apply_force,
            ))
            .method(method(
                "body_apply_torque",
                &[("body", VariantType::Rid), ("torque", VariantType::Float)],
                VariantType::Nil,
                m_body_apply_torque,
            ))
            .method(method(
                "body_apply_torque_impulse",
                &[("body", VariantType::Rid), ("impulse", VariantType::Float)],
                VariantType::Nil,
                m_body_apply_torque_impulse,
            ))
            .method(method(
                "body_add_constant_force",
                &[("body", VariantType::Rid), ("force", VariantType::Vector2)],
                VariantType::Nil,
                m_body_add_constant_force,
            ))
            .method(method(
                "body_add_constant_central_force",
                &[("body", VariantType::Rid), ("force", VariantType::Vector2)],
                VariantType::Nil,
                m_body_add_constant_force,
            ))
            .method(method(
                "body_add_constant_torque",
                &[("body", VariantType::Rid), ("torque", VariantType::Float)],
                VariantType::Nil,
                m_body_add_constant_torque,
            ))
            .method(method(
                "body_set_constant_force",
                &[("body", VariantType::Rid), ("force", VariantType::Vector2)],
                VariantType::Nil,
                m_body_set_constant_force,
            ))
            .method(method(
                "body_get_constant_force",
                &[("body", VariantType::Rid)],
                VariantType::Vector2,
                m_body_get_constant_force,
            ))
            .method(method(
                "body_set_constant_torque",
                &[("body", VariantType::Rid), ("torque", VariantType::Float)],
                VariantType::Nil,
                m_body_set_constant_torque,
            ))
            .method(method(
                "body_get_constant_torque",
                &[("body", VariantType::Rid)],
                VariantType::Float,
                m_body_get_constant_torque,
            ))
            .method(method(
                "body_set_axis_velocity",
                &[
                    ("body", VariantType::Rid),
                    ("axis_velocity", VariantType::Vector2),
                ],
                VariantType::Nil,
                m_body_set_axis_velocity,
            ))
            .method(method(
                "body_add_collision_exception",
                &[
                    ("body", VariantType::Rid),
                    ("excepted_body", VariantType::Rid),
                ],
                VariantType::Nil,
                m_body_add_exception,
            ))
            .method(method(
                "body_remove_collision_exception",
                &[
                    ("body", VariantType::Rid),
                    ("excepted_body", VariantType::Rid),
                ],
                VariantType::Nil,
                m_body_remove_exception,
            ))
            .method(method(
                "body_set_omit_force_integration",
                &[("body", VariantType::Rid), ("enable", VariantType::Bool)],
                VariantType::Nil,
                m_body_set_omit,
            ))
            .method(method(
                "body_is_omitting_force_integration",
                &[("body", VariantType::Rid)],
                VariantType::Bool,
                m_body_get_omit,
            ))
            .method(method(
                "body_set_continuous_collision_detection_mode",
                &[("body", VariantType::Rid), ("mode", VariantType::Int)],
                VariantType::Nil,
                m_body_set_ccd,
            ))
            .method(method(
                "body_get_continuous_collision_detection_mode",
                &[("body", VariantType::Rid)],
                VariantType::Int,
                m_body_get_ccd,
            ))
            .method(method(
                "body_reset_mass_properties",
                &[("body", VariantType::Rid)],
                VariantType::Nil,
                m_body_reset_mass,
            ))
            .method(method(
                "body_get_direct_state",
                &[("body", VariantType::Rid)],
                VariantType::Object,
                space::m_body_get_direct_state,
            ))
            .method(method("area_create", &[], VariantType::Rid, m_area_create))
            .method(method(
                "area_set_space",
                &[("area", VariantType::Rid), ("space", VariantType::Rid)],
                VariantType::Nil,
                m_area_set_space,
            ))
            .method(method(
                "area_get_space",
                &[("area", VariantType::Rid)],
                VariantType::Rid,
                m_area_get_space,
            ))
            .method(method(
                "area_set_transform",
                &[
                    ("area", VariantType::Rid),
                    ("transform", VariantType::Transform2D),
                ],
                VariantType::Nil,
                m_area_set_transform,
            ))
            .method(method(
                "area_get_transform",
                &[("area", VariantType::Rid)],
                VariantType::Transform2D,
                m_area_get_transform,
            ))
            .method(method_with_defaults(
                "area_add_shape",
                &[
                    ("area", VariantType::Rid),
                    ("shape", VariantType::Rid),
                    ("transform", VariantType::Transform2D),
                    ("disabled", VariantType::Bool),
                ],
                &[
                    Variant::Transform2D(Transform2D::IDENTITY),
                    Variant::Bool(false),
                ],
                VariantType::Nil,
                m_area_add_shape,
            ))
            .method(method(
                "area_set_shape",
                &[
                    ("area", VariantType::Rid),
                    ("shape_idx", VariantType::Int),
                    ("shape", VariantType::Rid),
                ],
                VariantType::Nil,
                m_area_set_shape,
            ))
            .method(method(
                "area_get_shape",
                &[("area", VariantType::Rid), ("shape_idx", VariantType::Int)],
                VariantType::Rid,
                m_area_get_shape,
            ))
            .method(method(
                "area_get_shape_count",
                &[("area", VariantType::Rid)],
                VariantType::Int,
                m_area_get_shape_count,
            ))
            .method(method(
                "area_set_shape_transform",
                &[
                    ("area", VariantType::Rid),
                    ("shape_idx", VariantType::Int),
                    ("transform", VariantType::Transform2D),
                ],
                VariantType::Nil,
                m_area_set_shape_transform,
            ))
            .method(method(
                "area_get_shape_transform",
                &[("area", VariantType::Rid), ("shape_idx", VariantType::Int)],
                VariantType::Transform2D,
                m_area_get_shape_transform,
            ))
            .method(method(
                "area_set_shape_disabled",
                &[
                    ("area", VariantType::Rid),
                    ("shape_idx", VariantType::Int),
                    ("disabled", VariantType::Bool),
                ],
                VariantType::Nil,
                m_area_set_shape_disabled,
            ))
            .method(method(
                "area_remove_shape",
                &[("area", VariantType::Rid), ("shape_idx", VariantType::Int)],
                VariantType::Nil,
                m_area_remove_shape,
            ))
            .method(method(
                "area_clear_shapes",
                &[("area", VariantType::Rid)],
                VariantType::Nil,
                m_area_clear_shapes,
            ))
            .method(method(
                "area_set_param",
                &[
                    ("area", VariantType::Rid),
                    ("param", VariantType::Int),
                    ("value", VariantType::Nil),
                ],
                VariantType::Nil,
                m_area_set_param,
            ))
            .method(method(
                "area_get_param",
                &[("area", VariantType::Rid), ("param", VariantType::Int)],
                VariantType::Nil,
                m_area_get_param,
            ))
            .method(method(
                "area_set_collision_layer",
                &[("area", VariantType::Rid), ("layer", VariantType::Int)],
                VariantType::Nil,
                m_area_set_layer,
            ))
            .method(method(
                "area_get_collision_layer",
                &[("area", VariantType::Rid)],
                VariantType::Int,
                m_area_get_layer,
            ))
            .method(method(
                "area_set_collision_mask",
                &[("area", VariantType::Rid), ("mask", VariantType::Int)],
                VariantType::Nil,
                m_area_set_mask,
            ))
            .method(method(
                "area_get_collision_mask",
                &[("area", VariantType::Rid)],
                VariantType::Int,
                m_area_get_mask,
            ))
            .method(method(
                "area_set_monitorable",
                &[
                    ("area", VariantType::Rid),
                    ("monitorable", VariantType::Bool),
                ],
                VariantType::Nil,
                m_area_set_monitorable,
            ))
            .method(method(
                "area_attach_object_instance_id",
                &[("area", VariantType::Rid), ("id", VariantType::Int)],
                VariantType::Nil,
                m_area_attach_object,
            ))
            .method(method(
                "area_get_object_instance_id",
                &[("area", VariantType::Rid)],
                VariantType::Int,
                m_area_get_object,
            ))
            .method(method(
                "area_attach_canvas_instance_id",
                &[("area", VariantType::Rid), ("id", VariantType::Int)],
                VariantType::Nil,
                m_area_attach_canvas,
            ))
            .method(method(
                "area_get_canvas_instance_id",
                &[("area", VariantType::Rid)],
                VariantType::Int,
                m_area_get_canvas,
            ))
            .method(method(
                "area_set_monitor_callback",
                &[
                    ("area", VariantType::Rid),
                    ("callback", VariantType::Callable),
                ],
                VariantType::Nil,
                m_area_set_monitor_callback,
            ))
            .method(method(
                "area_set_area_monitor_callback",
                &[
                    ("area", VariantType::Rid),
                    ("callback", VariantType::Callable),
                ],
                VariantType::Nil,
                m_area_set_area_monitor_callback,
            ))
            .method(method(
                "body_test_motion",
                &[
                    ("body", VariantType::Rid),
                    ("parameters", VariantType::Object),
                    ("result", VariantType::Object),
                ],
                VariantType::Bool,
                motion::m_body_test_motion,
            ))
            .method(method(
                "body_set_shape_as_one_way_collision",
                &[
                    ("body", VariantType::Rid),
                    ("shape_idx", VariantType::Int),
                    ("enable", VariantType::Bool),
                    ("margin", VariantType::Float),
                ],
                VariantType::Nil,
                m_body_set_one_way,
            ))
            .method(method(
                "body_set_force_integration_callback",
                &[
                    ("body", VariantType::Rid),
                    ("callable", VariantType::Callable),
                    ("userdata", VariantType::Nil),
                ],
                VariantType::Nil,
                m_body_set_force_integration_callback,
            ))
            .method(method(
                "body_set_state_sync_callback",
                &[
                    ("body", VariantType::Rid),
                    ("callable", VariantType::Callable),
                ],
                VariantType::Nil,
                m_body_set_state_sync_callback,
            ))
            .method(method(
                "joint_create",
                &[],
                VariantType::Rid,
                m_joint_create,
            ))
            .method(method(
                "joint_clear",
                &[("joint", VariantType::Rid)],
                VariantType::Nil,
                m_joint_clear,
            ))
            .method(method(
                "joint_set_param",
                &[
                    ("joint", VariantType::Rid),
                    ("param", VariantType::Int),
                    ("value", VariantType::Float),
                ],
                VariantType::Nil,
                m_joint_set_param,
            ))
            .method(method(
                "joint_get_param",
                &[("joint", VariantType::Rid), ("param", VariantType::Int)],
                VariantType::Float,
                m_joint_get_param,
            ))
            .method(method(
                "joint_get_type",
                &[("joint", VariantType::Rid)],
                VariantType::Int,
                m_joint_get_type,
            ))
            .method(method(
                "joint_disable_collisions_between_bodies",
                &[("joint", VariantType::Rid), ("disable", VariantType::Bool)],
                VariantType::Nil,
                m_joint_disable_collisions,
            ))
            .method(method(
                "joint_is_disabled_collisions_between_bodies",
                &[("joint", VariantType::Rid)],
                VariantType::Bool,
                m_joint_is_disabled_collisions,
            ))
            .method(method(
                "joint_make_pin",
                &[
                    ("joint", VariantType::Rid),
                    ("anchor", VariantType::Vector2),
                    ("body_a", VariantType::Rid),
                    ("body_b", VariantType::Rid),
                ],
                VariantType::Nil,
                m_joint_make_pin,
            ))
            .method(method(
                "joint_make_groove",
                &[
                    ("joint", VariantType::Rid),
                    ("groove1_a", VariantType::Vector2),
                    ("groove2_a", VariantType::Vector2),
                    ("anchor_b", VariantType::Vector2),
                    ("body_a", VariantType::Rid),
                    ("body_b", VariantType::Rid),
                ],
                VariantType::Nil,
                m_joint_make_groove,
            ))
            .method(method(
                "joint_make_damped_spring",
                &[
                    ("joint", VariantType::Rid),
                    ("anchor_a", VariantType::Vector2),
                    ("anchor_b", VariantType::Vector2),
                    ("body_a", VariantType::Rid),
                    ("body_b", VariantType::Rid),
                ],
                VariantType::Nil,
                m_joint_make_damped_spring,
            ))
            .method(method(
                "pin_joint_set_param",
                &[
                    ("joint", VariantType::Rid),
                    ("param", VariantType::Int),
                    ("value", VariantType::Float),
                ],
                VariantType::Nil,
                m_pin_joint_set_param,
            ))
            .method(method(
                "pin_joint_get_param",
                &[("joint", VariantType::Rid), ("param", VariantType::Int)],
                VariantType::Float,
                m_pin_joint_get_param,
            ))
            .method(method(
                "pin_joint_set_flag",
                &[
                    ("joint", VariantType::Rid),
                    ("flag", VariantType::Int),
                    ("enabled", VariantType::Bool),
                ],
                VariantType::Nil,
                m_pin_joint_set_flag,
            ))
            .method(method(
                "pin_joint_get_flag",
                &[("joint", VariantType::Rid), ("flag", VariantType::Int)],
                VariantType::Bool,
                m_pin_joint_get_flag,
            ))
            .method(method(
                "damped_spring_joint_set_param",
                &[
                    ("joint", VariantType::Rid),
                    ("param", VariantType::Int),
                    ("value", VariantType::Float),
                ],
                VariantType::Nil,
                m_spring_joint_set_param,
            ))
            .method(method(
                "damped_spring_joint_get_param",
                &[("joint", VariantType::Rid), ("param", VariantType::Int)],
                VariantType::Float,
                m_spring_joint_get_param,
            ));
        register_class(builder).unwrap();

        let shape_query = ClassInfo::new("PhysicsShapeQueryParameters2D", Some("RefCounted"))
            .constructor(|| Box::new(QueryParams::default()))
            .property(prop(
                "shape",
                VariantType::Rid,
                query_get_shape,
                query_set_shape,
                Variant::Rid(Rid::none()),
            ))
            .property(prop(
                "transform",
                VariantType::Transform2D,
                query_get_transform,
                query_set_transform,
                Variant::Transform2D(Transform2D::IDENTITY),
            ))
            .property(prop(
                "motion",
                VariantType::Vector2,
                query_get_motion,
                query_set_motion,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(prop(
                "margin",
                VariantType::Float,
                query_get_margin,
                query_set_margin,
                Variant::Float(0.0),
            ))
            .property(prop(
                "collision_mask",
                VariantType::Int,
                query_get_mask,
                query_set_mask,
                Variant::Int(u32::MAX as i64),
            ))
            .property(prop(
                "exclude",
                VariantType::Array,
                query_get_exclude,
                query_set_exclude,
                Variant::Array(bodot_core::variant::Array::new()),
            ))
            .property(prop(
                "collide_with_bodies",
                VariantType::Bool,
                query_get_bodies,
                query_set_bodies,
                Variant::Bool(true),
            ))
            .property(prop(
                "collide_with_areas",
                VariantType::Bool,
                query_get_areas,
                query_set_areas,
                Variant::Bool(false),
            ))
            .method(method(
                "get_shape_rid",
                &[],
                VariantType::Rid,
                query_get_shape_rid,
            ));
        register_class(shape_query).unwrap();

        let ray_query = ClassInfo::new("PhysicsRayQueryParameters2D", Some("RefCounted"))
            .constructor(|| Box::new(RayQuery::default()))
            .property(prop(
                "from",
                VariantType::Vector2,
                ray_get_from,
                ray_set_from,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(prop(
                "to",
                VariantType::Vector2,
                ray_get_to,
                ray_set_to,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(prop(
                "collision_mask",
                VariantType::Int,
                ray_get_mask,
                ray_set_mask,
                Variant::Int(u32::MAX as i64),
            ))
            .property(prop(
                "exclude",
                VariantType::Array,
                ray_get_exclude,
                ray_set_exclude,
                Variant::Array(bodot_core::variant::Array::new()),
            ))
            .property(prop(
                "collide_with_bodies",
                VariantType::Bool,
                ray_get_bodies,
                ray_set_bodies,
                Variant::Bool(true),
            ))
            .property(prop(
                "collide_with_areas",
                VariantType::Bool,
                ray_get_areas,
                ray_set_areas,
                Variant::Bool(false),
            ))
            .property(prop(
                "hit_from_inside",
                VariantType::Bool,
                ray_get_inside,
                ray_set_inside,
                Variant::Bool(false),
            ))
            .method(method(
                "create",
                &[("from", VariantType::Vector2), ("to", VariantType::Vector2)],
                VariantType::Object,
                ray_create,
            ));
        register_class(ray_query).unwrap();

        let point_query = ClassInfo::new("PhysicsPointQueryParameters2D", Some("RefCounted"))
            .constructor(|| Box::new(PointQuery::default()))
            .property(prop(
                "position",
                VariantType::Vector2,
                point_get_position,
                point_set_position,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(prop(
                "collision_mask",
                VariantType::Int,
                point_get_mask,
                point_set_mask,
                Variant::Int(u32::MAX as i64),
            ))
            .property(prop(
                "exclude",
                VariantType::Array,
                point_get_exclude,
                point_set_exclude,
                Variant::Array(bodot_core::variant::Array::new()),
            ))
            .property(prop(
                "collide_with_bodies",
                VariantType::Bool,
                point_get_bodies,
                point_set_bodies,
                Variant::Bool(true),
            ))
            .property(prop(
                "collide_with_areas",
                VariantType::Bool,
                point_get_areas,
                point_set_areas,
                Variant::Bool(false),
            ))
            .property(prop(
                "canvas_instance_id",
                VariantType::Int,
                point_get_canvas,
                point_set_canvas,
                Variant::Int(0),
            ));
        register_class(point_query).unwrap();

        let direct_space = ClassInfo::new("PhysicsDirectSpaceState2D", Some("RefCounted"))
            .constructor(|| Box::new(()))
            .method(method(
                "intersect_ray",
                &[("parameters", VariantType::Dictionary)],
                VariantType::Dictionary,
                space::m_intersect_ray,
            ))
            .method(method(
                "intersect_point",
                &[("parameters", VariantType::Dictionary)],
                VariantType::Array,
                space::m_intersect_point,
            ))
            .method(method(
                "intersect_shape",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("max_results", VariantType::Int),
                ],
                VariantType::Array,
                space::m_intersect_shape,
            ))
            .method(method(
                "get_rest_info",
                &[("parameters", VariantType::Dictionary)],
                VariantType::Dictionary,
                space::m_get_rest_info,
            ))
            .method(method(
                "cast_motion",
                &[("parameters", VariantType::Dictionary)],
                VariantType::Array,
                space::m_cast_motion,
            ))
            .method(method(
                "cast_motion_into",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("results", VariantType::Array),
                ],
                VariantType::Int,
                space::m_cast_motion_into,
            ))
            .method(method(
                "collide_shape",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("max_results", VariantType::Int),
                ],
                VariantType::Array,
                space::m_collide_shape,
            ))
            .method(method(
                "intersect_ray_into",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("result", VariantType::Dictionary),
                ],
                VariantType::Bool,
                space::m_intersect_ray_into,
            ))
            .method(method(
                "intersect_point_into",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("results", VariantType::Array),
                    ("max_results", VariantType::Int),
                ],
                VariantType::Int,
                space::m_intersect_point_into,
            ))
            .method(method(
                "intersect_shape_into",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("results", VariantType::Array),
                    ("max_results", VariantType::Int),
                ],
                VariantType::Int,
                space::m_intersect_shape_into,
            ))
            .method(method(
                "collide_shape_into",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("results", VariantType::Array),
                    ("max_results", VariantType::Int),
                ],
                VariantType::Int,
                space::m_collide_shape_into,
            ))
            .method(method(
                "get_rest_info_into",
                &[
                    ("parameters", VariantType::Dictionary),
                    ("result", VariantType::Dictionary),
                ],
                VariantType::Bool,
                space::m_get_rest_info_into,
            ));
        register_class(direct_space).unwrap();

        let direct_body = ClassInfo::new("PhysicsDirectBodyState2D", Some("RefCounted"))
            .constructor(|| Box::new(()))
            .method(method(
                "get_transform",
                &[],
                VariantType::Transform2D,
                space::m_state_get_transform,
            ))
            .method(method(
                "set_transform",
                &[("transform", VariantType::Transform2D)],
                VariantType::Nil,
                space::m_state_set_transform,
            ))
            .method(method(
                "get_linear_velocity",
                &[],
                VariantType::Vector2,
                space::m_state_get_linear_velocity,
            ))
            .method(method(
                "set_linear_velocity",
                &[("velocity", VariantType::Vector2)],
                VariantType::Nil,
                space::m_state_set_linear_velocity,
            ))
            .method(method(
                "get_angular_velocity",
                &[],
                VariantType::Float,
                space::m_state_get_angular_velocity,
            ))
            .method(method(
                "set_angular_velocity",
                &[("velocity", VariantType::Float)],
                VariantType::Nil,
                space::m_state_set_angular_velocity,
            ))
            .method(method(
                "get_inverse_mass",
                &[],
                VariantType::Float,
                space::m_state_inverse_mass,
            ))
            .method(method(
                "get_inverse_inertia",
                &[],
                VariantType::Float,
                space::m_state_inverse_inertia,
            ))
            .method(method(
                "get_center_of_mass",
                &[],
                VariantType::Vector2,
                space::m_state_center_of_mass,
            ))
            .method(method(
                "get_space_state",
                &[],
                VariantType::Object,
                space::m_state_space_state,
            ))
            .method(method(
                "apply_central_impulse",
                &[("impulse", VariantType::Vector2)],
                VariantType::Nil,
                space::m_state_apply_central_impulse,
            ))
            .method(method(
                "apply_impulse",
                &[
                    ("impulse", VariantType::Vector2),
                    ("position", VariantType::Vector2),
                ],
                VariantType::Nil,
                space::m_state_apply_impulse,
            ))
            .method(method(
                "apply_torque_impulse",
                &[("impulse", VariantType::Float)],
                VariantType::Nil,
                space::m_state_apply_torque_impulse,
            ))
            .method(method(
                "get_contact_count",
                &[],
                VariantType::Int,
                space::m_state_contact_count,
            ))
            .property(prop(
                "transform",
                VariantType::Transform2D,
                space::state_get_transform,
                space::state_set_transform,
                Variant::Transform2D(Transform2D::IDENTITY),
            ))
            .property(prop(
                "linear_velocity",
                VariantType::Vector2,
                space::state_get_linear_velocity,
                space::state_set_linear_velocity,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(prop(
                "angular_velocity",
                VariantType::Float,
                space::state_get_angular_velocity,
                space::state_set_angular_velocity,
                Variant::Float(0.0),
            ))
            .property(prop(
                "sleeping",
                VariantType::Bool,
                space::state_get_sleeping,
                space::state_set_sleeping,
                Variant::Bool(false),
            ))
            .property(prop(
                "collision_layer",
                VariantType::Int,
                space::state_get_layer,
                space::state_set_layer,
                Variant::Int(1),
            ))
            .property(prop(
                "collision_mask",
                VariantType::Int,
                space::state_get_mask,
                space::state_set_mask,
                Variant::Int(1),
            ))
            .property(PropertyDef {
                info: PropertyInfo::new("inverse_mass", VariantType::Float),
                getter: Some(space::state_get_inverse_mass),
                setter: None,
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("inverse_inertia", VariantType::Float),
                getter: Some(space::state_get_inverse_inertia),
                setter: None,
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("center_of_mass", VariantType::Vector2),
                getter: Some(space::state_get_center_of_mass),
                setter: None,
                default: Some(Variant::Vector2(Vector2::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("center_of_mass_local", VariantType::Vector2),
                getter: Some(space::state_get_center_of_mass_local),
                setter: None,
                default: Some(Variant::Vector2(Vector2::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("total_gravity", VariantType::Vector2),
                getter: Some(space::state_get_total_gravity),
                setter: None,
                default: Some(Variant::Vector2(Vector2::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("total_linear_damp", VariantType::Float),
                getter: Some(space::state_get_total_linear_damp),
                setter: None,
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("total_angular_damp", VariantType::Float),
                getter: Some(space::state_get_total_angular_damp),
                setter: None,
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("step", VariantType::Float),
                getter: Some(space::state_get_step),
                setter: None,
                default: Some(Variant::Float(1.0 / 60.0)),
            })
            .method(method(
                "add_constant_central_force",
                &[("force", VariantType::Vector2)],
                VariantType::Nil,
                space::m_state_add_constant_force,
            ))
            .method(method(
                "add_constant_force",
                &[("force", VariantType::Vector2)],
                VariantType::Nil,
                space::m_state_add_constant_force,
            ))
            .method(method(
                "add_constant_torque",
                &[("torque", VariantType::Float)],
                VariantType::Nil,
                space::m_state_add_constant_torque,
            ))
            .method(method(
                "set_constant_force",
                &[("force", VariantType::Vector2)],
                VariantType::Nil,
                space::m_state_set_constant_force,
            ))
            .method(method(
                "get_constant_force",
                &[],
                VariantType::Vector2,
                space::m_state_get_constant_force,
            ))
            .method(method(
                "set_constant_torque",
                &[("torque", VariantType::Float)],
                VariantType::Nil,
                space::m_state_set_constant_torque,
            ))
            .method(method(
                "get_constant_torque",
                &[],
                VariantType::Float,
                space::m_state_get_constant_torque,
            ))
            .method(method(
                "apply_central_force",
                &[("force", VariantType::Vector2)],
                VariantType::Nil,
                space::m_state_apply_central_force,
            ))
            .method(method(
                "apply_force",
                &[
                    ("force", VariantType::Vector2),
                    ("position", VariantType::Vector2),
                ],
                VariantType::Nil,
                space::m_state_apply_force,
            ))
            .method(method(
                "apply_torque",
                &[("torque", VariantType::Float)],
                VariantType::Nil,
                space::m_state_apply_torque,
            ))
            .method(method(
                "integrate_forces",
                &[],
                VariantType::Nil,
                space::m_state_integrate_forces,
            ))
            .method(method(
                "get_contact_collider",
                &[("contact_idx", VariantType::Int)],
                VariantType::Object,
                space::m_state_contact_collider,
            ))
            .method(method(
                "get_contact_collider_id",
                &[("contact_idx", VariantType::Int)],
                VariantType::Int,
                space::m_state_contact_collider_id,
            ))
            .method(method(
                "get_contact_collider_object",
                &[("contact_idx", VariantType::Int)],
                VariantType::Object,
                space::m_state_contact_collider_object,
            ))
            .method(method(
                "get_contact_collider_position",
                &[("contact_idx", VariantType::Int)],
                VariantType::Vector2,
                space::m_state_contact_collider_position,
            ))
            .method(method(
                "get_contact_collider_shape",
                &[("contact_idx", VariantType::Int)],
                VariantType::Int,
                space::m_state_contact_collider_shape,
            ))
            .method(method(
                "get_contact_collider_velocity_at_position",
                &[("contact_idx", VariantType::Int)],
                VariantType::Vector2,
                space::m_state_contact_collider_velocity,
            ))
            .method(method(
                "get_contact_impulse",
                &[("contact_idx", VariantType::Int)],
                VariantType::Vector2,
                space::m_state_contact_impulse,
            ))
            .method(method(
                "get_contact_local_normal",
                &[("contact_idx", VariantType::Int)],
                VariantType::Vector2,
                space::m_state_contact_local_normal,
            ))
            .method(method(
                "get_contact_local_position",
                &[("contact_idx", VariantType::Int)],
                VariantType::Vector2,
                space::m_state_contact_local_position,
            ))
            .method(method(
                "get_contact_local_shape",
                &[("contact_idx", VariantType::Int)],
                VariantType::Int,
                space::m_state_contact_local_shape,
            ))
            .method(method(
                "get_contact_local_velocity_at_position",
                &[("contact_idx", VariantType::Int)],
                VariantType::Vector2,
                space::m_state_contact_local_velocity,
            ))
            .method(method(
                "get_velocity_at_local_position",
                &[("local_position", VariantType::Vector2)],
                VariantType::Vector2,
                space::m_state_velocity_at_local_position,
            ));
        register_class(direct_body).unwrap();

        let motion_parameters = ClassInfo::new("PhysicsTestMotionParameters2D", Some("RefCounted"))
            .constructor(|| Box::new(motion::MotionParameters::default()))
            .property(prop(
                "from",
                VariantType::Transform2D,
                motion::param_get_from,
                motion::param_set_from,
                Variant::Transform2D(Transform2D::IDENTITY),
            ))
            .property(prop(
                "motion",
                VariantType::Vector2,
                motion::param_get_motion,
                motion::param_set_motion,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(prop(
                "margin",
                VariantType::Float,
                motion::param_get_margin,
                motion::param_set_margin,
                Variant::Float(0.08),
            ))
            .property(prop(
                "collide_separation_ray",
                VariantType::Bool,
                motion::param_get_separation_ray,
                motion::param_set_separation_ray,
                Variant::Bool(false),
            ))
            .property(prop(
                "exclude_bodies",
                VariantType::Array,
                motion::param_get_exclude_bodies,
                motion::param_set_exclude_bodies,
                Variant::Array(bodot_core::variant::Array::new()),
            ))
            .property(prop(
                "exclude_objects",
                VariantType::Array,
                motion::param_get_exclude_objects,
                motion::param_set_exclude_objects,
                Variant::Array(bodot_core::variant::Array::new()),
            ))
            .property(prop(
                "recovery_as_collision",
                VariantType::Bool,
                motion::param_get_recovery,
                motion::param_set_recovery,
                Variant::Bool(false),
            ));
        register_class(motion_parameters).unwrap();

        let motion_result = ClassInfo::new("PhysicsTestMotionResult2D", Some("RefCounted"))
            .constructor(|| Box::new(motion::MotionResult::default()))
            .method(method(
                "get_collider",
                &[],
                VariantType::Object,
                motion::res_get_collider,
            ))
            .method(method(
                "get_collider_id",
                &[],
                VariantType::Int,
                motion::res_get_collider_id,
            ))
            .method(method(
                "get_collider_rid",
                &[],
                VariantType::Rid,
                motion::res_get_collider_rid,
            ))
            .method(method(
                "get_collider_shape",
                &[],
                VariantType::Int,
                motion::res_get_collider_shape,
            ))
            .method(method(
                "get_collider_velocity",
                &[],
                VariantType::Vector2,
                motion::res_get_collider_velocity,
            ))
            .method(method(
                "get_collision_depth",
                &[],
                VariantType::Float,
                motion::res_get_collision_depth,
            ))
            .method(method(
                "get_collision_local_shape",
                &[],
                VariantType::Int,
                motion::res_get_local_shape,
            ))
            .method(method(
                "get_collision_normal",
                &[],
                VariantType::Vector2,
                motion::res_get_normal,
            ))
            .method(method(
                "get_collision_point",
                &[],
                VariantType::Vector2,
                motion::res_get_point,
            ))
            .method(method(
                "get_collision_safe_fraction",
                &[],
                VariantType::Float,
                motion::res_get_safe_fraction,
            ))
            .method(method(
                "get_collision_unsafe_fraction",
                &[],
                VariantType::Float,
                motion::res_get_unsafe_fraction,
            ))
            .method(method(
                "get_remainder",
                &[],
                VariantType::Vector2,
                motion::res_get_remainder,
            ))
            .method(method(
                "get_travel",
                &[],
                VariantType::Vector2,
                motion::res_get_travel,
            ));
        register_class(motion_result).unwrap();
        // Make sure the singleton class exists even if nothing instantiates it.
        let _ = class_db().class_exists("PhysicsServer2D");
        let _ = GString::from_utf8("");
    });
}
