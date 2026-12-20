//! 2D physics nodes: `CollisionObject2D`, `PhysicsBody2D`, `StaticBody2D`,
//! `RigidBody2D`, `CharacterBody2D`, `Area2D`, `CollisionShape2D` and
//! `CollisionPolygon2D`, mirroring `scene/2d/physics_body_2d.cpp` and
//! `scene/2d/collision_object_2d.cpp`.
//!
//! Nodes own a server RID: it is created when the node enters the tree and freed
//! when it leaves. Shapes live in `CollisionShape2D`/`CollisionPolygon2D`
//! children; a parent rebuilds its shape list at the start of the physics step
//! (see `flush_dirty_shapes`), so shape changes never lock a parent from a
//! child's notification.

use crate::node::{
    global_transform_of, Node2DState, NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE,
    NOTIFICATION_PHYSICS_PROCESS, NOTIFICATION_READY,
};
use crate::shape_2d::{init_shape_2d_classes, shape_data_for_id};
use bodot_core::math::{Transform2D, Vector2};
use bodot_core::object::{
    class_db, method, register_class, signal, ClassInfo, Object, ObjectDb, ObjectId, PropertyDef,
    PropertyInfo,
};
use bodot_core::rid::Rid;
use bodot_core::variant::{Callable, Dictionary, PackedVector2Array, Variant, VariantType};
use bodot_servers::physics_2d::{
    area_param, body_mode, body_param, physics_server, space_snapshot, Area, Body, ShapeInstance,
};
use std::collections::HashSet;
use std::sync::Mutex;

/// Area2D `SpaceOverride` values.
pub const SPACE_OVERRIDE_DISABLED: i64 = 0;
pub const SPACE_OVERRIDE_COMBINE: i64 = 1;
pub const SPACE_OVERRIDE_COMBINE_REPLACE: i64 = 2;
pub const SPACE_OVERRIDE_REPLACE: i64 = 3;
pub const SPACE_OVERRIDE_REPLACE_COMBINE: i64 = 4;

const CCD_MODE_DISABLED: i64 = 0;
#[allow(dead_code)]
const CCD_MODE_CAST_RAY: i64 = 1;
#[allow(dead_code)]
const CCD_MODE_CAST_SHAPE: i64 = 2;

#[derive(Clone, Debug)]
pub struct CollisionObject2DState {
    pub rid: Option<Rid>,
    pub layer: u32,
    pub mask: u32,
    pub priority: f32,
    /// The body still carries its local transform; the first physics tick moves
    /// it to the global one (entering the tree cannot lock the parent).
    pub placed: bool,
}

impl Default for CollisionObject2DState {
    fn default() -> Self {
        Self {
            rid: None,
            layer: 1,
            mask: 1,
            priority: 1.0,
            placed: false,
        }
    }
}

#[derive(Clone, Debug)]
#[allow(clippy::derivable_impls)]
pub struct StaticBody2DState {
    pub constant_linear_velocity: Vector2,
    pub constant_angular_velocity: f32,
}

impl Default for StaticBody2DState {
    fn default() -> Self {
        Self {
            constant_linear_velocity: Vector2::ZERO,
            constant_angular_velocity: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RigidBody2DState {
    pub mass: f32,
    pub gravity_scale: f32,
    pub linear_damp: f32,
    pub angular_damp: f32,
    pub linear_velocity: Vector2,
    pub angular_velocity: f32,
    pub freeze: bool,
    pub freeze_mode: i64,
    pub can_sleep: bool,
    pub lock_rotation: bool,
    pub contact_monitor: bool,
    pub max_contacts_reported: i64,
    pub continuous_cd: i64,
}

impl Default for RigidBody2DState {
    fn default() -> Self {
        Self {
            mass: 1.0,
            gravity_scale: 1.0,
            linear_damp: 0.0,
            angular_damp: 0.0,
            linear_velocity: Vector2::ZERO,
            angular_velocity: 0.0,
            freeze: false,
            freeze_mode: 0,
            can_sleep: true,
            lock_rotation: false,
            contact_monitor: false,
            max_contacts_reported: 0,
            continuous_cd: CCD_MODE_DISABLED,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SlideCollision {
    pub normal: Vector2,
    pub position: Vector2,
    pub collider_id: u64,
}

#[derive(Clone, Debug)]
pub struct CharacterBody2DState {
    pub velocity: Vector2,
    pub up_direction: Vector2,
    pub on_floor: bool,
    pub on_wall: bool,
    pub on_ceiling: bool,
    pub floor_normal: Vector2,
    pub slide_collisions: Vec<SlideCollision>,
}

impl Default for CharacterBody2DState {
    fn default() -> Self {
        Self {
            velocity: Vector2::ZERO,
            up_direction: Vector2::new(0.0, -1.0),
            on_floor: false,
            on_wall: false,
            on_ceiling: false,
            floor_normal: Vector2::ZERO,
            slide_collisions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Area2DState {
    pub gravity_space_override: i64,
    pub gravity_point: bool,
    pub gravity_point_center: Vector2,
    pub gravity_direction: Vector2,
    pub gravity: f32,
    pub linear_damp: f32,
    pub angular_damp: f32,
    pub monitoring: bool,
    pub monitorable: bool,
}

impl Default for Area2DState {
    fn default() -> Self {
        Self {
            gravity_space_override: SPACE_OVERRIDE_DISABLED,
            gravity_point: false,
            gravity_point_center: Vector2::ZERO,
            gravity_direction: Vector2::new(0.0, 1.0),
            gravity: 980.0,
            linear_damp: 0.1,
            angular_damp: 1.0,
            monitoring: true,
            monitorable: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CollisionShape2DState {
    pub shape: Option<u64>,
    pub disabled: bool,
    pub one_way_collision: bool,
    pub one_way_collision_margin: f32,
}

impl Default for CollisionShape2DState {
    fn default() -> Self {
        Self {
            shape: None,
            disabled: false,
            one_way_collision: false,
            one_way_collision_margin: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CollisionPolygon2DState {
    pub polygon: Vec<Vector2>,
    pub build_mode: i64,
}

#[allow(clippy::derivable_impls)]
impl Default for CollisionPolygon2DState {
    fn default() -> Self {
        Self {
            polygon: Vec::new(),
            build_mode: 0,
        }
    }
}


static DIRTY_SHAPES: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

fn mark_dirty(id: u64) {
    let mut guard = DIRTY_SHAPES.lock().unwrap_or_else(|e| e.into_inner());
    guard.get_or_insert_with(HashSet::new).insert(id);
}

fn take_dirty() -> Vec<u64> {
    let mut guard = DIRTY_SHAPES.lock().unwrap_or_else(|e| e.into_inner());
    guard.take().map(|set| set.into_iter().collect()).unwrap_or_default()
}

fn handle_of(id: u64) -> Option<bodot_core::object::ObjectHandle> {
    ObjectDb::get(ObjectId::from_raw(id))
}

fn tree_of(_object: &mut Object) -> Option<Rid> {
    Some(crate::scene_tree::default_2d_space())
}

fn parent_handle(object: &Object) -> Option<bodot_core::object::ObjectHandle> {
    handle_of(object.node()?.parent?)
}

fn set_global_transform(object: &mut Object, global: Transform2D) {
    let local = match parent_handle(object) {
        Some(parent) => {
            let parent = parent.lock().unwrap_or_else(|e| e.into_inner());
            global_transform_of(&parent).affine_inverse() * global
        }
        None => global,
    };
    if let Some(state) = object.state_mut::<Node2DState>() {
        state.transform = local;
    }
}

fn body_mode_for(object: &Object) -> i64 {
    if object.is_class("RigidBody2D") {
        body_mode::RIGID
    } else if object.is_class("CharacterBody2D") {
        body_mode::KINEMATIC
    } else {
        body_mode::STATIC
    }
}

fn enter_collision_object(object: &mut Object) {
    if object
        .state::<CollisionObject2DState>()
        .map(|state| state.rid.is_some())
        .unwrap_or(false)
    {
        return;
    }
    let Some(space) = tree_of(object) else {
        return;
    };
    let transform = object
        .state::<Node2DState>()
        .map(|state| state.transform)
        .unwrap_or(Transform2D::IDENTITY);
    let id = object.get_instance_id().get_id();
    let layer = object
        .state::<CollisionObject2DState>()
        .map(|state| state.layer)
        .unwrap_or(1);
    let mask = object
        .state::<CollisionObject2DState>()
        .map(|state| state.mask)
        .unwrap_or(1);
    let is_area = object.is_class("Area2D");
    let rid = if is_area {
        let rid = physics_server().areas.allocate(Area::default());
        physics_server().areas.with_mut(rid, |area| {
            area.transform = transform;
            area.layer = layer;
            area.mask = mask;
            area.object_id = id;
            area.space = Some(space);
        });
        physics_server().spaces.with_mut(space, |space| space.areas.push(rid));
        if object.is_class("Area2D") {
            let state = object.state::<Area2DState>().cloned().unwrap_or_default();
            apply_area_state(rid, &state);
            install_area_callbacks(rid, id, &state);
        }
        rid
    } else {
        let rid = physics_server().bodies.allocate(Body::default());
        let mode = body_mode_for(object);
        physics_server().bodies.with_mut(rid, |body| {
            body.mode = mode;
            body.transform = transform;
            body.layer = layer;
            body.mask = mask;
            body.object_id = id;
            body.space = Some(space);
        });
        physics_server().spaces.with_mut(space, |space| space.bodies.push(rid));
        if object.is_class("RigidBody2D") {
            let state = object.state::<RigidBody2DState>().cloned().unwrap_or_default();
            apply_rigid_state(rid, &state);
        }
        rid
    };
    if let Some(state) = object.state_mut::<CollisionObject2DState>() {
        state.rid = Some(rid);
    }
    mark_dirty(id);
}

fn exit_collision_object(object: &mut Object) {
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return;
    };
    if let Some(body) = physics_server().bodies.free(rid) {
        if let Some(space) = body.space {
            physics_server()
                .spaces
                .with_mut(space, |space| space.bodies.retain(|entry| *entry != rid));
        }
        for instance in &body.shapes {
            physics_server().shapes.free(instance.shape);
        }
    } else if let Some(area) = physics_server().areas.free(rid) {
        if let Some(space) = area.space {
            physics_server()
                .spaces
                .with_mut(space, |space| space.areas.retain(|entry| *entry != rid));
        }
        for instance in &area.shapes {
            physics_server().shapes.free(instance.shape);
        }
    }
    if let Some(state) = object.state_mut::<CollisionObject2DState>() {
        state.rid = None;
    }
}

fn apply_area_state(rid: Rid, state: &Area2DState) {
    physics_server().areas.with_mut(rid, |area| {
        area.params[area_param::GRAVITY_OVERRIDE_MODE] = state.gravity_space_override as f32;
        area.params[area_param::GRAVITY] = state.gravity;
        area.gravity_vector_value = state.gravity_direction.normalized();
        area.params[area_param::GRAVITY_IS_POINT] = if state.gravity_point { 1.0 } else { 0.0 };
        area.params[area_param::LINEAR_DAMP_OVERRIDE_MODE] =
            if state.gravity_space_override != SPACE_OVERRIDE_DISABLED {
                state.gravity_space_override as f32
            } else {
                0.0
            };
        area.params[area_param::LINEAR_DAMP] = state.linear_damp;
        area.params[area_param::ANGULAR_DAMP] = state.angular_damp;
        area.monitorable = state.monitorable;
        if state.gravity_point {
            area.transform = Transform2D::new(
                area.transform.get_rotation(),
                state.gravity_point_center,
            );
        }
    });
}

fn install_area_callbacks(rid: Rid, id: u64, state: &Area2DState) {
    physics_server().areas.with_mut(rid, |area| {
        if state.monitoring {
            area.monitor_callback = Some(Callable::from_object(id, "_area_monitor"));
            area.area_monitor_callback = Some(Callable::from_object(id, "_area_monitor_area"));
        } else {
            area.monitor_callback = None;
            area.area_monitor_callback = None;
        }
    });
}

fn apply_rigid_state(rid: Rid, state: &RigidBody2DState) {
    physics_server().bodies.with_mut(rid, |body| {
        body.params[body_param::MASS] = state.mass;
        body.params[body_param::GRAVITY_SCALE] = state.gravity_scale;
        body.params[body_param::LINEAR_DAMP] = state.linear_damp;
        body.params[body_param::ANGULAR_DAMP] = state.angular_damp;
        body.lock_rotation = state.lock_rotation;
        body.can_sleep = state.can_sleep;
        body.max_contacts = if state.contact_monitor {
            state.max_contacts_reported.max(1)
        } else {
            0
        };
        body.ccd = state.continuous_cd;
        body.linear_velocity = state.linear_velocity;
        body.angular_velocity = state.angular_velocity;
        if state.freeze {
            body.mode = body_mode::STATIC;
            body.linear_velocity = Vector2::ZERO;
            body.angular_velocity = 0.0;
        } else {
            body.mode = body_mode::RIGID;
        }
    });
}

/// Rebuilds the shape list of one collision object from its shape children.
fn rebuild_shapes(object: &mut Object) {
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return;
    };
    let children = object
        .node()
        .map(|node| node.children.clone())
        .unwrap_or_default();
    let mut instances: Vec<ShapeInstance> = Vec::new();
    for child_id in children {
        let Some(child) = handle_of(child_id) else {
            continue;
        };
        let child = child.lock().unwrap_or_else(|e| e.into_inner());
        let transform = child
            .state::<Node2DState>()
            .map(|state| state.transform)
            .unwrap_or(Transform2D::IDENTITY);
        let is_shape = child.is_class("CollisionShape2D");
        let is_polygon = child.is_class("CollisionPolygon2D");
        if !is_shape && !is_polygon {
            continue;
        }
        let (data, disabled, one_way, margin) = if is_shape {
            let state = child.state::<CollisionShape2DState>().cloned().unwrap_or_default();
            let Some(shape_id) = state.shape else {
                continue;
            };
            let Some(data) = shape_data_for_id(shape_id) else {
                continue;
            };
            (
                data,
                state.disabled,
                state.one_way_collision,
                state.one_way_collision_margin,
            )
        } else {
            let state = child
                .state::<CollisionPolygon2DState>()
                .cloned()
                .unwrap_or_default();
            let Some(data) = polygon_shape(&state) else {
                continue;
            };
            (data, false, false, 1.0)
        };
        let shape_rid = physics_server().shapes.allocate(data);
        instances.push(ShapeInstance {
            shape: shape_rid,
            transform,
            disabled,
            one_way,
            one_way_margin: margin,
        });
    }
    if physics_server().bodies.with_mut(rid, |body| {
        for instance in &body.shapes {
            physics_server().shapes.free(instance.shape);
        }
        body.shapes = instances.clone();
    }).is_none() {
        physics_server().areas.with_mut(rid, |area| {
            for instance in &area.shapes {
                physics_server().shapes.free(instance.shape);
            }
            area.shapes = instances;
        });
    }
}

fn polygon_shape(state: &CollisionPolygon2DState) -> Option<bodot_servers::physics_2d::shape::ShapeData> {
    if state.polygon.len() < 2 {
        return None;
    }
    if state.build_mode == 0 && state.polygon.len() >= 3 {
        Some(bodot_servers::physics_2d::shape::ShapeData::ConvexPolygon {
            points: state.polygon.clone(),
        })
    } else {
        let mut segments = Vec::with_capacity(state.polygon.len() * 2);
        for index in 0..state.polygon.len() {
            segments.push(state.polygon[index]);
            segments.push(state.polygon[(index + 1) % state.polygon.len()]);
        }
        Some(bodot_servers::physics_2d::shape::ShapeData::ConcavePolygon {
            segments,
        })
    }
}

/// Rebuilds every shape list marked dirty. Called by the scene tree before it
/// steps the physics space, so shape changes apply on the same tick.
pub fn flush_dirty_shapes() {
    for id in take_dirty() {
        let Some(handle) = handle_of(id) else {
            continue;
        };
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        rebuild_shapes(&mut object);
    }
}

fn collision_object_notification(object: &mut Object, what: i32) {
    match what {
        NOTIFICATION_ENTER_TREE => enter_collision_object(object),
        NOTIFICATION_EXIT_TREE => exit_collision_object(object),
        _ => {}
    }
}

fn rigid_body_notification(object: &mut Object, what: i32) {
    if what != NOTIFICATION_PHYSICS_PROCESS {
        return;
    }
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return;
    };
    let placed = object
        .state::<CollisionObject2DState>()
        .map(|state| state.placed)
        .unwrap_or(true);
    if !placed {
        let transform = global_transform_of(object);
        physics_server()
            .bodies
            .with_mut(rid, |body| body.transform = transform);
        if let Some(state) = object.state_mut::<CollisionObject2DState>() {
            state.placed = true;
        }
    }
    let Some(body) = bodot_servers::physics_2d::body_snapshot(rid) else {
        return;
    };
    set_global_transform(object, body.transform);
    if let Some(state) = object.state_mut::<RigidBody2DState>() {
        state.linear_velocity = body.linear_velocity;
        state.angular_velocity = body.angular_velocity;
    }
}

fn static_body_notification(object: &mut Object, what: i32) {
    if what != NOTIFICATION_PHYSICS_PROCESS {
        return;
    }
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return;
    };
    let transform = global_transform_of(object);
    let state = object.state::<StaticBody2DState>().cloned().unwrap_or_default();
    physics_server().bodies.with_mut(rid, |body| {
        body.transform = transform;
        body.linear_velocity = state.constant_linear_velocity;
        body.angular_velocity = state.constant_angular_velocity;
    });
    if let Some(slot) = object.state_mut::<CollisionObject2DState>() {
        slot.placed = true;
    }
}

fn character_body_notification(object: &mut Object, what: i32) {
    if what != NOTIFICATION_PHYSICS_PROCESS {
        return;
    }
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return;
    };
    let transform = global_transform_of(object);
    physics_server()
        .bodies
        .with_mut(rid, |body| body.transform = transform);
    if let Some(state) = object.state_mut::<CollisionObject2DState>() {
        state.placed = true;
    }
}

fn area_notification(object: &mut Object, what: i32) {
    if what != NOTIFICATION_PHYSICS_PROCESS {
        return;
    }
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return;
    };
    let transform = global_transform_of(object);
    let state = object.state::<Area2DState>().cloned().unwrap_or_default();
    physics_server().areas.with_mut(rid, |area| {
        area.transform = if state.gravity_point {
            Transform2D::new(transform.get_rotation(), state.gravity_point_center)
        } else {
            transform
        };
    });
    if let Some(slot) = object.state_mut::<CollisionObject2DState>() {
        slot.placed = true;
    }
}

fn shape_notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_ENTER_TREE || what == NOTIFICATION_EXIT_TREE || what == NOTIFICATION_READY {
        if let Some(parent) = object.node().and_then(|node| node.parent) {
            mark_dirty(parent);
        }
    }
}

// ------------------------------------------------------------------ properties

macro_rules! getter {
    ($name:ident, $state:ty, $field:ident, Float) => {
        fn $name(object: &Object) -> Variant {
            object
                .state::<$state>()
                .map(|state| Variant::Float(state.$field as f64))
                .unwrap_or(Variant::Nil)
        }
    };
    ($name:ident, $state:ty, $field:ident, $variant:ident) => {
        fn $name(object: &Object) -> Variant {
            object
                .state::<$state>()
                .map(|state| Variant::$variant(state.$field))
                .unwrap_or(Variant::Nil)
        }
    };
}

fn get_layer(object: &Object) -> Variant {
    object
        .state::<CollisionObject2DState>()
        .map(|state| Variant::Int(state.layer as i64))
        .unwrap_or(Variant::Nil)
}

fn set_layer(object: &mut Object, value: Variant) {
    let layer = value.as_int() as u32;
    if let Some(state) = object.state_mut::<CollisionObject2DState>() {
        state.layer = layer;
        if let Some(rid) = state.rid {
            physics_server().bodies.with_mut(rid, |body| body.layer = layer);
            physics_server().areas.with_mut(rid, |area| area.layer = layer);
        }
    }
}

fn get_mask(object: &Object) -> Variant {
    object
        .state::<CollisionObject2DState>()
        .map(|state| Variant::Int(state.mask as i64))
        .unwrap_or(Variant::Nil)
}

fn set_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int() as u32;
    if let Some(state) = object.state_mut::<CollisionObject2DState>() {
        state.mask = mask;
        if let Some(rid) = state.rid {
            physics_server().bodies.with_mut(rid, |body| body.mask = mask);
            physics_server().areas.with_mut(rid, |area| area.mask = mask);
        }
    }
}

fn get_priority(object: &Object) -> Variant {
    object
        .state::<CollisionObject2DState>()
        .map(|state| Variant::Float(state.priority as f64))
        .unwrap_or(Variant::Nil)
}

fn set_priority(object: &mut Object, value: Variant) {
    let priority = value.as_float() as f32;
    if let Some(state) = object.state_mut::<CollisionObject2DState>() {
        state.priority = priority;
    }
}

getter!(get_constant_linear_velocity, StaticBody2DState, constant_linear_velocity, Vector2);
getter!(get_constant_angular_velocity, StaticBody2DState, constant_angular_velocity, Float);
getter!(get_mass, RigidBody2DState, mass, Float);
getter!(get_gravity_scale, RigidBody2DState, gravity_scale, Float);
getter!(get_linear_damp, RigidBody2DState, linear_damp, Float);
getter!(get_angular_damp, RigidBody2DState, angular_damp, Float);
getter!(get_angular_velocity, RigidBody2DState, angular_velocity, Float);
getter!(get_freeze, RigidBody2DState, freeze, Bool);
getter!(get_freeze_mode, RigidBody2DState, freeze_mode, Int);
getter!(get_can_sleep, RigidBody2DState, can_sleep, Bool);
getter!(get_lock_rotation, RigidBody2DState, lock_rotation, Bool);
getter!(get_contact_monitor, RigidBody2DState, contact_monitor, Bool);
getter!(get_max_contacts_reported, RigidBody2DState, max_contacts_reported, Int);
getter!(get_continuous_cd, RigidBody2DState, continuous_cd, Int);
getter!(get_velocity, CharacterBody2DState, velocity, Vector2);
getter!(get_up_direction, CharacterBody2DState, up_direction, Vector2);
getter!(get_gravity, Area2DState, gravity, Float);
getter!(get_area_linear_damp, Area2DState, linear_damp, Float);
getter!(get_area_angular_damp, Area2DState, angular_damp, Float);
getter!(get_monitoring, Area2DState, monitoring, Bool);
getter!(get_monitorable, Area2DState, monitorable, Bool);
getter!(get_gravity_point, Area2DState, gravity_point, Bool);
getter!(get_gravity_space_override, Area2DState, gravity_space_override, Int);

fn set_constant_linear_velocity(object: &mut Object, value: Variant) {
    if let Variant::Vector2(velocity) = value {
        if let Some(state) = object.state_mut::<StaticBody2DState>() {
            state.constant_linear_velocity = velocity;
        }
    }
}

fn set_constant_angular_velocity(object: &mut Object, value: Variant) {
    let angular = value.as_float() as f32;
    if let Some(state) = object.state_mut::<StaticBody2DState>() {
        state.constant_angular_velocity = angular;
    }
}

fn rigid_setter(object: &mut Object, update: impl FnOnce(&mut RigidBody2DState)) {
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        if let Some(state) = object.state_mut::<RigidBody2DState>() {
            update(state);
        }
        return;
    };
    let mut state = object.state::<RigidBody2DState>().cloned().unwrap_or_default();
    update(&mut state);
    apply_rigid_state(rid, &state);
    if let Some(slot) = object.state_mut::<RigidBody2DState>() {
        *slot = state;
    }
}

fn set_mass(object: &mut Object, value: Variant) {
    let mass = value.as_float() as f32;
    rigid_setter(object, |state| state.mass = mass.max(0.0));
}

fn set_gravity_scale(object: &mut Object, value: Variant) {
    let scale = value.as_float() as f32;
    rigid_setter(object, |state| state.gravity_scale = scale);
}

fn set_linear_damp(object: &mut Object, value: Variant) {
    let damp = value.as_float() as f32;
    rigid_setter(object, |state| state.linear_damp = damp);
}

fn set_angular_damp(object: &mut Object, value: Variant) {
    let damp = value.as_float() as f32;
    rigid_setter(object, |state| state.angular_damp = damp);
}

fn set_freeze(object: &mut Object, value: Variant) {
    let freeze = value.as_bool();
    rigid_setter(object, |state| state.freeze = freeze);
}

fn set_freeze_mode(object: &mut Object, value: Variant) {
    let mode = value.as_int();
    rigid_setter(object, |state| state.freeze_mode = mode);
}

fn set_can_sleep(object: &mut Object, value: Variant) {
    let can_sleep = value.as_bool();
    rigid_setter(object, |state| state.can_sleep = can_sleep);
}

fn set_lock_rotation(object: &mut Object, value: Variant) {
    let lock = value.as_bool();
    rigid_setter(object, |state| state.lock_rotation = lock);
}

fn set_contact_monitor(object: &mut Object, value: Variant) {
    let monitor = value.as_bool();
    rigid_setter(object, |state| state.contact_monitor = monitor);
}

fn set_max_contacts_reported(object: &mut Object, value: Variant) {
    let count = value.as_int();
    rigid_setter(object, |state| state.max_contacts_reported = count);
}

fn set_continuous_cd(object: &mut Object, value: Variant) {
    let mode = value.as_int();
    rigid_setter(object, |state| state.continuous_cd = mode);
}

fn get_linear_velocity(object: &Object) -> Variant {
    if let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    {
        if let Some(body) = bodot_servers::physics_2d::body_snapshot(rid) {
            return Variant::Vector2(body.linear_velocity);
        }
    }
    object
        .state::<RigidBody2DState>()
        .map(|state| Variant::Vector2(state.linear_velocity))
        .unwrap_or(Variant::Nil)
}

fn set_linear_velocity(object: &mut Object, value: Variant) {
    if let Variant::Vector2(velocity) = value {
        rigid_setter(object, |state| state.linear_velocity = velocity);
        if let Some(rid) = object
            .state::<CollisionObject2DState>()
            .and_then(|state| state.rid)
        {
            physics_server().bodies.with_mut(rid, |body| {
                body.linear_velocity = velocity;
                body.wake_up();
            });
        }
    }
}

fn set_angular_velocity(object: &mut Object, value: Variant) {
    let angular = value.as_float() as f32;
    rigid_setter(object, |state| state.angular_velocity = angular);
    if let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    {
        physics_server().bodies.with_mut(rid, |body| {
            body.angular_velocity = angular;
            body.wake_up();
        });
    }
}

fn get_sleeping(object: &Object) -> Variant {
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return Variant::Bool(false);
    };
    Variant::Bool(
        bodot_servers::physics_2d::body_snapshot(rid)
            .map(|body| body.sleeping)
            .unwrap_or(false),
    )
}

fn set_sleeping(object: &mut Object, value: Variant) {
    let sleeping = value.as_bool();
    if let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    {
        physics_server().bodies.with_mut(rid, |body| {
            body.sleeping = sleeping;
            if sleeping {
                body.linear_velocity = Vector2::ZERO;
                body.angular_velocity = 0.0;
            } else {
                body.wake_up();
            }
        });
    }
}

fn set_velocity(object: &mut Object, value: Variant) {
    if let Variant::Vector2(velocity) = value {
        if let Some(state) = object.state_mut::<CharacterBody2DState>() {
            state.velocity = velocity;
        }
    }
}

fn set_up_direction(object: &mut Object, value: Variant) {
    if let Variant::Vector2(direction) = value {
        if let Some(state) = object.state_mut::<CharacterBody2DState>() {
            state.up_direction = direction.normalized();
        }
    }
}

fn area_setter(object: &mut Object, update: impl FnOnce(&mut Area2DState)) {
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        if let Some(state) = object.state_mut::<Area2DState>() {
            update(state);
        }
        return;
    };
    let mut state = object.state::<Area2DState>().cloned().unwrap_or_default();
    update(&mut state);
    apply_area_state(rid, &state);
    let id = object.get_instance_id().get_id();
    install_area_callbacks(rid, id, &state);
    if let Some(slot) = object.state_mut::<Area2DState>() {
        *slot = state;
    }
}

fn set_gravity(object: &mut Object, value: Variant) {
    let gravity = value.as_float() as f32;
    area_setter(object, |state| state.gravity = gravity);
}

fn set_area_linear_damp(object: &mut Object, value: Variant) {
    let damp = value.as_float() as f32;
    area_setter(object, |state| state.linear_damp = damp);
}

fn set_area_angular_damp(object: &mut Object, value: Variant) {
    let damp = value.as_float() as f32;
    area_setter(object, |state| state.angular_damp = damp);
}

fn set_monitoring(object: &mut Object, value: Variant) {
    let monitoring = value.as_bool();
    area_setter(object, |state| state.monitoring = monitoring);
}

fn set_monitorable(object: &mut Object, value: Variant) {
    let monitorable = value.as_bool();
    area_setter(object, |state| state.monitorable = monitorable);
}

fn set_gravity_point(object: &mut Object, value: Variant) {
    let point = value.as_bool();
    area_setter(object, |state| state.gravity_point = point);
}

fn set_gravity_space_override(object: &mut Object, value: Variant) {
    let mode = value.as_int();
    area_setter(object, |state| state.gravity_space_override = mode);
}

fn get_gravity_point_center(object: &Object) -> Variant {
    object
        .state::<Area2DState>()
        .map(|state| Variant::Vector2(state.gravity_point_center))
        .unwrap_or(Variant::Nil)
}

fn set_gravity_point_center(object: &mut Object, value: Variant) {
    if let Variant::Vector2(center) = value {
        area_setter(object, |state| state.gravity_point_center = center);
    }
}

fn get_gravity_direction(object: &Object) -> Variant {
    object
        .state::<Area2DState>()
        .map(|state| Variant::Vector2(state.gravity_direction))
        .unwrap_or(Variant::Nil)
}

fn set_gravity_direction(object: &mut Object, value: Variant) {
    if let Variant::Vector2(direction) = value {
        area_setter(object, |state| state.gravity_direction = direction.normalized());
    }
}

fn get_shape(object: &Object) -> Variant {
    object
        .state::<CollisionShape2DState>()
        .and_then(|state| state.shape)
        .map(Variant::Object)
        .unwrap_or(Variant::Nil)
}

fn set_shape(object: &mut Object, value: Variant) {
    let shape = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = object.state_mut::<CollisionShape2DState>() {
        state.shape = shape;
    }
    if let Some(parent) = object.node().and_then(|node| node.parent) {
        mark_dirty(parent);
    }
}

fn get_disabled(object: &Object) -> Variant {
    object
        .state::<CollisionShape2DState>()
        .map(|state| Variant::Bool(state.disabled))
        .unwrap_or(Variant::Nil)
}

fn set_disabled(object: &mut Object, value: Variant) {
    let disabled = value.as_bool();
    if let Some(state) = object.state_mut::<CollisionShape2DState>() {
        state.disabled = disabled;
    }
    if let Some(parent) = object.node().and_then(|node| node.parent) {
        mark_dirty(parent);
    }
}

fn get_one_way(object: &Object) -> Variant {
    object
        .state::<CollisionShape2DState>()
        .map(|state| Variant::Bool(state.one_way_collision))
        .unwrap_or(Variant::Nil)
}

fn set_one_way(object: &mut Object, value: Variant) {
    let one_way = value.as_bool();
    if let Some(state) = object.state_mut::<CollisionShape2DState>() {
        state.one_way_collision = one_way;
    }
    if let Some(parent) = object.node().and_then(|node| node.parent) {
        mark_dirty(parent);
    }
}

fn get_one_way_margin(object: &Object) -> Variant {
    object
        .state::<CollisionShape2DState>()
        .map(|state| Variant::Float(state.one_way_collision_margin as f64))
        .unwrap_or(Variant::Nil)
}

fn set_one_way_margin(object: &mut Object, value: Variant) {
    let margin = value.as_float() as f32;
    if let Some(state) = object.state_mut::<CollisionShape2DState>() {
        state.one_way_collision_margin = margin;
    }
    if let Some(parent) = object.node().and_then(|node| node.parent) {
        mark_dirty(parent);
    }
}

fn get_polygon(object: &Object) -> Variant {
    object
        .state::<CollisionPolygon2DState>()
        .map(|state| Variant::PackedVector2Array(PackedVector2Array::from_slice(&state.polygon)))
        .unwrap_or(Variant::Nil)
}

fn set_polygon(object: &mut Object, value: Variant) {
    if let Variant::PackedVector2Array(points) = value {
        if let Some(state) = object.state_mut::<CollisionPolygon2DState>() {
            state.polygon = points.as_slice().to_vec();
        }
        if let Some(parent) = object.node().and_then(|node| node.parent) {
            mark_dirty(parent);
        }
    }
}

fn get_build_mode(object: &Object) -> Variant {
    object
        .state::<CollisionPolygon2DState>()
        .map(|state| Variant::Int(state.build_mode))
        .unwrap_or(Variant::Nil)
}

fn set_build_mode(object: &mut Object, value: Variant) {
    let mode = value.as_int();
    if let Some(state) = object.state_mut::<CollisionPolygon2DState>() {
        state.build_mode = mode;
    }
    if let Some(parent) = object.node().and_then(|node| node.parent) {
        mark_dirty(parent);
    }
}

// --------------------------------------------------------------------- methods

fn m_move_and_slide(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let delta = args
        .first()
        .map(|value| value.as_float() as f32)
        .unwrap_or(1.0 / 60.0);
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return Ok(Variant::Bool(false));
    };
    let Some(body) = bodot_servers::physics_2d::body_snapshot(rid) else {
        return Ok(Variant::Bool(false));
    };
    let Some(space_rid) = body.space else {
        return Ok(Variant::Bool(false));
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Bool(false));
    };
    let mut state = object.state::<CharacterBody2DState>().cloned().unwrap_or_default();
    if state.velocity.length_squared() <= 1.0e-8 {
        return Ok(Variant::Bool(false));
    }
    let mut transform = global_transform_of(object);
    let mut velocity = state.velocity;
    let mut remaining = velocity * delta;
    state.slide_collisions.clear();
    state.on_floor = false;
    state.on_wall = false;
    state.on_ceiling = false;
    let up = state.up_direction.normalized();
    for _ in 0..4 {
        if remaining.length_squared() < 1.0e-8 {
            break;
        }
        let Some(hit) = bodot_servers::physics_2d::motion::sweep(
            &space,
            &body.shapes,
            transform,
            remaining,
            &[rid],
            &[],
        ) else {
            transform = transform.translated(remaining);
            break;
        };
        transform = transform.translated(remaining * hit.safe);
        if hit.normal.dot(up) > 0.7 {
            state.on_floor = true;
            state.floor_normal = hit.normal;
        } else if hit.normal.dot(up) < -0.7 {
            state.on_ceiling = true;
        } else {
            state.on_wall = true;
        }
        state.slide_collisions.push(SlideCollision {
            normal: hit.normal,
            position: hit.point,
            collider_id: hit.collider_id,
        });
        remaining = (remaining * (1.0 - hit.safe)).slide(hit.normal);
        velocity = velocity.slide(hit.normal);
    }
    physics_server().bodies.with_mut(rid, |body| {
        body.transform = transform;
        body.linear_velocity = velocity;
    });
    set_global_transform(object, transform);
    state.velocity = velocity;
    let collided = !state.slide_collisions.is_empty();
    if let Some(slot) = object.state_mut::<CharacterBody2DState>() {
        *slot = state;
    }
    Ok(Variant::Bool(collided))
}

fn m_move_and_collide(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let motion = match args.first() {
        Some(Variant::Vector2(motion)) => *motion,
        _ => return Ok(Variant::Nil),
    };
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return Ok(Variant::Nil);
    };
    let Some(body) = bodot_servers::physics_2d::body_snapshot(rid) else {
        return Ok(Variant::Nil);
    };
    let Some(space_rid) = body.space else {
        return Ok(Variant::Nil);
    };
    let Some(space) = space_snapshot(space_rid) else {
        return Ok(Variant::Nil);
    };
    let transform = global_transform_of(object);
    let Some(hit) = bodot_servers::physics_2d::motion::sweep(
        &space,
        &body.shapes,
        transform,
        motion,
        &[rid],
        &[],
    ) else {
        return Ok(Variant::Nil);
    };
    let new_transform = transform.translated(motion * hit.safe);
    physics_server()
        .bodies
        .with_mut(rid, |body| body.transform = new_transform);
    set_global_transform(object, new_transform);
    let result = Dictionary::new();
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("position")),
        Variant::Vector2(hit.point),
    );
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("normal")),
        Variant::Vector2(hit.normal),
    );
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("collider_id")),
        Variant::Int(hit.collider_id as i64),
    );
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("travel")),
        Variant::Vector2(motion * hit.safe),
    );
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("remainder")),
        Variant::Vector2(motion * (1.0 - hit.safe)),
    );
    Ok(Variant::Dictionary(result))
}

fn m_is_on_floor(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        object
            .state::<CharacterBody2DState>()
            .map(|state| state.on_floor)
            .unwrap_or(false),
    ))
}

fn m_is_on_wall(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        object
            .state::<CharacterBody2DState>()
            .map(|state| state.on_wall)
            .unwrap_or(false),
    ))
}

fn m_is_on_ceiling(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        object
            .state::<CharacterBody2DState>()
            .map(|state| state.on_ceiling)
            .unwrap_or(false),
    ))
}

fn m_get_slide_collision_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        object
            .state::<CharacterBody2DState>()
            .map(|state| state.slide_collisions.len() as i64)
            .unwrap_or(0),
    ))
}

fn m_get_slide_collision(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args.first().map(|value| value.as_int()).unwrap_or(0).max(0) as usize;
    let Some(collision) = object
        .state::<CharacterBody2DState>()
        .and_then(|state| state.slide_collisions.get(index).cloned())
    else {
        return Ok(Variant::Nil);
    };
    let result = Dictionary::new();
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("normal")),
        Variant::Vector2(collision.normal),
    );
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("position")),
        Variant::Vector2(collision.position),
    );
    result.insert(
        Variant::String(bodot_core::string::GString::from_utf8("collider_id")),
        Variant::Int(collision.collider_id as i64),
    );
    Ok(Variant::Dictionary(result))
}

fn m_area_monitor(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let status = args.first().map(|value| value.as_int()).unwrap_or(0);
    let body_rid = match args.get(4) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    };
    let Some(body) = bodot_servers::physics_2d::body_snapshot(body_rid) else {
        return Ok(Variant::Nil);
    };
    if body.object_id == 0 {
        return Ok(Variant::Nil);
    }
    let signal_name = if status == 0 {
        "body_entered"
    } else {
        "body_exited"
    };
    object
        .emit_signal(signal_name, &[Variant::Object(body.object_id)])
        .ok();
    Ok(Variant::Nil)
}

fn m_area_monitor_area(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let status = args.first().map(|value| value.as_int()).unwrap_or(0);
    let area_rid = match args.get(4) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    };
    let Some(area) = bodot_servers::physics_2d::area_snapshot(area_rid) else {
        return Ok(Variant::Nil);
    };
    if area.object_id == 0 {
        return Ok(Variant::Nil);
    }
    let signal_name = if status == 0 {
        "area_entered"
    } else {
        "area_exited"
    };
    object
        .emit_signal(signal_name, &[Variant::Object(area.object_id)])
        .ok();
    Ok(Variant::Nil)
}

fn m_get_contact_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = object
        .state::<CollisionObject2DState>()
        .and_then(|state| state.rid)
    else {
        return Ok(Variant::Int(0));
    };
    Ok(Variant::Int(
        bodot_servers::physics_2d::body_snapshot(rid)
            .map(|body| body.contacts.len() as i64)
            .unwrap_or(0),
    ))
}

// ------------------------------------------------------------------ register

fn property(name: &str, type_: VariantType, get: fn(&Object) -> Variant, set: fn(&mut Object, Variant), default: Variant) -> PropertyDef {
    PropertyDef {
        info: PropertyInfo::new(name, type_),
        getter: Some(get),
        setter: Some(set),
        default: Some(default),
    }
}

/// Registers the 2D physics node classes (idempotent).
pub fn init_physics_2d_node_classes() {
    crate::node::init_node_classes();
    init_shape_2d_classes();
    if class_db().class_exists("CollisionObject2D") {
        return;
    }
    register_class(
        ClassInfo::new("CollisionObject2D", Some("Node2D"))
            .abstract_class()
            .constructor(|| Box::new(CollisionObject2DState::default()))
            .notification_handler(collision_object_notification)
            .property(property(
                "collision_layer",
                VariantType::Int,
                get_layer,
                set_layer,
                Variant::Int(1),
            ))
            .property(property(
                "collision_mask",
                VariantType::Int,
                get_mask,
                set_mask,
                Variant::Int(1),
            ))
            .property(property(
                "collision_priority",
                VariantType::Float,
                get_priority,
                set_priority,
                Variant::Float(1.0),
            )),
    )
    .unwrap();
    register_class(
        ClassInfo::new("PhysicsBody2D", Some("CollisionObject2D"))
            .abstract_class()
            .constructor(|| Box::new(())),
    )
    .unwrap();
    register_class(
        ClassInfo::new("StaticBody2D", Some("PhysicsBody2D"))
            .constructor(|| Box::new(StaticBody2DState::default()))
            .notification_handler(static_body_notification)
            .property(property(
                "constant_linear_velocity",
                VariantType::Vector2,
                get_constant_linear_velocity,
                set_constant_linear_velocity,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(property(
                "constant_angular_velocity",
                VariantType::Float,
                get_constant_angular_velocity,
                set_constant_angular_velocity,
                Variant::Float(0.0),
            )),
    )
    .unwrap();
    register_class(
        ClassInfo::new("RigidBody2D", Some("PhysicsBody2D"))
            .constructor(|| Box::new(RigidBody2DState::default()))
            .notification_handler(rigid_body_notification)
            .property(property("mass", VariantType::Float, get_mass, set_mass, Variant::Float(1.0)))
            .property(property(
                "gravity_scale",
                VariantType::Float,
                get_gravity_scale,
                set_gravity_scale,
                Variant::Float(1.0),
            ))
            .property(property(
                "linear_velocity",
                VariantType::Vector2,
                get_linear_velocity,
                set_linear_velocity,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(property(
                "angular_velocity",
                VariantType::Float,
                get_angular_velocity,
                set_angular_velocity,
                Variant::Float(0.0),
            ))
            .property(property(
                "linear_damp",
                VariantType::Float,
                get_linear_damp,
                set_linear_damp,
                Variant::Float(0.0),
            ))
            .property(property(
                "angular_damp",
                VariantType::Float,
                get_angular_damp,
                set_angular_damp,
                Variant::Float(0.0),
            ))
            .property(property(
                "freeze",
                VariantType::Bool,
                get_freeze,
                set_freeze,
                Variant::Bool(false),
            ))
            .property(property(
                "freeze_mode",
                VariantType::Int,
                get_freeze_mode,
                set_freeze_mode,
                Variant::Int(0),
            ))
            .property(property(
                "can_sleep",
                VariantType::Bool,
                get_can_sleep,
                set_can_sleep,
                Variant::Bool(true),
            ))
            .property(property(
                "sleeping",
                VariantType::Bool,
                get_sleeping,
                set_sleeping,
                Variant::Bool(false),
            ))
            .property(property(
                "lock_rotation",
                VariantType::Bool,
                get_lock_rotation,
                set_lock_rotation,
                Variant::Bool(false),
            ))
            .property(property(
                "contact_monitor",
                VariantType::Bool,
                get_contact_monitor,
                set_contact_monitor,
                Variant::Bool(false),
            ))
            .property(property(
                "max_contacts_reported",
                VariantType::Int,
                get_max_contacts_reported,
                set_max_contacts_reported,
                Variant::Int(0),
            ))
            .property(property(
                "continuous_cd",
                VariantType::Int,
                get_continuous_cd,
                set_continuous_cd,
                Variant::Int(0),
            ))
            .method(method("get_contact_count", &[], VariantType::Int, m_get_contact_count))
            .signal(signal("body_entered", &[("body", VariantType::Object)]))
            .signal(signal("body_exited", &[("body", VariantType::Object)]))
            .signal(signal("body_shape_entered", &[("body_rid", VariantType::Rid), ("body", VariantType::Object), ("body_shape_index", VariantType::Int), ("local_shape_index", VariantType::Int)]))
            .signal(signal("body_shape_exited", &[("body_rid", VariantType::Rid), ("body", VariantType::Object), ("body_shape_index", VariantType::Int), ("local_shape_index", VariantType::Int)])),
    )
    .unwrap();
    register_class(
        ClassInfo::new("CharacterBody2D", Some("PhysicsBody2D"))
            .constructor(|| Box::new(CharacterBody2DState::default()))
            .notification_handler(character_body_notification)
            .property(property(
                "velocity",
                VariantType::Vector2,
                get_velocity,
                set_velocity,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(property(
                "up_direction",
                VariantType::Vector2,
                get_up_direction,
                set_up_direction,
                Variant::Vector2(Vector2::new(0.0, -1.0)),
            ))
            .method(method("move_and_slide", &[], VariantType::Bool, m_move_and_slide))
            .method(method(
                "move_and_collide",
                &[("motion", VariantType::Vector2)],
                VariantType::Nil,
                m_move_and_collide,
            ))
            .method(method("is_on_floor", &[], VariantType::Bool, m_is_on_floor))
            .method(method("is_on_wall", &[], VariantType::Bool, m_is_on_wall))
            .method(method("is_on_ceiling", &[], VariantType::Bool, m_is_on_ceiling))
            .method(method(
                "get_slide_collision_count",
                &[],
                VariantType::Int,
                m_get_slide_collision_count,
            ))
            .method(method(
                "get_slide_collision",
                &[("slide_idx", VariantType::Int)],
                VariantType::Nil,
                m_get_slide_collision,
            )),
    )
    .unwrap();
    register_class(
        ClassInfo::new("Area2D", Some("CollisionObject2D"))
            .constructor(|| Box::new(Area2DState::default()))
            .notification_handler(area_notification)
            .property(property(
                "gravity_space_override",
                VariantType::Int,
                get_gravity_space_override,
                set_gravity_space_override,
                Variant::Int(SPACE_OVERRIDE_DISABLED),
            ))
            .property(property(
                "gravity_point",
                VariantType::Bool,
                get_gravity_point,
                set_gravity_point,
                Variant::Bool(false),
            ))
            .property(property(
                "gravity_point_center",
                VariantType::Vector2,
                get_gravity_point_center,
                set_gravity_point_center,
                Variant::Vector2(Vector2::ZERO),
            ))
            .property(property(
                "gravity_direction",
                VariantType::Vector2,
                get_gravity_direction,
                set_gravity_direction,
                Variant::Vector2(Vector2::new(0.0, 1.0)),
            ))
            .property(property(
                "gravity",
                VariantType::Float,
                get_gravity,
                set_gravity,
                Variant::Float(980.0),
            ))
            .property(property(
                "linear_damp",
                VariantType::Float,
                get_area_linear_damp,
                set_area_linear_damp,
                Variant::Float(0.1),
            ))
            .property(property(
                "angular_damp",
                VariantType::Float,
                get_area_angular_damp,
                set_area_angular_damp,
                Variant::Float(1.0),
            ))
            .property(property(
                "monitoring",
                VariantType::Bool,
                get_monitoring,
                set_monitoring,
                Variant::Bool(true),
            ))
            .property(property(
                "monitorable",
                VariantType::Bool,
                get_monitorable,
                set_monitorable,
                Variant::Bool(true),
            ))
            .method(method(
                "_area_monitor",
                &[
                    ("status", VariantType::Int),
                    ("area_id", VariantType::Int),
                    ("area_shape", VariantType::Int),
                    ("body_shape", VariantType::Int),
                    ("body", VariantType::Rid),
                ],
                VariantType::Nil,
                m_area_monitor,
            ))
            .method(method(
                "_area_monitor_area",
                &[
                    ("status", VariantType::Int),
                    ("area_id", VariantType::Int),
                    ("area_shape", VariantType::Int),
                    ("other_shape", VariantType::Int),
                    ("area", VariantType::Rid),
                ],
                VariantType::Nil,
                m_area_monitor_area,
            ))
            .signal(signal("body_entered", &[("body", VariantType::Object)]))
            .signal(signal("body_exited", &[("body", VariantType::Object)]))
            .signal(signal("area_entered", &[("area", VariantType::Object)]))
            .signal(signal("area_exited", &[("area", VariantType::Object)]))
            .signal(signal("body_shape_entered", &[("body_rid", VariantType::Rid), ("body", VariantType::Object), ("body_shape_index", VariantType::Int), ("local_shape_index", VariantType::Int)]))
            .signal(signal("body_shape_exited", &[("body_rid", VariantType::Rid), ("body", VariantType::Object), ("body_shape_index", VariantType::Int), ("local_shape_index", VariantType::Int)])),
    )
    .unwrap();
    register_class(
        ClassInfo::new("CollisionShape2D", Some("Node2D"))
            .constructor(|| Box::new(CollisionShape2DState::default()))
            .notification_handler(shape_notification)
            .property(property("shape", VariantType::Object, get_shape, set_shape, Variant::Nil))
            .property(property(
                "disabled",
                VariantType::Bool,
                get_disabled,
                set_disabled,
                Variant::Bool(false),
            ))
            .property(property(
                "one_way_collision",
                VariantType::Bool,
                get_one_way,
                set_one_way,
                Variant::Bool(false),
            ))
            .property(property(
                "one_way_collision_margin",
                VariantType::Float,
                get_one_way_margin,
                set_one_way_margin,
                Variant::Float(1.0),
            )),
    )
    .unwrap();
    register_class(
        ClassInfo::new("CollisionPolygon2D", Some("Node2D"))
            .constructor(|| Box::new(CollisionPolygon2DState::default()))
            .notification_handler(shape_notification)
            .property(property(
                "polygon",
                VariantType::PackedVector2Array,
                get_polygon,
                set_polygon,
                Variant::PackedVector2Array(PackedVector2Array::new()),
            ))
            .property(property(
                "build_mode",
                VariantType::Int,
                get_build_mode,
                set_build_mode,
                Variant::Int(0),
            )),
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    static ENTERED: AtomicI64 = AtomicI64::new(0);

    fn setup() -> (std::sync::MutexGuard<'static, ()>, bodot_core::object::ObjectHandle) {
        let guard = crate::test_serial();
        init_physics_2d_node_classes();
        bodot_servers::physics_2d::reset_physics_server();
        (guard, crate::scene_tree::create_scene_tree().unwrap())
    }

    fn root_of(tree: &bodot_core::object::ObjectHandle) -> bodot_core::object::ObjectHandle {
        let id = tree
            .lock()
            .unwrap()
            .state::<crate::SceneTreeState>()
            .unwrap()
            .root;
        handle_of(id).unwrap()
    }

    fn attach(parent: &bodot_core::object::ObjectHandle, child: &bodot_core::object::ObjectHandle) {
        let mut parent_object = parent.lock().unwrap();
        crate::node::attach_child(&mut parent_object, child).unwrap();
    }

    fn make(class: &str, name: &str) -> bodot_core::object::ObjectHandle {
        crate::node::make_node(class, name).unwrap()
    }

    fn shape(class: &str, property: &str, value: Variant) -> bodot_core::object::ObjectHandle {
        let shape = bodot_core::object::Object::new(class).unwrap();
        {
            let mut shape = shape.lock().unwrap();
            shape.set(property, value);
        }
        shape
    }

    fn add_shape(
        parent: &bodot_core::object::ObjectHandle,
        name: &str,
        shape: &bodot_core::object::ObjectHandle,
        position: Vector2,
    ) -> bodot_core::object::ObjectHandle {
        let node = make("CollisionShape2D", name);
        {
            let mut node_object = node.lock().unwrap();
            node_object.set("shape", Variant::Object(shape.lock().unwrap().get_instance_id().get_id()));
            if let Some(state) = node_object.state_mut::<Node2DState>() {
                state.transform = Transform2D::new(0.0, position);
            }
        }
        attach(parent, &node);
        node
    }

    fn tick(tree: &bodot_core::object::ObjectHandle, frames: i64) {
        for _ in 0..frames {
            let mut tree_object = tree.lock().unwrap();
            crate::scene_tree::tick(&mut tree_object, 1.0 / 60.0, true).unwrap();
        }
    }

    fn node_position(node: &bodot_core::object::ObjectHandle) -> Vector2 {
        node.lock()
            .unwrap()
            .state::<Node2DState>()
            .map(|state| state.transform.get_origin())
            .unwrap_or(Vector2::ZERO)
    }

    #[test]
    fn rigid_body_falls_onto_a_static_floor() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        let floor = make("StaticBody2D", "Floor");
        {
            let mut floor_object = floor.lock().unwrap();
            if let Some(state) = floor_object.state_mut::<Node2DState>() {
                state.transform = Transform2D::new(0.0, Vector2::new(0.0, 200.0));
            }
        }
        attach(&root, &floor);
        add_shape(
            &floor,
            "FloorShape",
            &shape("RectangleShape2D", "size", Variant::Vector2(Vector2::new(400.0, 20.0))),
            Vector2::ZERO,
        );
        let ball = make("RigidBody2D", "Ball");
        attach(&root, &ball);
        add_shape(
            &ball,
            "BallShape",
            &shape("CircleShape2D", "radius", Variant::Float(10.0)),
            Vector2::ZERO,
        );
        tick(&tree, 90);
        let position = node_position(&ball);
        assert!(
            (position.y - 180.0).abs() < 3.0 && position.x.abs() < 3.0,
            "ball rested at {position:?}"
        );
    }

    #[test]
    fn area_reports_body_entered() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        let area = make("Area2D", "Area");
        attach(&root, &area);
        add_shape(
            &area,
            "AreaShape",
            &shape("RectangleShape2D", "size", Variant::Vector2(Vector2::new(100.0, 100.0))),
            Vector2::ZERO,
        );
        ENTERED.store(0, Ordering::SeqCst);
        {
            let area_object = area.lock().unwrap();
            area_object
                .connect(
                    "body_entered",
                    Callable::custom(|_args| {
                        ENTERED.fetch_add(1, Ordering::SeqCst);
                        Variant::Nil
                    }),
                )
                .unwrap();
        }
        let body = make("StaticBody2D", "Body");
        attach(&root, &body);
        add_shape(
            &body,
            "BodyShape",
            &shape("RectangleShape2D", "size", Variant::Vector2(Vector2::new(10.0, 10.0))),
            Vector2::ZERO,
        );
        tick(&tree, 3);
        assert!(ENTERED.load(Ordering::SeqCst) > 0, "body_entered was not emitted");
    }

    #[test]
    fn character_body_stops_at_a_wall() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        let wall = make("StaticBody2D", "Wall");
        {
            let mut wall_object = wall.lock().unwrap();
            if let Some(state) = wall_object.state_mut::<Node2DState>() {
                state.transform = Transform2D::new(0.0, Vector2::new(100.0, 0.0));
            }
        }
        attach(&root, &wall);
        add_shape(
            &wall,
            "WallShape",
            &shape("RectangleShape2D", "size", Variant::Vector2(Vector2::new(20.0, 200.0))),
            Vector2::ZERO,
        );
        let player = make("CharacterBody2D", "Player");
        attach(&root, &player);
        add_shape(
            &player,
            "PlayerShape",
            &shape("RectangleShape2D", "size", Variant::Vector2(Vector2::new(20.0, 20.0))),
            Vector2::ZERO,
        );
        tick(&tree, 1);
        {
            let mut player_object = player.lock().unwrap();
            player_object.set("velocity", Variant::Vector2(Vector2::new(200.0, 0.0)));
            for _ in 0..60 {
                player_object.call("move_and_slide", &[]).unwrap();
            }
        }
        let position = node_position(&player);
        assert!(position.x < 85.0, "player passed the wall: {position:?}");
        assert!(position.x > 60.0, "player stopped too early: {position:?}");
        let on_wall = player.lock().unwrap().call("is_on_wall", &[]).unwrap();
        assert_eq!(on_wall, Variant::Bool(true));
    }

    #[test]
    fn collision_polygon_builds_a_shape_on_its_parent() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        let body = make("StaticBody2D", "Body");
        attach(&root, &body);
        let polygon = make("CollisionPolygon2D", "Polygon");
        {
            let mut polygon_object = polygon.lock().unwrap();
            polygon_object.set(
                "polygon",
                Variant::PackedVector2Array(PackedVector2Array::from_slice(&[
                    Vector2::new(-50.0, -50.0),
                    Vector2::new(50.0, -50.0),
                    Vector2::new(50.0, 50.0),
                    Vector2::new(-50.0, 50.0),
                ])),
            );
        }
        attach(&body, &polygon);
        tick(&tree, 1);
        let rid = body
            .lock()
            .unwrap()
            .state::<CollisionObject2DState>()
            .and_then(|state| state.rid)
            .expect("body rid");
        let snapshot = bodot_servers::physics_2d::body_snapshot(rid).unwrap();
        assert_eq!(snapshot.shapes.len(), 1);
    }

    #[test]
    fn leaving_the_tree_frees_the_body() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        let body = make("StaticBody2D", "Body");
        attach(&root, &body);
        let rid = body
            .lock()
            .unwrap()
            .state::<CollisionObject2DState>()
            .and_then(|state| state.rid)
            .expect("body rid");
        assert!(bodot_servers::physics_2d::body_snapshot(rid).is_some());
        {
            let mut root_object = root.lock().unwrap();
            crate::node::remove_child_handle(&mut root_object, &body);
        }
        assert!(bodot_servers::physics_2d::body_snapshot(rid).is_none());
    }
}
