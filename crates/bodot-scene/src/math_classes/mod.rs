//! Core math builtins as `ClassDB`-visible classes.
//!
//! Upstream declares these types in `core/math/*.h`; their public surfaces and
//! defaults come from `doc/classes/<Type>.xml`. The runtime representation stays
//! `Variant`, while an `Object` created as e.g. `"Vector2"` owns the typed value
//! in its native state. Methods dispatch through one name-aware handler per
//! class, following the `String`/`StringName` builtin pattern.

use bodot_core::math::{
    Aabb, Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D,
    Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i,
};
use bodot_core::object::{class_db, named_method, ClassInfo, MethodFlags, NamedMethodFn, Object};
use bodot_core::variant::{Variant, VariantType as T};

mod aabb;
mod basis_class;
mod color_class;
mod integer_vector2;
mod integer_vector3;
mod integer_vector4;
mod plane_class;
mod projection_class;
mod quaternion_class;
mod rect2;
mod rect2i;
mod transform_2d;
mod transform_3d;
mod vector2;
mod vector3;
mod vector4;

/// An optional-argument default from the class XML.
#[derive(Clone, Copy)]
pub(crate) enum D {
    Int(i64),
    Float(f32),
    Bool(bool),
    Vec2(Vector2),
    Vec3(Vector3),
    Color(Color),
}

impl D {
    fn to_variant(self) -> Variant {
        match self {
            D::Int(value) => Variant::Int(value),
            D::Float(value) => Variant::Float(value as f64),
            D::Bool(value) => Variant::Bool(value),
            D::Vec2(value) => Variant::Vector2(value),
            D::Vec3(value) => Variant::Vector3(value),
            D::Color(value) => Variant::Color(value),
        }
    }
}

pub(crate) struct MethodSpec {
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
    flags: MethodFlags,
}

pub(crate) const fn spec(
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
) -> MethodSpec {
    MethodSpec {
        name,
        args,
        defaults,
        returns,
        flags: MethodFlags(MethodFlags::NORMAL | MethodFlags::CONST),
    }
}

/// Static factory such as `Vector2.from_angle`; it does not read instance state.
pub(crate) const fn spec_factory(
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
) -> MethodSpec {
    MethodSpec {
        name,
        args,
        defaults,
        returns,
        flags: MethodFlags(MethodFlags::NORMAL | MethodFlags::STATIC),
    }
}

pub(crate) fn register_builtin(
    mut info: ClassInfo,
    methods: &[MethodSpec],
    handler: NamedMethodFn,
) {
    bodot_core::object::init_object_classes();
    if class_db().class_exists(info.name.as_str()) {
        return;
    }
    for method in methods {
        let defaults: Vec<Variant> = method.defaults.iter().map(|d| d.to_variant()).collect();
        info = info.method(named_method(
            method.name,
            method.args,
            &defaults,
            method.returns,
            method.flags,
            handler,
        ));
    }
    bodot_core::object::register_class(info).expect("register math builtin");
}

pub(crate) fn object_value<T: Copy + 'static>(object: &Object, class: &str) -> Result<T, String> {
    object
        .state::<T>()
        .copied()
        .ok_or_else(|| format!("{class} object has no native value"))
}

fn wrong_type(method: &str, index: usize, expected: &str, got: &Variant) -> String {
    format!(
        "{method} argument {index} expected {expected}, got {}",
        got.type_name()
    )
}

fn required<'a>(args: &'a [Variant], index: usize, method: &str) -> Result<&'a Variant, String> {
    args.get(index)
        .ok_or_else(|| format!("{method} is missing argument {index}"))
}

pub(crate) fn arg_float(args: &[Variant], index: usize, method: &str) -> Result<f32, String> {
    match required(args, index, method)? {
        Variant::Float(value) => Ok(*value as f32),
        Variant::Int(value) => Ok(*value as f32),
        other => Err(wrong_type(method, index, "float", other)),
    }
}

pub(crate) fn arg_int(args: &[Variant], index: usize, method: &str) -> Result<i64, String> {
    match required(args, index, method)? {
        Variant::Int(value) => Ok(*value),
        other => Err(wrong_type(method, index, "int", other)),
    }
}

pub(crate) fn arg_bool(args: &[Variant], index: usize, method: &str) -> Result<bool, String> {
    match required(args, index, method)? {
        Variant::Bool(value) => Ok(*value),
        other => Err(wrong_type(method, index, "bool", other)),
    }
}

pub(crate) fn arg_vec2(args: &[Variant], index: usize, method: &str) -> Result<Vector2, String> {
    match required(args, index, method)? {
        Variant::Vector2(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Vector2", other)),
    }
}

pub(crate) fn arg_vec3(args: &[Variant], index: usize, method: &str) -> Result<Vector3, String> {
    match required(args, index, method)? {
        Variant::Vector3(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Vector3", other)),
    }
}

pub(crate) fn arg_vec4(args: &[Variant], index: usize, method: &str) -> Result<Vector4, String> {
    match required(args, index, method)? {
        Variant::Vector4(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Vector4", other)),
    }
}

pub(crate) fn arg_rect2(args: &[Variant], index: usize, method: &str) -> Result<Rect2, String> {
    match required(args, index, method)? {
        Variant::Rect2(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Rect2", other)),
    }
}

pub(crate) fn arg_aabb(args: &[Variant], index: usize, method: &str) -> Result<Aabb, String> {
    match required(args, index, method)? {
        Variant::Aabb(value) => Ok(*value),
        other => Err(wrong_type(method, index, "AABB", other)),
    }
}

pub(crate) fn arg_basis(args: &[Variant], index: usize, method: &str) -> Result<Basis, String> {
    match required(args, index, method)? {
        Variant::Basis(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Basis", other)),
    }
}

pub(crate) fn arg_transform2d(
    args: &[Variant],
    index: usize,
    method: &str,
) -> Result<Transform2D, String> {
    match required(args, index, method)? {
        Variant::Transform2D(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Transform2D", other)),
    }
}

pub(crate) fn arg_transform3d(
    args: &[Variant],
    index: usize,
    method: &str,
) -> Result<Transform3D, String> {
    match required(args, index, method)? {
        Variant::Transform3D(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Transform3D", other)),
    }
}

pub(crate) fn euler_order(
    value: i64,
    method: &str,
) -> Result<bodot_core::math::EulerOrder, String> {
    use bodot_core::math::EulerOrder;
    match value {
        0 => Ok(EulerOrder::XYZ),
        1 => Ok(EulerOrder::XZY),
        2 => Ok(EulerOrder::YXZ),
        3 => Ok(EulerOrder::YZX),
        4 => Ok(EulerOrder::ZXY),
        5 => Ok(EulerOrder::ZYX),
        other => Err(format!("{method} has invalid Euler order {other}")),
    }
}

pub(crate) fn arg_vec2i(args: &[Variant], index: usize, method: &str) -> Result<Vector2i, String> {
    match required(args, index, method)? {
        Variant::Vector2i(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Vector2i", other)),
    }
}

pub(crate) fn arg_vec3i(args: &[Variant], index: usize, method: &str) -> Result<Vector3i, String> {
    match required(args, index, method)? {
        Variant::Vector3i(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Vector3i", other)),
    }
}

pub(crate) fn arg_vec4i(args: &[Variant], index: usize, method: &str) -> Result<Vector4i, String> {
    match required(args, index, method)? {
        Variant::Vector4i(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Vector4i", other)),
    }
}

pub(crate) fn arg_rect2i(args: &[Variant], index: usize, method: &str) -> Result<Rect2i, String> {
    match required(args, index, method)? {
        Variant::Rect2i(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Rect2i", other)),
    }
}

pub(crate) fn arg_quaternion(
    args: &[Variant],
    index: usize,
    method: &str,
) -> Result<Quaternion, String> {
    match required(args, index, method)? {
        Variant::Quaternion(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Quaternion", other)),
    }
}

pub(crate) fn arg_plane(args: &[Variant], index: usize, method: &str) -> Result<Plane, String> {
    match required(args, index, method)? {
        Variant::Plane(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Plane", other)),
    }
}

pub(crate) fn arg_color(args: &[Variant], index: usize, method: &str) -> Result<Color, String> {
    match required(args, index, method)? {
        Variant::Color(value) => Ok(*value),
        other => Err(wrong_type(method, index, "Color", other)),
    }
}

pub(crate) fn arg_string(args: &[Variant], index: usize, method: &str) -> Result<String, String> {
    match required(args, index, method)? {
        Variant::String(value) => Ok(value.to_string()),
        other => Err(wrong_type(method, index, "String", other)),
    }
}

pub(crate) fn init_math_classes() {
    vector2::register();
    vector3::register();
    vector4::register();
    rect2::register();
    aabb::register();
    basis_class::register();
    transform_2d::register();
    transform_3d::register();
    integer_vector2::register();
    integer_vector3::register();
    integer_vector4::register();
    rect2i::register();
    quaternion_class::register();
    projection_class::register();
    plane_class::register();
    color_class::register();
}
