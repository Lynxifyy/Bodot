//! `Vector3i` reflection surface. Upstream: `core/math/vector3i.h`;
//! signatures: `doc/classes/Vector3i.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Vector3i),
    spec(
        "clamp",
        &[("min", T::Vector3i), ("max", T::Vector3i)],
        &[],
        T::Vector3i,
    ),
    spec(
        "clampi",
        &[("min", T::Int), ("max", T::Int)],
        &[],
        T::Vector3i,
    ),
    spec("distance_squared_to", &[("to", T::Vector3i)], &[], T::Int),
    spec("distance_to", &[("to", T::Vector3i)], &[], T::Float),
    spec("length", &[], &[], T::Float),
    spec("length_squared", &[], &[], T::Int),
    spec("max", &[("with", T::Vector3i)], &[], T::Vector3i),
    spec("max_axis_index", &[], &[], T::Int),
    spec("maxi", &[("with", T::Int)], &[], T::Vector3i),
    spec("min", &[("with", T::Vector3i)], &[], T::Vector3i),
    spec("min_axis_index", &[], &[], T::Int),
    spec("mini", &[("with", T::Int)], &[], T::Vector3i),
    spec("sign", &[], &[], T::Vector3i),
    spec("snapped", &[("step", T::Vector3i)], &[], T::Vector3i),
    spec("snappedi", &[("step", T::Int)], &[], T::Vector3i),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Vector3i>(object, "Vector3i")?;
    let result = match method {
        "abs" => Variant::Vector3i(value.abs()),
        "clamp" => {
            Variant::Vector3i(value.clamp(arg_vec3i(args, 0, method)?, arg_vec3i(args, 1, method)?))
        }
        "clampi" => Variant::Vector3i(value.clampi(
            arg_int(args, 0, method)? as i32,
            arg_int(args, 1, method)? as i32,
        )),
        "distance_squared_to" => {
            Variant::Int(value.distance_squared_to(arg_vec3i(args, 0, method)?) as i64)
        }
        "distance_to" => Variant::Float(value.distance_to(arg_vec3i(args, 0, method)?) as f64),
        "length" => Variant::Float(value.length() as f64),
        "length_squared" => Variant::Int(value.length_squared() as i64),
        "max" => Variant::Vector3i(value.max(arg_vec3i(args, 0, method)?)),
        "max_axis_index" => Variant::Int(value.max_axis_index() as i64),
        "maxi" => Variant::Vector3i(value.maxi(arg_int(args, 0, method)? as i32)),
        "min" => Variant::Vector3i(value.min(arg_vec3i(args, 0, method)?)),
        "min_axis_index" => Variant::Int(value.min_axis_index() as i64),
        "mini" => Variant::Vector3i(value.mini(arg_int(args, 0, method)? as i32)),
        "sign" => Variant::Vector3i(value.sign()),
        "snapped" => Variant::Vector3i(value.snapped(arg_vec3i(args, 0, method)?)),
        "snappedi" => Variant::Vector3i(value.snappedi(arg_int(args, 0, method)? as i32)),
        other => return Err(format!("Vector3i has no method '{other}'")),
    };
    Ok(result)
}

fn get_axis(object: &Object, index: usize) -> Variant {
    Variant::Int(object_value::<Vector3i>(object, "Vector3i").map_or(0, |v| v[index]) as i64)
}

fn set_axis(object: &mut Object, index: usize, value: i64) {
    if let Some(vector) = object.state_mut::<Vector3i>() {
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

fn get_z(object: &Object) -> Variant {
    get_axis(object, 2)
}

fn set_z(object: &mut Object, value: Variant) {
    set_axis(object, 2, value.as_int());
}

pub(super) fn register() {
    let info = ClassInfo::new("Vector3i", Some("Object"))
        .constructor(|| Box::new(Vector3i::ZERO))
        .property(property("x", T::Int, get_x, set_x))
        .property(property("y", T::Int, get_y, set_y))
        .property(property("z", T::Int, get_z, set_z));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Vector3i").expect("Vector3i is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Vector3i");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 16, "XML method count changed");
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "max_axis_index"));
    }

    #[test]
    fn axis_limits_and_signs_are_integer_exact() {
        let object = object();
        {
            let mut vector = object.lock().unwrap();
            vector.set("x", Variant::Int(-7));
            vector.set("y", Variant::Int(3));
            vector.set("z", Variant::Int(12));
        }
        assert_eq!(
            call(&object, "clampi", &[Variant::Int(-5), Variant::Int(5)]),
            Variant::Vector3i(Vector3i::new(-5, 3, 5))
        );
        assert_eq!(
            call(&object, "sign", &[]),
            Variant::Vector3i(Vector3i::new(-1, 1, 1))
        );
        assert_eq!(call(&object, "max_axis_index", &[]), Variant::Int(2));
    }
}
