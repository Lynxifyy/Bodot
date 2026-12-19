//! `SpriteBase3D`, `Sprite3D`, `AnimatedSprite3D`, `Label3D` and `FogVolume`
//! (`scene/3d/sprite_3d.cpp`, `scene/3d/label_3d.cpp`, `scene/3d/fog_volume.cpp`).
//!
//! The property tables are macro driven: one `prop_class!` expansion per class
//! produces its state struct, defaults and registrations from the same list, so
//! the manifest scanner sees every property name.

use crate::node_3d::init_node3d_class;
use crate::visual_instance_3d::{init_visual_instance_3d_classes, GeometryInstance3DState};
use bodot_core::math::{Color, Rect2, Vector2, Vector3, Vector2i};
use bodot_core::object::{class_db, method, method_with_defaults, property, register_class, ClassInfo, Object};
use bodot_core::variant::{
    Array, Dictionary, PackedInt32Array, PackedVector3Array, Variant, VariantType,
};
use std::collections::BTreeMap;

macro_rules! prop_class {
    ($state:ident, $($name:literal, $ty:ident, $default:expr;)*) => {
        #[derive(Clone, Debug)]
        pub struct $state {
            pub values: BTreeMap<&'static str, Variant>,
        }

        impl Default for $state {
            fn default() -> Self {
                let mut values = BTreeMap::new();
                $(values.insert($name, $default);)*
                Self { values }
            }
        }

        impl $state {
            /// Every property the class registers, in manifest order.
            pub const PROPERTIES: &'static [(&'static str, VariantType)] =
                &[$(($name, VariantType::$ty)),*];

            fn register(builder: ClassInfo) -> ClassInfo {
                $(
                    let builder = builder.property(property(
                        $name,
                        VariantType::$ty,
                        |object| {
                            object
                                .state::<$state>()
                                .and_then(|state| state.values.get($name).cloned())
                                .unwrap_or(Variant::Nil)
                        },
                        |object, value| {
                            if let Some(state) = object.state_mut::<$state>() {
                                state.values.insert($name, value);
                            }
                        },
                    ));
                )*
                builder
            }
        }
    };
}

prop_class! {
    SpriteBase3DState,
    "alpha_antialiasing_edge", Float, Variant::Float(0.0);
    "alpha_antialiasing_mode", Int, Variant::Int(0);
    "alpha_cut", Int, Variant::Int(0);
    "alpha_hash_scale", Float, Variant::Float(1.0);
    "alpha_scissor_threshold", Float, Variant::Float(0.5);
    "axis", Int, Variant::Int(0);
    "billboard", Int, Variant::Int(0);
    "centered", Bool, Variant::Bool(true);
    "double_sided", Bool, Variant::Bool(true);
    "fixed_size", Bool, Variant::Bool(false);
    "flip_h", Bool, Variant::Bool(false);
    "flip_v", Bool, Variant::Bool(false);
    "modulate", Color, Variant::Color(Color::WHITE);
    "no_depth_test", Bool, Variant::Bool(false);
    "offset", Vector2, Variant::Vector2(Vector2::ZERO);
    "pixel_size", Float, Variant::Float(0.01);
    "render_priority", Int, Variant::Int(0);
    "shaded", Bool, Variant::Bool(false);
    "texture_filter", Int, Variant::Int(0);
    "transparent", Bool, Variant::Bool(true);
}

prop_class! {
    Sprite3DState,
    "frame", Int, Variant::Int(0);
    "frame_coords", Vector2i, Variant::Vector2i(Vector2i::ZERO);
    "hframes", Int, Variant::Int(1);
    "region_enabled", Bool, Variant::Bool(false);
    "region_rect", Rect2, Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::ZERO));
    "texture", Object, Variant::Nil;
    "vframes", Int, Variant::Int(1);
}

prop_class! {
    AnimatedSprite3DState,
    "animation", String, Variant::String(bodot_core::string::GString::from_utf8("default"));
    "autoplay", String, Variant::String(bodot_core::string::GString::from_utf8(""));
    "frame", Int, Variant::Int(0);
    "frame_progress", Float, Variant::Float(0.0);
    "speed_scale", Float, Variant::Float(1.0);
    "sprite_frames", Object, Variant::Nil;
}

prop_class! {
    Label3DState,
    "alpha_antialiasing_edge", Float, Variant::Float(0.0);
    "alpha_antialiasing_mode", Int, Variant::Int(0);
    "alpha_cut", Int, Variant::Int(0);
    "alpha_hash_scale", Float, Variant::Float(1.0);
    "alpha_scissor_threshold", Float, Variant::Float(0.5);
    "autowrap_mode", Int, Variant::Int(0);
    "autowrap_trim_flags", Int, Variant::Int(128);
    "billboard", Int, Variant::Int(0);
    "double_sided", Bool, Variant::Bool(true);
    "fixed_size", Bool, Variant::Bool(false);
    "font", Object, Variant::Nil;
    "font_size", Int, Variant::Int(32);
    "horizontal_alignment", Int, Variant::Int(1);
    "justification_flags", Int, Variant::Int(3);
    "language", String, Variant::String(bodot_core::string::GString::from_utf8(""));
    "line_spacing", Float, Variant::Float(0.0);
    "modulate", Color, Variant::Color(Color::WHITE);
    "no_depth_test", Bool, Variant::Bool(false);
    "offset", Vector2, Variant::Vector2(Vector2::ZERO);
    "outline_modulate", Color, Variant::Color(Color::WHITE);
    "outline_render_priority", Int, Variant::Int(-1);
    "outline_size", Int, Variant::Int(12);
    "pixel_size", Float, Variant::Float(0.005);
    "render_priority", Int, Variant::Int(0);
    "shaded", Bool, Variant::Bool(false);
    "structured_text_bidi_override", Int, Variant::Int(0);
    "structured_text_bidi_override_options", Array, Variant::Array(Array::new());
    "text", String, Variant::String(bodot_core::string::GString::from_utf8(""));
    "text_direction", Int, Variant::Int(0);
    "texture_filter", Int, Variant::Int(0);
    "uppercase", Bool, Variant::Bool(false);
    "vertical_alignment", Int, Variant::Int(1);
    "width", Float, Variant::Float(500.0);
}

prop_class! {
    FogVolumeState,
    "material", Object, Variant::Nil;
    "shape", Int, Variant::Int(0);
    "size", Vector3, Variant::Vector3(Vector3::new(2.0, 2.0, 2.0));
}

fn arg_int(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|value| value.as_int()).unwrap_or(0)
}

fn arg_bool(args: &[Variant], index: usize) -> bool {
    args.get(index).map(|value| value.as_bool()).unwrap_or(false)
}

/// Classes whose `get_draw_flag`/`set_draw_flag` map a flag id to a property.
trait HasDrawFlags {
    const FLAGS: &'static [&'static str];
}

impl HasDrawFlags for SpriteBase3DState {
    const FLAGS: &'static [&'static str] = &[
        "transparent",
        "shaded",
        "double_sided",
        "no_depth_test",
        "fixed_size",
    ];
}

impl HasDrawFlags for Label3DState {
    const FLAGS: &'static [&'static str] = &[
        "shaded",
        "double_sided",
        "no_depth_test",
        "fixed_size",
    ];
}

fn draw_flag<S: HasDrawFlags>(flag: i64) -> Option<&'static str> {
    if flag < 0 || flag as usize >= S::FLAGS.len() {
        return None;
    }
    Some(S::FLAGS[flag as usize])
}

fn m_get_draw_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flag = arg_int(args, 0);
    let value = if object.is_class("Label3D") {
        let name = draw_flag::<Label3DState>(flag);
        name.map(|name| label_flag_value(object, name))
    } else {
        let name = draw_flag::<SpriteBase3DState>(flag);
        name.map(|name| sprite_flag_value(object, name))
    };
    Ok(Variant::Bool(value.unwrap_or(false)))
}

fn label_flag_value(object: &Object, name: &str) -> bool {
    object
        .state::<Label3DState>()
        .and_then(|state| state.values.get(name))
        .map(|value| value.as_bool())
        .unwrap_or(false)
}

fn sprite_flag_value(object: &Object, name: &str) -> bool {
    object
        .state::<SpriteBase3DState>()
        .and_then(|state| state.values.get(name))
        .map(|value| value.as_bool())
        .unwrap_or(false)
}

fn m_set_draw_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flag = arg_int(args, 0);
    let enabled = arg_bool(args, 1);
    if object.is_class("Label3D") {
        let name = draw_flag::<Label3DState>(flag);
        if let (Some(name), Some(state)) = (name, object.state_mut::<Label3DState>()) {
            state.values.insert(name, Variant::Bool(enabled));
        }
    } else {
        let name = draw_flag::<SpriteBase3DState>(flag);
        if let (Some(name), Some(state)) = (name, object.state_mut::<SpriteBase3DState>()) {
            state.values.insert(name, Variant::Bool(enabled));
        }
    }
    Ok(Variant::Nil)
}

fn sprite_quad_arrays(object: &Object) -> Dictionary {
    let centered = object
        .state::<SpriteBase3DState>()
        .and_then(|state| state.values.get("centered"))
        .map(|value| value.as_bool())
        .unwrap_or(true);
    let pixel = object
        .state::<SpriteBase3DState>()
        .and_then(|state| state.values.get("pixel_size"))
        .map(|value| value.as_float() as f32)
        .unwrap_or(0.01);
    let half = if centered { 0.5 } else { 0.0 };
    let mut vertices = PackedVector3Array::new();
    for (x, y) in [(-half, half), (half, half), (half, -half), (-half, -half)] {
        vertices.push_back(Vector3::new(x as f32 * pixel, y as f32 * pixel, 0.0));
    }
    let mut indices = PackedInt32Array::new();
    for index in [0, 1, 2, 0, 2, 3] {
        indices.push_back(index);
    }
    let arrays = Dictionary::new();
    arrays.insert(
        Variant::String(bodot_core::string::GString::from_utf8("vertices")),
        Variant::PackedVector3Array(vertices),
    );
    arrays.insert(
        Variant::String(bodot_core::string::GString::from_utf8("index")),
        Variant::PackedInt32Array(indices),
    );
    arrays
}

fn m_generate_triangle_mesh(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mesh = Object::new("ArrayMesh").ok_or("ArrayMesh is not registered")?;
    let id = {
        let mut mesh_object = mesh.lock().unwrap_or_else(|error| error.into_inner());
        mesh_object
            .call(
                "add_surface_from_arrays",
                &[Variant::Dictionary(sprite_quad_arrays(object))],
            )
            .map_err(|error| format!("{error:?}"))?;
        mesh_object.get_instance_id().get_id()
    };
    Ok(Variant::Object(id))
}

fn m_get_item_rect(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let (width, height) = match object
        .state::<Sprite3DState>()
        .and_then(|state| state.values.get("region_rect"))
    {
        Some(Variant::Rect2(rect)) if rect.size.x > 0.0 && rect.size.y > 0.0 => {
            (rect.size.x, rect.size.y)
        }
        _ => (0.0, 0.0),
    };
    Ok(Variant::Rect2(Rect2::new(
        Vector2::ZERO,
        Vector2::new(width, height),
    )))
}

fn frame_count(object: &Object) -> i64 {
    let hframes = object
        .state::<Sprite3DState>()
        .and_then(|state| state.values.get("hframes"))
        .map(|value| value.as_int().max(1))
        .unwrap_or(1);
    let vframes = object
        .state::<Sprite3DState>()
        .and_then(|state| state.values.get("vframes"))
        .map(|value| value.as_int().max(1))
        .unwrap_or(1);
    hframes * vframes
}

fn set_sprite_value(object: &mut Object, name: &'static str, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite3DState>() {
        state.values.insert(name, value);
    }
}

fn m_set_frame(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let frame = arg_int(args, 0);
    let count = frame_count(object);
    set_sprite_value(object, "frame", Variant::Int(frame.clamp(0, count - 1)));
    Ok(Variant::Nil)
}

fn m_get_frame(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        object
            .state::<Sprite3DState>()
            .and_then(|state| state.values.get("frame"))
            .map(|value| value.as_int())
            .unwrap_or(0),
    ))
}

fn m_set_frame_coords(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let coords = match args.first() {
        Some(Variant::Vector2i(coords)) => *coords,
        _ => Vector2i::ZERO,
    };
    let hframes = object
        .state::<Sprite3DState>()
        .and_then(|state| state.values.get("hframes"))
        .map(|value| value.as_int().max(1))
        .unwrap_or(1);
    let x = coords.x.clamp(0, hframes as i32 - 1) as i64;
    let y = coords.y.max(0) as i64;
    set_sprite_value(object, "frame_coords", Variant::Vector2i(Vector2i::new(x as i32, y as i32)));
    set_sprite_value(object, "frame", Variant::Int(y * hframes + x));
    Ok(Variant::Nil)
}

fn m_get_frame_coords(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let coords = object
        .state::<Sprite3DState>()
        .and_then(|state| state.values.get("frame_coords"))
        .and_then(|value| match value {
            Variant::Vector2i(coords) => Some(*coords),
            _ => None,
        })
        .unwrap_or(Vector2i::ZERO);
    Ok(Variant::Vector2i(coords))
}

fn animated_value(object: &Object, name: &'static str) -> Variant {
    object
        .state::<AnimatedSprite3DState>()
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn set_animated_value(object: &mut Object, name: &'static str, value: Variant) {
    if let Some(state) = object.state_mut::<AnimatedSprite3DState>() {
        state.values.insert(name, value);
    }
}

fn m_play(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = match args.first() {
        Some(Variant::String(name)) => name.to_string(),
        _ => "default".to_string(),
    };
    let speed = args
        .get(1)
        .map(|value| value.as_float() as f32)
        .unwrap_or(1.0);
    let from_end = arg_bool(args, 2);
    set_animated_value(
        object,
        "animation",
        Variant::String(bodot_core::string::GString::from_utf8(&name)),
    );
    set_animated_value(object, "speed_scale", Variant::Float(speed as f64));
    if from_end {
        set_animated_value(object, "frame_progress", Variant::Float(1.0));
    }
    set_animated_value(object, "playing", Variant::Bool(true));
    Ok(Variant::Nil)
}

fn m_play_backwards(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = match args.first() {
        Some(Variant::String(name)) => name.to_string(),
        _ => "default".to_string(),
    };
    set_animated_value(
        object,
        "animation",
        Variant::String(bodot_core::string::GString::from_utf8(&name)),
    );
    set_animated_value(object, "speed_scale", Variant::Float(-1.0));
    set_animated_value(object, "playing", Variant::Bool(true));
    Ok(Variant::Nil)
}

fn m_pause(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_animated_value(object, "paused", Variant::Bool(true));
    Ok(Variant::Nil)
}

fn m_stop(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_animated_value(object, "playing", Variant::Bool(false));
    set_animated_value(object, "paused", Variant::Bool(false));
    set_animated_value(object, "frame", Variant::Int(0));
    set_animated_value(object, "frame_progress", Variant::Float(0.0));
    Ok(Variant::Nil)
}

fn m_is_playing(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let playing = animated_value(object, "playing").as_bool()
        && !animated_value(object, "paused").as_bool();
    Ok(Variant::Bool(playing))
}

fn m_get_playing_speed(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if !animated_value(object, "playing").as_bool() || animated_value(object, "paused").as_bool() {
        return Ok(Variant::Float(0.0));
    }
    Ok(Variant::Float(animated_value(object, "speed_scale").as_float()))
}

fn m_set_frame_and_progress(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let frame = arg_int(args, 0).max(0);
    let progress = args
        .get(1)
        .map(|value| value.as_float())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    set_animated_value(object, "frame", Variant::Int(frame));
    set_animated_value(object, "frame_progress", Variant::Float(progress));
    Ok(Variant::Nil)
}

fn g_label_cast_shadow(object: &Object) -> Variant {
    Variant::Int(
        object
            .state::<GeometryInstance3DState>()
            .map(|state| state.cast_shadow)
            .unwrap_or(0),
    )
}

fn s_label_cast_shadow(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<GeometryInstance3DState>() {
        state.cast_shadow = value.as_int();
    }
}

fn g_label_gi_mode(object: &Object) -> Variant {
    Variant::Int(
        object
            .state::<GeometryInstance3DState>()
            .map(|state| state.gi_mode)
            .unwrap_or(0),
    )
}

fn s_label_gi_mode(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<GeometryInstance3DState>() {
        state.gi_mode = value.as_int();
    }
}

fn m_label_generate_triangle_mesh(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let mesh = Object::new("ArrayMesh").ok_or("ArrayMesh is not registered")?;
    let mut mesh_object = mesh.lock().unwrap_or_else(|error| error.into_inner());
    mesh_object
        .call(
            "add_surface_from_arrays",
            &[Variant::Dictionary(sprite_quad_arrays(object))],
        )
        .map_err(|error| format!("{error:?}"))?;
    let id = mesh_object.get_instance_id().get_id();
    drop(mesh_object);
    Ok(Variant::Object(id))
}

/// Registers the sprite, label and fog volume classes.
pub fn init_sprite_3d_classes() {
    init_node3d_class();
    init_visual_instance_3d_classes();
    crate::mesh_3d::init_mesh_3d_classes();
    if class_db().class_exists("SpriteBase3D") {
        return;
    }
    let info = SpriteBase3DState::register(ClassInfo::new("SpriteBase3D", Some("GeometryInstance3D")))
        .constructor(|| Box::new(SpriteBase3DState::default()))
        .method(method_with_defaults(
            "generate_triangle_mesh",
            &[],
            &[],
            VariantType::Object,
            m_generate_triangle_mesh,
        ))
        .method(method_with_defaults(
            "get_item_rect",
            &[],
            &[],
            VariantType::Rect2,
            m_get_item_rect,
        ))
        .method(method(
            "get_draw_flag",
            &[("flag", VariantType::Int)],
            VariantType::Bool,
            m_get_draw_flag,
        ))
        .method(method(
            "set_draw_flag",
            &[("flag", VariantType::Int), ("enabled", VariantType::Bool)],
            VariantType::Nil,
            m_set_draw_flag,
        ));
    register_class(info).expect("SpriteBase3D");

    let info = Sprite3DState::register(ClassInfo::new("Sprite3D", Some("SpriteBase3D")))
        .constructor(|| Box::new(Sprite3DState::default()))
        .method(method(
            "set_frame",
            &[("frame", VariantType::Int)],
            VariantType::Nil,
            m_set_frame,
        ))
        .method(method("get_frame", &[], VariantType::Int, m_get_frame))
        .method(method(
            "set_frame_coords",
            &[("coords", VariantType::Vector2i)],
            VariantType::Nil,
            m_set_frame_coords,
        ))
        .method(method(
            "get_frame_coords",
            &[],
            VariantType::Vector2i,
            m_get_frame_coords,
        ));
    register_class(info).expect("Sprite3D");

    let info = AnimatedSprite3DState::register(ClassInfo::new("AnimatedSprite3D", Some("SpriteBase3D")))
        .constructor(|| Box::new(AnimatedSprite3DState::default()))
        .method(method_with_defaults(
            "play",
            &[
                ("name", VariantType::String),
                ("custom_speed", VariantType::Float),
                ("from_end", VariantType::Bool),
            ],
            &[
                Variant::String(bodot_core::string::GString::from_utf8("")),
                Variant::Float(1.0),
                Variant::Bool(false),
            ],
            VariantType::Nil,
            m_play,
        ))
        .method(method_with_defaults(
            "play_backwards",
            &[("name", VariantType::String)],
            &[Variant::String(bodot_core::string::GString::from_utf8(""))],
            VariantType::Nil,
            m_play_backwards,
        ))
        .method(method("pause", &[], VariantType::Nil, m_pause))
        .method(method("stop", &[], VariantType::Nil, m_stop))
        .method(method("is_playing", &[], VariantType::Bool, m_is_playing))
        .method(method(
            "get_playing_speed",
            &[],
            VariantType::Float,
            m_get_playing_speed,
        ))
        .method(method(
            "set_frame_and_progress",
            &[("frame", VariantType::Int), ("progress", VariantType::Float)],
            VariantType::Nil,
            m_set_frame_and_progress,
        ));
    register_class(info).expect("AnimatedSprite3D");

    let info = Label3DState::register(ClassInfo::new("Label3D", Some("GeometryInstance3D")))
        .constructor(|| Box::new(Label3DState::default()))
        .method(method_with_defaults(
            "generate_triangle_mesh",
            &[],
            &[],
            VariantType::Object,
            m_label_generate_triangle_mesh,
        ))
        .method(method(
            "get_draw_flag",
            &[("flag", VariantType::Int)],
            VariantType::Bool,
            m_get_draw_flag,
        ))
        .method(method(
            "set_draw_flag",
            &[("flag", VariantType::Int), ("enabled", VariantType::Bool)],
            VariantType::Nil,
            m_set_draw_flag,
        ))
        .property(property(
            "cast_shadow",
            VariantType::Int,
            g_label_cast_shadow,
            s_label_cast_shadow,
        ))
        .property(property(
            "gi_mode",
            VariantType::Int,
            g_label_gi_mode,
            s_label_gi_mode,
        ));
    register_class(info).expect("Label3D");

    let info = FogVolumeState::register(ClassInfo::new("FogVolume", Some("VisualInstance3D")))
        .constructor(|| Box::new(FogVolumeState::default()));
    register_class(info).expect("FogVolume");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_sprite_3d_classes();
        guard
    }

    #[test]
    fn sprite_base_defaults_and_draw_flags() {
        let _guard = setup();
        let node = Object::new("Sprite3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("centered"), Variant::Bool(true));
        assert_eq!(object.get("pixel_size"), Variant::Float(0.01));
        assert_eq!(object.get("modulate"), Variant::Color(Color::WHITE));
        assert_eq!(object.get("hframes"), Variant::Int(1));
        assert_eq!(object.get("vframes"), Variant::Int(1));
        assert_eq!(
            object.call("get_draw_flag", &[Variant::Int(0)]).unwrap(),
            Variant::Bool(true)
        );
        object
            .call("set_draw_flag", &[Variant::Int(0), Variant::Bool(false)])
            .unwrap();
        assert_eq!(object.get("transparent"), Variant::Bool(false));
        assert_eq!(
            object.call("get_draw_flag", &[Variant::Int(99)]).unwrap(),
            Variant::Bool(false)
        );
    }

    #[test]
    fn sprite_base_3d_standalone() {
        let _guard = setup();
        let node = Object::new("SpriteBase3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("billboard"), Variant::Int(0));
        assert_eq!(object.get("axis"), Variant::Int(0));
        assert_eq!(
            object.call("get_item_rect", &[]).unwrap(),
            Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::ZERO))
        );
        let mesh = object.call("generate_triangle_mesh", &[]).unwrap();
        assert!(matches!(mesh, Variant::Object(id) if id != 0));
    }

    #[test]
    fn sprite_frames_wrap_and_clamp() {
        let _guard = setup();
        let node = Object::new("Sprite3D").unwrap();
        let mut object = node.lock().unwrap();
        object.set("hframes", Variant::Int(4));
        object.set("vframes", Variant::Int(2));
        object.call("set_frame", &[Variant::Int(99)]).unwrap();
        assert_eq!(object.get("frame"), Variant::Int(7));
        object
            .call(
                "set_frame_coords",
                &[Variant::Vector2i(Vector2i::new(2, 1))],
            )
            .unwrap();
        assert_eq!(object.get("frame"), Variant::Int(6));
        assert_eq!(
            object.get("frame_coords"),
            Variant::Vector2i(Vector2i::new(2, 1))
        );
        let mesh = object.call("generate_triangle_mesh", &[]).unwrap();
        assert!(matches!(mesh, Variant::Object(id) if id != 0));
    }

    #[test]
    fn animated_sprite_playback_state() {
        let _guard = setup();
        let node = Object::new("AnimatedSprite3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("animation"), Variant::String(bodot_core::string::GString::from_utf8("default")));
        assert_eq!(object.call("is_playing", &[]).unwrap(), Variant::Bool(false));
        object
            .call(
                "play",
                &[
                    Variant::String(bodot_core::string::GString::from_utf8("run")),
                    Variant::Float(2.0),
                    Variant::Bool(false),
                ],
            )
            .unwrap();
        assert_eq!(object.get("animation"), Variant::String(bodot_core::string::GString::from_utf8("run")));
        assert_eq!(object.call("is_playing", &[]).unwrap(), Variant::Bool(true));
        assert_eq!(
            object.call("get_playing_speed", &[]).unwrap(),
            Variant::Float(2.0)
        );
        object.call("pause", &[]).unwrap();
        assert_eq!(object.call("is_playing", &[]).unwrap(), Variant::Bool(false));
        object
            .call(
                "set_frame_and_progress",
                &[Variant::Int(3), Variant::Float(0.5)],
            )
            .unwrap();
        assert_eq!(object.get("frame"), Variant::Int(3));
        assert_eq!(object.get("frame_progress"), Variant::Float(0.5));
        object.call("stop", &[]).unwrap();
        assert_eq!(object.get("frame"), Variant::Int(0));
    }

    #[test]
    fn label3d_properties_and_inherited_modes() {
        let _guard = setup();
        let node = Object::new("Label3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("font_size"), Variant::Int(32));
        assert_eq!(object.get("width"), Variant::Float(500.0));
        assert_eq!(object.get("outline_size"), Variant::Int(12));
        assert_eq!(object.get("uppercase"), Variant::Bool(false));
        object.set("cast_shadow", Variant::Int(2));
        assert_eq!(object.get("cast_shadow"), Variant::Int(2));
        object.set("gi_mode", Variant::Int(1));
        assert_eq!(object.get("gi_mode"), Variant::Int(1));
        assert_eq!(
            object.call("get_draw_flag", &[Variant::Int(1)]).unwrap(),
            Variant::Bool(true)
        );
    }

    #[test]
    fn fog_volume_defaults() {
        let _guard = setup();
        let node = Object::new("FogVolume").unwrap();
        let object = node.lock().unwrap();
        assert_eq!(
            object.get("size"),
            Variant::Vector3(Vector3::new(2.0, 2.0, 2.0))
        );
        assert_eq!(object.get("shape"), Variant::Int(0));
        assert_eq!(object.get("material"), Variant::Nil);
    }
}
