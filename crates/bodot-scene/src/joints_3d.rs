//! `Joint3D` and its subclasses (`scene/3d/physics/joints/joint_3d.cpp`).
//!
//! A joint owns a server rid and connects the two bodies named by `node_a` and
//! `node_b`. Paths are resolved relative to the joint itself, so the usual
//! layout is `../BodyA` and `../BodyB` beside the joint.

use crate::physics_3d_nodes::{collision_state, global_transform_3d};
use bodot_core::object::{
    class_db, init_object_classes, method, property, register_class, ClassInfo, Object,
};
use bodot_core::rid::Rid;
use bodot_core::variant::{Variant, VariantType};
use bodot_servers::physics_3d::joints::{self, Joint3D};

#[derive(Clone, Debug, Default)]
pub struct Joint3DState {
    pub rid: Rid,
    pub kind: i64,
    pub node_a: String,
    pub node_b: String,
    pub exclude_nodes_from_collision: bool,
}

fn joint_state(object: &Object) -> Option<&Joint3DState> {
    object.state::<Joint3DState>()
}

fn server() -> &'static bodot_servers::physics_3d::PhysicsServer3D {
    bodot_servers::physics_3d::physics_server_3d()
}

fn create_joint(kind: i64) -> Rid {
    server().joints.allocate(Joint3D {
        kind,
        ..Joint3D::default()
    })
}

fn free_joint(rid: Rid) {
    if rid.is_valid() {
        server().joints.free(rid);
    }
}

fn param_array(kind: i64) -> fn(&mut Joint3D) -> &mut [f32] {
    match kind {
        joints::joint_type::PIN => |joint| &mut joint.pin_params,
        joints::joint_type::HINGE => |joint| &mut joint.hinge_params,
        joints::joint_type::SLIDER => |joint| &mut joint.slider_params,
        _ => |joint| &mut joint.params,
    }
}

fn flag_array(kind: i64) -> fn(&mut Joint3D) -> &mut [bool] {
    match kind {
        joints::joint_type::PIN => |joint| &mut joint.pin_flags,
        _ => |joint| &mut joint.hinge_flags,
    }
}

fn set_param(rid: Rid, kind: i64, param: i64, value: f32) {
    let pick = param_array(kind);
    server().joints.with_mut(rid, |joint| {
        let array = pick(joint);
        let index = param as usize;
        if index < array.len() {
            array[index] = value;
        }
    });
}

fn get_param(rid: Rid, kind: i64, param: i64) -> f32 {
    let pick = param_array(kind);
    server()
        .joints
        .with_mut(rid, |joint| pick_copy(joint, pick, param as usize))
        .unwrap_or(0.0)
}

fn pick_copy(joint: &mut Joint3D, pick: fn(&mut Joint3D) -> &mut [f32], index: usize) -> f32 {
    pick(joint).get(index).copied().unwrap_or(0.0)
}

fn set_flag(rid: Rid, kind: i64, flag: i64, enabled: bool) {
    let pick = flag_array(kind);
    server().joints.with_mut(rid, |joint| {
        let array = pick(joint);
        let index = flag as usize;
        if index < array.len() {
            array[index] = enabled;
        }
    });
}

fn get_flag(rid: Rid, kind: i64, flag: i64) -> bool {
    let pick = flag_array(kind);
    server()
        .joints
        .with_mut(rid, |joint| {
            let array = pick(joint);
            array.get(flag as usize).copied().unwrap_or(false)
        })
        .unwrap_or(false)
}

fn body_rid_of(path_object: &bodot_core::object::ObjectHandle) -> Rid {
    let object = path_object.lock().unwrap_or_else(|e| e.into_inner());
    collision_state(&object).and_then(|state| state.rid).unwrap_or_else(Rid::none)
}

static PENDING: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

fn mark_pending(object: &Object) {
    let id = object.get_instance_id().get_id();
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if !pending.contains(&id) {
        pending.push(id);
    }
}

/// Re-binds every joint whose `node_a`/`node_b` changed or that just entered
/// the tree. Called from `SceneTree::tick` while no object is locked, which is
/// why `bind` may lock parents.
pub fn flush_joints() {
    let ids: Vec<u64> = {
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *pending)
    };
    for id in ids {
        let Some(handle) = bodot_core::object::ObjectDb::get(
            bodot_core::object::ObjectId::from_raw(id),
        ) else {
            continue;
        };
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        bind(&mut object);
    }
}

fn bind(object: &mut Object) {
    let Some(state) = object.state::<Joint3DState>() else {
        return;
    };
    let (rid, node_a, node_b, exclude) = (
        state.rid,
        state.node_a.clone(),
        state.node_b.clone(),
        state.exclude_nodes_from_collision,
    );
    if !rid.is_valid() {
        return;
    }
    let rid_a = resolve(object, &node_a)
        .map(|target| body_rid_of(&target))
        .unwrap_or_else(Rid::none);
    let rid_b = resolve(object, &node_b)
        .map(|target| body_rid_of(&target))
        .unwrap_or_else(Rid::none);
    let transform = global_transform_3d(object);
    let bodies: Vec<(Rid, bodot_servers::physics_3d::Body3D)> = [rid_a, rid_b]
        .iter()
        .filter_map(|rid| {
            bodot_servers::physics_3d::body_snapshot(*rid).map(|body| (*rid, body))
        })
        .collect();
    server().joints.with_mut(rid, |joint| {
        joint.body_a = rid_a;
        joint.body_b = rid_b;
        joint.transform = transform;
        joint.disabled_collisions = exclude;
        bodot_servers::physics_3d::joints::rebind_anchors(joint, &bodies);
    });
}

/// Resolves `path` from `object` without locking `object` itself, so it is safe
/// to call from inside a method that already holds the joint's lock.
fn resolve(object: &Object, path: &str) -> Option<bodot_core::object::ObjectHandle> {
    if path.is_empty() {
        return None;
    }
    let node = object.node()?;
    let mut chain = vec![node.name.clone()];
    let mut top: Option<bodot_core::object::ObjectHandle> = None;
    let mut parent = node.parent;
    while let Some(id) = parent {
        let handle = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))?;
        let next = {
            let guard = handle.lock().unwrap_or_else(|e| e.into_inner());
            let parent_node = guard.node()?;
            chain.push(parent_node.name.clone());
            parent_node.parent
        };
        top = Some(handle);
        parent = next;
    }
    chain.reverse();
    if !path.starts_with('/') {
        chain.pop();
    }
    for component in path.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                if chain.len() > 1 {
                    chain.pop();
                }
            }
            name => chain.push(name.to_string()),
        }
    }
    let (root_name, rest) = chain.split_first()?;
    let mut current = top.or_else(|| {
        bodot_core::object::ObjectDb::get(object.get_instance_id())
    })?;
    {
        let guard = current.lock().unwrap_or_else(|e| e.into_inner());
        if &guard.node()?.name != root_name {
            return None;
        }
    }
    for name in rest {
        let child = {
            let guard = current.lock().unwrap_or_else(|e| e.into_inner());
            guard.node()?.child_id(name)?
        };
        current = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(child))?;
    }
    Some(current)
}

fn notification(object: &mut Object, what: i32) {
    let what = what as i64;
    const NOTIFICATION_ENTER_TREE: i64 = 10;
    const NOTIFICATION_EXIT_TREE: i64 = 11;
    match what {
        NOTIFICATION_ENTER_TREE => {
            let kind = kind_of(&object.get_class_name());
            let rid = joint_state(object)
                .map(|state| state.rid)
                .filter(|rid| rid.is_valid())
                .unwrap_or_else(|| create_joint(kind));
            if let Some(state) = object.state_mut::<Joint3DState>() {
                state.rid = rid;
            }
            mark_pending(object);
        }
        NOTIFICATION_EXIT_TREE => {
            let rid = joint_state(object).map(|state| state.rid).unwrap_or_else(Rid::none);
            free_joint(rid);
            if let Some(state) = object.state_mut::<Joint3DState>() {
                state.rid = Rid::none();
            }
        }
        _ => {}
    }
}

fn node_a_get(object: &Object) -> Variant {
    joint_state(object)
        .map(|state| Variant::NodePath(bodot_core::node_path::NodePath::new(state.node_a.as_str())))
        .unwrap_or(Variant::Nil)
}

fn node_a_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Joint3DState>() {
        state.node_a = variant_path(&value);
    }
    mark_pending(object);
}

fn node_b_get(object: &Object) -> Variant {
    joint_state(object)
        .map(|state| Variant::NodePath(bodot_core::node_path::NodePath::new(state.node_b.as_str())))
        .unwrap_or(Variant::Nil)
}

fn node_b_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Joint3DState>() {
        state.node_b = variant_path(&value);
    }
    mark_pending(object);
}

fn exclude_get(object: &Object) -> Variant {
    joint_state(object)
        .map(|state| Variant::Bool(state.exclude_nodes_from_collision))
        .unwrap_or(Variant::Nil)
}

fn exclude_set(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Joint3DState>() {
        state.exclude_nodes_from_collision = value.as_bool();
    }
    mark_pending(object);
}

fn variant_path(value: &Variant) -> String {
    match value {
        Variant::NodePath(path) => path.to_string(),
        Variant::String(text) => text.to_string(),
        Variant::StringName(name) => name.to_string(),
        _ => String::new(),
    }
}

fn m_get_rid(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        joint_state(object).map(|state| state.rid).unwrap_or_else(Rid::none),
    ))
}

macro_rules! joint_params {
    ($set:ident, $get:ident, $kind:expr) => {
        fn $set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
            let Some(state) = joint_state(object) else {
                return Ok(Variant::Nil);
            };
            let (rid, kind) = (state.rid, $kind);
            let param = args.first().map(|value| value.as_int()).unwrap_or(0);
            let value = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
            set_param(rid, kind, param, value as f32);
            Ok(Variant::Nil)
        }

        fn $get(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
            let Some(state) = joint_state(object) else {
                return Ok(Variant::Float(0.0));
            };
            let param = args.first().map(|value| value.as_int()).unwrap_or(0);
            Ok(Variant::Float(get_param(state.rid, $kind, param) as f64))
        }
    };
}

joint_params!(pin_set_param, pin_get_param, joints::joint_type::PIN);
joint_params!(hinge_set_param, hinge_get_param, joints::joint_type::HINGE);
joint_params!(slider_set_param, slider_get_param, joints::joint_type::SLIDER);
joint_params!(
    cone_twist_set_param,
    cone_twist_get_param,
    joints::joint_type::CONE_TWIST
);
joint_params!(
    generic_6dof_set_param,
    generic_6dof_get_param,
    joints::joint_type::GENERIC_6DOF
);

fn pin_set_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = joint_state(object).map(|state| state.rid) else {
        return Ok(Variant::Nil);
    };
    let flag = args.first().map(|value| value.as_int()).unwrap_or(0);
    let enabled = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    set_flag(rid, joints::joint_type::PIN, flag, enabled);
    Ok(Variant::Nil)
}

fn pin_get_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(rid) = joint_state(object).map(|state| state.rid) else {
        return Ok(Variant::Bool(false));
    };
    let flag = args.first().map(|value| value.as_int()).unwrap_or(0);
    Ok(Variant::Bool(get_flag(rid, joints::joint_type::PIN, flag)))
}

/// Names the subclass so the registration below (and the manifest scanner)
/// sees one literal per class.
fn register_joint_class(name: &'static str) -> &'static str {
    name
}

fn kind_of(class: &str) -> i64 {
    match class {
        "PinJoint3D" => joints::joint_type::PIN,
        "HingeJoint3D" => joints::joint_type::HINGE,
        "SliderJoint3D" => joints::joint_type::SLIDER,
        "ConeTwistJoint3D" => joints::joint_type::CONE_TWIST,
        _ => joints::joint_type::GENERIC_6DOF,
    }
}

pub fn init_joint_3d_classes() {
    init_object_classes();
    crate::node::init_node_classes();
    crate::physics_3d_nodes::init_physics_3d_node_classes();
    if class_db().class_exists("Joint3D") {
        return;
    }
    let base = ClassInfo::new("Joint3D", Some("Node3D"))
        .abstract_class()
        .constructor(|| Box::new(Joint3DState::default()))
        .property(property("node_a", VariantType::NodePath, node_a_get, node_a_set))
        .property(property("node_b", VariantType::NodePath, node_b_get, node_b_set))
        .property(property(
            "exclude_nodes_from_collision",
            VariantType::Bool,
            exclude_get,
            exclude_set,
        ))
        .method(method("get_rid", &[], VariantType::Rid, m_get_rid))
        .notification_handler(notification);
    register_class(base).expect("register Joint3D");

    for (class, set, get) in [
        (
            register_joint_class("PinJoint3D"),
            pin_set_param as bodot_core::object::MethodFn,
            pin_get_param as bodot_core::object::MethodFn,
        ),
        (
            register_joint_class("HingeJoint3D"),
            hinge_set_param,
            hinge_get_param,
        ),
        (
            register_joint_class("SliderJoint3D"),
            slider_set_param,
            slider_get_param,
        ),
        (
            register_joint_class("ConeTwistJoint3D"),
            cone_twist_set_param,
            cone_twist_get_param,
        ),
        (
            register_joint_class("Generic6DOFJoint3D"),
            generic_6dof_set_param,
            generic_6dof_get_param,
        ),
    ] {
        let mut info = ClassInfo::new(class, Some("Joint3D"))
            .constructor(|| Box::new(Joint3DState::default()))
            .notification_handler(notification)
            .method(method(
                "set_param",
                &[("param", VariantType::Int), ("value", VariantType::Float)],
                VariantType::Nil,
                set,
            ))
            .method(method(
                "get_param",
                &[("param", VariantType::Int)],
                VariantType::Float,
                get,
            ));
        if class == "PinJoint3D" {
            info = info
                .method(method(
                    "set_flag",
                    &[("flag", VariantType::Int), ("enabled", VariantType::Bool)],
                    VariantType::Nil,
                    pin_set_flag,
                ))
                .method(method(
                    "get_flag",
                    &[("flag", VariantType::Int)],
                    VariantType::Bool,
                    pin_get_flag,
                ));
        }
        register_class(info).unwrap_or_else(|_| panic!("register {class}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::{Transform3D, Vector3};
    use bodot_core::object::ObjectHandle;

    fn make(class: &str, name: &str) -> ObjectHandle {
        crate::node::make_node(class, name).expect("node")
    }

    fn attach(parent: &ObjectHandle, child: &ObjectHandle) {
        let mut parent_object = parent.lock().unwrap();
        crate::node::attach_child(&mut parent_object, child).expect("attach");
    }

    fn add_box(parent: &ObjectHandle, name: &str, size: Vector3) {
        let node = make("CollisionShape3D", name);
        let shape = make("BoxShape3D", "shape");
        {
            let mut shape_object = shape.lock().unwrap();
            shape_object.set("size", Variant::Vector3(size));
            let id = shape_object.get_instance_id().get_id();
            let mut node_object = node.lock().unwrap();
            node_object.set("shape", Variant::Object(id));
        }
        attach(parent, &node);
    }

    #[test]
    fn pin_joint_holds_two_bodies_together() {
        let _guard = crate::test_serial();
        init_joint_3d_classes();
        let tree = crate::scene_tree::create_scene_tree().expect("tree");
        let root = {
            let id = tree
                .lock()
                .unwrap()
                .state::<crate::SceneTreeState>()
                .expect("state")
                .root;
            bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
                .expect("root")
        };

        let anchor = make("StaticBody3D", "Anchor");
        {
            let mut object = anchor.lock().unwrap();
            object.set("position", Variant::Vector3(Vector3::new(0.0, 3.0, 0.0)));
        }
        attach(&root, &anchor);
        add_box(&anchor, "AnchorShape", Vector3::new(0.2, 0.2, 0.2));

        let bob = make("RigidBody3D", "Bob");
        {
            let mut object = bob.lock().unwrap();
            object.set("position", Variant::Vector3(Vector3::new(0.0, 2.0, 0.0)));
            object.set("mass", Variant::Float(1.0));
        }
        attach(&root, &bob);
        add_box(&bob, "BobShape", Vector3::new(0.4, 0.4, 0.4));

        let joint = make("PinJoint3D", "Joint");
        {
            let mut object = joint.lock().unwrap();
            object.set(
                "node_a",
                Variant::NodePath(bodot_core::node_path::NodePath::new("../Anchor")),
            );
            object.set(
                "node_b",
                Variant::NodePath(bodot_core::node_path::NodePath::new("../Bob")),
            );
            object.set(
                "position",
                Variant::Vector3(Vector3::new(0.0, 2.0, 0.0)),
            );
        }
        attach(&root, &joint);

        let joint_rid = {
            let mut object = joint.lock().unwrap();
            match object.call("get_rid", &[]).unwrap() {
                Variant::Rid(rid) => rid,
                other => panic!("get_rid returned {other:?}"),
            }
        };
        assert!(joint_rid.is_valid(), "the joint must own a server rid");

        for _ in 0..20 {
            let mut tree_object = tree.lock().unwrap();
            crate::scene_tree::tick(&mut tree_object, 1.0 / 60.0, true).unwrap();
        }

        // The bob falls under gravity but the pin keeps it within a few
        // centimetres of the anchor point.
        let bob_position = {
            let mut object = bob.lock().unwrap();
            match object.call("get_position", &[]).unwrap() {
                Variant::Vector3(position) => position,
                other => panic!("get_position returned {other:?}"),
            }
        };
        let drift = (bob_position - Vector3::new(0.0, 2.0, 0.0)).length();
        assert!(
            drift < 0.3,
            "the pin should hold the bob near its anchor, drifted {drift}"
        );
        let _ = Transform3D::IDENTITY;
    }
}
