//! GPU-resident RenderingServer resources.
//!
//! `RenderingServer` RIDs point at real driver resources here instead of at
//! CPU-side descriptions. Textures, samplers, uniform sets and mesh buffers are
//! created once and survive across frames; the offscreen pass and its pipeline
//! are transient and freed before [`render_viewport`] returns.
//!
//! Upstream keeps the same ownership split in
//! `servers/rendering/renderer_rd/storage_rd/texture_storage.cpp` and
//! `mesh_storage.cpp`. The global `Mutex` matches Godot's single rendering
//! thread; commands that need the device serialize on it.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, OnceLock};

use bodot_core::rid::{Rid, RidAllocator};
use bodot_drivers::{
    BufferId, BufferMemory, BufferUsage, ClearColor, CompareOp, CullMode, DataFormat, DepthState,
    DeviceError, FrontFace, MemoryStats, PipelineDescriptor, PipelineId, Primitive,
    RenderingDevice, SamplerId, SamplerRepeatMode, SamplerState, ShaderId, ShaderStageCode,
    TextureFormat, TextureId, TextureUsage, UniformBinding, UniformSetId, VertexAttribute,
    VertexFormat,
};

use super::gpu_submit::RenderedFrame;
use super::scene;

const SCENE3D_VERTEX: &[u8] = include_bytes!("../../shaders/scene3d.vert.spv");
const SCENE3D_FRAGMENT: &[u8] = include_bytes!("../../shaders/scene3d.frag.spv");

#[derive(Debug)]
pub enum GpuStorageError {
    Device(DeviceError),
    UnknownViewport(Rid),
    EmptyViewport(Rid),
    UnknownTexture(Rid),
    UnknownMesh(Rid),
    InvalidData(String),
}

impl fmt::Display for GpuStorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(error) => write!(f, "{error}"),
            Self::UnknownViewport(rid) => write!(f, "unknown viewport RID {}", rid.get_id()),
            Self::EmptyViewport(rid) => write!(f, "viewport RID {} has no size", rid.get_id()),
            Self::UnknownTexture(rid) => write!(f, "unknown texture RID {}", rid.get_id()),
            Self::UnknownMesh(rid) => write!(f, "unknown mesh RID {}", rid.get_id()),
            Self::InvalidData(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for GpuStorageError {}

impl From<DeviceError> for GpuStorageError {
    fn from(error: DeviceError) -> Self {
        Self::Device(error)
    }
}

struct TextureRecord {
    id: TextureId,
    width: u32,
    height: u32,
}

struct SamplerRecord {
    id: SamplerId,
}

struct UniformSetRecord {
    id: UniformSetId,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct GpuMeshSurface {
    pub primitive: Primitive,
    pub vertex_buffer: BufferId,
    pub index_buffer: BufferId,
    pub vertex_count: u32,
    pub index_count: u32,
}

struct MeshRecord {
    generation: u64,
    surfaces: Vec<GpuMeshSurface>,
}

pub(super) struct GpuStorage {
    device: RenderingDevice,
    textures: RidAllocator<TextureRecord>,
    samplers: RidAllocator<SamplerRecord>,
    uniform_sets: RidAllocator<UniformSetRecord>,
    meshes: HashMap<Rid, MeshRecord>,
    white_texture: TextureId,
    sampler_clamp: SamplerId,
    sampler_repeat: SamplerId,
    scene_shader: ShaderId,
    scene_pipeline: PipelineId,
}

impl GpuStorage {
    fn open() -> Result<Self, GpuStorageError> {
        let mut device = RenderingDevice::new()?;
        let white = device.create_texture_with_data(
            TextureFormat::rgba8(
                1,
                1,
                TextureUsage::SAMPLING | TextureUsage::CAN_UPDATE | TextureUsage::CAN_COPY_FROM,
            ),
            &[vec![255, 255, 255, 255]],
        )?;
        let nearest = SamplerState {
            mag_filter: bodot_drivers::SamplerFilter::Nearest,
            min_filter: bodot_drivers::SamplerFilter::Nearest,
            mip_filter: bodot_drivers::SamplerFilter::Nearest,
            ..SamplerState::default()
        };
        let sampler_clamp = device.create_sampler(nearest)?;
        let sampler_repeat = device.create_sampler(SamplerState {
            repeat_u: SamplerRepeatMode::Repeat,
            repeat_v: SamplerRepeatMode::Repeat,
            ..nearest
        })?;
        let depth_format = device.depth_format();
        let scene_shader = device.create_shader(&[
            ShaderStageCode::vertex(SCENE3D_VERTEX.to_vec()),
            ShaderStageCode::fragment(SCENE3D_FRAGMENT.to_vec()),
        ])?;
        let scene_pipeline = device.create_pipeline(&PipelineDescriptor {
            shader: scene_shader,
            color_format: DataFormat::Rgba8Unorm,
            vertex_stride: 12 * 4,
            vertex_attributes: vec![
                VertexAttribute {
                    location: 0,
                    offset: 0,
                    format: VertexFormat::Float3,
                },
                VertexAttribute {
                    location: 1,
                    offset: 12,
                    format: VertexFormat::Float3,
                },
                VertexAttribute {
                    location: 2,
                    offset: 24,
                    format: VertexFormat::Float4,
                },
                VertexAttribute {
                    location: 3,
                    offset: 40,
                    format: VertexFormat::Float2,
                },
            ],
            primitive: Primitive::Triangles,
            cull_mode: CullMode::Disabled,
            front_face: FrontFace::CounterClockwise,
            depth: Some(DepthState {
                format: depth_format,
                test: true,
                write: true,
                compare: CompareOp::Less,
            }),
            blend: false,
        })?;
        Ok(Self {
            device,
            textures: RidAllocator::new(),
            samplers: RidAllocator::new(),
            uniform_sets: RidAllocator::new(),
            meshes: HashMap::new(),
            white_texture: white,
            sampler_clamp,
            sampler_repeat,
            scene_shader,
            scene_pipeline,
        })
    }

    pub(super) fn device_mut(&mut self) -> &mut RenderingDevice {
        &mut self.device
    }

    pub(super) fn white_texture(&self) -> TextureId {
        self.white_texture
    }

    pub(super) fn scene_shader(&self) -> ShaderId {
        self.scene_shader
    }

    pub(super) fn scene_pipeline(&self) -> PipelineId {
        self.scene_pipeline
    }

    pub(super) fn sampler(&self, repeat: bool) -> SamplerId {
        if repeat {
            self.sampler_repeat
        } else {
            self.sampler_clamp
        }
    }

    pub(super) fn texture(&self, rid: Rid) -> Option<(TextureId, u32, u32)> {
        match self
            .textures
            .with(rid, |texture| (texture.id, texture.width, texture.height))
        {
            Some((id, width, height)) => Some((id, width, height)),
            _ => None,
        }
    }

    pub(super) fn texture_sizes(&self) -> HashMap<Rid, (u32, u32)> {
        let mut sizes = HashMap::new();
        for rid in self.textures.iter_live() {
            if let Some((_, width, height)) = self.texture(rid) {
                sizes.insert(rid, (width, height));
            }
        }
        sizes
    }

    fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<Rid, GpuStorageError> {
        if width == 0 || height == 0 {
            return Err(GpuStorageError::InvalidData(
                "texture dimensions must be greater than zero".to_string(),
            ));
        }
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(GpuStorageError::InvalidData(format!(
                "texture {width}x{height} needs {expected} RGBA bytes, got {}",
                pixels.len()
            )));
        }
        let id = self.device.create_texture_with_data(
            TextureFormat::rgba8(
                width,
                height,
                TextureUsage::SAMPLING | TextureUsage::CAN_UPDATE | TextureUsage::CAN_COPY_FROM,
            ),
            &[pixels.to_vec()],
        )?;
        Ok(self.textures.allocate(TextureRecord { id, width, height }))
    }

    fn update_texture(
        &mut self,
        rid: Rid,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), GpuStorageError> {
        let Some((id, target_width, target_height)) = self.texture(rid) else {
            return Err(GpuStorageError::UnknownTexture(rid));
        };
        if (width, height) != (target_width, target_height) {
            return Err(GpuStorageError::InvalidData(format!(
                "texture is {target_width}x{target_height}, update is {width}x{height}"
            )));
        }
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(GpuStorageError::InvalidData(format!(
                "texture {width}x{height} needs {expected} RGBA bytes, got {}",
                pixels.len()
            )));
        }
        self.device.update_texture(id, 0, pixels)?;
        Ok(())
    }

    fn read_texture(&mut self, rid: Rid) -> Result<Vec<u8>, GpuStorageError> {
        let Some((id, _, _)) = self.texture(rid) else {
            return Err(GpuStorageError::UnknownTexture(rid));
        };
        Ok(self.device.texture_data(id, 0)?)
    }

    fn free_texture(&mut self, rid: Rid) {
        if let Some(record) = self.textures.free(rid) {
            self.device.free_texture(record.id);
        }
    }

    fn create_sampler(&mut self, state: SamplerState) -> Result<Rid, GpuStorageError> {
        let id = self.device.create_sampler(state)?;
        Ok(self.samplers.allocate(SamplerRecord { id }))
    }

    fn free_sampler(&mut self, rid: Rid) {
        if let Some(record) = self.samplers.free(rid) {
            self.device.free_sampler(record.id);
        }
    }

    fn create_uniform_set(
        &mut self,
        shader: ShaderId,
        set: u32,
        bindings: &[UniformBinding],
    ) -> Result<Rid, GpuStorageError> {
        let id = self.device.create_uniform_set(shader, set, bindings)?;
        Ok(self.uniform_sets.allocate(UniformSetRecord { id }))
    }

    fn free_uniform_set(&mut self, rid: Rid) {
        if let Some(record) = self.uniform_sets.free(rid) {
            self.device.free_uniform_set(record.id);
        }
    }

    fn upload_surface(
        &mut self,
        surface: &scene::MeshSurface,
    ) -> Result<GpuMeshSurface, GpuStorageError> {
        let primitive = primitive(surface.primitive)?;
        let vertices = encode_vertices(&surface.vertices);
        let vertex_buffer = self.device.create_buffer_with_data(
            vertices.len() as u64,
            &vertices,
            BufferUsage::VERTEX,
            BufferMemory::Gpu,
        )?;
        let indices = if surface.indices.is_empty() {
            (0..surface.vertices.len() as u32).collect()
        } else {
            surface.indices.clone()
        };
        let index_bytes: Vec<u8> = indices
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
        let index_buffer = match self.device.create_buffer_with_data(
            index_bytes.len() as u64,
            &index_bytes,
            BufferUsage::INDEX,
            BufferMemory::Gpu,
        ) {
            Ok(buffer) => buffer,
            Err(error) => {
                self.device.free_buffer(vertex_buffer);
                return Err(error.into());
            }
        };
        Ok(GpuMeshSurface {
            primitive,
            vertex_buffer,
            index_buffer,
            vertex_count: surface.vertices.len() as u32,
            index_count: indices.len() as u32,
        })
    }

    pub(super) fn ensure_mesh(&mut self, mesh: Rid) -> Result<(), GpuStorageError> {
        let generation = scene::mesh_generation(mesh).ok_or(GpuStorageError::UnknownMesh(mesh))?;
        if self
            .meshes
            .get(&mesh)
            .is_some_and(|record| record.generation == generation)
        {
            return Ok(());
        }
        let (_, surfaces) = scene::mesh_surfaces(mesh).ok_or(GpuStorageError::UnknownMesh(mesh))?;
        let mut uploaded = Vec::with_capacity(surfaces.len());
        for surface in &surfaces {
            match self.upload_surface(surface) {
                Ok(surface) => uploaded.push(surface),
                Err(error) => {
                    for surface in uploaded {
                        self.free_surface(surface);
                    }
                    return Err(error);
                }
            }
        }
        if let Some(previous) = self.meshes.insert(
            mesh,
            MeshRecord {
                generation,
                surfaces: uploaded,
            },
        ) {
            self.free_record(previous);
        }
        Ok(())
    }

    pub(super) fn mesh_draw_surfaces(&self, mesh: Rid) -> Option<Vec<GpuMeshSurface>> {
        self.meshes.get(&mesh).map(|record| record.surfaces.clone())
    }

    fn mesh_surface_info(&self, mesh: Rid, surface: usize) -> Option<(u32, u32)> {
        self.meshes
            .get(&mesh)
            .and_then(|record| record.surfaces.get(surface))
            .map(|surface| (surface.vertex_count, surface.index_count))
    }

    fn free_surface(&mut self, surface: GpuMeshSurface) {
        self.device.free_buffer(surface.vertex_buffer);
        self.device.free_buffer(surface.index_buffer);
    }

    fn free_record(&mut self, record: MeshRecord) {
        for surface in record.surfaces {
            self.free_surface(surface);
        }
    }

    fn free_mesh(&mut self, mesh: Rid) {
        if let Some(record) = self.meshes.remove(&mesh) {
            self.free_record(record);
        }
    }

    fn allocation_count(&self) -> usize {
        let mesh_buffers: usize = self
            .meshes
            .values()
            .map(|mesh| mesh.surfaces.len() * 2)
            .sum();
        self.textures.len() + self.samplers.len() + self.uniform_sets.len() + mesh_buffers
    }
}

fn encode_vertices(vertices: &[scene::MeshVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vertices.len() * 12 * 4);
    for vertex in vertices {
        for value in [
            vertex.position.x,
            vertex.position.y,
            vertex.position.z,
            vertex.normal.x,
            vertex.normal.y,
            vertex.normal.z,
            vertex.color.r,
            vertex.color.g,
            vertex.color.b,
            vertex.color.a,
            vertex.uv.x,
            vertex.uv.y,
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}

fn primitive(primitive: scene::MeshPrimitive) -> Result<Primitive, GpuStorageError> {
    match primitive {
        scene::MeshPrimitive::Points => Ok(Primitive::Points),
        scene::MeshPrimitive::Lines => Ok(Primitive::Lines),
        scene::MeshPrimitive::LineStrip => Ok(Primitive::LineStrip),
        scene::MeshPrimitive::Triangles => Ok(Primitive::Triangles),
        scene::MeshPrimitive::TriangleStrip => Ok(Primitive::TriangleStrip),
    }
}

fn storage() -> &'static Mutex<Option<GpuStorage>> {
    static STORAGE: OnceLock<Mutex<Option<GpuStorage>>> = OnceLock::new();
    STORAGE.get_or_init(|| Mutex::new(None))
}

fn with_existing_storage<T>(
    run: impl FnOnce(&mut GpuStorage) -> Result<T, GpuStorageError>,
) -> Result<Option<T>, GpuStorageError> {
    let mut guard = storage()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match guard.as_mut() {
        Some(storage) => run(storage).map(Some),
        None => Ok(None),
    }
}

fn with_storage<T>(
    run: impl FnOnce(&mut GpuStorage) -> Result<T, GpuStorageError>,
) -> Result<T, GpuStorageError> {
    let mut guard = storage()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none() {
        *guard = Some(GpuStorage::open()?);
    }
    run(guard.as_mut().expect("storage initialized"))
}

pub fn texture_2d_create(width: u32, height: u32, pixels: &[u8]) -> Result<Rid, GpuStorageError> {
    with_storage(|storage| storage.create_texture(width, height, pixels))
}

pub fn texture_2d_update(
    rid: Rid,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<(), GpuStorageError> {
    with_storage(|storage| storage.update_texture(rid, width, height, pixels))
}

pub fn texture_2d_get(rid: Rid) -> Result<Vec<u8>, GpuStorageError> {
    with_storage(|storage| storage.read_texture(rid))
}

pub fn texture_2d_free(rid: Rid) {
    let _ = with_storage(|storage| {
        storage.free_texture(rid);
        Ok(())
    });
}

pub fn texture_size(rid: Rid) -> Option<(u32, u32)> {
    with_storage(|storage| {
        Ok(storage
            .texture(rid)
            .map(|(_, width, height)| (width, height)))
    })
    .ok()
    .flatten()
}

pub fn texture_2d_is_valid(rid: Rid) -> bool {
    with_storage(|storage| Ok(storage.texture(rid).is_some())).unwrap_or(false)
}

pub fn sampler_create(state: SamplerState) -> Result<Rid, GpuStorageError> {
    with_storage(|storage| storage.create_sampler(state))
}

pub fn sampler_free(rid: Rid) {
    let _ = with_storage(|storage| {
        storage.free_sampler(rid);
        Ok(())
    });
}

pub fn uniform_set_create(
    shader: ShaderId,
    set: u32,
    bindings: &[UniformBinding],
) -> Result<Rid, GpuStorageError> {
    with_storage(|storage| storage.create_uniform_set(shader, set, bindings))
}

pub fn uniform_set_free(rid: Rid) {
    let _ = with_storage(|storage| {
        storage.free_uniform_set(rid);
        Ok(())
    });
}

pub fn mesh_add_surface(mesh: Rid, surface: scene::MeshSurface) -> Result<(), GpuStorageError> {
    scene::mesh_add_surface(mesh, surface).map_err(GpuStorageError::InvalidData)
}

pub fn mesh_upload(mesh: Rid) -> Result<(), GpuStorageError> {
    with_storage(|storage| storage.ensure_mesh(mesh))
}

pub fn mesh_surface_info(mesh: Rid, surface: usize) -> Option<(u32, u32)> {
    with_storage(|storage| Ok(storage.mesh_surface_info(mesh, surface)))
        .ok()
        .flatten()
}

pub fn mesh_free(mesh: Rid) {
    let _ = with_existing_storage(|storage| {
        storage.free_mesh(mesh);
        Ok(())
    });
}

/// Live GPU allocations, excluding the device's permanent white texture and
/// samplers. Tests use this to prove a create/free cycle leaks nothing.
pub fn allocation_count() -> Result<usize, GpuStorageError> {
    with_storage(|storage| Ok(storage.allocation_count()))
}

pub fn memory_stats() -> Result<MemoryStats, GpuStorageError> {
    with_storage(|storage| Ok(storage.device.memory_usage()))
}

/// Renders one viewport into an RGBA8 buffer through the resident resources.
pub fn render_viewport(viewport: Rid, clear: ClearColor) -> Result<RenderedFrame, GpuStorageError> {
    with_storage(|storage| super::gpu_submit::submit_with_storage(storage, viewport, clear))
}
