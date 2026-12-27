//! Bodot's platform driver layer.
//!
//! This is the Rust boundary to the GPU. The first backend is Vulkan
//! (`rendering_device::vulkan`), mirroring the role of
//! `drivers/vulkan/` in Godot 4.8. A GLES3 backend will implement the same
//! [`rendering_device::RenderingBackend`] trait for older Android GPUs.
//!
//! The layer owns native handles and command submission. Scene and server
//! code above it deals in [`rendering_device::BufferId`] and
//! [`rendering_device::TextureId`], never in `ash` types.

pub mod rendering_device;

pub use rendering_device::{
    BufferId, BufferMemory, BufferUsage, ClearColor, CullMode, DataFormat, DeviceError, DeviceInfo,
    MemoryStats, PipelineDescriptor, PipelineId, Primitive, RenderingDevice, ShaderId, ShaderStage,
    ShaderStageCode, TextureFormat, TextureId, TextureUsage, VertexAttribute, VertexFormat,
};
