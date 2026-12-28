//! `Color` reflection surface. Upstream: `core/math/color.h`; signatures and
//! defaults: `doc/classes/Color.xml` (Godot 4.8). Named-color parsing reuses
//! `bodot_core::math::named_colors`.

use super::*;
use bodot_core::object::{property, ClassInfo, Object};
use bodot_core::string::GString;
use bodot_core::variant::Variant;

const METHODS: &[MethodSpec] = &[
    spec("blend", &[("over", T::Color)], &[], T::Color),
    spec(
        "clamp",
        &[("min", T::Color), ("max", T::Color)],
        &[
            D::Color(Color::new(0.0, 0.0, 0.0, 0.0)),
            D::Color(Color::WHITE),
        ],
        T::Color,
    ),
    spec("darkened", &[("amount", T::Float)], &[], T::Color),
    spec_factory(
        "from_hsv",
        &[
            ("h", T::Float),
            ("s", T::Float),
            ("v", T::Float),
            ("alpha", T::Float),
        ],
        &[D::Float(1.0)],
        T::Color,
    ),
    spec_factory(
        "from_ok_hsl",
        &[
            ("h", T::Float),
            ("s", T::Float),
            ("l", T::Float),
            ("alpha", T::Float),
        ],
        &[D::Float(1.0)],
        T::Color,
    ),
    spec_factory(
        "from_rgba8",
        &[
            ("r8", T::Int),
            ("g8", T::Int),
            ("b8", T::Int),
            ("a8", T::Int),
        ],
        &[D::Int(255)],
        T::Color,
    ),
    spec_factory("from_rgbe9995", &[("rgbe", T::Int)], &[], T::Color),
    spec_factory(
        "from_string",
        &[("str", T::String), ("default", T::Color)],
        &[],
        T::Color,
    ),
    spec("get_luminance", &[], &[], T::Float),
    spec_factory("hex", &[("hex", T::Int)], &[], T::Color),
    spec_factory("hex64", &[("hex", T::Int)], &[], T::Color),
    spec_factory("html", &[("rgba", T::String)], &[], T::Color),
    spec_factory("html_is_valid", &[("color", T::String)], &[], T::Bool),
    spec("inverted", &[], &[], T::Color),
    spec("is_equal_approx", &[("to", T::Color)], &[], T::Bool),
    spec(
        "lerp",
        &[("to", T::Color), ("weight", T::Float)],
        &[],
        T::Color,
    ),
    spec("lightened", &[("amount", T::Float)], &[], T::Color),
    spec("linear_to_srgb", &[], &[], T::Color),
    spec("srgb_to_linear", &[], &[], T::Color),
    spec("to_abgr32", &[], &[], T::Int),
    spec("to_abgr64", &[], &[], T::Int),
    spec("to_argb32", &[], &[], T::Int),
    spec("to_argb64", &[], &[], T::Int),
    spec(
        "to_html",
        &[("with_alpha", T::Bool)],
        &[D::Bool(true)],
        T::String,
    ),
    spec("to_rgba32", &[], &[], T::Int),
    spec("to_rgba64", &[], &[], T::Int),
];

fn dispatch(object: &mut Object, method: &str, args: &[Variant]) -> Result<Variant, String> {
    let value = object_value::<Color>(object, "Color")?;
    let result = match method {
        "blend" => Variant::Color(value.blend(arg_color(args, 0, method)?)),
        "clamp" => {
            let min = arg_color(args, 0, method)?;
            let max = arg_color(args, 1, method)?;
            Variant::Color(Color::new(
                value.r.clamp(min.r, max.r),
                value.g.clamp(min.g, max.g),
                value.b.clamp(min.b, max.b),
                value.a.clamp(min.a, max.a),
            ))
        }
        "darkened" => Variant::Color(value.darkened(arg_float(args, 0, method)?)),
        "from_hsv" => Variant::Color(Color::from_hsv(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "from_ok_hsl" => Variant::Color(Color::from_ok_hsl(
            arg_float(args, 0, method)?,
            arg_float(args, 1, method)?,
            arg_float(args, 2, method)?,
            arg_float(args, 3, method)?,
        )),
        "from_rgba8" => Variant::Color(Color::from_rgba8(
            arg_int(args, 0, method)?,
            arg_int(args, 1, method)?,
            arg_int(args, 2, method)?,
            arg_int(args, 3, method)?,
        )),
        "from_rgbe9995" => Variant::Color(Color::from_rgbe9995(arg_int(args, 0, method)? as u32)),
        "from_string" => Variant::Color(Color::from_string(
            &arg_string(args, 0, method)?,
            arg_color(args, 1, method)?,
        )),
        "get_luminance" => Variant::Float(value.get_luminance() as f64),
        "hex" => Variant::Color(Color::hex(arg_int(args, 0, method)? as u32)),
        "hex64" => Variant::Color(Color::hex64(arg_int(args, 0, method)? as u64)),
        "html" => Variant::Color(Color::html(&arg_string(args, 0, method)?)),
        "html_is_valid" => Variant::Bool(Color::html_is_valid(&arg_string(args, 0, method)?)),
        "inverted" => Variant::Color(value.inverted()),
        "is_equal_approx" => Variant::Bool(value.is_equal_approx(arg_color(args, 0, method)?)),
        "lerp" => {
            Variant::Color(value.lerp(arg_color(args, 0, method)?, arg_float(args, 1, method)?))
        }
        "lightened" => Variant::Color(value.lightened(arg_float(args, 0, method)?)),
        "linear_to_srgb" => Variant::Color(value.linear_to_srgb()),
        "srgb_to_linear" => Variant::Color(value.srgb_to_linear()),
        "to_abgr32" => Variant::Int(value.to_abgr32() as i64),
        "to_abgr64" => Variant::Int(value.to_abgr64() as i64),
        "to_argb32" => Variant::Int(value.to_argb32() as i64),
        "to_argb64" => Variant::Int(value.to_argb64() as i64),
        "to_html" => Variant::String(GString::from_utf8(
            &value.to_html(arg_bool(args, 0, method)?),
        )),
        "to_rgba32" => Variant::Int(value.to_rgba32() as i64),
        "to_rgba64" => Variant::Int(value.to_rgba64() as i64),
        other => return Err(format!("Color has no method '{other}'")),
    };
    Ok(result)
}

fn get_r(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.r) as f64)
}

fn set_r(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.r = value.as_float() as f32;
    }
}

fn get_g(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.g) as f64)
}

fn set_g(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.g = value.as_float() as f32;
    }
}

fn get_b(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.b) as f64)
}

fn set_b(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.b = value.as_float() as f32;
    }
}

fn get_a(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(1.0, |c| c.a) as f64)
}

fn set_a(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.a = value.as_float() as f32;
    }
}

fn byte(value: f32) -> i64 {
    (value * 255.0).round().clamp(0.0, 255.0) as i64
}

fn get_r8(object: &Object) -> Variant {
    Variant::Int(object_value::<Color>(object, "Color").map_or(0, |c| byte(c.r)))
}

fn set_r8(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.r = value.as_int().clamp(0, 255) as f32 / 255.0;
    }
}

fn get_g8(object: &Object) -> Variant {
    Variant::Int(object_value::<Color>(object, "Color").map_or(0, |c| byte(c.g)))
}

fn set_g8(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.g = value.as_int().clamp(0, 255) as f32 / 255.0;
    }
}

fn get_b8(object: &Object) -> Variant {
    Variant::Int(object_value::<Color>(object, "Color").map_or(0, |c| byte(c.b)))
}

fn set_b8(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.b = value.as_int().clamp(0, 255) as f32 / 255.0;
    }
}

fn get_a8(object: &Object) -> Variant {
    Variant::Int(object_value::<Color>(object, "Color").map_or(255, |c| byte(c.a)))
}

fn set_a8(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.a = value.as_int().clamp(0, 255) as f32 / 255.0;
    }
}

fn get_h(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.get_h()) as f64)
}

fn set_h(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.set_hsv(
            value.as_float() as f32,
            color.get_s(),
            color.get_v(),
            color.a,
        );
    }
}

fn get_s(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.get_s()) as f64)
}

fn set_s(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.set_hsv(
            color.get_h(),
            value.as_float() as f32,
            color.get_v(),
            color.a,
        );
    }
}

fn get_v(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.get_v()) as f64)
}

fn set_v(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.set_hsv(
            color.get_h(),
            color.get_s(),
            value.as_float() as f32,
            color.a,
        );
    }
}

fn get_ok_h(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.get_ok_hsl_h()) as f64)
}

fn set_ok_h(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.set_ok_hsl(
            value.as_float() as f32,
            color.get_ok_hsl_s(),
            color.get_ok_hsl_l(),
            color.a,
        );
    }
}

fn get_ok_s(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.get_ok_hsl_s()) as f64)
}

fn set_ok_s(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.set_ok_hsl(
            color.get_ok_hsl_h(),
            value.as_float() as f32,
            color.get_ok_hsl_l(),
            color.a,
        );
    }
}

fn get_ok_l(object: &Object) -> Variant {
    Variant::Float(object_value::<Color>(object, "Color").map_or(0.0, |c| c.get_ok_hsl_l()) as f64)
}

fn set_ok_l(object: &mut Object, value: Variant) {
    if let Some(color) = object.state_mut::<Color>() {
        color.set_ok_hsl(
            color.get_ok_hsl_h(),
            color.get_ok_hsl_s(),
            value.as_float() as f32,
            color.a,
        );
    }
}

pub(super) fn register() {
    let info = ClassInfo::new("Color", Some("Object"))
        .constructor(|| Box::new(Color::default()))
        .property(property("r", T::Float, get_r, set_r))
        .property(property("g", T::Float, get_g, set_g))
        .property(property("b", T::Float, get_b, set_b))
        .property(property("a", T::Float, get_a, set_a))
        .property(property("r8", T::Int, get_r8, set_r8))
        .property(property("g8", T::Int, get_g8, set_g8))
        .property(property("b8", T::Int, get_b8, set_b8))
        .property(property("a8", T::Int, get_a8, set_a8))
        .property(property("h", T::Float, get_h, set_h))
        .property(property("s", T::Float, get_s, set_s))
        .property(property("v", T::Float, get_v, set_v))
        .property(property("ok_hsl_h", T::Float, get_ok_h, set_ok_h))
        .property(property("ok_hsl_s", T::Float, get_ok_s, set_ok_s))
        .property(property("ok_hsl_l", T::Float, get_ok_l, set_ok_l));
    register_builtin(info, METHODS, dispatch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::ObjectHandle;

    fn object() -> ObjectHandle {
        register();
        Object::new("Color").expect("Color is instantiable")
    }

    fn call(object: &ObjectHandle, method: &str, args: &[Variant]) -> Variant {
        object.lock().unwrap().call(method, args).unwrap()
    }

    #[test]
    fn registers_the_xml_surface() {
        register();
        let registered = bodot_core::object::class_db().get_method_list("Color");
        assert_eq!(registered.len(), METHODS.len());
        assert_eq!(METHODS.len(), 26, "XML method count changed");
        assert!(registered.iter().any(|m| m.name.as_str() == "from_ok_hsl"));
    }

    #[test]
    fn hex_hsv_blend_and_srgb_round_trip() {
        let object = object();
        assert_eq!(
            call(
                &object,
                "html",
                &[Variant::String(GString::from_utf8("#336699"))]
            ),
            Variant::Color(Color::new(
                0x33 as f32 / 255.0,
                0x66 as f32 / 255.0,
                0x99 as f32 / 255.0,
                1.0
            ))
        );
        let cyan = call(
            &object,
            "from_hsv",
            &[
                Variant::Float(0.5),
                Variant::Float(1.0),
                Variant::Float(1.0),
                Variant::Float(1.0),
            ],
        );
        match cyan {
            Variant::Color(cyan) => {
                assert!(cyan.is_equal_approx(Color::CYAN));
                assert!((cyan.get_h() - 0.5).abs() < 1e-5);
            }
            other => panic!("unexpected {other:?}"),
        }
        object.lock().unwrap().set("r", Variant::Float(1.0));
        let blended = call(
            &object,
            "blend",
            &[Variant::Color(Color::new(0.0, 0.0, 1.0, 0.5))],
        );
        match blended {
            Variant::Color(blended) => {
                assert!((blended.r - 0.5).abs() < 1e-5);
                assert!((blended.b - 0.5).abs() < 1e-5);
            }
            other => panic!("unexpected {other:?}"),
        }
        let linear = call(&object, "srgb_to_linear", &[]);
        match linear {
            Variant::Color(linear) => {
                let round = linear.linear_to_srgb();
                assert!(round.is_equal_approx(Color::RED));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn color_properties_and_okhsl_are_writable() {
        let object = object();
        {
            let mut color = object.lock().unwrap();
            color.set("r8", Variant::Int(255));
            color.set("g8", Variant::Int(128));
            color.set("a8", Variant::Int(64));
        }
        let color = match object.lock().unwrap().get("r") {
            Variant::Float(r) => r,
            other => panic!("unexpected {other:?}"),
        };
        assert!((color - 1.0).abs() < 1e-6);
        object.lock().unwrap().set("ok_hsl_h", Variant::Float(0.5));
        let h = match object.lock().unwrap().get("ok_hsl_h") {
            Variant::Float(h) => h,
            other => panic!("unexpected {other:?}"),
        };
        assert!((h - 0.5).abs() < 1e-3);
    }

    #[test]
    fn channel_and_hsv_properties_read_and_write() {
        let object = object();
        {
            let mut color = object.lock().unwrap();
            color.set("r", Variant::Float(0.2));
            color.set("g", Variant::Float(0.4));
            color.set("b", Variant::Float(0.6));
            color.set("a", Variant::Float(0.8));
        }
        let mut color = object.lock().unwrap();
        assert!(matches!(color.get("r"), Variant::Float(v) if (v - 0.2).abs() < 1e-6));
        assert!(matches!(color.get("g"), Variant::Float(v) if (v - 0.4).abs() < 1e-6));
        assert!(matches!(color.get("b"), Variant::Float(v) if (v - 0.6).abs() < 1e-6));
        assert!(matches!(color.get("a"), Variant::Float(v) if (v - 0.8).abs() < 1e-6));
        color.set("h", Variant::Float(0.5));
        color.set("s", Variant::Float(1.0));
        color.set("v", Variant::Float(1.0));
        assert!(matches!(color.get("h"), Variant::Float(h) if (h - 0.5).abs() < 1e-4));
        drop(color);
        assert_eq!(
            call(&object, "to_html", &[]),
            Variant::String(GString::from_utf8("00ffffcc"))
        );
        assert!(matches!(
            call(&object, "clamp", &[]),
            Variant::Color(c) if c.is_equal_approx(Color::new(0.0, 1.0, 1.0, 0.8))
        ));
    }

    #[test]
    fn rejects_wrong_argument_types() {
        let object = object();
        let error = object
            .lock()
            .unwrap()
            .call("blend", &[Variant::Float(1.0)])
            .unwrap_err();
        assert!(error.contains("expected Color"));
    }
}
