//! `Vector4` reflection surface. Upstream: `core/math/vector4.h`; signatures
//! and defaults: `doc/classes/Vector4.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Vector4),
    spec("ceil", &[], &[], T::Vector4),
    spec(
        "clamp",
        &[("min", T::Vector4), ("max", T::Vector4)],
        &[],
        T::Vector4,
    ),
    spec(
        "clampf",
        &[("min", T::Float), ("max", T::Float)],
        &[],
        T::Vector4,
    ),
    spec(
        "cubic_interpolate",
        &[
            ("b", T::Vector4),
            ("pre_a", T::Vector4),
            ("post_b", T::Vector4),
            ("weight", T::Float),
        ],
        &[],
        T::Vector4,
    ),
    spec(
        "cubic_interpolate_in_time",
        &[
            ("b", T::Vector4),
            ("pre_a", T::Vector4),
            ("post_b", T::Vector4),
            ("weight", T::Float),
            ("b_t", T::Float),
            ("pre_a_t", T::Float),
            ("post_b_t", T::Float),
        ],
        &[],
        T::Vector4,
    ),
    spec("direction_to", &[("to", T::Vector4)], &[], T::Vector4),
    spec("distance_squared_to", &[("to", T::Vector4)], &[], T::Float),
    spec("distance_to", &[("to", T::Vector4)], &[], T::Float),
    spec("dot", &[("with", T::Vector4)], &[], T::Float),
    spec("floor", &[], &[], T::Vector4),
    spec("inverse", &[], &[], T::Vector4),
    spec("is_equal_approx", &[("to", T::Vector4)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("is_normalized", &[], &[], T::Bool),
    spec("is_zero_approx", &[], &[], T::Bool),
    spec("length", &[], &[], T::Float),
    spec("length_squared", &[], &[], T::Float),
    spec(
        "lerp",
        &[("to", T::Vector4), ("weight", T::Float)],
        &[],
        T::Vector4,
    ),
    spec("max", &[("with", T::Vector4)], &[], T::Vector4),
    spec("max_axis_index", &[], &[], T::Int),
    spec("maxf", &[("with", T::Float)], &[], T::Vector4),
    spec("min", &[("with", T::Vector4)], &[], T::Vector4),
    spec("min_axis_index", &[], &[], T::Int),
    spec("minf", &[("with", T::Float)], &[], T::Vector4),
    spec("normalized", &[], &[], T::Vector4),
    spec("posmod", &[("mod", T::Float)], &[], T::Vector4),
    spec("posmodv", &[("modv", T::Vector4)], &[], T::Vector4),
    spec("round", &[], &[], T::Vector4),
    spec("sign", &[], &[], T::Vector4),
    spec("snapped", &[("step", T::Vector4)], &[], T::Vector4),
    spec("snappedf", &[("step", T::Float)], &[], T::Vector4),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Vector4>(object, "Vector4")?;
    let value = match method {
        "abs" => Variant::Vector4(self_value.abs()),
        "ceil" => Variant::Vector4(self_value.ceil()),
        "clamp" => Variant::Vector4(
            self_value.clamp(arg_vec4(args, 0, method)?, arg_vec4(args, 1, method)?),
        ),
        "clampf" => Variant::Vector4(
            self_value.clampf(arg_float(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "cubic_interpolate" => Variant::Vector4(self_value.cubic_interpolate(
            arg_vec4(args, 0, method)?,
            arg_vec4(args, 1, method)?,
            arg_vec4(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "cubic_interpolate_in_time" => Variant::Vector4(self_value.cubic_interpolate_in_time(
            arg_vec4(args, 0, method)?,
            arg_vec4(args, 1, method)?,
            arg_vec4(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_float(args, 4, method)?,
            arg_float(args, 5, method)?,
            arg_float(args, 6, method)?,
        )),
        "direction_to" => Variant::Vector4(self_value.direction_to(arg_vec4(args, 0, method)?)),
        "distance_squared_to" => {
            Variant::Float(self_value.distance_squared_to(arg_vec4(args, 0, method)?) as f64)
        }
        "distance_to" => Variant::Float(self_value.distance_to(arg_vec4(args, 0, method)?) as f64),
        "dot" => Variant::Float(self_value.dot(arg_vec4(args, 0, method)?) as f64),
        "floor" => Variant::Vector4(self_value.floor()),
        "inverse" => Variant::Vector4(self_value.inverse()),
        "is_equal_approx" => Variant::Bool(self_value.is_equal_approx(arg_vec4(args, 0, method)?)),
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "is_normalized" => Variant::Bool(self_value.is_normalized()),
        "is_zero_approx" => Variant::Bool(self_value.is_zero_approx()),
        "length" => Variant::Float(self_value.length() as f64),
        "length_squared" => Variant::Float(self_value.length_squared() as f64),
        "lerp" => Variant::Vector4(
            self_value.lerp(arg_vec4(args, 0, method)?, arg_float(args, 1, method)?),
        ),
        "max" => Variant::Vector4(self_value.max(arg_vec4(args, 0, method)?)),
        "max_axis_index" => Variant::Int(self_value.max_axis_index() as i64),
        "maxf" => Variant::Vector4(self_value.maxf(arg_float(args, 0, method)?)),
        "min" => Variant::Vector4(self_value.min(arg_vec4(args, 0, method)?)),
        "min_axis_index" => Variant::Int(self_value.min_axis_index() as i64),
        "minf" => Variant::Vector4(self_value.minf(arg_float(args, 0, method)?)),
        "normalized" => Variant::Vector4(self_value.normalized()),
        "posmod" => Variant::Vector4(self_value.posmod(arg_float(args, 0, method)?)),
        "posmodv" => Variant::Vector4(self_value.posmodv(arg_vec4(args, 0, method)?)),
        "round" => Variant::Vector4(self_value.round()),
        "sign" => Variant::Vector4(self_value.sign()),
        "snapped" => Variant::Vector4(self_value.snapped(arg_vec4(args, 0, method)?)),
        "snappedf" => Variant::Vector4(self_value.snappedf(arg_float(args, 0, method)?)),
        other => return Err(format!("Vector4 has no method '{other}'")),
    };
    Ok(value)
}

fn get_axis(object: &Object, index: usize) -> Variant {
    let value = object_value::<Vector4>(object, "Vector4").unwrap_or(Vector4::ZERO);
    Variant::Float(value[index] as f64)
}

fn set_axis(object: &mut Object, index: usize, value: f64) {
    if let Some(vector) = object.state_mut::<Vector4>() {
        vector[index] = value as f32;
    }
}

macro_rules! axis_property {
    ($get:ident, $set:ident, $index:literal) => {
        fn $get(object: &Object) -> Variant {
            get_axis(object, $index)
        }

        fn $set(object: &mut Object, value: Variant) {
            set_axis(object, $index, value.as_float());
        }
    };
}

axis_property!(get_x, set_x, 0);
axis_property!(get_y, set_y, 1);
axis_property!(get_z, set_z, 2);
axis_property!(get_w, set_w, 3);

pub(super) fn register() {
    let info = ClassInfo::new("Vector4", Some("Object"))
        .constructor(|| Box::new(Vector4::ZERO))
        .property(property("x", T::Float, get_x, set_x))
        .property(property("y", T::Float, get_y, set_y))
        .property(property("z", T::Float, get_z, set_z))
        .property(property("w", T::Float, get_w, set_w));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Vector4").expect("Vector4 is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Vector4");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "cubic_interpolate_in_time"));
    }

    #[test]
    fn dot_and_axis_index_use_all_four_components() {
        let object = object();
        {
            let mut vector = object.lock().unwrap();
            vector.set("w", Variant::Float(2.0));
        }
        assert_eq!(
            call(&object, "dot", &[Variant::Vector4(Vector4::ONE)]),
            Variant::Float(2.0)
        );
        assert_eq!(call(&object, "max_axis_index", &[]), Variant::Int(3));
    }
}
