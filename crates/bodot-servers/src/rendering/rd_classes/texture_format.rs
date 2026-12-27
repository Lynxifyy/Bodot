//! `RDTextureFormat` (`servers/rendering/rendering_device_binds.h`).

use bodot_core::object::{method, property, register_class, ClassInfo, Object};
use bodot_core::variant::{Variant, VariantType};

use super::{arg_int, bool_property, int_property};

#[derive(Clone, Debug, PartialEq)]
pub struct RdTextureFormat {
    pub width: i64,
    pub height: i64,
    pub depth: i64,
    pub format: i64,
    pub mipmaps: i64,
    pub array_layers: i64,
    pub texture_type: i64,
    pub samples: i64,
    pub usage_bits: i64,
    pub is_discardable: bool,
    pub is_resolve_buffer: bool,
    pub shareable_formats: Vec<i64>,
}

impl Default for RdTextureFormat {
    fn default() -> Self {
        Self {
            width: 1,
            height: 1,
            depth: 1,
            format: 8,
            mipmaps: 1,
            array_layers: 1,
            texture_type: 1,
            samples: 0,
            usage_bits: 0,
            is_discardable: false,
            is_resolve_buffer: false,
            shareable_formats: Vec::new(),
        }
    }
}

int_property!(RdTextureFormat, width, get_width, set_width);
int_property!(RdTextureFormat, height, get_height, set_height);
int_property!(RdTextureFormat, depth, get_depth, set_depth);
int_property!(RdTextureFormat, format, get_format, set_format);
int_property!(RdTextureFormat, mipmaps, get_mipmaps, set_mipmaps);
int_property!(
    RdTextureFormat,
    array_layers,
    get_array_layers,
    set_array_layers
);
int_property!(
    RdTextureFormat,
    texture_type,
    get_texture_type,
    set_texture_type
);
int_property!(RdTextureFormat, samples, get_samples, set_samples);
int_property!(RdTextureFormat, usage_bits, get_usage_bits, set_usage_bits);
bool_property!(
    RdTextureFormat,
    is_discardable,
    get_is_discardable,
    set_is_discardable
);
bool_property!(
    RdTextureFormat,
    is_resolve_buffer,
    get_is_resolve_buffer,
    set_is_resolve_buffer
);

fn m_add_shareable_format(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let format = arg_int(args, 0);
    let Some(state) = object.state_mut::<RdTextureFormat>() else {
        return Err("RDTextureFormat state is missing".to_string());
    };
    if !state.shareable_formats.contains(&format) {
        state.shareable_formats.push(format);
    }
    Ok(Variant::Nil)
}

fn m_remove_shareable_format(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let format = arg_int(args, 0);
    let Some(state) = object.state_mut::<RdTextureFormat>() else {
        return Err("RDTextureFormat state is missing".to_string());
    };
    state.shareable_formats.retain(|value| *value != format);
    Ok(Variant::Nil)
}

pub(super) fn register() {
    register_class(
        ClassInfo::new("RDTextureFormat", Some("RefCounted"))
            .constructor(|| Box::new(RdTextureFormat::default()))
            .method(method(
                "add_shareable_format",
                &[("format", VariantType::Int)],
                VariantType::Nil,
                m_add_shareable_format,
            ))
            .method(method(
                "remove_shareable_format",
                &[("format", VariantType::Int)],
                VariantType::Nil,
                m_remove_shareable_format,
            ))
            .property(property("width", VariantType::Int, get_width, set_width))
            .property(property("height", VariantType::Int, get_height, set_height))
            .property(property("depth", VariantType::Int, get_depth, set_depth))
            .property(property("format", VariantType::Int, get_format, set_format))
            .property(property(
                "mipmaps",
                VariantType::Int,
                get_mipmaps,
                set_mipmaps,
            ))
            .property(property(
                "array_layers",
                VariantType::Int,
                get_array_layers,
                set_array_layers,
            ))
            .property(property(
                "texture_type",
                VariantType::Int,
                get_texture_type,
                set_texture_type,
            ))
            .property(property(
                "samples",
                VariantType::Int,
                get_samples,
                set_samples,
            ))
            .property(property(
                "usage_bits",
                VariantType::Int,
                get_usage_bits,
                set_usage_bits,
            ))
            .property(property(
                "is_discardable",
                VariantType::Bool,
                get_is_discardable,
                set_is_discardable,
            ))
            .property(property(
                "is_resolve_buffer",
                VariantType::Bool,
                get_is_resolve_buffer,
                set_is_resolve_buffer,
            )),
    )
    .expect("RDTextureFormat registers");
}
