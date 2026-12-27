//! Graphics pipeline and render-pass recording for the Vulkan backend.

use ash::vk;

use super::super::types::{
    ClearColor, CompareOp, CullMode, DataFormat, DeviceError, FrontFace, PipelineDescriptor,
    PipelineId, Primitive, TextureId, TextureUsage, VertexFormat,
};
use super::super::DeviceResult;
use super::{texture_format, PipelineResource, VulkanDevice};

impl VulkanDevice {
    pub(super) fn render_pass_for(
        &mut self,
        color_format: DataFormat,
        depth_format: Option<DataFormat>,
    ) -> DeviceResult<vk::RenderPass> {
        if let Some(render_pass) = self.render_passes.get(&(color_format, depth_format)) {
            return Ok(*render_pass);
        }
        let color_attachment = vk::AttachmentDescription::default()
            .format(texture_format(color_format))
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        let depth_attachment = depth_format.map(|format| {
            vk::AttachmentDescription::default()
                .format(texture_format(format))
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .stencil_load_op(vk::AttachmentLoadOp::CLEAR)
                .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
        });
        let mut attachments = vec![color_attachment];
        if let Some(depth) = depth_attachment {
            attachments.push(depth);
        }
        let color_reference = vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        let color_references = [color_reference];
        let depth_reference = depth_format.map(|_| {
            vk::AttachmentReference::default()
                .attachment(1)
                .layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
        });
        let mut subpass = vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&color_references);
        if let Some(reference) = depth_reference.as_ref() {
            subpass = subpass.depth_stencil_attachment(reference);
        }
        let mut dependency = vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                    | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS,
            )
            .dst_stage_mask(
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                    | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
            )
            .dst_access_mask(
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            );
        if depth_format.is_some() {
            dependency = dependency.src_access_mask(
                vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            );
        }
        let info = vk::RenderPassCreateInfo::default()
            .attachments(&attachments)
            .subpasses(std::slice::from_ref(&subpass))
            .dependencies(std::slice::from_ref(&dependency));
        // SAFETY: the device is live and every referenced array outlives the call.
        let render_pass = unsafe { self.device.create_render_pass(&info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateRenderPass", error))?;
        self.render_passes
            .insert((color_format, depth_format), render_pass);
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
        let depth_format = descriptor.depth.map(|depth| depth.format);
        let render_pass = self.render_pass_for(descriptor.color_format, depth_format)?;
        let shader = self.shader(descriptor.shader)?;
        let set_layouts = shader.descriptor_layouts.clone();
        let layout_info = vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts);
        // SAFETY: the device is live and every descriptor set layout belongs to
        // a live shader.
        let layout = unsafe { self.device.create_pipeline_layout(&layout_info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreatePipelineLayout", error))?;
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
            .front_face(match descriptor.front_face {
                FrontFace::Clockwise => vk::FrontFace::CLOCKWISE,
                FrontFace::CounterClockwise => vk::FrontFace::COUNTER_CLOCKWISE,
            })
            .depth_bias_enable(false)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let depth_state = descriptor.depth;
        let depth_stencil = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(depth_state.is_some_and(|state| state.test))
            .depth_write_enable(depth_state.is_some_and(|state| state.write))
            .depth_compare_op(
                depth_state.map_or(vk::CompareOp::ALWAYS, |state| compare_op(state.compare)),
            )
            .depth_bounds_test_enable(false)
            .stencil_test_enable(false);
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
            .depth_stencil_state(&depth_stencil)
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
        depth: Option<TextureId>,
        depth_clear: f32,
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
        let color_format = resource.format.format;
        let color_view = resource.view;
        let color_width = resource.format.width;
        let color_height = resource.format.height;

        let (render_pass, framebuffer, transient) = if let Some(depth) = depth {
            let depth_resource = self.texture(depth)?;
            if !depth_resource
                .format
                .usage
                .contains(TextureUsage::DEPTH_STENCIL_ATTACHMENT)
            {
                return Err(DeviceError::InvalidArgument(
                    "depth texture needs TextureUsage::DEPTH_STENCIL_ATTACHMENT".to_string(),
                ));
            }
            if !depth_resource.format.format.is_depth() {
                return Err(DeviceError::InvalidArgument(
                    "depth attachment must use a depth format".to_string(),
                ));
            }
            if depth_resource.format.width != color_width
                || depth_resource.format.height != color_height
            {
                return Err(DeviceError::InvalidArgument(
                    "color and depth attachments must have the same size".to_string(),
                ));
            }
            let depth_format = depth_resource.format.format;
            let depth_view = depth_resource.view;
            let render_pass = self.render_pass_for(color_format, Some(depth_format))?;
            let attachments = [color_view, depth_view];
            let info = vk::FramebufferCreateInfo::default()
                .render_pass(render_pass)
                .attachments(&attachments)
                .width(extent.width)
                .height(extent.height)
                .layers(1);
            // SAFETY: both views are live and belong to this device.
            let framebuffer = unsafe { self.device.create_framebuffer(&info, None) }
                .map_err(|error| DeviceError::vulkan("vkCreateFramebuffer", error))?;
            (render_pass, framebuffer, true)
        } else {
            let render_pass = self.render_pass_for(color_format, None)?;
            (render_pass, framebuffer, false)
        };

        // SAFETY: the command buffer is not pending; it was allocated from this
        // device's pool and is reset before every pass.
        unsafe {
            self.device
                .reset_command_buffer(self.command, vk::CommandBufferResetFlags::empty())
                .map_err(|error| DeviceError::vulkan("vkResetCommandBuffer", error))?;
        }
        self.begin_one_shot(self.command)?;
        let render_area = vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent,
        };
        let mut clear_values = vec![vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [clear.r, clear.g, clear.b, clear.a],
            },
        }];
        if depth.is_some() {
            clear_values.push(vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: depth_clear,
                    stencil: 0,
                },
            });
        }
        let begin_info = vk::RenderPassBeginInfo::default()
            .render_pass(render_pass)
            .framebuffer(framebuffer)
            .render_area(render_area)
            .clear_values(&clear_values);
        // SAFETY: the framebuffer and render pass are live; the clear values and
        // area are valid for the attachments.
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
        self.active_depth = depth;
        self.active_framebuffer = transient.then_some(framebuffer);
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

    pub(super) fn bind_index_buffer_impl(
        &mut self,
        buffer: super::super::BufferId,
    ) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "bind_index_buffer requires an active render pass".to_string(),
            ));
        }
        let resource = self.buffer(buffer)?;
        if !resource.usage.contains(super::super::BufferUsage::INDEX) {
            return Err(DeviceError::InvalidArgument(
                "buffer is missing BufferUsage::INDEX".to_string(),
            ));
        }
        let handle = resource.buffer;
        // SAFETY: the buffer is live and bound at offset zero. Mesh arrays use
        // 32-bit indices, matching `index_buffer_create` without a 16-bit path.
        unsafe {
            self.device
                .cmd_bind_index_buffer(self.command, handle, 0, vk::IndexType::UINT32);
        }
        Ok(())
    }

    pub(super) fn draw_impl(&mut self, vertex_count: u32, first_vertex: u32) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "draw requires an active render pass".to_string(),
            ));
        }
        if vertex_count > 0 {
            // SAFETY: commands are recorded inside the active render pass.
            unsafe {
                self.device
                    .cmd_draw(self.command, vertex_count, 1, first_vertex, 0);
            }
        }
        Ok(())
    }

    pub(super) fn draw_indexed_impl(
        &mut self,
        index_count: u32,
        first_index: u32,
        vertex_offset: i32,
    ) -> DeviceResult<()> {
        if !self.command_recording {
            return Err(DeviceError::InvalidArgument(
                "draw_indexed requires an active render pass".to_string(),
            ));
        }
        if index_count > 0 {
            // SAFETY: commands are recorded inside the active render pass.
            unsafe {
                self.device.cmd_draw_indexed(
                    self.command,
                    index_count,
                    1,
                    first_index,
                    vertex_offset,
                    0,
                );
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
        if let Some(depth) = self.active_depth.take() {
            self.texture_mut(depth)?.layout = vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL;
        }
        Ok(())
    }

    pub(super) fn discard_frame_impl(&mut self) {
        if self.command_recording || self.command_recorded {
            // SAFETY: resetting a recording or executable command buffer is
            // allowed; its recorded commands are discarded without submission.
            unsafe {
                let _ = self
                    .device
                    .reset_command_buffer(self.command, vk::CommandBufferResetFlags::empty());
            }
            self.command_recording = false;
            self.command_recorded = false;
            self.active_texture = None;
            self.active_depth = None;
        }
        if let Some(framebuffer) = self.active_framebuffer.take() {
            // SAFETY: the submission was dropped, so the transient framebuffer
            // is no longer referenced.
            unsafe { self.device.destroy_framebuffer(framebuffer, None) };
        }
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
        if let Some(framebuffer) = self.active_framebuffer.take() {
            // SAFETY: the submission has completed and the framebuffer was
            // created for this pass only.
            unsafe { self.device.destroy_framebuffer(framebuffer, None) };
        }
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

fn compare_op(operator: CompareOp) -> vk::CompareOp {
    match operator {
        CompareOp::Never => vk::CompareOp::NEVER,
        CompareOp::Less => vk::CompareOp::LESS,
        CompareOp::Equal => vk::CompareOp::EQUAL,
        CompareOp::LessOrEqual => vk::CompareOp::LESS_OR_EQUAL,
        CompareOp::Greater => vk::CompareOp::GREATER,
        CompareOp::NotEqual => vk::CompareOp::NOT_EQUAL,
        CompareOp::GreaterOrEqual => vk::CompareOp::GREATER_OR_EQUAL,
        CompareOp::Always => vk::CompareOp::ALWAYS,
    }
}
