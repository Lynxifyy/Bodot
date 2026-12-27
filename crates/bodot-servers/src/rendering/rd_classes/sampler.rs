//! `RDSamplerState` (`servers/rendering/rendering_device_binds.h`).

use bodot_core::object::{property, register_class, ClassInfo};
use bodot_core::variant::VariantType;

use super::{bool_property, float_property, int_property};

#[derive(Clone, Debug, PartialEq)]
pub struct RdSamplerState {
    pub mag_filter: i64,
    pub min_filter: i64,
    pub mip_filter: i64,
    pub repeat_u: i64,
    pub repeat_v: i64,
    pub repeat_w: i64,
    pub lod_bias: f64,
    pub anisotropy_max: f64,
    pub use_anisotropy: bool,
    pub enable_compare: bool,
    pub compare_op: i64,
    pub min_lod: f64,
    pub max_lod: f64,
    pub border_color: i64,
    pub unnormalized_uvw: bool,
}

impl Default for RdSamplerState {
    fn default() -> Self {
        Self {
            mag_filter: 0,
            min_filter: 0,
            mip_filter: 0,
            repeat_u: 2,
            repeat_v: 2,
            repeat_w: 2,
            lod_bias: 0.0,
            anisotropy_max: 1.0,
            use_anisotropy: false,
            enable_compare: false,
            compare_op: 7,
            min_lod: 0.0,
            max_lod: 1.0e20,
            border_color: 2,
            unnormalized_uvw: false,
        }
    }
}

int_property!(RdSamplerState, mag_filter, get_mag_filter, set_mag_filter);
int_property!(RdSamplerState, min_filter, get_min_filter, set_min_filter);
int_property!(RdSamplerState, mip_filter, get_mip_filter, set_mip_filter);
int_property!(RdSamplerState, repeat_u, get_repeat_u, set_repeat_u);
int_property!(RdSamplerState, repeat_v, get_repeat_v, set_repeat_v);
int_property!(RdSamplerState, repeat_w, get_repeat_w, set_repeat_w);
float_property!(RdSamplerState, lod_bias, get_lod_bias, set_lod_bias);
float_property!(
    RdSamplerState,
    anisotropy_max,
    get_anisotropy_max,
    set_anisotropy_max
);
bool_property!(
    RdSamplerState,
    use_anisotropy,
    get_use_anisotropy,
    set_use_anisotropy
);
bool_property!(
    RdSamplerState,
    enable_compare,
    get_enable_compare,
    set_enable_compare
);
int_property!(RdSamplerState, compare_op, get_compare_op, set_compare_op);
float_property!(RdSamplerState, min_lod, get_min_lod, set_min_lod);
float_property!(RdSamplerState, max_lod, get_max_lod, set_max_lod);
int_property!(
    RdSamplerState,
    border_color,
    get_border_color,
    set_border_color
);
bool_property!(
    RdSamplerState,
    unnormalized_uvw,
    get_unnormalized_uvw,
    set_unnormalized_uvw
);

pub(super) fn register() {
    register_class(
        ClassInfo::new("RDSamplerState", Some("RefCounted"))
            .constructor(|| Box::new(RdSamplerState::default()))
            .property(property(
                "mag_filter",
                VariantType::Int,
                get_mag_filter,
                set_mag_filter,
            ))
            .property(property(
                "min_filter",
                VariantType::Int,
                get_min_filter,
                set_min_filter,
            ))
            .property(property(
                "mip_filter",
                VariantType::Int,
                get_mip_filter,
                set_mip_filter,
            ))
            .property(property(
                "repeat_u",
                VariantType::Int,
                get_repeat_u,
                set_repeat_u,
            ))
            .property(property(
                "repeat_v",
                VariantType::Int,
                get_repeat_v,
                set_repeat_v,
            ))
            .property(property(
                "repeat_w",
                VariantType::Int,
                get_repeat_w,
                set_repeat_w,
            ))
            .property(property(
                "lod_bias",
                VariantType::Float,
                get_lod_bias,
                set_lod_bias,
            ))
            .property(property(
                "anisotropy_max",
                VariantType::Float,
                get_anisotropy_max,
                set_anisotropy_max,
            ))
            .property(property(
                "use_anisotropy",
                VariantType::Bool,
                get_use_anisotropy,
                set_use_anisotropy,
            ))
            .property(property(
                "enable_compare",
                VariantType::Bool,
                get_enable_compare,
                set_enable_compare,
            ))
            .property(property(
                "compare_op",
                VariantType::Int,
                get_compare_op,
                set_compare_op,
            ))
            .property(property(
                "min_lod",
                VariantType::Float,
                get_min_lod,
                set_min_lod,
            ))
            .property(property(
                "max_lod",
                VariantType::Float,
                get_max_lod,
                set_max_lod,
            ))
            .property(property(
                "border_color",
                VariantType::Int,
                get_border_color,
                set_border_color,
            ))
            .property(property(
                "unnormalized_uvw",
                VariantType::Bool,
                get_unnormalized_uvw,
                set_unnormalized_uvw,
            )),
    )
    .expect("RDSamplerState registers");
}
