//! `Environment` and `WorldEnvironment` (`scene/resources/environment.cpp`,
//! `scene/3d/world_environment.cpp`).
//!
//! The environment is a bag of render settings: background, ambient light, fog,
//! glow, tonemapping, SSAO/SSIL/SSR, SDFGI and volumetric fog. The values are
//! stored by property name; the table below is the single source of truth for
//! the type list, the defaults and the registrations.

use bodot_core::math::Color;
use bodot_core::object::{class_db, method, property, register_class, ClassInfo, Object};
use bodot_core::variant::{Variant, VariantType};
use std::collections::BTreeMap;

pub mod bg_mode {
    pub const CLEAR_COLOR: i64 = 0;
    pub const COLOR: i64 = 1;
    pub const SKY: i64 = 2;
    pub const CANVAS: i64 = 3;
    pub const KEEP: i64 = 4;
    pub const CAMERA_FEED: i64 = 5;
    pub const MAX: i64 = 6;
}

pub mod ambient_source {
    pub const BG: i64 = 0;
    pub const DISABLED: i64 = 1;
    pub const COLOR: i64 = 2;
    pub const SKY: i64 = 3;
}

pub mod reflection_source {
    pub const BG: i64 = 0;
    pub const DISABLED: i64 = 1;
    pub const SKY: i64 = 2;
}

pub mod fog_mode {
    pub const EXPONENTIAL: i64 = 0;
    pub const DEPTH: i64 = 1;
}

pub mod glow_blend_mode {
    pub const ADDITIVE: i64 = 0;
    pub const SCREEN: i64 = 1;
    pub const SOFTLIGHT: i64 = 2;
    pub const REPLACE: i64 = 3;
    pub const MIX: i64 = 4;
}

pub mod tone_mapper {
    pub const LINEAR: i64 = 0;
    pub const REINHARDT: i64 = 1;
    pub const FILMIC: i64 = 2;
    pub const ACES: i64 = 3;
    pub const AGX: i64 = 4;
}

pub mod sdfgi_y_scale {
    pub const Y_SCALE_50_PERCENT: i64 = 0;
    pub const Y_SCALE_75_PERCENT: i64 = 1;
    pub const Y_SCALE_100_PERCENT: i64 = 2;
}

#[derive(Clone, Debug, Default)]
pub struct EnvironmentState {
    pub values: BTreeMap<&'static str, Variant>,
}

#[derive(Clone, Debug, Default)]
pub struct WorldEnvironmentState {
    pub environment: Option<u64>,
    pub camera_attributes: Option<u64>,
    pub compositor: Option<u64>,
}

fn environment(object: &Object) -> Option<&EnvironmentState> {
    object.state::<EnvironmentState>()
}

fn environment_mut(object: &mut Object) -> Option<&mut EnvironmentState> {
    object.state_mut::<EnvironmentState>()
}

fn env_get(object: &Object, name: &'static str) -> Variant {
    environment(object)
        .and_then(|state| state.values.get(name).cloned())
        .unwrap_or(Variant::Nil)
}

fn env_set(object: &mut Object, name: &'static str, value: Variant) {
    let value = clamp_value(name, value);
    if let Some(state) = environment_mut(object) {
        state.values.insert(name, value);
    }
}

fn clamp_value(name: &str, value: Variant) -> Variant {
    match name {
        name if name.starts_with("glow_levels/") => Variant::Float(value.as_float().max(0.0)),
        "sdfgi_cascades" => Variant::Int(value.as_int().clamp(0, 5)),
        "sdfgi_y_scale" => Variant::Int(value.as_int().clamp(0, 2)),
        "ssr_max_steps" => Variant::Int(value.as_int().max(1)),
        "background_camera_feed_id" => Variant::Int(value.as_int().max(1)),
        "sdfgi_min_cell_size" => Variant::Float(value.as_float().max(0.001)),
        _ => value,
    }
}

macro_rules! env_properties {
    ($( $name:literal, $ty:ident, $default:expr; )*) => {
        /// Every upstream `Environment` property, in manifest order.
        pub const ENV_PROPERTIES: &[(&str, VariantType)] = &[$(($name, VariantType::$ty)),*];

        fn default_values() -> BTreeMap<&'static str, Variant> {
            let mut values = BTreeMap::new();
            $(values.insert($name, $default);)*
            values
        }

        fn register_properties(builder: ClassInfo) -> ClassInfo {
            $(
                let builder = builder.property(property(
                    $name,
                    VariantType::$ty,
                    |object| env_get(object, $name),
                    |object, value| env_set(object, $name, value),
                ));
            )*
            builder
        }
    };
}

fn white() -> Variant {
    Variant::Color(Color::WHITE)
}

fn black() -> Variant {
    Variant::Color(Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    })
}

env_properties! {
    "adjustment_brightness", Float, Variant::Float(1.0);
    "adjustment_color_correction", Object, Variant::Nil;
    "adjustment_contrast", Float, Variant::Float(1.0);
    "adjustment_enabled", Bool, Variant::Bool(false);
    "adjustment_saturation", Float, Variant::Float(1.0);
    "ambient_light_color", Color, black();
    "ambient_light_energy", Float, Variant::Float(1.0);
    "ambient_light_sky_contribution", Float, Variant::Float(1.0);
    "ambient_light_source", Int, Variant::Int(ambient_source::BG);
    "background_camera_feed_id", Int, Variant::Int(1);
    "background_canvas_max_layer", Int, Variant::Int(0);
    "background_color", Color, black();
    "background_energy_multiplier", Float, Variant::Float(1.0);
    "background_intensity", Float, Variant::Float(1.0);
    "background_mode", Int, Variant::Int(bg_mode::CLEAR_COLOR);
    "fog_aerial_perspective", Float, Variant::Float(0.0);
    "fog_density", Float, Variant::Float(0.01);
    "fog_depth_begin", Float, Variant::Float(10.0);
    "fog_depth_curve", Float, Variant::Float(1.0);
    "fog_depth_end", Float, Variant::Float(100.0);
    "fog_enabled", Bool, Variant::Bool(false);
    "fog_height", Float, Variant::Float(0.0);
    "fog_height_density", Float, Variant::Float(0.0);
    "fog_light_color", Color, white();
    "fog_light_energy", Float, Variant::Float(1.0);
    "fog_mode", Int, Variant::Int(fog_mode::EXPONENTIAL);
    "fog_sky_affect", Float, Variant::Float(1.0);
    "fog_sun_scatter", Float, Variant::Float(0.0);
    "glow_blend_mode", Int, Variant::Int(glow_blend_mode::SOFTLIGHT);
    "glow_bloom", Float, Variant::Float(0.0);
    "glow_enabled", Bool, Variant::Bool(false);
    "glow_hdr_luminance_cap", Float, Variant::Float(12.0);
    "glow_hdr_scale", Float, Variant::Float(2.0);
    "glow_hdr_threshold", Float, Variant::Float(1.0);
    "glow_intensity", Float, Variant::Float(0.8);
    "glow_levels/1", Float, Variant::Float(0.0);
    "glow_levels/2", Float, Variant::Float(0.0);
    "glow_levels/3", Float, Variant::Float(1.0);
    "glow_levels/4", Float, Variant::Float(0.0);
    "glow_levels/5", Float, Variant::Float(0.0);
    "glow_levels/6", Float, Variant::Float(0.0);
    "glow_levels/7", Float, Variant::Float(0.0);
    "glow_map", Object, Variant::Nil;
    "glow_map_strength", Float, Variant::Float(0.8);
    "glow_mix", Float, Variant::Float(0.05);
    "glow_normalized", Bool, Variant::Bool(false);
    "glow_strength", Float, Variant::Float(1.0);
    "reflected_light_source", Int, Variant::Int(reflection_source::BG);
    "sdfgi_bounce_feedback", Float, Variant::Float(0.5);
    "sdfgi_cascade0_distance", Float, Variant::Float(0.0);
    "sdfgi_cascades", Int, Variant::Int(3);
    "sdfgi_enabled", Bool, Variant::Bool(false);
    "sdfgi_energy", Float, Variant::Float(1.0);
    "sdfgi_max_distance", Float, Variant::Float(256.0);
    "sdfgi_min_cell_size", Float, Variant::Float(0.1);
    "sdfgi_normal_bias", Float, Variant::Float(0.4);
    "sdfgi_probe_bias", Float, Variant::Float(0.4);
    "sdfgi_read_sky_light", Bool, Variant::Bool(true);
    "sdfgi_use_occlusion", Bool, Variant::Bool(true);
    "sdfgi_y_scale", Int, Variant::Int(sdfgi_y_scale::Y_SCALE_50_PERCENT);
    "sky", Object, Variant::Nil;
    "sky_custom_fov", Float, Variant::Float(0.0);
    "sky_rotation", Float, Variant::Float(0.0);
    "ssao_ao_channel_affect", Float, Variant::Float(0.0);
    "ssao_detail", Float, Variant::Float(0.5);
    "ssao_enabled", Bool, Variant::Bool(false);
    "ssao_horizon", Float, Variant::Float(0.06);
    "ssao_intensity", Float, Variant::Float(2.0);
    "ssao_light_affect", Float, Variant::Float(0.0);
    "ssao_power", Float, Variant::Float(1.5);
    "ssao_radius", Float, Variant::Float(1.0);
    "ssao_sharpness", Float, Variant::Float(0.98);
    "ssil_enabled", Bool, Variant::Bool(false);
    "ssil_intensity", Float, Variant::Float(1.0);
    "ssil_normal_rejection", Float, Variant::Float(1.0);
    "ssil_radius", Float, Variant::Float(5.0);
    "ssil_sharpness", Float, Variant::Float(0.98);
    "ssr_depth_tolerance", Float, Variant::Float(0.2);
    "ssr_enabled", Bool, Variant::Bool(false);
    "ssr_fade_in", Float, Variant::Float(0.15);
    "ssr_fade_out", Float, Variant::Float(2.0);
    "ssr_max_steps", Int, Variant::Int(64);
    "tonemap_agx_contrast", Float, Variant::Float(1.25);
    "tonemap_agx_white", Float, Variant::Float(16.29);
    "tonemap_exposure", Float, Variant::Float(1.0);
    "tonemap_mode", Int, Variant::Int(tone_mapper::LINEAR);
    "tonemap_white", Float, Variant::Float(1.0);
    "volumetric_fog_albedo", Color, white();
    "volumetric_fog_ambient_inject", Float, Variant::Float(0.0);
    "volumetric_fog_anisotropy", Float, Variant::Float(0.0);
    "volumetric_fog_density", Float, Variant::Float(0.05);
    "volumetric_fog_detail_spread", Float, Variant::Float(1.5);
    "volumetric_fog_emission", Color, black();
    "volumetric_fog_emission_energy", Float, Variant::Float(1.0);
    "volumetric_fog_enabled", Bool, Variant::Bool(false);
    "volumetric_fog_gi_inject", Float, Variant::Float(0.0);
    "volumetric_fog_length", Float, Variant::Float(64.0);
    "volumetric_fog_sky_affect", Float, Variant::Float(1.0);
    "volumetric_fog_temporal_reprojection_amount", Float, Variant::Float(0.9);
    "volumetric_fog_temporal_reprojection_enabled", Bool, Variant::Bool(true);
}

fn m_set_glow_level(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let level = args.first().map(|value| value.as_int()).unwrap_or(0);
    let intensity = args.get(1).map(|value| value.as_float()).unwrap_or(0.0);
    if !(1..=7).contains(&level) {
        return Ok(Variant::Nil);
    }
    let name = GLOW_LEVEL_NAMES[(level - 1) as usize];
    if let Some(state) = environment_mut(object) {
        state
            .values
            .insert(name, Variant::Float(intensity.max(0.0)));
    }
    Ok(Variant::Nil)
}

fn m_get_glow_level(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let level = args.first().map(|value| value.as_int()).unwrap_or(0);
    if !(1..=7).contains(&level) {
        return Ok(Variant::Float(0.0));
    }
    let value = env_get(object, GLOW_LEVEL_NAMES[(level - 1) as usize]);
    Ok(Variant::Float(value.as_float()))
}

const GLOW_LEVEL_NAMES: [&str; 7] = [
    "glow_levels/1",
    "glow_levels/2",
    "glow_levels/3",
    "glow_levels/4",
    "glow_levels/5",
    "glow_levels/6",
    "glow_levels/7",
];

fn world_environment_field(object: &Object, name: &'static str) -> Variant {
    let value = object
        .state::<WorldEnvironmentState>()
        .and_then(|state| match name {
            "environment" => state.environment,
            "camera_attributes" => state.camera_attributes,
            _ => state.compositor,
        });
    match value {
        Some(id) => Variant::Object(id),
        None => Variant::Nil,
    }
}

fn set_world_environment_field(object: &mut Object, name: &'static str, value: Variant) {
    let id = match value {
        Variant::Object(id) => Some(id),
        _ => None,
    };
    if let Some(state) = object.state_mut::<WorldEnvironmentState>() {
        match name {
            "environment" => state.environment = id,
            "camera_attributes" => state.camera_attributes = id,
            _ => state.compositor = id,
        }
    }
}

/// Registers `Environment` and `WorldEnvironment`.
pub fn init_environment_classes() {
    crate::node::init_node_classes();
    if class_db().class_exists("Environment") {
        return;
    }
    let info = ClassInfo::new("Environment", Some("Resource"))
        .constructor(|| {
            Box::new(EnvironmentState {
                values: default_values(),
            })
        })
        .method(method(
            "set_glow_level",
            &[("idx", VariantType::Int), ("intensity", VariantType::Float)],
            VariantType::Nil,
            m_set_glow_level,
        ))
        .method(method(
            "get_glow_level",
            &[("idx", VariantType::Int)],
            VariantType::Float,
            m_get_glow_level,
        ));
    register_class(register_properties(info)).expect("Environment");

    let info = ClassInfo::new("WorldEnvironment", Some("Node"))
        .constructor(|| Box::new(WorldEnvironmentState::default()))
        .property(property(
            "environment",
            VariantType::Object,
            |object| world_environment_field(object, "environment"),
            |object, value| set_world_environment_field(object, "environment", value),
        ))
        .property(property(
            "camera_attributes",
            VariantType::Object,
            |object| world_environment_field(object, "camera_attributes"),
            |object, value| set_world_environment_field(object, "camera_attributes", value),
        ))
        .property(property(
            "compositor",
            VariantType::Object,
            |object| world_environment_field(object, "compositor"),
            |object, value| set_world_environment_field(object, "compositor", value),
        ));
    register_class(info).expect("WorldEnvironment");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        init_environment_classes();
        guard
    }

    #[test]
    fn defaults_match_the_documented_environment_values() {
        let _guard = setup();
        let node = Object::new("Environment").unwrap();
        let object = node.lock().unwrap();
        assert_eq!(object.get("background_mode"), Variant::Int(0));
        assert_eq!(object.get("fog_density"), Variant::Float(0.01));
        assert_eq!(object.get("glow_levels/3"), Variant::Float(1.0));
        assert_eq!(object.get("tonemap_mode"), Variant::Int(0));
        assert_eq!(object.get("ssr_max_steps"), Variant::Int(64));
        assert_eq!(object.get("volumetric_fog_albedo"), Variant::Color(Color::WHITE));
        assert_eq!(object.get("sky"), Variant::Nil);
    }

    #[test]
    fn glow_levels_are_indexed_and_clamped() {
        let _guard = setup();
        let node = Object::new("Environment").unwrap();
        let mut object = node.lock().unwrap();
        object
            .call(
                "set_glow_level",
                &[Variant::Int(4), Variant::Float(1.5)],
            )
            .unwrap();
        assert_eq!(object.get("glow_levels/4"), Variant::Float(1.5));
        assert_eq!(
            object.call("get_glow_level", &[Variant::Int(4)]).unwrap(),
            Variant::Float(1.5)
        );
        object
            .call(
                "set_glow_level",
                &[Variant::Int(2), Variant::Float(-3.0)],
            )
            .unwrap();
        assert_eq!(object.get("glow_levels/2"), Variant::Float(0.0));
        assert_eq!(
            object.call("get_glow_level", &[Variant::Int(9)]).unwrap(),
            Variant::Float(0.0)
        );
        assert_eq!(
            object.call("set_glow_level", &[Variant::Int(0), Variant::Float(1.0)]).unwrap(),
            Variant::Nil
        );
    }

    #[test]
    fn every_manifest_property_is_registered() {
        let _guard = setup();
        let db = class_db();
        let info = db.get_class("Environment").unwrap();
        let names: Vec<&str> = info
            .properties
            .iter()
            .map(|property| property.info.name.as_str())
            .collect();
        assert_eq!(names.len(), ENV_PROPERTIES.len());
        for (name, _) in ENV_PROPERTIES {
            assert!(names.contains(name), "missing property {name}");
        }
    }

    #[test]
    fn world_environment_holds_resources() {
        let _guard = setup();
        let environment = Object::new("Environment").unwrap();
        let env_id = {
            let handle = environment.lock().unwrap();
            handle.get_instance_id().get_id()
        };
        let node = Object::new("WorldEnvironment").unwrap();
        let mut object = node.lock().unwrap();
        object.set("environment", Variant::Object(env_id));
        assert_eq!(object.get("environment"), Variant::Object(env_id));
        assert_eq!(object.get("camera_attributes"), Variant::Nil);
        assert_eq!(object.get("name"), Variant::String(bodot_core::string::GString::from_utf8("")));
    }
}
