//! `Basis` reflection surface. Upstream: `core/math/basis.h`; signatures and
//! defaults: `doc/classes/Basis.xml` (Godot 4.8). The `order` argument is an
//! `EulerOrder` ordinal; the XML default `2` is `YXZ`.

use super::*;
use bodot_core::math::EulerOrder;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("determinant", &[], &[], T::Float),
    spec_factory(
        "from_euler",
        &[("euler", T::Vector3), ("order", T::Int)],
        &[D::Int(2)],
        T::Basis,
    ),
    spec_factory("from_scale", &[("scale", T::Vector3)], &[], T::Basis),
    spec("get_euler", &[("order", T::Int)], &[D::Int(2)], T::Vector3),
    spec("get_rotation_quaternion", &[], &[], T::Quaternion),
    spec("get_scale", &[], &[], T::Vector3),
    spec("inverse", &[], &[], T::Basis),
    spec("is_conformal", &[], &[], T::Bool),
    spec("is_equal_approx", &[("b", T::Basis)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("is_orthonormal", &[], &[], T::Bool),
    spec_factory(
        "looking_at",
        &[
            ("target", T::Vector3),
            ("up", T::Vector3),
            ("use_model_front", T::Bool),
        ],
        &[D::Vec3(Vector3::UP), D::Bool(false)],
        T::Basis,
    ),
    spec("orthonormalized", &[], &[], T::Basis),
    spec(
        "rotated",
        &[("axis", T::Vector3), ("angle", T::Float)],
        &[],
        T::Basis,
    ),
    spec("scaled", &[("scale", T::Vector3)], &[], T::Basis),
    spec("scaled_local", &[("scale", T::Vector3)], &[], T::Basis),
    spec(
        "slerp",
        &[("to", T::Basis), ("weight", T::Float)],
        &[],
        T::Basis,
    ),
    spec("tdotx", &[("with", T::Vector3)], &[], T::Float),
    spec("tdoty", &[("with", T::Vector3)], &[], T::Float),
    spec("tdotz", &[("with", T::Vector3)], &[], T::Float),
    spec("transposed", &[], &[], T::Basis),
];

fn euler_order(value: i64, method: &str) -> Result<EulerOrder, String> {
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

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Basis>(object, "Basis")?;
    let value = match method {
        "determinant" => Variant::Float(self_value.determinant() as f64),
        "from_euler" => Variant::Basis(Basis::from_euler(
            arg_vec3(args, 0, method)?,
            euler_order(arg_int(args, 1, method)?, method)?,
        )),
        "from_scale" => Variant::Basis(Basis::from_scale(arg_vec3(args, 0, method)?)),
        "get_euler" => {
            Variant::Vector3(self_value.get_euler(euler_order(arg_int(args, 0, method)?, method)?))
        }
        "get_rotation_quaternion" => Variant::Quaternion(self_value.get_rotation_quaternion()),
        "get_scale" => Variant::Vector3(self_value.get_scale()),
        "inverse" => Variant::Basis(self_value.inverse()),
        "is_conformal" => Variant::Bool(self_value.is_conformal()),
        "is_equal_approx" => Variant::Bool(self_value.is_equal_approx(arg_basis(args, 0, method)?)),
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "is_orthonormal" => Variant::Bool(self_value.is_orthonormal()),
        "looking_at" => Variant::Basis(Basis::looking_at(
            arg_vec3(args, 0, method)?,
            arg_vec3(args, 1, method)?,
            arg_bool(args, 2, method)?,
        )),
        "orthonormalized" => Variant::Basis(self_value.orthonormalized()),
        "rotated" => Variant::Basis(
            self_value.rotated(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "scaled" => Variant::Basis(self_value.scaled(arg_vec3(args, 0, method)?)),
        "scaled_local" => Variant::Basis(self_value.scaled_local(arg_vec3(args, 0, method)?)),
        "slerp" => Variant::Basis(
            self_value.slerp(arg_basis(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "tdotx" => Variant::Float(self_value.tdotx(arg_vec3(args, 0, method)?) as f64),
        "tdoty" => Variant::Float(self_value.tdoty(arg_vec3(args, 0, method)?) as f64),
        "tdotz" => Variant::Float(self_value.tdotz(arg_vec3(args, 0, method)?) as f64),
        "transposed" => Variant::Basis(self_value.transposed()),
        other => return Err(format!("Basis has no method '{other}'")),
    };
    Ok(value)
}

fn get_axis(object: &Object, index: usize) -> Variant {
    Variant::Vector3(
        object_value::<Basis>(object, "Basis").map_or(Vector3::ZERO, |b| b.get_column(index)),
    )
}

fn set_axis(object: &mut Object, index: usize, value: Variant) {
    if let (Some(basis), Variant::Vector3(axis)) = (object.state_mut::<Basis>(), value) {
        basis.set_column(index, axis);
    }
}

fn get_x(object: &Object) -> Variant {
    get_axis(object, 0)
}

fn set_x(object: &mut Object, value: Variant) {
    set_axis(object, 0, value);
}

fn get_y(object: &Object) -> Variant {
    get_axis(object, 1)
}

fn set_y(object: &mut Object, value: Variant) {
    set_axis(object, 1, value);
}

fn get_z(object: &Object) -> Variant {
    get_axis(object, 2)
}

fn set_z(object: &mut Object, value: Variant) {
    set_axis(object, 2, value);
}

pub(super) fn register() {
    let info = ClassInfo::new("Basis", Some("Object"))
        .constructor(|| Box::new(Basis::IDENTITY))
        .property(property("x", T::Vector3, get_x, set_x))
        .property(property("y", T::Vector3, get_y, set_y))
        .property(property("z", T::Vector3, get_z, set_z));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Basis").expect("Basis is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Basis");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "get_rotation_quaternion"));
    }

    #[test]
    fn scale_and_euler_use_the_documented_order() {
        let object = object();
        {
            let mut basis = object.lock().unwrap();
            basis.set("x", Variant::Vector3(Vector3::new(2.0, 0.0, 0.0)));
            basis.set("y", Variant::Vector3(Vector3::new(0.0, 3.0, 0.0)));
            basis.set("z", Variant::Vector3(Vector3::new(0.0, 0.0, 4.0)));
        }
        assert_eq!(
            call(&object, "get_scale", &[]),
            Variant::Vector3(Vector3::new(2.0, 3.0, 4.0))
        );
        assert_eq!(
            call(&object, "get_euler", &[Variant::Int(2)]),
            Variant::Vector3(Vector3::ZERO)
        );
    }
}
