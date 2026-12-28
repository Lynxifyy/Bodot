//! `Projection` reflection surface. Upstream: `core/math/projection.h`;
//! signatures and defaults: `doc/classes/Projection.xml` (Godot 4.8).

use super::*;
use bodot_core::math::ProjectionPlane;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec_factory(
        "create_depth_correction",
        &[("flip_y", T::Bool)],
        &[],
        T::Projection,
    ),
    spec_factory("create_fit_aabb", &[("aabb", T::Aabb)], &[], T::Projection),
    spec_factory(
        "create_for_hmd",
        &[
            ("eye", T::Int),
            ("aspect", T::Float),
            ("intraocular_dist", T::Float),
            ("display_width", T::Float),
            ("display_to_lens", T::Float),
            ("oversample", T::Float),
            ("z_near", T::Float),
            ("z_far", T::Float),
        ],
        &[],
        T::Projection,
    ),
    spec_factory(
        "create_frustum",
        &[
            ("left", T::Float),
            ("right", T::Float),
            ("bottom", T::Float),
            ("top", T::Float),
            ("z_near", T::Float),
            ("z_far", T::Float),
        ],
        &[],
        T::Projection,
    ),
    spec_factory(
        "create_frustum_aspect",
        &[
            ("size", T::Float),
            ("aspect", T::Float),
            ("offset", T::Vector2),
            ("z_near", T::Float),
            ("z_far", T::Float),
            ("flip_fov", T::Bool),
        ],
        &[D::Bool(false)],
        T::Projection,
    ),
    spec_factory(
        "create_light_atlas_rect",
        &[("rect", T::Rect2)],
        &[],
        T::Projection,
    ),
    spec_factory(
        "create_orthogonal",
        &[
            ("left", T::Float),
            ("right", T::Float),
            ("bottom", T::Float),
            ("top", T::Float),
            ("z_near", T::Float),
            ("z_far", T::Float),
        ],
        &[],
        T::Projection,
    ),
    spec_factory(
        "create_orthogonal_aspect",
        &[
            ("size", T::Float),
            ("aspect", T::Float),
            ("z_near", T::Float),
            ("z_far", T::Float),
            ("flip_fov", T::Bool),
        ],
        &[D::Bool(false)],
        T::Projection,
    ),
    spec_factory(
        "create_perspective",
        &[
            ("fovy", T::Float),
            ("aspect", T::Float),
            ("z_near", T::Float),
            ("z_far", T::Float),
            ("flip_fov", T::Bool),
        ],
        &[D::Bool(false)],
        T::Projection,
    ),
    spec_factory(
        "create_perspective_hmd",
        &[
            ("fovy", T::Float),
            ("aspect", T::Float),
            ("z_near", T::Float),
            ("z_far", T::Float),
            ("flip_fov", T::Bool),
            ("eye", T::Int),
            ("intraocular_dist", T::Float),
            ("convergence_dist", T::Float),
        ],
        &[],
        T::Projection,
    ),
    spec("determinant", &[], &[], T::Float),
    spec("flipped_y", &[], &[], T::Projection),
    spec("get_aspect", &[], &[], T::Float),
    spec("get_far_plane_half_extents", &[], &[], T::Vector2),
    spec("get_fov", &[], &[], T::Float),
    spec_factory(
        "get_fovy",
        &[("fovx", T::Float), ("aspect", T::Float)],
        &[],
        T::Float,
    ),
    spec("get_lod_multiplier", &[], &[], T::Float),
    spec(
        "get_pixels_per_meter",
        &[("for_pixel_width", T::Int)],
        &[],
        T::Int,
    ),
    spec("get_projection_plane", &[("plane", T::Int)], &[], T::Plane),
    spec("get_viewport_half_extents", &[], &[], T::Vector2),
    spec("get_z_far", &[], &[], T::Float),
    spec("get_z_near", &[], &[], T::Float),
    spec("inverse", &[], &[], T::Projection),
    spec("is_orthogonal", &[], &[], T::Bool),
    spec(
        "jitter_offseted",
        &[("offset", T::Vector2)],
        &[],
        T::Projection,
    ),
    spec(
        "perspective_znear_adjusted",
        &[("new_znear", T::Float)],
        &[],
        T::Projection,
    ),
];

fn projection_plane(value: i64, method: &str) -> Result<ProjectionPlane, String> {
    match value {
        0 => Ok(ProjectionPlane::Near),
        1 => Ok(ProjectionPlane::Far),
        2 => Ok(ProjectionPlane::Left),
        3 => Ok(ProjectionPlane::Top),
        4 => Ok(ProjectionPlane::Right),
        5 => Ok(ProjectionPlane::Bottom),
        other => Err(format!("{method} has invalid plane {other}")),
    }
}

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Projection>(object, "Projection")?;
    let result = match method {
        "create_depth_correction" => Variant::Projection(Projection::create_depth_correction(
            arg_bool(args, 0, method)?,
            true,
            true,
        )),
        "create_fit_aabb" => {
            Variant::Projection(Projection::create_fit_aabb(arg_aabb(args, 0, method)?))
        }
        "create_for_hmd" => Variant::Projection(Projection::create_for_hmd(
            arg_int(args, 0, method)? as i32,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_float(args, 4, method)?,
            arg_float(args, 5, method)?,
            arg_float(args, 6, method)?,
            arg_float(args, 7, method)?,
        )),
        "create_frustum" => Variant::Projection(Projection::create_frustum(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_float(args, 4, method)?,
            arg_float(args, 5, method)?,
        )),
        "create_frustum_aspect" => Variant::Projection(Projection::create_frustum_aspect(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_vec2(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_float(args, 4, method)?,
            arg_bool(args, 5, method)?,
        )),
        "create_light_atlas_rect" => Variant::Projection(Projection::create_light_atlas_rect(
            arg_rect2(args, 0, method)?,
        )),
        "create_orthogonal" => Variant::Projection(Projection::create_orthogonal(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_float(args, 4, method)?,
            arg_float(args, 5, method)?,
        )),
        "create_orthogonal_aspect" => Variant::Projection(Projection::create_orthogonal_aspect(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_bool(args, 4, method)?,
        )),
        "create_perspective" => Variant::Projection(Projection::create_perspective(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_bool(args, 4, method)?,
        )),
        "create_perspective_hmd" => Variant::Projection(Projection::create_perspective_hmd(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
            arg_bool(args, 4, method)?,
            arg_int(args, 5, method)? as i32,
            arg_float(args, 6, method)?,
            arg_float(args, 7, method)?,
        )),
        "determinant" => Variant::Float(value.determinant() as f64),
        "flipped_y" => Variant::Projection(value.flipped_y()),
        "get_aspect" => Variant::Float(value.get_aspect() as f64),
        "get_far_plane_half_extents" => Variant::Vector2(value.get_far_plane_half_extents()),
        "get_fov" => Variant::Float(value.get_fov() as f64),
        "get_fovy" => Variant::Float(Projection::get_fovy(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
        ) as f64),
        "get_lod_multiplier" => Variant::Float(value.get_lod_multiplier() as f64),
        "get_pixels_per_meter" => {
            Variant::Int(value.get_pixels_per_meter(arg_int(args, 0, method)? as i32) as i64)
        }
        "get_projection_plane" => Variant::Plane(
            value.get_projection_plane(projection_plane(arg_int(args, 0, method)?, method)?),
        ),
        "get_viewport_half_extents" => Variant::Vector2(value.get_viewport_half_extents()),
        "get_z_far" => Variant::Float(value.get_z_far() as f64),
        "get_z_near" => Variant::Float(value.get_z_near() as f64),
        "inverse" => Variant::Projection(value.inverse()),
        "is_orthogonal" => Variant::Bool(value.is_orthogonal()),
        "jitter_offseted" => Variant::Projection(value.jitter_offseted(arg_vec2(args, 0, method)?)),
        "perspective_znear_adjusted" => {
            Variant::Projection(value.perspective_znear_adjusted(arg_float(args, 0, method)?))
        }
        other => return Err(format!("Projection has no method '{other}'")),
    };
    Ok(result)
}

fn get_column(object: &Object, index: usize) -> Variant {
    Variant::Vector4(
        object_value::<Projection>(object, "Projection")
            .map_or(Vector4::ZERO, |p| p.columns[index]),
    )
}

fn set_column(object: &mut Object, index: usize, value: Variant) {
    if let (Some(projection), Variant::Vector4(column)) = (object.state_mut::<Projection>(), value)
    {
        projection.columns[index] = column;
    }
}

macro_rules! column_property {
    ($get:ident, $set:ident, $index:literal) => {
        fn $get(object: &Object) -> Variant {
            get_column(object, $index)
        }

        fn $set(object: &mut Object, value: Variant) {
            set_column(object, $index, value);
        }
    };
}

column_property!(get_x, set_x, 0);
column_property!(get_y, set_y, 1);
column_property!(get_z, set_z, 2);
column_property!(get_w, set_w, 3);

pub(super) fn register() {
    let info = ClassInfo::new("Projection", Some("Object"))
        .constructor(|| Box::new(Projection::IDENTITY))
        .property(property("x", T::Vector4, get_x, set_x))
        .property(property("y", T::Vector4, get_y, set_y))
        .property(property("z", T::Vector4, get_z, set_z))
        .property(property("w", T::Vector4, get_w, set_w));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Projection").expect("Projection is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Projection");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 26, "XML method count changed");
        assert!(registered
            .iter()
            .any(|m| m.name.as_str() == "create_perspective_hmd"));
    }

    #[test]
    fn perspective_orthogonal_and_inverse_are_real() {
        let object = object();
        let perspective = call(
            &object,
            "create_perspective",
            &[
                Variant::Float(75.0),
                Variant::Float(1.5),
                Variant::Float(0.1),
                Variant::Float(100.0),
                Variant::Bool(false),
            ],
        );
        match perspective {
            Variant::Projection(projection) => {
                assert!(!projection.is_orthogonal());
                assert!((projection.get_z_near() - 0.1).abs() < 1e-4);
                let identity = projection.inverse() * projection;
                for (a, b) in identity
                    .columns
                    .iter()
                    .zip(Projection::IDENTITY.columns.iter())
                {
                    assert!(a.is_equal_approx(*b), "{a:?} != {b:?}");
                }
            }
            other => panic!("unexpected {other:?}"),
        }
        let orthogonal = call(
            &object,
            "create_orthogonal",
            &[
                Variant::Float(-1.0),
                Variant::Float(1.0),
                Variant::Float(-1.0),
                Variant::Float(1.0),
                Variant::Float(0.1),
                Variant::Float(10.0),
            ],
        );
        assert!(matches!(orthogonal, Variant::Projection(p) if p.is_orthogonal()));
    }

    #[test]
    fn column_properties_round_trip() {
        let object = object();
        {
            let mut projection = object.lock().unwrap();
            projection.set("x", Variant::Vector4(Vector4::new(1.0, 0.0, 0.0, 0.0)));
            projection.set("y", Variant::Vector4(Vector4::new(0.0, 1.0, 0.0, 0.0)));
            projection.set("z", Variant::Vector4(Vector4::new(0.0, 0.0, 1.0, 0.0)));
            projection.set("w", Variant::Vector4(Vector4::new(4.0, 5.0, 6.0, 1.0)));
        }
        let projection = object.lock().unwrap();
        assert_eq!(
            projection.get("x"),
            Variant::Vector4(Vector4::new(1.0, 0.0, 0.0, 0.0))
        );
        assert_eq!(
            projection.get("y"),
            Variant::Vector4(Vector4::new(0.0, 1.0, 0.0, 0.0))
        );
        assert_eq!(
            projection.get("z"),
            Variant::Vector4(Vector4::new(0.0, 0.0, 1.0, 0.0))
        );
        assert_eq!(
            projection.get("w"),
            Variant::Vector4(Vector4::new(4.0, 5.0, 6.0, 1.0))
        );
    }
}
