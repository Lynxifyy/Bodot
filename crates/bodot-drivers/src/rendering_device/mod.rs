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

mod types;
mod vulkan;

pub use types::{
    BufferId, BufferMemory, BufferUsage, ClearColor, CullMode, DataFormat, DeviceError, DeviceInfo,
    MemoryStats, PipelineDescriptor, PipelineId, Primitive, ShaderId, ShaderStage, ShaderStageCode,
    TextureFormat, TextureId, TextureUsage, VertexAttribute, VertexFormat,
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

    fn begin_render_pass(&mut self, texture: TextureId, clear: ClearColor) -> DeviceResult<()>;
    fn bind_pipeline(&mut self, pipeline: PipelineId) -> DeviceResult<()>;
    fn bind_vertex_buffer(&mut self, buffer: BufferId) -> DeviceResult<()>;
    fn draw(&mut self, vertex_count: u32) -> DeviceResult<()>;
    fn end_render_pass(&mut self) -> DeviceResult<()>;
    fn submit(&mut self) -> DeviceResult<()>;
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

    pub fn begin_render_pass(&mut self, texture: TextureId, clear: ClearColor) -> DeviceResult<()> {
        self.backend.begin_render_pass(texture, clear)
    }

    pub fn bind_pipeline(&mut self, pipeline: PipelineId) -> DeviceResult<()> {
        self.backend.bind_pipeline(pipeline)
    }

    pub fn bind_vertex_buffer(&mut self, buffer: BufferId) -> DeviceResult<()> {
        self.backend.bind_vertex_buffer(buffer)
    }

    pub fn draw(&mut self, vertex_count: u32) -> DeviceResult<()> {
        self.backend.draw(vertex_count)
    }

    pub fn end_render_pass(&mut self) -> DeviceResult<()> {
        self.backend.end_render_pass()
    }

    pub fn submit(&mut self) -> DeviceResult<()> {
        self.backend.submit()
    }
}
