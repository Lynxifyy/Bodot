//! `Rect2` reflection surface. Upstream: `core/math/rect2.h`; signatures and
//! defaults: `doc/classes/Rect2.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Rect2),
    spec("encloses", &[("b", T::Rect2)], &[], T::Bool),
    spec("expand", &[("to", T::Vector2)], &[], T::Rect2),
    spec("get_area", &[], &[], T::Float),
    spec("get_center", &[], &[], T::Vector2),
    spec("get_support", &[("direction", T::Vector2)], &[], T::Vector2),
    spec("grow", &[("amount", T::Float)], &[], T::Rect2),
    spec(
        "grow_individual",
        &[
            ("left", T::Float),
            ("top", T::Float),
            ("right", T::Float),
            ("bottom", T::Float),
        ],
        &[],
        T::Rect2,
    ),
    spec(
        "grow_side",
        &[("side", T::Int), ("amount", T::Float)],
        &[],
        T::Rect2,
    ),
    spec("has_area", &[], &[], T::Bool),
    spec("has_point", &[("point", T::Vector2)], &[], T::Bool),
    spec("intersection", &[("b", T::Rect2)], &[], T::Rect2),
    spec(
        "intersects",
        &[("b", T::Rect2), ("include_borders", T::Bool)],
        &[D::Bool(false)],
        T::Bool,
    ),
    spec("is_equal_approx", &[("rect", T::Rect2)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("merge", &[("b", T::Rect2)], &[], T::Rect2),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Rect2>(object, "Rect2")?;
    let value = match method {
        "abs" => Variant::Rect2(self_value.abs()),
        "encloses" => Variant::Bool(self_value.encloses(arg_rect2(args, 0, method)?)),
        "expand" => Variant::Rect2(self_value.expand(arg_vec2(args, 0, method)?)),
        "get_area" => Variant::Float(self_value.get_area() as f64),
        "get_center" => Variant::Vector2(self_value.get_center()),
        "get_support" => Variant::Vector2(self_value.get_support(arg_vec2(args, 0, method)?)),
        "grow" => Variant::Rect2(self_value.grow(arg_float(args, 0, method)?)),
        "grow_individual" => Variant::Rect2(self_value.grow_individual(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "grow_side" => Variant::Rect2(self_value.grow_side(
            arg_int(args, 0, method)? as i32,
            arg_float(args, 1, method)?,
        )),
        "has_area" => Variant::Bool(self_value.has_area()),
        "has_point" => Variant::Bool(self_value.has_point(arg_vec2(args, 0, method)?)),
        "intersection" => Variant::Rect2(self_value.intersection(arg_rect2(args, 0, method)?)),
        "intersects" => Variant::Bool(
            self_value.intersects(arg_rect2(args, 0, method)?, arg_bool(args, 1, method)?),
        ),
        "is_equal_approx" => Variant::Bool(self_value.is_equal_approx(arg_rect2(args, 0, method)?)),
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "merge" => Variant::Rect2(self_value.merge(arg_rect2(args, 0, method)?)),
        other => return Err(format!("Rect2 has no method '{other}'")),
    };
    Ok(value)
}

fn get_position(object: &Object) -> Variant {
    Variant::Vector2(object_value::<Rect2>(object, "Rect2").map_or(Vector2::ZERO, |r| r.position))
}

fn set_position(object: &mut Object, value: Variant) {
    if let (Some(rect), Variant::Vector2(position)) = (object.state_mut::<Rect2>(), value) {
        rect.position = position;
    }
}

fn get_size(object: &Object) -> Variant {
    Variant::Vector2(object_value::<Rect2>(object, "Rect2").map_or(Vector2::ZERO, |r| r.size))
}

fn set_size(object: &mut Object, value: Variant) {
    if let (Some(rect), Variant::Vector2(size)) = (object.state_mut::<Rect2>(), value) {
        rect.size = size;
    }
}

fn get_end(object: &Object) -> Variant {
    Variant::Vector2(
        object_value::<Rect2>(object, "Rect2").map_or(Vector2::ZERO, |r| r.position + r.size),
    )
}

fn set_end(object: &mut Object, value: Variant) {
    if let (Some(rect), Variant::Vector2(end)) = (object.state_mut::<Rect2>(), value) {
        rect.size = end - rect.position;
    }
}

pub(super) fn register() {
    let info = ClassInfo::new("Rect2", Some("Object"))
        .constructor(|| Box::new(Rect2::new(Vector2::ZERO, Vector2::ZERO)))
        .property(property("position", T::Vector2, get_position, set_position))
        .property(property("size", T::Vector2, get_size, set_size))
        .property(property("end", T::Vector2, get_end, set_end));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Rect2").expect("Rect2 is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Rect2");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "grow_individual"));
    }

    #[test]
    fn intersection_and_end_property_round_trip() {
        let object = object();
        {
            let mut rect = object.lock().unwrap();
            rect.set("position", Variant::Vector2(Vector2::new(1.0, 2.0)));
            rect.set("end", Variant::Vector2(Vector2::new(4.0, 6.0)));
        }
        match object.lock().unwrap().get("size") {
            Variant::Vector2(size) => assert_eq!(size, Vector2::new(3.0, 4.0)),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            call(
                &object,
                "has_point",
                &[Variant::Vector2(Vector2::new(2.0, 3.0))]
            ),
            Variant::Bool(true)
        );
        assert_eq!(call(&object, "get_area", &[]), Variant::Float(12.0));
    }
}
