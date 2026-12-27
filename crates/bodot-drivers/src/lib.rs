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
    BufferId, BufferMemory, BufferUsage, ClearColor, CompareOp, CullMode, DataFormat, DepthState,
    DescriptorBinding, DescriptorKind, DescriptorSetLayout, DeviceError, DeviceInfo, FrontFace,
    MemoryStats, PipelineDescriptor, PipelineId, Primitive, RenderingDevice, SamplerBorderColor,
    SamplerFilter, SamplerId, SamplerRepeatMode, SamplerState, ShaderId, ShaderStage,
    ShaderStageCode, TextureFormat, TextureId, TextureUsage, UniformBinding, UniformSetId,
    UniformValue, VertexAttribute, VertexFormat,
};
