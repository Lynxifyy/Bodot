//! `RDShaderSPIRV` (`servers/rendering/rendering_device_binds.h`).

use bodot_core::object::{method, property, register_class, ClassInfo, Object};
use bodot_core::variant::{PackedByteArray, Variant, VariantType};

use super::{arg_bytes, arg_int};

const STAGE_COUNT: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct RdShaderSpirv {
    pub bytecode: [Vec<u8>; STAGE_COUNT],
    pub compile_error: [String; STAGE_COUNT],
}

impl Default for RdShaderSpirv {
    fn default() -> Self {
        Self {
            bytecode: std::array::from_fn(|_| Vec::new()),
            compile_error: std::array::from_fn(|_| String::new()),
        }
    }
}

macro_rules! stage_bytecode {
    ($stage:expr, $get:ident, $set:ident) => {
        fn $get(object: &Object) -> Variant {
            let bytes = object
                .state::<RdShaderSpirv>()
                .map(|state| state.bytecode[$stage].clone())
                .unwrap_or_default();
            Variant::PackedByteArray(PackedByteArray(bytes))
        }

        fn $set(object: &mut Object, value: Variant) {
            if let Some(state) = object.state_mut::<RdShaderSpirv>() {
                state.bytecode[$stage] = match value {
                    Variant::PackedByteArray(bytes) => bytes.0,
                    _ => Vec::new(),
                };
            }
        }
    };
}

macro_rules! stage_error {
    ($stage:expr, $get:ident, $set:ident) => {
        fn $get(object: &Object) -> Variant {
            let error = object
                .state::<RdShaderSpirv>()
                .map(|state| state.compile_error[$stage].clone())
                .unwrap_or_default();
            Variant::String(error.into())
        }

        fn $set(object: &mut Object, value: Variant) {
            if let Some(state) = object.state_mut::<RdShaderSpirv>() {
                state.compile_error[$stage] = match value {
                    Variant::String(text) => text.to_string(),
                    _ => String::new(),
                };
            }
        }
    };
}

stage_bytecode!(0, get_bytecode_vertex, set_bytecode_vertex);
stage_bytecode!(1, get_bytecode_fragment, set_bytecode_fragment);
stage_bytecode!(
    2,
    get_bytecode_tesselation_control,
    set_bytecode_tesselation_control
);
stage_bytecode!(
    3,
    get_bytecode_tesselation_evaluation,
    set_bytecode_tesselation_evaluation
);
stage_bytecode!(4, get_bytecode_compute, set_bytecode_compute);
stage_bytecode!(5, get_bytecode_raygen, set_bytecode_raygen);
stage_bytecode!(6, get_bytecode_any_hit, set_bytecode_any_hit);
stage_bytecode!(7, get_bytecode_closest_hit, set_bytecode_closest_hit);
stage_bytecode!(8, get_bytecode_miss, set_bytecode_miss);
stage_bytecode!(9, get_bytecode_intersection, set_bytecode_intersection);

stage_error!(0, get_compile_error_vertex, set_compile_error_vertex);
stage_error!(1, get_compile_error_fragment, set_compile_error_fragment);
stage_error!(
    2,
    get_compile_error_tesselation_control,
    set_compile_error_tesselation_control
);
stage_error!(
    3,
    get_compile_error_tesselation_evaluation,
    set_compile_error_tesselation_evaluation
);
stage_error!(4, get_compile_error_compute, set_compile_error_compute);
stage_error!(5, get_compile_error_raygen, set_compile_error_raygen);
stage_error!(6, get_compile_error_any_hit, set_compile_error_any_hit);
stage_error!(
    7,
    get_compile_error_closest_hit,
    set_compile_error_closest_hit
);
stage_error!(8, get_compile_error_miss, set_compile_error_miss);
stage_error!(
    9,
    get_compile_error_intersection,
    set_compile_error_intersection
);

fn stage_slot(stage: i64) -> Result<usize, String> {
    usize::try_from(stage)
        .ok()
        .filter(|slot| *slot < STAGE_COUNT)
        .ok_or_else(|| format!("shader stage {stage} is outside 0..{STAGE_COUNT}"))
}

fn m_set_stage_bytecode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stage = stage_slot(arg_int(args, 0))?;
    let state = object
        .state_mut::<RdShaderSpirv>()
        .ok_or_else(|| "RDShaderSPIRV state is missing".to_string())?;
    state.bytecode[stage] = arg_bytes(args, 1);
    Ok(Variant::Nil)
}

fn m_get_stage_bytecode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stage = stage_slot(arg_int(args, 0))?;
    let state = object
        .state::<RdShaderSpirv>()
        .ok_or_else(|| "RDShaderSPIRV state is missing".to_string())?;
    Ok(Variant::PackedByteArray(PackedByteArray(
        state.bytecode[stage].clone(),
    )))
}

fn m_set_stage_compile_error(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stage = stage_slot(arg_int(args, 0))?;
    let state = object
        .state_mut::<RdShaderSpirv>()
        .ok_or_else(|| "RDShaderSPIRV state is missing".to_string())?;
    state.compile_error[stage] = match args.get(1) {
        Some(Variant::String(text)) => text.to_string(),
        _ => String::new(),
    };
    Ok(Variant::Nil)
}

fn m_get_stage_compile_error(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stage = stage_slot(arg_int(args, 0))?;
    let state = object
        .state::<RdShaderSpirv>()
        .ok_or_else(|| "RDShaderSPIRV state is missing".to_string())?;
    Ok(Variant::String(state.compile_error[stage].clone().into()))
}

pub(super) fn register() {
    register_class(
        ClassInfo::new("RDShaderSPIRV", Some("Resource"))
            .constructor(|| Box::new(RdShaderSpirv::default()))
            .method(method(
                "set_stage_bytecode",
                &[
                    ("stage", VariantType::Int),
                    ("bytecode", VariantType::PackedByteArray),
                ],
                VariantType::Nil,
                m_set_stage_bytecode,
            ))
            .method(method(
                "get_stage_bytecode",
                &[("stage", VariantType::Int)],
                VariantType::PackedByteArray,
                m_get_stage_bytecode,
            ))
            .method(method(
                "set_stage_compile_error",
                &[
                    ("stage", VariantType::Int),
                    ("compile_error", VariantType::String),
                ],
                VariantType::Nil,
                m_set_stage_compile_error,
            ))
            .method(method(
                "get_stage_compile_error",
                &[("stage", VariantType::Int)],
                VariantType::String,
                m_get_stage_compile_error,
            ))
            .property(property(
                "bytecode_vertex",
                VariantType::PackedByteArray,
                get_bytecode_vertex,
                set_bytecode_vertex,
            ))
            .property(property(
                "bytecode_fragment",
                VariantType::PackedByteArray,
                get_bytecode_fragment,
                set_bytecode_fragment,
            ))
            .property(property(
                "bytecode_tesselation_control",
                VariantType::PackedByteArray,
                get_bytecode_tesselation_control,
                set_bytecode_tesselation_control,
            ))
            .property(property(
                "bytecode_tesselation_evaluation",
                VariantType::PackedByteArray,
                get_bytecode_tesselation_evaluation,
                set_bytecode_tesselation_evaluation,
            ))
            .property(property(
                "bytecode_compute",
                VariantType::PackedByteArray,
                get_bytecode_compute,
                set_bytecode_compute,
            ))
            .property(property(
                "bytecode_raygen",
                VariantType::PackedByteArray,
                get_bytecode_raygen,
                set_bytecode_raygen,
            ))
            .property(property(
                "bytecode_any_hit",
                VariantType::PackedByteArray,
                get_bytecode_any_hit,
                set_bytecode_any_hit,
            ))
            .property(property(
                "bytecode_closest_hit",
                VariantType::PackedByteArray,
                get_bytecode_closest_hit,
                set_bytecode_closest_hit,
            ))
            .property(property(
                "bytecode_miss",
                VariantType::PackedByteArray,
                get_bytecode_miss,
                set_bytecode_miss,
            ))
            .property(property(
                "bytecode_intersection",
                VariantType::PackedByteArray,
                get_bytecode_intersection,
                set_bytecode_intersection,
            ))
            .property(property(
                "compile_error_vertex",
                VariantType::String,
                get_compile_error_vertex,
                set_compile_error_vertex,
            ))
            .property(property(
                "compile_error_fragment",
                VariantType::String,
                get_compile_error_fragment,
                set_compile_error_fragment,
            ))
            .property(property(
                "compile_error_tesselation_control",
                VariantType::String,
                get_compile_error_tesselation_control,
                set_compile_error_tesselation_control,
            ))
            .property(property(
                "compile_error_tesselation_evaluation",
                VariantType::String,
                get_compile_error_tesselation_evaluation,
                set_compile_error_tesselation_evaluation,
            ))
            .property(property(
                "compile_error_compute",
                VariantType::String,
                get_compile_error_compute,
                set_compile_error_compute,
            ))
            .property(property(
                "compile_error_raygen",
                VariantType::String,
                get_compile_error_raygen,
                set_compile_error_raygen,
            ))
            .property(property(
                "compile_error_any_hit",
                VariantType::String,
                get_compile_error_any_hit,
                set_compile_error_any_hit,
            ))
            .property(property(
                "compile_error_closest_hit",
                VariantType::String,
                get_compile_error_closest_hit,
                set_compile_error_closest_hit,
            ))
            .property(property(
                "compile_error_miss",
                VariantType::String,
                get_compile_error_miss,
                set_compile_error_miss,
            ))
            .property(property(
                "compile_error_intersection",
                VariantType::String,
                get_compile_error_intersection,
                set_compile_error_intersection,
            )),
    )
    .expect("RDShaderSPIRV registers");
}
