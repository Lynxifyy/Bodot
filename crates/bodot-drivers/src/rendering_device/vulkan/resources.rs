//! Buffer, texture and shader resources for the Vulkan backend.

use ash::vk;
use std::ffi::CString;

use super::super::types::{
    BufferId, BufferMemory, BufferUsage, ClearColor, DeviceError, ShaderId, ShaderStageCode,
    TextureFormat, TextureId, TextureUsage,
};
use super::super::DeviceResult;
use super::{
    buffer_usage, texture_format, texture_usage, BufferResource, ShaderResource, StageResource,
    TextureResource, VulkanDevice,
};

const BUFFER_ALIGNMENT: u64 = 16;

impl VulkanDevice {
    pub(super) fn create_buffer_impl(
        &mut self,
        size: u64,
        usage: BufferUsage,
        memory: BufferMemory,
    ) -> DeviceResult<BufferId> {
        if size == 0 {
            return Err(DeviceError::InvalidArgument(
                "buffer size must be greater than zero".to_string(),
            ));
        }
        if usage.bits() == 0 {
            return Err(DeviceError::InvalidArgument(
                "buffer needs at least one usage bit".to_string(),
            ));
        }

        let host_visible = memory == BufferMemory::Cpu;
        // Every buffer can move through the transfer stage. Upstream's
        // creation helpers request these bits explicitly; giving them to all
        // buffers keeps copy/readback valid for class-created resources.
        let vk_usage = buffer_usage(usage)
            | vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST;
        let aligned_size = size.div_ceil(BUFFER_ALIGNMENT) * BUFFER_ALIGNMENT;
        let info = vk::BufferCreateInfo::default()
            .size(aligned_size)
            .usage(vk_usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: the device is live and `info` describes a valid buffer.
        let buffer = unsafe { self.device.create_buffer(&info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateBuffer", error))?;
        // SAFETY: `buffer` was just created by this device.
        let requirements = unsafe { self.device.get_buffer_memory_requirements(buffer) };
        let properties = if host_visible {
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
        } else {
            vk::MemoryPropertyFlags::DEVICE_LOCAL
        };
        let memory_handle = match self.allocate_device_memory(requirements, properties) {
            Ok(memory_handle) => memory_handle,
            Err(error) => {
                // SAFETY: the buffer has not been bound and is no longer used.
                unsafe { self.device.destroy_buffer(buffer, None) };
                return Err(error);
            }
        };
        // SAFETY: the allocation satisfies the buffer's requirements.
        if let Err(error) = unsafe { self.device.bind_buffer_memory(buffer, memory_handle, 0) } {
            // SAFETY: neither handle has been published.
            unsafe {
                self.device.destroy_buffer(buffer, None);
                self.device.free_memory(memory_handle, None);
            }
            return Err(DeviceError::vulkan("vkBindBufferMemory", error));
        }

        let id = BufferId(self.allocate_id());
        self.buffer_bytes += requirements.size;
        self.buffers.insert(
            id,
            BufferResource {
                buffer,
                memory: memory_handle,
                size: aligned_size,
                allocation_size: requirements.size,
                usage,
                host_visible,
            },
        );
        Ok(id)
    }

    pub(super) fn update_buffer_impl(
        &mut self,
        buffer: BufferId,
        offset: u64,
        data: &[u8],
    ) -> DeviceResult<()> {
        let (size, host_visible, handle) = {
            let resource = self.buffer(buffer)?;
            (resource.size, resource.host_visible, resource.buffer)
        };
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or_else(|| DeviceError::InvalidArgument("buffer range overflows".to_string()))?;
        if end > size {
            return Err(DeviceError::InvalidArgument(format!(
                "buffer update [{offset}, {end}) exceeds {size} bytes"
            )));
        }

        if host_visible {
            return self.write_host_buffer(buffer, offset, data, size);
        }

        if data.is_empty() {
            return Ok(());
        }
        let staging = self.create_buffer_impl(
            data.len() as u64,
            BufferUsage::TRANSFER_FROM,
            BufferMemory::Cpu,
        )?;
        self.update_buffer_impl(staging, 0, data)?;
        let source = self.buffer(staging)?.buffer;
        let barriered = |cmd: vk::CommandBuffer| {
            let host_to_transfer = vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::HOST_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(source)
                .offset(0)
                .size(u64::MAX);
            // SAFETY: the staging buffer was written by the host and the
            // command buffer is recording.
            unsafe {
                self.device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::HOST,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[host_to_transfer],
                    &[],
                );
            }
            let region = vk::BufferCopy::default()
                .src_offset(0)
                .dst_offset(offset)
                .size(data.len() as u64);
            // SAFETY: both buffers are live and the copy ranges are checked.
            unsafe {
                self.device.cmd_copy_buffer(cmd, source, handle, &[region]);
            }
            let transfer_to_device = vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(handle)
                .offset(offset)
                .size(data.len() as u64);
            // SAFETY: the barrier covers the region just copied.
            unsafe {
                self.device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[transfer_to_device],
                    &[],
                );
            }
            Ok(())
        };
        let result = self.one_shot(barriered);
        self.free_buffer_impl(staging);
        result
    }

    fn write_host_buffer(
        &self,
        buffer: BufferId,
        offset: u64,
        data: &[u8],
        mapped_size: u64,
    ) -> DeviceResult<()> {
        let resource = self.buffer(buffer)?;
        // SAFETY: the allocation is host-visible and `mapped_size` is its size.
        let pointer = unsafe {
            self.device
                .map_memory(resource.memory, 0, mapped_size, vk::MemoryMapFlags::empty())
        }
        .map_err(|error| DeviceError::vulkan("vkMapMemory", error))?;
        // SAFETY: `pointer` covers `mapped_size`, the range was validated by
        // the caller, and the copy does not overlap the source.
        unsafe {
            std::ptr::copy_nonoverlapping(
                data.as_ptr(),
                pointer.cast::<u8>().add(offset as usize),
                data.len(),
            );
            self.device.unmap_memory(resource.memory);
        }
        Ok(())
    }

    pub(super) fn read_buffer_impl(
        &mut self,
        buffer: BufferId,
        offset: u64,
        size: u64,
    ) -> DeviceResult<Vec<u8>> {
        let (buffer_size, host_visible) = {
            let resource = self.buffer(buffer)?;
            (resource.size, resource.host_visible)
        };
        let end = offset
            .checked_add(size)
            .ok_or_else(|| DeviceError::InvalidArgument("buffer range overflows".to_string()))?;
        if end > buffer_size {
            return Err(DeviceError::InvalidArgument(format!(
                "buffer read [{offset}, {end}) exceeds {buffer_size} bytes"
            )));
        }
        if host_visible {
            return self.copy_host_range(buffer, offset, size, buffer_size);
        }
        if size == 0 {
            return Ok(Vec::new());
        }

        let staging = self.create_buffer_impl(size, BufferUsage::TRANSFER_TO, BufferMemory::Cpu)?;
        let destination = self.buffer(staging)?.buffer;
        let result = self.one_shot(|cmd| {
            let region = vk::BufferCopy::default()
                .src_offset(offset)
                .dst_offset(0)
                .size(size);
            // SAFETY: both buffers are live and the copy range is checked.
            unsafe {
                self.device.cmd_copy_buffer(
                    cmd,
                    self.buffer(buffer)?.buffer,
                    destination,
                    &[region],
                );
            }
            let transfer_to_host = vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(destination)
                .offset(0)
                .size(size);
            // SAFETY: the barrier covers the staging range.
            unsafe {
                self.device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[transfer_to_host],
                    &[],
                );
            }
            Ok(())
        });
        if let Err(error) = result {
            self.free_buffer_impl(staging);
            return Err(error);
        }
        let data = self.copy_host_range(staging, 0, size, size)?;
        self.free_buffer_impl(staging);
        Ok(data)
    }

    fn copy_host_range(
        &self,
        buffer: BufferId,
        offset: u64,
        size: u64,
        mapped_size: u64,
    ) -> DeviceResult<Vec<u8>> {
        let resource = self.buffer(buffer)?;
        // SAFETY: the allocation is host-visible and `mapped_size` is its size.
        let pointer = unsafe {
            self.device
                .map_memory(resource.memory, 0, mapped_size, vk::MemoryMapFlags::empty())
        }
        .map_err(|error| DeviceError::vulkan("vkMapMemory", error))?;
        let mut data = vec![0u8; size as usize];
        // SAFETY: `pointer` covers `mapped_size` and the requested range was
        // validated by the caller.
        unsafe {
            std::ptr::copy_nonoverlapping(
                pointer.cast::<u8>().add(offset as usize),
                data.as_mut_ptr(),
                data.len(),
            );
            self.device.unmap_memory(resource.memory);
        }
        Ok(data)
    }

    pub(super) fn clear_buffer_impl(
        &mut self,
        buffer: BufferId,
        offset: u64,
        size: u64,
    ) -> DeviceResult<()> {
        let (buffer_size, handle) = {
            let resource = self.buffer(buffer)?;
            (resource.size, resource.buffer)
        };
        if size % 4 != 0 {
            return Err(DeviceError::InvalidArgument(
                "buffer clear size must be a multiple of four".to_string(),
            ));
        }
        let end = offset
            .checked_add(size)
            .ok_or_else(|| DeviceError::InvalidArgument("buffer range overflows".to_string()))?;
        if end > buffer_size {
            return Err(DeviceError::InvalidArgument(format!(
                "buffer clear [{offset}, {end}) exceeds {buffer_size} bytes"
            )));
        }
        if size == 0 {
            return Ok(());
        }
        self.one_shot(|cmd| {
            // SAFETY: the buffer is live and the validated range is 4-byte aligned.
            unsafe { self.device.cmd_fill_buffer(cmd, handle, offset, size, 0) };
            let barrier = vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(handle)
                .offset(offset)
                .size(size);
            // SAFETY: the barrier covers the cleared range.
            unsafe {
                self.device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[barrier],
                    &[],
                );
            }
            Ok(())
        })
    }

    pub(super) fn copy_buffer_impl(
        &mut self,
        src: BufferId,
        dst: BufferId,
        src_offset: u64,
        dst_offset: u64,
        size: u64,
    ) -> DeviceResult<()> {
        let (src_size, src_handle) = {
            let resource = self.buffer(src)?;
            (resource.size, resource.buffer)
        };
        let (dst_size, dst_handle) = {
            let resource = self.buffer(dst)?;
            (resource.size, resource.buffer)
        };
        let src_end = src_offset
            .checked_add(size)
            .ok_or_else(|| DeviceError::InvalidArgument("source range overflows".to_string()))?;
        let dst_end = dst_offset.checked_add(size).ok_or_else(|| {
            DeviceError::InvalidArgument("destination range overflows".to_string())
        })?;
        if src_end > src_size || dst_end > dst_size {
            return Err(DeviceError::InvalidArgument(
                "buffer copy range exceeds a buffer".to_string(),
            ));
        }
        if size == 0 {
            return Ok(());
        }
        self.one_shot(|cmd| {
            let region = vk::BufferCopy::default()
                .src_offset(src_offset)
                .dst_offset(dst_offset)
                .size(size);
            // SAFETY: both buffers are live and the ranges were checked.
            unsafe {
                self.device
                    .cmd_copy_buffer(cmd, src_handle, dst_handle, &[region])
            };
            let barrier = vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(dst_handle)
                .offset(dst_offset)
                .size(size);
            // SAFETY: the barrier covers the copied destination range.
            unsafe {
                self.device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[barrier],
                    &[],
                );
            }
            Ok(())
        })
    }

    pub(super) fn free_buffer_impl(&mut self, buffer: BufferId) {
        if let Some(resource) = self.buffers.remove(&buffer) {
            self.buffer_bytes = self.buffer_bytes.saturating_sub(resource.allocation_size);
            // SAFETY: the handle was created by this device and is no longer
            // referenced by a recording command buffer.
            unsafe {
                self.device.destroy_buffer(resource.buffer, None);
                self.device.free_memory(resource.memory, None);
            }
        }
    }

    pub(super) fn create_texture_impl(&mut self, format: TextureFormat) -> DeviceResult<TextureId> {
        if format.width == 0 || format.height == 0 {
            return Err(DeviceError::InvalidArgument(
                "texture dimensions must be greater than zero".to_string(),
            ));
        }
        if format.mipmaps == 0 || format.layers == 0 {
            return Err(DeviceError::InvalidArgument(
                "texture needs at least one mipmap and one layer".to_string(),
            ));
        }
        if format.samples != 1 {
            return Err(DeviceError::Unsupported(format!(
                "{} samples are not implemented yet",
                format.samples
            )));
        }
        if format.usage.bits() == 0 {
            return Err(DeviceError::InvalidArgument(
                "texture needs at least one usage bit".to_string(),
            ));
        }
        if format.usage.contains(TextureUsage::CPU_READ) {
            return Err(DeviceError::Unsupported(
                "linear CPU-readable textures are not implemented yet".to_string(),
            ));
        }
        let max_mipmaps = 32 - format.width.max(format.height).leading_zeros();
        if format.mipmaps > max_mipmaps {
            return Err(DeviceError::InvalidArgument(format!(
                "{} mipmaps exceed the {max_mipmaps} possible for {}x{}",
                format.mipmaps, format.width, format.height
            )));
        }
        if format.layers > 1 && format.usage.contains(TextureUsage::COLOR_ATTACHMENT) {
            return Err(DeviceError::Unsupported(
                "multiview color attachments are not implemented yet".to_string(),
            ));
        }
        let render_pass =
            if format.usage.contains(TextureUsage::COLOR_ATTACHMENT) && !format.format.is_depth() {
                Some(self.render_pass_for(format.format, None)?)
            } else {
                None
            };

        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(texture_format(format.format))
            .extent(vk::Extent3D {
                width: format.width,
                height: format.height,
                depth: 1,
            })
            .mip_levels(format.mipmaps)
            .array_layers(format.layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(texture_usage(format.usage))
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        // SAFETY: the device is live and `info` is complete.
        let image = unsafe { self.device.create_image(&info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateImage", error))?;
        // SAFETY: `image` was just created.
        let requirements = unsafe { self.device.get_image_memory_requirements(image) };
        let memory = match self
            .allocate_device_memory(requirements, vk::MemoryPropertyFlags::DEVICE_LOCAL)
        {
            Ok(memory) => memory,
            Err(error) => {
                unsafe { self.device.destroy_image(image, None) };
                return Err(error);
            }
        };
        // SAFETY: the allocation satisfies the image requirements.
        if let Err(error) = unsafe { self.device.bind_image_memory(image, memory, 0) } {
            unsafe {
                self.device.destroy_image(image, None);
                self.device.free_memory(memory, None);
            }
            return Err(DeviceError::vulkan("vkBindImageMemory", error));
        }

        let view_type = if format.layers > 1 {
            vk::ImageViewType::TYPE_2D_ARRAY
        } else {
            vk::ImageViewType::TYPE_2D
        };
        let view_info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(view_type)
            .format(texture_format(format.format))
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: if format.format.is_depth() {
                    depth_aspect(format.format)
                } else {
                    vk::ImageAspectFlags::COLOR
                },
                base_mip_level: 0,
                level_count: format.mipmaps,
                base_array_layer: 0,
                layer_count: format.layers,
            });
        // SAFETY: the image is live and the view describes a valid subresource.
        let view = match unsafe { self.device.create_image_view(&view_info, None) } {
            Ok(view) => view,
            Err(error) => {
                unsafe {
                    self.device.destroy_image(image, None);
                    self.device.free_memory(memory, None);
                }
                return Err(DeviceError::vulkan("vkCreateImageView", error));
            }
        };

        let framebuffer = if let Some(render_pass) = render_pass {
            let attachments = [view];
            let framebuffer_info = vk::FramebufferCreateInfo::default()
                .render_pass(render_pass)
                .attachments(&attachments)
                .width(format.width)
                .height(format.height)
                .layers(format.layers);
            // SAFETY: the render pass and attachment are live.
            match unsafe { self.device.create_framebuffer(&framebuffer_info, None) } {
                Ok(framebuffer) => Some(framebuffer),
                Err(error) => {
                    unsafe {
                        self.device.destroy_image_view(view, None);
                        self.device.destroy_image(image, None);
                        self.device.free_memory(memory, None);
                    }
                    return Err(DeviceError::vulkan("vkCreateFramebuffer", error));
                }
            }
        } else {
            None
        };

        let id = TextureId(self.allocate_id());
        self.texture_bytes += requirements.size;
        self.textures.insert(
            id,
            TextureResource {
                image,
                memory,
                allocation_size: requirements.size,
                view,
                framebuffer,
                format,
                layout: vk::ImageLayout::UNDEFINED,
            },
        );
        Ok(id)
    }

    pub(super) fn create_texture_with_data_impl(
        &mut self,
        format: TextureFormat,
        data: &[Vec<u8>],
    ) -> DeviceResult<TextureId> {
        if !data.is_empty() && data.len() != format.layers as usize {
            return Err(DeviceError::InvalidArgument(format!(
                "texture got {} layer payloads for {} layers",
                data.len(),
                format.layers
            )));
        }
        let texture = self.create_texture_impl(format)?;
        if let Err(error) = (|| {
            for (layer, bytes) in data.iter().enumerate() {
                self.update_texture_impl(texture, layer as u32, bytes)?;
            }
            Ok(())
        })() {
            self.free_texture_impl(texture);
            return Err(error);
        }
        Ok(texture)
    }

    pub(super) fn update_texture_impl(
        &mut self,
        texture: TextureId,
        layer: u32,
        data: &[u8],
    ) -> DeviceResult<()> {
        let (image, old_layout, format) = {
            let resource = self.texture(texture)?;
            if layer >= resource.format.layers {
                return Err(DeviceError::InvalidArgument(format!(
                    "texture layer {layer} is outside {} layers",
                    resource.format.layers
                )));
            }
            if !resource.format.usage.contains(TextureUsage::CAN_UPDATE)
                && !resource.format.usage.contains(TextureUsage::CAN_COPY_TO)
            {
                return Err(DeviceError::InvalidArgument(
                    "texture is missing TextureUsage::CAN_UPDATE".to_string(),
                ));
            }
            if data.len() as u64 != resource.format.bytes_per_layer() {
                return Err(DeviceError::InvalidArgument(format!(
                    "texture layer needs {} bytes, got {}",
                    resource.format.bytes_per_layer(),
                    data.len()
                )));
            }
            (resource.image, resource.layout, resource.format)
        };
        if self.command_recording || self.command_recorded {
            return Err(DeviceError::InvalidArgument(
                "submit or discard the active draw pass before updating a texture".to_string(),
            ));
        }
        if data.is_empty() {
            return Ok(());
        }
        let staging = self.create_buffer_impl(
            data.len() as u64,
            BufferUsage::TRANSFER_FROM,
            BufferMemory::Cpu,
        )?;
        self.update_buffer_impl(staging, 0, data)?;
        let staging_buffer = self.buffer(staging)?.buffer;
        let final_layout = texture_final_layout(format.usage);
        let result = self.one_shot(|cmd| {
            let range = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: format.mipmaps,
                base_array_layer: 0,
                layer_count: format.layers,
            };
            transition_image(
                &self.device,
                cmd,
                image,
                old_layout,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                let_stage(old_layout),
                let_access(old_layout),
                vk::PipelineStageFlags::TRANSFER,
                vk::AccessFlags::TRANSFER_WRITE,
                range,
            );
            let pixel_size = format.format.bytes_per_pixel() as u64;
            let mut regions = Vec::with_capacity(format.mipmaps as usize);
            let mut offset = 0u64;
            for mip in 0..format.mipmaps {
                let width = (format.width >> mip).max(1);
                let height = (format.height >> mip).max(1);
                regions.push(
                    vk::BufferImageCopy::default()
                        .buffer_offset(offset)
                        .image_subresource(vk::ImageSubresourceLayers {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            mip_level: mip,
                            base_array_layer: layer,
                            layer_count: 1,
                        })
                        .image_extent(vk::Extent3D {
                            width,
                            height,
                            depth: 1,
                        }),
                );
                offset += width as u64 * height as u64 * pixel_size;
            }
            // SAFETY: the image is in TRANSFER_DST and the staging buffer
            // holds exactly the tightly packed mip chain.
            unsafe {
                self.device.cmd_copy_buffer_to_image(
                    cmd,
                    staging_buffer,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &regions,
                );
            }
            transition_image(
                &self.device,
                cmd,
                image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                final_layout.0,
                vk::PipelineStageFlags::TRANSFER,
                vk::AccessFlags::TRANSFER_WRITE,
                final_layout.1,
                final_layout.2,
                range,
            );
            Ok(())
        });
        self.free_buffer_impl(staging);
        if result.is_ok() {
            self.texture_mut(texture)?.layout = final_layout.0;
        }
        result
    }

    pub(super) fn clear_texture_impl(
        &mut self,
        texture: TextureId,
        color: ClearColor,
        base_mipmap: u32,
        mipmap_count: u32,
        base_layer: u32,
        layer_count: u32,
    ) -> DeviceResult<()> {
        let (image, old_layout, format) = {
            let resource = self.texture(texture)?;
            if base_mipmap + mipmap_count > resource.format.mipmaps
                || base_layer + layer_count > resource.format.layers
                || mipmap_count == 0
                || layer_count == 0
            {
                return Err(DeviceError::InvalidArgument(
                    "texture clear range is outside the texture".to_string(),
                ));
            }
            (resource.image, resource.layout, resource.format)
        };
        if self.command_recording || self.command_recorded {
            return Err(DeviceError::InvalidArgument(
                "submit or discard the active draw pass before clearing a texture".to_string(),
            ));
        }
        let final_layout = texture_final_layout(format.usage);
        let result = self.one_shot(|cmd| {
            let all = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: format.mipmaps,
                base_array_layer: 0,
                layer_count: format.layers,
            };
            transition_image(
                &self.device,
                cmd,
                image,
                old_layout,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                let_stage(old_layout),
                let_access(old_layout),
                vk::PipelineStageFlags::TRANSFER,
                vk::AccessFlags::TRANSFER_WRITE,
                all,
            );
            let range = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: base_mipmap,
                level_count: mipmap_count,
                base_array_layer: base_layer,
                layer_count,
            };
            let value = vk::ClearColorValue {
                float32: [color.r, color.g, color.b, color.a],
            };
            // SAFETY: the range was validated and the image is in TRANSFER_DST.
            unsafe {
                self.device.cmd_clear_color_image(
                    cmd,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &value,
                    &[range],
                );
            }
            transition_image(
                &self.device,
                cmd,
                image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                final_layout.0,
                vk::PipelineStageFlags::TRANSFER,
                vk::AccessFlags::TRANSFER_WRITE,
                final_layout.1,
                final_layout.2,
                all,
            );
            Ok(())
        });
        if result.is_ok() {
            self.texture_mut(texture)?.layout = final_layout.0;
        }
        result
    }

    pub(super) fn texture_data_impl(
        &mut self,
        texture: TextureId,
        layer: u32,
    ) -> DeviceResult<Vec<u8>> {
        let (data_size, old_layout, image, mipmaps, width, height, pixel_size) = {
            let resource = self.texture(texture)?;
            if !resource.format.usage.contains(TextureUsage::CAN_COPY_FROM) {
                return Err(DeviceError::InvalidArgument(
                    "texture is missing TextureUsage::CAN_COPY_FROM".to_string(),
                ));
            }
            if layer >= resource.format.layers {
                return Err(DeviceError::InvalidArgument(format!(
                    "texture layer {layer} is outside {} layers",
                    resource.format.layers
                )));
            }
            (
                resource.format.bytes_per_layer(),
                resource.layout,
                resource.image,
                resource.format.mipmaps,
                resource.format.width,
                resource.format.height,
                resource.format.format.bytes_per_pixel(),
            )
        };
        if self.command_recording || self.command_recorded {
            return Err(DeviceError::InvalidArgument(
                "submit or discard the active draw pass before reading a texture".to_string(),
            ));
        }
        let readback =
            self.create_buffer_impl(data_size, BufferUsage::TRANSFER_TO, BufferMemory::Cpu)?;
        let readback_buffer = self.buffer(readback)?.buffer;

        let result = self.one_shot(|cmd| {
            let new_layout = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            let src_access = match old_layout {
                vk::ImageLayout::UNDEFINED => vk::AccessFlags::empty(),
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => {
                    vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                }
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL => vk::AccessFlags::TRANSFER_WRITE,
                _ => vk::AccessFlags::MEMORY_WRITE,
            };
            let src_stage = match old_layout {
                vk::ImageLayout::UNDEFINED => vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => {
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                }
                _ => vk::PipelineStageFlags::TRANSFER,
            };
            let barrier = vk::ImageMemoryBarrier::default()
                .src_access_mask(src_access)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
                .old_layout(old_layout)
                .new_layout(new_layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: mipmaps,
                    base_array_layer: layer,
                    layer_count: 1,
                });
            // SAFETY: the image is live and the barrier covers the requested layer.
            unsafe {
                self.device.cmd_pipeline_barrier(
                    cmd,
                    src_stage,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[barrier],
                );
            }

            let mut regions = Vec::with_capacity(mipmaps as usize);
            let mut buffer_offset = 0u64;
            for mip in 0..mipmaps {
                let mip_width = (width >> mip).max(1);
                let mip_height = (height >> mip).max(1);
                regions.push(
                    vk::BufferImageCopy::default()
                        .buffer_offset(buffer_offset)
                        .buffer_row_length(0)
                        .buffer_image_height(0)
                        .image_subresource(vk::ImageSubresourceLayers {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            mip_level: mip,
                            base_array_layer: layer,
                            layer_count: 1,
                        })
                        .image_offset(vk::Offset3D { x: 0, y: 0, z: 0 })
                        .image_extent(vk::Extent3D {
                            width: mip_width,
                            height: mip_height,
                            depth: 1,
                        }),
                );
                buffer_offset += mip_width as u64 * mip_height as u64 * pixel_size as u64;
            }
            // SAFETY: the image is in TRANSFER_SRC_OPTIMAL and the buffer is
            // large enough for every tightly packed mip.
            unsafe {
                self.device.cmd_copy_image_to_buffer(
                    cmd,
                    image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    readback_buffer,
                    &regions,
                );
            }
            let to_host = vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(readback_buffer)
                .offset(0)
                .size(data_size);
            // SAFETY: the barrier covers the readback range.
            unsafe {
                self.device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[to_host],
                    &[],
                );
            }
            if old_layout != vk::ImageLayout::TRANSFER_SRC_OPTIMAL {
                transition_image(
                    &self.device,
                    cmd,
                    image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    old_layout,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::AccessFlags::TRANSFER_WRITE,
                    let_stage(old_layout),
                    let_access(old_layout),
                    vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: mipmaps,
                        base_array_layer: layer,
                        layer_count: 1,
                    },
                );
            }
            Ok(())
        });
        if let Err(error) = result {
            self.free_buffer_impl(readback);
            return Err(error);
        }
        let data = self.copy_host_range(readback, 0, data_size, data_size)?;
        self.free_buffer_impl(readback);
        self.texture_mut(texture)?.layout = old_layout;
        Ok(data)
    }

    pub(super) fn free_texture_impl(&mut self, texture: TextureId) {
        if let Some(resource) = self.textures.remove(&texture) {
            self.texture_bytes = self.texture_bytes.saturating_sub(resource.allocation_size);
            // SAFETY: the handles were created by this device and are no longer
            // recorded in a pending command buffer.
            unsafe {
                if let Some(framebuffer) = resource.framebuffer {
                    self.device.destroy_framebuffer(framebuffer, None);
                }
                self.device.destroy_image_view(resource.view, None);
                self.device.destroy_image(resource.image, None);
                self.device.free_memory(resource.memory, None);
            }
        }
    }

    pub(super) fn create_shader_impl(
        &mut self,
        stages: &[ShaderStageCode],
    ) -> DeviceResult<ShaderId> {
        if stages.is_empty() {
            return Err(DeviceError::InvalidArgument(
                "shader needs at least one stage".to_string(),
            ));
        }
        let prepared = stages
            .iter()
            .map(|stage| {
                if stage.spirv.len() % 4 != 0 {
                    return Err(DeviceError::InvalidArgument(
                        "SPIR-V length must be a multiple of four".to_string(),
                    ));
                }
                let mut words = Vec::with_capacity(stage.spirv.len() / 4);
                for chunk in stage.spirv.chunks_exact(4) {
                    words.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                }
                if words.first().copied() != Some(0x0723_0203) {
                    return Err(DeviceError::InvalidArgument(
                        "shader data does not start with the SPIR-V magic word".to_string(),
                    ));
                }
                let entry = CString::new(stage.entry_point.clone()).map_err(|_| {
                    DeviceError::InvalidArgument(
                        "shader entry point contains a NUL byte".to_string(),
                    )
                })?;
                Ok((stage.stage, words, entry))
            })
            .collect::<DeviceResult<Vec<_>>>()?;

        let modules: Vec<&[u32]> = prepared
            .iter()
            .map(|(_, words, _)| words.as_slice())
            .collect();
        let descriptor_sets = super::super::spirv::reflect_descriptor_sets(&modules)?;

        let mut resources: Vec<StageResource> = Vec::with_capacity(prepared.len());
        for (stage, words, entry) in prepared {
            let info = vk::ShaderModuleCreateInfo::default().code(&words);
            // SAFETY: `words` is a well-formed SPIR-V module and the device is live.
            let module = match unsafe { self.device.create_shader_module(&info, None) } {
                Ok(module) => module,
                Err(error) => {
                    // SAFETY: no pipeline references these modules yet.
                    unsafe {
                        for resource in resources {
                            self.device.destroy_shader_module(resource.module, None);
                        }
                    }
                    return Err(DeviceError::vulkan("vkCreateShaderModule", error));
                }
            };
            resources.push(StageResource {
                stage: match stage {
                    super::super::ShaderStage::Vertex => vk::ShaderStageFlags::VERTEX,
                    super::super::ShaderStage::Fragment => vk::ShaderStageFlags::FRAGMENT,
                },
                module,
                entry,
            });
        }
        let mut descriptor_layouts = Vec::with_capacity(descriptor_sets.len());
        for layout in &descriptor_sets {
            let bindings: Vec<vk::DescriptorSetLayoutBinding> = layout
                .bindings
                .iter()
                .map(|binding| {
                    vk::DescriptorSetLayoutBinding::default()
                        .binding(binding.binding)
                        .descriptor_type(descriptor_type(binding.kind))
                        .descriptor_count(binding.count)
                        .stage_flags(vk::ShaderStageFlags::ALL_GRAPHICS)
                })
                .collect();
            let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
            // SAFETY: the device is live and every binding describes a valid
            // descriptor type reflected from the SPIR-V module.
            let layout = match unsafe { self.device.create_descriptor_set_layout(&info, None) } {
                Ok(layout) => layout,
                Err(error) => {
                    // SAFETY: no pipeline or descriptor set uses these layouts yet.
                    unsafe {
                        for layout in descriptor_layouts {
                            self.device.destroy_descriptor_set_layout(layout, None);
                        }
                        for resource in resources {
                            self.device.destroy_shader_module(resource.module, None);
                        }
                    }
                    return Err(DeviceError::vulkan("vkCreateDescriptorSetLayout", error));
                }
            };
            descriptor_layouts.push(layout);
        }
        let id = ShaderId(self.allocate_id());
        self.shaders.insert(
            id,
            ShaderResource {
                stages: resources,
                descriptor_layouts,
                descriptor_sets,
            },
        );
        Ok(id)
    }

    pub(super) fn free_shader_impl(&mut self, shader: ShaderId) {
        if let Some(resource) = self.shaders.remove(&shader) {
            // SAFETY: the modules and layouts were created by this device.
            // Pipelines keep their own compiled state after creation.
            unsafe {
                for stage in resource.stages {
                    self.device.destroy_shader_module(stage.module, None);
                }
                for layout in resource.descriptor_layouts {
                    self.device.destroy_descriptor_set_layout(layout, None);
                }
            }
        }
    }
}

/// Final layout after a host-side write. Sampling wins over attachment use so a
/// texture created for both paths can be read by a shader.
fn descriptor_type(kind: super::super::DescriptorKind) -> vk::DescriptorType {
    match kind {
        super::super::DescriptorKind::CombinedImageSampler => {
            vk::DescriptorType::COMBINED_IMAGE_SAMPLER
        }
        super::super::DescriptorKind::Sampler => vk::DescriptorType::SAMPLER,
        super::super::DescriptorKind::SampledImage => vk::DescriptorType::SAMPLED_IMAGE,
        super::super::DescriptorKind::UniformBuffer => vk::DescriptorType::UNIFORM_BUFFER,
        super::super::DescriptorKind::StorageBuffer => vk::DescriptorType::STORAGE_BUFFER,
    }
}

fn texture_final_layout(
    usage: TextureUsage,
) -> (vk::ImageLayout, vk::PipelineStageFlags, vk::AccessFlags) {
    if usage.contains(TextureUsage::SAMPLING) {
        (
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::AccessFlags::SHADER_READ,
        )
    } else if usage.contains(TextureUsage::COLOR_ATTACHMENT) {
        (
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
        )
    } else {
        (
            vk::ImageLayout::GENERAL,
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE,
        )
    }
}

fn let_stage(layout: vk::ImageLayout) -> vk::PipelineStageFlags {
    match layout {
        vk::ImageLayout::UNDEFINED => vk::PipelineStageFlags::TOP_OF_PIPE,
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => {
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
        }
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => vk::PipelineStageFlags::FRAGMENT_SHADER,
        vk::ImageLayout::GENERAL => vk::PipelineStageFlags::ALL_COMMANDS,
        _ => vk::PipelineStageFlags::TRANSFER,
    }
}

fn let_access(layout: vk::ImageLayout) -> vk::AccessFlags {
    match layout {
        vk::ImageLayout::UNDEFINED => vk::AccessFlags::empty(),
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => vk::AccessFlags::SHADER_READ,
        vk::ImageLayout::GENERAL => vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE,
        _ => vk::AccessFlags::TRANSFER_WRITE,
    }
}

#[allow(clippy::too_many_arguments)]
fn transition_image(
    device: &ash::Device,
    command: vk::CommandBuffer,
    image: vk::Image,
    old_layout: vk::ImageLayout,
    new_layout: vk::ImageLayout,
    src_stage: vk::PipelineStageFlags,
    src_access: vk::AccessFlags,
    dst_stage: vk::PipelineStageFlags,
    dst_access: vk::AccessFlags,
    range: vk::ImageSubresourceRange,
) {
    let barrier = vk::ImageMemoryBarrier::default()
        .src_access_mask(src_access)
        .dst_access_mask(dst_access)
        .old_layout(old_layout)
        .new_layout(new_layout)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(range);
    // SAFETY: the image is live and the caller validated the subresource range.
    unsafe {
        device.cmd_pipeline_barrier(
            command,
            src_stage,
            dst_stage,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier],
        );
    }
}

fn depth_aspect(format: super::super::types::DataFormat) -> vk::ImageAspectFlags {
    if matches!(format, super::super::types::DataFormat::D24UnormS8Uint) {
        vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
    } else {
        vk::ImageAspectFlags::DEPTH
    }
}
