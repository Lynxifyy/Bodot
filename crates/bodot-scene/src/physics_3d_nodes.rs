//! 3D physics nodes on top of `PhysicsServer3D`.

use crate::node::{
    handle_of, NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE, NOTIFICATION_PHYSICS_PROCESS,
    NOTIFICATION_READY,
};
use bodot_core::object::NodeData;
use crate::node_3d::Node3DState;
use bodot_core::math::{Transform3D, Vector3};
use bodot_core::object::{
    class_db, method, property, register_class, signal, ClassInfo, Object,
};
use bodot_core::rid::Rid;
use bodot_core::variant::{Dictionary, Variant, VariantType};
use bodot_servers::physics_3d::body_mode;
use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct CollisionObject3DState {
    pub rid: Option<Rid>,
    pub layer: u32,
    pub mask: u32,
    pub priority: f32,
    pub placed: bool,
}

impl Default for CollisionObject3DState {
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

#[derive(Clone, Debug, Default)]
pub struct StaticBody3DState {
    pub constant_linear_velocity: Vector3,
    pub constant_angular_velocity: Vector3,
}

#[derive(Clone, Debug)]
pub struct RigidBody3DState {
    pub linear_velocity: Vector3,
    pub angular_velocity: Vector3,
    pub freeze: bool,
    pub can_sleep: bool,
    pub sleeping: bool,
    pub lock_rotation: bool,
}

impl Default for RigidBody3DState {
    fn default() -> Self {
        Self {
            linear_velocity: Vector3::ZERO,
            angular_velocity: Vector3::ZERO,
            freeze: false,
            can_sleep: true,
            sleeping: false,
            lock_rotation: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SlideCollision3D {
    pub normal: Vector3,
    pub position: Vector3,
    pub collider: Rid,
    pub travel: Vector3,
    pub remainder: Vector3,
}

#[derive(Clone, Debug)]
pub struct CharacterBody3DState {
    pub velocity: Vector3,
    pub up_direction: Vector3,
    pub on_floor: bool,
    pub on_wall: bool,
    pub on_ceiling: bool,
    pub collisions: Vec<SlideCollision3D>,
}

impl Default for CharacterBody3DState {
    fn default() -> Self {
        Self {
            velocity: Vector3::ZERO,
            up_direction: Vector3::new(0.0, 1.0, 0.0),
            on_floor: false,
            on_wall: false,
            on_ceiling: false,
            collisions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Area3DState {
    pub monitoring: bool,
    pub monitorable: bool,
    pub gravity_override_mode: i64,
    pub gravity: f32,
    pub gravity_vector: Vector3,
    pub gravity_point: bool,
    pub priority: f32,
}

impl Default for Area3DState {
    fn default() -> Self {
        Self {
            monitoring: true,
            monitorable: true,
            gravity_override_mode: 0,
            gravity: 9.8,
            gravity_vector: Vector3::new(0.0, -1.0, 0.0),
            gravity_point: false,
            priority: 0.0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CollisionShape3DState {
    pub shape: Option<Rid>,
    pub shape_object: Option<u64>,
    pub disabled: bool,
}

fn dirty_set() -> &'static Mutex<BTreeSet<u64>> {
    static DIRTY: OnceLock<Mutex<BTreeSet<u64>>> = OnceLock::new();
    DIRTY.get_or_init(|| Mutex::new(BTreeSet::new()))
}

fn mark_dirty(id: u64) {
    dirty_set()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id);
}

fn server_call(name: &str, args: &[Variant]) -> Variant {
    use bodot_servers::physics_3d::api;
    let rid = |index: usize| match args.get(index) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    };
    let transform = |index: usize| match args.get(index) {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => Transform3D::IDENTITY,
    };
    let vector = |index: usize| match args.get(index) {
        Some(Variant::Vector3(vector)) => *vector,
        _ => Vector3::ZERO,
    };
    let int = |index: usize| match args.get(index) {
        Some(Variant::Int(value)) => *value,
        _ => 0,
    };
    let boolean = |index: usize| match args.get(index) {
        Some(Variant::Bool(value)) => *value,
        _ => false,
    };
    match name {
        "body_set_transform" => {
            api::body_set_transform(rid(0), transform(1));
            Variant::Nil
        }
        "body_get_state" => match int(1) {
            0 => Variant::Transform3D(api::body_get_transform(rid(0))),
            1 => Variant::Vector3(api::body_get_linear_velocity(rid(0))),
            2 => Variant::Vector3(api::body_get_angular_velocity(rid(0))),
            _ => Variant::Bool(api::body_is_sleeping(rid(0))),
        },
        "body_set_state" => {
            match int(1) {
                0 => api::body_set_transform(rid(0), transform(2)),
                1 => api::body_set_linear_velocity(rid(0), vector(2)),
                2 => api::body_set_angular_velocity(rid(0), vector(2)),
                _ => api::body_set_sleeping(rid(0), boolean(2)),
            }
            Variant::Nil
        }
        "body_set_mode" => {
            api::body_set_mode(rid(0), int(1));
            Variant::Nil
        }
        "body_set_collision_layer" => {
            api::body_set_collision_layer(rid(0), int(1) as u32);
            Variant::Nil
        }
        "body_set_collision_mask" => {
            api::body_set_collision_mask(rid(0), int(1) as u32);
            Variant::Nil
        }
        "body_attach_object_instance_id" => {
            api::body_set_object_id(rid(0), int(1) as u64);
            Variant::Nil
        }
        "body_clear_shapes" => {
            api::body_clear_shapes(rid(0));
            Variant::Nil
        }
        "body_add_shape" => {
            api::body_add_shape(rid(0), rid(1), transform(2));
            Variant::Nil
        }
        "body_free" => {
            api::body_free(rid(0));
            Variant::Nil
        }
        "area_set_transform" => {
            api::area_set_transform(rid(0), transform(1));
            Variant::Nil
        }
        "area_attach_object_instance_id" => {
            api::area_set_object_id(rid(0), int(1) as u64);
            Variant::Nil
        }
        "area_set_monitorable" => {
            api::area_set_monitorable(rid(0), boolean(1));
            Variant::Nil
        }
        "area_set_param" => {
            if int(1) == 2 {
                api::area_set_gravity_vector(rid(0), vector(2));
            } else if let Some(Variant::Float(value)) = args.get(2) {
                api::area_set_param(rid(0), int(1), *value as f32);
            }
            Variant::Nil
        }
        "area_clear_shapes" => {
            api::area_clear_shapes(rid(0));
            Variant::Nil
        }
        "area_add_shape" => {
            api::area_add_shape(rid(0), rid(1), transform(2));
            Variant::Nil
        }
        "area_free" => {
            api::area_free(rid(0));
            Variant::Nil
        }
        _ => Variant::Nil,
    }
}

fn node_data(object: &Object) -> Option<&NodeData> {
    object.node()
}

fn local_transform(object: &Object) -> Transform3D {
    object
        .state::<Node3DState>()
        .map(|state| state.transform)
        .unwrap_or(Transform3D::IDENTITY)
}

fn parent_global_transform(object: &Object) -> Transform3D {
    let mut chain = Vec::new();
    let mut cursor = node_data(object).and_then(|node| node.parent);
    while let Some(id) = cursor {
        let Some(parent) = handle_of(id) else { break };
        let parent_obj = parent.lock().unwrap_or_else(|e| e.into_inner());
        match parent_obj.state::<Node3DState>() {
            Some(state) => chain.push(state.transform),
            None => break,
        }
        cursor = parent_obj.node().and_then(|node| node.parent);
    }
    let mut result = Transform3D::IDENTITY;
    for transform in chain.into_iter().rev() {
        result = result * transform;
    }
    result
}

/// Composes every `Node3D` ancestor with this node's local transform.
pub fn global_transform_3d(object: &Object) -> Transform3D {
    parent_global_transform(object) * local_transform(object)
}

fn set_global_transform_3d(object: &mut Object, global: Transform3D) {
    let local = parent_global_transform(object).affine_inverse() * global;
    if let Some(state) = object.state_mut::<Node3DState>() {
        state.transform = local;
        state.euler_valid = false;
    }
}

pub(crate) fn collision_state(object: &Object) -> Option<&CollisionObject3DState> {
    object.state::<CollisionObject3DState>()
}

fn tree_space() -> Rid {
    crate::scene_tree::default_3d_space()
}

fn is_area(object: &Object) -> bool {
    object.is_class("Area3D")
}

fn body_mode_for(object: &Object) -> i64 {
    if object.is_class("StaticBody3D") {
        body_mode::STATIC
    } else if object.is_class("CharacterBody3D") {
        body_mode::KINEMATIC
    } else {
        body_mode::RIGID
    }
}

fn enter_collision_object(object: &mut Object) {
    if collision_state(object).and_then(|state| state.rid).is_some() {
        return;
    }
    let layer = collision_state(object).map(|state| state.layer).unwrap_or(1);
    let mask = collision_state(object).map(|state| state.mask).unwrap_or(1);
    // Entering the tree happens with the new parent locked, so only the local
    // transform may be read here; ancestors are composed by the physics tick.
    let transform = local_transform(object);
    let is_area = is_area(object);
    let space = tree_space();
    let rid = if is_area {
        bodot_servers::physics_3d::api::area_create(space)
    } else {
        bodot_servers::physics_3d::api::body_create(space, body_mode_for(object))
    };
    let instance_id = object.get_instance_id().get_id();
    if is_area {
        server_call(
            "area_set_transform",
            &[Variant::Rid(rid), Variant::Transform3D(transform)],
        );
        server_call(
            "area_attach_object_instance_id",
            &[Variant::Rid(rid), Variant::Int(instance_id as i64)],
        );
        let (monitoring, monitorable) = object
            .state::<Area3DState>()
            .map(|state| (state.monitoring, state.monitorable))
            .unwrap_or((true, true));
        server_call(
            "area_set_monitorable",
            &[Variant::Rid(rid), Variant::Bool(monitorable)],
        );
        bodot_servers::physics_3d::api::area_set_monitor_callbacks(rid, instance_id, monitoring);
    } else {
        server_call(
            "body_set_transform",
            &[Variant::Rid(rid), Variant::Transform3D(transform)],
        );
        server_call(
            "body_set_collision_layer",
            &[Variant::Rid(rid), Variant::Int(layer as i64)],
        );
        server_call(
            "body_set_collision_mask",
            &[Variant::Rid(rid), Variant::Int(mask as i64)],
        );
        server_call(
            "body_attach_object_instance_id",
            &[Variant::Rid(rid), Variant::Int(instance_id as i64)],
        );
        if let Some(rigid) = object.state::<RigidBody3DState>() {
            server_call(
                "body_set_state",
                &[Variant::Rid(rid), Variant::Int(1), Variant::Vector3(rigid.linear_velocity)],
            );
            server_call(
                "body_set_state",
                &[Variant::Rid(rid), Variant::Int(2), Variant::Vector3(rigid.angular_velocity)],
            );
        }
    }
    if let Some(state) = object.state_mut::<CollisionObject3DState>() {
        state.rid = Some(rid);
        state.placed = true;
    }
    mark_dirty(instance_id);
}

fn exit_collision_object(object: &mut Object) {
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return;
    };
    let is_area = is_area(object);
    server_call(
        if is_area { "area_free" } else { "body_free" },
        &[Variant::Rid(rid)],
    );
    if let Some(state) = object.state_mut::<CollisionObject3DState>() {
        state.rid = None;
        state.placed = false;
    }
}

/// Rebuilds the server shape list of one collision object from its
/// `CollisionShape3D` children.
fn rebuild_shapes(object: &mut Object) {
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return;
    };
    let is_area = is_area(object);
    let mut instances: Vec<(Rid, Transform3D, bool)> = Vec::new();
    let children: Vec<u64> = node_data(object)
        .map(|node| node.children.clone())
        .unwrap_or_default();
    for child_id in children {
        let Some(child) = handle_of(child_id) else {
            continue;
        };
        let child = child.lock().unwrap_or_else(|e| e.into_inner());
        if !child.is_class("CollisionShape3D") {
            continue;
        }
        let Some(state) = child.state::<CollisionShape3DState>() else {
            continue;
        };
        let Some(shape_id) = state.shape_object else {
            continue;
        };
        let disabled = state.disabled;
        let shape = bodot_core::object::ObjectDb::get(
            bodot_core::object::ObjectId::from_raw(shape_id),
        )
        .map(|handle| {
            let mut shape_object = handle.lock().unwrap_or_else(|e| e.into_inner());
            crate::shape_3d::rid_of(&mut shape_object)
        });
        let Some(shape) = shape else {
            continue;
        };
        // A `CollisionShape3D` child transform is already expressed in body space.
        let transform = local_transform(&child);
        instances.push((shape, transform, disabled));
    }
    server_call(
        if is_area { "area_clear_shapes" } else { "body_clear_shapes" },
        &[Variant::Rid(rid)],
    );
    for (shape, transform, disabled) in instances {
        if disabled {
            continue;
        }
        server_call(
            if is_area { "area_add_shape" } else { "body_add_shape" },
            &[Variant::Rid(rid), Variant::Rid(shape), Variant::Transform3D(transform)],
        );
    }
}

/// Rebuilds every collision object marked dirty since the last physics tick.
pub fn flush_dirty_shapes_3d() {
    let ids: Vec<u64> = dirty_set()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .copied()
        .collect();
    dirty_set()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    for id in ids {
        let Some(handle) = handle_of(id) else { continue };
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        rebuild_shapes(&mut object);
    }
}

fn collision_object_notification(object: &mut Object, what: i32) {
    match what {
        NOTIFICATION_ENTER_TREE => enter_collision_object(object),
        NOTIFICATION_EXIT_TREE => exit_collision_object(object),
        NOTIFICATION_PHYSICS_PROCESS => {
            let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
                return;
            };
            let transform = global_transform_3d(object);
            if object.is_class("Area3D") {
                server_call(
                    "area_set_transform",
                    &[Variant::Rid(rid), Variant::Transform3D(transform)],
                );
            } else if object.is_class("StaticBody3D") {
                server_call(
                    "body_set_transform",
                    &[Variant::Rid(rid), Variant::Transform3D(transform)],
                );
            }
        }
        _ => {}
    }
}

fn rigid_body_notification(object: &mut Object, what: i32) {
    collision_object_notification(object, what);
    if what != NOTIFICATION_PHYSICS_PROCESS {
        return;
    }
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return;
    };
    let frozen = object
        .state::<RigidBody3DState>()
        .map(|state| state.freeze)
        .unwrap_or(false);
    if frozen {
        return;
    }
    let transform = match server_call("body_get_state", &[Variant::Rid(rid), Variant::Int(0)]) {
        Variant::Transform3D(transform) => transform,
        _ => return,
    };
    let linear = match server_call("body_get_state", &[Variant::Rid(rid), Variant::Int(1)]) {
        Variant::Vector3(velocity) => velocity,
        _ => Vector3::ZERO,
    };
    let angular = match server_call("body_get_state", &[Variant::Rid(rid), Variant::Int(2)]) {
        Variant::Vector3(velocity) => velocity,
        _ => Vector3::ZERO,
    };
    let sleeping = matches!(
        server_call("body_get_state", &[Variant::Rid(rid), Variant::Int(3)]),
        Variant::Bool(true)
    );
    set_global_transform_3d(object, transform);
    if let Some(state) = object.state_mut::<RigidBody3DState>() {
        state.linear_velocity = linear;
        state.angular_velocity = angular;
        state.sleeping = sleeping;
    }
}

fn character_body_notification(object: &mut Object, what: i32) {
    collision_object_notification(object, what);
    if what != NOTIFICATION_PHYSICS_PROCESS {
        return;
    }
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return;
    };
    let transform = global_transform_3d(object);
    server_call(
        "body_set_transform",
        &[Variant::Rid(rid), Variant::Transform3D(transform)],
    );
}

fn area_notification(object: &mut Object, what: i32) {
    collision_object_notification(object, what);
    if what != NOTIFICATION_PHYSICS_PROCESS {
        return;
    }
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return;
    };
    let Some(state) = object.state::<Area3DState>() else {
        return;
    };
    let (mode, gravity, vector, point, priority) = (
        state.gravity_override_mode,
        state.gravity,
        state.gravity_vector,
        state.gravity_point,
        state.priority,
    );
    for (param, value) in [
        (0, Variant::Float(mode as f64)),
        (1, Variant::Float(gravity as f64)),
        (2, Variant::Vector3(vector)),
        (3, Variant::Bool(point)),
        (6, Variant::Float(priority as f64)),
    ] {
        server_call(
            "area_set_param",
            &[Variant::Rid(rid), Variant::Int(param), value],
        );
    }
}

fn collision_shape_notification(object: &mut Object, what: i32) {
    if matches!(
        what,
        NOTIFICATION_ENTER_TREE | NOTIFICATION_EXIT_TREE | NOTIFICATION_READY
    ) {
        if let Some(parent) = node_data(object).and_then(|node| node.parent) {
            mark_dirty(parent);
        }
    }
}

// ------------------------------------------------------------------ movement

fn sweep_body(
    rid: Rid,
    from: Transform3D,
    motion: Vector3,
    exclude: &[Rid],
) -> Option<bodot_servers::physics_3d::collide::SweepHit3D> {
    let mut probe = bodot_servers::physics_3d::body_snapshot(rid)?;
    let space = probe.space.and_then(bodot_servers::physics_3d::space_snapshot)?;
    probe.transform = from;
    let bodies = bodot_servers::physics_3d::space_body_list(&space);
    bodot_servers::physics_3d::collide::sweep(&probe, motion, &bodies, exclude)
}

fn slide_collision_dictionary(collision: &SlideCollision3D) -> Dictionary {
    let dict = Dictionary::new();
    let key = |name: &str| Variant::String(bodot_core::string::GString::from_utf8(name));
    dict.insert(key("normal"), Variant::Vector3(collision.normal));
    dict.insert(key("position"), Variant::Vector3(collision.position));
    dict.insert(key("collider_id"), Variant::Int(0));
    dict.insert(key("rid"), Variant::Rid(collision.collider));
    dict.insert(key("travel"), Variant::Vector3(collision.travel));
    dict.insert(key("remainder"), Variant::Vector3(collision.remainder));
    dict
}

fn m_move_and_slide(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let delta = args
        .first()
        .map(|value| value.as_float() as f32)
        .unwrap_or(1.0 / 60.0);
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return Ok(Variant::Nil);
    };
    let (mut velocity, up) = object
        .state::<CharacterBody3DState>()
        .map(|state| (state.velocity, state.up_direction))
        .unwrap_or((Vector3::ZERO, Vector3::new(0.0, 1.0, 0.0)));
    let mut transform = global_transform_3d(object);
    let mut collisions = Vec::new();
    let (mut on_floor, mut on_wall, mut on_ceiling) = (false, false, false);
    for _ in 0..4 {
        let motion = velocity * delta;
        if motion.length_squared() < 1.0e-8 {
            break;
        }
        let Some(hit) = sweep_body(rid, transform, motion, &[rid]) else {
            transform.origin += motion;
            break;
        };
        let (safe, normal, position, collider) = (hit.safe, hit.normal, hit.point, hit.collider);
        transform.origin += motion * safe;
        let remainder = motion * (1.0 - safe);
        collisions.push(SlideCollision3D {
            normal,
            position,
            collider,
            travel: motion * safe,
            remainder,
        });
        let into = velocity.dot(normal);
        if into < 0.0 {
            velocity -= normal * into;
        }
        if normal.dot(up) > 0.7 {
            on_floor = true;
        } else if normal.dot(up) < -0.7 {
            on_ceiling = true;
        } else {
            on_wall = true;
        }
        if remainder.length_squared() < 1.0e-8 {
            break;
        }
    }
    set_global_transform_3d(object, transform);
    server_call(
        "body_set_transform",
        &[Variant::Rid(rid), Variant::Transform3D(transform)],
    );
    if let Some(state) = object.state_mut::<CharacterBody3DState>() {
        state.velocity = velocity;
        state.on_floor = on_floor;
        state.on_wall = on_wall;
        state.on_ceiling = on_ceiling;
        state.collisions = collisions;
    }
    Ok(Variant::Nil)
}

fn m_move_and_collide(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let motion = match args.first() {
        Some(Variant::Vector3(motion)) => *motion,
        _ => Vector3::ZERO,
    };
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return Ok(Variant::Nil);
    };
    let transform = global_transform_3d(object);
    let Some(hit) = sweep_body(rid, transform, motion, &[rid]) else {
        let moved = Transform3D::new(transform.basis, transform.origin + motion);
        set_global_transform_3d(object, moved);
        bodot_servers::physics_3d::api::body_set_transform(rid, moved);
        return Ok(Variant::Nil);
    };
    let moved = Transform3D::new(transform.basis, transform.origin + motion * hit.safe);
    set_global_transform_3d(object, moved);
    bodot_servers::physics_3d::api::body_set_transform(rid, moved);
    let dict = Dictionary::new();
    let key = |name: &str| Variant::String(bodot_core::string::GString::from_utf8(name));
    dict.insert(key("safe"), Variant::Float(hit.safe as f64));
    dict.insert(key("normal"), Variant::Vector3(hit.normal));
    dict.insert(key("position"), Variant::Vector3(hit.point));
    dict.insert(key("rid"), Variant::Rid(hit.collider));
    Ok(Variant::Dictionary(dict))
}

// ------------------------------------------------------------------ getters

fn layer_get(object: &Object) -> Variant {
    Variant::Int(collision_state(object).map(|state| state.layer as i64).unwrap_or(1))
}

fn layer_set(object: &mut Object, value: Variant) {
    let layer = value.as_int() as u32;
    if let Some(state) = object.state_mut::<CollisionObject3DState>() {
        state.layer = layer;
    }
    if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
        server_call(
            "body_set_collision_layer",
            &[Variant::Rid(rid), Variant::Int(layer as i64)],
        );
    }
}

fn mask_get(object: &Object) -> Variant {
    Variant::Int(collision_state(object).map(|state| state.mask as i64).unwrap_or(1))
}

fn mask_set(object: &mut Object, value: Variant) {
    let mask = value.as_int() as u32;
    if let Some(state) = object.state_mut::<CollisionObject3DState>() {
        state.mask = mask;
    }
    if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
        server_call(
            "body_set_collision_mask",
            &[Variant::Rid(rid), Variant::Int(mask as i64)],
        );
    }
}

fn priority_get(object: &Object) -> Variant {
    Variant::Float(
        collision_state(object)
            .map(|state| state.priority as f64)
            .unwrap_or(1.0),
    )
}

fn priority_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CollisionObject3DState>() {
        state.priority = value.as_float() as f32;
    }
}

fn velocity_get(object: &Object) -> Variant {
    Variant::Vector3(
        object
            .state::<CharacterBody3DState>()
            .map(|state| state.velocity)
            .unwrap_or(Vector3::ZERO),
    )
}

fn velocity_set(object: &mut Object, value: Variant) {
    if let Variant::Vector3(velocity) = value {
        if let Some(state) = object.state_mut::<CharacterBody3DState>() {
            state.velocity = velocity;
        }
    }
}

fn up_direction_get(object: &Object) -> Variant {
    Variant::Vector3(
        object
            .state::<CharacterBody3DState>()
            .map(|state| state.up_direction)
            .unwrap_or(Vector3::new(0.0, 1.0, 0.0)),
    )
}

fn up_direction_set(object: &mut Object, value: Variant) {
    if let Variant::Vector3(direction) = value {
        if let Some(state) = object.state_mut::<CharacterBody3DState>() {
            state.up_direction = direction;
        }
    }
}

fn rigid_linear_get(object: &Object) -> Variant {
    Variant::Vector3(
        object
            .state::<RigidBody3DState>()
            .map(|state| state.linear_velocity)
            .unwrap_or(Vector3::ZERO),
    )
}

fn rigid_linear_set(object: &mut Object, value: Variant) {
    if let Variant::Vector3(velocity) = value {
        if let Some(state) = object.state_mut::<RigidBody3DState>() {
            state.linear_velocity = velocity;
        }
        if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
            server_call(
                "body_set_state",
                &[Variant::Rid(rid), Variant::Int(1), Variant::Vector3(velocity)],
            );
        }
    }
}

fn rigid_angular_get(object: &Object) -> Variant {
    Variant::Vector3(
        object
            .state::<RigidBody3DState>()
            .map(|state| state.angular_velocity)
            .unwrap_or(Vector3::ZERO),
    )
}

fn rigid_angular_set(object: &mut Object, value: Variant) {
    if let Variant::Vector3(velocity) = value {
        if let Some(state) = object.state_mut::<RigidBody3DState>() {
            state.angular_velocity = velocity;
        }
        if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
            server_call(
                "body_set_state",
                &[Variant::Rid(rid), Variant::Int(2), Variant::Vector3(velocity)],
            );
        }
    }
}

fn rigid_freeze_get(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<RigidBody3DState>()
            .map(|state| state.freeze)
            .unwrap_or(false),
    )
}

fn rigid_freeze_set(object: &mut Object, value: Variant) {
    let freeze = value.as_bool();
    if let Some(state) = object.state_mut::<RigidBody3DState>() {
        state.freeze = freeze;
    }
    if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
        server_call(
            "body_set_mode",
            &[
                Variant::Rid(rid),
                Variant::Int(if freeze { body_mode::STATIC } else { body_mode::RIGID }),
            ],
        );
    }
}

fn rigid_sleeping_get(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<RigidBody3DState>()
            .map(|state| state.sleeping)
            .unwrap_or(false),
    )
}

fn rigid_sleeping_set(object: &mut Object, value: Variant) {
    let sleeping = value.as_bool();
    if let Some(state) = object.state_mut::<RigidBody3DState>() {
        state.sleeping = sleeping;
    }
    if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
        server_call(
            "body_set_state",
            &[Variant::Rid(rid), Variant::Int(3), Variant::Bool(sleeping)],
        );
    }
}

fn rigid_lock_rotation_get(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<RigidBody3DState>()
            .map(|state| state.lock_rotation)
            .unwrap_or(false),
    )
}

fn rigid_lock_rotation_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<RigidBody3DState>() {
        state.lock_rotation = value.as_bool();
    }
}

fn area_monitoring_get(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Area3DState>()
            .map(|state| state.monitoring)
            .unwrap_or(true),
    )
}

fn area_monitoring_set(object: &mut Object, value: Variant) {
    let monitoring = value.as_bool();
    if let Some(state) = object.state_mut::<Area3DState>() {
        state.monitoring = monitoring;
    }
    if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
        let id = object.get_instance_id().get_id();
        bodot_servers::physics_3d::api::area_set_monitor_callbacks(rid, id, monitoring);
    }
}

fn area_monitorable_get(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Area3DState>()
            .map(|state| state.monitorable)
            .unwrap_or(true),
    )
}

fn area_monitorable_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Area3DState>() {
        state.monitorable = value.as_bool();
    }
    if let Some(rid) = collision_state(object).and_then(|state| state.rid) {
        server_call(
            "area_set_monitorable",
            &[Variant::Rid(rid), Variant::Bool(value.as_bool())],
        );
    }
}

fn area_gravity_get(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<Area3DState>()
            .map(|state| state.gravity as f64)
            .unwrap_or(9.8),
    )
}

fn area_gravity_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Area3DState>() {
        state.gravity = value.as_float() as f32;
    }
}

fn area_gravity_vector_get(object: &Object) -> Variant {
    Variant::Vector3(
        object
            .state::<Area3DState>()
            .map(|state| state.gravity_vector)
            .unwrap_or(Vector3::new(0.0, -1.0, 0.0)),
    )
}

fn area_gravity_vector_set(object: &mut Object, value: Variant) {
    if let Variant::Vector3(vector) = value {
        if let Some(state) = object.state_mut::<Area3DState>() {
            state.gravity_vector = vector;
        }
    }
}

fn area_priority_get(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<Area3DState>()
            .map(|state| state.priority as f64)
            .unwrap_or(0.0),
    )
}

fn area_priority_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Area3DState>() {
        state.priority = value.as_float() as f32;
    }
}

fn shape_get(object: &Object) -> Variant {
    match object
        .state::<CollisionShape3DState>()
        .and_then(|state| state.shape_object)
    {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn shape_set(object: &mut Object, value: Variant) {
    let Variant::Object(id) = value else {
        return;
    };
    // Only the object id is stored here: locking the shape resource while a
    // property setter runs under the class-database lock deadlocks.
    if let Some(state) = object.state_mut::<CollisionShape3DState>() {
        state.shape = None;
        state.shape_object = Some(id);
    }
    if let Some(parent) = node_data(object).and_then(|node| node.parent) {
        mark_dirty(parent);
    }
}

fn disabled_get(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<CollisionShape3DState>()
            .map(|state| state.disabled)
            .unwrap_or(false),
    )
}

fn disabled_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CollisionShape3DState>() {
        state.disabled = value.as_bool();
    }
    if let Some(parent) = node_data(object).and_then(|node| node.parent) {
        mark_dirty(parent);
    }
}

fn m_is_on_floor(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        object
            .state::<CharacterBody3DState>()
            .map(|state| state.on_floor)
            .unwrap_or(false),
    ))
}

fn m_is_on_wall(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        object
            .state::<CharacterBody3DState>()
            .map(|state| state.on_wall)
            .unwrap_or(false),
    ))
}

fn m_is_on_ceiling(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        object
            .state::<CharacterBody3DState>()
            .map(|state| state.on_ceiling)
            .unwrap_or(false),
    ))
}

fn m_get_slide_collision_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        object
            .state::<CharacterBody3DState>()
            .map(|state| state.collisions.len() as i64)
            .unwrap_or(0),
    ))
}

fn m_get_slide_collision(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let index = args
        .first()
        .map(|value| value.as_int() as usize)
        .unwrap_or(0);
    let collision = object
        .state::<CharacterBody3DState>()
        .and_then(|state| state.collisions.get(index).cloned());
    match collision {
        Some(collision) => Ok(Variant::Dictionary(slide_collision_dictionary(&collision))),
        None => Ok(Variant::Nil),
    }
}

fn m_area_monitor(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let status = args.first().map(|value| value.as_int()).unwrap_or(0);
    let body_rid = match args.get(4) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    };
    let Some(body) = bodot_servers::physics_3d::body_snapshot(body_rid) else {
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
    let Some(area) = bodot_servers::physics_3d::area_snapshot(area_rid) else {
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

fn m_get_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(match collision_state(object).and_then(|state| state.rid) {
        Some(rid) => Variant::Rid(rid),
        None => Variant::Rid(Rid::none()),
    })
}

/// Registers the 3D physics nodes (idempotent).
pub fn init_physics_3d_node_classes() {
    crate::node::init_node_classes();
    crate::shape_3d::init_shape_3d_classes();
    if class_db().class_exists("CollisionObject3D") {
        return;
    }
    register_class(
        ClassInfo::new("CollisionObject3D", Some("Node3D"))
            .abstract_class()
            .constructor(|| Box::new(CollisionObject3DState::default()))
            .notification_handler(collision_object_notification)
            .property(property("collision_layer", VariantType::Int, layer_get, layer_set))
            .property(property("collision_mask", VariantType::Int, mask_get, mask_set))
            .property(property(
                "collision_priority",
                VariantType::Float,
                priority_get,
                priority_set,
            ))
            .method(method("get_rid", &[], VariantType::Rid, m_get_rid)),
    )
    .unwrap();
    register_class(
        ClassInfo::new("PhysicsBody3D", Some("CollisionObject3D"))
            .abstract_class()
            .constructor(|| Box::new(()))
            .method(method(
                "body_test_motion",
                &[
                    ("parameters", VariantType::Object),
                    ("result", VariantType::Object),
                ],
                VariantType::Bool,
                crate::physics_3d_motion::m_body_test_motion,
            ))
            .method(bodot_core::object::method_with_defaults(
                "test_move",
                &[
                    ("from", VariantType::Transform3D),
                    ("motion", VariantType::Vector3),
                    ("collision", VariantType::Object),
                    ("safe_margin", VariantType::Float),
                    ("recovery_as_collision", VariantType::Bool),
                ],
                &[
                    Variant::Transform3D(bodot_core::math::Transform3D::IDENTITY),
                    Variant::Vector3(bodot_core::math::Vector3::ZERO),
                    Variant::Nil,
                    Variant::Float(0.001),
                    Variant::Bool(false),
                ],
                VariantType::Transform3D,
                crate::physics_3d_motion::m_test_move,
            )),
    )
    .unwrap();
    register_class(
        ClassInfo::new("StaticBody3D", Some("PhysicsBody3D"))
            .constructor(|| Box::new(StaticBody3DState::default()))
            .notification_handler(collision_object_notification),
    )
    .unwrap();
    register_class(
        ClassInfo::new("RigidBody3D", Some("PhysicsBody3D"))
            .constructor(|| Box::new(RigidBody3DState::default()))
            .notification_handler(rigid_body_notification)
            .property(property(
                "linear_velocity",
                VariantType::Vector3,
                rigid_linear_get,
                rigid_linear_set,
            ))
            .property(property(
                "angular_velocity",
                VariantType::Vector3,
                rigid_angular_get,
                rigid_angular_set,
            ))
            .property(property("freeze", VariantType::Bool, rigid_freeze_get, rigid_freeze_set))
            .property(property(
                "sleeping",
                VariantType::Bool,
                rigid_sleeping_get,
                rigid_sleeping_set,
            ))
            .property(property(
                "lock_rotation",
                VariantType::Bool,
                rigid_lock_rotation_get,
                rigid_lock_rotation_set,
            )),
    )
    .unwrap();
    register_class(
        ClassInfo::new("CharacterBody3D", Some("PhysicsBody3D"))
            .constructor(|| Box::new(CharacterBody3DState::default()))
            .notification_handler(character_body_notification)
            .property(property("velocity", VariantType::Vector3, velocity_get, velocity_set))
            .property(property(
                "up_direction",
                VariantType::Vector3,
                up_direction_get,
                up_direction_set,
            ))
            .method(method(
                "move_and_slide",
                &[("delta", VariantType::Float)],
                VariantType::Nil,
                m_move_and_slide,
            ))
            .method(method(
                "move_and_collide",
                &[("motion", VariantType::Vector3)],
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
        ClassInfo::new("Area3D", Some("CollisionObject3D"))
            .constructor(|| Box::new(Area3DState::default()))
            .notification_handler(area_notification)
            .property(property(
                "monitoring",
                VariantType::Bool,
                area_monitoring_get,
                area_monitoring_set,
            ))
            .property(property(
                "monitorable",
                VariantType::Bool,
                area_monitorable_get,
                area_monitorable_set,
            ))
            .property(property("gravity", VariantType::Float, area_gravity_get, area_gravity_set))
            .property(property(
                "gravity_vector",
                VariantType::Vector3,
                area_gravity_vector_get,
                area_gravity_vector_set,
            ))
            .property(property("priority", VariantType::Float, area_priority_get, area_priority_set))
            .method(method(
                "_area_monitor",
                &[
                    ("status", VariantType::Int),
                    ("area_id", VariantType::Int),
                    ("area_shape", VariantType::Int),
                    ("body_shape", VariantType::Int),
                    ("body_rid", VariantType::Rid),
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
                    ("area_rid", VariantType::Rid),
                ],
                VariantType::Nil,
                m_area_monitor_area,
            ))
            .signal(signal("body_entered", &[("body", VariantType::Object)]))
            .signal(signal("body_exited", &[("body", VariantType::Object)]))
            .signal(signal("area_entered", &[("area", VariantType::Object)]))
            .signal(signal("area_exited", &[("area", VariantType::Object)])),
    )
    .unwrap();
    register_class(
        ClassInfo::new("CollisionShape3D", Some("Node3D"))
            .constructor(|| Box::new(CollisionShape3DState::default()))
            .notification_handler(collision_shape_notification)
            .property(property("shape", VariantType::Object, shape_get, shape_set))
            .property(property("disabled", VariantType::Bool, disabled_get, disabled_set)),
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;
    use bodot_core::variant::Callable;
    use std::sync::atomic::{AtomicI64, Ordering};

    static ENTERED: AtomicI64 = AtomicI64::new(0);

    fn setup() -> (std::sync::MutexGuard<'static, ()>, ObjectHandle) {
        let guard = crate::test_serial();
        init_physics_3d_node_classes();
        bodot_servers::physics_3d::reset_physics_server_3d();
        (guard, crate::scene_tree::create_scene_tree().unwrap())
    }

    fn root_of(tree: &ObjectHandle) -> ObjectHandle {
        let id = tree.lock().unwrap().state::<crate::SceneTreeState>().unwrap().root;
        handle_of(id).unwrap()
    }

    fn attach(parent: &ObjectHandle, child: &ObjectHandle) {
        let mut parent_object = parent.lock().unwrap();
        crate::node::attach_child(&mut parent_object, child).unwrap();
    }

    fn make(class: &str, name: &str) -> ObjectHandle {
        crate::node::make_node(class, name).unwrap()
    }

    fn add_shape(
        parent: &ObjectHandle,
        name: &str,
        shape: &ObjectHandle,
        position: Vector3,
    ) -> ObjectHandle {
        let node = make("CollisionShape3D", name);
        {
            let mut node_object = node.lock().unwrap();
            node_object.set(
                "shape",
                Variant::Object(shape.lock().unwrap().get_instance_id().get_id()),
            );
            if let Some(state) = node_object.state_mut::<Node3DState>() {
                state.transform = Transform3D::new(bodot_core::math::Basis::IDENTITY, position);
            }
        }
        attach(parent, &node);
        node
    }

    fn shape(class: &str, property: &str, value: Variant) -> ObjectHandle {
        let shape = Object::new(class).unwrap();
        {
            let mut shape_object = shape.lock().unwrap();
            shape_object.set(property, value);
        }
        shape
    }

    fn tick(tree: &ObjectHandle, frames: i64) {
        for _ in 0..frames {
            let mut tree_object = tree.lock().unwrap();
            crate::scene_tree::tick(&mut tree_object, 1.0 / 60.0, true).unwrap();
        }
    }

    fn position_of(node: &ObjectHandle) -> Vector3 {
        let object = node.lock().unwrap();
        global_transform_3d(&object).origin
    }

    #[test]
    fn rigid_body_rests_on_a_static_box() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        let floor = make("StaticBody3D", "Floor");
        {
            let mut floor_object = floor.lock().unwrap();
            if let Some(state) = floor_object.state_mut::<Node3DState>() {
                state.transform = Transform3D::new(
                    bodot_core::math::Basis::IDENTITY,
                    Vector3::new(0.0, -0.5, 0.0),
                );
            }
        }
        attach(&root, &floor);
        let box_shape = shape("BoxShape3D", "size", Variant::Vector3(Vector3::new(4.0, 1.0, 4.0)));
        add_shape(&floor, "FloorShape", &box_shape, Vector3::ZERO);

        let ball = make("RigidBody3D", "Ball");
        {
            let mut ball_object = ball.lock().unwrap();
            if let Some(state) = ball_object.state_mut::<Node3DState>() {
                state.transform = Transform3D::new(
                    bodot_core::math::Basis::IDENTITY,
                    Vector3::new(0.0, 3.0, 0.0),
                );
            }
        }
        attach(&root, &ball);
        let sphere = shape("SphereShape3D", "radius", Variant::Float(0.5));
        add_shape(&ball, "BallShape", &sphere, Vector3::ZERO);

        tick(&tree, 240);
        let y = position_of(&ball).y;
        assert!(y > 0.3 && y < 0.9, "ball did not settle on the box: y = {y}");
    }

    #[test]
    fn area_reports_body_entered() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        let area = make("Area3D", "Area");
        attach(&root, &area);
        add_shape(
            &area,
            "AreaShape",
            &shape("BoxShape3D", "size", Variant::Vector3(Vector3::new(10.0, 10.0, 10.0))),
            Vector3::ZERO,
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
        let body = make("StaticBody3D", "Body");
        attach(&root, &body);
        add_shape(
            &body,
            "BodyShape",
            &shape("BoxShape3D", "size", Variant::Vector3(Vector3::new(1.0, 1.0, 1.0))),
            Vector3::ZERO,
        );
        tick(&tree, 3);
        assert!(ENTERED.load(Ordering::SeqCst) > 0, "body_entered was not emitted");
    }

    #[test]
    fn character_body_stops_at_a_wall() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);

        let wall = make("StaticBody3D", "Wall");
        {
            let mut wall_object = wall.lock().unwrap();
            if let Some(state) = wall_object.state_mut::<Node3DState>() {
                state.transform = Transform3D::new(
                    bodot_core::math::Basis::IDENTITY,
                    Vector3::new(2.0, 0.0, 0.0),
                );
            }
        }
        attach(&root, &wall);
        let wall_shape = shape("BoxShape3D", "size", Variant::Vector3(Vector3::new(1.0, 4.0, 4.0)));
        add_shape(&wall, "WallShape", &wall_shape, Vector3::ZERO);

        let player = make("CharacterBody3D", "Player");
        attach(&root, &player);
        let player_shape = shape("BoxShape3D", "size", Variant::Vector3(Vector3::new(0.5, 1.0, 0.5)));
        add_shape(&player, "PlayerShape", &player_shape, Vector3::ZERO);
        tick(&tree, 1);

        for _ in 0..60 {
            let mut player_object = player.lock().unwrap();
            player_object.set("velocity", Variant::Vector3(Vector3::new(5.0, 0.0, 0.0)));
            player_object.call("move_and_slide", &[Variant::Float(1.0 / 60.0)]).unwrap();
        }
        let x = position_of(&player).x;
        assert!(x > 1.0 && x < 1.5, "player did not stop at the wall: x = {x}");
    }
}
