//! `ShapeCast3D` (`scene/3d/shape_cast_3d.cpp`).
//!
//! The sweep runs on `PhysicsServer3D.cast_motion`, which samples the motion
//! (see the server's note); the hit list is then taken from `intersect_shape` at
//! the first overlapping sample.

use crate::node::{NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE};
use crate::node_3d::{global_transform_of, init_node3d_class};
use bodot_core::math::{Color, Transform3D, Vector3};
use bodot_core::object::{class_db, method, method_with_defaults, property, register_class, ClassInfo, Object, ObjectDb, ObjectId};
use bodot_core::rid::Rid;
use bodot_core::variant::{Array, Variant, VariantType};

#[derive(Clone, Debug)]
pub struct ShapeHit {
    pub position: Vector3,
    pub normal: Vector3,
    pub collider_id: u64,
    pub rid: Option<Rid>,
    pub shape: i64,
}

#[derive(Clone, Debug)]
pub struct ShapeCast3DState {
    pub shape: Option<u64>,
    pub target_position: Vector3,
    pub collision_mask: u32,
    pub collide_with_areas: bool,
    pub collide_with_bodies: bool,
    pub exclude_parent: bool,
    pub margin: f32,
    pub max_results: i64,
    pub enabled: bool,
    pub debug_shape_custom_color: Color,
    pub exceptions: Vec<u64>,
    pub hits: Vec<ShapeHit>,
    pub safe_fraction: f32,
    pub unsafe_fraction: f32,
    pub dirty: bool,
}

impl Default for ShapeCast3DState {
    fn default() -> Self {
        Self {
            shape: None,
            target_position: Vector3::new(0.0, -1.0, 0.0),
            collision_mask: 1,
            collide_with_areas: false,
            collide_with_bodies: true,
            exclude_parent: true,
            margin: 0.0,
            max_results: 32,
            enabled: true,
            debug_shape_custom_color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            exceptions: Vec::new(),
            hits: Vec::new(),
            safe_fraction: 1.0,
            unsafe_fraction: 1.0,
            dirty: true,
        }
    }
}

fn cast(object: &Object) -> Option<&ShapeCast3DState> {
    object.state::<ShapeCast3DState>()
}

fn cast_mut(object: &mut Object) -> Option<&mut ShapeCast3DState> {
    object.state_mut::<ShapeCast3DState>()
}

fn key(name: &str) -> Variant {
    Variant::String(bodot_core::string::GString::from_utf8(name))
}

fn parent_object_id(object: &Object) -> Option<u64> {
    object
        .node()
        .and_then(|data| data.parent)
        .filter(|parent| *parent != 0)
}

fn shape_rid(shape_id: u64) -> Rid {
    let Some(handle) = ObjectDb::get(ObjectId::from_raw(shape_id)) else {
        return Rid::none();
    };
    let mut shape_object = handle.lock().unwrap_or_else(|error| error.into_inner());
    crate::shape_3d::rid_of(&mut shape_object)
}

fn excluded_rids(exclude: &[u64]) -> Array {
    let array = Array::new();
    let Some(space) = bodot_servers::physics_3d::space_snapshot(crate::scene_tree::default_3d_space())
    else {
        return array;
    };
    for (rid, body) in bodot_servers::physics_3d::space_body_list(&space) {
        if exclude.contains(&body.object_id) {
            array.push_back(Variant::Rid(rid));
        }
    }
    array
}

fn overlap(rid: Rid, transform: Transform3D, mask: u32, exclude: &Array) -> Vec<(u64, Rid, i64)> {
    let result = bodot_servers::physics_3d::call_method(
        "intersect_shape",
        &[
            Variant::Rid(crate::scene_tree::default_3d_space()),
            Variant::Rid(rid),
            Variant::Transform3D(transform),
            Variant::Vector3(Vector3::ZERO),
            Variant::Int(32),
            Variant::Array(exclude.clone()),
            Variant::Int(mask as i64),
            Variant::Bool(true),
            Variant::Bool(false),
        ],
    )
    .ok();
    let Some(Variant::Array(hits)) = result else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for index in 0..hits.size() {
        let Some(Variant::Dictionary(dict)) = hits.get(index) else {
            continue;
        };
        let collider_id = dict
            .get(&key("collider_id"))
            .map(|value| value.as_int().max(0) as u64)
            .unwrap_or(0);
        let rid = match dict.get(&key("rid")) {
            Some(Variant::Rid(rid)) => rid,
            _ => Rid::none(),
        };
        let shape = dict
            .get(&key("shape"))
            .map(|value| value.as_int())
            .unwrap_or(0);
        found.push((collider_id, rid, shape));
    }
    found
}

/// Server-side sweep: returns `(safe, unsafe)` fractions along the motion.
fn cast_motion_fractions(
    transform: Transform3D,
    motion: Vector3,
    rid: Rid,
    excluded: &Array,
    mask: u32,
) -> (f32, f32) {
    let result = bodot_servers::physics_3d::call_method(
        "cast_motion",
        &[
            Variant::Rid(crate::scene_tree::default_3d_space()),
            Variant::Rid(rid),
            Variant::Transform3D(transform),
            Variant::Vector3(motion),
            Variant::Float(0.0),
            Variant::Array(excluded.clone()),
            Variant::Int(mask as i64),
            Variant::Bool(true),
            Variant::Bool(false),
        ],
    );
    match result {
        Ok(Variant::PackedFloat32Array(fractions)) if fractions.size() >= 2 => {
            let values = fractions.as_slice();
            (values[0], values[1])
        }
        _ => (1.0, 1.0),
    }
}

fn update_shapecast(object: &mut Object) {
    let Some(state) = cast(object) else {
        return;
    };
    if !state.enabled {
        if let Some(state) = cast_mut(object) {
            state.hits.clear();
            state.safe_fraction = 1.0;
            state.unsafe_fraction = 1.0;
            state.dirty = false;
        }
        return;
    }
    let Some(shape_id) = state.shape else {
        if let Some(state) = cast_mut(object) {
            state.hits.clear();
            state.dirty = false;
        }
        return;
    };
    let rid = shape_rid(shape_id);
    let transform = global_transform_of(object);
    let motion = transform.basis.xform(state.target_position);
    let mut exclude = Vec::new();
    if state.exclude_parent {
        if let Some(parent) = parent_object_id(object) {
            exclude.push(parent);
        }
    }
    exclude.extend(state.exceptions.iter().copied());
    let excluded = excluded_rids(&exclude);
    let (safe, unsafe_fraction) = cast_motion_fractions(transform, motion, rid, &excluded, state.collision_mask);
    let mut hits = Vec::new();
    if unsafe_fraction < 1.0 {
        let offset = motion * unsafe_fraction;
        let sample = Transform3D::new(transform.basis, transform.origin + offset);
        let found = overlap(rid, sample, state.collision_mask, &excluded);
        let direction = if motion.length_squared() > 1e-8 {
            motion.normalized()
        } else {
            Vector3::DOWN
        };
        for (collider_id, hit_rid, shape) in found {
            hits.push(ShapeHit {
                position: transform.origin + offset,
                normal: -direction,
                collider_id,
                rid: Some(hit_rid),
                shape,
            });
        }
    }
    if let Some(state) = cast_mut(object) {
        if state.max_results > 0 {
            hits.truncate(state.max_results as usize);
        }
        state.hits = hits;
        state.safe_fraction = safe;
        state.unsafe_fraction = unsafe_fraction;
        state.dirty = false;
    }
}

fn ensure_updated(object: &mut Object) {
    if cast(object).map(|state| state.dirty).unwrap_or(false) {
        update_shapecast(object);
    }
}

fn invalidate(object: &mut Object) {
    if let Some(state) = cast_mut(object) {
        state.dirty = true;
    }
}

fn m_force_shapecast_update(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    update_shapecast(object);
    Ok(Variant::Nil)
}

fn m_is_colliding(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Bool(
        cast(object)
            .map(|state| !state.hits.is_empty())
            .unwrap_or(false),
    ))
}

fn m_get_collision_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Int(
        cast(object).map(|state| state.hits.len()).unwrap_or(0) as i64,
    ))
}

fn hit_at(object: &Object, index: i64) -> Option<ShapeHit> {
    let index = usize::try_from(index).ok()?;
    cast(object).and_then(|state| state.hits.get(index).cloned())
}

fn m_get_collider(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(match hit_at(object, index) {
        Some(hit) => Variant::Object(hit.collider_id),
        None => Variant::Nil,
    })
}

fn m_get_collider_rid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Rid(
        hit_at(object, index)
            .and_then(|hit| hit.rid)
            .unwrap_or_else(Rid::none),
    ))
}

fn m_get_collider_shape(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Int(hit_at(object, index).map(|hit| hit.shape).unwrap_or(0)))
}

fn m_get_collision_point(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Vector3(
        hit_at(object, index)
            .map(|hit| hit.position)
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_get_collision_normal(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    let index = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Vector3(
        hit_at(object, index)
            .map(|hit| hit.normal)
            .unwrap_or(Vector3::ZERO),
    ))
}

fn m_get_safe_fraction(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Float(
        cast(object)
            .map(|state| state.safe_fraction)
            .unwrap_or(1.0) as f64,
    ))
}

fn m_get_unsafe_fraction(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    ensure_updated(object);
    Ok(Variant::Float(
        cast(object)
            .map(|state| state.unsafe_fraction)
            .unwrap_or(1.0) as f64,
    ))
}

fn m_add_exception(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Object(id)) = args.first() {
        if let Some(state) = cast_mut(object) {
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
    if let Some(state) = cast_mut(object) {
        if !state.exceptions.contains(&body.object_id) {
            state.exceptions.push(body.object_id);
        }
        state.dirty = true;
    }
    Ok(Variant::Nil)
}

fn m_remove_exception(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if let Some(Variant::Object(id)) = args.first() {
        if let Some(state) = cast_mut(object) {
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
    if let Some(state) = cast_mut(object) {
        state.exceptions.retain(|existing| *existing != body.object_id);
        state.dirty = true;
    }
    Ok(Variant::Nil)
}

fn m_clear_exceptions(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if let Some(state) = cast_mut(object) {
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
    let mask = cast(object).map(|state| state.collision_mask).unwrap_or(0);
    Ok(Variant::Bool(mask & (1 << (bit - 1)) != 0))
}

fn m_set_collision_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let bit = args.first().map(|value| value.as_int()).unwrap_or(0);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if !(1..=32).contains(&bit) {
        return Ok(Variant::Nil);
    }
    if let Some(state) = cast_mut(object) {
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

fn m_resource_changed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    invalidate(object);
    Ok(Variant::Nil)
}

fn notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_ENTER_TREE || what == NOTIFICATION_EXIT_TREE {
        invalidate(object);
    }
}

fn g_shape(object: &Object) -> Variant {
    match cast(object).and_then(|state| state.shape) {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn s_shape(object: &mut Object, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = cast_mut(object) {
        state.shape = id;
        state.dirty = true;
    }
}

fn g_target(object: &Object) -> Variant {
    Variant::Vector3(
        cast(object)
            .map(|state| state.target_position)
            .unwrap_or(Vector3::new(0.0, -1.0, 0.0)),
    )
}

fn s_target(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector3(target)) = (cast_mut(object), value) {
        state.target_position = target;
        state.dirty = true;
    }
}

fn g_mask(object: &Object) -> Variant {
    Variant::Int(cast(object).map(|state| state.collision_mask as i64).unwrap_or(1))
}

fn s_mask(object: &mut Object, value: Variant) {
    let mask = value.as_int() as u32;
    if let Some(state) = cast_mut(object) {
        state.collision_mask = mask;
        state.dirty = true;
    }
}

macro_rules! bool_prop {
    ($getter:ident, $setter:ident, $field:ident, $default:expr) => {
        fn $getter(object: &Object) -> Variant {
            Variant::Bool(cast(object).map(|state| state.$field).unwrap_or($default))
        }

        fn $setter(object: &mut Object, value: Variant) {
            let value = value.as_bool();
            if let Some(state) = cast_mut(object) {
                state.$field = value;
                state.dirty = true;
            }
        }
    };
}

bool_prop!(g_enabled, s_enabled, enabled, true);
bool_prop!(g_exclude_parent, s_exclude_parent, exclude_parent, true);
bool_prop!(g_collide_with_areas, s_collide_with_areas, collide_with_areas, false);
bool_prop!(g_collide_with_bodies, s_collide_with_bodies, collide_with_bodies, true);

fn g_margin(object: &Object) -> Variant {
    Variant::Float(cast(object).map(|state| state.margin).unwrap_or(0.0) as f64)
}

fn s_margin(object: &mut Object, value: Variant) {
    let margin = value.as_float() as f32;
    if let Some(state) = cast_mut(object) {
        state.margin = margin;
        state.dirty = true;
    }
}

fn g_max_results(object: &Object) -> Variant {
    Variant::Int(cast(object).map(|state| state.max_results).unwrap_or(32))
}

fn s_max_results(object: &mut Object, value: Variant) {
    let max_results = value.as_int();
    if let Some(state) = cast_mut(object) {
        state.max_results = max_results;
        state.dirty = true;
    }
}

fn g_debug_color(object: &Object) -> Variant {
    Variant::Color(
        cast(object)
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
    if let (Some(state), Variant::Color(color)) = (cast_mut(object), value) {
        state.debug_shape_custom_color = color;
    }
}

fn g_collision_result(object: &Object) -> Variant {
    let result = Array::new();
    if let Some(state) = cast(object) {
        for hit in &state.hits {
            let dict = bodot_core::variant::Dictionary::new();
            dict.insert(key("collider_id"), Variant::Int(hit.collider_id as i64));
            dict.insert(
                key("rid"),
                Variant::Rid(hit.rid.unwrap_or_else(Rid::none)),
            );
            dict.insert(key("shape"), Variant::Int(hit.shape));
            dict.insert(key("point"), Variant::Vector3(hit.position));
            dict.insert(key("normal"), Variant::Vector3(hit.normal));
            result.push_back(Variant::Dictionary(dict));
        }
    }
    Variant::Array(result)
}

/// Registers `ShapeCast3D`.
pub fn init_shape_cast_class() {
    init_node3d_class();
    crate::shape_3d::init_shape_3d_classes();
    if class_db().class_exists("ShapeCast3D") {
        return;
    }
    let info = ClassInfo::new("ShapeCast3D", Some("Node3D"))
        .constructor(|| Box::new(ShapeCast3DState::default()))
        .notification_handler(notification)
        .method(method(
            "is_colliding",
            &[],
            VariantType::Bool,
            m_is_colliding,
        ))
        .method(method(
            "force_shapecast_update",
            &[],
            VariantType::Nil,
            m_force_shapecast_update,
        ))
        .method(method(
            "get_collision_count",
            &[],
            VariantType::Int,
            m_get_collision_count,
        ))
        .method(method(
            "get_collider",
            &[("index", VariantType::Int)],
            VariantType::Object,
            m_get_collider,
        ))
        .method(method(
            "get_collider_rid",
            &[("index", VariantType::Int)],
            VariantType::Rid,
            m_get_collider_rid,
        ))
        .method(method(
            "get_collider_shape",
            &[("index", VariantType::Int)],
            VariantType::Int,
            m_get_collider_shape,
        ))
        .method(method(
            "get_collision_point",
            &[("index", VariantType::Int)],
            VariantType::Vector3,
            m_get_collision_point,
        ))
        .method(method(
            "get_collision_normal",
            &[("index", VariantType::Int)],
            VariantType::Vector3,
            m_get_collision_normal,
        ))
        .method(method(
            "get_closest_collision_safe_fraction",
            &[],
            VariantType::Float,
            m_get_safe_fraction,
        ))
        .method(method(
            "get_closest_collision_unsafe_fraction",
            &[],
            VariantType::Float,
            m_get_unsafe_fraction,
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
        .method(method(
            "clear_exceptions",
            &[],
            VariantType::Nil,
            m_clear_exceptions,
        ))
        .method(method(
            "get_collision_mask_value",
            &[("layer_number", VariantType::Int)],
            VariantType::Bool,
            m_get_collision_mask_value,
        ))
        .method(method(
            "set_collision_mask_value",
            &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
            VariantType::Nil,
            m_set_collision_mask_value,
        ))
        .method(method(
            "resource_changed",
            &[("resource", VariantType::Object)],
            VariantType::Nil,
            m_resource_changed,
        ))
        .property(property("shape", VariantType::Object, g_shape, s_shape))
        .property(property(
            "target_position",
            VariantType::Vector3,
            g_target,
            s_target,
        ))
        .property(property(
            "collision_mask",
            VariantType::Int,
            g_mask,
            s_mask,
        ))
        .property(property("enabled", VariantType::Bool, g_enabled, s_enabled))
        .property(property(
            "exclude_parent",
            VariantType::Bool,
            g_exclude_parent,
            s_exclude_parent,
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
        .property(property("margin", VariantType::Float, g_margin, s_margin))
        .property(property(
            "max_results",
            VariantType::Int,
            g_max_results,
            s_max_results,
        ))
        .property(property(
            "collision_result",
            VariantType::Array,
            g_collision_result,
            |_object, _value| {},
        ))
        .property(property(
            "debug_shape_custom_color",
            VariantType::Color,
            g_debug_color,
            s_debug_color,
        ));
    register_class(info).expect("ShapeCast3D");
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
        init_shape_cast_class();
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

    fn add_box(root: &ObjectHandle) {
        let body = make("StaticBody3D");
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
    }

    #[test]
    fn defaults_and_mask_bits() {
        let _guard = setup();
        let node = Object::new("ShapeCast3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("max_results"), Variant::Int(32));
        assert_eq!(object.get("margin"), Variant::Float(0.0));
        assert_eq!(object.get("shape"), Variant::Nil);
        assert_eq!(
            object.call("is_colliding", &[]).unwrap(),
            Variant::Bool(false)
        );
        object
            .call(
                "set_collision_mask_value",
                &[Variant::Int(2), Variant::Bool(true)],
            )
            .unwrap();
        assert_eq!(object.get("collision_mask"), Variant::Int(3));
        assert_eq!(
            object
                .call("get_collision_mask_value", &[Variant::Int(2)])
                .unwrap(),
            Variant::Bool(true)
        );
    }

    #[test]
    fn sphere_cast_detects_the_floor() {
        let (_guard, tree) = setup();
        let root = root_of(&tree);
        add_box(&root);
        tick(&tree, 2);
        let sphere = Object::new("SphereShape3D").unwrap();
        let sphere_id = {
            let mut object = sphere.lock().unwrap();
            object.set("radius", Variant::Float(0.5));
            object.get_instance_id().get_id()
        };
        let cast_node = make("ShapeCast3D");
        {
            let mut object = cast_node.lock().unwrap();
            object.set("position", Variant::Vector3(Vector3::new(0.0, 3.0, 0.0)));
            object.set("shape", Variant::Object(sphere_id));
            object.set(
                "target_position",
                Variant::Vector3(Vector3::new(0.0, -6.0, 0.0)),
            );
        }
        attach(&root, &cast_node);
        let mut object = cast_node.lock().unwrap();
        object.call("force_shapecast_update", &[]).unwrap();
        assert_eq!(
            object.call("is_colliding", &[]).unwrap(),
            Variant::Bool(true)
        );
        assert!(object.call("get_collision_count", &[]).unwrap().as_int() >= 1);
        let safe = object
            .call("get_closest_collision_safe_fraction", &[])
            .unwrap()
            .as_float();
        let unsafe_fraction = object
            .call("get_closest_collision_unsafe_fraction", &[])
            .unwrap()
            .as_float();
        assert!(safe < unsafe_fraction, "safe {safe} unsafe {unsafe_fraction}");
        let point = match object
            .call("get_collision_point", &[Variant::Int(0)])
            .unwrap()
        {
            Variant::Vector3(point) => point,
            other => panic!("expected a point, got {other:?}"),
        };
        assert!(point.y > 0.0, "cast stopped above the box, got {point:?}");
        let Variant::Array(result) = object.get("collision_result") else {
            panic!("expected the collision result");
        };
        assert!(result.size() >= 1);
    }
}
