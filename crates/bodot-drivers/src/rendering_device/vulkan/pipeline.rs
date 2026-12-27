//! Graphics pipeline and render-pass recording for the Vulkan backend.

use ash::vk;

use super::super::types::{
    ClearColor, CullMode, DataFormat, DeviceError, PipelineDescriptor, PipelineId, Primitive,
    TextureId, TextureUsage, VertexFormat,
};
use super::super::DeviceResult;
use super::{texture_format, PipelineResource, VulkanDevice};

impl VulkanDevice {
    pub(super) fn render_pass_for(&mut self, format: DataFormat) -> DeviceResult<vk::RenderPass> {
        if let Some(render_pass) = self.render_passes.get(&format) {
            return Ok(*render_pass);
        }
        let attachment = vk::AttachmentDescription::default()
            .format(texture_format(format))
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        let attachments = [attachment];
        let color_attachment = vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        let color_attachments = [color_attachment];
        let subpass = vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&color_attachments);
        let dependency = vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);
        let info = vk::RenderPassCreateInfo::default()
            .attachments(&attachments)
            .subpasses(std::slice::from_ref(&subpass))
            .dependencies(std::slice::from_ref(&dependency));
        // SAFETY: the device is live and every referenced array outlives the call.
        let render_pass = unsafe { self.device.create_render_pass(&info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateRenderPass", error))?;
        self.render_passes.insert(format, render_pass);
        Ok(render_pass)
    }

    pub(super) fn create_pipeline_impl(
        &mut self,
        descriptor: &PipelineDescriptor,
    ) -> DeviceResult<PipelineId> {
        if !self.shaders.contains_key(&descriptor.shader) {
            return Err(DeviceError::InvalidResource {
                kind: "shader",
                id: descriptor.shader.0,
            });
        }
        let render_pass = self.render_pass_for(descriptor.color_format)?;
        let layout_info = vk::PipelineLayoutCreateInfo::default();
        // SAFETY: the device is live and an empty layout is valid.
        let layout = unsafe { self.device.create_pipeline_layout(&layout_info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreatePipelineLayout", error))?;

        let shader = match self.shader(descriptor.shader) {
            Ok(shader) => shader,
            Err(error) => {
                unsafe { self.device.destroy_pipeline_layout(layout, None) };
                return Err(error);
            }
        };
        let stage_infos: Vec<_> = shader
            .stages
            .iter()
            .map(|stage| {
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(stage.stage)
                    .module(stage.module)
                    .name(&stage.entry)
            })
            .collect();

        let binding = vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(descriptor.vertex_stride)
            .input_rate(vk::VertexInputRate::VERTEX);
        let bindings = if descriptor.vertex_stride == 0 {
            Vec::new()
        } else {
            vec![binding]
        };
        let attributes: Vec<_> = if descriptor.vertex_stride == 0 {
            Vec::new()
        } else {
            descriptor
                .vertex_attributes
                .iter()
                .map(|attribute| {
                    vk::VertexInputAttributeDescription::default()
                        .location(attribute.location)
                        .binding(0)
                        .format(vertex_format(attribute.format))
                        .offset(attribute.offset)
                })
                .collect()
        };
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(
            match descriptor.primitive {
                Primitive::Points => vk::PrimitiveTopology::POINT_LIST,
                Primitive::Lines => vk::PrimitiveTopology::LINE_LIST,
                Primitive::LineStrip => vk::PrimitiveTopology::LINE_STRIP,
                Primitive::Triangles => vk::PrimitiveTopology::TRIANGLE_LIST,
                Primitive::TriangleStrip => vk::PrimitiveTopology::TRIANGLE_STRIP,
            },
        );
        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let rasterization = vk::PipelineRasterizationStateCreateInfo::default()
            .depth_clamp_enable(false)
            .rasterizer_discard_enable(false)
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(match descriptor.cull_mode {
                CullMode::Disabled => vk::CullModeFlags::NONE,
                CullMode::Front => vk::CullModeFlags::FRONT,
                CullMode::Back => vk::CullModeFlags::BACK,
            })
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .depth_bias_enable(false)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blend_attachment = vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(descriptor.blend)
            .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA);
        let blend_attachments = [blend_attachment];
        let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .logic_op_enable(false)
            .attachments(&blend_attachments);
        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
        let pipeline_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stage_infos)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport_state)
            .rasterization_state(&rasterization)
            .multisample_state(&multisample)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .render_pass(render_pass)
            .subpass(0);
        let pipeline_infos = [pipeline_info];
        // SAFETY: all shader modules and state arrays outlive the call. The
        // pipeline cache is the null cache, which Vulkan permits.
        let pipelines = unsafe {
            self.device
                .create_graphics_pipelines(vk::PipelineCache::null(), &pipeline_infos, None)
        };
        let pipeline = match pipelines {
            Ok(mut pipelines) if !pipelines.is_empty() => pipelines.remove(0),
            Ok(_) => {
                unsafe { self.device.destroy_pipeline_layout(layout, None) };
                return Err(DeviceError::NoVulkanDevice(
                    "vkCreateGraphicsPipelines returned no pipeline".to_string(),
                ));
            }
            Err((_, error)) => {
                unsafe { self.device.destroy_pipeline_layout(layout, None) };
                return Err(DeviceError::vulkan("vkCreateGraphicsPipelines", error));
            }
        };
        let id = PipelineId(self.allocate_id());
        self.pipelines
            .insert(id, PipelineResource { pipeline, layout });
        Ok(id)
    }

    pub(super) fn free_pipeline_impl(&mut self, pipeline: PipelineId) {
        if let Some(resource) = self.pipelines.remove(&pipeline) {
            // SAFETY: both handles were created by this device and no command
            // buffer is recording a reference to them.
            unsafe {
                self.device.destroy_pipeline(resource.pipeline, None);
                self.device.destroy_pipeline_layout(resource.layout, None);
            }
        }
    }

    pub(super) fn begin_render_pass_impl(
        &mut self,
        texture: TextureId,
        clear: ClearColor,
    ) -> DeviceResult<()> {
        if self.command_recording || self.command_recorded {
            return Err(DeviceError::InvalidArgument(
                "a draw pass is already being recorded".to_string(),
            ));
        }
        let resource = self.texture(texture)?;
        if !resource
            .format
            .usage
            .contains(TextureUsage::COLOR_ATTACHMENT)
        {
            return Err(DeviceError::InvalidArgument(
                "texture needs TextureUsage::COLOR_ATTACHMENT".to_string(),
            ));
        }
        let framebuffer = resource.framebuffer.ok_or_else(|| {
            DeviceError::InvalidArgument("texture has no framebuffer".to_string())
        })?;
        let extent = vk::Extent2D {
            width: resource.format.width,
            height: resource.format.height,
        };
        let format = resource.format.format;

        // SAFETY: the command buffer is not pending; it was allocated from this
        // device's pool and is reset before every pass.
        unsafe {
            self.device
                .reset_command_buffer(self.command, vk::CommandBufferResetFlags::empty())
                .map_err(|error| DeviceError::vulkan("vkResetCommandBuffer", error))?;
        }
        self.begin_one_shot(self.command)?;
        let render_pass = self.render_pass_for(format)?;
        let render_area = vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent,
        };
        let clear_value = vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [clear.r, clear.g, clear.b, clear.a],
            },
        };
        let clear_values = [clear_value];
        let begin_info = vk::RenderPassBeginInfo::default()
            .render_pass(render_pass)
            .framebuffer(framebuffer)
            .render_area(render_area)
            .clear_values(&clear_values);
        // SAFETY: the framebuffer and render pass are live; the clear value and
        // area are valid for the attachment.
        unsafe {
            self.device.cmd_begin_render_pass(
                self.command,
                &begin_info,
                vk::SubpassContents::INLINE,
            );
            self.device.cmd_set_viewport(
                self.command,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: extent.width as f32,
                    height: extent.height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            self.device.cmd_set_scissor(self.command, 0, &[render_area]);
        }
        self.command_recording = true;
        self.active_texture = Some(texture);
        Ok(())
    }

    pub(super) fn bind_pipeline_impl(&mut self, pipeline: PipelineId) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "bind_pipeline requires an active render pass".to_string(),
            ));
        }
        let handle = self.pipeline(pipeline)?.pipeline;
        // SAFETY: the pipeline is live and the command buffer is recording.
        unsafe {
            self.device
                .cmd_bind_pipeline(self.command, vk::PipelineBindPoint::GRAPHICS, handle);
        }
        Ok(())
    }

    pub(super) fn bind_vertex_buffer_impl(
        &mut self,
        buffer: super::super::BufferId,
    ) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "bind_vertex_buffer requires an active render pass".to_string(),
            ));
        }
        let resource = self.buffer(buffer)?;
        if !resource.usage.contains(super::super::BufferUsage::VERTEX) {
            return Err(DeviceError::InvalidArgument(
                "buffer is missing BufferUsage::VERTEX".to_string(),
            ));
        }
        let handle = resource.buffer;
        // SAFETY: the buffer is live and bound at offset zero.
        unsafe {
            self.device
                .cmd_bind_vertex_buffers(self.command, 0, &[handle], &[0]);
        }
        Ok(())
    }

    pub(super) fn draw_impl(&mut self, vertex_count: u32) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "draw requires an active render pass".to_string(),
            ));
        }
        if vertex_count > 0 {
            // SAFETY: commands are recorded inside the active render pass.
            unsafe {
                self.device.cmd_draw(self.command, vertex_count, 1, 0, 0);
            }
        }
        Ok(())
    }

    pub(super) fn end_render_pass_impl(&mut self) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "end_render_pass without an active pass".to_string(),
            ));
        }
        // SAFETY: the command buffer is recording and a render pass is active.
        unsafe {
            self.device.cmd_end_render_pass(self.command);
        }
        self.command_recording = false;
        self.command_recorded = true;
        if let Some(texture) = self.active_texture.take() {
            self.texture_mut(texture)?.layout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
        }
        Ok(())
    }

    pub(super) fn submit_impl(&mut self) -> DeviceResult<()> {
        if self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "end_render_pass before submit".to_string(),
            ));
        }
        if !self.command_recorded {
            return Err(DeviceError::InvalidArgument(
                "there is no recorded draw pass to submit".to_string(),
            ));
        }
        // SAFETY: the command buffer has ended and is not pending.
        unsafe {
            self.device
                .end_command_buffer(self.command)
                .map_err(|error| DeviceError::vulkan("vkEndCommandBuffer", error))?;
        }
        self.submit_and_wait(self.command)?;
        self.command_recorded = false;
        Ok(())
    }
}

fn vertex_format(format: VertexFormat) -> vk::Format {
    match format {
        VertexFormat::Float2 => vk::Format::R32G32_SFLOAT,
        VertexFormat::Float3 => vk::Format::R32G32B32_SFLOAT,
        VertexFormat::Float4 => vk::Format::R32G32B32A32_SFLOAT,
        VertexFormat::Unorm8x4 => vk::Format::R8G8B8A8_UNORM,
        VertexFormat::Uint32 => vk::Format::R32_UINT,
    }
}
