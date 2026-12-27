//! Samplers, descriptor sets and uniform-set binding for the Vulkan backend.
//!
//! Upstream `drivers/vulkan/rendering_device_driver_vulkan.cpp` pools
//! descriptor sets by their layout key. Bodot allocates one pool per uniform
//! set for now: it is slower than pooling, but makes `uniform_set_free`
//! deterministic and keeps allocation accounting exact while the draw-list
//! renderer is still small.

use ash::vk;

use super::super::types::{
    DescriptorKind, DescriptorSetLayout, DeviceError, SamplerBorderColor, SamplerFilter, SamplerId,
    SamplerRepeatMode, SamplerState, ShaderId, UniformBinding, UniformSetId, UniformValue,
};
use super::super::DeviceResult;
use super::{SamplerResource, UniformSetResource, VulkanDevice};

impl VulkanDevice {
    pub(super) fn create_sampler_impl(&mut self, state: SamplerState) -> DeviceResult<SamplerId> {
        if state.anisotropy_max < 1.0 {
            return Err(DeviceError::InvalidArgument(
                "anisotropy_max must be at least 1.0".to_string(),
            ));
        }
        if state.min_lod > state.max_lod {
            return Err(DeviceError::InvalidArgument(
                "sampler min_lod is greater than max_lod".to_string(),
            ));
        }
        let info = vk::SamplerCreateInfo::default()
            .mag_filter(filter(state.mag_filter))
            .min_filter(filter(state.min_filter))
            .mipmap_mode(mip_filter(state.mip_filter))
            .address_mode_u(repeat(state.repeat_u))
            .address_mode_v(repeat(state.repeat_v))
            .address_mode_w(repeat(state.repeat_w))
            .mip_lod_bias(state.lod_bias)
            .anisotropy_enable(state.use_anisotropy)
            .max_anisotropy(state.anisotropy_max)
            .compare_enable(state.enable_compare)
            .compare_op(compare_op(state.compare_op))
            .min_lod(state.min_lod)
            .max_lod(state.max_lod)
            .border_color(border_color(state.border_color))
            .unnormalized_coordinates(state.unnormalized_uvw);
        // SAFETY: the device is live and `info` references no borrowed memory.
        let sampler = unsafe { self.device.create_sampler(&info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateSampler", error))?;
        let id = SamplerId(self.allocate_id());
        self.samplers.insert(id, SamplerResource { sampler });
        Ok(id)
    }

    pub(super) fn free_sampler_impl(&mut self, sampler: SamplerId) {
        if let Some(resource) = self.samplers.remove(&sampler) {
            // SAFETY: the sampler belongs to this device and is no longer bound
            // by a recording command buffer.
            unsafe { self.device.destroy_sampler(resource.sampler, None) };
        }
    }

    pub(super) fn create_uniform_set_impl(
        &mut self,
        shader: ShaderId,
        set: u32,
        bindings: &[UniformBinding],
    ) -> DeviceResult<UniformSetId> {
        let shader_resource = self.shader(shader)?;
        let layout = shader_resource
            .descriptor_sets
            .get(set as usize)
            .cloned()
            .ok_or_else(|| {
                DeviceError::InvalidArgument(format!(
                    "shader has no descriptor set {set} (it declares {} sets)",
                    shader_resource.descriptor_sets.len()
                ))
            })?;
        if layout.bindings.is_empty() {
            return Err(DeviceError::InvalidArgument(format!(
                "descriptor set {set} is empty in the shader"
            )));
        }
        validate_bindings(&layout, bindings)?;

        let pool = self.create_descriptor_pool(&layout)?;
        let set_layout = shader_resource.descriptor_layouts[set as usize];
        let allocate_info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(pool)
            .set_layouts(std::slice::from_ref(&set_layout));
        // SAFETY: the pool and layout are live, and one set fits in the pool.
        let descriptor_set = match unsafe { self.device.allocate_descriptor_sets(&allocate_info) } {
            Ok(sets) if sets.len() == 1 => sets[0],
            Ok(_) => {
                // SAFETY: the pool was just created for this set.
                unsafe { self.device.destroy_descriptor_pool(pool, None) };
                return Err(DeviceError::NoVulkanDevice(
                    "vkAllocateDescriptorSets returned no set".to_string(),
                ));
            }
            Err(error) => {
                // SAFETY: the pool was just created for this set.
                unsafe { self.device.destroy_descriptor_pool(pool, None) };
                return Err(DeviceError::vulkan("vkAllocateDescriptorSets", error));
            }
        };

        let mut writes = DescriptorWrites::new(bindings.len());
        for binding in bindings {
            writes.push(self, binding)?;
        }
        let descriptor_writes = writes.finish(descriptor_set);
        // SAFETY: every pointer in `descriptor_writes` refers to storage owned
        // by `writes` and remains valid until this call returns.
        unsafe {
            self.device.update_descriptor_sets(&descriptor_writes, &[]);
        }
        let id = UniformSetId(self.allocate_id());
        self.uniform_sets.insert(
            id,
            UniformSetResource {
                set: descriptor_set,
                pool,
                set_index: set,
            },
        );
        Ok(id)
    }

    pub(super) fn free_uniform_set_impl(&mut self, set: UniformSetId) {
        if let Some(resource) = self.uniform_sets.remove(&set) {
            // SAFETY: the descriptor set and its pool belong to this device.
            // A pool destroy also frees every set allocated from it.
            unsafe { self.device.destroy_descriptor_pool(resource.pool, None) };
        }
    }

    pub(super) fn bind_uniform_set_impl(
        &mut self,
        pipeline: super::super::PipelineId,
        set: UniformSetId,
        first_set: u32,
    ) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "bind_uniform_set requires an active render pass".to_string(),
            ));
        }
        let pipeline = self.pipeline(pipeline)?;
        let resource = self
            .uniform_sets
            .get(&set)
            .ok_or(DeviceError::InvalidResource {
                kind: "uniform set",
                id: set.0,
            })?;
        if resource.set_index != first_set {
            return Err(DeviceError::InvalidArgument(format!(
                "uniform set belongs to set {}, not {first_set}",
                resource.set_index
            )));
        }
        // SAFETY: the pipeline layout and descriptor set are live and the
        // command buffer is recording inside a render pass.
        unsafe {
            self.device.cmd_bind_descriptor_sets(
                self.command,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.layout,
                first_set,
                &[resource.set],
                &[],
            );
        }
        Ok(())
    }

    fn create_descriptor_pool(
        &self,
        layout: &DescriptorSetLayout,
    ) -> DeviceResult<vk::DescriptorPool> {
        let mut counts = [0u32; 5];
        for binding in &layout.bindings {
            counts[pool_slot(binding.kind)] += binding.count;
        }
        let sizes: Vec<vk::DescriptorPoolSize> = [
            vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            vk::DescriptorType::SAMPLER,
            vk::DescriptorType::SAMPLED_IMAGE,
            vk::DescriptorType::UNIFORM_BUFFER,
            vk::DescriptorType::STORAGE_BUFFER,
        ]
        .into_iter()
        .zip(counts)
        .filter(|(_, count)| *count > 0)
        .map(|(kind, count)| {
            vk::DescriptorPoolSize::default()
                .ty(kind)
                .descriptor_count(count)
        })
        .collect();
        let info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&sizes);
        // SAFETY: the device is live and the pool description is valid.
        unsafe { self.device.create_descriptor_pool(&info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateDescriptorPool", error))
    }
}

struct DescriptorWrites {
    images: Vec<Vec<vk::DescriptorImageInfo>>,
    buffers: Vec<Vec<vk::DescriptorBufferInfo>>,
    pending: Vec<PendingWrite>,
}

struct PendingWrite {
    binding: u32,
    ty: vk::DescriptorType,
    count: u32,
    target: WriteTarget,
}

enum WriteTarget {
    Image(usize),
    Buffer(usize),
}

impl DescriptorWrites {
    fn new(binding_count: usize) -> Self {
        Self {
            images: Vec::with_capacity(binding_count),
            buffers: Vec::with_capacity(binding_count),
            pending: Vec::with_capacity(binding_count),
        }
    }

    fn finish(&self, set: vk::DescriptorSet) -> Vec<vk::WriteDescriptorSet<'_>> {
        self.pending
            .iter()
            .map(|pending| {
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(pending.binding)
                    .descriptor_type(pending.ty)
                    .descriptor_count(pending.count);
                match pending.target {
                    WriteTarget::Image(index) => write.image_info(&self.images[index]),
                    WriteTarget::Buffer(index) => write.buffer_info(&self.buffers[index]),
                }
            })
            .collect()
    }

    fn push(&mut self, device: &VulkanDevice, binding: &UniformBinding) -> DeviceResult<()> {
        let kind = binding
            .values
            .first()
            .map(|value| value.kind())
            .ok_or_else(|| {
                DeviceError::InvalidArgument(format!(
                    "uniform binding {} has no values",
                    binding.binding
                ))
            })?;
        if binding.values.iter().any(|value| value.kind() != kind) {
            return Err(DeviceError::InvalidArgument(format!(
                "uniform binding {} mixes descriptor kinds",
                binding.binding
            )));
        }
        match kind {
            DescriptorKind::CombinedImageSampler => {
                let mut infos = Vec::with_capacity(binding.values.len());
                for value in &binding.values {
                    let UniformValue::CombinedImageSampler { sampler, texture } = value else {
                        unreachable!("kind checked above");
                    };
                    let sampler =
                        device
                            .samplers
                            .get(sampler)
                            .ok_or(DeviceError::InvalidResource {
                                kind: "sampler",
                                id: sampler.0,
                            })?;
                    let texture = device.texture(*texture)?;
                    require_sampled_texture(texture.layout)?;
                    infos.push(
                        vk::DescriptorImageInfo::default()
                            .sampler(sampler.sampler)
                            .image_view(texture.view)
                            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                    );
                }
                self.images.push(infos);
                self.pending.push(PendingWrite {
                    binding: binding.binding,
                    ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    count: binding.values.len() as u32,
                    target: WriteTarget::Image(self.images.len() - 1),
                });
            }
            DescriptorKind::Sampler => {
                let mut infos = Vec::with_capacity(binding.values.len());
                for value in &binding.values {
                    let UniformValue::Sampler(sampler) = value else {
                        unreachable!("kind checked above");
                    };
                    let sampler =
                        device
                            .samplers
                            .get(sampler)
                            .ok_or(DeviceError::InvalidResource {
                                kind: "sampler",
                                id: sampler.0,
                            })?;
                    infos.push(vk::DescriptorImageInfo::default().sampler(sampler.sampler));
                }
                self.images.push(infos);
                self.pending.push(PendingWrite {
                    binding: binding.binding,
                    ty: vk::DescriptorType::SAMPLER,
                    count: binding.values.len() as u32,
                    target: WriteTarget::Image(self.images.len() - 1),
                });
            }
            DescriptorKind::SampledImage => {
                let mut infos = Vec::with_capacity(binding.values.len());
                for value in &binding.values {
                    let UniformValue::Texture(texture) = value else {
                        unreachable!("kind checked above");
                    };
                    let texture = device.texture(*texture)?;
                    require_sampled_texture(texture.layout)?;
                    infos.push(
                        vk::DescriptorImageInfo::default()
                            .image_view(texture.view)
                            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                    );
                }
                self.images.push(infos);
                self.pending.push(PendingWrite {
                    binding: binding.binding,
                    ty: vk::DescriptorType::SAMPLED_IMAGE,
                    count: binding.values.len() as u32,
                    target: WriteTarget::Image(self.images.len() - 1),
                });
            }
            DescriptorKind::UniformBuffer | DescriptorKind::StorageBuffer => {
                let mut infos = Vec::with_capacity(binding.values.len());
                for value in &binding.values {
                    let buffer = match value {
                        UniformValue::UniformBuffer(buffer)
                        | UniformValue::StorageBuffer(buffer) => *buffer,
                        _ => unreachable!("kind checked above"),
                    };
                    let resource = device.buffer(buffer)?;
                    infos.push(
                        vk::DescriptorBufferInfo::default()
                            .buffer(resource.buffer)
                            .offset(0)
                            .range(resource.size),
                    );
                }
                self.buffers.push(infos);
                let ty = if kind == DescriptorKind::UniformBuffer {
                    vk::DescriptorType::UNIFORM_BUFFER
                } else {
                    vk::DescriptorType::STORAGE_BUFFER
                };
                self.pending.push(PendingWrite {
                    binding: binding.binding,
                    ty,
                    count: binding.values.len() as u32,
                    target: WriteTarget::Buffer(self.buffers.len() - 1),
                });
            }
        }
        Ok(())
    }
}

fn validate_bindings(
    layout: &DescriptorSetLayout,
    bindings: &[UniformBinding],
) -> DeviceResult<()> {
    for reflected in &layout.bindings {
        let provided = bindings
            .iter()
            .find(|binding| binding.binding == reflected.binding)
            .ok_or_else(|| {
                DeviceError::InvalidArgument(format!(
                    "descriptor binding {} is required by the shader",
                    reflected.binding
                ))
            })?;
        if provided.values.len() != reflected.count as usize {
            return Err(DeviceError::InvalidArgument(format!(
                "descriptor binding {} expects {} values, got {}",
                reflected.binding,
                reflected.count,
                provided.values.len()
            )));
        }
        if provided
            .values
            .iter()
            .any(|value| value.kind() != reflected.kind)
        {
            return Err(DeviceError::InvalidArgument(format!(
                "descriptor binding {} has the wrong resource kind",
                reflected.binding
            )));
        }
    }
    if bindings
        .iter()
        .any(|binding| !layout.bindings.iter().any(|r| r.binding == binding.binding))
    {
        return Err(DeviceError::InvalidArgument(
            "uniform set contains a binding the shader does not declare".to_string(),
        ));
    }
    Ok(())
}

fn require_sampled_texture(layout: vk::ImageLayout) -> DeviceResult<()> {
    if layout != vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL {
        return Err(DeviceError::InvalidArgument(
            "texture is not in a shader-readable layout".to_string(),
        ));
    }
    Ok(())
}

fn pool_slot(kind: DescriptorKind) -> usize {
    match kind {
        DescriptorKind::CombinedImageSampler => 0,
        DescriptorKind::Sampler => 1,
        DescriptorKind::SampledImage => 2,
        DescriptorKind::UniformBuffer => 3,
        DescriptorKind::StorageBuffer => 4,
    }
}

fn filter(filter: SamplerFilter) -> vk::Filter {
    match filter {
        SamplerFilter::Nearest => vk::Filter::NEAREST,
        SamplerFilter::Linear => vk::Filter::LINEAR,
    }
}

fn mip_filter(filter: SamplerFilter) -> vk::SamplerMipmapMode {
    match filter {
        SamplerFilter::Nearest => vk::SamplerMipmapMode::NEAREST,
        SamplerFilter::Linear => vk::SamplerMipmapMode::LINEAR,
    }
}

fn repeat(mode: SamplerRepeatMode) -> vk::SamplerAddressMode {
    match mode {
        SamplerRepeatMode::Repeat => vk::SamplerAddressMode::REPEAT,
        SamplerRepeatMode::MirroredRepeat => vk::SamplerAddressMode::MIRRORED_REPEAT,
        SamplerRepeatMode::ClampToEdge => vk::SamplerAddressMode::CLAMP_TO_EDGE,
        SamplerRepeatMode::ClampToBorder => vk::SamplerAddressMode::CLAMP_TO_BORDER,
        SamplerRepeatMode::MirrorClampToEdge => vk::SamplerAddressMode::MIRROR_CLAMP_TO_EDGE,
    }
}

fn border_color(color: SamplerBorderColor) -> vk::BorderColor {
    match color {
        SamplerBorderColor::FloatTransparentBlack => vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
        SamplerBorderColor::IntTransparentBlack => vk::BorderColor::INT_TRANSPARENT_BLACK,
        SamplerBorderColor::FloatOpaqueBlack => vk::BorderColor::FLOAT_OPAQUE_BLACK,
        SamplerBorderColor::IntOpaqueBlack => vk::BorderColor::INT_OPAQUE_BLACK,
        SamplerBorderColor::FloatOpaqueWhite => vk::BorderColor::FLOAT_OPAQUE_WHITE,
        SamplerBorderColor::IntOpaqueWhite => vk::BorderColor::INT_OPAQUE_WHITE,
    }
}

fn compare_op(value: i32) -> vk::CompareOp {
    match value {
        0 => vk::CompareOp::NEVER,
        1 => vk::CompareOp::LESS,
        2 => vk::CompareOp::EQUAL,
        3 => vk::CompareOp::LESS_OR_EQUAL,
        4 => vk::CompareOp::GREATER,
        5 => vk::CompareOp::NOT_EQUAL,
        6 => vk::CompareOp::GREATER_OR_EQUAL,
        _ => vk::CompareOp::ALWAYS,
    }
}
