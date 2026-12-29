//! `Transform2D` reflection surface. Upstream: `core/math/transform_2d.h`;
//! signatures and defaults: `doc/classes/Transform2D.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("affine_inverse", &[], &[], T::Transform2D),
    spec("basis_xform", &[("v", T::Vector2)], &[], T::Vector2),
    spec("basis_xform_inv", &[("v", T::Vector2)], &[], T::Vector2),
    spec("determinant", &[], &[], T::Float),
    spec("get_origin", &[], &[], T::Vector2),
    spec("get_rotation", &[], &[], T::Float),
    spec("get_scale", &[], &[], T::Vector2),
    spec("get_skew", &[], &[], T::Float),
    spec(
        "interpolate_with",
        &[("xform", T::Transform2D), ("weight", T::Float)],
        &[],
        T::Transform2D,
    ),
    spec("inverse", &[], &[], T::Transform2D),
    spec("is_conformal", &[], &[], T::Bool),
    spec(
        "is_equal_approx",
        &[("xform", T::Transform2D)],
        &[],
        T::Bool,
    ),
    spec("is_finite", &[], &[], T::Bool),
    spec(
        "looking_at",
        &[("target", T::Vector2)],
        &[D::Vec2(Vector2::ZERO)],
        T::Transform2D,
    ),
    spec("orthonormalized", &[], &[], T::Transform2D),
    spec("rotated", &[("angle", T::Float)], &[], T::Transform2D),
    spec("rotated_local", &[("angle", T::Float)], &[], T::Transform2D),
    spec("scaled", &[("scale", T::Vector2)], &[], T::Transform2D),
    spec(
        "scaled_local",
        &[("scale", T::Vector2)],
        &[],
        T::Transform2D,
    ),
    spec("translated", &[("offset", T::Vector2)], &[], T::Transform2D),
    spec(
        "translated_local",
        &[("offset", T::Vector2)],
        &[],
        T::Transform2D,
    ),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Transform2D>(object, "Transform2D")?;
    let value = match method {
        "affine_inverse" => Variant::Transform2D(self_value.affine_inverse()),
        "basis_xform" => Variant::Vector2(self_value.basis_xform(arg_vec2(args, 0, method)?)),
        "basis_xform_inv" => {
            Variant::Vector2(self_value.basis_xform_inv(arg_vec2(args, 0, method)?))
        }
        "determinant" => Variant::Float(self_value.determinant() as f64),
        "get_origin" => Variant::Vector2(self_value.get_origin()),
        "get_rotation" => Variant::Float(self_value.get_rotation() as f64),
        "get_scale" => Variant::Vector2(self_value.get_scale()),
        "get_skew" => Variant::Float(self_value.get_skew() as f64),
        "interpolate_with" => Variant::Transform2D(self_value.interpolate_with(
            arg_transform2d(args, 0, method)?,
            arg_float(args, 1, method)?,
        )),
        "inverse" => Variant::Transform2D(self_value.inverse()),
        "is_conformal" => Variant::Bool(self_value.is_conformal()),
        "is_equal_approx" => {
            Variant::Bool(self_value.is_equal_approx(arg_transform2d(args, 0, method)?))
        }
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "looking_at" => Variant::Transform2D(self_value.looking_at(arg_vec2(args, 0, method)?)),
        "orthonormalized" => Variant::Transform2D(self_value.orthonormalized()),
        "rotated" => Variant::Transform2D(self_value.rotated(arg_float(args, 0, method)?)),
        "rotated_local" => {
            Variant::Transform2D(self_value.rotated_local(arg_float(args, 0, method)?))
        }
        "scaled" => Variant::Transform2D(self_value.scaled(arg_vec2(args, 0, method)?)),
        "scaled_local" => Variant::Transform2D(self_value.scaled_local(arg_vec2(args, 0, method)?)),
        "translated" => Variant::Transform2D(self_value.translated(arg_vec2(args, 0, method)?)),
        "translated_local" => {
            Variant::Transform2D(self_value.translated_local(arg_vec2(args, 0, method)?))
        }
        other => return Err(format!("Transform2D has no method '{other}'")),
    };
    Ok(value)
}

fn get_origin(object: &Object) -> Variant {
    Variant::Vector2(
        object_value::<Transform2D>(object, "Transform2D")
            .map_or(Vector2::ZERO, |t| t.get_origin()),
    )
}

fn set_origin(object: &mut Object, value: Variant) {
    if let (Some(transform), Variant::Vector2(origin)) = (object.state_mut::<Transform2D>(), value)
    {
        transform.set_origin(origin);
    }
}

fn get_x(object: &Object) -> Variant {
    Variant::Vector2(
        object_value::<Transform2D>(object, "Transform2D").map_or(Vector2::ZERO, |t| t.columns[0]),
    )
}

fn set_x(object: &mut Object, value: Variant) {
    if let (Some(transform), Variant::Vector2(axis)) = (object.state_mut::<Transform2D>(), value) {
        transform.columns[0] = axis;
    }
}

fn get_y(object: &Object) -> Variant {
    Variant::Vector2(
        object_value::<Transform2D>(object, "Transform2D").map_or(Vector2::ZERO, |t| t.columns[1]),
    )
}

fn set_y(object: &mut Object, value: Variant) {
    if let (Some(transform), Variant::Vector2(axis)) = (object.state_mut::<Transform2D>(), value) {
        transform.columns[1] = axis;
    }
}

pub(super) fn register() {
    let info = ClassInfo::new("Transform2D", Some("Object"))
        .constructor(|| Box::new(Transform2D::IDENTITY))
        .property(property("x", T::Vector2, get_x, set_x))
        .property(property("y", T::Vector2, get_y, set_y))
        .property(property("origin", T::Vector2, get_origin, set_origin));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Transform2D").expect("Transform2D is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Transform2D");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "basis_xform_inv"));
    }

    #[test]
    fn translation_and_inverse_round_trip() {
        let object = object();
        object
            .lock()
            .unwrap()
            .set("origin", Variant::Vector2(Vector2::new(3.0, 4.0)));
        let point = Variant::Vector2(Vector2::new(1.0, 1.0));
        assert_eq!(
            call(&object, "basis_xform", std::slice::from_ref(&point)),
            Variant::Vector2(Vector2::new(1.0, 1.0))
        );
        assert_eq!(call(&object, "determinant", &[]), Variant::Float(1.0));
        match call(&object, "inverse", &[]) {
            Variant::Transform2D(inverse) => {
                assert_eq!(inverse.get_origin(), Vector2::new(-3.0, -4.0))
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
