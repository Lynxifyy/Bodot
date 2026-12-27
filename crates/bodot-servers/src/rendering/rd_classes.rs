//! `RenderingDevice` value types used by shader and pipeline setup.
//!
//! Upstream these are `RDSamplerState`, `RDShaderSPIRV`, `RDTextureFormat`,
//! `RDVertexAttribute` and `RDUniform` in
//! `servers/rendering/rendering_device_binds.h`. They are plain ref-counted
//! data holders: the device reads them when creating native resources, but
//! they do not own those resources themselves. Each class lives in its own
//! module so the backing state stays typed instead of using a string-keyed bag.

use std::sync::OnceLock;

mod sampler;
mod shader_spirv;
mod texture_format;
mod uniform;
mod vertex_attribute;

#[allow(unused_imports)]
pub use sampler::RdSamplerState;
#[allow(unused_imports)]
pub use shader_spirv::RdShaderSpirv;
#[allow(unused_imports)]
pub use texture_format::RdTextureFormat;
#[allow(unused_imports)]
pub use uniform::RdUniform;
#[allow(unused_imports)]
pub use vertex_attribute::RdVertexAttribute;

/// Reads an integer argument, accepting the float form the VM can pass for
/// integer parameters in dynamically typed GDScript.
pub(super) fn arg_int(args: &[bodot_core::variant::Variant], index: usize) -> i64 {
    match args.get(index) {
        Some(bodot_core::variant::Variant::Int(value)) => *value,
        Some(bodot_core::variant::Variant::Float(value)) => *value as i64,
        _ => 0,
    }
}

pub(super) fn arg_bytes(args: &[bodot_core::variant::Variant], index: usize) -> Vec<u8> {
    match args.get(index) {
        Some(bodot_core::variant::Variant::PackedByteArray(bytes)) => bytes.0.clone(),
        _ => Vec::new(),
    }
}

macro_rules! int_property {
    ($ty:ty, $field:ident, $get:ident, $set:ident) => {
        fn $get(object: &bodot_core::object::Object) -> bodot_core::variant::Variant {
            bodot_core::variant::Variant::Int(
                object.state::<$ty>().map(|state| state.$field).unwrap_or(0),
            )
        }

        fn $set(object: &mut bodot_core::object::Object, value: bodot_core::variant::Variant) {
            if let Some(state) = object.state_mut::<$ty>() {
                state.$field = value.as_int();
            }
        }
    };
}

macro_rules! float_property {
    ($ty:ty, $field:ident, $get:ident, $set:ident) => {
        fn $get(object: &bodot_core::object::Object) -> bodot_core::variant::Variant {
            bodot_core::variant::Variant::Float(
                object
                    .state::<$ty>()
                    .map(|state| state.$field)
                    .unwrap_or(0.0),
            )
        }

        fn $set(object: &mut bodot_core::object::Object, value: bodot_core::variant::Variant) {
            if let Some(state) = object.state_mut::<$ty>() {
                state.$field = value.as_float();
            }
        }
    };
}

macro_rules! bool_property {
    ($ty:ty, $field:ident, $get:ident, $set:ident) => {
        fn $get(object: &bodot_core::object::Object) -> bodot_core::variant::Variant {
            bodot_core::variant::Variant::Bool(
                object
                    .state::<$ty>()
                    .map(|state| state.$field)
                    .unwrap_or(false),
            )
        }

        fn $set(object: &mut bodot_core::object::Object, value: bodot_core::variant::Variant) {
            if let Some(state) = object.state_mut::<$ty>() {
                state.$field = value.as_bool();
            }
        }
    };
}

pub(super) use bool_property;
pub(super) use float_property;
pub(super) use int_property;

/// Registers all five value classes. Idempotent.
pub fn init_rd_classes() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        // RDShaderSPIRV inherits Resource.
        bodot_core::io::resource_loader::init_resource_classes();
        sampler::register();
        shader_spirv::register();
        texture_format::register();
        vertex_attribute::register();
        uniform::register();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::object::Object;
    use bodot_core::rid::Rid;
    use bodot_core::variant::{PackedByteArray, Variant};

    fn object(class: &str) -> bodot_core::object::ObjectHandle {
        init_rd_classes();
        Object::new(class).expect(class)
    }

    #[test]
    fn sampler_state_defaults_and_properties_round_trip() {
        let handle = object("RDSamplerState");
        let mut sampler = handle.lock().unwrap();
        assert_eq!(sampler.get("repeat_u"), Variant::Int(2));
        assert_eq!(sampler.get("max_lod"), Variant::Float(1.0e20));
        sampler.set("mag_filter", Variant::Int(1));
        sampler.set("use_anisotropy", Variant::Bool(true));
        assert_eq!(sampler.get("mag_filter"), Variant::Int(1));
        assert_eq!(sampler.get("use_anisotropy"), Variant::Bool(true));
    }

    #[test]
    fn texture_format_shareable_formats_are_a_set() {
        let handle = object("RDTextureFormat");
        let mut format = handle.lock().unwrap();
        format
            .call("add_shareable_format", &[Variant::Int(36)])
            .unwrap();
        format
            .call("add_shareable_format", &[Variant::Int(36)])
            .unwrap();
        format
            .call("add_shareable_format", &[Variant::Int(42)])
            .unwrap();
        assert_eq!(
            format.state::<RdTextureFormat>().unwrap().shareable_formats,
            vec![36, 42]
        );
        format
            .call("remove_shareable_format", &[Variant::Int(36)])
            .unwrap();
        assert_eq!(
            format.state::<RdTextureFormat>().unwrap().shareable_formats,
            vec![42]
        );
    }

    #[test]
    fn shader_spirv_stage_accessors_round_trip() {
        let handle = object("RDShaderSPIRV");
        let mut spirv = handle.lock().unwrap();
        let bytecode = Variant::PackedByteArray(PackedByteArray(vec![1, 2, 3, 4]));
        spirv
            .call("set_stage_bytecode", &[Variant::Int(1), bytecode.clone()])
            .unwrap();
        assert_eq!(
            spirv
                .call("get_stage_bytecode", &[Variant::Int(1)])
                .unwrap(),
            bytecode
        );
        spirv.set("compile_error_vertex", Variant::String("bad".into()));
        assert_eq!(
            spirv.get("compile_error_vertex"),
            Variant::String("bad".into())
        );
    }

    #[test]
    fn uniform_ids_round_trip_in_append_order() {
        let handle = object("RDUniform");
        let mut uniform = handle.lock().unwrap();
        let rid = Rid::from(7);
        uniform.call("add_id", &[Variant::Rid(rid)]).unwrap();
        uniform.call("add_id", &[Variant::Rid(rid)]).unwrap();
        let Variant::Array(ids) = uniform.call("get_ids", &[]).unwrap() else {
            panic!("get_ids returns an Array");
        };
        assert_eq!(ids.get(0), Some(Variant::Rid(rid)));
        uniform.call("clear_ids", &[]).unwrap();
        assert!(matches!(
            uniform.call("get_ids", &[]).unwrap(),
            Variant::Array(array) if array.size() == 0
        ));
        uniform.set("binding", Variant::Int(4));
        assert_eq!(uniform.get("binding"), Variant::Int(4));
    }

    #[test]
    fn vertex_attribute_defaults_match_rendering_device() {
        let handle = object("RDVertexAttribute");
        let attribute = handle.lock().unwrap();
        assert_eq!(attribute.get("binding"), Variant::Int(u32::MAX as i64));
        assert_eq!(attribute.get("format"), Variant::Int(232));
    }

    #[test]
    fn ray_stage_property_names_are_registered() {
        let handle = object("RDShaderSPIRV");
        let spirv = handle.lock().unwrap();
        assert_eq!(
            spirv.get("bytecode_raygen"),
            Variant::PackedByteArray(PackedByteArray::new())
        );
    }
}
