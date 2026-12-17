//! `Node3D`, mirroring `scene/3d/node_3d.cpp` for the transform API.

use std::sync::OnceLock;

use bodot_core::math::{Basis, EulerOrder, Quaternion, Transform3D, Vector3};
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, Object, PropertyDef,
    PropertyInfo, PropertyUsage,
};
use bodot_core::variant::{Variant, VariantType};

use crate::node::handle_of;

/// Transform state of a `Node3D`.
///
/// Upstream keeps the euler rotation and scale as authoritative values and rebuilds
/// `local_transform` lazily. We keep the composed transform plus the euler values and
/// mark them stale when the transform or basis is written directly, which gives the
/// same observable results for the API implemented here.
pub struct Node3DState {
    pub transform: Transform3D,
    pub euler_rotation: Vector3,
    pub rotation_order: EulerOrder,
    pub euler_valid: bool,
}

impl Default for Node3DState {
    fn default() -> Self {
        Self {
            transform: Transform3D::IDENTITY,
            euler_rotation: Vector3::ZERO,
            rotation_order: EulerOrder::YXZ,
            euler_valid: true,
        }
    }
}

impl Node3DState {
    fn rotation(&mut self) -> Vector3 {
        if !self.euler_valid {
            self.euler_rotation = self.transform.basis.get_euler(self.rotation_order);
            self.euler_valid = true;
        }
        self.euler_rotation
    }

    fn apply_rotation_and_scale(&mut self, rotation: Vector3, scale: Vector3) {
        self.transform.basis =
            Basis::from_euler(rotation, self.rotation_order) * Basis::from_scale(scale);
        self.euler_rotation = rotation;
        self.euler_valid = true;
    }
}

pub fn init_node3d_class() {
    crate::node::init_node_classes();
    register_node3d_class();
}

/// Registers `Node3D` assuming `Node` is already registered.
///
/// `node::init_node_classes` calls this directly, so it must not call back into
/// that function: `OnceLock` is not reentrant and the two would deadlock.
pub(crate) fn register_node3d_class() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("Node3D") {
            return;
        }
        let mut builder = ClassInfo::new("Node3D", Some("Node"))
            .constructor(|| Box::new(Node3DState::default()))
            .property(PropertyDef {
                info: PropertyInfo::new("position", VariantType::Vector3),
                getter: Some(get_position),
                setter: Some(set_position),
                default: Some(Variant::Vector3(Vector3::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("rotation", VariantType::Vector3),
                getter: Some(get_rotation),
                setter: Some(set_rotation),
                default: Some(Variant::Vector3(Vector3::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("rotation_degrees", VariantType::Vector3),
                getter: Some(get_rotation_degrees),
                setter: Some(set_rotation_degrees),
                default: Some(Variant::Vector3(Vector3::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("rotation_order", VariantType::Int),
                getter: Some(get_rotation_order),
                setter: Some(set_rotation_order),
                default: Some(Variant::Int(EulerOrder::YXZ as i64)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("quaternion", VariantType::Quaternion),
                getter: Some(get_quaternion),
                setter: Some(set_quaternion),
                default: Some(Variant::Quaternion(Quaternion::IDENTITY)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("basis", VariantType::Basis),
                getter: Some(get_basis),
                setter: Some(set_basis),
                default: Some(Variant::Basis(Basis::IDENTITY)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("scale", VariantType::Vector3),
                getter: Some(get_scale),
                setter: Some(set_scale),
                default: Some(Variant::Vector3(Vector3::ONE)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("transform", VariantType::Transform3D),
                getter: Some(get_transform),
                setter: Some(set_transform),
                default: Some(Variant::Transform3D(Transform3D::IDENTITY)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_position", VariantType::Vector3),
                getter: Some(get_global_position),
                setter: Some(set_global_position),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_basis", VariantType::Basis),
                getter: Some(get_global_basis),
                setter: Some(set_global_basis),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_rotation", VariantType::Vector3),
                getter: Some(get_global_rotation),
                setter: Some(set_global_rotation),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_rotation_degrees", VariantType::Vector3),
                getter: Some(get_global_rotation_degrees),
                setter: Some(set_global_rotation_degrees),
                default: None,
            })
            .property(PropertyDef {
                info: PropertyInfo::new("global_transform", VariantType::Transform3D),
                getter: Some(get_global_transform),
                setter: Some(set_global_transform),
                default: None,
            });

        for (name, args, ret, call) in methods() {
            builder = builder.method(method(name, args, ret, call));
        }
        builder = builder.method(method_with_defaults(
            "look_at",
            &[
                ("target", VariantType::Vector3),
                ("up", VariantType::Vector3),
                ("use_model_front", VariantType::Bool),
            ],
            &[
                Variant::Vector3(Vector3::new(0.0, 1.0, 0.0)),
                Variant::Bool(false),
            ],
            VariantType::Nil,
            m_look_at,
        ));
        builder = builder.method(method_with_defaults(
            "look_at_from_position",
            &[
                ("position", VariantType::Vector3),
                ("target", VariantType::Vector3),
                ("up", VariantType::Vector3),
                ("use_model_front", VariantType::Bool),
            ],
            &[
                Variant::Vector3(Vector3::new(0.0, 1.0, 0.0)),
                Variant::Bool(false),
            ],
            VariantType::Nil,
            m_look_at_from_position,
        ));
        register_class(builder).unwrap();
        for name in [
            "global_position",
            "global_basis",
            "global_rotation",
            "global_rotation_degrees",
            "global_transform",
        ] {
            class_db().set_property_usage("Node3D", name, PropertyUsage::NONE);
        }
    });
}

type Method = (
    &'static str,
    &'static [(&'static str, VariantType)],
    VariantType,
    fn(&mut Object, &[Variant]) -> std::result::Result<Variant, String>,
);

fn methods() -> Vec<Method> {
    vec![
        ("get_position", &[], VariantType::Vector3, m_get_position),
        (
            "set_position",
            &[("position", VariantType::Vector3)],
            VariantType::Nil,
            m_set_position,
        ),
        ("get_rotation", &[], VariantType::Vector3, m_get_rotation),
        (
            "set_rotation",
            &[("euler_radians", VariantType::Vector3)],
            VariantType::Nil,
            m_set_rotation,
        ),
        (
            "get_rotation_degrees",
            &[],
            VariantType::Vector3,
            m_get_rotation_degrees,
        ),
        (
            "set_rotation_degrees",
            &[("euler_degrees", VariantType::Vector3)],
            VariantType::Nil,
            m_set_rotation_degrees,
        ),
        (
            "get_rotation_order",
            &[],
            VariantType::Int,
            m_get_rotation_order,
        ),
        (
            "set_rotation_order",
            &[("order", VariantType::Int)],
            VariantType::Nil,
            m_set_rotation_order,
        ),
        (
            "get_quaternion",
            &[],
            VariantType::Quaternion,
            m_get_quaternion,
        ),
        (
            "set_quaternion",
            &[("quaternion", VariantType::Quaternion)],
            VariantType::Nil,
            m_set_quaternion,
        ),
        ("get_basis", &[], VariantType::Basis, m_get_basis),
        (
            "set_basis",
            &[("basis", VariantType::Basis)],
            VariantType::Nil,
            m_set_basis,
        ),
        ("get_scale", &[], VariantType::Vector3, m_get_scale),
        (
            "set_scale",
            &[("scale", VariantType::Vector3)],
            VariantType::Nil,
            m_set_scale,
        ),
        (
            "get_transform",
            &[],
            VariantType::Transform3D,
            m_get_transform,
        ),
        (
            "set_transform",
            &[("local", VariantType::Transform3D)],
            VariantType::Nil,
            m_set_transform,
        ),
        (
            "get_global_transform",
            &[],
            VariantType::Transform3D,
            m_get_global_transform,
        ),
        (
            "set_global_transform",
            &[("global", VariantType::Transform3D)],
            VariantType::Nil,
            m_set_global_transform,
        ),
        (
            "get_global_position",
            &[],
            VariantType::Vector3,
            m_get_global_position,
        ),
        (
            "set_global_position",
            &[("position", VariantType::Vector3)],
            VariantType::Nil,
            m_set_global_position,
        ),
        (
            "get_global_basis",
            &[],
            VariantType::Basis,
            m_get_global_basis,
        ),
        (
            "set_global_basis",
            &[("basis", VariantType::Basis)],
            VariantType::Nil,
            m_set_global_basis,
        ),
        (
            "get_global_rotation",
            &[],
            VariantType::Vector3,
            m_get_global_rotation,
        ),
        (
            "set_global_rotation",
            &[("euler_radians", VariantType::Vector3)],
            VariantType::Nil,
            m_set_global_rotation,
        ),
        (
            "get_global_rotation_degrees",
            &[],
            VariantType::Vector3,
            m_get_global_rotation_degrees,
        ),
        (
            "set_global_rotation_degrees",
            &[("euler_degrees", VariantType::Vector3)],
            VariantType::Nil,
            m_set_global_rotation_degrees,
        ),
        (
            "rotate",
            &[("axis", VariantType::Vector3), ("angle", VariantType::Float)],
            VariantType::Nil,
            m_rotate,
        ),
        (
            "global_rotate",
            &[("axis", VariantType::Vector3), ("angle", VariantType::Float)],
            VariantType::Nil,
            m_global_rotate,
        ),
        (
            "global_scale",
            &[("scale", VariantType::Vector3)],
            VariantType::Nil,
            m_global_scale,
        ),
        (
            "global_translate",
            &[("offset", VariantType::Vector3)],
            VariantType::Nil,
            m_global_translate,
        ),
        (
            "rotate_object_local",
            &[("axis", VariantType::Vector3), ("angle", VariantType::Float)],
            VariantType::Nil,
            m_rotate_object_local,
        ),
        (
            "scale_object_local",
            &[("scale", VariantType::Vector3)],
            VariantType::Nil,
            m_scale_object_local,
        ),
        (
            "translate_object_local",
            &[("offset", VariantType::Vector3)],
            VariantType::Nil,
            m_translate_object_local,
        ),
        (
            "rotate_x",
            &[("angle", VariantType::Float)],
            VariantType::Nil,
            m_rotate_x,
        ),
        (
            "rotate_y",
            &[("angle", VariantType::Float)],
            VariantType::Nil,
            m_rotate_y,
        ),
        (
            "rotate_z",
            &[("angle", VariantType::Float)],
            VariantType::Nil,
            m_rotate_z,
        ),
        (
            "translate",
            &[("offset", VariantType::Vector3)],
            VariantType::Nil,
            m_translate,
        ),
        ("orthonormalize", &[], VariantType::Nil, m_orthonormalize),
        ("set_identity", &[], VariantType::Nil, m_set_identity),
        (
            "to_local",
            &[("global_point", VariantType::Vector3)],
            VariantType::Vector3,
            m_to_local,
        ),
        (
            "to_global",
            &[("local_point", VariantType::Vector3)],
            VariantType::Vector3,
            m_to_global,
        ),
        (
            "get_parent_node_3d",
            &[],
            VariantType::Object,
            m_get_parent_node_3d,
        ),
    ]
}

fn state(object: &Object) -> Option<&Node3DState> {
    object.state::<Node3DState>()
}

fn state_mut(object: &mut Object) -> Option<&mut Node3DState> {
    object.state_mut::<Node3DState>()
}

fn local_transform(object: &Object) -> Transform3D {
    state(object)
        .map(|s| s.transform)
        .unwrap_or(Transform3D::IDENTITY)
}

/// Composes the transforms of every `Node3D` ancestor.
fn parent_global_transform(object: &Object) -> Transform3D {
    let mut chain = Vec::new();
    let mut cursor = object.node().and_then(|n| n.parent);
    while let Some(id) = cursor {
        let Some(parent) = handle_of(id) else { break };
        let parent_obj = parent.lock().unwrap_or_else(|e| e.into_inner());
        match parent_obj.state::<Node3DState>() {
            Some(parent_state) => chain.push(parent_state.transform),
            None => break,
        }
        cursor = parent_obj.node().and_then(|n| n.parent);
    }
    let mut result = Transform3D::IDENTITY;
    for transform in chain.into_iter().rev() {
        result = result * transform;
    }
    result
}

pub(crate) fn global_transform_of(object: &Object) -> Transform3D {
    parent_global_transform(object) * local_transform(object)
}

fn set_local(object: &mut Object, transform: Transform3D) {
    if let Some(state) = state_mut(object) {
        state.transform = transform;
        state.euler_valid = false;
    }
}

pub(crate) fn set_global_transform_of(object: &mut Object, transform: Transform3D) {
    set_global(object, transform);
}

fn set_global(object: &mut Object, transform: Transform3D) {
    let local = parent_global_transform(object).affine_inverse() * transform;
    set_local(object, local);
}

fn degrees_to_radians(v: Vector3) -> Vector3 {
    Vector3::new(
        bodot_core::math::deg_to_rad(v.x),
        bodot_core::math::deg_to_rad(v.y),
        bodot_core::math::deg_to_rad(v.z),
    )
}

fn radians_to_degrees(v: Vector3) -> Vector3 {
    Vector3::new(
        bodot_core::math::rad_to_deg(v.x),
        bodot_core::math::rad_to_deg(v.y),
        bodot_core::math::rad_to_deg(v.z),
    )
}

fn vec3_arg(args: &[Variant], index: usize) -> Option<Vector3> {
    match args.get(index) {
        Some(Variant::Vector3(v)) => Some(*v),
        _ => None,
    }
}

fn float_arg(args: &[Variant], index: usize) -> f32 {
    args.get(index).map(|v| v.as_float() as f32).unwrap_or(0.0)
}

fn get_position(object: &Object) -> Variant {
    Variant::Vector3(local_transform(object).origin)
}

fn set_position(object: &mut Object, value: Variant) {
    if let Variant::Vector3(position) = value {
        if let Some(state) = state_mut(object) {
            state.transform.origin = position;
        }
    }
}

fn get_rotation(object: &Object) -> Variant {
    let mut snapshot = match state(object) {
        Some(s) => Node3DState {
            transform: s.transform,
            euler_rotation: s.euler_rotation,
            rotation_order: s.rotation_order,
            euler_valid: s.euler_valid,
        },
        None => return Variant::Vector3(Vector3::ZERO),
    };
    Variant::Vector3(snapshot.rotation())
}

fn set_rotation(object: &mut Object, value: Variant) {
    if let Variant::Vector3(rotation) = value {
        if let Some(state) = state_mut(object) {
            let scale = state.transform.basis.get_scale();
            state.apply_rotation_and_scale(rotation, scale);
        }
    }
}

fn get_rotation_degrees(object: &Object) -> Variant {
    match get_rotation(object) {
        Variant::Vector3(v) => Variant::Vector3(radians_to_degrees(v)),
        other => other,
    }
}

fn set_rotation_degrees(object: &mut Object, value: Variant) {
    if let Variant::Vector3(degrees) = value {
        set_rotation(object, Variant::Vector3(degrees_to_radians(degrees)));
    }
}

fn get_rotation_order(object: &Object) -> Variant {
    Variant::Int(state(object).map(|s| s.rotation_order as i64).unwrap_or(0))
}

fn set_rotation_order(object: &mut Object, value: Variant) {
    let order = match value.as_int() {
        0 => EulerOrder::XYZ,
        1 => EulerOrder::XZY,
        2 => EulerOrder::YXZ,
        3 => EulerOrder::YZX,
        4 => EulerOrder::ZXY,
        5 => EulerOrder::ZYX,
        _ => return,
    };
    if let Some(state) = state_mut(object) {
        state.rotation_order = order;
        state.euler_rotation = state.transform.basis.get_euler(order);
        state.euler_valid = true;
    }
}

fn get_quaternion(object: &Object) -> Variant {
    Variant::Quaternion(local_transform(object).basis.get_quaternion())
}

fn set_quaternion(object: &mut Object, value: Variant) {
    if let Variant::Quaternion(quaternion) = value {
        if let Some(state) = state_mut(object) {
            state.transform.basis = Basis::from_quaternion(quaternion);
            state.euler_valid = false;
        }
    }
}

fn get_basis(object: &Object) -> Variant {
    Variant::Basis(local_transform(object).basis)
}

fn set_basis(object: &mut Object, value: Variant) {
    if let Variant::Basis(basis) = value {
        if let Some(state) = state_mut(object) {
            state.transform.basis = basis;
            state.euler_valid = false;
        }
    }
}

fn get_scale(object: &Object) -> Variant {
    Variant::Vector3(local_transform(object).basis.get_scale())
}

fn set_scale(object: &mut Object, value: Variant) {
    if let Variant::Vector3(scale) = value {
        if let Some(state) = state_mut(object) {
            let rotation = state.rotation();
            state.apply_rotation_and_scale(rotation, scale);
        }
    }
}

fn get_transform(object: &Object) -> Variant {
    Variant::Transform3D(local_transform(object))
}

fn set_transform(object: &mut Object, value: Variant) {
    if let Variant::Transform3D(transform) = value {
        set_local(object, transform);
    }
}

fn get_global_transform(object: &Object) -> Variant {
    Variant::Transform3D(global_transform_of(object))
}

fn set_global_transform(object: &mut Object, value: Variant) {
    if let Variant::Transform3D(transform) = value {
        set_global(object, transform);
    }
}

fn get_global_position(object: &Object) -> Variant {
    Variant::Vector3(global_transform_of(object).origin)
}

fn set_global_position(object: &mut Object, value: Variant) {
    if let Variant::Vector3(position) = value {
        let mut transform = global_transform_of(object);
        transform.origin = position;
        set_global(object, transform);
    }
}

fn get_global_basis(object: &Object) -> Variant {
    Variant::Basis(global_transform_of(object).basis)
}

fn set_global_basis(object: &mut Object, value: Variant) {
    if let Variant::Basis(basis) = value {
        let mut transform = global_transform_of(object);
        transform.basis = basis;
        set_global(object, transform);
    }
}

fn get_global_rotation(object: &Object) -> Variant {
    let order = state(object)
        .map(|s| s.rotation_order)
        .unwrap_or(EulerOrder::YXZ);
    Variant::Vector3(global_transform_of(object).basis.get_euler(order))
}

fn set_global_rotation(object: &mut Object, value: Variant) {
    if let Variant::Vector3(rotation) = value {
        let order = state(object)
            .map(|s| s.rotation_order)
            .unwrap_or(EulerOrder::YXZ);
        let mut transform = global_transform_of(object);
        transform.basis =
            Basis::from_euler(rotation, order) * Basis::from_scale(transform.basis.get_scale());
        set_global(object, transform);
    }
}

fn get_global_rotation_degrees(object: &Object) -> Variant {
    match get_global_rotation(object) {
        Variant::Vector3(v) => Variant::Vector3(radians_to_degrees(v)),
        other => other,
    }
}

fn set_global_rotation_degrees(object: &mut Object, value: Variant) {
    if let Variant::Vector3(degrees) = value {
        set_global_rotation(object, Variant::Vector3(degrees_to_radians(degrees)));
    }
}

macro_rules! getter {
    ($name:ident => $f:ident) => {
        fn $name(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
            Ok($f(object))
        }
    };
}

getter!(m_get_position => get_position);
getter!(m_get_rotation => get_rotation);
getter!(m_get_rotation_degrees => get_rotation_degrees);
getter!(m_get_rotation_order => get_rotation_order);
getter!(m_get_quaternion => get_quaternion);
getter!(m_get_basis => get_basis);
getter!(m_get_scale => get_scale);
getter!(m_get_transform => get_transform);
getter!(m_get_global_transform => get_global_transform);
getter!(m_get_global_position => get_global_position);
getter!(m_get_global_basis => get_global_basis);
getter!(m_get_global_rotation => get_global_rotation);
getter!(m_get_global_rotation_degrees => get_global_rotation_degrees);

fn m_set_position(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(position) = vec3_arg(args, 0) {
        set_position(object, Variant::Vector3(position));
    }
    Ok(Variant::Nil)
}

fn m_set_rotation(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(rotation) = vec3_arg(args, 0) {
        set_rotation(object, Variant::Vector3(rotation));
    }
    Ok(Variant::Nil)
}

fn m_set_rotation_degrees(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(degrees) = vec3_arg(args, 0) {
        set_rotation_degrees(object, Variant::Vector3(degrees));
    }
    Ok(Variant::Nil)
}

fn m_set_rotation_order(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    set_rotation_order(
        object,
        Variant::Int(args.first().map(|v| v.as_int()).unwrap_or(0)),
    );
    Ok(Variant::Nil)
}

fn m_set_quaternion(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Quaternion(quaternion)) = args.first() {
        set_quaternion(object, Variant::Quaternion(*quaternion));
    }
    Ok(Variant::Nil)
}

fn m_set_basis(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(Variant::Basis(basis)) = args.first() {
        set_basis(object, Variant::Basis(*basis));
    }
    Ok(Variant::Nil)
}

fn m_set_scale(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(scale) = vec3_arg(args, 0) {
        set_scale(object, Variant::Vector3(scale));
    }
    Ok(Variant::Nil)
}

fn m_set_transform(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(Variant::Transform3D(transform)) = args.first() {
        set_transform(object, Variant::Transform3D(*transform));
    }
    Ok(Variant::Nil)
}

fn m_set_global_transform(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Transform3D(transform)) = args.first() {
        set_global_transform(object, Variant::Transform3D(*transform));
    }
    Ok(Variant::Nil)
}

fn m_set_global_position(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(position) = vec3_arg(args, 0) {
        set_global_position(object, Variant::Vector3(position));
    }
    Ok(Variant::Nil)
}

fn m_set_global_basis(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(Variant::Basis(basis)) = args.first() {
        set_global_basis(object, Variant::Basis(*basis));
    }
    Ok(Variant::Nil)
}

fn m_set_global_rotation(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(rotation) = vec3_arg(args, 0) {
        set_global_rotation(object, Variant::Vector3(rotation));
    }
    Ok(Variant::Nil)
}

fn m_set_global_rotation_degrees(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    if let Some(degrees) = vec3_arg(args, 0) {
        set_global_rotation_degrees(object, Variant::Vector3(degrees));
    }
    Ok(Variant::Nil)
}

fn m_rotate(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let axis = vec3_arg(args, 0).ok_or_else(|| "rotate: expected Vector3 axis".to_string())?;
    let angle = float_arg(args, 1);
    let mut transform = local_transform(object);
    transform.basis = transform.basis.rotated(axis, angle);
    set_local(object, transform);
    Ok(Variant::Nil)
}

fn m_global_rotate(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let axis = vec3_arg(args, 0)
        .ok_or_else(|| "global_rotate: expected Vector3 axis".to_string())?;
    let angle = float_arg(args, 1);
    let mut transform = global_transform_of(object);
    transform.basis = transform.basis.rotated(axis, angle);
    set_global(object, transform);
    Ok(Variant::Nil)
}

fn m_global_scale(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let scale = vec3_arg(args, 0).ok_or_else(|| "global_scale: expected Vector3".to_string())?;
    let mut transform = global_transform_of(object);
    transform.basis.scale(scale);
    set_global(object, transform);
    Ok(Variant::Nil)
}

fn m_global_translate(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let offset =
        vec3_arg(args, 0).ok_or_else(|| "global_translate: expected Vector3".to_string())?;
    let mut transform = global_transform_of(object);
    transform.origin += offset;
    set_global(object, transform);
    Ok(Variant::Nil)
}

fn m_rotate_object_local(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let axis =
        vec3_arg(args, 0).ok_or_else(|| "rotate_object_local: expected Vector3".to_string())?;
    let angle = float_arg(args, 1);
    let mut transform = local_transform(object);
    // `Basis::rotate_local` is `rotated(axis, angle) * basis` upstream.
    transform.basis = Basis::from_axis_angle(axis, angle) * transform.basis;
    set_local(object, transform);
    Ok(Variant::Nil)
}

fn m_scale_object_local(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let scale =
        vec3_arg(args, 0).ok_or_else(|| "scale_object_local: expected Vector3".to_string())?;
    let mut transform = local_transform(object);
    transform.basis.scale_local(scale);
    set_local(object, transform);
    Ok(Variant::Nil)
}

fn m_translate_object_local(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let offset =
        vec3_arg(args, 0).ok_or_else(|| "translate_object_local: expected Vector3".to_string())?;
    let transform = local_transform(object).translated_local(offset);
    set_local(object, transform);
    Ok(Variant::Nil)
}

fn m_rotate_x(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    m_rotate(
        object,
        &[
            Variant::Vector3(Vector3::new(1.0, 0.0, 0.0)),
            Variant::Float(float_arg(args, 0) as f64),
        ],
    )
}

fn m_rotate_y(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    m_rotate(
        object,
        &[
            Variant::Vector3(Vector3::new(0.0, 1.0, 0.0)),
            Variant::Float(float_arg(args, 0) as f64),
        ],
    )
}

fn m_rotate_z(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    m_rotate(
        object,
        &[
            Variant::Vector3(Vector3::new(0.0, 0.0, 1.0)),
            Variant::Float(float_arg(args, 0) as f64),
        ],
    )
}

fn m_translate(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let offset = vec3_arg(args, 0).ok_or_else(|| "translate: expected Vector3".to_string())?;
    let transform = local_transform(object).translated(offset);
    set_local(object, transform);
    Ok(Variant::Nil)
}

fn m_orthonormalize(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let mut transform = local_transform(object);
    transform.basis = transform.basis.orthonormalized();
    set_local(object, transform);
    Ok(Variant::Nil)
}

fn m_set_identity(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    set_local(object, Transform3D::IDENTITY);
    Ok(Variant::Nil)
}

fn m_to_local(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let point = vec3_arg(args, 0).ok_or_else(|| "to_local: expected Vector3".to_string())?;
    Ok(Variant::Vector3(
        global_transform_of(object).affine_inverse().xform(point),
    ))
}

fn m_to_global(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let point = vec3_arg(args, 0).ok_or_else(|| "to_global: expected Vector3".to_string())?;
    Ok(Variant::Vector3(global_transform_of(object).xform(point)))
}

fn m_look_at(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let target = vec3_arg(args, 0).ok_or_else(|| "look_at: expected Vector3".to_string())?;
    let up = vec3_arg(args, 1).unwrap_or(Vector3::new(0.0, 1.0, 0.0));
    let use_model_front = args.get(2).map(|v| v.as_bool()).unwrap_or(false);
    let transform = global_transform_of(object);
    if transform.origin == target {
        return Ok(Variant::Nil);
    }
    set_global(object, transform.looking_at(target, up, use_model_front));
    Ok(Variant::Nil)
}

fn m_look_at_from_position(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let position =
        vec3_arg(args, 0).ok_or_else(|| "look_at_from_position: expected Vector3".to_string())?;
    let target =
        vec3_arg(args, 1).ok_or_else(|| "look_at_from_position: expected Vector3".to_string())?;
    let up = vec3_arg(args, 2).unwrap_or(Vector3::new(0.0, 1.0, 0.0));
    let use_model_front = args.get(3).map(|v| v.as_bool()).unwrap_or(false);
    if position == target {
        return Ok(Variant::Nil);
    }
    let mut transform = global_transform_of(object);
    transform.origin = position;
    set_global(object, transform.looking_at(target, up, use_model_front));
    Ok(Variant::Nil)
}

fn m_get_parent_node_3d(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let parent_id = object.node().and_then(|n| n.parent);
    let Some(parent_id) = parent_id else {
        return Ok(Variant::Nil);
    };
    let Some(parent) = handle_of(parent_id) else {
        return Ok(Variant::Nil);
    };
    let is_3d = parent
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<Node3DState>()
        .is_some();
    Ok(if is_3d {
        Variant::Object(parent_id)
    } else {
        Variant::Nil
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{attach_child, make_node};
    use bodot_core::object::ObjectHandle;

    fn v3(x: f32, y: f32, z: f32) -> Variant {
        Variant::Vector3(Vector3::new(x, y, z))
    }

    fn unwrap_vec3(v: Variant) -> Vector3 {
        match v {
            Variant::Vector3(v) => v,
            other => panic!("expected Vector3, got {other:?}"),
        }
    }

    fn approx(a: Vector3, b: Vector3) -> bool {
        (a - b).length() < 0.001
    }

    fn setup() -> (ObjectHandle, ObjectHandle) {
        init_node3d_class();
        let parent = make_node("Node3D", "Parent").unwrap();
        let child = make_node("Node3D", "Child").unwrap();
        {
            let mut parent_obj = parent.lock().unwrap();
            parent_obj.set("position", v3(0.0, 10.0, 0.0));
            attach_child(&mut parent_obj, &child).unwrap();
        }
        (parent, child)
    }

    #[test]
    fn global_composition_and_rotation() {
        let (parent, child) = setup();
        {
            let mut parent_obj = parent.lock().unwrap();
            parent_obj.set("rotation", v3(0.0, std::f32::consts::FRAC_PI_2, 0.0));
        }
        {
            let mut child_obj = child.lock().unwrap();
            child_obj.set("position", v3(0.0, 0.0, -2.0));
            let global = unwrap_vec3(child_obj.call("get_global_position", &[]).unwrap());
            assert!(approx(global, Vector3::new(-2.0, 10.0, 0.0)), "got {global:?}");
            let local = unwrap_vec3(child_obj.call("get_rotation", &[]).unwrap());
            assert!(approx(local, Vector3::ZERO), "got {local:?}");
            let global_rotation = unwrap_vec3(child_obj.call("get_global_rotation", &[]).unwrap());
            assert!(
                (global_rotation.y - std::f32::consts::FRAC_PI_2).abs() < 0.001,
                "got {global_rotation:?}"
            );
        }
        {
            let mut child_obj = child.lock().unwrap();
            child_obj
                .call("set_global_position", &[v3(0.0, 0.0, 0.0)])
                .unwrap();
            let local = unwrap_vec3(child_obj.call("get_position", &[]).unwrap());
            assert!(approx(local, Vector3::new(0.0, -10.0, 0.0)), "got {local:?}");
        }
    }

    #[test]
    fn rotation_and_scale_roundtrip() {
        let (_parent, node) = setup();
        let mut obj = node.lock().unwrap();
        obj.set("rotation", v3(0.1, 0.7, -0.3));
        let rotation = unwrap_vec3(obj.call("get_rotation", &[]).unwrap());
        assert!(approx(rotation, Vector3::new(0.1, 0.7, -0.3)), "got {rotation:?}");
        let degrees = unwrap_vec3(obj.call("get_rotation_degrees", &[]).unwrap());
        assert!(approx(
            degrees,
            Vector3::new(
                bodot_core::math::rad_to_deg(0.1),
                bodot_core::math::rad_to_deg(0.7),
                bodot_core::math::rad_to_deg(-0.3)
            )
        ));
        obj.set("scale", v3(2.0, 3.0, 4.0));
        let scale = unwrap_vec3(obj.call("get_scale", &[]).unwrap());
        assert!(approx(scale, Vector3::new(2.0, 3.0, 4.0)), "got {scale:?}");
        let rotation = unwrap_vec3(obj.call("get_rotation", &[]).unwrap());
        assert!(approx(rotation, Vector3::new(0.1, 0.7, -0.3)), "got {rotation:?}");
        obj.call("rotate_x", &[Variant::Float(std::f64::consts::FRAC_PI_2)])
            .unwrap();
        let position = unwrap_vec3(obj.call("get_position", &[]).unwrap());
        assert!(approx(position, Vector3::ZERO), "got {position:?}");
    }

    #[test]
    fn look_at_and_parent_query() {
        let (parent, node) = setup();
        let mut obj = node.lock().unwrap();
        obj.call("look_at", &[v3(0.0, 10.0, -5.0)]).unwrap();
        let global = obj.call("get_global_transform", &[]).unwrap();
        let Variant::Transform3D(transform) = global else { panic!("expected transform") };
        // Godot looks down -Z, so the basis Z axis points back at the viewer.
        let forward = -transform.basis.get_column(2);
        let target = (Vector3::new(0.0, 10.0, -5.0) - transform.origin).normalized();
        assert!(approx(forward.normalized(), target), "got {forward:?}");
        let parent_id = parent.lock().unwrap().get_instance_id().get_id();
        assert_eq!(
            obj.call("get_parent_node_3d", &[]).unwrap(),
            Variant::Object(parent_id)
        );
        assert_eq!(
            obj.call("to_local", &[Variant::Vector3(transform.origin)]).unwrap(),
            v3(0.0, 0.0, 0.0)
        );
    }
}
