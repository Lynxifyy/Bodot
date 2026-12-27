//! Hardware rendering device boundary.
//!
//! Upstream `servers/rendering/rendering_device.*` owns RID tables, draw lists
//! and resource lifetime, then forwards raw commands to a
//! `RenderingDeviceDriver`. Bodot keeps the same split: this module is the
//! public, backend-neutral device, and `vulkan` is the first driver.
//!
//! The immediate API here is deliberately smaller than upstream's draw-list
//! API. It exists so the Vulkan path can be exercised end to end before the
//! scene renderer needs multi-pass, descriptor and compute support. New
//! operations are added only with a test.

mod spirv;
mod types;
mod vulkan;

pub use types::{
    BufferId, BufferMemory, BufferUsage, ClearColor, CompareOp, CullMode, DataFormat, DepthState,
    DescriptorBinding, DescriptorKind, DescriptorSetLayout, DeviceError, DeviceInfo, FrontFace,
    MemoryStats, PipelineDescriptor, PipelineId, Primitive, SamplerBorderColor, SamplerFilter,
    SamplerId, SamplerRepeatMode, SamplerState, ShaderId, ShaderStage, ShaderStageCode,
    TextureFormat, TextureId, TextureUsage, UniformBinding, UniformSetId, UniformValue,
    VertexAttribute, VertexFormat,
};

use std::result::Result;

use vulkan::VulkanDevice;

pub type DeviceResult<T> = Result<T, DeviceError>;

/// Operations every graphics driver must provide. The trait keeps the Vulkan
/// backend replaceable by a GLES3 compatibility backend on older Android GPUs.
pub trait RenderingBackend: Send {
    fn driver_name(&self) -> &'static str;
    fn device_info(&self) -> &DeviceInfo;
    fn memory_usage(&self) -> MemoryStats;

    fn create_buffer(
        &mut self,
        size: u64,
        usage: BufferUsage,
        memory: BufferMemory,
    ) -> DeviceResult<BufferId>;
    fn update_buffer(&mut self, buffer: BufferId, offset: u64, data: &[u8]) -> DeviceResult<()>;
    fn read_buffer(&mut self, buffer: BufferId, offset: u64, size: u64) -> DeviceResult<Vec<u8>>;
    fn clear_buffer(&mut self, buffer: BufferId, offset: u64, size: u64) -> DeviceResult<()>;
    fn copy_buffer(
        &mut self,
        src: BufferId,
        dst: BufferId,
        src_offset: u64,
        dst_offset: u64,
        size: u64,
    ) -> DeviceResult<()>;
    fn free_buffer(&mut self, buffer: BufferId);

    fn create_texture(&mut self, format: TextureFormat) -> DeviceResult<TextureId>;
    fn create_texture_with_data(
        &mut self,
        format: TextureFormat,
        data: &[Vec<u8>],
    ) -> DeviceResult<TextureId>;
    fn update_texture(&mut self, texture: TextureId, layer: u32, data: &[u8]) -> DeviceResult<()>;
    fn clear_texture(
        &mut self,
        texture: TextureId,
        color: ClearColor,
        base_mipmap: u32,
        mipmap_count: u32,
        base_layer: u32,
        layer_count: u32,
    ) -> DeviceResult<()>;
    fn texture_data(&mut self, texture: TextureId, layer: u32) -> DeviceResult<Vec<u8>>;
    fn free_texture(&mut self, texture: TextureId);

    fn create_shader(&mut self, stages: &[ShaderStageCode]) -> DeviceResult<ShaderId>;
    fn free_shader(&mut self, shader: ShaderId);

    fn create_pipeline(&mut self, descriptor: &PipelineDescriptor) -> DeviceResult<PipelineId>;
    fn free_pipeline(&mut self, pipeline: PipelineId);

    fn create_sampler(&mut self, state: SamplerState) -> DeviceResult<SamplerId>;
    fn free_sampler(&mut self, sampler: SamplerId);
    fn shader_descriptor_sets(&self, shader: ShaderId) -> DeviceResult<Vec<DescriptorSetLayout>>;
    fn create_uniform_set(
        &mut self,
        shader: ShaderId,
        set: u32,
        bindings: &[UniformBinding],
    ) -> DeviceResult<UniformSetId>;
    fn free_uniform_set(&mut self, set: UniformSetId);
    fn bind_uniform_set(
        &mut self,
        pipeline: PipelineId,
        set: UniformSetId,
        first_set: u32,
    ) -> DeviceResult<()>;

    fn depth_format(&self) -> DataFormat;
    fn begin_render_pass(
        &mut self,
        texture: TextureId,
        depth: Option<TextureId>,
        depth_clear: f32,
        clear: ClearColor,
    ) -> DeviceResult<()>;
    fn bind_pipeline(&mut self, pipeline: PipelineId) -> DeviceResult<()>;
    fn bind_vertex_buffer(&mut self, buffer: BufferId) -> DeviceResult<()>;
    fn bind_index_buffer(&mut self, buffer: BufferId) -> DeviceResult<()>;
    fn draw(&mut self, vertex_count: u32) -> DeviceResult<()>;
    fn draw_range(&mut self, first_vertex: u32, vertex_count: u32) -> DeviceResult<()>;
    fn draw_indexed(
        &mut self,
        index_count: u32,
        first_index: u32,
        vertex_offset: i32,
    ) -> DeviceResult<()>;
    fn end_render_pass(&mut self) -> DeviceResult<()>;
    fn submit(&mut self) -> DeviceResult<()>;

    /// Drops a partially recorded frame. Backends without deferred recording
    /// can use the default no-op.
    fn discard_frame(&mut self) {}

    /// Number of live driver resources; used by tests to prove teardown.
    fn allocation_count(&self) -> usize;
}

/// A backend-neutral rendering device.
pub struct RenderingDevice {
    backend: Box<dyn RenderingBackend>,
}

impl RenderingDevice {
    /// Opens the default hardware backend. Vulkan is the only backend today;
    /// GLES3 will be selected here on devices without Vulkan.
    pub fn new() -> DeviceResult<Self> {
        Ok(Self {
            backend: Box::new(VulkanDevice::new()?),
        })
    }

    pub fn driver_name(&self) -> &'static str {
        self.backend.driver_name()
    }

    pub fn device_info(&self) -> &DeviceInfo {
        self.backend.device_info()
    }

    pub fn memory_usage(&self) -> MemoryStats {
        self.backend.memory_usage()
    }

    pub fn create_buffer(
        &mut self,
        size: u64,
        usage: BufferUsage,
        memory: BufferMemory,
    ) -> DeviceResult<BufferId> {
        self.backend.create_buffer(size, usage, memory)
    }

    pub fn create_buffer_with_data(
        &mut self,
        size: u64,
        data: &[u8],
        usage: BufferUsage,
        memory: BufferMemory,
    ) -> DeviceResult<BufferId> {
        if data.len() as u64 > size {
            return Err(DeviceError::InvalidArgument(format!(
                "buffer data is {} bytes, buffer is {size} bytes",
                data.len()
            )));
        }
        let buffer = self.backend.create_buffer(size, usage, memory)?;
        if let Err(error) = self.backend.update_buffer(buffer, 0, data) {
            self.backend.free_buffer(buffer);
            return Err(error);
        }
        Ok(buffer)
    }

    pub fn update_buffer(
        &mut self,
        buffer: BufferId,
        offset: u64,
        data: &[u8],
    ) -> DeviceResult<()> {
        self.backend.update_buffer(buffer, offset, data)
    }

    pub fn read_buffer(
        &mut self,
        buffer: BufferId,
        offset: u64,
        size: u64,
    ) -> DeviceResult<Vec<u8>> {
        self.backend.read_buffer(buffer, offset, size)
    }

    pub fn clear_buffer(&mut self, buffer: BufferId, offset: u64, size: u64) -> DeviceResult<()> {
        self.backend.clear_buffer(buffer, offset, size)
    }

    pub fn copy_buffer(
        &mut self,
        src: BufferId,
        dst: BufferId,
        src_offset: u64,
        dst_offset: u64,
        size: u64,
    ) -> DeviceResult<()> {
        self.backend
            .copy_buffer(src, dst, src_offset, dst_offset, size)
    }

    pub fn free_buffer(&mut self, buffer: BufferId) {
        self.backend.free_buffer(buffer);
    }

    pub fn create_texture(&mut self, format: TextureFormat) -> DeviceResult<TextureId> {
        self.backend.create_texture(format)
    }

    pub fn create_texture_with_data(
        &mut self,
        format: TextureFormat,
        data: &[Vec<u8>],
    ) -> DeviceResult<TextureId> {
        self.backend.create_texture_with_data(format, data)
    }

    pub fn update_texture(
        &mut self,
        texture: TextureId,
        layer: u32,
        data: &[u8],
    ) -> DeviceResult<()> {
        self.backend.update_texture(texture, layer, data)
    }

    pub fn clear_texture(
        &mut self,
        texture: TextureId,
        color: ClearColor,
        base_mipmap: u32,
        mipmap_count: u32,
        base_layer: u32,
        layer_count: u32,
    ) -> DeviceResult<()> {
        self.backend.clear_texture(
            texture,
            color,
            base_mipmap,
            mipmap_count,
            base_layer,
            layer_count,
        )
    }

    pub fn texture_data(&mut self, texture: TextureId, layer: u32) -> DeviceResult<Vec<u8>> {
        self.backend.texture_data(texture, layer)
    }

    pub fn free_texture(&mut self, texture: TextureId) {
        self.backend.free_texture(texture);
    }

    pub fn create_shader(&mut self, stages: &[ShaderStageCode]) -> DeviceResult<ShaderId> {
        self.backend.create_shader(stages)
    }

    pub fn free_shader(&mut self, shader: ShaderId) {
        self.backend.free_shader(shader);
    }

    pub fn create_pipeline(&mut self, descriptor: &PipelineDescriptor) -> DeviceResult<PipelineId> {
        self.backend.create_pipeline(descriptor)
    }

    pub fn free_pipeline(&mut self, pipeline: PipelineId) {
        self.backend.free_pipeline(pipeline);
    }

    pub fn create_sampler(&mut self, state: SamplerState) -> DeviceResult<SamplerId> {
        self.backend.create_sampler(state)
    }

    pub fn free_sampler(&mut self, sampler: SamplerId) {
        self.backend.free_sampler(sampler);
    }

    pub fn shader_descriptor_sets(
        &self,
        shader: ShaderId,
    ) -> DeviceResult<Vec<DescriptorSetLayout>> {
        self.backend.shader_descriptor_sets(shader)
    }

    pub fn create_uniform_set(
        &mut self,
        shader: ShaderId,
        set: u32,
        bindings: &[UniformBinding],
    ) -> DeviceResult<UniformSetId> {
        self.backend.create_uniform_set(shader, set, bindings)
    }

    pub fn free_uniform_set(&mut self, set: UniformSetId) {
        self.backend.free_uniform_set(set);
    }

    pub fn bind_uniform_set(
        &mut self,
        pipeline: PipelineId,
        set: UniformSetId,
        first_set: u32,
    ) -> DeviceResult<()> {
        self.backend.bind_uniform_set(pipeline, set, first_set)
    }

    pub fn depth_format(&self) -> DataFormat {
        self.backend.depth_format()
    }

    pub fn begin_render_pass(
        &mut self,
        texture: TextureId,
        depth: Option<TextureId>,
        depth_clear: f32,
        clear: ClearColor,
    ) -> DeviceResult<()> {
        self.backend
            .begin_render_pass(texture, depth, depth_clear, clear)
    }

    pub fn bind_pipeline(&mut self, pipeline: PipelineId) -> DeviceResult<()> {
        self.backend.bind_pipeline(pipeline)
    }

    pub fn bind_vertex_buffer(&mut self, buffer: BufferId) -> DeviceResult<()> {
        self.backend.bind_vertex_buffer(buffer)
    }

    pub fn bind_index_buffer(&mut self, buffer: BufferId) -> DeviceResult<()> {
        self.backend.bind_index_buffer(buffer)
    }

    pub fn draw(&mut self, vertex_count: u32) -> DeviceResult<()> {
        self.backend.draw(vertex_count)
    }

    pub fn draw_range(&mut self, first_vertex: u32, vertex_count: u32) -> DeviceResult<()> {
        self.backend.draw_range(first_vertex, vertex_count)
    }

    pub fn draw_indexed(
        &mut self,
        index_count: u32,
        first_index: u32,
        vertex_offset: i32,
    ) -> DeviceResult<()> {
        self.backend
            .draw_indexed(index_count, first_index, vertex_offset)
    }

    pub fn allocation_count(&self) -> usize {
        self.backend.allocation_count()
    }

    pub fn end_render_pass(&mut self) -> DeviceResult<()> {
        self.backend.end_render_pass()
    }

    pub fn submit(&mut self) -> DeviceResult<()> {
        self.backend.submit()
    }

    /// Discards a failed frame so the next pass starts from a clean command
    /// buffer. Resource handles stay owned by the caller.
    pub fn discard_frame(&mut self) {
        self.backend.discard_frame();
    }
}
