//! `VisualInstance3D` and `GeometryInstance3D` (`scene/3d/visual_instance_3d.cpp`,
//! `scene/3d/geometry_instance_3d.cpp`).
//!
//! These classes own the render-side identity of a 3D node: the instance RID,
//! the layer mask the camera culls against, and the geometry overrides a
//! `MeshInstance3D` (or particles/decals) exposes.

use crate::node_3d::init_node3d_class;
use bodot_core::math::Aabb;
use bodot_core::object::{class_db, method, property, register_class, ClassInfo, Object};
use bodot_core::rid::Rid;
use bodot_core::variant::{Dictionary, Variant, VariantType};

pub const MAX_LAYERS: i64 = 20;

#[derive(Clone, Debug)]
pub struct VisualInstance3DState {
    pub layers: u32,
    pub sorting_offset: f32,
    pub sorting_use_aabb_center: bool,
    pub instance: Rid,
    pub base: Rid,
}

impl Default for VisualInstance3DState {
    fn default() -> Self {
        Self {
            layers: 1,
            sorting_offset: 0.0,
            sorting_use_aabb_center: true,
            instance: Rid::none(),
            base: Rid::none(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GeometryInstance3DState {
    pub instance_shader_parameters: Dictionary,
    pub cast_shadow: i64,
    pub custom_aabb: Option<Aabb>,
    pub extra_cull_margin: f32,
    pub gi_lightmap_scale: i64,
    pub gi_lightmap_texel_scale: f32,
    pub gi_mode: i64,
    pub ignore_occlusion_culling: bool,
    pub lod_bias: f32,
    pub material_overlay: Option<u64>,
    pub material_override: Option<u64>,
    pub transparency: f32,
    pub visibility_range_begin: f32,
    pub visibility_range_begin_margin: f32,
    pub visibility_range_end: f32,
    pub visibility_range_end_margin: f32,
    pub visibility_range_fade_mode: i64,
}

impl GeometryInstance3DState {
    fn with_defaults() -> Self {
        Self {
            cast_shadow: 1,
            gi_lightmap_texel_scale: 1.0,
            lod_bias: 1.0,
            ..Self::default()
        }
    }
}

pub mod shadow_casting_setting {
    pub const OFF: i64 = 0;
    pub const ON: i64 = 1;
    pub const DOUBLE_SIDED: i64 = 2;
    pub const SHADOWS_ONLY: i64 = 3;
}

pub mod gi_mode {
    pub const DISABLED: i64 = 0;
    pub const STATIC: i64 = 1;
    pub const DYNAMIC: i64 = 2;
}

fn visual(object: &Object) -> Option<&VisualInstance3DState> {
    object.state::<VisualInstance3DState>()
}

fn visual_mut(object: &mut Object) -> Option<&mut VisualInstance3DState> {
    object.state_mut::<VisualInstance3DState>()
}

fn geometry(object: &Object) -> Option<&GeometryInstance3DState> {
    object.state::<GeometryInstance3DState>()
}

fn geometry_mut(object: &mut Object) -> Option<&mut GeometryInstance3DState> {
    object.state_mut::<GeometryInstance3DState>()
}

fn empty_aabb() -> Variant {
    Variant::Aabb(Aabb::new(bodot_core::math::Vector3::ZERO, bodot_core::math::Vector3::ZERO))
}

/// `VisualInstance3D._get_aabb`, overridden by `MeshInstance3D` and friends.
fn m_get_aabb_virtual(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(empty_aabb())
}

fn m_get_aabb(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let aabb = object.call("_get_aabb", &[])?;
    if let Variant::Aabb(aabb) = aabb {
        return Ok(Variant::Aabb(aabb));
    }
    Ok(empty_aabb())
}

fn m_get_instance(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    if visual(object).map(|state| state.instance.is_valid()).unwrap_or(false) {
        return Ok(Variant::Rid(visual(object).unwrap().instance));
    }
    let instance = bodot_servers::rendering::instance_create();
    if let Some(state) = visual_mut(object) {
        state.instance = instance;
    }
    Ok(Variant::Rid(instance))
}

fn m_set_base(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let base = match args.first() {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    };
    if let Some(state) = visual_mut(object) {
        state.base = base;
    }
    Ok(Variant::Nil)
}

fn m_get_base(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(
        visual(object).map(|state| state.base).unwrap_or_else(Rid::none),
    ))
}

fn layer_bit(args: &[Variant]) -> Option<u32> {
    let layer = args.first().map(|value| value.as_int()).unwrap_or(0);
    if !(1..=MAX_LAYERS).contains(&layer) {
        return None;
    }
    Some(1u32 << (layer - 1))
}

fn m_set_layer_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(bit) = layer_bit(args) else {
        return Ok(Variant::Nil);
    };
    let value = args.get(1).map(|value| value.as_bool()).unwrap_or(false);
    if let Some(state) = visual_mut(object) {
        if value {
            state.layers |= bit;
        } else {
            state.layers &= !bit;
        }
    }
    Ok(Variant::Nil)
}

fn m_get_layer_mask_value(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(bit) = layer_bit(args) else {
        return Ok(Variant::Bool(false));
    };
    Ok(Variant::Bool(
        visual(object).map(|state| state.layers & bit != 0).unwrap_or(false),
    ))
}

fn g_layers(object: &Object) -> Variant {
    Variant::Int(visual(object).map(|state| state.layers as i64).unwrap_or(1))
}

fn s_layers(object: &mut Object, value: Variant) {
    let layers = value.as_int().clamp(1, 0x000F_FFFF) as u32;
    if let Some(state) = visual_mut(object) {
        state.layers = layers;
    }
}

fn g_sorting_offset(object: &Object) -> Variant {
    Variant::Float(
        visual(object)
            .map(|state| state.sorting_offset as f64)
            .unwrap_or(0.0),
    )
}

fn s_sorting_offset(object: &mut Object, value: Variant) {
    let offset = value.as_float() as f32;
    if let Some(state) = visual_mut(object) {
        state.sorting_offset = offset;
    }
}

fn g_sorting_use_aabb_center(object: &Object) -> Variant {
    Variant::Bool(
        visual(object)
            .map(|state| state.sorting_use_aabb_center)
            .unwrap_or(true),
    )
}

fn s_sorting_use_aabb_center(object: &mut Object, value: Variant) {
    let use_center = value.as_bool();
    if let Some(state) = visual_mut(object) {
        state.sorting_use_aabb_center = use_center;
    }
}

// ------------------------------------------------------- GeometryInstance3D

fn m_set_instance_shader_parameter(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let name = match args.first() {
        Some(Variant::String(name)) => name.clone(),
        _ => return Ok(Variant::Nil),
    };
    let value = args.get(1).cloned().unwrap_or(Variant::Nil);
    if let Some(state) = geometry_mut(object) {
        state
            .instance_shader_parameters
            .insert(Variant::String(name), value);
    }
    Ok(Variant::Nil)
}

fn m_get_instance_shader_parameter(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::String(name)) = args.first() else {
        return Ok(Variant::Nil);
    };
    Ok(geometry(object)
        .and_then(|state| state.instance_shader_parameters.get(&Variant::String(name.clone())))
        .unwrap_or(Variant::Nil))
}

macro_rules! geometry_property {
    ($name:literal, $field:ident, Float, $default:expr) => {
        property(
            $name,
            VariantType::Float,
            |object| {
                Variant::Float(
                    geometry(object)
                        .map(|state| state.$field as f64)
                        .unwrap_or($default as f64),
                )
            },
            |object, value| {
                let value = value.as_float() as f32;
                if let Some(state) = geometry_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Int, $default:expr) => {
        property(
            $name,
            VariantType::Int,
            |object| Variant::Int(geometry(object).map(|state| state.$field).unwrap_or($default)),
            |object, value| {
                let value = value.as_int();
                if let Some(state) = geometry_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Bool, $default:expr) => {
        property(
            $name,
            VariantType::Bool,
            |object| Variant::Bool(geometry(object).map(|state| state.$field).unwrap_or($default)),
            |object, value| {
                let value = value.as_bool();
                if let Some(state) = geometry_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Object) => {
        property(
            $name,
            VariantType::Object,
            |object| match geometry(object).and_then(|state| state.$field) {
                Some(id) => Variant::Object(id),
                None => Variant::Nil,
            },
            |object, value| {
                let value = match value {
                    Variant::Object(id) => Some(id),
                    _ => None,
                };
                if let Some(state) = geometry_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
    ($name:literal, $field:ident, Aabb) => {
        property(
            $name,
            VariantType::Aabb,
            |object| Variant::Aabb(
                geometry(object)
                    .and_then(|state| state.$field)
                    .unwrap_or(Aabb::new(
                        bodot_core::math::Vector3::ZERO,
                        bodot_core::math::Vector3::ZERO,
                    )),
            ),
            |object, value| {
                let value = match value {
                    Variant::Aabb(aabb) if aabb.size != bodot_core::math::Vector3::ZERO => Some(aabb),
                    _ => None,
                };
                if let Some(state) = geometry_mut(object) {
                    state.$field = value;
                }
            },
        )
    };
}

/// Registers `VisualInstance3D` and `GeometryInstance3D`.
pub fn init_visual_instance_3d_classes() {
    init_node3d_class();
    if class_db().class_exists("VisualInstance3D") {
        return;
    }
    register_class(
        ClassInfo::new("VisualInstance3D", Some("Node3D"))
            .constructor(|| Box::new(VisualInstance3DState::default()))
            .method(method("_get_aabb", &[], VariantType::Aabb, m_get_aabb_virtual))
            .method(method("get_aabb", &[], VariantType::Aabb, m_get_aabb))
            .method(method("get_instance", &[], VariantType::Rid, m_get_instance))
            .method(method("set_base", &[("base", VariantType::Rid)], VariantType::Nil, m_set_base))
            .method(method("get_base", &[], VariantType::Rid, m_get_base))
            .method(method(
                "set_layer_mask_value",
                &[("layer_number", VariantType::Int), ("value", VariantType::Bool)],
                VariantType::Nil,
                m_set_layer_mask_value,
            ))
            .method(method(
                "get_layer_mask_value",
                &[("layer_number", VariantType::Int)],
                VariantType::Bool,
                m_get_layer_mask_value,
            ))
            .property(property("layers", VariantType::Int, g_layers, s_layers))
            .property(property(
                "sorting_offset",
                VariantType::Float,
                g_sorting_offset,
                s_sorting_offset,
            ))
            .property(property(
                "sorting_use_aabb_center",
                VariantType::Bool,
                g_sorting_use_aabb_center,
                s_sorting_use_aabb_center,
            )),
    )
    .expect("VisualInstance3D");

    register_class(
        ClassInfo::new("GeometryInstance3D", Some("VisualInstance3D"))
            .constructor(|| Box::new(GeometryInstance3DState::with_defaults()))
            .method(method(
                "set_instance_shader_parameter",
                &[("name", VariantType::String), ("value", VariantType::Nil)],
                VariantType::Nil,
                m_set_instance_shader_parameter,
            ))
            .method(method(
                "get_instance_shader_parameter",
                &[("name", VariantType::String)],
                VariantType::Nil,
                m_get_instance_shader_parameter,
            ))
            .property(geometry_property!(
                "cast_shadow",
                cast_shadow,
                Int,
                shadow_casting_setting::ON
            ))
            .property(geometry_property!("custom_aabb", custom_aabb, Aabb))
            .property(geometry_property!("extra_cull_margin", extra_cull_margin, Float, 0.0))
            .property(geometry_property!("gi_lightmap_scale", gi_lightmap_scale, Int, 0))
            .property(geometry_property!(
                "gi_lightmap_texel_scale",
                gi_lightmap_texel_scale,
                Float,
                1.0
            ))
            .property(geometry_property!("gi_mode", gi_mode, Int, gi_mode::DISABLED))
            .property(geometry_property!(
                "ignore_occlusion_culling",
                ignore_occlusion_culling,
                Bool,
                false
            ))
            .property(geometry_property!("lod_bias", lod_bias, Float, 1.0))
            .property(geometry_property!("material_overlay", material_overlay, Object))
            .property(geometry_property!("material_override", material_override, Object))
            .property(geometry_property!("transparency", transparency, Float, 0.0))
            .property(geometry_property!(
                "visibility_range_begin",
                visibility_range_begin,
                Float,
                0.0
            ))
            .property(geometry_property!(
                "visibility_range_begin_margin",
                visibility_range_begin_margin,
                Float,
                0.0
            ))
            .property(geometry_property!(
                "visibility_range_end",
                visibility_range_end,
                Float,
                0.0
            ))
            .property(geometry_property!(
                "visibility_range_end_margin",
                visibility_range_end_margin,
                Float,
                0.0
            ))
            .property(geometry_property!(
                "visibility_range_fade_mode",
                visibility_range_fade_mode,
                Int,
                0
            )),
    )
    .expect("GeometryInstance3D");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::mesh_3d::init_mesh_3d_classes();
        guard
    }

    #[test]
    fn layers_are_bit_addressed_and_bounded() {
        let _guard = setup();
        let node = Object::new("MeshInstance3D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.get("layers"), Variant::Int(1));
        object
            .call("set_layer_mask_value", &[Variant::Int(3), Variant::Bool(true)])
            .unwrap();
        assert_eq!(object.get("layers"), Variant::Int(0b101));
        assert_eq!(
            object.call("get_layer_mask_value", &[Variant::Int(3)]).unwrap(),
            Variant::Bool(true)
        );
        object
            .call("set_layer_mask_value", &[Variant::Int(3), Variant::Bool(false)])
            .unwrap();
        assert_eq!(object.get("layers"), Variant::Int(1));
        object
            .call("set_layer_mask_value", &[Variant::Int(21), Variant::Bool(true)])
            .unwrap();
        assert_eq!(object.get("layers"), Variant::Int(1), "layer 21 does not exist");
    }

    #[test]
    fn geometry_instance_overrides_round_trip() {
        let _guard = setup();
        let node = Object::new("GeometryInstance3D").unwrap();
        let mut object = node.lock().unwrap();
        object.set("transparency", Variant::Float(0.5));
        object.set("cast_shadow", Variant::Int(shadow_casting_setting::SHADOWS_ONLY));
        object.set("visibility_range_end", Variant::Float(50.0));
        assert_eq!(object.get("transparency"), Variant::Float(0.5));
        assert_eq!(object.get("cast_shadow"), Variant::Int(3));
        assert_eq!(object.get("gi_mode"), Variant::Int(0));
        let visual = Object::new("VisualInstance3D").unwrap();
        let mut visual = visual.lock().unwrap();
        visual.set("sorting_offset", Variant::Float(-1.5));
        assert_eq!(visual.get("sorting_offset"), Variant::Float(-1.5));
        assert_eq!(visual.get("sorting_use_aabb_center"), Variant::Bool(true));
        assert_eq!(
            visual.call("get_aabb", &[]).unwrap(),
            Variant::Aabb(Aabb::new(bodot_core::math::Vector3::ZERO, bodot_core::math::Vector3::ZERO))
        );
    }

    #[test]
    fn instance_rid_is_allocated_once() {
        let _guard = setup();
        let node = Object::new("MeshInstance3D").unwrap();
        let mut object = node.lock().unwrap();
        let Variant::Rid(first) = object.call("get_instance", &[]).unwrap() else {
            panic!("expected a rid");
        };
        let Variant::Rid(second) = object.call("get_instance", &[]).unwrap() else {
            panic!("expected a rid");
        };
        assert!(first.is_valid());
        assert_eq!(first, second);
        assert_eq!(object.get("cast_shadow"), Variant::Int(1));
        object
            .call(
                "set_instance_shader_parameter",
                &[
                    Variant::String(bodot_core::string::GString::from_utf8("tint")),
                    Variant::Color(bodot_core::math::Color::default()),
                ],
            )
            .unwrap();
        let value = object
            .call(
                "get_instance_shader_parameter",
                &[Variant::String(bodot_core::string::GString::from_utf8("tint"))],
            )
            .unwrap();
        assert!(matches!(value, Variant::Color(_)));
    }
}
