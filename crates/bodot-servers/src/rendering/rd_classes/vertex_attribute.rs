//! `RDVertexAttribute` (`servers/rendering/rendering_device_binds.h`).

use bodot_core::object::{property, register_class, ClassInfo};
use bodot_core::variant::VariantType;

use super::int_property;

#[derive(Clone, Debug, PartialEq)]
pub struct RdVertexAttribute {
    pub location: i64,
    pub offset: i64,
    pub format: i64,
    pub stride: i64,
    pub frequency: i64,
    pub binding: i64,
}

impl Default for RdVertexAttribute {
    fn default() -> Self {
        Self {
            location: 0,
            offset: 0,
            format: 232,
            stride: 0,
            frequency: 0,
            binding: u32::MAX as i64,
        }
    }
}

int_property!(RdVertexAttribute, location, get_location, set_location);
int_property!(RdVertexAttribute, offset, get_offset, set_offset);
int_property!(RdVertexAttribute, format, get_format, set_format);
int_property!(RdVertexAttribute, stride, get_stride, set_stride);
int_property!(RdVertexAttribute, frequency, get_frequency, set_frequency);
int_property!(RdVertexAttribute, binding, get_binding, set_binding);

pub(super) fn register() {
    register_class(
        ClassInfo::new("RDVertexAttribute", Some("RefCounted"))
            .constructor(|| Box::new(RdVertexAttribute::default()))
            .property(property(
                "location",
                VariantType::Int,
                get_location,
                set_location,
            ))
            .property(property("offset", VariantType::Int, get_offset, set_offset))
            .property(property("format", VariantType::Int, get_format, set_format))
            .property(property("stride", VariantType::Int, get_stride, set_stride))
            .property(property(
                "frequency",
                VariantType::Int,
                get_frequency,
                set_frequency,
            ))
            .property(property(
                "binding",
                VariantType::Int,
                get_binding,
                set_binding,
            )),
    )
    .expect("RDVertexAttribute registers");
}
