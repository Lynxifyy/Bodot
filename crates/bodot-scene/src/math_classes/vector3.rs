//! `Vector3` reflection surface. Upstream: `core/math/vector3.h`; signatures
//! and defaults: `doc/classes/Vector3.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Vector3),
    spec("angle_to", &[("to", T::Vector3)], &[], T::Float),
    spec(
        "bezier_derivative",
        &[
            ("control_1", T::Vector3),
            ("control_2", T::Vector3),
            ("end", T::Vector3),
            ("t", T::Float),
        ],
        &[],
        T::Vector3,
    ),
    spec(
        "bezier_interpolate",
        &[
            ("control_1", T::Vector3),
            ("control_2", T::Vector3),
            ("end", T::Vector3),
            ("t", T::Float),
        ],
        &[],
        T::Vector3,
    ),
    spec("bounce", &[("n", T::Vector3)], &[], T::Vector3),
    spec("ceil", &[], &[], T::Vector3),
    spec(
        "clamp",
        &[("min", T::Vector3), ("max", T::Vector3)],
        &[],
        T::Vector3,
    ),
    spec(
        "clampf",
        &[("min", T::Float), ("max", T::Float)],
        &[],
        T::Vector3,
    ),
    spec("cross", &[("with", T::Vector3)], &[], T::Vector3),
    spec(
        "cubic_interpolate",
        &[
            ("b", T::Vector3),
            ("pre_a", T::Vector3),
            ("post_b", T::Vector3),
            ("weight", T::Float),
        ],
        &[],
        T::Vector3,
    ),
    spec(
        "cubic_interpolate_in_time",
        &[
            ("b", T::Vector3),
            ("pre_a", T::Vector3),
            ("post_b", T::Vector3),
            ("weight", T::Float),
            ("b_t", T::Float),
            ("pre_a_t", T::Float),
            ("post_b_t", T::Float),
        ],
        &[],
        T::Vector3,
    ),
    spec("direction_to", &[("to", T::Vector3)], &[], T::Vector3),
    spec("distance_squared_to", &[("to", T::Vector3)], &[], T::Float),
    spec("distance_to", &[("to", T::Vector3)], &[], T::Float),
    spec("dot", &[("with", T::Vector3)], &[], T::Float),
    spec("floor", &[], &[], T::Vector3),
    spec("inverse", &[], &[], T::Vector3),
    spec("is_equal_approx", &[("to", T::Vector3)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("is_normalized", &[], &[], T::Bool),
    spec("is_zero_approx", &[], &[], T::Bool),
    spec("length", &[], &[], T::Float),
    spec("length_squared", &[], &[], T::Float),
    spec(
        "lerp",
        &[("to", T::Vector3), ("weight", T::Float)],
        &[],
        T::Vector3,
    ),
    spec(
        "limit_length",
        &[("length", T::Float)],
        &[D::Float(1.0)],
        T::Vector3,
    ),
    spec("max", &[("with", T::Vector3)], &[], T::Vector3),
    spec("max_axis_index", &[], &[], T::Int),
    spec("maxf", &[("with", T::Float)], &[], T::Vector3),
    spec("min", &[("with", T::Vector3)], &[], T::Vector3),
    spec("min_axis_index", &[], &[], T::Int),
    spec("minf", &[("with", T::Float)], &[], T::Vector3),
    spec(
        "move_toward",
        &[("to", T::Vector3), ("delta", T::Float)],
        &[],
        T::Vector3,
    ),
    spec("normalized", &[], &[], T::Vector3),
    spec_factory("octahedron_decode", &[("uv", T::Vector2)], &[], T::Vector3),
    spec("octahedron_encode", &[], &[], T::Vector2),
    spec("outer", &[("with", T::Vector3)], &[], T::Basis),
    spec("posmod", &[("mod", T::Float)], &[], T::Vector3),
    spec("posmodv", &[("modv", T::Vector3)], &[], T::Vector3),
    spec("project", &[("b", T::Vector3)], &[], T::Vector3),
    spec("reflect", &[("n", T::Vector3)], &[], T::Vector3),
    spec(
        "rotated",
        &[("axis", T::Vector3), ("angle", T::Float)],
        &[],
        T::Vector3,
    ),
    spec("round", &[], &[], T::Vector3),
    spec("sign", &[], &[], T::Vector3),
    spec(
        "signed_angle_to",
        &[("to", T::Vector3), ("axis", T::Vector3)],
        &[],
        T::Float,
    ),
    spec(
        "slerp",
        &[("to", T::Vector3), ("weight", T::Float)],
        &[],
        T::Vector3,
    ),
    spec("slide", &[("n", T::Vector3)], &[], T::Vector3),
    spec("snapped", &[("step", T::Vector3)], &[], T::Vector3),
    spec("snappedf", &[("step", T::Float)], &[], T::Vector3),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Vector3>(object, "Vector3")?;
    let value = match method {
        "abs" => Variant::Vector3(self_value.abs()),
        "angle_to" => Variant::Float(self_value.angle_to(arg_vec3(args, 0, method)?) as f64),
        "bezier_derivative" => Variant::Vector3(self_value.bezier_derivative(
            arg_vec3(args, 0, method)?,
            arg_vec3(args, 1, method)?,
            arg_vec3(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "bezier_interpolate" => Variant::Vector3(self_value.bezier_interpolate(
            arg_vec3(args, 0, method)?,
            arg_vec3(args, 1, method)?,
            arg_vec3(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "bounce" => Variant::Vector3(self_value.bounce(arg_vec3(args, 0, method)?)),
        "ceil" => Variant::Vector3(self_value.ceil()),
        "clamp" => Variant::Vector3(
            self_value.clamp(arg_vec3(args, 0, method)?, arg_vec3(args, 1, method)?),
        ),
        "clampf" => Variant::Vector3(
            self_value.clampf(arg_float(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "cross" => Variant::Vector3(self_value.cross(arg_vec3(args, 0, method)?)),
        "cubic_interpolate" => Variant::Vector3(self_value.cubic_interpolate(
            arg_vec3(args, 0, method)?,
            arg_vec3(args, 1, method)?,
            arg_vec3(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "cubic_interpolate_in_time" => Variant::Vector3(self_value.cubic_interpolate_in_time(
            arg_vec3(args, 0, method)?,
            arg_vec3(args, 1, method)?,
            arg_vec3(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_float(args, 4, method)?,
            arg_float(args, 5, method)?,
            arg_float(args, 6, method)?,
        )),
        "direction_to" => Variant::Vector3(self_value.direction_to(arg_vec3(args, 0, method)?)),
        "distance_squared_to" => {
            Variant::Float(self_value.distance_squared_to(arg_vec3(args, 0, method)?) as f64)
        }
        "distance_to" => Variant::Float(self_value.distance_to(arg_vec3(args, 0, method)?) as f64),
        "dot" => Variant::Float(self_value.dot(arg_vec3(args, 0, method)?) as f64),
        "floor" => Variant::Vector3(self_value.floor()),
        "inverse" => Variant::Vector3(self_value.inverse()),
        "is_equal_approx" => Variant::Bool(self_value.is_equal_approx(arg_vec3(args, 0, method)?)),
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "is_normalized" => Variant::Bool(self_value.is_normalized()),
        "is_zero_approx" => Variant::Bool(self_value.is_zero_approx()),
        "length" => Variant::Float(self_value.length() as f64),
        "length_squared" => Variant::Float(self_value.length_squared() as f64),
        "lerp" => Variant::Vector3(
            self_value.lerp(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "limit_length" => {
            Variant::Vector3(self_value.limit_length(Some(arg_float(args, 0, method)?)))
        }
        "max" => Variant::Vector3(self_value.max(arg_vec3(args, 0, method)?)),
        "max_axis_index" => Variant::Int(self_value.max_axis_index() as i64),
        "maxf" => Variant::Vector3(self_value.maxf(arg_float(args, 0, method)?)),
        "min" => Variant::Vector3(self_value.min(arg_vec3(args, 0, method)?)),
        "min_axis_index" => Variant::Int(self_value.min_axis_index() as i64),
        "minf" => Variant::Vector3(self_value.minf(arg_float(args, 0, method)?)),
        "move_toward" => Variant::Vector3(
            self_value.move_toward(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "normalized" => Variant::Vector3(self_value.normalized()),
        "octahedron_decode" => {
            Variant::Vector3(Vector3::octahedron_decode(arg_vec2(args, 0, method)?))
        }
        "octahedron_encode" => Variant::Vector2(self_value.octahedron_encode()),
        "outer" => Variant::Basis(self_value.outer(arg_vec3(args, 0, method)?)),
        "posmod" => Variant::Vector3(self_value.posmod(arg_float(args, 0, method)?)),
        "posmodv" => Variant::Vector3(self_value.posmodv(arg_vec3(args, 0, method)?)),
        "project" => Variant::Vector3(self_value.project(arg_vec3(args, 0, method)?)),
        "reflect" => Variant::Vector3(self_value.reflect(arg_vec3(args, 0, method)?)),
        "rotated" => Variant::Vector3(
            self_value.rotated(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "round" => Variant::Vector3(self_value.round()),
        "sign" => Variant::Vector3(self_value.sign()),
        "signed_angle_to" => Variant::Float(
            self_value.signed_angle_to(arg_vec3(args, 0, method)?, arg_vec3(args, 1, method)?)
                as f64,
        ),
        "slerp" => Variant::Vector3(
            self_value.slerp(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "slide" => Variant::Vector3(self_value.slide(arg_vec3(args, 0, method)?)),
        "snapped" => Variant::Vector3(self_value.snapped(arg_vec3(args, 0, method)?)),
        "snappedf" => Variant::Vector3(self_value.snappedf(arg_float(args, 0, method)?)),
        other => return Err(format!("Vector3 has no method '{other}'")),
    };
    Ok(value)
}

fn get_axis(object: &Object, index: usize) -> Variant {
    let value = object_value::<Vector3>(object, "Vector3").unwrap_or(Vector3::ZERO);
    Variant::Float(value[index] as f64)
}

fn set_axis(object: &mut Object, index: usize, value: f64) {
    if let Some(vector) = object.state_mut::<Vector3>() {
        vector[index] = value as f32;
    }
}

fn get_x(object: &Object) -> Variant {
    get_axis(object, 0)
}

fn set_x(object: &mut Object, value: Variant) {
    set_axis(object, 0, value.as_float());
}

fn get_y(object: &Object) -> Variant {
    get_axis(object, 1)
}

fn set_y(object: &mut Object, value: Variant) {
    set_axis(object, 1, value.as_float());
}

fn get_z(object: &Object) -> Variant {
    get_axis(object, 2)
}

fn set_z(object: &mut Object, value: Variant) {
    set_axis(object, 2, value.as_float());
}

pub(super) fn register() {
    let info = ClassInfo::new("Vector3", Some("Object"))
        .constructor(|| Box::new(Vector3::ZERO))
        .property(property("x", T::Float, get_x, set_x))
        .property(property("y", T::Float, get_y, set_y))
        .property(property("z", T::Float, get_z, set_z));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Vector3").expect("Vector3 is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Vector3");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "octahedron_encode"));
    }

    #[test]
    fn cross_and_signed_angles_are_real() {
        let object = object();
        {
            let mut vector = object.lock().unwrap();
            vector.set("x", Variant::Float(1.0));
        }
        assert_eq!(
            call(&object, "cross", &[Variant::Vector3(Vector3::UP)]),
            Variant::Vector3(Vector3::BACK)
        );
        assert_eq!(
            call(
                &object,
                "signed_angle_to",
                &[
                    Variant::Vector3(Vector3::UP),
                    Variant::Vector3(Vector3::BACK)
                ]
            ),
            Variant::Float(std::f32::consts::FRAC_PI_2 as f64)
        );
    }

    #[test]
    fn octahedron_round_trip() {
        let object = object();
        object.lock().unwrap().set("x", Variant::Float(1.0));
        let encoded = call(&object, "octahedron_encode", &[]);
        let decoded = object
            .lock()
            .unwrap()
            .call("octahedron_decode", &[encoded])
            .unwrap();
        match decoded {
            Variant::Vector3(vector) => assert!(vector.is_equal_approx(Vector3::RIGHT)),
            other => panic!("unexpected {other:?}"),
        }
    }
}
