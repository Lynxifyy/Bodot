//! `Vector2i` reflection surface. Upstream: `core/math/vector2i.h`;
//! signatures: `doc/classes/Vector2i.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Vector2i),
    spec("aspect", &[], &[], T::Int),
    spec(
        "clamp",
        &[("min", T::Vector2i), ("max", T::Vector2i)],
        &[],
        T::Vector2i,
    ),
    spec(
        "clampi",
        &[("min", T::Int), ("max", T::Int)],
        &[],
        T::Vector2i,
    ),
    spec("distance_squared_to", &[("to", T::Vector2i)], &[], T::Int),
    spec("distance_to", &[("to", T::Vector2i)], &[], T::Float),
    spec("length", &[], &[], T::Float),
    spec("length_squared", &[], &[], T::Int),
    spec("max", &[("with", T::Vector2i)], &[], T::Vector2i),
    spec("max_axis_index", &[], &[], T::Int),
    spec("maxi", &[("with", T::Int)], &[], T::Vector2i),
    spec("min", &[("with", T::Vector2i)], &[], T::Vector2i),
    spec("min_axis_index", &[], &[], T::Int),
    spec("mini", &[("with", T::Int)], &[], T::Vector2i),
    spec("sign", &[], &[], T::Vector2i),
    spec("snapped", &[("step", T::Vector2i)], &[], T::Vector2i),
    spec("snappedi", &[("step", T::Int)], &[], T::Vector2i),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Vector2i>(object, "Vector2i")?;
    let result = match method {
        "abs" => Variant::Vector2i(value.abs()),
        "aspect" => Variant::Int(value.aspect() as i64),
        "clamp" => {
            Variant::Vector2i(value.clamp(arg_vec2i(args, 0, method)?, arg_vec2i(args, 1, method)?))
        }
        "clampi" => Variant::Vector2i(value.clampi(
            arg_int(args, 0, method)? as i32,
            arg_int(args, 1, method)? as i32,
        )),
        "distance_squared_to" => {
            Variant::Int(value.distance_squared_to(arg_vec2i(args, 0, method)?) as i64)
        }
        "distance_to" => Variant::Float(value.distance_to(arg_vec2i(args, 0, method)?) as f64),
        "length" => Variant::Float(value.length() as f64),
        "length_squared" => Variant::Int(value.length_squared() as i64),
        "max" => Variant::Vector2i(value.max(arg_vec2i(args, 0, method)?)),
        "max_axis_index" => Variant::Int(value.max_axis_index() as i64),
        "maxi" => Variant::Vector2i(value.maxi(arg_int(args, 0, method)? as i32)),
        "min" => Variant::Vector2i(value.min(arg_vec2i(args, 0, method)?)),
        "min_axis_index" => Variant::Int(value.min_axis_index() as i64),
        "mini" => Variant::Vector2i(value.mini(arg_int(args, 0, method)? as i32)),
        "sign" => Variant::Vector2i(value.sign()),
        "snapped" => Variant::Vector2i(value.snapped(arg_vec2i(args, 0, method)?)),
        "snappedi" => Variant::Vector2i(value.snappedi(arg_int(args, 0, method)? as i32)),
        other => return Err(format!("Vector2i has no method '{other}'")),
    };
    Ok(result)
}

fn get_axis(object: &Object, index: usize) -> Variant {
    Variant::Int(object_value::<Vector2i>(object, "Vector2i").map_or(0, |v| v[index]) as i64)
}

fn set_axis(object: &mut Object, index: usize, value: i64) {
    if let Some(vector) = object.state_mut::<Vector2i>() {
        vector[index] = value as i32;
    }
}

fn get_x(object: &Object) -> Variant {
    get_axis(object, 0)
}

fn set_x(object: &mut Object, value: Variant) {
    set_axis(object, 0, value.as_int());
}

fn get_y(object: &Object) -> Variant {
    get_axis(object, 1)
}

fn set_y(object: &mut Object, value: Variant) {
    set_axis(object, 1, value.as_int());
}

pub(super) fn register() {
    let info = ClassInfo::new("Vector2i", Some("Object"))
        .constructor(|| Box::new(Vector2i::ZERO))
        .property(property("x", T::Int, get_x, set_x))
        .property(property("y", T::Int, get_y, set_y));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Vector2i").expect("Vector2i is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Vector2i");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 17, "XML method count changed");
        assert!(registered.iter().any(|m| m.name.as_str() == "snappedi"));
    }

    #[test]
    fn integral_clamping_and_snapping_are_exact() {
        let object = object();
        {
            let mut vector = object.lock().unwrap();
            vector.set("x", Variant::Int(7));
            vector.set("y", Variant::Int(-3));
        }
        assert_eq!(
            call(&object, "clampi", &[Variant::Int(0), Variant::Int(5)]),
            Variant::Vector2i(Vector2i::new(5, 0))
        );
        assert_eq!(
            call(&object, "snappedi", &[Variant::Int(5)]),
            Variant::Vector2i(Vector2i::new(5, -5))
        );
        assert_eq!(call(&object, "length_squared", &[]), Variant::Int(58));
    }

    #[test]
    fn rejects_wrong_argument_types() {
        let object = object();
        let error = object
            .lock()
            .unwrap()
            .call("clampi", &[Variant::Float(0.0), Variant::Int(1)])
            .unwrap_err();
        assert!(error.contains("expected int"));
    }
}
