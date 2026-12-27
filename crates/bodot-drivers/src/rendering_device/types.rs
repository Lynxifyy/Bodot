//! Public RenderingDevice value types.
//!
//! Enum values and bit flags follow `servers/rendering/rendering_device_commons.h`
//! and `servers/rendering/rendering_device_driver.h` so a scene-layer
//! `RenderingDevice` class can translate Variants without a second mapping table.

use std::fmt;

/// Handle to a device buffer. Zero is never a valid ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BufferId(pub u64);

/// Handle to a device texture. Zero is never a valid ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureId(pub u64);

/// Handle to a compiled shader with one or more stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShaderId(pub u64);

/// Handle to a graphics pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PipelineId(pub u64);

/// `RD::DataFormat`, limited to formats the Vulkan backend can create today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DataFormat {
    R8Unorm,
    Rg8Unorm,
    Rgba8Unorm,
    Rgba8Srgb,
    Bgra8Unorm,
    Bgra8Srgb,
    R32Sfloat,
    Rgba16Sfloat,
    D32Sfloat,
    D24UnormS8Uint,
}

impl DataFormat {
    pub const fn bytes_per_pixel(self) -> u32 {
        match self {
            Self::R8Unorm => 1,
            Self::Rg8Unorm => 2,
            Self::Rgba8Unorm | Self::Rgba8Srgb | Self::Bgra8Unorm | Self::Bgra8Srgb => 4,
            Self::R32Sfloat => 4,
            Self::Rgba16Sfloat => 8,
            Self::D32Sfloat | Self::D24UnormS8Uint => 4,
        }
    }

    pub const fn is_depth(self) -> bool {
        matches!(self, Self::D32Sfloat | Self::D24UnormS8Uint)
    }

    /// Converts a `RenderingDevice.DATA_FORMAT_*` constant. Unsupported
    /// formats return `None` so callers report an error instead of silently
    /// changing the format.
    pub const fn from_render_device(value: i64) -> Option<Self> {
        Some(match value {
            8 => Self::R8Unorm,
            15 => Self::Rg8Unorm,
            36 => Self::Rgba8Unorm,
            42 => Self::Rgba8Srgb,
            43 => Self::Bgra8Unorm,
            49 => Self::Bgra8Srgb,
            96 => Self::Rgba16Sfloat,
            99 => Self::R32Sfloat,
            125 => Self::D32Sfloat,
            128 => Self::D24UnormS8Uint,
            _ => return None,
        })
    }

    pub const fn render_device_value(self) -> i64 {
        match self {
            Self::R8Unorm => 8,
            Self::Rg8Unorm => 15,
            Self::Rgba8Unorm => 36,
            Self::Rgba8Srgb => 42,
            Self::Bgra8Unorm => 43,
            Self::Bgra8Srgb => 49,
            Self::Rgba16Sfloat => 96,
            Self::R32Sfloat => 99,
            Self::D32Sfloat => 125,
            Self::D24UnormS8Uint => 128,
        }
    }
}

/// Vertex attribute component layout (`RD::DataFormat` subset valid for vertex
/// input).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexFormat {
    Float2,
    Float3,
    Float4,
    Unorm8x4,
    Uint32,
}

impl VertexFormat {
    pub const fn bytes(self) -> u32 {
        match self {
            Self::Float2 => 8,
            Self::Float3 => 12,
            Self::Float4 | Self::Unorm8x4 | Self::Uint32 => 16,
        }
    }

    pub const fn from_render_device(value: i64) -> Option<Self> {
        Some(match value {
            36 => Self::Unorm8x4, // R8G8B8A8_UNORM
            102 => Self::Float2,  // R32G32_SFLOAT
            105 => Self::Float3,  // R32G32B32_SFLOAT
            108 => Self::Float4,  // R32G32B32A32_SFLOAT
            97 => Self::Uint32,   // R32_UINT
            _ => return None,
        })
    }
}

/// One vertex-input attribute on binding 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexAttribute {
    pub location: u32,
    pub offset: u32,
    pub format: VertexFormat,
}

/// Bytes currently allocated by the driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryStats {
    pub textures: u64,
    pub buffers: u64,
}

impl MemoryStats {
    pub const fn total(self) -> u64 {
        self.textures + self.buffers
    }
}

/// `RenderingDevice::TextureUsageBits`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureUsage(u32);

impl TextureUsage {
    pub const SAMPLING: Self = Self(1 << 0);
    pub const COLOR_ATTACHMENT: Self = Self(1 << 1);
    pub const DEPTH_STENCIL_ATTACHMENT: Self = Self(1 << 2);
    pub const STORAGE: Self = Self(1 << 3);
    pub const CPU_READ: Self = Self(1 << 5);
    pub const CAN_UPDATE: Self = Self(1 << 6);
    pub const CAN_COPY_FROM: Self = Self(1 << 7);
    pub const CAN_COPY_TO: Self = Self(1 << 8);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for TextureUsage {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

/// `RenderingDevice::BufferUsageBits`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BufferUsage(u32);

impl BufferUsage {
    pub const TRANSFER_FROM: Self = Self(1 << 0);
    pub const TRANSFER_TO: Self = Self(1 << 1);
    pub const TEXEL: Self = Self(1 << 2);
    pub const UNIFORM: Self = Self(1 << 4);
    pub const STORAGE: Self = Self(1 << 5);
    pub const INDEX: Self = Self(1 << 6);
    pub const VERTEX: Self = Self(1 << 7);
    pub const INDIRECT: Self = Self(1 << 8);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for BufferUsage {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

/// Where a buffer lives. `Cpu` buffers are host-visible, `Gpu` buffers are
/// device-local and updated through a staging copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferMemory {
    Gpu,
    Cpu,
}

/// `RenderingDevice::TextureType` for 2D textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureFormat {
    pub width: u32,
    pub height: u32,
    pub format: DataFormat,
    pub usage: TextureUsage,
    pub mipmaps: u32,
    pub layers: u32,
    pub samples: u32,
}

impl TextureFormat {
    pub fn rgba8(width: u32, height: u32, usage: TextureUsage) -> Self {
        Self {
            width,
            height,
            format: DataFormat::Rgba8Unorm,
            usage,
            mipmaps: 1,
            layers: 1,
            samples: 1,
        }
    }

    pub fn bytes_per_layer(&self) -> u64 {
        let mut total = 0u64;
        for mip in 0..self.mipmaps {
            let width = (self.width >> mip).max(1) as u64;
            let height = (self.height >> mip).max(1) as u64;
            total += width * height * self.format.bytes_per_pixel() as u64;
        }
        total
    }
}

/// `RD::RenderPrimitive` subset used by the 2D and 3D renderers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    Points,
    Lines,
    LineStrip,
    Triangles,
    TriangleStrip,
}

/// `RD::PolygonCullMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CullMode {
    Disabled,
    Front,
    Back,
}

/// `RD::PolygonFrontFace`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrontFace {
    #[default]
    Clockwise,
    CounterClockwise,
}

/// `RD::CompareOperator`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompareOp {
    Never,
    #[default]
    Less,
    Equal,
    LessOrEqual,
    Greater,
    NotEqual,
    GreaterOrEqual,
    Always,
}

/// Depth attachment and pipeline state. The format must match the depth
/// texture bound to the render pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthState {
    pub format: DataFormat,
    pub test: bool,
    pub write: bool,
    pub compare: CompareOp,
}

/// Stage selector for `create_shader`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderStage {
    Vertex,
    Fragment,
}

/// One SPIR-V module. `spirv` is word-aligned little-endian SPIR-V, as Vulkan
/// expects; `entry_point` is almost always `main`.
#[derive(Clone, Debug)]
pub struct ShaderStageCode {
    pub stage: ShaderStage,
    pub spirv: Vec<u8>,
    pub entry_point: String,
}

impl ShaderStageCode {
    pub fn vertex(spirv: impl Into<Vec<u8>>) -> Self {
        Self {
            stage: ShaderStage::Vertex,
            spirv: spirv.into(),
            entry_point: "main".to_string(),
        }
    }

    pub fn fragment(spirv: impl Into<Vec<u8>>) -> Self {
        Self {
            stage: ShaderStage::Fragment,
            spirv: spirv.into(),
            entry_point: "main".to_string(),
        }
    }
}

/// State needed to create a graphics pipeline. The first version is
/// intentionally the subset the offscreen path uses; states not present here
/// keep the Vulkan defaults (no depth, no blending, no stencil).
#[derive(Clone, Debug)]
pub struct PipelineDescriptor {
    pub shader: ShaderId,
    pub color_format: DataFormat,
    /// Byte stride of binding 0.
    pub vertex_stride: u32,
    /// Attributes in binding 0. Empty selects a pipeline without vertex input.
    pub vertex_attributes: Vec<VertexAttribute>,
    pub primitive: Primitive,
    pub cull_mode: CullMode,
    pub front_face: FrontFace,
    pub depth: Option<DepthState>,
    pub blend: bool,
}

/// Linear clear color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClearColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ClearColor {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

/// Human-readable device properties.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub name: String,
    pub vendor: String,
    pub driver: String,
    pub api_version: String,
    /// Sum of the physical device's memory heaps; zero if unavailable.
    pub total_device_memory: u64,
}

impl fmt::Display for DeviceInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}, {})", self.name, self.vendor, self.driver)
    }
}

/// `RenderingDevice.SamplerFilter`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SamplerFilter {
    #[default]
    Nearest,
    Linear,
}

/// `RenderingDevice.SamplerRepeatMode`; values match Vulkan's
/// `VkSamplerAddressMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SamplerRepeatMode {
    Repeat = 0,
    MirroredRepeat = 1,
    #[default]
    ClampToEdge = 2,
    ClampToBorder = 3,
    MirrorClampToEdge = 4,
}

impl SamplerRepeatMode {
    pub const fn from_render_device(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::Repeat,
            1 => Self::MirroredRepeat,
            2 => Self::ClampToEdge,
            3 => Self::ClampToBorder,
            4 => Self::MirrorClampToEdge,
            _ => return None,
        })
    }
}

/// `RenderingDevice.SamplerBorderColor`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SamplerBorderColor {
    FloatTransparentBlack = 0,
    IntTransparentBlack = 1,
    #[default]
    FloatOpaqueBlack = 2,
    IntOpaqueBlack = 3,
    FloatOpaqueWhite = 4,
    IntOpaqueWhite = 5,
}

impl SamplerBorderColor {
    pub const fn from_render_device(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::FloatTransparentBlack,
            1 => Self::IntTransparentBlack,
            2 => Self::FloatOpaqueBlack,
            3 => Self::IntOpaqueBlack,
            4 => Self::FloatOpaqueWhite,
            5 => Self::IntOpaqueWhite,
            _ => return None,
        })
    }
}

/// Sampler state mirrored from `RDSamplerState` and
/// `RenderingDeviceDriverVulkan::sampler_create`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SamplerState {
    pub mag_filter: SamplerFilter,
    pub min_filter: SamplerFilter,
    pub mip_filter: SamplerFilter,
    pub repeat_u: SamplerRepeatMode,
    pub repeat_v: SamplerRepeatMode,
    pub repeat_w: SamplerRepeatMode,
    pub lod_bias: f32,
    pub anisotropy_max: f32,
    pub use_anisotropy: bool,
    pub enable_compare: bool,
    pub compare_op: i32,
    pub min_lod: f32,
    pub max_lod: f32,
    pub border_color: SamplerBorderColor,
    pub unnormalized_uvw: bool,
}

impl Default for SamplerState {
    fn default() -> Self {
        Self {
            mag_filter: SamplerFilter::Nearest,
            min_filter: SamplerFilter::Nearest,
            mip_filter: SamplerFilter::Nearest,
            repeat_u: SamplerRepeatMode::ClampToEdge,
            repeat_v: SamplerRepeatMode::ClampToEdge,
            repeat_w: SamplerRepeatMode::ClampToEdge,
            lod_bias: 0.0,
            anisotropy_max: 1.0,
            use_anisotropy: false,
            enable_compare: false,
            compare_op: 7,
            min_lod: 0.0,
            max_lod: 1.0e20,
            border_color: SamplerBorderColor::FloatOpaqueBlack,
            unnormalized_uvw: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SamplerId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UniformSetId(pub u64);

/// Descriptor class reflected from a shader's SPIR-V.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescriptorKind {
    CombinedImageSampler,
    Sampler,
    SampledImage,
    UniformBuffer,
    StorageBuffer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DescriptorBinding {
    pub binding: u32,
    pub kind: DescriptorKind,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DescriptorSetLayout {
    pub bindings: Vec<DescriptorBinding>,
}

/// One value bound to a shader uniform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UniformValue {
    CombinedImageSampler {
        sampler: SamplerId,
        texture: TextureId,
    },
    Sampler(SamplerId),
    Texture(TextureId),
    UniformBuffer(BufferId),
    StorageBuffer(BufferId),
}

impl UniformValue {
    pub const fn kind(self) -> DescriptorKind {
        match self {
            Self::CombinedImageSampler { .. } => DescriptorKind::CombinedImageSampler,
            Self::Sampler(_) => DescriptorKind::Sampler,
            Self::Texture(_) => DescriptorKind::SampledImage,
            Self::UniformBuffer(_) => DescriptorKind::UniformBuffer,
            Self::StorageBuffer(_) => DescriptorKind::StorageBuffer,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UniformBinding {
    pub binding: u32,
    pub values: Vec<UniformValue>,
}

#[derive(Debug)]
pub enum DeviceError {
    NoVulkanDevice(String),
    Vulkan { call: &'static str, result: i32 },
    Unsupported(String),
    InvalidArgument(String),
    InvalidResource { kind: &'static str, id: u64 },
}

impl DeviceError {
    pub(crate) fn vulkan(call: &'static str, result: ash::vk::Result) -> Self {
        Self::Vulkan {
            call,
            result: result.as_raw(),
        }
    }
}

impl fmt::Display for DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoVulkanDevice(message) => write!(f, "no usable Vulkan device: {message}"),
            Self::Vulkan { call, result } => write!(f, "{call} failed with VkResult {result}"),
            Self::Unsupported(message) => write!(f, "unsupported: {message}"),
            Self::InvalidArgument(message) => write!(f, "invalid argument: {message}"),
            Self::InvalidResource { kind, id } => write!(f, "invalid {kind} handle {id}"),
        }
    }
}

impl std::error::Error for DeviceError {}
