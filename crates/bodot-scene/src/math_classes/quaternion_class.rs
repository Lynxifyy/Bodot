//! `Quaternion` reflection surface. Upstream: `core/math/quaternion.h`;
//! signatures and defaults: `doc/classes/Quaternion.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("angle_to", &[("to", T::Quaternion)], &[], T::Float),
    spec("dot", &[("with", T::Quaternion)], &[], T::Float),
    spec("exp", &[], &[], T::Quaternion),
    spec_factory("from_euler", &[("euler", T::Vector3)], &[], T::Quaternion),
    spec("get_angle", &[], &[], T::Float),
    spec("get_axis", &[], &[], T::Vector3),
    spec("get_euler", &[("order", T::Int)], &[D::Int(2)], T::Vector3),
    spec("inverse", &[], &[], T::Quaternion),
    spec("is_equal_approx", &[("to", T::Quaternion)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("is_normalized", &[], &[], T::Bool),
    spec("length", &[], &[], T::Float),
    spec("length_squared", &[], &[], T::Float),
    spec("log", &[], &[], T::Quaternion),
    spec("normalized", &[], &[], T::Quaternion),
    spec(
        "slerp",
        &[("to", T::Quaternion), ("weight", T::Float)],
        &[],
        T::Quaternion,
    ),
    spec(
        "slerpni",
        &[("to", T::Quaternion), ("weight", T::Float)],
        &[],
        T::Quaternion,
    ),
    spec(
        "spherical_cubic_interpolate",
        &[
            ("b", T::Quaternion),
            ("pre_a", T::Quaternion),
            ("post_b", T::Quaternion),
            ("weight", T::Float),
        ],
        &[],
        T::Quaternion,
    ),
    spec(
        "spherical_cubic_interpolate_in_time",
        &[
            ("b", T::Quaternion),
            ("pre_a", T::Quaternion),
            ("post_b", T::Quaternion),
            ("weight", T::Float),
            ("b_t", T::Float),
            ("pre_a_t", T::Float),
            ("post_b_t", T::Float),
        ],
        &[],
        T::Quaternion,
    ),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Quaternion>(object, "Quaternion")?;
    let result = match method {
        "angle_to" => Variant::Float(value.angle_to(arg_quaternion(args, 0, method)?) as f64),
        "dot" => Variant::Float(value.dot(arg_quaternion(args, 0, method)?) as f64),
        "exp" => Variant::Quaternion(value.exp()),
        "from_euler" => Variant::Quaternion(Quaternion::from_euler(
            arg_vec3(args, 0, method)?,
            bodot_core::math::EulerOrder::YXZ,
        )),
        "get_angle" => Variant::Float(value.get_angle() as f64),
        "get_axis" => Variant::Vector3(value.get_axis()),
        "get_euler" => {
            Variant::Vector3(value.get_euler(euler_order(arg_int(args, 0, method)?, method)?))
        }
        "inverse" => Variant::Quaternion(value.inverse()),
        "is_equal_approx" => Variant::Bool(value.is_equal_approx(arg_quaternion(args, 0, method)?)),
        "is_finite" => Variant::Bool(value.is_finite()),
        "is_normalized" => Variant::Bool(value.is_normalized()),
        "length" => Variant::Float(value.length() as f64),
        "length_squared" => Variant::Float(value.length_squared() as f64),
        "log" => Variant::Quaternion(value.log()),
        "normalized" => Variant::Quaternion(value.normalized()),
        "slerp" => Variant::Quaternion(value.slerp(
            arg_quaternion(args, 0, method)?,
            arg_float(args, 1, method)?,
        )),
        "slerpni" => Variant::Quaternion(value.slerpni(
            arg_quaternion(args, 0, method)?,
            arg_float(args, 1, method)?,
        )),
        "spherical_cubic_interpolate" => Variant::Quaternion(value.spherical_cubic_interpolate(
            arg_quaternion(args, 0, method)?,
            arg_quaternion(args, 1, method)?,
            arg_quaternion(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "spherical_cubic_interpolate_in_time" => {
            Variant::Quaternion(value.spherical_cubic_interpolate_in_time(
                arg_quaternion(args, 0, method)?,
                arg_quaternion(args, 1, method)?,
                arg_quaternion(args, 2, method)?,
                arg_float(args, 3, method)?,
                arg_float(args, 4, method)?,
                arg_float(args, 5, method)?,
                arg_float(args, 6, method)?,
            ))
        }
        other => return Err(format!("Quaternion has no method '{other}'")),
    };
    Ok(result)
}

fn axis(value: Quaternion, index: usize) -> f32 {
    match index {
        0 => value.x,
        1 => value.y,
        2 => value.z,
        _ => value.w,
    }
}

fn get_axis(object: &Object, index: usize) -> Variant {
    Variant::Float(
        object_value::<Quaternion>(object, "Quaternion").map_or(0.0, |q| axis(q, index)) as f64,
    )
}

fn set_axis(object: &mut Object, index: usize, value: f32) {
    if let Some(quaternion) = object.state_mut::<Quaternion>() {
        match index {
            0 => quaternion.x = value,
            1 => quaternion.y = value,
            2 => quaternion.z = value,
            _ => quaternion.w = value,
        }
    }
}

macro_rules! axis_property {
    ($get:ident, $set:ident, $index:literal) => {
        fn $get(object: &Object) -> Variant {
            get_axis(object, $index)
        }

        fn $set(object: &mut Object, value: Variant) {
            set_axis(object, $index, value.as_float() as f32);
        }
    };
}

axis_property!(get_x, set_x, 0);
axis_property!(get_y, set_y, 1);
axis_property!(get_z, set_z, 2);
axis_property!(get_w, set_w, 3);

pub(super) fn register() {
    let info = ClassInfo::new("Quaternion", Some("Object"))
        .constructor(|| Box::new(Quaternion::IDENTITY))
        .property(property("x", T::Float, get_x, set_x))
        .property(property("y", T::Float, get_y, set_y))
        .property(property("z", T::Float, get_z, set_z))
        .property(property("w", T::Float, get_w, set_w));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::EulerOrder;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Quaternion").expect("Quaternion is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Quaternion");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 19, "XML method count changed");
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "spherical_cubic_interpolate"));
    }

    #[test]
    fn quaternion_components_and_default_euler_args() {
        let object = object();
        {
            let mut quaternion = object.lock().unwrap();
            quaternion.set("x", Variant::Float(0.1));
            quaternion.set("y", Variant::Float(0.2));
            quaternion.set("z", Variant::Float(0.3));
            quaternion.set("w", Variant::Float(0.9));
        }
        let mut quaternion = object.lock().unwrap();
        assert!(matches!(quaternion.get("x"), Variant::Float(v) if (v - 0.1).abs() < 1e-6));
        assert!(matches!(quaternion.get("y"), Variant::Float(v) if (v - 0.2).abs() < 1e-6));
        assert!(matches!(quaternion.get("z"), Variant::Float(v) if (v - 0.3).abs() < 1e-6));
        assert!(matches!(quaternion.get("w"), Variant::Float(v) if (v - 0.9).abs() < 1e-6));
        assert!(matches!(
            quaternion.call("get_euler", &[]).unwrap(),
            Variant::Vector3(_)
        ));
    }

    #[test]
    fn euler_and_slerp_round_trip() {
        let object = object();
        let rotation = Quaternion::from_euler(
            Vector3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0),
            EulerOrder::YXZ,
        );
        object
            .lock()
            .unwrap()
            .set("y", Variant::Float(rotation.y as f64));
        object
            .lock()
            .unwrap()
            .set("w", Variant::Float(rotation.w as f64));
        match call(&object, "get_euler", &[Variant::Int(2)]) {
            Variant::Vector3(euler) => {
                assert!((euler.y - std::f32::consts::FRAC_PI_2).abs() < 1e-5)
            }
            other => panic!("unexpected {other:?}"),
        }
        let half = call(
            &object,
            "slerp",
            &[
                Variant::Quaternion(Quaternion::IDENTITY),
                Variant::Float(0.5),
            ],
        );
        match half {
            Variant::Quaternion(half) => assert!(half.is_normalized()),
            other => panic!("unexpected {other:?}"),
        }
    }
}
