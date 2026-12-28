//! `RenderingDevice` exposed to `ClassDB`.
//!
//! This is the host-side half of upstream `servers/rendering/rendering_device.*`:
//! it owns RID tables, validates Variant arguments, translates class-format
//! values and forwards real operations to the backend-neutral device in
//! `bodot-drivers`. Methods whose upstream feature has no implementation yet
//! are not registered; they stay listed in `parity_manifest.json` instead of
//! returning a plausible but false result.
//!
//! `RDTextureFormat`, `RDShaderSPIRV`, `RDVertexAttribute`, `RDSamplerState`
//! and `RDUniform` are typed classes in [`super::rd_classes`]. Methods read
//! their properties or state directly; pipeline state objects that are not
//! implemented yet remain unregistered and listed in `parity_manifest.json`.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};

use bodot_core::math::Color;
use bodot_core::object::{
    method, method_with_defaults, register_class, ClassInfo, MethodFn, Object, ObjectDb,
};
use bodot_core::rid::{Rid, RidAllocator};
use bodot_core::variant::{PackedByteArray, Variant, VariantType};
use bodot_drivers::{
    BufferId, BufferMemory, BufferUsage, ClearColor, CullMode, DataFormat, FrontFace, PipelineId,
    Primitive, RenderingDevice, SamplerBorderColor, SamplerFilter, SamplerId, SamplerRepeatMode,
    SamplerState, ShaderId, ShaderStageCode, TextureFormat, TextureId, TextureUsage,
    UniformBinding, UniformSetId, UniformValue, VertexAttribute, VertexFormat,
};

use super::rd_classes::{RdSamplerState, RdUniform};

const MEMORY_TEXTURES: i64 = 0;
const MEMORY_BUFFERS: i64 = 1;
const TEXTURE_TYPE_2D: i64 = 1;
const TEXTURE_TYPE_2D_ARRAY: i64 = 3;
const SUPPORTED_TEXTURE_USAGE: i64 =
    (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 5) | (1 << 6) | (1 << 7) | (1 << 8);

pub struct RenderingDeviceState {
    inner: Mutex<DeviceInner>,
}

impl Default for RenderingDeviceState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(DeviceInner::default()),
        }
    }
}

impl RenderingDeviceState {
    fn lock(&self) -> MutexGuard<'_, DeviceInner> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }
}

#[derive(Clone, Debug)]
enum DeviceResource {
    Buffer {
        id: BufferId,
        size: u64,
        index_size: Option<u64>,
    },
    Texture {
        id: TextureId,
        format: TextureFormat,
    },
    Shader {
        id: ShaderId,
    },
    Pipeline {
        id: PipelineId,
    },
    Sampler {
        id: SamplerId,
    },
    UniformSet {
        id: UniformSetId,
    },
    // The driver draw-list that consumes these arrays arrives with the
    // RenderingDevice draw-list milestone; for now the RID table entry records
    // that the validation happened.
    VertexArray,
    IndexArray,
}

#[derive(Clone, Debug)]
struct VertexLayout {
    stride: u32,
    attributes: Vec<VertexAttribute>,
}

#[derive(Clone, Copy, Debug)]
struct BufferInfo {
    id: BufferId,
    size: u64,
    index_size: Option<u64>,
}

struct DeviceInner {
    device: Option<RenderingDevice>,
    resources: RidAllocator<DeviceResource>,
    vertex_formats: HashMap<i64, VertexLayout>,
    framebuffer_formats: HashMap<i64, DataFormat>,
    next_vertex_format: i64,
    next_framebuffer_format: i64,
}

impl Default for DeviceInner {
    fn default() -> Self {
        Self {
            device: None,
            resources: RidAllocator::new(),
            vertex_formats: HashMap::new(),
            framebuffer_formats: HashMap::new(),
            next_vertex_format: 1,
            next_framebuffer_format: 1,
        }
    }
}

impl DeviceInner {
    fn device_mut(&mut self) -> Result<&mut RenderingDevice, String> {
        if self.device.is_none() {
            self.device = Some(RenderingDevice::new().map_err(|error| error.to_string())?);
        }
        Ok(self.device.as_mut().expect("device initialized"))
    }

    fn insert(&mut self, resource: DeviceResource) -> Rid {
        self.resources.allocate(resource)
    }

    fn buffer(&self, rid: Rid) -> Result<BufferInfo, String> {
        match self.resources.with(rid, |resource| match resource {
            DeviceResource::Buffer {
                id,
                size,
                index_size,
            } => Some(BufferInfo {
                id: *id,
                size: *size,
                index_size: *index_size,
            }),
            _ => None,
        }) {
            Some(Some(value)) => Ok(value),
            _ => Err(format!(
                "Buffer argument is not a valid buffer (RID {})",
                rid.get_id()
            )),
        }
    }

    fn texture(&self, rid: Rid) -> Result<(TextureId, TextureFormat), String> {
        match self.resources.with(rid, |resource| match resource {
            DeviceResource::Texture { id, format } => Some((*id, *format)),
            _ => None,
        }) {
            Some(Some(value)) => Ok(value),
            _ => Err(format!(
                "Texture argument is not a valid texture (RID {})",
                rid.get_id()
            )),
        }
    }

    fn sampler(&self, rid: Rid) -> Result<SamplerId, String> {
        match self.resources.with(rid, |resource| match resource {
            DeviceResource::Sampler { id } => Some(*id),
            _ => None,
        }) {
            Some(Some(id)) => Ok(id),
            _ => Err(format!(
                "Sampler argument is not a valid sampler (RID {})",
                rid.get_id()
            )),
        }
    }

    fn shader(&self, rid: Rid) -> Result<ShaderId, String> {
        match self.resources.with(rid, |resource| match resource {
            DeviceResource::Shader { id } => Some(*id),
            _ => None,
        }) {
            Some(Some(id)) => Ok(id),
            _ => Err(format!(
                "Shader argument is not a valid shader (RID {})",
                rid.get_id()
            )),
        }
    }
}

fn state(object: &mut Object) -> Result<&mut RenderingDeviceState, String> {
    object
        .state_mut::<RenderingDeviceState>()
        .ok_or_else(|| "RenderingDevice state is missing".to_string())
}

fn arg_rid(args: &[Variant], index: usize) -> Rid {
    match args.get(index) {
        Some(Variant::Rid(rid)) => *rid,
        _ => Rid::none(),
    }
}

fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    match args.get(index) {
        Some(Variant::Int(value)) => *value,
        Some(Variant::Float(value)) => *value as i64,
        _ => fallback,
    }
}

fn arg_bool(args: &[Variant], index: usize, fallback: bool) -> bool {
    match args.get(index) {
        Some(Variant::Bool(value)) => *value,
        _ => fallback,
    }
}

fn arg_bytes(args: &[Variant], index: usize) -> Vec<u8> {
    match args.get(index) {
        Some(Variant::PackedByteArray(bytes)) => bytes.0.clone(),
        _ => Vec::new(),
    }
}

fn arg_color(args: &[Variant], index: usize, fallback: Color) -> Color {
    match args.get(index) {
        Some(Variant::Color(color)) => *color,
        _ => fallback,
    }
}

fn object_property(args: &[Variant], index: usize, property: &str) -> Variant {
    let Some(Variant::Object(id)) = args.get(index) else {
        return Variant::Nil;
    };
    let Some(handle) = ObjectDb::get(bodot_core::object::ObjectId::from_raw(*id)) else {
        return Variant::Nil;
    };
    handle
        .lock()
        .map(|object| object.get(property))
        .unwrap_or(Variant::Nil)
}

fn object_int(args: &[Variant], index: usize, property: &str) -> i64 {
    object_property(args, index, property).as_int()
}

fn object_state<T: Clone + 'static>(args: &[Variant], index: usize) -> Option<T> {
    let Some(Variant::Object(id)) = args.get(index) else {
        return None;
    };
    let handle = ObjectDb::get(bodot_core::object::ObjectId::from_raw(*id))?;
    let state = handle.lock().ok()?.state::<T>().cloned();
    state
}

fn sampler_filter(value: i64) -> SamplerFilter {
    if value == 1 {
        SamplerFilter::Linear
    } else {
        SamplerFilter::Nearest
    }
}

fn sampler_state(args: &[Variant]) -> Result<SamplerState, String> {
    let Some(state) = object_state::<RdSamplerState>(args, 0) else {
        return Err("RDSamplerState argument is missing".to_string());
    };
    Ok(SamplerState {
        mag_filter: sampler_filter(state.mag_filter),
        min_filter: sampler_filter(state.min_filter),
        mip_filter: sampler_filter(state.mip_filter),
        repeat_u: SamplerRepeatMode::from_render_device(state.repeat_u)
            .ok_or_else(|| format!("sampler repeat_u {} is invalid", state.repeat_u))?,
        repeat_v: SamplerRepeatMode::from_render_device(state.repeat_v)
            .ok_or_else(|| format!("sampler repeat_v {} is invalid", state.repeat_v))?,
        repeat_w: SamplerRepeatMode::from_render_device(state.repeat_w)
            .ok_or_else(|| format!("sampler repeat_w {} is invalid", state.repeat_w))?,
        lod_bias: state.lod_bias as f32,
        anisotropy_max: state.anisotropy_max as f32,
        use_anisotropy: state.use_anisotropy,
        enable_compare: state.enable_compare,
        compare_op: state.compare_op as i32,
        min_lod: state.min_lod as f32,
        max_lod: state.max_lod as f32,
        border_color: SamplerBorderColor::from_render_device(state.border_color)
            .ok_or_else(|| format!("sampler border_color {} is invalid", state.border_color))?,
        unnormalized_uvw: state.unnormalized_uvw,
    })
}

fn data_format(value: i64) -> Result<DataFormat, String> {
    DataFormat::from_render_device(value).ok_or_else(|| {
        format!("DATA_FORMAT value {value} is not supported by the Vulkan backend yet")
    })
}

fn texture_format(args: &[Variant]) -> Result<TextureFormat, String> {
    let texture_type = object_int(args, 0, "texture_type");
    if texture_type != TEXTURE_TYPE_2D && texture_type != TEXTURE_TYPE_2D_ARRAY {
        return Err(format!(
            "texture type {texture_type} is not a 2D texture type"
        ));
    }
    let format = data_format(object_int(args, 0, "format"))?;
    let width = object_int(args, 0, "width");
    let height = object_int(args, 0, "height");
    let mipmaps = object_int(args, 0, "mipmaps");
    let mut layers = object_int(args, 0, "array_layers");
    if texture_type == TEXTURE_TYPE_2D {
        layers = 1;
    }
    if width < 1 || height < 1 {
        return Err("texture width and height must be at least 1".to_string());
    }
    if mipmaps < 1 {
        return Err("texture needs at least one mipmap".to_string());
    }
    if layers < 1 {
        return Err("texture array needs at least one layer".to_string());
    }
    let max_mipmaps = 32 - (width.max(height) as u32).leading_zeros() as i64;
    if mipmaps > max_mipmaps {
        return Err(format!(
            "{mipmaps} mipmaps exceed the {max_mipmaps} possible for {width}x{height}"
        ));
    }
    let usage_bits = object_int(args, 0, "usage_bits");
    if usage_bits == 0 {
        return Err("texture needs at least one usage bit".to_string());
    }
    if usage_bits & !SUPPORTED_TEXTURE_USAGE != 0 {
        return Err(format!(
            "texture usage bits 0x{:x} are not supported yet",
            usage_bits & !SUPPORTED_TEXTURE_USAGE
        ));
    }
    if object_int(args, 0, "samples") != 0 {
        return Err("multisampled textures are not implemented yet".to_string());
    }
    Ok(TextureFormat {
        width: width as u32,
        height: height as u32,
        format,
        usage: TextureUsage::from_bits(usage_bits as u32),
        mipmaps: mipmaps as u32,
        layers: layers as u32,
        samples: 1,
    })
}

fn texture_payloads(args: &[Variant], index: usize) -> Vec<Vec<u8>> {
    match args.get(index) {
        Some(Variant::Array(array)) => (0..array.size())
            .map(|slot| match array.get(slot) {
                Some(Variant::PackedByteArray(bytes)) => bytes.0,
                _ => Vec::new(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn shader_spirv(args: &[Variant]) -> Result<Vec<ShaderStageCode>, String> {
    let mut stages = Vec::new();
    for (property, is_vertex) in [("bytecode_vertex", true), ("bytecode_fragment", false)] {
        if let Variant::PackedByteArray(bytes) = object_property(args, 0, property) {
            if !bytes.0.is_empty() {
                stages.push(if is_vertex {
                    ShaderStageCode::vertex(bytes.0)
                } else {
                    ShaderStageCode::fragment(bytes.0)
                });
            }
        }
    }
    for stage in [
        "bytecode_compute",
        "bytecode_tesselation_control",
        "bytecode_tesselation_evaluation",
        "bytecode_raygen",
        "bytecode_any_hit",
        "bytecode_closest_hit",
        "bytecode_miss",
        "bytecode_intersection",
    ] {
        if let Variant::PackedByteArray(bytes) = object_property(args, 0, stage) {
            if !bytes.0.is_empty() {
                return Err(format!("shader stage '{stage}' is not implemented yet"));
            }
        }
    }
    if stages.is_empty() {
        return Err("RDShaderSPIRV contains no vertex or fragment bytecode".to_string());
    }
    Ok(stages)
}

fn pipeline_primitive(value: i64) -> Result<Primitive, String> {
    match value {
        0 => Ok(Primitive::Points),
        1 => Ok(Primitive::Lines),
        3 => Ok(Primitive::LineStrip),
        5 => Ok(Primitive::Triangles),
        7 => Ok(Primitive::TriangleStrip),
        other => Err(format!("render primitive {other} is not implemented yet")),
    }
}

fn pipeline_cull(value: i64) -> Result<CullMode, String> {
    match value {
        0 => Ok(CullMode::Disabled),
        1 => Ok(CullMode::Front),
        2 => Ok(CullMode::Back),
        other => Err(format!("polygon cull mode {other} is invalid")),
    }
}

fn pipeline_front_face(value: i64) -> Result<FrontFace, String> {
    match value {
        0 => Ok(FrontFace::Clockwise),
        1 => Ok(FrontFace::CounterClockwise),
        other => Err(format!("polygon front face {other} is invalid")),
    }
}

fn m_buffer_update(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let offset = arg_int(args, 1, 0).max(0) as u64;
    let size = arg_int(args, 2, 0).max(0) as u64;
    let data = arg_bytes(args, 3);
    if data.len() as u64 != size {
        return Err(format!(
            "buffer_update size_bytes is {size}, data has {} bytes",
            data.len()
        ));
    }
    let mut inner = state(object)?.lock();
    let buffer = inner.buffer(rid)?;
    let end = offset
        .checked_add(size)
        .ok_or_else(|| "buffer update range overflows".to_string())?;
    if end > buffer.size {
        return Err(format!(
            "Attempted to write buffer ({} bytes) past the end.",
            end - buffer.size
        ));
    }
    inner
        .device_mut()?
        .update_buffer(buffer.id, offset, &data)
        .map_err(|error| error.to_string())?;
    Ok(Variant::Int(0))
}

fn m_buffer_clear(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let offset = arg_int(args, 1, 0).max(0) as u64;
    let size = arg_int(args, 2, 0).max(0) as u64;
    let mut inner = state(object)?.lock();
    let buffer = inner.buffer(rid)?;
    inner
        .device_mut()?
        .clear_buffer(buffer.id, offset, size)
        .map_err(|error| error.to_string())?;
    Ok(Variant::Int(0))
}

fn m_buffer_copy(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let src = arg_rid(args, 0);
    let dst = arg_rid(args, 1);
    let src_offset = arg_int(args, 2, 0).max(0) as u64;
    let dst_offset = arg_int(args, 3, 0).max(0) as u64;
    let size = arg_int(args, 4, 0).max(0) as u64;
    let mut inner = state(object)?.lock();
    let src_buffer = inner.buffer(src)?;
    let dst_buffer = inner.buffer(dst)?;
    inner
        .device_mut()?
        .copy_buffer(src_buffer.id, dst_buffer.id, src_offset, dst_offset, size)
        .map_err(|error| error.to_string())?;
    Ok(Variant::Int(0))
}

fn m_buffer_get_data(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let offset = arg_int(args, 1, 0).max(0) as u64;
    let size = arg_int(args, 2, 0).max(0) as u64;
    let mut inner = state(object)?.lock();
    let buffer = inner.buffer(rid)?;
    let size = if size == 0 {
        buffer.size - offset.min(buffer.size)
    } else {
        size
    };
    let data = inner
        .device_mut()?
        .read_buffer(buffer.id, offset, size)
        .map_err(|error| error.to_string())?;
    Ok(Variant::PackedByteArray(PackedByteArray(data)))
}

fn create_buffer(
    object: &mut Object,
    args: &[Variant],
    usage: BufferUsage,
    label: &str,
) -> Result<Variant, String> {
    let size = arg_int(args, 0, 0);
    let data = arg_bytes(args, 1);
    if size <= 0 {
        return Err(format!("{label} buffer size must be greater than zero"));
    }
    if !data.is_empty() && data.len() as i64 != size {
        return Err(format!("{label} buffer data size must match size_bytes"));
    }
    let mut inner = state(object)?.lock();
    let device = inner.device_mut()?;
    let buffer = if data.is_empty() {
        device
            .create_buffer(size as u64, usage, BufferMemory::Gpu)
            .map_err(|error| error.to_string())?
    } else {
        device
            .create_buffer_with_data(size as u64, &data, usage, BufferMemory::Gpu)
            .map_err(|error| error.to_string())?
    };
    let rid = inner.insert(DeviceResource::Buffer {
        id: buffer,
        size: size as u64,
        index_size: None,
    });
    Ok(Variant::Rid(rid))
}

fn m_vertex_buffer_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    create_buffer(object, args, BufferUsage::VERTEX, "vertex")
}

fn m_uniform_buffer_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    create_buffer(object, args, BufferUsage::UNIFORM, "uniform")
}

fn m_storage_buffer_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    if arg_int(args, 2, 0) != 0 {
        return Err("storage buffer usage flags are not implemented yet".to_string());
    }
    create_buffer(object, args, BufferUsage::STORAGE, "storage")
}

fn m_index_buffer_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let indices = arg_int(args, 0, 0);
    let format = arg_int(args, 1, 0);
    let data = arg_bytes(args, 2);
    if arg_bool(args, 3, false) {
        return Err("restart indices are not implemented yet".to_string());
    }
    if indices <= 0 {
        return Err("index buffer needs at least one index".to_string());
    }
    let index_size = match format {
        0 => 2u64,
        1 => 4u64,
        other => return Err(format!("index buffer format {other} is invalid")),
    };
    let size = indices as u64 * index_size;
    if !data.is_empty() && data.len() as u64 != size {
        return Err(format!(
            "index buffer data is {} bytes, expected {size}",
            data.len()
        ));
    }
    let mut inner = state(object)?.lock();
    let device = inner.device_mut()?;
    let buffer = if data.is_empty() {
        device
            .create_buffer(size, BufferUsage::INDEX, BufferMemory::Gpu)
            .map_err(|error| error.to_string())?
    } else {
        device
            .create_buffer_with_data(size, &data, BufferUsage::INDEX, BufferMemory::Gpu)
            .map_err(|error| error.to_string())?
    };
    let rid = inner.insert(DeviceResource::Buffer {
        id: buffer,
        size,
        index_size: Some(index_size),
    });
    Ok(Variant::Rid(rid))
}

fn m_vertex_format_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::Array(descriptions)) = args.first() else {
        return Err("vertex descriptions must be an Array".to_string());
    };
    let mut stride = 0u32;
    let mut attributes = Vec::with_capacity(descriptions.size());
    for slot in 0..descriptions.size() {
        let Some(Variant::Object(id)) = descriptions.get(slot) else {
            return Err("vertex description is not an Object".to_string());
        };
        let Some(handle) = ObjectDb::get(bodot_core::object::ObjectId::from_raw(id)) else {
            return Err("vertex description object is gone".to_string());
        };
        let object = handle
            .lock()
            .map_err(|_| "vertex description lock is poisoned".to_string())?;
        if object.get("binding").as_int() != 0 {
            return Err("only vertex binding 0 is implemented yet".to_string());
        }
        if object.get("frequency").as_int() != 0 {
            return Err("instanced vertex attributes are not implemented yet".to_string());
        }
        let attribute_stride = object.get("stride").as_int();
        if attribute_stride <= 0 {
            return Err("vertex attribute stride must be greater than zero".to_string());
        }
        if stride == 0 {
            stride = attribute_stride as u32;
        } else if stride != attribute_stride as u32 {
            return Err("vertex attributes use inconsistent strides".to_string());
        }
        let format = VertexFormat::from_render_device(object.get("format").as_int())
            .ok_or_else(|| "vertex attribute format is not implemented yet".to_string())?;
        attributes.push(VertexAttribute {
            location: object.get("location").as_int().max(0) as u32,
            offset: object.get("offset").as_int().max(0) as u32,
            format,
        });
    }
    let mut inner = state(object)?.lock();
    let id = inner.next_vertex_format;
    inner.next_vertex_format += 1;
    inner
        .vertex_formats
        .insert(id, VertexLayout { stride, attributes });
    Ok(Variant::Int(id))
}

fn m_framebuffer_format_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let Some(Variant::Array(attachments)) = args.first() else {
        return Err("framebuffer attachments must be an Array".to_string());
    };
    if attachments.size() != 1 {
        return Err("only one color attachment is implemented yet".to_string());
    }
    let Some(Variant::Object(id)) = attachments.get(0) else {
        return Err("framebuffer attachment is not an Object".to_string());
    };
    let Some(handle) = ObjectDb::get(bodot_core::object::ObjectId::from_raw(id)) else {
        return Err("framebuffer attachment object is gone".to_string());
    };
    if arg_int(args, 1, 1) != 1 {
        return Err("multiview framebuffer formats are not implemented yet".to_string());
    }
    let attachment = handle
        .lock()
        .map_err(|_| "framebuffer attachment lock is poisoned".to_string())?;
    if attachment.get("samples").as_int() != 0 {
        return Err("multisampled framebuffer formats are not implemented yet".to_string());
    }
    let format = data_format(attachment.get("format").as_int())?;
    let mut inner = state(object)?.lock();
    let id = inner.next_framebuffer_format;
    inner.next_framebuffer_format += 1;
    inner.framebuffer_formats.insert(id, format);
    Ok(Variant::Int(id))
}

fn m_texture_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let format = texture_format(args)?;
    let payloads = texture_payloads(args, 2);
    if !payloads.is_empty() && payloads.len() != format.layers as usize {
        return Err(format!(
            "texture got {} layer payloads for {} layers",
            payloads.len(),
            format.layers
        ));
    }
    let mut inner = state(object)?.lock();
    let device = inner.device_mut()?;
    let texture = if payloads.is_empty() {
        device
            .create_texture(format)
            .map_err(|error| error.to_string())?
    } else {
        device
            .create_texture_with_data(format, &payloads)
            .map_err(|error| error.to_string())?
    };
    let rid = inner.insert(DeviceResource::Texture {
        id: texture,
        format,
    });
    Ok(Variant::Rid(rid))
}

fn m_texture_update(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let layer = arg_int(args, 1, 0).max(0) as u32;
    let data = arg_bytes(args, 2);
    let mut inner = state(object)?.lock();
    let (texture, _) = inner.texture(rid)?;
    inner
        .device_mut()?
        .update_texture(texture, layer, &data)
        .map_err(|error| error.to_string())?;
    Ok(Variant::Int(0))
}

fn m_texture_get_data(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let layer = arg_int(args, 1, 0).max(0) as u32;
    let mut inner = state(object)?.lock();
    let (texture, _) = inner.texture(rid)?;
    let data = inner
        .device_mut()?
        .texture_data(texture, layer)
        .map_err(|error| error.to_string())?;
    Ok(Variant::PackedByteArray(PackedByteArray(data)))
}

fn m_texture_clear(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let color = arg_color(args, 1, Color::BLACK);
    let base_mipmap = arg_int(args, 2, 0).max(0) as u32;
    let mipmap_count = arg_int(args, 3, 0).max(0) as u32;
    let base_layer = arg_int(args, 4, 0).max(0) as u32;
    let layer_count = arg_int(args, 5, 0).max(0) as u32;
    let mut inner = state(object)?.lock();
    let (texture, _) = inner.texture(rid)?;
    inner
        .device_mut()?
        .clear_texture(
            texture,
            ClearColor::new(color.r, color.g, color.b, color.a),
            base_mipmap,
            mipmap_count,
            base_layer,
            layer_count,
        )
        .map_err(|error| error.to_string())?;
    Ok(Variant::Int(0))
}

fn m_texture_is_valid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let inner = state(object)?.lock();
    Ok(Variant::Bool(inner.texture(rid).is_ok()))
}

fn m_shader_create_from_spirv(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let stages = shader_spirv(args)?;
    let mut inner = state(object)?.lock();
    let shader = inner
        .device_mut()?
        .create_shader(&stages)
        .map_err(|error| error.to_string())?;
    let rid = inner.insert(DeviceResource::Shader { id: shader });
    Ok(Variant::Rid(rid))
}

fn pipeline_blend(args: &[Variant]) -> bool {
    if object_property(args, 7, "enable_blend").as_bool() {
        return true;
    }
    match object_property(args, 7, "attachments") {
        Variant::Array(attachments) if attachments.size() > 0 => match attachments.get(0) {
            Some(Variant::Object(id)) => ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
                .and_then(|handle| {
                    handle
                        .lock()
                        .ok()
                        .map(|object| object.get("enable_blend").as_bool())
                })
                .unwrap_or(false),
            _ => false,
        },
        _ => false,
    }
}

fn m_render_pipeline_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let shader_rid = arg_rid(args, 0);
    let framebuffer_format = arg_int(args, 1, 0);
    let vertex_format = arg_int(args, 2, 0);
    let primitive = pipeline_primitive(arg_int(args, 3, 5))?;
    let cull = pipeline_cull(object_int(args, 4, "cull_mode"))?;
    let front_face = pipeline_front_face(object_int(args, 4, "front_face"))?;
    let blend = pipeline_blend(args);
    let mut inner = state(object)?.lock();
    let shader = inner.shader(shader_rid)?;
    let color_format = *inner
        .framebuffer_formats
        .get(&framebuffer_format)
        .ok_or_else(|| format!("unknown framebuffer format {framebuffer_format}"))?;
    let layout = inner
        .vertex_formats
        .get(&vertex_format)
        .cloned()
        .ok_or_else(|| format!("unknown vertex format {vertex_format}"))?;
    let pipeline = inner
        .device_mut()?
        .create_pipeline(&bodot_drivers::PipelineDescriptor {
            shader,
            color_format,
            vertex_stride: layout.stride,
            vertex_attributes: layout.attributes,
            primitive,
            cull_mode: cull,
            front_face,
            depth: None,
            blend,
        })
        .map_err(|error| error.to_string())?;
    let rid = inner.insert(DeviceResource::Pipeline { id: pipeline });
    Ok(Variant::Rid(rid))
}

fn m_render_pipeline_is_valid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let inner = state(object)?.lock();
    Ok(Variant::Bool(
        inner
            .resources
            .with(rid, |resource| {
                matches!(resource, DeviceResource::Pipeline { .. })
            })
            .unwrap_or(false),
    ))
}

fn m_vertex_array_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let vertex_count = arg_int(args, 0, 0);
    let format = arg_int(args, 1, 0);
    let Some(Variant::Array(buffers)) = args.get(2) else {
        return Err("src_buffers must be an Array".to_string());
    };
    if buffers.size() != 1 {
        return Err("vertex arrays with multiple buffers are not implemented yet".to_string());
    }
    let Some(Variant::Rid(buffer)) = buffers.get(0) else {
        return Err("vertex array needs one buffer".to_string());
    };
    if let Some(Variant::PackedInt64Array(offsets)) = args.get(3) {
        if offsets.0.iter().any(|offset| *offset != 0) {
            return Err("non-zero vertex buffer offsets are not implemented yet".to_string());
        }
    }
    let mut inner = state(object)?.lock();
    if vertex_count <= 0 {
        return Err("vertex array needs at least one vertex".to_string());
    }
    inner.buffer(buffer)?;
    if !inner.vertex_formats.contains_key(&format) {
        return Err(format!("unknown vertex format {format}"));
    }
    let _ = (buffer, vertex_count, format);
    let rid = inner.insert(DeviceResource::VertexArray);
    Ok(Variant::Rid(rid))
}

fn m_index_array_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let buffer = arg_rid(args, 0);
    let offset = arg_int(args, 1, 0).max(0) as u32;
    let count = arg_int(args, 2, 0);
    let mut inner = state(object)?.lock();
    let info = inner.buffer(buffer)?;
    let index_size = info
        .index_size
        .ok_or_else(|| "index array buffer is not an index buffer".to_string())?;
    if count <= 0 || offset as u64 + count as u64 * index_size > info.size {
        return Err("index array range exceeds its buffer".to_string());
    }
    let _ = (buffer, offset, count);
    let rid = inner.insert(DeviceResource::IndexArray);
    Ok(Variant::Rid(rid))
}

fn m_sampler_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let sampler = sampler_state(args)?;
    let mut inner = state(object)?.lock();
    let id = inner
        .device_mut()?
        .create_sampler(sampler)
        .map_err(|error| error.to_string())?;
    let rid = inner.insert(DeviceResource::Sampler { id });
    Ok(Variant::Rid(rid))
}

fn m_uniform_set_create(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let shader_rid = arg_rid(args, 1);
    let set = arg_int(args, 2, 0);
    let uniforms = match args.first() {
        Some(Variant::Array(array)) => {
            let mut uniforms = Vec::with_capacity(array.size());
            for slot in 0..array.size() {
                let Some(Variant::Object(id)) = array.get(slot) else {
                    return Err("uniform_set_create expects RDUniform objects".to_string());
                };
                let Some(handle) = ObjectDb::get(bodot_core::object::ObjectId::from_raw(id)) else {
                    return Err("uniform_set_create received a freed object".to_string());
                };
                let Some(uniform) = handle
                    .lock()
                    .ok()
                    .and_then(|object| object.state::<RdUniform>().cloned())
                else {
                    return Err("uniform_set_create expects RDUniform objects".to_string());
                };
                uniforms.push(uniform);
            }
            uniforms
        }
        _ => return Err("uniform_set_create expects an Array of RDUniform".to_string()),
    };
    let mut inner = state(object)?.lock();
    let shader_id = inner.shader(shader_rid)?;
    let mut bindings = Vec::with_capacity(uniforms.len());
    for uniform in &uniforms {
        let values = match uniform.uniform_type {
            0 => uniform
                .ids
                .iter()
                .map(|rid| Ok(UniformValue::Sampler(inner.sampler(*rid)?)))
                .collect::<Result<Vec<_>, String>>()?,
            1 => {
                if uniform.ids.len() % 2 != 0 {
                    return Err("uniform type 1 needs sampler/texture pairs".to_string());
                }
                uniform
                    .ids
                    .chunks_exact(2)
                    .map(|pair| {
                        Ok(UniformValue::CombinedImageSampler {
                            sampler: inner.sampler(pair[0])?,
                            texture: inner.texture(pair[1])?.0,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?
            }
            2 => uniform
                .ids
                .iter()
                .map(|rid| Ok(UniformValue::Texture(inner.texture(*rid)?.0)))
                .collect::<Result<Vec<_>, String>>()?,
            7 => uniform
                .ids
                .iter()
                .map(|rid| Ok(UniformValue::UniformBuffer(inner.buffer(*rid)?.id)))
                .collect::<Result<Vec<_>, String>>()?,
            8 => uniform
                .ids
                .iter()
                .map(|rid| Ok(UniformValue::StorageBuffer(inner.buffer(*rid)?.id)))
                .collect::<Result<Vec<_>, String>>()?,
            other => {
                return Err(format!(
                    "uniform type {other} is not supported by the Vulkan backend yet"
                ))
            }
        };
        bindings.push(UniformBinding {
            binding: uniform.binding as u32,
            values,
        });
    }
    let id = inner
        .device_mut()?
        .create_uniform_set(shader_id, set as u32, &bindings)
        .map_err(|error| error.to_string())?;
    let rid = inner.insert(DeviceResource::UniformSet { id });
    Ok(Variant::Rid(rid))
}

fn m_uniform_set_is_valid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let inner = state(object)?.lock();
    Ok(Variant::Bool(matches!(
        inner.resources.with(rid, |resource| matches!(
            resource,
            DeviceResource::UniformSet { .. }
        )),
        Some(true)
    )))
}

fn m_free_rid(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rid = arg_rid(args, 0);
    let mut inner = state(object)?.lock();
    let Some(resource) = inner.resources.free(rid) else {
        return Ok(Variant::Nil);
    };
    match resource {
        DeviceResource::Buffer { id, .. } => inner.device_mut()?.free_buffer(id),
        DeviceResource::Texture { id, .. } => inner.device_mut()?.free_texture(id),
        DeviceResource::Shader { id } => inner.device_mut()?.free_shader(id),
        DeviceResource::Pipeline { id } => inner.device_mut()?.free_pipeline(id),
        DeviceResource::Sampler { id } => inner.device_mut()?.free_sampler(id),
        DeviceResource::UniformSet { id } => inner.device_mut()?.free_uniform_set(id),
        DeviceResource::VertexArray | DeviceResource::IndexArray => {}
    }
    Ok(Variant::Nil)
}

fn m_get_device_name(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut inner = state(object)?.lock();
    Ok(Variant::String(
        inner.device_mut()?.device_info().name.as_str().into(),
    ))
}

fn m_get_device_vendor_name(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut inner = state(object)?.lock();
    Ok(Variant::String(
        inner.device_mut()?.device_info().vendor.as_str().into(),
    ))
}

fn m_get_device_total_memory(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut inner = state(object)?.lock();
    Ok(Variant::Int(
        inner
            .device_mut()?
            .device_info()
            .total_device_memory
            .min(i64::MAX as u64) as i64,
    ))
}

fn m_get_memory_usage(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let kind = arg_int(args, 0, 2);
    let mut inner = state(object)?.lock();
    let usage = inner.device_mut()?.memory_usage();
    let value = match kind {
        MEMORY_TEXTURES => usage.textures,
        MEMORY_BUFFERS => usage.buffers,
        _ => usage.total(),
    };
    Ok(Variant::Int(value.min(i64::MAX as u64) as i64))
}

fn m_get_driver_total_memory(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut inner = state(object)?.lock();
    let usage = inner.device_mut()?.memory_usage();
    Ok(Variant::Int(usage.total().min(i64::MAX as u64) as i64))
}

fn m_get_device_allocation_count(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    let inner = state(object)?.lock();
    Ok(Variant::Int(inner.resources.len() as i64))
}

struct MethodDef {
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    defaults: Vec<Variant>,
    ret: VariantType,
    call: MethodFn,
}

fn def(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults: Vec::new(),
        ret,
        call,
    }
}

fn with_defaults(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    defaults: Vec<Variant>,
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults,
        ret,
        call,
    }
}

fn rows() -> Vec<MethodDef> {
    use VariantType::*;
    vec![
        def(
            "buffer_clear",
            &[("buffer", Rid), ("offset", Int), ("size_bytes", Int)],
            Int,
            m_buffer_clear,
        ),
        def(
            "buffer_copy",
            &[
                ("src_buffer", Rid),
                ("dst_buffer", Rid),
                ("src_offset", Int),
                ("dst_offset", Int),
                ("size", Int),
            ],
            Int,
            m_buffer_copy,
        ),
        with_defaults(
            "buffer_get_data",
            &[("buffer", Rid), ("offset_bytes", Int), ("size_bytes", Int)],
            vec![Variant::Int(0), Variant::Int(0)],
            PackedByteArray,
            m_buffer_get_data,
        ),
        def(
            "buffer_update",
            &[
                ("buffer", Rid),
                ("offset", Int),
                ("size_bytes", Int),
                ("data", PackedByteArray),
            ],
            Int,
            m_buffer_update,
        ),
        with_defaults(
            "vertex_buffer_create",
            &[
                ("size_bytes", Int),
                ("data", PackedByteArray),
                ("creation_bits", Int),
            ],
            vec![
                Variant::PackedByteArray(bodot_core::variant::PackedByteArray::new()),
                Variant::Int(0),
            ],
            Rid,
            m_vertex_buffer_create,
        ),
        with_defaults(
            "index_buffer_create",
            &[
                ("size_indices", Int),
                ("format", Int),
                ("data", PackedByteArray),
                ("use_restart_indices", Bool),
                ("creation_bits", Int),
            ],
            vec![
                Variant::PackedByteArray(bodot_core::variant::PackedByteArray::new()),
                Variant::Bool(false),
                Variant::Int(0),
            ],
            Rid,
            m_index_buffer_create,
        ),
        with_defaults(
            "uniform_buffer_create",
            &[
                ("size_bytes", Int),
                ("data", PackedByteArray),
                ("creation_bits", Int),
            ],
            vec![
                Variant::PackedByteArray(bodot_core::variant::PackedByteArray::new()),
                Variant::Int(0),
            ],
            Rid,
            m_uniform_buffer_create,
        ),
        with_defaults(
            "storage_buffer_create",
            &[
                ("size_bytes", Int),
                ("data", PackedByteArray),
                ("usage", Int),
                ("creation_bits", Int),
            ],
            vec![
                Variant::PackedByteArray(bodot_core::variant::PackedByteArray::new()),
                Variant::Int(0),
                Variant::Int(0),
            ],
            Rid,
            m_storage_buffer_create,
        ),
        def(
            "vertex_format_create",
            &[("vertex_descriptions", Array)],
            Int,
            m_vertex_format_create,
        ),
        with_defaults(
            "framebuffer_format_create",
            &[("attachments", Array), ("view_count", Int)],
            vec![Variant::Int(1)],
            Int,
            m_framebuffer_format_create,
        ),
        with_defaults(
            "texture_create",
            &[("format", Object), ("view", Object), ("data", Array)],
            vec![
                Variant::Nil,
                Variant::Array(bodot_core::variant::Array::new()),
            ],
            Rid,
            m_texture_create,
        ),
        def(
            "texture_update",
            &[("texture", Rid), ("layer", Int), ("data", PackedByteArray)],
            Int,
            m_texture_update,
        ),
        def(
            "texture_get_data",
            &[("texture", Rid), ("layer", Int)],
            PackedByteArray,
            m_texture_get_data,
        ),
        def(
            "texture_clear",
            &[
                ("texture", Rid),
                ("color", Color),
                ("base_mipmap", Int),
                ("mipmap_count", Int),
                ("base_layer", Int),
                ("layer_count", Int),
            ],
            Int,
            m_texture_clear,
        ),
        def(
            "texture_is_valid",
            &[("texture", Rid)],
            Bool,
            m_texture_is_valid,
        ),
        def(
            "sampler_create",
            &[("state", Object)],
            Rid,
            m_sampler_create,
        ),
        def(
            "uniform_set_create",
            &[("uniforms", Array), ("shader", Rid), ("set_index", Int)],
            Rid,
            m_uniform_set_create,
        ),
        def(
            "uniform_set_is_valid",
            &[("uniform_set", Rid)],
            Bool,
            m_uniform_set_is_valid,
        ),
        with_defaults(
            "shader_create_from_spirv",
            &[("spirv_data", Object), ("name", String)],
            vec![Variant::String("".into())],
            Rid,
            m_shader_create_from_spirv,
        ),
        with_defaults(
            "render_pipeline_create",
            &[
                ("shader", Rid),
                ("framebuffer_format", Int),
                ("vertex_format", Int),
                ("primitive", Int),
                ("rasterization_state", Object),
                ("multisample_state", Object),
                ("stencil_state", Object),
                ("color_blend_state", Object),
                ("dynamic_state_flags", Int),
                ("for_render_pass", Int),
                ("specialization_constants", Array),
            ],
            vec![
                Variant::Int(0),
                Variant::Int(0),
                Variant::Array(bodot_core::variant::Array::new()),
            ],
            Rid,
            m_render_pipeline_create,
        ),
        def(
            "render_pipeline_is_valid",
            &[("render_pipeline", Rid)],
            Bool,
            m_render_pipeline_is_valid,
        ),
        with_defaults(
            "vertex_array_create",
            &[
                ("vertex_count", Int),
                ("vertex_format", Int),
                ("src_buffers", Array),
                ("offsets", PackedInt64Array),
            ],
            vec![Variant::PackedInt64Array(
                bodot_core::variant::PackedInt64Array::new(),
            )],
            Rid,
            m_vertex_array_create,
        ),
        def(
            "index_array_create",
            &[
                ("index_buffer", Rid),
                ("index_offset", Int),
                ("index_count", Int),
            ],
            Rid,
            m_index_array_create,
        ),
        def("free_rid", &[("rid", Rid)], Nil, m_free_rid),
        def("get_device_name", &[], String, m_get_device_name),
        def(
            "get_device_vendor_name",
            &[],
            String,
            m_get_device_vendor_name,
        ),
        def(
            "get_device_total_memory",
            &[],
            Int,
            m_get_device_total_memory,
        ),
        def(
            "get_memory_usage",
            &[("type", Int)],
            Int,
            m_get_memory_usage,
        ),
        def(
            "get_driver_total_memory",
            &[],
            Int,
            m_get_driver_total_memory,
        ),
        def(
            "get_device_allocation_count",
            &[],
            Int,
            m_get_device_allocation_count,
        ),
    ]
}

fn constants() -> &'static [(&'static str, i64)] {
    &[
        ("MEMORY_TEXTURES", 0),
        ("MEMORY_BUFFERS", 1),
        ("MEMORY_TOTAL", 2),
        ("TEXTURE_TYPE_2D", 1),
        ("TEXTURE_TYPE_2D_ARRAY", 3),
        ("TEXTURE_SAMPLES_1", 0),
        ("TEXTURE_USAGE_SAMPLING_BIT", 1),
        ("TEXTURE_USAGE_COLOR_ATTACHMENT_BIT", 2),
        ("TEXTURE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT", 4),
        ("TEXTURE_USAGE_STORAGE_BIT", 8),
        ("TEXTURE_USAGE_CPU_READ_BIT", 32),
        ("TEXTURE_USAGE_CAN_UPDATE_BIT", 64),
        ("TEXTURE_USAGE_CAN_COPY_FROM_BIT", 128),
        ("TEXTURE_USAGE_CAN_COPY_TO_BIT", 256),
        ("INDEX_BUFFER_FORMAT_UINT16", 0),
        ("INDEX_BUFFER_FORMAT_UINT32", 1),
        ("RENDER_PRIMITIVE_POINTS", 0),
        ("RENDER_PRIMITIVE_LINES", 1),
        ("RENDER_PRIMITIVE_LINESTRIPS", 3),
        ("RENDER_PRIMITIVE_TRIANGLES", 5),
        ("RENDER_PRIMITIVE_TRIANGLE_STRIPS", 7),
        ("POLYGON_FRONT_FACE_CLOCKWISE", 0),
        ("POLYGON_FRONT_FACE_COUNTER_CLOCKWISE", 1),
        ("POLYGON_CULL_DISABLED", 0),
        ("POLYGON_CULL_FRONT", 1),
        ("POLYGON_CULL_BACK", 2),
        ("DATA_FORMAT_R8_UNORM", 8),
        ("DATA_FORMAT_R8G8_UNORM", 15),
        ("DATA_FORMAT_R8G8B8A8_UNORM", 36),
        ("DATA_FORMAT_R8G8B8A8_SRGB", 42),
        ("DATA_FORMAT_B8G8R8A8_UNORM", 43),
        ("DATA_FORMAT_B8G8R8A8_SRGB", 49),
        ("DATA_FORMAT_R16G16B16A16_SFLOAT", 96),
        ("DATA_FORMAT_R32_SFLOAT", 99),
        ("VERTEX_FREQUENCY_VERTEX", 0),
        ("VERTEX_FREQUENCY_INSTANCE", 1),
        ("INVALID_ID", -1),
    ]
}

/// Registers `RenderingDevice`. Idempotent and safe from every initializer.
pub fn init_rendering_device_class() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        let mut builder = ClassInfo::new("RenderingDevice", Some("Object"))
            .constructor(|| Box::new(RenderingDeviceState::default()));
        for (name, value) in constants() {
            builder = builder.constant(name, *value);
        }
        for method_def in rows() {
            let info = if method_def.defaults.is_empty() {
                method(
                    method_def.name,
                    method_def.args,
                    method_def.ret,
                    method_def.call,
                )
            } else {
                method_with_defaults(
                    method_def.name,
                    method_def.args,
                    &method_def.defaults,
                    method_def.ret,
                    method_def.call,
                )
            };
            builder = builder.method(info);
        }
        register_class(builder).expect("RenderingDevice class registers");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> bodot_core::object::ObjectHandle {
        crate::rendering::reset_for_tests();
        crate::rendering::init_rendering();
        Object::new("RenderingDevice").expect("RenderingDevice is registered")
    }

    fn class_object(
        class: &str,
        properties: &[(&str, Variant)],
    ) -> bodot_core::object::ObjectHandle {
        let object = Object::new(class).expect("class is registered");
        {
            let mut object = object.lock().expect("object lock");
            for (name, value) in properties {
                object.set(name, value.clone());
            }
        }
        object
    }

    fn object_variant(object: &bodot_core::object::ObjectHandle) -> Variant {
        let id = object
            .lock()
            .expect("object lock")
            .get_instance_id()
            .get_id();
        Variant::Object(id)
    }

    fn as_rid(value: Variant) -> Rid {
        match value {
            Variant::Rid(rid) => rid,
            other => panic!("expected RID, got {other:?}"),
        }
    }

    #[test]
    fn class_round_trips_buffers_and_textures() {
        let _guard = crate::rendering::test_lock();
        let device = device();
        let mut device = device.lock().expect("device lock");

        let bytes = PackedByteArray(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        let buffer = as_rid(
            device
                .call(
                    "vertex_buffer_create",
                    &[
                        Variant::Int(8),
                        Variant::PackedByteArray(bytes.clone()),
                        Variant::Int(0),
                    ],
                )
                .expect("vertex buffer"),
        );
        device
            .call(
                "buffer_update",
                &[
                    Variant::Rid(buffer),
                    Variant::Int(4),
                    Variant::Int(4),
                    Variant::PackedByteArray(PackedByteArray(vec![9, 10, 11, 12])),
                ],
            )
            .expect("buffer update");
        let read = device
            .call(
                "buffer_get_data",
                &[Variant::Rid(buffer), Variant::Int(0), Variant::Int(8)],
            )
            .expect("buffer read");
        assert_eq!(
            read,
            Variant::PackedByteArray(PackedByteArray(vec![1, 2, 3, 4, 9, 10, 11, 12]))
        );

        let index_bytes = vec![0u8; 12];
        let index_buffer = as_rid(
            device
                .call(
                    "index_buffer_create",
                    &[
                        Variant::Int(6),
                        Variant::Int(0),
                        Variant::PackedByteArray(PackedByteArray(index_bytes)),
                        Variant::Bool(false),
                        Variant::Int(0),
                    ],
                )
                .expect("index buffer"),
        );
        let index_array = as_rid(
            device
                .call(
                    "index_array_create",
                    &[Variant::Rid(index_buffer), Variant::Int(0), Variant::Int(6)],
                )
                .expect("uint16 index array"),
        );

        let format = class_object(
            "RDTextureFormat",
            &[
                ("texture_type", Variant::Int(TEXTURE_TYPE_2D)),
                ("width", Variant::Int(2)),
                ("height", Variant::Int(2)),
                ("mipmaps", Variant::Int(1)),
                ("array_layers", Variant::Int(1)),
                ("samples", Variant::Int(0)),
                ("format", Variant::Int(36)),
                ("usage_bits", Variant::Int(1 | 64 | 128)),
            ],
        );
        let pixels = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ];
        let texture = as_rid(
            device
                .call(
                    "texture_create",
                    &[
                        object_variant(&format),
                        Variant::Nil,
                        Variant::Array(bodot_core::variant::Array::from_vec(vec![
                            Variant::PackedByteArray(PackedByteArray(pixels.clone())),
                        ])),
                    ],
                )
                .expect("texture create"),
        );
        let read = device
            .call(
                "texture_get_data",
                &[Variant::Rid(texture), Variant::Int(0)],
            )
            .expect("texture read");
        assert_eq!(read, Variant::PackedByteArray(PackedByteArray(pixels)));
        assert_eq!(
            device
                .call("texture_is_valid", &[Variant::Rid(texture)])
                .expect("texture valid"),
            Variant::Bool(true)
        );

        let replacement = vec![7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22];
        device
            .call(
                "texture_update",
                &[
                    Variant::Rid(texture),
                    Variant::Int(0),
                    Variant::PackedByteArray(PackedByteArray(replacement.clone())),
                ],
            )
            .expect("texture update");
        assert_eq!(
            device
                .call(
                    "texture_get_data",
                    &[Variant::Rid(texture), Variant::Int(0)]
                )
                .expect("texture read after update"),
            Variant::PackedByteArray(PackedByteArray(replacement))
        );
        device
            .call(
                "texture_clear",
                &[
                    Variant::Rid(texture),
                    Variant::Color(Color::new(0.0, 0.0, 0.0, 1.0)),
                    Variant::Int(0),
                    Variant::Int(1),
                    Variant::Int(0),
                    Variant::Int(1),
                ],
            )
            .expect("texture clear");
        let cleared = device
            .call(
                "texture_get_data",
                &[Variant::Rid(texture), Variant::Int(0)],
            )
            .expect("texture read after clear");
        assert_eq!(
            cleared,
            Variant::PackedByteArray(PackedByteArray(
                (0..4).flat_map(|_| [0, 0, 0, 255]).collect(),
            ))
        );

        assert!(!device
            .call("get_device_name", &[])
            .expect("device name")
            .as_string()
            .is_empty());
        assert!(!device
            .call("get_device_vendor_name", &[])
            .expect("device vendor")
            .as_string()
            .is_empty());
        assert!(
            device
                .call("get_device_total_memory", &[])
                .expect("device memory")
                .as_int()
                > 0
        );
        assert!(
            device
                .call("get_device_allocation_count", &[])
                .expect("allocation count")
                .as_int()
                >= 2
        );

        let usage = device
            .call("get_memory_usage", &[Variant::Int(2)])
            .expect("memory usage");
        assert!(usage.as_int() > 0);

        device
            .call("free_rid", &[Variant::Rid(index_array)])
            .expect("free index array");
        device
            .call("free_rid", &[Variant::Rid(index_buffer)])
            .expect("free index buffer");
        device
            .call("free_rid", &[Variant::Rid(texture)])
            .expect("free texture");
        device
            .call("free_rid", &[Variant::Rid(buffer)])
            .expect("free buffer");
    }

    #[test]
    fn class_binds_a_textured_uniform_set() {
        let _guard = crate::rendering::test_lock();
        let device = device();
        let mut device = device.lock().expect("device lock");

        let shader_data = class_object(
            "RDShaderSPIRV",
            &[
                (
                    "bytecode_vertex",
                    Variant::PackedByteArray(PackedByteArray(
                        include_bytes!("../../shaders/canvas2d_textured.vert.spv").to_vec(),
                    )),
                ),
                (
                    "bytecode_fragment",
                    Variant::PackedByteArray(PackedByteArray(
                        include_bytes!("../../shaders/canvas2d_textured.frag.spv").to_vec(),
                    )),
                ),
            ],
        );
        let shader = as_rid(
            device
                .call(
                    "shader_create_from_spirv",
                    &[object_variant(&shader_data), Variant::String("".into())],
                )
                .expect("shader create"),
        );

        let sampler_state = class_object(
            "RDSamplerState",
            &[
                ("mag_filter", Variant::Int(0)),
                ("min_filter", Variant::Int(0)),
            ],
        );
        let sampler = as_rid(
            device
                .call("sampler_create", &[object_variant(&sampler_state)])
                .expect("sampler create"),
        );

        let format = class_object(
            "RDTextureFormat",
            &[
                ("texture_type", Variant::Int(TEXTURE_TYPE_2D)),
                ("width", Variant::Int(1)),
                ("height", Variant::Int(1)),
                ("format", Variant::Int(36)),
                ("usage_bits", Variant::Int(1 | 64 | 128)),
            ],
        );
        let texture = as_rid(
            device
                .call(
                    "texture_create",
                    &[
                        object_variant(&format),
                        Variant::Nil,
                        Variant::Array(bodot_core::variant::Array::from_vec(vec![
                            Variant::PackedByteArray(PackedByteArray(vec![255, 0, 255, 255])),
                        ])),
                    ],
                )
                .expect("texture create"),
        );
        let uniform = Object::new("RDUniform").expect("RDUniform is registered");
        {
            let mut uniform = uniform.lock().expect("uniform lock");
            uniform.set("uniform_type", Variant::Int(1));
            uniform.set("binding", Variant::Int(0));
            uniform
                .call("add_id", &[Variant::Rid(sampler)])
                .expect("sampler id");
            uniform
                .call("add_id", &[Variant::Rid(texture)])
                .expect("texture id");
        }
        let set = as_rid(
            device
                .call(
                    "uniform_set_create",
                    &[
                        Variant::Array(bodot_core::variant::Array::from_vec(vec![object_variant(
                            &uniform,
                        )])),
                        Variant::Rid(shader),
                        Variant::Int(0),
                    ],
                )
                .expect("uniform set create"),
        );
        assert_eq!(
            device
                .call("uniform_set_is_valid", &[Variant::Rid(set)])
                .expect("uniform set valid"),
            Variant::Bool(true)
        );

        device
            .call("free_rid", &[Variant::Rid(set)])
            .expect("free set");
        device
            .call("free_rid", &[Variant::Rid(sampler)])
            .expect("free sampler");
        device
            .call("free_rid", &[Variant::Rid(shader)])
            .expect("free shader");
        device
            .call("free_rid", &[Variant::Rid(texture)])
            .expect("free texture");
    }

    #[test]
    fn class_builds_a_real_render_pipeline() {
        let _guard = crate::rendering::test_lock();
        let device = device();
        let mut device = device.lock().expect("device lock");

        let shader_data = class_object(
            "RDShaderSPIRV",
            &[
                (
                    "bytecode_vertex",
                    Variant::PackedByteArray(PackedByteArray(
                        include_bytes!("../../shaders/canvas2d.vert.spv").to_vec(),
                    )),
                ),
                (
                    "bytecode_fragment",
                    Variant::PackedByteArray(PackedByteArray(
                        include_bytes!("../../shaders/canvas2d.frag.spv").to_vec(),
                    )),
                ),
            ],
        );
        let shader = as_rid(
            device
                .call(
                    "shader_create_from_spirv",
                    &[object_variant(&shader_data), Variant::String("".into())],
                )
                .expect("shader create"),
        );

        let position = class_object(
            "RDVertexAttribute",
            &[
                ("binding", Variant::Int(0)),
                ("format", Variant::Int(102)),
                ("frequency", Variant::Int(0)),
                ("location", Variant::Int(0)),
                ("offset", Variant::Int(0)),
                ("stride", Variant::Int(24)),
            ],
        );
        let colour = class_object(
            "RDVertexAttribute",
            &[
                ("binding", Variant::Int(0)),
                ("format", Variant::Int(108)),
                ("frequency", Variant::Int(0)),
                ("location", Variant::Int(1)),
                ("offset", Variant::Int(8)),
                ("stride", Variant::Int(24)),
            ],
        );
        let vertex_format = device
            .call(
                "vertex_format_create",
                &[Variant::Array(bodot_core::variant::Array::from_vec(vec![
                    object_variant(&position),
                    object_variant(&colour),
                ]))],
            )
            .expect("vertex format")
            .as_int();
        let attachment = class_object(
            "RDTextureFormat",
            &[
                ("format", Variant::Int(36)),
                ("samples", Variant::Int(0)),
                ("usage_flags", Variant::Int(2)),
            ],
        );
        let framebuffer_format = device
            .call(
                "framebuffer_format_create",
                &[
                    Variant::Array(bodot_core::variant::Array::from_vec(vec![object_variant(
                        &attachment,
                    )])),
                    Variant::Int(1),
                ],
            )
            .expect("framebuffer format")
            .as_int();
        let pipeline = device
            .call(
                "render_pipeline_create",
                &[
                    Variant::Rid(shader),
                    Variant::Int(framebuffer_format),
                    Variant::Int(vertex_format),
                    Variant::Int(5),
                    Variant::Nil,
                    Variant::Nil,
                    Variant::Nil,
                    Variant::Nil,
                ],
            )
            .expect("pipeline create");
        let pipeline = as_rid(pipeline);
        assert_eq!(
            device
                .call("render_pipeline_is_valid", &[Variant::Rid(pipeline)])
                .expect("pipeline valid"),
            Variant::Bool(true)
        );
        device
            .call("free_rid", &[Variant::Rid(pipeline)])
            .expect("free pipeline");
        device
            .call("free_rid", &[Variant::Rid(shader)])
            .expect("free shader");
    }
}
