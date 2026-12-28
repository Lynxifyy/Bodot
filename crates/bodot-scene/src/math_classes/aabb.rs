//! `AABB` reflection surface. Upstream: `core/math/aabb.h`; signatures and
//! defaults: `doc/classes/AABB.xml` (Godot 4.8). `intersects_ray` and
//! `intersects_segment` return `Variant`: a hit point or `Nil`.

use super::*;
use bodot_core::math::Plane;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("abs", &[], &[], T::Aabb),
    spec("encloses", &[("with", T::Aabb)], &[], T::Bool),
    spec("expand", &[("to_point", T::Vector3)], &[], T::Aabb),
    spec("get_center", &[], &[], T::Vector3),
    spec("get_endpoint", &[("idx", T::Int)], &[], T::Vector3),
    spec("get_longest_axis", &[], &[], T::Vector3),
    spec("get_longest_axis_index", &[], &[], T::Int),
    spec("get_longest_axis_size", &[], &[], T::Float),
    spec("get_shortest_axis", &[], &[], T::Vector3),
    spec("get_shortest_axis_index", &[], &[], T::Int),
    spec("get_shortest_axis_size", &[], &[], T::Float),
    spec("get_support", &[("direction", T::Vector3)], &[], T::Vector3),
    spec("get_volume", &[], &[], T::Float),
    spec("grow", &[("by", T::Float)], &[], T::Aabb),
    spec("has_point", &[("point", T::Vector3)], &[], T::Bool),
    spec("has_surface", &[], &[], T::Bool),
    spec("has_volume", &[], &[], T::Bool),
    spec("intersection", &[("with", T::Aabb)], &[], T::Aabb),
    spec("intersects", &[("with", T::Aabb)], &[], T::Bool),
    spec("intersects_plane", &[("plane", T::Plane)], &[], T::Bool),
    spec(
        "intersects_ray",
        &[("from", T::Vector3), ("dir", T::Vector3)],
        &[],
        T::Nil,
    ),
    spec(
        "intersects_segment",
        &[("from", T::Vector3), ("to", T::Vector3)],
        &[],
        T::Nil,
    ),
    spec("is_equal_approx", &[("aabb", T::Aabb)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("merge", &[("with", T::Aabb)], &[], T::Aabb),
];

fn arg_plane(args: &[Variant], index: usize, method: &str) -> Result<Plane, String> {
    match args.get(index) {
        Some(Variant::Plane(plane)) => Ok(*plane),
        Some(other) => Err(format!(
            "{method} argument {index} expected Plane, got {}",
            other.type_name()
        )),
        None => Err(format!("{method} is missing argument {index}")),
    }
}

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let self_value = object_value::<Aabb>(object, "AABB")?;
    let value = match method {
        "abs" => Variant::Aabb(self_value.abs()),
        "encloses" => Variant::Bool(self_value.encloses(arg_aabb(args, 0, method)?)),
        "expand" => Variant::Aabb(self_value.expand(arg_vec3(args, 0, method)?)),
        "get_center" => Variant::Vector3(self_value.get_center()),
        "get_endpoint" => {
            Variant::Vector3(self_value.get_endpoint(arg_int(args, 0, method)? as i32))
        }
        "get_longest_axis" => Variant::Vector3(self_value.get_longest_axis()),
        "get_longest_axis_index" => Variant::Int(self_value.get_longest_axis_index() as i64),
        "get_longest_axis_size" => Variant::Float(self_value.get_longest_axis_size() as f64),
        "get_shortest_axis" => Variant::Vector3(self_value.get_shortest_axis()),
        "get_shortest_axis_index" => Variant::Int(self_value.get_shortest_axis_index() as i64),
        "get_shortest_axis_size" => Variant::Float(self_value.get_shortest_axis_size() as f64),
        "get_support" => Variant::Vector3(self_value.get_support(arg_vec3(args, 0, method)?)),
        "get_volume" => Variant::Float(self_value.get_volume() as f64),
        "grow" => Variant::Aabb(self_value.grow(arg_float(args, 0, method)?)),
        "has_point" => Variant::Bool(self_value.has_point(arg_vec3(args, 0, method)?)),
        "has_surface" => Variant::Bool(self_value.has_surface()),
        "has_volume" => Variant::Bool(self_value.has_volume()),
        "intersection" => Variant::Aabb(self_value.intersection(arg_aabb(args, 0, method)?)),
        "intersects" => Variant::Bool(self_value.intersects(arg_aabb(args, 0, method)?, true)),
        "intersects_plane" => {
            Variant::Bool(self_value.intersects_plane(arg_plane(args, 0, method)?))
        }
        "intersects_ray" => match self_value
            .intersects_ray(arg_vec3(args, 0, method)?, arg_vec3(args, 1, method)?)
        {
            Some((point, _normal)) => Variant::Vector3(point),
            None => Variant::Nil,
        },
        "intersects_segment" => match self_value
            .intersects_segment(arg_vec3(args, 0, method)?, arg_vec3(args, 1, method)?)
        {
            Some((point, _normal)) => Variant::Vector3(point),
            None => Variant::Nil,
        },
        "is_equal_approx" => Variant::Bool(self_value.is_equal_approx(arg_aabb(args, 0, method)?)),
        "is_finite" => Variant::Bool(self_value.is_finite()),
        "merge" => Variant::Aabb(self_value.merge(arg_aabb(args, 0, method)?)),
        other => return Err(format!("AABB has no method '{other}'")),
    };
    Ok(value)
}

fn get_position(object: &Object) -> Variant {
    Variant::Vector3(object_value::<Aabb>(object, "AABB").map_or(Vector3::ZERO, |a| a.position))
}

fn set_position(object: &mut Object, value: Variant) {
    if let (Some(aabb), Variant::Vector3(position)) = (object.state_mut::<Aabb>(), value) {
        aabb.position = position;
    }
}

fn get_size(object: &Object) -> Variant {
    Variant::Vector3(object_value::<Aabb>(object, "AABB").map_or(Vector3::ZERO, |a| a.size))
}

fn set_size(object: &mut Object, value: Variant) {
    if let (Some(aabb), Variant::Vector3(size)) = (object.state_mut::<Aabb>(), value) {
        aabb.size = size;
    }
}

fn get_end(object: &Object) -> Variant {
    Variant::Vector3(
        object_value::<Aabb>(object, "AABB").map_or(Vector3::ZERO, |a| a.position + a.size),
    )
}

fn set_end(object: &mut Object, value: Variant) {
    if let (Some(aabb), Variant::Vector3(end)) = (object.state_mut::<Aabb>(), value) {
        aabb.size = end - aabb.position;
    }
}

pub(super) fn register() {
    let info = ClassInfo::new("AABB", Some("Object"))
        .constructor(|| Box::new(Aabb::new(Vector3::ZERO, Vector3::ZERO)))
        .property(property("position", T::Vector3, get_position, set_position))
        .property(property("size", T::Vector3, get_size, set_size))
        .property(property("end", T::Vector3, get_end, set_end));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("AABB").expect("AABB is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("AABB");
        assert_eq!(registered.len(), METHODS.len());
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "intersects_ray"));
    }

    #[test]
    fn ray_and_segment_hits_return_points() {
        let object = object();
        {
            let mut aabb = object.lock().unwrap();
            aabb.set("position", Variant::Vector3(Vector3::new(-1.0, -1.0, -1.0)));
            aabb.set("size", Variant::Vector3(Vector3::new(2.0, 2.0, 2.0)));
        }
        assert_eq!(call(&object, "get_volume", &[]), Variant::Float(8.0));
        match call(
            &object,
            "intersects_ray",
            &[
                Variant::Vector3(Vector3::new(-5.0, 0.0, 0.0)),
                Variant::Vector3(Vector3::RIGHT),
            ],
        ) {
            Variant::Vector3(point) => assert!(point.is_equal_approx(Vector3::new(-1.0, 0.0, 0.0))),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            call(
                &object,
                "intersects_ray",
                &[
                    Variant::Vector3(Vector3::new(-5.0, 5.0, 0.0)),
                    Variant::Vector3(Vector3::RIGHT)
                ]
            ),
            Variant::Nil
        );
    }
}
