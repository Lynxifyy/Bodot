//! `Rect2i` reflection surface. Upstream: `core/math/rect2i.h`; signatures:
//! `doc/classes/Rect2i.xml` (Godot 4.8).

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Rect2i),
    spec("encloses", &[("b", T::Rect2i)], &[], T::Bool),
    spec("expand", &[("to", T::Vector2i)], &[], T::Rect2i),
    spec("get_area", &[], &[], T::Int),
    spec("get_center", &[], &[], T::Vector2i),
    spec("grow", &[("amount", T::Int)], &[], T::Rect2i),
    spec(
        "grow_individual",
        &[
            ("left", T::Int),
            ("top", T::Int),
            ("right", T::Int),
            ("bottom", T::Int),
        ],
        &[],
        T::Rect2i,
    ),
    spec(
        "grow_side",
        &[("side", T::Int), ("amount", T::Int)],
        &[],
        T::Rect2i,
    ),
    spec("has_area", &[], &[], T::Bool),
    spec("has_point", &[("point", T::Vector2i)], &[], T::Bool),
    spec("intersection", &[("b", T::Rect2i)], &[], T::Rect2i),
    spec("intersects", &[("b", T::Rect2i)], &[], T::Bool),
    spec("merge", &[("b", T::Rect2i)], &[], T::Rect2i),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Rect2i>(object, "Rect2i")?;
    let result = match method {
        "abs" => Variant::Rect2i(value.abs()),
        "encloses" => Variant::Bool(value.encloses(arg_rect2i(args, 0, method)?)),
        "expand" => Variant::Rect2i(value.expand(arg_vec2i(args, 0, method)?)),
        "get_area" => Variant::Int(value.get_area() as i64),
        "get_center" => Variant::Vector2i(value.get_center()),
        "grow" => Variant::Rect2i(value.grow(arg_int(args, 0, method)? as i32)),
        "grow_individual" => Variant::Rect2i(value.grow_individual(
            arg_int(args, 0, method)? as i32,
            arg_int(args, 1, method)? as i32,
            arg_int(args, 2, method)? as i32,
            arg_int(args, 3, method)? as i32,
        )),
        "grow_side" => {
            let side = arg_int(args, 0, method)? as i32;
            if !(0..=3).contains(&side) {
                return Err(format!("grow_side has invalid side {side}"));
            }
            Variant::Rect2i(value.grow_side(side, arg_int(args, 1, method)? as i32))
        }
        "has_area" => Variant::Bool(value.has_area()),
        "has_point" => Variant::Bool(value.has_point(arg_vec2i(args, 0, method)?)),
        "intersection" => Variant::Rect2i(value.intersection(arg_rect2i(args, 0, method)?)),
        "intersects" => Variant::Bool(value.intersects(arg_rect2i(args, 0, method)?)),
        "merge" => Variant::Rect2i(value.merge(arg_rect2i(args, 0, method)?)),
        other => return Err(format!("Rect2i has no method '{other}'")),
    };
    Ok(result)
}

fn get_position(object: &Object) -> Variant {
    Variant::Vector2i(
        object_value::<Rect2i>(object, "Rect2i").map_or(Vector2i::ZERO, |r| r.position),
    )
}

fn set_position(object: &mut Object, value: Variant) {
    if let (Some(rect), Variant::Vector2i(position)) = (object.state_mut::<Rect2i>(), value) {
        rect.position = position;
    }
}

fn get_size(object: &Object) -> Variant {
    Variant::Vector2i(object_value::<Rect2i>(object, "Rect2i").map_or(Vector2i::ZERO, |r| r.size))
}

fn set_size(object: &mut Object, value: Variant) {
    if let (Some(rect), Variant::Vector2i(size)) = (object.state_mut::<Rect2i>(), value) {
        rect.size = size;
    }
}

fn get_end(object: &Object) -> Variant {
    Variant::Vector2i(
        object_value::<Rect2i>(object, "Rect2i").map_or(Vector2i::ZERO, |r| r.position + r.size),
    )
}

fn set_end(object: &mut Object, value: Variant) {
    if let (Some(rect), Variant::Vector2i(end)) = (object.state_mut::<Rect2i>(), value) {
        rect.size = end - rect.position;
    }
}

pub(super) fn register() {
    let info = ClassInfo::new("Rect2i", Some("Object"))
        .constructor(|| Box::new(Rect2i::new(Vector2i::ZERO, Vector2i::ZERO)))
        .property(property(
            "position",
            T::Vector2i,
            get_position,
            set_position,
        ))
        .property(property("size", T::Vector2i, get_size, set_size))
        .property(property("end", T::Vector2i, get_end, set_end));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Rect2i").expect("Rect2i is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Rect2i");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 13, "XML method count changed");
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "grow_individual"));
    }

    #[test]
    fn integer_intersections_and_enclosure_are_boundary_exact() {
        let object = object();
        {
            let mut rect = object.lock().unwrap();
            rect.set("position", Variant::Vector2i(Vector2i::new(1, 2)));
            rect.set("size", Variant::Vector2i(Vector2i::new(4, 4)));
        }
        assert_eq!(
            object.lock().unwrap().get("end"),
            Variant::Vector2i(Vector2i::new(5, 6))
        );
        object
            .lock()
            .unwrap()
            .set("end", Variant::Vector2i(Vector2i::new(8, 9)));
        assert_eq!(
            object.lock().unwrap().get("size"),
            Variant::Vector2i(Vector2i::new(7, 7))
        );
        object
            .lock()
            .unwrap()
            .set("size", Variant::Vector2i(Vector2i::new(4, 4)));
        assert_eq!(call(&object, "get_area", &[]), Variant::Int(16));
        assert_eq!(
            call(
                &object,
                "encloses",
                &[Variant::Rect2i(Rect2i::from_xywh(2, 3, 1, 1))]
            ),
            Variant::Bool(true)
        );
        assert_eq!(
            call(
                &object,
                "intersection",
                &[Variant::Rect2i(Rect2i::from_xywh(4, 4, 4, 4))]
            ),
            Variant::Rect2i(Rect2i::from_xywh(4, 4, 1, 2))
        );
        assert_eq!(
            call(
                &object,
                "encloses",
                &[Variant::Rect2i(Rect2i::from_xywh(6, 6, 0, 0))]
            ),
            Variant::Bool(false)
        );
    }
}
