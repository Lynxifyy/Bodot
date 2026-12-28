//! `Vector4i` reflection surface. Upstream: `core/math/vector4i.h`;
//! signatures: `doc/classes/Vector4i.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Vector4i),
    spec(
        "clamp",
        &[("min", T::Vector4i), ("max", T::Vector4i)],
        &[],
        T::Vector4i,
    ),
    spec(
        "clampi",
        &[("min", T::Int), ("max", T::Int)],
        &[],
        T::Vector4i,
    ),
    spec("distance_squared_to", &[("to", T::Vector4i)], &[], T::Int),
    spec("distance_to", &[("to", T::Vector4i)], &[], T::Float),
    spec("length", &[], &[], T::Float),
    spec("length_squared", &[], &[], T::Int),
    spec("max", &[("with", T::Vector4i)], &[], T::Vector4i),
    spec("max_axis_index", &[], &[], T::Int),
    spec("maxi", &[("with", T::Int)], &[], T::Vector4i),
    spec("min", &[("with", T::Vector4i)], &[], T::Vector4i),
    spec("min_axis_index", &[], &[], T::Int),
    spec("mini", &[("with", T::Int)], &[], T::Vector4i),
    spec("sign", &[], &[], T::Vector4i),
    spec("snapped", &[("step", T::Vector4i)], &[], T::Vector4i),
    spec("snappedi", &[("step", T::Int)], &[], T::Vector4i),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Vector4i>(object, "Vector4i")?;
    let result = match method {
        "abs" => Variant::Vector4i(value.abs()),
        "clamp" => {
            Variant::Vector4i(value.clamp(arg_vec4i(args, 0, method)?, arg_vec4i(args, 1, method)?))
        }
        "clampi" => Variant::Vector4i(value.clampi(
            arg_int(args, 0, method)? as i32,
            arg_int(args, 1, method)? as i32,
        )),
        "distance_squared_to" => {
            Variant::Int(value.distance_squared_to(arg_vec4i(args, 0, method)?) as i64)
        }
        "distance_to" => Variant::Float(value.distance_to(arg_vec4i(args, 0, method)?) as f64),
        "length" => Variant::Float(value.length() as f64),
        "length_squared" => Variant::Int(value.length_squared() as i64),
        "max" => Variant::Vector4i(value.max(arg_vec4i(args, 0, method)?)),
        "max_axis_index" => Variant::Int(value.max_axis_index() as i64),
        "maxi" => Variant::Vector4i(value.maxi(arg_int(args, 0, method)? as i32)),
        "min" => Variant::Vector4i(value.min(arg_vec4i(args, 0, method)?)),
        "min_axis_index" => Variant::Int(value.min_axis_index() as i64),
        "mini" => Variant::Vector4i(value.mini(arg_int(args, 0, method)? as i32)),
        "sign" => Variant::Vector4i(value.sign()),
        "snapped" => Variant::Vector4i(value.snapped(arg_vec4i(args, 0, method)?)),
        "snappedi" => Variant::Vector4i(value.snappedi(arg_int(args, 0, method)? as i32)),
        other => return Err(format!("Vector4i has no method '{other}'")),
    };
    Ok(result)
}

fn get_axis(object: &Object, index: usize) -> Variant {
    Variant::Int(object_value::<Vector4i>(object, "Vector4i").map_or(0, |v| v[index]) as i64)
}

fn set_axis(object: &mut Object, index: usize, value: i64) {
    if let Some(vector) = object.state_mut::<Vector4i>() {
        vector[index] = value as i32;
    }
}

macro_rules! axis_property {
    ($get:ident, $set:ident, $index:literal) => {
        fn $get(object: &Object) -> Variant {
            get_axis(object, $index)
        }

        fn $set(object: &mut Object, value: Variant) {
            set_axis(object, $index, value.as_int());
        }
    };
}

axis_property!(get_x, set_x, 0);
axis_property!(get_y, set_y, 1);
axis_property!(get_z, set_z, 2);
axis_property!(get_w, set_w, 3);

pub(super) fn register() {
    let info = ClassInfo::new("Vector4i", Some("Object"))
        .constructor(|| Box::new(Vector4i::ZERO))
        .property(property("x", T::Int, get_x, set_x))
        .property(property("y", T::Int, get_y, set_y))
        .property(property("z", T::Int, get_z, set_z))
        .property(property("w", T::Int, get_w, set_w));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Vector4i").expect("Vector4i is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Vector4i");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 16, "XML method count changed");
        assert!(registered.iter().any(|m| m.name.as_str() == "mini"));
    }

    #[test]
    fn every_component_reads_and_writes_native_state() {
        let object = object();
        {
            let mut vector = object.lock().unwrap();
            vector.set("x", Variant::Int(1));
            vector.set("y", Variant::Int(2));
            vector.set("z", Variant::Int(3));
            vector.set("w", Variant::Int(4));
        }
        let vector = object.lock().unwrap();
        assert_eq!(vector.get("x"), Variant::Int(1));
        assert_eq!(vector.get("y"), Variant::Int(2));
        assert_eq!(vector.get("z"), Variant::Int(3));
        assert_eq!(vector.get("w"), Variant::Int(4));
    }

    #[test]
    fn four_components_participate_in_length_and_snapping() {
        let object = object();
        {
            let mut vector = object.lock().unwrap();
            vector.set("w", Variant::Int(-8));
        }
        assert_eq!(
            call(&object, "snappedi", &[Variant::Int(5)]),
            Variant::Vector4i(Vector4i::new(0, 0, 0, -10))
        );
        assert_eq!(call(&object, "length_squared", &[]), Variant::Int(64));
    }
}
