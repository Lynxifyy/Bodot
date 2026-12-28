//! `Plane` reflection surface. Upstream: `core/math/plane.h`; signatures and
//! defaults: `doc/classes/Plane.xml` (Godot 4.8). Ray/segment/three-plane
//! intersections return a `Vector3` hit or `Nil`.

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("distance_to", &[("point", T::Vector3)], &[], T::Float),
    spec("get_center", &[], &[], T::Vector3),
    spec(
        "has_point",
        &[("point", T::Vector3), ("tolerance", T::Float)],
        &[D::Float(0.00001)],
        T::Bool,
    ),
    spec(
        "intersect_3",
        &[("b", T::Plane), ("c", T::Plane)],
        &[],
        T::Nil,
    ),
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
    spec("is_equal_approx", &[("to_plane", T::Plane)], &[], T::Bool),
    spec("is_finite", &[], &[], T::Bool),
    spec("is_point_over", &[("point", T::Vector3)], &[], T::Bool),
    spec("normalized", &[], &[], T::Plane),
    spec("project", &[("point", T::Vector3)], &[], T::Vector3),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Plane>(object, "Plane")?;
    let result = match method {
        "distance_to" => Variant::Float(value.distance_to(arg_vec3(args, 0, method)?) as f64),
        "get_center" => Variant::Vector3(value.get_center()),
        "has_point" => {
            Variant::Bool(value.has_point(arg_vec3(args, 0, method)?, arg_float(args, 1, method)?))
        }
        "intersect_3" => {
            match value.intersect_3(arg_plane(args, 0, method)?, arg_plane(args, 1, method)?) {
                Some(point) => Variant::Vector3(point),
                None => Variant::Nil,
            }
        }
        "intersects_ray" => {
            match value.intersects_ray(arg_vec3(args, 0, method)?, arg_vec3(args, 1, method)?) {
                Some(point) => Variant::Vector3(point),
                None => Variant::Nil,
            }
        }
        "intersects_segment" => {
            match value.intersects_segment(arg_vec3(args, 0, method)?, arg_vec3(args, 1, method)?) {
                Some(point) => Variant::Vector3(point),
                None => Variant::Nil,
            }
        }
        "is_equal_approx" => Variant::Bool(value.is_equal_approx(arg_plane(args, 0, method)?)),
        "is_finite" => Variant::Bool(value.is_finite()),
        "is_point_over" => Variant::Bool(value.is_point_over(arg_vec3(args, 0, method)?)),
        "normalized" => Variant::Plane(value.normalized()),
        "project" => Variant::Vector3(value.project(arg_vec3(args, 0, method)?)),
        other => return Err(format!("Plane has no method '{other}'")),
    };
    Ok(result)
}

fn get_normal(object: &Object) -> Variant {
    Variant::Vector3(object_value::<Plane>(object, "Plane").map_or(Vector3::ZERO, |p| p.normal))
}

fn set_normal(object: &mut Object, value: Variant) {
    if let (Some(plane), Variant::Vector3(normal)) = (object.state_mut::<Plane>(), value) {
        plane.normal = normal;
    }
}

fn get_d(object: &Object) -> Variant {
    Variant::Float(object_value::<Plane>(object, "Plane").map_or(0.0, |p| p.d) as f64)
}

fn set_d(object: &mut Object, value: Variant) {
    if let Some(plane) = object.state_mut::<Plane>() {
        plane.d = value.as_float() as f32;
    }
}

fn get_component(object: &Object, index: usize) -> Variant {
    Variant::Float(object_value::<Plane>(object, "Plane").map_or(0.0, |p| p.normal[index]) as f64)
}

fn set_component(object: &mut Object, index: usize, value: f32) {
    if let Some(plane) = object.state_mut::<Plane>() {
        plane.normal[index] = value;
    }
}

macro_rules! component_property {
    ($get:ident, $set:ident, $index:literal) => {
        fn $get(object: &Object) -> Variant {
            get_component(object, $index)
        }

        fn $set(object: &mut Object, value: Variant) {
            set_component(object, $index, value.as_float() as f32);
        }
    };
}

component_property!(get_x, set_x, 0);
component_property!(get_y, set_y, 1);
component_property!(get_z, set_z, 2);

pub(super) fn register() {
    let info = ClassInfo::new("Plane", Some("Object"))
        .constructor(|| Box::new(Plane::default()))
        .property(property("normal", T::Vector3, get_normal, set_normal))
        .property(property("d", T::Float, get_d, set_d))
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
        Object::new("Plane").expect("Plane is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Plane");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 11, "XML method count changed");
        assert!(registered.iter().any(|m| m.name.as_str() == "intersect_3"));
    }

    #[test]
    fn distance_ray_hit_and_projection_are_real() {
        let object = object();
        {
            let mut plane = object.lock().unwrap();
            plane.set("normal", Variant::Vector3(Vector3::UP));
            plane.set("d", Variant::Float(2.0));
        }
        let plane = object.lock().unwrap();
        assert_eq!(plane.get("x"), Variant::Float(0.0));
        assert_eq!(plane.get("y"), Variant::Float(1.0));
        assert_eq!(plane.get("z"), Variant::Float(0.0));
        drop(plane);
        assert_eq!(
            call(
                &object,
                "distance_to",
                &[Variant::Vector3(Vector3::new(0.0, 5.0, 0.0))]
            ),
            Variant::Float(3.0)
        );
        assert_eq!(
            call(
                &object,
                "has_point",
                &[Variant::Vector3(Vector3::new(0.0, 2.0, 0.0))]
            ),
            Variant::Bool(true)
        );
        assert_eq!(
            call(
                &object,
                "project",
                &[Variant::Vector3(Vector3::new(0.0, 5.0, 0.0))]
            ),
            Variant::Vector3(Vector3::new(0.0, 2.0, 0.0))
        );
        match call(
            &object,
            "intersects_ray",
            &[
                Variant::Vector3(Vector3::new(0.0, 5.0, 0.0)),
                Variant::Vector3(Vector3::DOWN),
            ],
        ) {
            Variant::Vector3(point) => {
                assert!(point.is_equal_approx(Vector3::new(0.0, 2.0, 0.0)))
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            call(
                &object,
                "intersects_ray",
                &[
                    Variant::Vector3(Vector3::new(0.0, 5.0, 0.0)),
                    Variant::Vector3(Vector3::UP)
                ]
            ),
            Variant::Nil
        );
    }
}
