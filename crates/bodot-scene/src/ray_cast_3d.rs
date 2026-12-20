//! `RayCast3D` and `SpringArm3D` (`scene/3d/ray_cast_3d.cpp`,
//! `scene/3d/spring_arm_3d.cpp`).
//!
//! Both nodes query the default 3D physics space through
//! `PhysicsServer3D.intersect_ray`. Shape casts are not available on the server
//! yet, so `SpringArm3D` casts a ray down the arm axis and treats the shape as a
//! point probe; the deviation is recorded in `PARITY_LOG.md`.

use crate::node::{NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE};
use crate::node_3d::{global_transform_of, init_node3d_class, set_global_transform_of};
use bodot_core::math::{Basis, Color, Transform3D, Vector3};
use bodot_core::object::{class_db, method_with_defaults, property, register_class, ClassInfo, Object, ObjectDb, ObjectId};
use bodot_core::rid::Rid;
use bodot_core::variant::{Array, Variant, VariantType};

#[derive(Clone, Debug, Default)]
pub struct RayResult {
    pub position: Vector3,
    pub normal: Vector3,
    pub collider_id: u64,
    pub collider_rid: Option<Rid>,
    pub shape: i64,
    pub face_index: i64,
}

#[derive(Clone, Debug)]
pub struct RayCast3DState {
    pub enabled: bool,
    pub exclude_parent: bool,
    pub target_position: Vector3,
    pub collision_mask: u32,
    pub collide_with_areas: bool,
    pub collide_with_bodies: bool,
    pub hit_from_inside: bool,
    pub hit_back_faces: bool,
    pub debug_shape_thickness: f32,
    pub debug_shape_custom_color: Color,
    pub exceptions: Vec<u64>,
    pub result: Option<RayResult>,
    pub dirty: bool,
}

impl Default for RayCast3DState {
    fn default() -> Self {
        Self {
            enabled: true,
            exclude_parent: true,
            target_position: Vector3::new(0.0, -1.0, 0.0),
            collision_mask: 1,
            collide_with_areas: false,
            collide_with_bodies: true,
            hit_from_inside: false,
            hit_back_faces: true,
            debug_shape_thickness: 2.0,
            debug_shape_custom_color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            exceptions: Vec::new(),
            result: None,
            dirty: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpringArm3DState {
    pub shape: Option<u64>,
    pub spring_length: f32,
    pub margin: f32,
    pub collision_mask: u32,
    pub excluded_objects: Vec<u64>,
    pub current_length: f32,
}

impl Default for SpringArm3DState {
    fn default() -> Self {
        Self {
            shape: None,
            spring_length: 1.0,
            margin: 0.01,
            collision_mask: 1,
            excluded_objects: Vec::new(),
            current_length: 1.0,
        }
    }
}

fn raycast(object: &Object) -> Option<&RayCast3DState> {
    object.state::<RayCast3DState>()
}

fn raycast_mut(object: &mut Object) -> Option<&mut RayCast3DState> {
    object.state_mut::<RayCast3DState>()
}

fn parent_object_id(object: &Object) -> Option<u64> {
    object
        .node()
        .and_then(|data| data.parent)
        .filter(|parent| *parent != 0)
}

fn child_ids(object: &Object) -> Vec<u64> {
    object
        .node()
        .map(|data| data.children.clone())
        .unwrap_or_default()
}

/// Collects the body RIDs whose owning object is in `exclude`.
fn exclude_rids(space: &bodot_servers::physics_3d::Space3D, exclude: &[u64]) -> Array {
    let array = Array::new();
    for (rid, body) in bodot_servers::physics_3d::space_body_list(space) {
        if exclude.contains(&body.object_id) {
            array.push_back(Variant::Rid(rid));
        }
    }
    array
}

fn ray_hit(from: Vector3, to: Vector3, mask: u32, exclude: &Array) -> Option<RayResult> {
    let result = bodot_servers::physics_3d::call_method(
        "intersect_ray",
        &[
            Variant::Rid(crate::scene_tree::default_3d_space()),
            Variant::Vector3(from),
            Variant::Vector3(to),
            Variant::Array(exclude.clone()),
            Variant::Int(mask as i64),
            Variant::Bool(true),
            Variant::Bool(false),
            Variant::Bool(true),
        ],
    )
    .ok()?;
    let Variant::Dictionary(dict) = result else {
        return None;
    };
    let read_vector = |name: &str| match dict.get(&key(name)) {
        Some(Variant::Vector3(value)) => value,
        _ => Vector3::ZERO,
    };
    let collider_id = match dict.get(&key("collider_id")) {
        Some(value) => value.as_int().max(0) as u64,
        None => 0,
    };
    let collider_rid = match dict.get(&key("rid")) {
        Some(Variant::Rid(rid)) => Some(rid),
        _ => None,
    };
    Some(RayResult {
        position: read_vector("position"),
        normal: read_vector("normal"),
        collider_id,
        collider_rid,
        shape: match dict.get(&key("shape")) {
            Some(value) => value.as_int(),
            None => 0,
        },
        face_index: -1,
    })
}

fn key(name: &str) -> Variant {
    Variant::String(bodot_core::string::GString::from_utf8(name))
}

fn ray_span(object: &Object) -> (Vector3, Vector3) {
    let transform = global_transform_of(object);
    let target = raycast(object)
        .map(|state| state.target_position)
        .unwrap_or(Vector3::new(0.0, -1.0, 0.0));
    let from = transform.origin;
    let to = transform.xform(target);
    (from, to)
}

fn update_raycast(object: &mut Object) {
    let Some(state) = raycast(object) else {
        return;
    };
    if !state.enabled {
        if let Some(state) = raycast_mut(object) {
            state.result = None;
            state.dirty = false;
        }
        return;
    }
    let (from, to) = ray_span(object);
    let mut exclude = Vec::new();
    if state.exclude_parent {
        if let Some(parent) = parent_object_id(object) {
            exclude.push(parent);
        }
    }
    exclude.extend(state.exceptions.iter().copied());
    let space = bodot_servers::physics_3d::space_snapshot(crate::scene_tree::default_3d_space());
    let excluded = space
        .as_ref()
        .map(|space| exclude_rids(space, &exclude))
        .unwrap_or_default();
    let hit = ray_hit(from, to, state.collision_mask, &excluded);
    if let Some(state) = raycast_mut(object) {
        state.result = hit;
        state.dirty = false;
    }
}

fn ensure_updated(object: &mut Object) {
    if raycast(object).map(|state| state.dirty).unwrap_or(false) {
        update_raycast(object);
    }
}

fn invalidate(object: &mut Object) {
    if let Some(state) = raycast_mut(object) {
        state.dirty = true;
    }
}

fn m_is_colliding(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Bool(
        raycast(object)
            .map(|state| state.result.is_some())
            .unwrap_or(false),
    ))
}

fn m_force_raycast_update(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    update_raycast(object);
    Ok(Variant::Nil)
}

fn m_get_collider(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    let Some(id) = raycast(object).and_then(|state| state.result.as_ref().map(|hit| hit.collider_id))
    else {
        return Ok(Variant::Nil);
    };
    Ok(Variant::Object(id))
}

fn m_get_collider_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    let rid = raycast(object)
        .and_then(|state| state.result.as_ref().and_then(|hit| hit.collider_rid))
        .unwrap_or_else(Rid::none);
    Ok(Variant::Rid(rid))
}

fn m_get_collider_shape(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Int(
        raycast(object)
            .and_then(|state| state.result.as_ref().map(|hit| hit.shape))
            .unwrap_or(0),
    ))
}

fn m_get_collision_point(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Vector3(
        raycast(object)
            .and_then(|state| state.result.as_ref().map(|hit| hit.position))
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_get_collision_normal(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Vector3(
        raycast(object)
            .and_then(|state| state.result.as_ref().map(|hit| hit.normal))
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_get_collision_face_index(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Int(
        raycast(object)
            .and_then(|state| state.result.as_ref().map(|hit| hit.face_index))
            .unwrap_or(-1),
    ))
}

fn m_add_exception(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Object(id)) = args.first() {
        if let Some(state) = raycast_mut(object) {
            if !state.exceptions.contains(id) {
                state.exceptions.push(*id);
            }
            state.dirty = true;
        }
    }
    Ok(Variant::Nil)
}

fn m_add_exception_rid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = match args.first() {
        Some(Variant::Rid(rid)) => *rid,
        _ => return Ok(Variant::Nil),
    };
    let Some(body) = bodot_servers::physics_3d::body_snapshot(rid) else {
        return Ok(Variant::Nil);
    };
    if let Some(state) = raycast_mut(object) {
        if !state.exceptions.contains(&body.object_id) {
            state.exceptions.push(body.object_id);
        }
        state.dirty = true;
    }
    Ok(Variant::Nil)
}

fn m_remove_exception(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Object(id)) = args.first() {
        if let Some(state) = raycast_mut(object) {
            state.exceptions.retain(|existing| existing != id);
            state.dirty = true;
        }
    }
    Ok(Variant::Nil)
}

fn m_remove_exception_rid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = match args.first() {
        Some(Variant::Rid(rid)) => *rid,
        _ => return Ok(Variant::Nil),
    };
    let Some(body) = bodot_servers::physics_3d::body_snapshot(rid) else {
        return Ok(Variant::Nil);
    };
    if let Some(state) = raycast_mut(object) {
        state.exceptions.retain(|existing| *existing != body.object_id);
        state.dirty = true;
    }
    Ok(Variant::Nil)
}

fn m_clear_exceptions(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = raycast_mut(object) {
        state.exceptions.clear();
        state.dirty = true;
    }
    Ok(Variant::Nil)
}

fn m_get_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = args.first().map(|value| value.as_int()).unwrap_or(0);
    if !(1..=32).contains(&bit) {
        return Ok(Variant::Bool(false));
    }
    let mask = raycast(object).map(|state| state.collision_mask).unwrap_or(0);
    Ok(Variant::Bool(mask & (1 << (bit - 1)) != 0))
}

fn m_set_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = args.first().map(|value| value.as_int()).unwrap_or(0);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if !(1..=32).contains(&bit) {
        return Ok(Variant::Nil);
    }
    if let Some(state) = raycast_mut(object) {
        let flag = 1u32 << (bit - 1);
        if enabled {
            state.collision_mask |= flag;
        } else {
            state.collision_mask &= !flag;
        }
        state.dirty = true;
    }
    Ok(Variant::Nil)
}

fn g_enabled(object: &Object) -> Variant {
    Variant::Bool(raycast(object).map(|state| state.enabled).unwrap_or(true))
}

fn s_enabled(object: &mut Object, value: Variant) {
    let enabled = value.as_bool();
    if let Some(state) = raycast_mut(object) {
        state.enabled = enabled;
        state.dirty = true;
    }
}

fn g_exclude_parent(object: &Object) -> Variant {
    Variant::Bool(
        raycast(object)
            .map(|state| state.exclude_parent)
            .unwrap_or(true),
    )
}

fn s_exclude_parent(object: &mut Object, value: Variant) {
    let exclude = value.as_bool();
    if let Some(state) = raycast_mut(object) {
        state.exclude_parent = exclude;
        state.dirty = true;
    }
}

fn g_target_position(object: &Object) -> Variant {
    Variant::Vector3(
        raycast(object)
            .map(|state| state.target_position)
            .unwrap_or(Vector3::new(0.0, -1.0, 0.0)),
    )
}

fn s_target_position(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector3(position)) = (raycast_mut(object), value) {
        state.target_position = position;
        state.dirty = true;
    }
}

fn g_collision_mask(object: &Object) -> Variant {
    Variant::Int(raycast(object).map(|state| state.collision_mask as i64).unwrap_or(1))
}

fn s_collision_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int() as u32;
    if let Some(state) = raycast_mut(object) {
        state.collision_mask = mask;
        state.dirty = true;
    }
}

fn g_collide_with_areas(object: &Object) -> Variant {
    Variant::Bool(
        raycast(object)
            .map(|state| state.collide_with_areas)
            .unwrap_or(false),
    )
}

fn s_collide_with_areas(object: &mut Object, value: Variant) {
    let flag = value.as_bool();
    if let Some(state) = raycast_mut(object) {
        state.collide_with_areas = flag;
        state.dirty = true;
    }
}

fn g_collide_with_bodies(object: &Object) -> Variant {
    Variant::Bool(
        raycast(object)
            .map(|state| state.collide_with_bodies)
            .unwrap_or(true),
    )
}

fn s_collide_with_bodies(object: &mut Object, value: Variant) {
    let flag = value.as_bool();
    if let Some(state) = raycast_mut(object) {
        state.collide_with_bodies = flag;
        state.dirty = true;
    }
}

fn g_hit_from_inside(object: &Object) -> Variant {
    Variant::Bool(
        raycast(object)
            .map(|state| state.hit_from_inside)
            .unwrap_or(false),
    )
}

fn s_hit_from_inside(object: &mut Object, value: Variant) {
    let flag = value.as_bool();
    if let Some(state) = raycast_mut(object) {
        state.hit_from_inside = flag;
        state.dirty = true;
    }
}

fn g_hit_back_faces(object: &Object) -> Variant {
    Variant::Bool(
        raycast(object)
            .map(|state| state.hit_back_faces)
            .unwrap_or(true),
    )
}

fn s_hit_back_faces(object: &mut Object, value: Variant) {
    let flag = value.as_bool();
    if let Some(state) = raycast_mut(object) {
        state.hit_back_faces = flag;
        state.dirty = true;
    }
}

fn g_debug_thickness(object: &Object) -> Variant {
    Variant::Float(
        raycast(object)
            .map(|state| state.debug_shape_thickness)
            .unwrap_or(2.0) as f64,
    )
}

fn s_debug_thickness(object: &mut Object, value: Variant) {
    let thickness = value.as_float() as f32;
    if let Some(state) = raycast_mut(object) {
        state.debug_shape_thickness = thickness;
    }
}

fn g_debug_color(object: &Object) -> Variant {
    Variant::Color(
        raycast(object)
            .map(|state| state.debug_shape_custom_color)
            .unwrap_or(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }),
    )
}

fn s_debug_color(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Color(color)) = (raycast_mut(object), value) {
        state.debug_shape_custom_color = color;
    }
}

fn raycast_notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_ENTER_TREE || what == NOTIFICATION_EXIT_TREE {
        invalidate(object);
    }
}

fn spring(object: &Object) -> Option<&SpringArm3DState> {
    object.state::<SpringArm3DState>()
}

fn spring_mut(object: &mut Object) -> Option<&mut SpringArm3DState> {
    object.state_mut::<SpringArm3DState>()
}

fn cast_spring_length(object: &Object) -> f32 {
    let Some(state) = spring(object) else {
        return 0.0;
    };
    let transform = global_transform_of(object);
    let direction = transform.basis.xform(Vector3::BACK).normalized();
    let from = transform.origin;
    let to = from + direction * state.spring_length;
    let space = bodot_servers::physics_3d::space_snapshot(crate::scene_tree::default_3d_space());
    let excluded = space
        .as_ref()
        .map(|space| exclude_rids(space, &state.excluded_objects))
        .unwrap_or_default();
    if let Some(shape_id) = state.shape {
        if let Some(hit) = shape_sweep(from, direction, state.spring_length, shape_id, state.collision_mask, &excluded) {
            return (hit - state.margin).clamp(0.0, state.spring_length);
        }
        return state.spring_length;
    }
    match ray_hit(from, to, state.collision_mask, &excluded) {
        Some(hit) => (hit.position.distance_to(from) - state.margin).clamp(0.0, state.spring_length),
        None => state.spring_length,
    }
}

/// Sweeps the arm shape with `cast_motion` and returns the free distance.
fn shape_sweep(
    from: Vector3,
    direction: Vector3,
    length: f32,
    shape_id: u64,
    mask: u32,
    excluded: &Array,
) -> Option<f32> {
    let handle = ObjectDb::get(ObjectId::from_raw(shape_id))?;
    let rid = {
        let mut shape_object = handle.lock().unwrap_or_else(|error| error.into_inner());
        crate::shape_3d::rid_of(&mut shape_object)
    };
    if !rid.is_valid() {
        return None;
    }
    let result = bodot_servers::physics_3d::call_method(
        "cast_motion",
        &[
            Variant::Rid(crate::scene_tree::default_3d_space()),
            Variant::Rid(rid),
            Variant::Transform3D(Transform3D::new(Basis::IDENTITY, from)),
            Variant::Vector3(direction * length),
            Variant::Float(0.0),
            Variant::Array(excluded.clone()),
            Variant::Int(mask as i64),
            Variant::Bool(true),
            Variant::Bool(false),
        ],
    );
    match result {
        Ok(Variant::PackedFloat32Array(fractions)) if fractions.size() >= 2 => {
            let unsafe_fraction = fractions.as_slice()[1];
            if unsafe_fraction >= 1.0 {
                None
            } else {
                Some(unsafe_fraction * length)
            }
        }
        _ => None,
    }
}

/// Places the direct children at the current spring length along +Z.
fn process_spring(object: &mut Object) {
    let length = cast_spring_length(object);
    let transform = global_transform_of(object);
    let direction = transform.basis.xform(Vector3::BACK).normalized();
    let children = child_ids(object);
    for child in children {
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(child)) else {
            continue;
        };
        let mut child_object = handle.lock().unwrap_or_else(|error| error.into_inner());
        if child_object.is_class("Node3D") {
            let basis = global_transform_of(&child_object).basis;
            set_global_transform_of(
                &mut child_object,
                Transform3D::new(basis, transform.origin + direction * length),
            );
        }
    }
    if let Some(state) = spring_mut(object) {
        state.current_length = length;
    }
}

fn m_get_hit_length(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    process_spring(object);
    Ok(Variant::Float(
        spring(object)
            .map(|state| state.current_length)
            .unwrap_or(0.0) as f64,
    ))
}

fn m_add_excluded_object(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Object(id)) = args.first() {
        if let Some(state) = spring_mut(object) {
            if !state.excluded_objects.contains(id) {
                state.excluded_objects.push(*id);
            }
        }
    }
    Ok(Variant::Nil)
}

fn m_remove_excluded_object(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Object(id)) = args.first() {
        if let Some(state) = spring_mut(object) {
            state.excluded_objects.retain(|existing| existing != id);
        }
    }
    Ok(Variant::Nil)
}

fn m_clear_excluded_objects(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = spring_mut(object) {
        state.excluded_objects.clear();
    }
    Ok(Variant::Nil)
}

fn g_spring_shape(object: &Object) -> Variant {
    match spring(object).and_then(|state| state.shape) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_spring_shape(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = spring_mut(object) {
        state.shape = id;
    }
}

fn g_spring_length(object: &Object) -> Variant {
    Variant::Float(spring(object).map(|state| state.spring_length).unwrap_or(1.0) as f64)
}

fn s_spring_length(object: &mut Object, value: Variant) {
    let length = (value.as_float() as f32).max(0.0);
    if let Some(state) = spring_mut(object) {
        state.spring_length = length;
    }
}

fn g_spring_margin(object: &Object) -> Variant {
    Variant::Float(spring(object).map(|state| state.margin).unwrap_or(0.01) as f64)
}

fn s_spring_margin(object: &mut Object, value: Variant) {
    let margin = (value.as_float() as f32).max(0.0);
    if let Some(state) = spring_mut(object) {
        state.margin = margin;
    }
}

fn g_spring_mask(object: &Object) -> Variant {
    Variant::Int(spring(object).map(|state| state.collision_mask as i64).unwrap_or(1))
}

fn s_spring_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int() as u32;
    if let Some(state) = spring_mut(object) {
        state.collision_mask = mask;
    }
}

/// Registers `RayCast3D` and `SpringArm3D`.
pub fn init_ray_cast_classes() {
    init_node3d_class();
    if class_db().class_exists("RayCast3D") {
        return;
    }
    register_class(
        ClassInfo::new("RayCast3D", Some("Node3D"))
            .constructor(|| Box::new(RayCast3DState::default()))
            .notification_handler(raycast_notification)
            .method(method_with_defaults("is_colliding", &[], &[], VariantType::Bool, m_is_colliding))
            .method(method_with_defaults(
                "force_raycast_update",
                &[],
                &[],
                VariantType::Nil,
                m_force_raycast_update,
            ))
            .method(method_with_defaults("get_collider", &[], &[], VariantType::Object, m_get_collider))
            .method(method_with_defaults(
                "get_collider_rid",
                &[],
                &[],
                VariantType::Rid,
                m_get_collider_rid,
            ))
            .method(method_with_defaults(
                "get_collider_shape",
                &[],
                &[],
                VariantType::Int,
                m_get_collider_shape,
            ))
            .method(method_with_defaults(
                "get_collision_point",
                &[],
                &[],
                VariantType::Vector3,
                m_get_collision_point,
            ))
            .method(method_with_defaults(
                "get_collision_normal",
                &[],
                &[],
                VariantType::Vector3,
                m_get_collision_normal,
            ))
            .method(method_with_defaults(
                "get_collision_face_index",
                &[],
                &[],
                VariantType::Int,
                m_get_collision_face_index,
            ))
            .method(method_with_defaults(
                "add_exception",
                &[("node", VariantType::Object)],
                &[],
                VariantType::Nil,
                m_add_exception,
            ))
            .method(method_with_defaults(
                "add_exception_rid",
                &[("rid", VariantType::Rid)],
                &[],
                VariantType::Nil,
                m_add_exception_rid,
            ))
            .method(method_with_defaults(
                "remove_exception",
                &[("node", VariantType::Object)],
                &[],
                VariantType::Nil,
                m_remove_exception,
            ))
            .method(method_with_defaults(
                "remove_exception_rid",
                &[("rid", VariantType::Rid)],
                &[],
                VariantType::Nil,
                m_remove_exception_rid,
            ))
            .method(method_with_defaults(
                "clear_exceptions",
                &[],
                &[],
                VariantType::Nil,
                m_clear_exceptions,
            ))
            .method(method_with_defaults(
                "get_collision_mask_value",
                &[("layer_number", VariantType::Int)],
                &[],
                VariantType::Bool,
                m_get_collision_mask_value,
            ))
            .method(method_with_defaults(
                "set_collision_mask_value",
                &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
                &[],
                VariantType::Nil,
                m_set_collision_mask_value,
            ))
            .property(property("enabled", VariantType::Bool, g_enabled, s_enabled))
            .property(property(
                "exclude_parent",
                VariantType::Bool,
                g_exclude_parent,
                s_exclude_parent,
            ))
            .property(property(
                "target_position",
                VariantType::Vector3,
                g_target_position,
                s_target_position,
            ))
            .property(property(
                "collision_mask",
                VariantType::Int,
                g_collision_mask,
                s_collision_mask,
            ))
            .property(property(
                "collide_with_areas",
                VariantType::Bool,
                g_collide_with_areas,
                s_collide_with_areas,
            ))
            .property(property(
                "collide_with_bodies",
                VariantType::Bool,
                g_collide_with_bodies,
                s_collide_with_bodies,
            ))
            .property(property(
                "hit_from_inside",
                VariantType::Bool,
                g_hit_from_inside,
                s_hit_from_inside,
            ))
            .property(property(
                "hit_back_faces",
                VariantType::Bool,
                g_hit_back_faces,
                s_hit_back_faces,
            ))
            .property(property(
                "debug_shape_thickness",
                VariantType::Float,
                g_debug_thickness,
                s_debug_thickness,
            ))
            .property(property(
                "debug_shape_custom_color",
                VariantType::Color,
                g_debug_color,
                s_debug_color,
            )),
    )
    .expect("RayCast3D");

    register_class(
        ClassInfo::new("SpringArm3D", Some("Node3D"))
            .constructor(|| Box::new(SpringArm3DState::default()))
            .method(method_with_defaults(
                "get_hit_length",
                &[],
                &[],
                VariantType::Float,
                m_get_hit_length,
            ))
            .method(method_with_defaults(
                "add_excluded_object",
                &[("rid", VariantType::Object)],
                &[],
                VariantType::Nil,
                m_add_excluded_object,
            ))
            .method(method_with_defaults(
                "remove_excluded_object",
                &[("rid", VariantType::Object)],
                &[],
                VariantType::Nil,
                m_remove_excluded_object,
            ))
            .method(method_with_defaults(
                "clear_excluded_objects",
                &[],
                &[],
                VariantType::Nil,
                m_clear_excluded_objects,
            ))
            .property(property("shape", VariantType::Object, g_spring_shape, s_spring_shape))
            .property(property(
                "spring_length",
                VariantType::Float,
                g_spring_length,
                s_spring_length,
            ))
            .property(property("margin", VariantType::Float, g_spring_margin, s_spring_margin))
            .property(property(
                "collision_mask",
                VariantType::Int,
                g_spring_mask,
                s_spring_mask,
            )),
    )
    .expect("SpringArm3D");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn setup() -> (std::sync::MutexGuard<'static, ()>, ObjectHandle) {
        let guard = crate::test_serial();
        bodot_servers::physics_3d::reset_physics_server_3d();
        crate::node::init_node_classes();
        crate::physics_3d_nodes::init_physics_3d_node_classes();
        init_ray_cast_classes();
        let tree = crate::scene_tree::create_scene_tree().unwrap();
        (guard, tree)
    }

    fn root_of(tree: &ObjectHandle) -> ObjectHandle {
        let id = tree.lock().unwrap().state::<crate::SceneTreeState>().unwrap().root;
        crate::node::handle_of(id).unwrap()
    }

    fn attach(parent: &ObjectHandle, child: &ObjectHandle) {
        let mut parent_object = parent.lock().unwrap();
        crate::node::attach_child(&mut parent_object, child).unwrap();
    }

    fn make(class: &str) -> ObjectHandle {
        crate::node::make_node(class, class).unwrap()
    }

    fn tick(tree: &ObjectHandle, frames: i64) {
        for _ in 0..frames {
            let mut tree_object = tree.lock().unwrap();
            crate::scene_tree::tick(&mut tree_object, 1.0 / 60.0, true).unwrap();
        }
    }

    fn add_static_body(root: &ObjectHandle) -> ObjectHandle {
        let body = make("StaticBody3D");
        {
            let mut object = body.lock().unwrap();
            object.set("collision_layer", Variant::Int(1));
        }
        let shape = make("CollisionShape3D");
        let box_shape = Object::new("BoxShape3D").unwrap();
        let box_id = {
            let handle = box_shape.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        {
            let mut object = shape.lock().unwrap();
            object.set("shape", Variant::Object(box_id));
        }
        attach(&body, &shape);
        attach(root, &body);
        body
    }

    #[test]
    fn raycast_defaults_and_mask_bits() {
        let _guard = setup();
        let node = Object::new("RayCast3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("target_position"), Variant::Vector3(Vector3::new(0.0, -1.0, 0.0)));
        assert_eq!(object.get("collision_mask"), Variant::Int(1));
        assert_eq!(
            object
                .call("get_collision_mask_value", &[Variant::Int(1)])
                .unwrap(),
            Variant::Bool(true)
        );
        object
            .call(
                "set_collision_mask_value",
                &[Variant::Int(3), Variant::Bool(true)],
            )
            .unwrap();
        assert_eq!(object.get("collision_mask"), Variant::Int(5));
        object
            .call(
                "set_collision_mask_value",
                &[Variant::Int(1), Variant::Bool(false)],
            )
            .unwrap();
        assert_eq!(object.get("collision_mask"), Variant::Int(4));
        assert_eq!(
            object.call("is_colliding", &[]).unwrap(),
            Variant::Bool(false)
        );
    }

    #[test]
    fn raycast_reports_a_hit_on_a_static_body() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        add_static_body(&root);
        tick(&tree, 2);
        let ray = make("RayCast3D");
        {
            let mut object = ray.lock().unwrap();
            object.set("position", Variant::Vector3(Vector3::new(0.0, 5.0, 0.0)));
            object.set(
                "target_position",
                Variant::Vector3(Vector3::new(0.0, -5.0, 0.0)),
            );
        }
        attach(&root, &ray);
        let mut object = ray.lock().unwrap();
        object.call("force_raycast_update", &[]).unwrap();
        assert_eq!(object.call("is_colliding", &[]).unwrap(), Variant::Bool(true));
        let point = match object.call("get_collision_point", &[]).unwrap() {
            Variant::Vector3(point) => point,
            other => panic!("expected a point, got {other:?}"),
        };
        assert!((point.y - 0.5).abs() < 0.1, "hit the top face, got {point:?}");
        let normal = match object.call("get_collision_normal", &[]).unwrap() {
            Variant::Vector3(normal) => normal,
            other => panic!("expected a normal, got {other:?}"),
        };
        assert!(normal.y > 0.9, "upward normal, got {normal:?}");
        assert_ne!(object.call("get_collider", &[]).unwrap(), Variant::Nil);
    }

    #[test]
    fn spring_arm_shortens_at_an_obstacle() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        add_static_body(&root);
        tick(&tree, 2);
        let arm = make("SpringArm3D");
        {
            let mut object = arm.lock().unwrap();
            object.set("position", Variant::Vector3(Vector3::new(0.0, 0.0, -5.0)));
            object.set("spring_length", Variant::Float(10.0));
        }
        attach(&root, &arm);
        let mut object = arm.lock().unwrap();
        let hit = match object.call("get_hit_length", &[]).unwrap() {
            Variant::Float(length) => length,
            other => panic!("expected a float, got {other:?}"),
        };
        assert!((4.0..=5.5).contains(&hit), "arm stops at the box, got {hit}");
        let margin = match object.get("margin") {
            Variant::Float(margin) => margin,
            other => panic!("expected a float, got {other:?}"),
        };
        assert!((margin - 0.01).abs() < 1e-6);
        assert_eq!(object.get("collision_mask"), Variant::Int(1));
    }
}
