//! Minimal SPIR-V reflection for descriptor set layouts.
//!
//! Upstream `drivers/vulkan/rendering_device_driver_vulkan.cpp` gets these
//! layouts from SPIRV-Reflect during `shader_create`. Bodot extracts only the
//! decorations needed to build `VkDescriptorSetLayout`s: set, binding, resource
//! kind and descriptor count. Unknown non-descriptor instructions are ignored;
//! a descriptor variable with an unsupported type is an error so a pipeline is
//! never created with a layout that cannot be bound.

use std::collections::{BTreeMap, HashMap};

use super::types::{DescriptorBinding, DescriptorKind, DescriptorSetLayout, DeviceError};
use super::DeviceResult;

const OP_DECORATE: u16 = 71;
const OP_TYPE_IMAGE: u16 = 25;
const OP_TYPE_SAMPLER: u16 = 26;
const OP_TYPE_SAMPLED_IMAGE: u16 = 27;
const OP_TYPE_ARRAY: u16 = 28;
const OP_TYPE_STRUCT: u16 = 30;
const OP_TYPE_POINTER: u16 = 32;
const OP_CONSTANT: u16 = 43;
const OP_VARIABLE: u16 = 59;

const DECORATION_BINDING: u32 = 33;
const DECORATION_DESCRIPTOR_SET: u32 = 34;

const STORAGE_UNIFORM: u32 = 2;
const STORAGE_STORAGE_BUFFER: u32 = 12;

#[derive(Clone, Copy, Debug)]
enum TypeKind {
    Image { sampled: u32 },
    Sampler,
    SampledImage,
    Array { element: u32, count: u32 },
    Struct,
}

#[derive(Default)]
struct Decorations {
    set: Option<u32>,
    binding: Option<u32>,
}

/// Reflects one or more SPIR-V modules into the descriptor set layouts used by
/// the pipeline layout. Stages that declare the same binding must agree.
pub(super) fn reflect_descriptor_sets(stages: &[&[u32]]) -> DeviceResult<Vec<DescriptorSetLayout>> {
    let mut sets: BTreeMap<u32, BTreeMap<u32, DescriptorBinding>> = BTreeMap::new();
    for words in stages {
        reflect_stage(words, &mut sets)?;
    }
    let max_set = sets.keys().next_back().copied().unwrap_or(0);
    let mut layouts = vec![DescriptorSetLayout::default(); max_set as usize + 1];
    for (set, bindings) in sets {
        layouts[set as usize].bindings = bindings.into_values().collect();
    }
    Ok(layouts)
}

fn reflect_stage(
    words: &[u32],
    sets: &mut BTreeMap<u32, BTreeMap<u32, DescriptorBinding>>,
) -> DeviceResult<()> {
    if words.len() < 5 || words[0] != 0x0723_0203 {
        return Err(DeviceError::InvalidArgument(
            "shader data is not a SPIR-V module".to_string(),
        ));
    }
    let mut decorations: HashMap<u32, Decorations> = HashMap::new();
    let mut types: HashMap<u32, TypeKind> = HashMap::new();
    let mut pointers: HashMap<u32, (u32, u32)> = HashMap::new();
    let mut constants: HashMap<u32, u32> = HashMap::new();
    let mut variables = Vec::new();

    let mut offset = 5;
    while offset < words.len() {
        let header = words[offset];
        let word_count = (header >> 16) as usize;
        let opcode = header as u16;
        if word_count == 0 || offset + word_count > words.len() {
            return Err(DeviceError::InvalidArgument(
                "malformed SPIR-V instruction stream".to_string(),
            ));
        }
        let operands = &words[offset + 1..offset + word_count];
        match opcode {
            OP_DECORATE => {
                if let [target, decoration, value, ..] = operands {
                    let entry = decorations.entry(*target).or_default();
                    match *decoration {
                        DECORATION_BINDING => entry.binding = Some(*value),
                        DECORATION_DESCRIPTOR_SET => entry.set = Some(*value),
                        _ => {}
                    }
                }
            }
            OP_TYPE_IMAGE => {
                if let [result, _, _, _, _, _, sampled, ..] = operands {
                    types.insert(*result, TypeKind::Image { sampled: *sampled });
                }
            }
            OP_TYPE_SAMPLER => {
                if let Some(result) = operands.first() {
                    types.insert(*result, TypeKind::Sampler);
                }
            }
            OP_TYPE_SAMPLED_IMAGE => {
                if let Some(result) = operands.first() {
                    types.insert(*result, TypeKind::SampledImage);
                }
            }
            OP_TYPE_ARRAY => {
                if let [result, element, length, ..] = operands {
                    let count = constants.get(length).copied().unwrap_or(1);
                    types.insert(
                        *result,
                        TypeKind::Array {
                            element: *element,
                            count,
                        },
                    );
                }
            }
            OP_TYPE_STRUCT => {
                if let Some(result) = operands.first() {
                    types.insert(*result, TypeKind::Struct);
                }
            }
            OP_TYPE_POINTER => {
                if let [result, storage, pointee, ..] = operands {
                    pointers.insert(*result, (*storage, *pointee));
                }
            }
            OP_CONSTANT => {
                if let [_, result, value, ..] = operands {
                    constants.insert(*result, *value);
                }
            }
            OP_VARIABLE => {
                if let [pointer_type, result, ..] = operands {
                    variables.push((*pointer_type, *result));
                }
            }
            _ => {}
        }
        offset += word_count;
    }

    for (pointer_type, variable) in variables {
        let Some(decorations) = decorations.get(&variable) else {
            continue;
        };
        let Some(binding) = decorations.binding else {
            continue;
        };
        let Some(set) = decorations.set else {
            return Err(DeviceError::InvalidArgument(format!(
                "descriptor binding {binding} has no descriptor set"
            )));
        };
        let Some((storage, pointee)) = pointers.get(&pointer_type).copied() else {
            return Err(DeviceError::InvalidArgument(
                "descriptor variable has no pointer type".to_string(),
            ));
        };
        let (kind, count) = classify(pointee, storage, &types)?;
        let entry = DescriptorBinding {
            binding,
            kind,
            count,
        };
        let bindings = sets.entry(set).or_default();
        match bindings.get(&binding) {
            Some(existing) if existing != &entry => {
                return Err(DeviceError::InvalidArgument(format!(
                    "descriptor set {set} binding {binding} is declared with conflicting types"
                )));
            }
            Some(_) => {}
            None => {
                bindings.insert(binding, entry);
            }
        }
    }
    Ok(())
}

fn classify(
    type_id: u32,
    storage: u32,
    types: &HashMap<u32, TypeKind>,
) -> DeviceResult<(DescriptorKind, u32)> {
    match types.get(&type_id) {
        Some(TypeKind::SampledImage) => Ok((DescriptorKind::CombinedImageSampler, 1)),
        Some(TypeKind::Sampler) => Ok((DescriptorKind::Sampler, 1)),
        Some(TypeKind::Image { sampled }) if *sampled <= 1 => Ok((DescriptorKind::SampledImage, 1)),
        Some(TypeKind::Array { element, count }) => {
            let (kind, _) = classify(*element, storage, types)?;
            Ok((kind, (*count).max(1)))
        }
        Some(TypeKind::Struct) if storage == STORAGE_UNIFORM => {
            Ok((DescriptorKind::UniformBuffer, 1))
        }
        Some(TypeKind::Struct) if storage == STORAGE_STORAGE_BUFFER => {
            Ok((DescriptorKind::StorageBuffer, 1))
        }
        Some(TypeKind::Image { .. }) => Err(DeviceError::Unsupported(
            "storage images are not implemented yet".to_string(),
        )),
        Some(TypeKind::Struct) => Err(DeviceError::Unsupported(format!(
            "struct descriptor in storage class {storage} is not supported"
        ))),
        None => Err(DeviceError::InvalidArgument(
            "descriptor variable points at an unknown type".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(instructions: &[(u16, &[u32])]) -> Vec<u32> {
        let mut out = vec![0x0723_0203, 0x0001_0000, 0, 1, 0];
        for (opcode, operands) in instructions {
            out.push((((operands.len() + 1) as u32) << 16) | *opcode as u32);
            out.extend_from_slice(operands);
        }
        out
    }

    #[test]
    fn reflects_a_combined_image_sampler() {
        let module = words(&[
            (OP_DECORATE, &[1, DECORATION_DESCRIPTOR_SET, 0]),
            (OP_DECORATE, &[1, DECORATION_BINDING, 2]),
            (22, &[3, 32]),
            (OP_TYPE_IMAGE, &[2, 3, 1, 0, 0, 0, 1, 0]),
            (OP_TYPE_SAMPLED_IMAGE, &[4, 2]),
            (OP_TYPE_POINTER, &[5, 0, 4]),
            (OP_VARIABLE, &[5, 1, 0]),
        ]);
        let layouts = reflect_descriptor_sets(&[&module]).expect("reflection");
        assert_eq!(layouts.len(), 1);
        assert_eq!(
            layouts[0].bindings,
            vec![DescriptorBinding {
                binding: 2,
                kind: DescriptorKind::CombinedImageSampler,
                count: 1,
            }]
        );
    }

    #[test]
    fn reflects_an_array_of_uniform_buffers() {
        let module = words(&[
            (OP_DECORATE, &[1, DECORATION_DESCRIPTOR_SET, 1]),
            (OP_DECORATE, &[1, DECORATION_BINDING, 0]),
            (22, &[3, 32]),
            (OP_TYPE_STRUCT, &[2, 3]),
            (OP_CONSTANT, &[3, 4, 3]),
            (OP_TYPE_ARRAY, &[5, 2, 4]),
            (OP_TYPE_POINTER, &[6, STORAGE_UNIFORM, 5]),
            (OP_VARIABLE, &[6, 1, STORAGE_UNIFORM]),
        ]);
        let layouts = reflect_descriptor_sets(&[&module]).expect("reflection");
        assert_eq!(layouts.len(), 2);
        assert_eq!(layouts[0].bindings, Vec::new());
        assert_eq!(
            layouts[1].bindings,
            vec![DescriptorBinding {
                binding: 0,
                kind: DescriptorKind::UniformBuffer,
                count: 3,
            }]
        );
    }
}
