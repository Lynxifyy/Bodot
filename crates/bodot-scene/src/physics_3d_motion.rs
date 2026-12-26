//! `PhysicsTestMotionParameters3D`, `PhysicsTestMotionResult3D` and the
//! `test_move` / `body_test_motion` entry points of `PhysicsBody3D`
//! (`scene/3d/physics/physics_test_motion_parameters_3d.cpp`).

use crate::physics_3d_nodes::{collision_state, global_transform_3d};
use bodot_core::math::{Transform3D, Vector3};
use bodot_core::object::{class_db, method, property, register_class, ClassInfo, Object};
use bodot_core::rid::Rid;
use bodot_core::variant::{Array, Variant, VariantType};
use bodot_servers::physics_3d::collide::{sweep, SweepHit3D};
use bodot_servers::physics_3d::{body_snapshot, space_body_list, space_snapshot};

#[derive(Clone, Debug, Default)]
pub struct TestMotionParameters3DState {
    pub from: Transform3D,
    pub motion: Vector3,
    pub margin: f32,
    pub max_collisions: i32,
    pub collision_mask: u32,
    pub recover_as_collision: bool,
    pub exclude_bodies: Vec<Rid>,
}

#[derive(Clone, Debug, Default)]
pub struct TestMotionResult3DState {
    pub travel: Vector3,
    pub remainder: Vector3,
    pub collision_point: Vector3,
    pub collision_normal: Vector3,
    pub collider_rid: Rid,
    pub collider_id: u64,
    pub safe_fraction: f32,
    pub unsafe_fraction: f32,
    pub collided: bool,
}

// ------------------------------------------------------------------ parameters

fn from_get(object: &Object) -> Variant {
    object
        .state::<TestMotionParameters3DState>()
        .map(|state| Variant::Transform3D(state.from))
        .unwrap_or(Variant::Nil)
}

fn from_set(object: &mut Object, value: Variant) {
    if let (Variant::Transform3D(from), Some(state)) = (
        value,
        object.state_mut::<TestMotionParameters3DState>(),
    ) {
        state.from = from;
    }
}

fn motion_get(object: &Object) -> Variant {
    object
        .state::<TestMotionParameters3DState>()
        .map(|state| Variant::Vector3(state.motion))
        .unwrap_or(Variant::Nil)
}

fn motion_set(object: &mut Object, value: Variant) {
    if let (Variant::Vector3(motion), Some(state)) = (
        value,
        object.state_mut::<TestMotionParameters3DState>(),
    ) {
        state.motion = motion;
    }
}

fn margin_get(object: &Object) -> Variant {
    object
        .state::<TestMotionParameters3DState>()
        .map(|state| Variant::Float(state.margin as f64))
        .unwrap_or(Variant::Nil)
}

fn margin_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<TestMotionParameters3DState>() {
        state.margin = value.as_float() as f32;
    }
}

fn max_collisions_get(object: &Object) -> Variant {
    object
        .state::<TestMotionParameters3DState>()
        .map(|state| Variant::Int(state.max_collisions as i64))
        .unwrap_or(Variant::Nil)
}

fn max_collisions_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<TestMotionParameters3DState>() {
        state.max_collisions = value.as_int() as i32;
    }
}

fn collision_mask_get(object: &Object) -> Variant {
    object
        .state::<TestMotionParameters3DState>()
        .map(|state| Variant::Int(state.collision_mask as i64))
        .unwrap_or(Variant::Nil)
}

fn collision_mask_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<TestMotionParameters3DState>() {
        state.collision_mask = value.as_int() as u32;
    }
}

fn recover_get(object: &Object) -> Variant {
    object
        .state::<TestMotionParameters3DState>()
        .map(|state| Variant::Bool(state.recover_as_collision))
        .unwrap_or(Variant::Nil)
}

fn recover_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<TestMotionParameters3DState>() {
        state.recover_as_collision = value.as_bool();
    }
}

fn exclude_bodies_get(object: &Object) -> Variant {
    let rids = object
        .state::<TestMotionParameters3DState>()
        .map(|state| state.exclude_bodies.clone())
        .unwrap_or_default();
    let array = Array::new();
    for rid in rids {
        array.push_back(Variant::Rid(rid));
    }
    Variant::Array(array)
}

fn exclude_bodies_set(object: &mut Object, value: Variant) {
    let Variant::Array(array) = value else {
        return;
    };
    let mut rids = Vec::new();
    for index in 0..array.size() {
        if let Some(Variant::Rid(rid)) = array.get(index) {
            rids.push(rid);
        }
    }
    if let Some(state) = object.state_mut::<TestMotionParameters3DState>() {
        state.exclude_bodies = rids;
    }
}

// ------------------------------------------------------------------ result

fn travel_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Vector3(state.travel))
        .unwrap_or(Variant::Nil)
}

fn remainder_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Vector3(state.remainder))
        .unwrap_or(Variant::Nil)
}

fn collision_point_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Vector3(state.collision_point))
        .unwrap_or(Variant::Nil)
}

fn collision_normal_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Vector3(state.collision_normal))
        .unwrap_or(Variant::Nil)
}

fn collider_rid_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Rid(state.collider_rid))
        .unwrap_or(Variant::Nil)
}

fn collider_id_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Int(state.collider_id as i64))
        .unwrap_or(Variant::Nil)
}

fn collision_count_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Int(if state.collided { 1 } else { 0 }))
        .unwrap_or(Variant::Nil)
}

fn safe_fraction_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Float(state.safe_fraction as f64))
        .unwrap_or(Variant::Nil)
}

fn unsafe_fraction_get(object: &Object) -> Variant {
    object
        .state::<TestMotionResult3DState>()
        .map(|state| Variant::Float(state.unsafe_fraction as f64))
        .unwrap_or(Variant::Nil)
}

// ------------------------------------------------------------------ entry points

/// Sweeps `rid` along `motion` starting at `from`, ignoring `exclude`.
fn sweep_body(rid: Rid, from: Transform3D, motion: Vector3, exclude: &[Rid]) -> Option<SweepHit3D> {
    let mut probe = body_snapshot(rid)?;
    let space = probe.space.and_then(space_snapshot)?;
    probe.transform = from;
    let bodies = space_body_list(&space);
    sweep(&probe, motion, &bodies, exclude)
}

fn record(
    object: &mut Object,
    hit: Option<SweepHit3D>,
    from: Transform3D,
    motion: Vector3,
    exclude: &[Rid],
) {
    let Some(state) = object.state_mut::<TestMotionResult3DState>() else {
        return;
    };
    match hit {
        Some(hit) => {
            state.collided = true;
            state.safe_fraction = hit.safe;
            state.unsafe_fraction = (hit.safe + 0.001).min(1.0);
            state.travel = motion * hit.safe;
            state.remainder = motion * (1.0 - hit.safe);
            state.collision_point = hit.point;
            state.collision_normal = hit.normal;
            state.collider_rid = hit.collider;
            state.collider_id = body_snapshot(hit.collider)
                .map(|body| body.object_id)
                .unwrap_or(0);
        }
        None => {
            state.collided = false;
            state.safe_fraction = 1.0;
            state.unsafe_fraction = 1.0;
            state.travel = motion;
            state.remainder = Vector3::ZERO;
            state.collision_point = from.origin + motion;
            state.collision_normal = Vector3::ZERO;
            state.collider_rid = Rid::none();
            state.collider_id = 0;
        }
    }
    let _ = exclude;
}

pub(crate) fn m_body_test_motion(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(parameters_id) = args.first().and_then(|value| match value {
        Variant::Object(id) => Some(*id),
        _ => None,
    }) else {
        return Err("body_test_motion: parameters must be a PhysicsTestMotionParameters3D".into());
    };
    let Some(parameters) = bodot_core::object::ObjectDb::get(
        bodot_core::object::ObjectId::from_raw(parameters_id),
    ) else {
        return Err("body_test_motion: parameters object is gone".into());
    };
    let (from, motion, exclude) = {
        let parameters = parameters.lock().unwrap_or_else(|e| e.into_inner());
        let Some(state) = parameters.state::<TestMotionParameters3DState>() else {
            return Err("body_test_motion: parameters object has no state".into());
        };
        (state.from, state.motion, state.exclude_bodies.clone())
    };
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return Ok(Variant::Bool(false));
    };
    let hit = sweep_body(rid, from, motion, &exclude);
    let collided = hit.is_some();
    if let Some(Variant::Object(result_id)) = args.get(1) {
        if let Some(result) = bodot_core::object::ObjectDb::get(
            bodot_core::object::ObjectId::from_raw(*result_id),
        ) {
            let mut result = result.lock().unwrap_or_else(|e| e.into_inner());
            record(&mut result, hit, from, motion, &exclude);
        }
    }
    Ok(Variant::Bool(collided))
}

pub(crate) fn m_test_move(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let from = match args.first() {
        Some(Variant::Transform3D(transform)) => *transform,
        _ => global_transform_3d(object),
    };
    let motion = match args.get(1) {
        Some(Variant::Vector3(motion)) => *motion,
        _ => Vector3::ZERO,
    };
    let result_id = match args.get(2) {
        Some(Variant::Object(id)) => Some(*id),
        _ => None,
    };
    let Some(rid) = collision_state(object).and_then(|state| state.rid) else {
        return Ok(Variant::Transform3D(Transform3D::new(from.basis, from.origin + motion)));
    };
    let hit = sweep_body(rid, from, motion, &[rid]);
    let safe = hit.map(|hit| hit.safe).unwrap_or(1.0);
    if let Some(result_id) = result_id {
        if let Some(result) = bodot_core::object::ObjectDb::get(
            bodot_core::object::ObjectId::from_raw(result_id),
        ) {
            let mut result = result.lock().unwrap_or_else(|e| e.into_inner());
            record(&mut result, hit, from, motion, &[rid]);
        }
    }
    Ok(Variant::Transform3D(Transform3D::new(
        from.basis,
        from.origin + motion * safe,
    )))
}

// ------------------------------------------------------------------ registration

macro_rules! result_method {
    ($name:ident, $get:ident) => {
        fn $name(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
            #[allow(clippy::needless_borrow)]
            Ok($get(object))
        }
    };
}

result_method!(m_travel, travel_get);
result_method!(m_remainder, remainder_get);
result_method!(m_collision_point, collision_point_get);
result_method!(m_collision_normal, collision_normal_get);
result_method!(m_collider_rid, collider_rid_get);
result_method!(m_collider_id, collider_id_get);
result_method!(m_collision_count, collision_count_get);
result_method!(m_safe_fraction, safe_fraction_get);
result_method!(m_unsafe_fraction, unsafe_fraction_get);

pub fn init_physics_3d_motion_classes() {
    bodot_core::object::init_object_classes();
    crate::node::init_node_classes();
    crate::physics_3d_nodes::init_physics_3d_node_classes();
    if class_db().class_exists("PhysicsTestMotionParameters3D") {
        return;
    }
    let mut info = ClassInfo::new("PhysicsTestMotionParameters3D", Some("RefCounted")).constructor(|| {
        Box::new(TestMotionParameters3DState {
            from: Transform3D::IDENTITY,
            motion: Vector3::ZERO,
            margin: 0.001,
            max_collisions: 1,
            collision_mask: u32::MAX,
            recover_as_collision: false,
            exclude_bodies: Vec::new(),
        })
    });
    for (name, getter, setter) in [
        ("from", from_get as fn(&Object) -> Variant, from_set as fn(&mut Object, Variant)),
        ("motion", motion_get, motion_set),
        ("margin", margin_get, margin_set),
        ("max_collisions", max_collisions_get, max_collisions_set),
        ("collision_mask", collision_mask_get, collision_mask_set),
        ("recover_as_collision", recover_get, recover_set),
        ("exclude_bodies", exclude_bodies_get, exclude_bodies_set),
    ] {
        info = info.property(property(name, VariantType::Nil, getter, setter));
    }
    register_class(info).expect("register PhysicsTestMotionParameters3D");

    let mut info = ClassInfo::new("PhysicsTestMotionResult3D", Some("RefCounted"))
        .constructor(|| Box::new(TestMotionResult3DState::default()));
    for (name, call) in [
        ("get_travel", m_travel as bodot_core::object::MethodFn),
        ("get_remainder", m_remainder),
        ("get_collision_point", m_collision_point),
        ("get_collision_normal", m_collision_normal),
        ("get_collider_rid", m_collider_rid),
        ("get_collider_id", m_collider_id),
        ("get_collision_count", m_collision_count),
        ("get_collision_safe_fraction", m_safe_fraction),
        ("get_collision_unsafe_fraction", m_unsafe_fraction),
    ] {
        info = info.method(method(name, &[], VariantType::Nil, call));
    }
    register_class(info).expect("register PhysicsTestMotionResult3D");

}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::Vector3;
    use bodot_core::object::ObjectHandle;

    fn make(class: &str, name: &str) -> ObjectHandle {
        crate::node::make_node(class, name).expect("node")
    }

    fn shape(class: &str, prop: &str, value: Variant) -> ObjectHandle {
        let handle = make(class, class);
        handle.lock().unwrap().set(prop, value);
        handle
    }

    fn add_shape(
        parent: &ObjectHandle,
        name: &str,
        shape: &ObjectHandle,
        offset: Vector3,
    ) -> ObjectHandle {
        let node = make("CollisionShape3D", name);
        {
            let mut node_object = node.lock().unwrap();
            let id = shape.lock().unwrap().get_instance_id().get_id();
            node_object.set("shape", Variant::Object(id));
            node_object.set(
                "position",
                Variant::Vector3(offset),
            );
        }
        let mut parent_object = parent.lock().unwrap();
        crate::node::attach_child(&mut parent_object, &node).unwrap();
        drop(parent_object);
        node
    }

    #[test]
    fn test_move_stops_at_a_wall() {
        let _guard = crate::test_serial();
        init_physics_3d_motion_classes();
        bodot_servers::physics_3d::reset_physics_server_3d();
        let tree = crate::scene_tree::create_scene_tree().expect("scene tree");
        let root = {
            let id = tree
                .lock()
                .unwrap()
                .state::<crate::SceneTreeState>()
                .expect("tree state")
                .root;
            bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
                .expect("root node")
        };

        let wall = make("StaticBody3D", "Wall");
        {
            let mut wall_object = wall.lock().unwrap();
            wall_object.set("position", Variant::Vector3(Vector3::new(2.0, 0.0, 0.0)));
        }
        crate::node::attach_child(&mut root.lock().unwrap(), &wall).unwrap();
        add_shape(
            &wall,
            "WallShape",
            &shape("BoxShape3D", "size", Variant::Vector3(Vector3::new(1.0, 4.0, 4.0))),
            Vector3::ZERO,
        );

        let player = make("CharacterBody3D", "Player");
        crate::node::attach_child(&mut root.lock().unwrap(), &player).unwrap();
        add_shape(
            &player,
            "PlayerShape",
            &shape("BoxShape3D", "size", Variant::Vector3(Vector3::new(0.5, 2.0, 0.5))),
            Vector3::ZERO,
        );

        {
            let mut tree_object = tree.lock().unwrap();
            crate::scene_tree::tick(&mut tree_object, 1.0 / 60.0, true).unwrap();
        }
        let from = Transform3D::IDENTITY;
        let motion = Vector3::new(5.0, 0.0, 0.0);
        let result = make("PhysicsTestMotionResult3D", "Result");
        let moved = {
            let mut player_object = player.lock().unwrap();
            let result_id = result.lock().unwrap().get_instance_id().get_id();
            player_object
                .call(
                    "test_move",
                    &[
                        Variant::Transform3D(from),
                        Variant::Vector3(motion),
                        Variant::Object(result_id),
                    ],
                )
                .unwrap()
        };
        let Variant::Transform3D(moved) = moved else {
            panic!("test_move must return a Transform3D");
        };
        assert!(
            moved.origin.x > 0.0 && moved.origin.x < 2.0,
            "test_move should stop before the wall, got {}",
            moved.origin.x
        );
        let mut result_object = result.lock().unwrap();
        assert_eq!(
            result_object.call("get_collision_count", &[]).unwrap(),
            Variant::Int(1)
        );
        assert!(
            matches!(
                result_object.call("get_collider_rid", &[]).unwrap(),
                Variant::Rid(rid) if rid.is_valid()
            ),
            "the collision must report the wall's body rid"
        );
    }
}
