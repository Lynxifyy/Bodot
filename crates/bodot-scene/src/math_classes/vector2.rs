//! `Vector2` reflection surface. Upstream: `core/math/vector2.h`; signatures
//! and defaults: `doc/classes/Vector2.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Vector2),
    spec("angle", &[], &[], T::Float),
    spec("angle_to", &[("to", T::Vector2)], &[], T::Float),
    spec("angle_to_point", &[("to", T::Vector2)], &[], T::Float),
    spec("aspect", &[], &[], T::Float),
    spec(
        "bezier_derivative",
        &[
            ("control_1", T::Vector2),
            ("control_2", T::Vector2),
            ("end", T::Vector2),
            ("t", T::Float),
        ],
        &[],
        T::Vector2,
    ),
    spec(
        "bezier_interpolate",
        &[
            ("control_1", T::Vector2),
            ("control_2", T::Vector2),
            ("end", T::Vector2),
            ("t", T::Float),
        ],
        &[],
        T::Vector2,
    ),
    spec("bounce", &[("n", T::Vector2)], &[], T::Vector2),
    spec("ceil", &[], &[], T::Vector2),
    spec(
        "clamp",
        &[("min", T::Vector2), ("max", T::Vector2)],
        &[],
        T::Vector2,
    ),
    spec(
        "clampf",
        &[("min", T::Float), ("max", T::Float)],
        &[],
        T::Vector2,
    ),
    spec("cross", &[("with", T::Vector2)], &[], T::Float),
    spec(
        "cubic_interpolate",
        &[
            ("b", T::Vector2),
            ("pre_a", T::Vector2),
            ("post_b", T::Vector2),
            ("weight", T::Float),
        ],
        &[],
        T::Vector2,
    ),
    spec(
        "cubic_interpolate_in_time",
        &[
            ("b", T::Vector2),
            ("pre_a", T::Vector2),
            ("post_b", T::Vector2),
            ("weight", T::Float),
            ("b_t", T::Float),
            ("pre_a_t", T::Float),
            ("post_b_t", T::Float),
        ],
        &[],
        T::Vector2,
    ),
    spec("direction_to", &[("to", T::Vector2)], &[], T::Vector2),
    spec("distance_squared_to", &[("to", T::Vector2)], &[], T::Float),
    spec("distance_to", &[("to", T::Vector2)], &[], T::Float),
    spec("dot", &[("with", T::Vector2)], &[], T::Float),
    spec("floor", &[], &[], T::Vector2),
    spec_factory("from_angle", &[("angle", T::Float)], &[], T::Vector2),
    spec("inverse", &[], &[], T::Vector2),
    spec("is_equal_approx", &[("to", T::Vector2)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("is_normalized", &[], &[], T::Bool),
    spec("is_zero_approx", &[], &[], T::Bool),
    spec("length", &[], &[], T::Float),
    spec("length_squared", &[], &[], T::Float),
    spec(
        "lerp",
        &[("to", T::Vector2), ("weight", T::Float)],
        &[],
        T::Vector2,
    ),
    spec(
        "limit_length",
        &[("length", T::Float)],
        &[D::Float(1.0)],
        T::Vector2,
    ),
    spec("max", &[("with", T::Vector2)], &[], T::Vector2),
    spec("max_axis_index", &[], &[], T::Int),
    spec("maxf", &[("with", T::Float)], &[], T::Vector2),
    spec("min", &[("with", T::Vector2)], &[], T::Vector2),
    spec("min_axis_index", &[], &[], T::Int),
    spec("minf", &[("with", T::Float)], &[], T::Vector2),
    spec(
        "move_toward",
        &[("to", T::Vector2), ("delta", T::Float)],
        &[],
        T::Vector2,
    ),
    spec("normalized", &[], &[], T::Vector2),
    spec("orthogonal", &[], &[], T::Vector2),
    spec("posmod", &[("mod", T::Float)], &[], T::Vector2),
    spec("posmodv", &[("modv", T::Vector2)], &[], T::Vector2),
    spec("project", &[("b", T::Vector2)], &[], T::Vector2),
    spec("reflect", &[("line", T::Vector2)], &[], T::Vector2),
    spec("rotated", &[("angle", T::Float)], &[], T::Vector2),
    spec("round", &[], &[], T::Vector2),
    spec("sign", &[], &[], T::Vector2),
    spec(
        "slerp",
        &[("to", T::Vector2), ("weight", T::Float)],
        &[],
        T::Vector2,
    ),
    spec("slide", &[("n", T::Vector2)], &[], T::Vector2),
    spec("snapped", &[("step", T::Vector2)], &[], T::Vector2),
    spec("snappedf", &[("step", T::Float)], &[], T::Vector2),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Vector2>(object, "Vector2")?;
    let value = match method {
        "abs" => Variant::Vector2(self_value.abs()),
        "angle" => Variant::Float(self_value.angle() as f64),
        "angle_to" => Variant::Float(self_value.angle_to(arg_vec2(args, 0, method)?) as f64),
        "angle_to_point" => {
            Variant::Float(self_value.angle_to_point(arg_vec2(args, 0, method)?) as f64)
        }
        "aspect" => Variant::Float(self_value.aspect() as f64),
        "bezier_derivative" => Variant::Vector2(self_value.bezier_derivative(
            arg_vec2(args, 0, method)?,
            arg_vec2(args, 1, method)?,
            arg_vec2(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "bezier_interpolate" => Variant::Vector2(self_value.bezier_interpolate(
            arg_vec2(args, 0, method)?,
            arg_vec2(args, 1, method)?,
            arg_vec2(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "bounce" => Variant::Vector2(self_value.bounce(arg_vec2(args, 0, method)?)),
        "ceil" => Variant::Vector2(self_value.ceil()),
        "clamp" => Variant::Vector2(
            self_value.clamp(arg_vec2(args, 0, method)?, arg_vec2(args, 1, method)?),
        ),
        "clampf" => Variant::Vector2(
            self_value.clampf(arg_float(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "cross" => Variant::Float(self_value.cross(arg_vec2(args, 0, method)?) as f64),
        "cubic_interpolate" => Variant::Vector2(self_value.cubic_interpolate(
            arg_vec2(args, 0, method)?,
            arg_vec2(args, 1, method)?,
            arg_vec2(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "cubic_interpolate_in_time" => Variant::Vector2(self_value.cubic_interpolate_in_time(
            arg_vec2(args, 0, method)?,
            arg_vec2(args, 1, method)?,
            arg_vec2(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_float(args, 4, method)?,
            arg_float(args, 5, method)?,
            arg_float(args, 6, method)?,
        )),
        "direction_to" => Variant::Vector2(self_value.direction_to(arg_vec2(args, 0, method)?)),
        "distance_squared_to" => {
            Variant::Float(self_value.distance_squared_to(arg_vec2(args, 0, method)?) as f64)
        }
        "distance_to" => Variant::Float(self_value.distance_to(arg_vec2(args, 0, method)?) as f64),
        "dot" => Variant::Float(self_value.dot(arg_vec2(args, 0, method)?) as f64),
        "floor" => Variant::Vector2(self_value.floor()),
        "from_angle" => Variant::Vector2(Vector2::from_angle(arg_float(args, 0, method)?)),
        "inverse" => Variant::Vector2(self_value.inverse()),
        "is_equal_approx" => Variant::Bool(self_value.is_equal_approx(arg_vec2(args, 0, method)?)),
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "is_normalized" => Variant::Bool(self_value.is_normalized()),
        "is_zero_approx" => Variant::Bool(self_value.is_zero_approx()),
        "length" => Variant::Float(self_value.length() as f64),
        "length_squared" => Variant::Float(self_value.length_squared() as f64),
        "lerp" => Variant::Vector2(
            self_value.lerp(arg_vec2(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "limit_length" => {
            Variant::Vector2(self_value.limit_length(Some(arg_float(args, 0, method)?)))
        }
        "max" => Variant::Vector2(self_value.max(arg_vec2(args, 0, method)?)),
        "max_axis_index" => Variant::Int(self_value.max_axis_index() as i64),
        "maxf" => Variant::Vector2(self_value.maxf(arg_float(args, 0, method)?)),
        "min" => Variant::Vector2(self_value.min(arg_vec2(args, 0, method)?)),
        "min_axis_index" => Variant::Int(self_value.min_axis_index() as i64),
        "minf" => Variant::Vector2(self_value.minf(arg_float(args, 0, method)?)),
        "move_toward" => Variant::Vector2(
            self_value.move_toward(arg_vec2(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "normalized" => Variant::Vector2(self_value.normalized()),
        "orthogonal" => Variant::Vector2(self_value.orthogonal()),
        "posmod" => Variant::Vector2(self_value.posmod(arg_float(args, 0, method)?)),
        "posmodv" => Variant::Vector2(self_value.posmodv(arg_vec2(args, 0, method)?)),
        "project" => Variant::Vector2(self_value.project(arg_vec2(args, 0, method)?)),
        "reflect" => Variant::Vector2(self_value.reflect(arg_vec2(args, 0, method)?)),
        "rotated" => Variant::Vector2(self_value.rotated(arg_float(args, 0, method)?)),
        "round" => Variant::Vector2(self_value.round()),
        "sign" => Variant::Vector2(self_value.sign()),
        "slerp" => Variant::Vector2(
            self_value.slerp(arg_vec2(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "slide" => Variant::Vector2(self_value.slide(arg_vec2(args, 0, method)?)),
        "snapped" => Variant::Vector2(self_value.snapped(arg_vec2(args, 0, method)?)),
        "snappedf" => Variant::Vector2(self_value.snappedf(arg_float(args, 0, method)?)),
        other => return Err(format!("Vector2 has no method '{other}'")),
    };
    Ok(value)
}

fn get_x(object: &Object) -> Variant {
    Variant::Float(object_value::<Vector2>(object, "Vector2").map_or(0.0, |v| v.x) as f64)
}

fn set_x(object: &mut Object, value: Variant) {
    if let Some(vector) = object.state_mut::<Vector2>() {
        vector.x = value.as_float() as f32;
    }
}

fn get_y(object: &Object) -> Variant {
    Variant::Float(object_value::<Vector2>(object, "Vector2").map_or(0.0, |v| v.y) as f64)
}

fn set_y(object: &mut Object, value: Variant) {
    if let Some(vector) = object.state_mut::<Vector2>() {
        vector.y = value.as_float() as f32;
    }
}

pub(super) fn register() {
    let info = ClassInfo::new("Vector2", Some("Object"))
        .constructor(|| Box::new(Vector2::ZERO))
        .property(property("x", T::Float, get_x, set_x))
        .property(property("y", T::Float, get_y, set_y));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn setup() {
        register();
    }

    fn object() -> ObjectHandle {
        setup();
        Object::new("Vector2").expect("Vector2 is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        setup();
        let registered = bodot_core::object::class_db().get_method_list("Vector2");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered.iter().any(|m| m.name.as_str() == "slerp"));
    }

    #[test]
    fn math_results_match_the_native_type() {
        let object = object();
        {
            let mut vector = object.lock().unwrap();
            vector.set("x", Variant::Float(3.0));
            vector.set("y", Variant::Float(4.0));
        }
        let a = Variant::Vector2(Vector2::ZERO);
        assert_eq!(call(&object, "length", &[]), Variant::Float(5.0));
        assert_eq!(
            call(&object, "normalized", &[]),
            Variant::Vector2(Vector2::new(0.6, 0.8))
        );
        assert_eq!(call(&object, "max_axis_index", &[]), Variant::Int(1));
        assert_eq!(
            call(&object, "lerp", &[a, Variant::Float(0.5)]),
            Variant::Vector2(Vector2::new(1.5, 2.0))
        );
    }

    #[test]
    fn properties_read_and_write_native_state() {
        let object = object();
        object.lock().unwrap().set("x", Variant::Float(7.0));
        assert_eq!(call(&object, "length_squared", &[]), Variant::Float(49.0));
        assert_eq!(object.lock().unwrap().get("x"), Variant::Float(7.0));
    }

    #[test]
    fn rejects_wrong_argument_types() {
        let object = object();
        let error = object
            .lock()
            .unwrap()
            .call("dot", &[Variant::Float(1.0)])
            .unwrap_err();
        assert!(error.contains("expected Vector2"));
    }
}
