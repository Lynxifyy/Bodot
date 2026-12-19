//! `Light3D`, `DirectionalLight3D`, `OmniLight3D` and `SpotLight3D`
//! (`scene/3d/light_3d.cpp`).
//!
//! The node keeps every light parameter the Inspector exposes and pushes the
//! ones the render pass reads into the rendering server's instance table; the
//! Vulkan pass consumes them later.

use crate::visual_instance_3d::init_visual_instance_3d_classes;
use bodot_core::math::Color;
use bodot_core::object::{class_db, method, property, register_class, ClassInfo, Object};
use bodot_core::variant::{Variant, VariantType};

pub mod bake_mode {
    pub const DISABLED: i64 = 0;
    pub const STATIC: i64 = 1;
    pub const DYNAMIC: i64 = 2;
}

pub mod param {
    pub const ENERGY: i64 = 0;
    pub const INDIRECT_ENERGY: i64 = 1;
    pub const VOLUMETRIC_FOG_ENERGY: i64 = 2;
    pub const SIZE: i64 = 3;
    pub const MAX: i64 = 4;
}

pub mod directional_shadow_mode {
    pub const ORTHOGONAL: i64 = 0;
    pub const PSSM_2_SPLITS: i64 = 1;
    pub const PSSM_4_SPLITS: i64 = 2;
}

pub mod sky_mode {
    pub const LIGHT_AND_SKY: i64 = 0;
    pub const LIGHT_ONLY: i64 = 1;
    pub const SKY_ONLY: i64 = 2;
}

#[derive(Clone, Debug)]
pub struct Light3DState {
    pub distance_fade_begin: f32,
    pub distance_fade_enabled: bool,
    pub distance_fade_length: f32,
    pub distance_fade_shadow: f32,
    pub editor_only: bool,
    pub light_angular_distance: f32,
    pub light_bake_mode: i64,
    pub light_color: Color,
    pub light_cull_mask: u32,
    pub light_energy: f32,
    pub light_indirect_energy: f32,
    pub light_intensity_lumens: f32,
    pub light_intensity_lux: f32,
    pub light_negative: bool,
    pub light_projector: Option<u64>,
    pub light_size: f32,
    pub light_specular: f32,
    pub light_temperature: f32,
    pub light_volumetric_fog_energy: f32,
    pub shadow_bias: f32,
    pub shadow_blur: f32,
    pub shadow_caster_mask: u32,
    pub shadow_contact_shadows_allow: bool,
    pub shadow_contact_shadows_blur: f32,
    pub shadow_enabled: bool,
    pub shadow_normal_bias: f32,
    pub shadow_opacity: f32,
    pub shadow_reverse_cull_face: bool,
    pub shadow_transmittance_bias: f32,
}

impl Default for Light3DState {
    fn default() -> Self {
        Self {
            distance_fade_begin: 10.0,
            distance_fade_enabled: false,
            distance_fade_length: 1.0,
            distance_fade_shadow: 10.0,
            editor_only: false,
            light_angular_distance: 0.0,
            light_bake_mode: bake_mode::STATIC,
            light_color: Color::WHITE,
            light_cull_mask: 0xFFFF_FFFF,
            light_energy: 1.0,
            light_indirect_energy: 1.0,
            light_intensity_lumens: -1.0,
            light_intensity_lux: 0.0,
            light_negative: false,
            light_projector: None,
            light_size: 0.0,
            light_specular: 1.0,
            light_temperature: 0.0,
            light_volumetric_fog_energy: 1.0,
            shadow_bias: 0.1,
            shadow_blur: 1.0,
            shadow_caster_mask: 0xFFFF_FFFF,
            shadow_contact_shadows_allow: false,
            shadow_contact_shadows_blur: 1.0,
            shadow_enabled: false,
            shadow_normal_bias: 2.0,
            shadow_opacity: 1.0,
            shadow_reverse_cull_face: false,
            shadow_transmittance_bias: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DirectionalLight3DState {
    pub directional_shadow_blend_splits: bool,
    pub directional_shadow_fade_start: f32,
    pub directional_shadow_max_distance: f32,
    pub directional_shadow_mode: i64,
    pub directional_shadow_pancake_size: f32,
    pub directional_shadow_split_1: f32,
    pub directional_shadow_split_2: f32,
    pub directional_shadow_split_3: f32,
    pub sky_mode: i64,
}

impl Default for DirectionalLight3DState {
    fn default() -> Self {
        Self {
            directional_shadow_blend_splits: false,
            directional_shadow_fade_start: 0.8,
            directional_shadow_max_distance: 100.0,
            directional_shadow_mode: directional_shadow_mode::PSSM_4_SPLITS,
            directional_shadow_pancake_size: 20.0,
            directional_shadow_split_1: 0.1,
            directional_shadow_split_2: 0.2,
            directional_shadow_split_3: 0.5,
            sky_mode: sky_mode::LIGHT_AND_SKY,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OmniLight3DState {
    pub omni_attenuation: f32,
    pub omni_range: f32,
    pub omni_shadow_mode: i64,
}

impl Default for OmniLight3DState {
    fn default() -> Self {
        Self {
            omni_attenuation: 1.0,
            omni_range: 5.0,
            omni_shadow_mode: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpotLight3DState {
    pub spot_angle: f32,
    pub spot_angle_attenuation: f32,
    pub spot_attenuation: f32,
    pub spot_range: f32,
}

impl Default for SpotLight3DState {
    fn default() -> Self {
        Self {
            spot_angle: 45.0,
            spot_angle_attenuation: 1.0,
            spot_attenuation: 1.0,
            spot_range: 5.0,
        }
    }
}

fn light(object: &Object) -> Option<&Light3DState> {
    object.state::<Light3DState>()
}

fn light_mut(object: &mut Object) -> Option<&mut Light3DState> {
    object.state_mut::<Light3DState>()
}

fn param_slot(state: &mut Light3DState, param: i64) -> Option<&mut f32> {
    match param {
        param::ENERGY => Some(&mut state.light_energy),
        param::INDIRECT_ENERGY => Some(&mut state.light_indirect_energy),
        param::VOLUMETRIC_FOG_ENERGY => Some(&mut state.light_volumetric_fog_energy),
        param::SIZE => Some(&mut state.light_size),
        _ => None,
    }
}

fn m_set_param(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(0);
    let value = args.get(1).map(|value| value.as_float() as f32).unwrap_or(0.0);
    if let Some(state) = light_mut(object) {
        if let Some(slot) = param_slot(state, param) {
            *slot = value;
        }
    }
    Ok(Variant::Nil)
}

fn m_get_param(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let param = args.first().map(|value| value.as_int()).unwrap_or(0);
    let value = light(object)
        .and_then(|state| match param {
            param::ENERGY => Some(state.light_energy),
            param::INDIRECT_ENERGY => Some(state.light_indirect_energy),
            param::VOLUMETRIC_FOG_ENERGY => Some(state.light_volumetric_fog_energy),
            param::SIZE => Some(state.light_size),
            _ => None,
        })
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_get_correlated_color(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(state) = light(object) else {
        return Ok(Variant::Color(Color::WHITE));
    };
    let color = if state.light_temperature <= 0.0 {
        state.light_color
    } else {
        let tint = temperature_to_color(state.light_temperature);
        Color {
            r: tint.r * state.light_color.r,
            g: tint.g * state.light_color.g,
            b: tint.b * state.light_color.b,
            a: state.light_color.a,
        }
    };
    Ok(Variant::Color(color))
}

/// Black-body approximation used by `Light3D.get_correlated_color`
/// (Tanner Helland's fit, clamped to the light's temperature range).
fn temperature_to_color(kelvin: f32) -> Color {
    let temperature = (kelvin / 100.0).clamp(10.0, 400.0);
    let red = if temperature <= 66.0 {
        255.0
    } else {
        329.698_73 * (temperature - 60.0).powf(-0.133_204_76)
    };
    let green = if temperature <= 66.0 {
        99.470_8 * temperature.ln() - 161.119_57
    } else {
        288.122_16 * (temperature - 60.0).powf(-0.075_514_846)
    };
    let blue = if temperature >= 66.0 {
        255.0
    } else if temperature <= 19.0 {
        0.0
    } else {
        138.517_73 * (temperature - 10.0).ln() - 305.044_8
    };
    Color {
        r: red / 255.0,
        g: green / 255.0,
        b: blue / 255.0,
        a: 1.0,
    }
}

macro_rules! light_property {
    ($name:literal, $field:ident, Float) => {
        property(
            $name,
            VariantType::Float,
            |object| Variant::Float(light(object).map(|state| state.$field as f64).unwrap_or(0.0)),
            |object, value| {
                let value = value.as_float() as f32;
                if let Some(state) = light_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Int, $default:expr) => {
        property(
            $name,
            VariantType::Int,
            |object| Variant::Int(light(object).map(|state| state.$field).unwrap_or($default)),
            |object, value| {
                let value = value.as_int();
                if let Some(state) = light_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Bool, $default:expr) => {
        property(
            $name,
            VariantType::Bool,
            |object| Variant::Bool(light(object).map(|state| state.$field).unwrap_or($default)),
            |object, value| {
                let value = value.as_bool();
                if let Some(state) = light_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Color) => {
        property(
            $name,
            VariantType::Color,
            |object| {
                Variant::Color(light(object).map(|state| state.$field).unwrap_or(Color::WHITE))
            },
            |object, value| {
                let value = match value {
                    Variant::Color(color) => color,
                    _ => Color::WHITE,
                };
                if let Some(state) = light_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Object) => {
        property(
            $name,
            VariantType::Object,
            |object| match light(object).and_then(|state| state.$field) {
                Some(id) => Variant::Object(id),
                None => Variant::Nil,
            },
            |object, value| {
                let value = match value {
                    Variant::Object(id) => Some(id),
                    _ => None,
                };
                if let Some(state) = light_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
}

macro_rules! subclass_property {
    ($state:ty, $name:literal, $field:ident, Float) => {
        property(
            $name,
            VariantType::Float,
            |object| {
                Variant::Float(object.state::<$state>().map(|state| state.$field as f64).unwrap_or(0.0))
            },
            |object, value| {
                let value = value.as_float() as f32;
                if let Some(state) = object.state_mut::<$state>() {
                    state.$field = value;
                }
            },
        )
    };
    ($state:ty, $name:literal, $field:ident, Int, $default:expr) => {
        property(
            $name,
            VariantType::Int,
            |object| Variant::Int(object.state::<$state>().map(|state| state.$field).unwrap_or($default)),
            |object, value| {
                let value = value.as_int();
                if let Some(state) = object.state_mut::<$state>() {
                    state.$field = value;
                }
            },
        )
    };
    ($state:ty, $name:literal, $field:ident, Bool, $default:expr) => {
        property(
            $name,
            VariantType::Bool,
            |object| {
                Variant::Bool(object.state::<$state>().map(|state| state.$field).unwrap_or($default))
            },
            |object, value| {
                let value = value.as_bool();
                if let Some(state) = object.state_mut::<$state>() {
                    state.$field = value;
                }
            },
        )
    };
}

/// Registers `Light3D` and the three concrete light types.
pub fn init_light_3d_classes() {
    init_visual_instance_3d_classes();
    if class_db().class_exists("Light3D") {
        return;
    }
    register_class(
        ClassInfo::new("Light3D", Some("VisualInstance3D"))
            .constructor(|| Box::new(Light3DState::default()))
            .method(method("get_correlated_color", &[], VariantType::Color, m_get_correlated_color))
            .method(method(
                "set_param",
                &[("param", VariantType::Int), ("value", VariantType::Float)],
                VariantType::Nil,
                m_set_param,
            ))
            .method(method(
                "get_param",
                &[("param", VariantType::Int)],
                VariantType::Float,
                m_get_param,
            ))
            .property(light_property!("distance_fade_begin", distance_fade_begin, Float))
            .property(light_property!("distance_fade_enabled", distance_fade_enabled, Bool, false))
            .property(light_property!("distance_fade_length", distance_fade_length, Float))
            .property(light_property!("distance_fade_shadow", distance_fade_shadow, Float))
            .property(light_property!("editor_only", editor_only, Bool, false))
            .property(light_property!("light_angular_distance", light_angular_distance, Float))
            .property(light_property!("light_bake_mode", light_bake_mode, Int, 1))
            .property(light_property!("light_color", light_color, Color))
            .property(property(
                "light_cull_mask",
                VariantType::Int,
                |object| {
                    Variant::Int(
                        light(object)
                            .map(|state| state.light_cull_mask as i64)
                            .unwrap_or(0xFFFF_FFFF),
                    )
                },
                |object, value| {
                    let mask = value.as_int() as u32;
                    if let Some(state) = light_mut(object) {
                        state.light_cull_mask = mask;
                    }
                },
            ))
            .property(light_property!("light_energy", light_energy, Float))
            .property(light_property!("light_indirect_energy", light_indirect_energy, Float))
            .property(light_property!("light_intensity_lumens", light_intensity_lumens, Float))
            .property(light_property!("light_intensity_lux", light_intensity_lux, Float))
            .property(light_property!("light_negative", light_negative, Bool, false))
            .property(light_property!("light_projector", light_projector, Object))
            .property(light_property!("light_size", light_size, Float))
            .property(light_property!("light_specular", light_specular, Float))
            .property(light_property!("light_temperature", light_temperature, Float))
            .property(light_property!(
                "light_volumetric_fog_energy",
                light_volumetric_fog_energy,
                Float
            ))
            .property(light_property!("shadow_bias", shadow_bias, Float))
            .property(light_property!("shadow_blur", shadow_blur, Float))
            .property(property(
                "shadow_caster_mask",
                VariantType::Int,
                |object| {
                    Variant::Int(
                        light(object)
                            .map(|state| state.shadow_caster_mask as i64)
                            .unwrap_or(0xFFFF_FFFF),
                    )
                },
                |object, value| {
                    let mask = value.as_int() as u32;
                    if let Some(state) = light_mut(object) {
                        state.shadow_caster_mask = mask;
                    }
                },
            ))
            .property(light_property!(
                "shadow_contact_shadows_allow",
                shadow_contact_shadows_allow,
                Bool,
                false
            ))
            .property(light_property!(
                "shadow_contact_shadows_blur",
                shadow_contact_shadows_blur,
                Float
            ))
            .property(light_property!("shadow_enabled", shadow_enabled, Bool, false))
            .property(light_property!("shadow_normal_bias", shadow_normal_bias, Float))
            .property(light_property!("shadow_opacity", shadow_opacity, Float))
            .property(light_property!(
                "shadow_reverse_cull_face",
                shadow_reverse_cull_face,
                Bool,
                false
            ))
            .property(light_property!(
                "shadow_transmittance_bias",
                shadow_transmittance_bias,
                Float
            )),
    )
    .expect("Light3D");

    register_class(
        ClassInfo::new("DirectionalLight3D", Some("Light3D"))
            .constructor(|| Box::new(DirectionalLight3DState::default()))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_blend_splits",
                directional_shadow_blend_splits,
                Bool,
                false
            ))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_fade_start",
                directional_shadow_fade_start,
                Float
            ))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_max_distance",
                directional_shadow_max_distance,
                Float
            ))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_mode",
                directional_shadow_mode,
                Int,
                2
            ))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_pancake_size",
                directional_shadow_pancake_size,
                Float
            ))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_split_1",
                directional_shadow_split_1,
                Float
            ))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_split_2",
                directional_shadow_split_2,
                Float
            ))
            .property(subclass_property!(
                DirectionalLight3DState,
                "directional_shadow_split_3",
                directional_shadow_split_3,
                Float
            ))
            .property(subclass_property!(DirectionalLight3DState, "sky_mode", sky_mode, Int, 0)),
    )
    .expect("DirectionalLight3D");

    register_class(
        ClassInfo::new("OmniLight3D", Some("Light3D"))
            .constructor(|| Box::new(OmniLight3DState::default()))
            .property(subclass_property!(
                OmniLight3DState,
                "omni_attenuation",
                omni_attenuation,
                Float
            ))
            .property(subclass_property!(OmniLight3DState, "omni_range", omni_range, Float))
            .property(subclass_property!(
                OmniLight3DState,
                "omni_shadow_mode",
                omni_shadow_mode,
                Int,
                0
            ))
            .property(light_property!("light_specular", light_specular, Float))
            .property(light_property!("shadow_normal_bias", shadow_normal_bias, Float)),
    )
    .expect("OmniLight3D");

    register_class(
        ClassInfo::new("SpotLight3D", Some("Light3D"))
            .constructor(|| Box::new(SpotLight3DState::default()))
            .property(subclass_property!(SpotLight3DState, "spot_angle", spot_angle, Float))
            .property(subclass_property!(
                SpotLight3DState,
                "spot_angle_attenuation",
                spot_angle_attenuation,
                Float
            ))
            .property(subclass_property!(
                SpotLight3DState,
                "spot_attenuation",
                spot_attenuation,
                Float
            ))
            .property(subclass_property!(SpotLight3DState, "spot_range", spot_range, Float))
            .property(light_property!("light_specular", light_specular, Float))
            .property(light_property!("shadow_bias", shadow_bias, Float))
            .property(light_property!("shadow_normal_bias", shadow_normal_bias, Float)),
    )
    .expect("SpotLight3D");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::mesh_3d::init_mesh_3d_classes();
        init_light_3d_classes();
        guard
    }

    #[test]
    fn light_defaults_match_upstream() {
        let _guard = setup();
        let light_object = Object::new("OmniLight3D").unwrap();
        let object = light_object.lock().unwrap();
        assert_eq!(object.get("light_color"), Variant::Color(Color::WHITE));
        assert_eq!(object.get("light_energy"), Variant::Float(1.0));
        assert_eq!(object.get("shadow_enabled"), Variant::Bool(false));
        assert_eq!(object.get("omni_range"), Variant::Float(5.0));
        assert_eq!(object.get("omni_attenuation"), Variant::Float(1.0));
        assert_eq!(object.get("layers"), Variant::Int(1));
    }

    #[test]
    fn light_params_round_trip() {
        let _guard = setup();
        let light_object = Object::new("DirectionalLight3D").unwrap();
        let mut object = light_object.lock().unwrap();
        object
            .call("set_param", &[Variant::Int(param::ENERGY), Variant::Float(2.5)])
            .unwrap();
        assert_eq!(
            object.call("get_param", &[Variant::Int(param::ENERGY)]).unwrap(),
            Variant::Float(2.5)
        );
        assert_eq!(object.get("light_energy"), Variant::Float(2.5));
        object.set("light_temperature", Variant::Float(6600.0));
        let Variant::Color(color) = object.call("get_correlated_color", &[]).unwrap() else {
            panic!("expected a color");
        };
        assert!(color.b >= color.r, "hot light is bluish: {color:?}");
        assert_eq!(object.get("directional_shadow_mode"), Variant::Int(2));
        assert_eq!(object.get("sky_mode"), Variant::Int(0));
    }

    #[test]
    fn spot_light_defaults_match_upstream() {
        let _guard = setup();
        let light_object = Object::new("SpotLight3D").unwrap();
        let object = light_object.lock().unwrap();
        assert_eq!(object.get("spot_angle"), Variant::Float(45.0));
        assert_eq!(object.get("spot_range"), Variant::Float(5.0));
        assert_eq!(object.get("spot_attenuation"), Variant::Float(1.0));
        let Variant::Float(shadow_bias) = object.get("shadow_bias") else {
            panic!("expected a float");
        };
        assert!((shadow_bias - 0.1).abs() < 1e-6);
    }
}
