//! `Transform3D` reflection surface. Upstream: `core/math/transform_3d.h`;
//! signatures and defaults: `doc/classes/Transform3D.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("affine_inverse", &[], &[], T::Transform3D),
    spec(
        "interpolate_with",
        &[("xform", T::Transform3D), ("weight", T::Float)],
        &[],
        T::Transform3D,
    ),
    spec("inverse", &[], &[], T::Transform3D),
    spec(
        "is_equal_approx",
        &[("xform", T::Transform3D)],
        &[],
        T::Bool,
    ),
    spec("is_finite", &[], &[], T::Bool),
    spec(
        "looking_at",
        &[
            ("target", T::Vector3),
            ("up", T::Vector3),
            ("use_model_front", T::Bool),
        ],
        &[D::Vec3(Vector3::UP), D::Bool(false)],
        T::Transform3D,
    ),
    spec("orthonormalized", &[], &[], T::Transform3D),
    spec(
        "rotated",
        &[("axis", T::Vector3), ("angle", T::Float)],
        &[],
        T::Transform3D,
    ),
    spec(
        "rotated_local",
        &[("axis", T::Vector3), ("angle", T::Float)],
        &[],
        T::Transform3D,
    ),
    spec("scaled", &[("scale", T::Vector3)], &[], T::Transform3D),
    spec(
        "scaled_local",
        &[("scale", T::Vector3)],
        &[],
        T::Transform3D,
    ),
    spec("translated", &[("offset", T::Vector3)], &[], T::Transform3D),
    spec(
        "translated_local",
        &[("offset", T::Vector3)],
        &[],
        T::Transform3D,
    ),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Transform3D>(object, "Transform3D")?;
    let value = match method {
        "affine_inverse" => Variant::Transform3D(self_value.affine_inverse()),
        "interpolate_with" => Variant::Transform3D(self_value.interpolate_with(
            arg_transform3d(args, 0, method)?,
            arg_float(args, 1, method)?,
        )),
        "inverse" => Variant::Transform3D(self_value.inverse()),
        "is_equal_approx" => {
            Variant::Bool(self_value.is_equal_approx(arg_transform3d(args, 0, method)?))
        }
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "looking_at" => Variant::Transform3D(self_value.looking_at(
            arg_vec3(args, 0, method)?,
            arg_vec3(args, 1, method)?,
            arg_bool(args, 2, method)?,
        )),
        "orthonormalized" => Variant::Transform3D(self_value.orthonormalized()),
        "rotated" => Variant::Transform3D(
            self_value.rotated(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "rotated_local" => Variant::Transform3D(
            self_value.rotated_local(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "scaled" => Variant::Transform3D(self_value.scaled(arg_vec3(args, 0, method)?)),
        "scaled_local" => Variant::Transform3D(self_value.scaled_local(arg_vec3(args, 0, method)?)),
        "translated" => Variant::Transform3D(self_value.translated(arg_vec3(args, 0, method)?)),
        "translated_local" => {
            Variant::Transform3D(self_value.translated_local(arg_vec3(args, 0, method)?))
        }
        other => return Err(format!("Transform3D has no method '{other}'")),
    };
    Ok(value)
}

fn get_basis(object: &Object) -> Variant {
    Variant::Basis(
        object_value::<Transform3D>(object, "Transform3D").map_or(Basis::IDENTITY, |t| t.basis),
    )
}

fn set_basis(object: &mut Object, value: Variant) {
    if let (Some(transform), Variant::Basis(basis)) = (object.state_mut::<Transform3D>(), value) {
        transform.basis = basis;
    }
}

fn get_origin(object: &Object) -> Variant {
    Variant::Vector3(
        object_value::<Transform3D>(object, "Transform3D").map_or(Vector3::ZERO, |t| t.origin),
    )
}

fn set_origin(object: &mut Object, value: Variant) {
    if let (Some(transform), Variant::Vector3(origin)) = (object.state_mut::<Transform3D>(), value)
    {
        transform.origin = origin;
    }
}

pub(super) fn register() {
    let info = ClassInfo::new("Transform3D", Some("Object"))
        .constructor(|| Box::new(Transform3D::IDENTITY))
        .property(property("basis", T::Basis, get_basis, set_basis))
        .property(property("origin", T::Vector3, get_origin, set_origin));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Transform3D").expect("Transform3D is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Transform3D");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "translated_local"));
    }

    #[test]
    fn translation_and_inverse_round_trip() {
        let object = object();
        object
            .lock()
            .unwrap()
            .set("origin", Variant::Vector3(Vector3::new(1.0, 2.0, 3.0)));
        assert_eq!(
            call(&object, "translated", &[Variant::Vector3(Vector3::RIGHT)]),
            Variant::Transform3D(Transform3D::new(
                Basis::IDENTITY,
                Vector3::new(2.0, 2.0, 3.0)
            ))
        );
        match call(&object, "inverse", &[]) {
            Variant::Transform3D(inverse) => {
                assert_eq!(inverse.origin, Vector3::new(-1.0, -2.0, -3.0))
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
