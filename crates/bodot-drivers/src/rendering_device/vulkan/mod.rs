//! Vulkan RenderingDevice backend.
//!
//! Upstream `drivers/vulkan/rendering_device_driver_vulkan.cpp` sits on the
//! Vulkan context driver and delegates memory, image layouts and command
//! recording to VMA and helper classes. Bodot starts with direct
//! `vkAllocateMemory` ownership and one graphics queue. That is enough to make
//! the first offscreen frame real; descriptor sets, compute, transfer queues
//! and an allocator arrive with the renderer that needs them.
//!
//! Every `unsafe` block here is a Vulkan FFI call. Handles are created and
//! destroyed by this module, command buffers are reset only after the previous
//! submission has completed, and mapped memory is unmapped before the owning
//! resource is freed.

mod bindings;
mod pipeline;
mod resources;

use std::collections::HashMap;
use std::ffi::{CStr, CString};

use ash::{vk, Device, Entry, Instance};

use super::types::{
    BufferId, BufferMemory, BufferUsage, ClearColor, DataFormat, DescriptorSetLayout, DeviceError,
    DeviceInfo, MemoryStats, PipelineDescriptor, PipelineId, SamplerId, SamplerState, ShaderId,
    TextureFormat, TextureId, TextureUsage, UniformBinding, UniformSetId,
};
use super::{DeviceResult, RenderingBackend};

const API_VERSION: u32 = vk::make_api_version(0, 1, 2, 0);

struct BufferResource {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    size: u64,
    allocation_size: u64,
    usage: BufferUsage,
    host_visible: bool,
}

struct TextureResource {
    image: vk::Image,
    memory: vk::DeviceMemory,
    allocation_size: u64,
    view: vk::ImageView,
    framebuffer: Option<vk::Framebuffer>,
    format: TextureFormat,
    layout: vk::ImageLayout,
}

struct StageResource {
    stage: vk::ShaderStageFlags,
    module: vk::ShaderModule,
    entry: CString,
}

struct ShaderResource {
    stages: Vec<StageResource>,
    descriptor_layouts: Vec<vk::DescriptorSetLayout>,
    descriptor_sets: Vec<DescriptorSetLayout>,
}

struct PipelineResource {
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
}

struct SamplerResource {
    sampler: vk::Sampler,
}

struct UniformSetResource {
    set: vk::DescriptorSet,
    pool: vk::DescriptorPool,
    set_index: u32,
}

#[derive(Default)]
struct InitGuard {
    instance: Option<Instance>,
    device: Option<Device>,
    command_pool: Option<vk::CommandPool>,
}

impl InitGuard {
    fn take(&mut self) -> (Instance, Device, vk::CommandPool) {
        (
            self.instance.take().expect("instance initialized"),
            self.device.take().expect("device initialized"),
            self.command_pool.take().expect("command pool initialized"),
        )
    }
}

impl Drop for InitGuard {
    fn drop(&mut self) {
        // SAFETY: each handle is destroyed only after the objects that depend
        // on it, in the same order as VulkanDevice::drop.
        unsafe {
            if let Some(pool) = self.command_pool.take() {
                if let Some(device) = self.device.as_ref() {
                    device.destroy_command_pool(pool, None);
                }
            }
            if let Some(device) = self.device.take() {
                device.destroy_device(None);
            }
            if let Some(instance) = self.instance.take() {
                instance.destroy_instance(None);
            }
        }
    }
}

/// Vulkan implementation of [`RenderingBackend`].
pub struct VulkanDevice {
    _entry: Entry,
    instance: Instance,
    physical_device: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    command_pool: vk::CommandPool,
    command: vk::CommandBuffer,
    command_recording: bool,
    command_recorded: bool,
    active_texture: Option<TextureId>,
    active_depth: Option<TextureId>,
    active_framebuffer: Option<vk::Framebuffer>,
    depth_format: DataFormat,
    buffers: HashMap<BufferId, BufferResource>,
    textures: HashMap<TextureId, TextureResource>,
    shaders: HashMap<ShaderId, ShaderResource>,
    pipelines: HashMap<PipelineId, PipelineResource>,
    samplers: HashMap<SamplerId, SamplerResource>,
    uniform_sets: HashMap<UniformSetId, UniformSetResource>,
    render_passes: HashMap<(DataFormat, Option<DataFormat>), vk::RenderPass>,
    next_id: u64,
    buffer_bytes: u64,
    texture_bytes: u64,
    info: DeviceInfo,
}

impl VulkanDevice {
    pub fn new() -> DeviceResult<Self> {
        // SAFETY: `Entry::linked` resolves the Vulkan loader; all subsequent
        // creation is checked for a successful VkResult.
        // SAFETY: loading the Vulkan loader is process-global and the entry
        // point is dropped with the device only after all child handles.
        let entry = unsafe { Entry::load() }.map_err(|error| {
            DeviceError::NoVulkanDevice(format!("could not load libvulkan: {error}"))
        })?;
        let app_name = c"Bodot";
        let engine_name = c"Bodot";
        let app_info = vk::ApplicationInfo::default()
            .application_name(app_name)
            .application_version(vk::make_api_version(0, 0, 1, 0))
            .engine_name(engine_name)
            .engine_version(vk::make_api_version(0, 0, 1, 0))
            .api_version(API_VERSION);
        let instance_info = vk::InstanceCreateInfo::default().application_info(&app_info);

        let mut guard = InitGuard::default();
        // SAFETY: `instance_info` is valid for the duration of the call.
        let instance = unsafe { entry.create_instance(&instance_info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateInstance", error))?;
        guard.instance = Some(instance);

        let (physical_device, queue_family) =
            pick_physical_device(guard.instance.as_ref().expect("instance initialized"))?;
        let instance = guard.instance.as_ref().expect("instance initialized");
        let depth_format = choose_depth_format(instance, physical_device);
        // SAFETY: `physical_device` belongs to the live instance.
        let properties = unsafe { instance.get_physical_device_properties(physical_device) };
        // SAFETY: same lifetime rule as above.
        let memory_properties =
            unsafe { instance.get_physical_device_memory_properties(physical_device) };
        let total_device_memory = memory_properties.memory_heaps
            [..memory_properties.memory_heap_count as usize]
            .iter()
            .map(|heap| heap.size)
            .sum();
        let info = device_info(&properties, total_device_memory);

        let priority = [1.0f32];
        let queue_info = vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family)
            .queue_priorities(&priority);
        let queue_infos = [queue_info];
        let device_info = vk::DeviceCreateInfo::default().queue_create_infos(&queue_infos);
        // SAFETY: the instance is live and the queue description is valid.
        let device = unsafe {
            guard
                .instance
                .as_ref()
                .expect("instance initialized")
                .create_device(physical_device, &device_info, None)
        }
        .map_err(|error| DeviceError::vulkan("vkCreateDevice", error))?;
        guard.device = Some(device);
        let queue = unsafe {
            guard
                .device
                .as_ref()
                .expect("device initialized")
                .get_device_queue(queue_family, 0)
        };

        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(queue_family)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        let command_pool = unsafe {
            guard
                .device
                .as_ref()
                .expect("device initialized")
                .create_command_pool(&pool_info, None)
        }
        .map_err(|error| DeviceError::vulkan("vkCreateCommandPool", error))?;
        guard.command_pool = Some(command_pool);
        let command = allocate_primary_command_buffer(
            guard.device.as_ref().expect("device initialized"),
            command_pool,
        )?;

        let (instance, device, command_pool) = guard.take();
        Ok(Self {
            _entry: entry,
            instance,
            physical_device,
            device,
            queue,
            command_pool,
            command,
            command_recording: false,
            command_recorded: false,
            active_texture: None,
            active_depth: None,
            active_framebuffer: None,
            depth_format,
            buffers: HashMap::new(),
            textures: HashMap::new(),
            shaders: HashMap::new(),
            pipelines: HashMap::new(),
            samplers: HashMap::new(),
            uniform_sets: HashMap::new(),
            render_passes: HashMap::new(),
            next_id: 1,
            buffer_bytes: 0,
            texture_bytes: 0,
            info,
        })
    }

    fn allocate_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn find_memory_type(
        &self,
        type_bits: u32,
        required: vk::MemoryPropertyFlags,
    ) -> DeviceResult<u32> {
        // SAFETY: the physical device is live.
        let memory = unsafe {
            self.instance
                .get_physical_device_memory_properties(self.physical_device)
        };
        for index in 0..memory.memory_type_count {
            let supports_type = type_bits & (1 << index) != 0;
            let has_properties = memory.memory_types[index as usize]
                .property_flags
                .contains(required);
            if supports_type && has_properties {
                return Ok(index);
            }
        }
        Err(DeviceError::NoVulkanDevice(format!(
            "no memory type with {required:?}"
        )))
    }

    fn allocate_device_memory(
        &self,
        requirements: vk::MemoryRequirements,
        properties: vk::MemoryPropertyFlags,
    ) -> DeviceResult<vk::DeviceMemory> {
        let type_index = self.find_memory_type(requirements.memory_type_bits, properties)?;
        let info = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(type_index);
        // SAFETY: the device is live and `info` is a complete allocation.
        unsafe { self.device.allocate_memory(&info, None) }
            .map_err(|error| DeviceError::vulkan("vkAllocateMemory", error))
    }

    fn allocate_command_buffer(&self) -> DeviceResult<vk::CommandBuffer> {
        allocate_primary_command_buffer(&self.device, self.command_pool)
    }

    fn begin_one_shot(&self, command: vk::CommandBuffer) -> DeviceResult<()> {
        let info = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: the command buffer is allocated from this device's pool and
        // is not recording.
        unsafe { self.device.begin_command_buffer(command, &info) }
            .map_err(|error| DeviceError::vulkan("vkBeginCommandBuffer", error))
    }

    fn submit_and_wait(&self, command: vk::CommandBuffer) -> DeviceResult<()> {
        let fence_info = vk::FenceCreateInfo::default();
        // SAFETY: the device is live and the command buffer has been ended.
        let fence = unsafe { self.device.create_fence(&fence_info, None) }
            .map_err(|error| DeviceError::vulkan("vkCreateFence", error))?;
        let commands = [command];
        let submit = vk::SubmitInfo::default().command_buffers(&commands);
        let submits = [submit];
        // SAFETY: the fence is unsignaled and the queue belongs to this device.
        let submit_result = unsafe { self.device.queue_submit(self.queue, &submits, fence) };
        if let Err(error) = submit_result {
            unsafe { self.device.destroy_fence(fence, None) };
            return Err(DeviceError::vulkan("vkQueueSubmit", error));
        }
        // SAFETY: waiting on a fence created by this device.
        let wait_result = unsafe { self.device.wait_for_fences(&[fence], true, u64::MAX) };
        unsafe { self.device.destroy_fence(fence, None) };
        wait_result.map_err(|error| DeviceError::vulkan("vkWaitForFences", error))
    }

    fn one_shot<F>(&self, record: F) -> DeviceResult<()>
    where
        F: FnOnce(vk::CommandBuffer) -> DeviceResult<()>,
    {
        let command = self.allocate_command_buffer()?;
        let result = (|| {
            self.begin_one_shot(command)?;
            record(command)?;
            // SAFETY: the command buffer is recording.
            unsafe { self.device.end_command_buffer(command) }
                .map_err(|error| DeviceError::vulkan("vkEndCommandBuffer", error))?;
            self.submit_and_wait(command)
        })();
        // SAFETY: the command buffer was allocated from this pool.
        unsafe {
            self.device
                .free_command_buffers(self.command_pool, &[command])
        };
        result
    }

    fn texture(&self, id: TextureId) -> DeviceResult<&TextureResource> {
        self.textures.get(&id).ok_or(DeviceError::InvalidResource {
            kind: "texture",
            id: id.0,
        })
    }

    fn texture_mut(&mut self, id: TextureId) -> DeviceResult<&mut TextureResource> {
        self.textures
            .get_mut(&id)
            .ok_or(DeviceError::InvalidResource {
                kind: "texture",
                id: id.0,
            })
    }

    fn buffer(&self, id: BufferId) -> DeviceResult<&BufferResource> {
        self.buffers.get(&id).ok_or(DeviceError::InvalidResource {
            kind: "buffer",
            id: id.0,
        })
    }

    fn shader(&self, id: ShaderId) -> DeviceResult<&ShaderResource> {
        self.shaders.get(&id).ok_or(DeviceError::InvalidResource {
            kind: "shader",
            id: id.0,
        })
    }

    fn pipeline(&self, id: PipelineId) -> DeviceResult<&PipelineResource> {
        self.pipelines.get(&id).ok_or(DeviceError::InvalidResource {
            kind: "pipeline",
            id: id.0,
        })
    }
}

impl Drop for VulkanDevice {
    fn drop(&mut self) {
        // SAFETY: every handle below was created by `self.device`. Pipelines and
        // shader modules are destroyed before the device, textures before the
        // render passes they reference, and the command pool before the device.
        unsafe {
            let _ = self.device.device_wait_idle();
            for (_, resource) in self.pipelines.drain() {
                self.device.destroy_pipeline(resource.pipeline, None);
                self.device.destroy_pipeline_layout(resource.layout, None);
            }
            for (_, resource) in self.shaders.drain() {
                for stage in resource.stages {
                    self.device.destroy_shader_module(stage.module, None);
                }
            }
            for (_, texture) in self.textures.drain() {
                if let Some(framebuffer) = texture.framebuffer {
                    self.device.destroy_framebuffer(framebuffer, None);
                }
                self.device.destroy_image_view(texture.view, None);
                self.device.destroy_image(texture.image, None);
                self.device.free_memory(texture.memory, None);
            }
            for (_, buffer) in self.buffers.drain() {
                self.device.destroy_buffer(buffer.buffer, None);
                self.device.free_memory(buffer.memory, None);
            }
            for (_, render_pass) in self.render_passes.drain() {
                self.device.destroy_render_pass(render_pass, None);
            }
            self.device.destroy_command_pool(self.command_pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

impl RenderingBackend for VulkanDevice {
    fn driver_name(&self) -> &'static str {
        "vulkan"
    }

    fn device_info(&self) -> &DeviceInfo {
        &self.info
    }

    fn memory_usage(&self) -> MemoryStats {
        MemoryStats {
            textures: self.texture_bytes,
            buffers: self.buffer_bytes,
        }
    }

    fn create_buffer(
        &mut self,
        size: u64,
        usage: BufferUsage,
        memory: BufferMemory,
    ) -> DeviceResult<BufferId> {
        self.create_buffer_impl(size, usage, memory)
    }

    fn update_buffer(&mut self, buffer: BufferId, offset: u64, data: &[u8]) -> DeviceResult<()> {
        self.update_buffer_impl(buffer, offset, data)
    }

    fn read_buffer(&mut self, buffer: BufferId, offset: u64, size: u64) -> DeviceResult<Vec<u8>> {
        self.read_buffer_impl(buffer, offset, size)
    }

    fn clear_buffer(&mut self, buffer: BufferId, offset: u64, size: u64) -> DeviceResult<()> {
        self.clear_buffer_impl(buffer, offset, size)
    }

    fn copy_buffer(
        &mut self,
        src: BufferId,
        dst: BufferId,
        src_offset: u64,
        dst_offset: u64,
        size: u64,
    ) -> DeviceResult<()> {
        self.copy_buffer_impl(src, dst, src_offset, dst_offset, size)
    }

    fn free_buffer(&mut self, buffer: BufferId) {
        self.free_buffer_impl(buffer);
    }

    fn create_texture(&mut self, format: TextureFormat) -> DeviceResult<TextureId> {
        self.create_texture_impl(format)
    }

    fn create_texture_with_data(
        &mut self,
        format: TextureFormat,
        data: &[Vec<u8>],
    ) -> DeviceResult<TextureId> {
        self.create_texture_with_data_impl(format, data)
    }

    fn update_texture(&mut self, texture: TextureId, layer: u32, data: &[u8]) -> DeviceResult<()> {
        self.update_texture_impl(texture, layer, data)
    }

    fn clear_texture(
        &mut self,
        texture: TextureId,
        color: ClearColor,
        base_mipmap: u32,
        mipmap_count: u32,
        base_layer: u32,
        layer_count: u32,
    ) -> DeviceResult<()> {
        self.clear_texture_impl(
            texture,
            color,
            base_mipmap,
            mipmap_count,
            base_layer,
            layer_count,
        )
    }

    fn texture_data(&mut self, texture: TextureId, layer: u32) -> DeviceResult<Vec<u8>> {
        self.texture_data_impl(texture, layer)
    }

    fn free_texture(&mut self, texture: TextureId) {
        self.free_texture_impl(texture);
    }

    fn create_shader(&mut self, stages: &[super::ShaderStageCode]) -> DeviceResult<ShaderId> {
        self.create_shader_impl(stages)
    }

    fn free_shader(&mut self, shader: ShaderId) {
        self.free_shader_impl(shader);
    }

    fn create_pipeline(&mut self, descriptor: &PipelineDescriptor) -> DeviceResult<PipelineId> {
        self.create_pipeline_impl(descriptor)
    }

    fn free_pipeline(&mut self, pipeline: PipelineId) {
        self.free_pipeline_impl(pipeline);
    }

    fn depth_format(&self) -> DataFormat {
        self.depth_format
    }

    fn begin_render_pass(
        &mut self,
        texture: TextureId,
        depth: Option<TextureId>,
        depth_clear: f32,
        clear: ClearColor,
    ) -> DeviceResult<()> {
        self.begin_render_pass_impl(texture, depth, depth_clear, clear)
    }

    fn bind_pipeline(&mut self, pipeline: PipelineId) -> DeviceResult<()> {
        self.bind_pipeline_impl(pipeline)
    }

    fn bind_vertex_buffer(&mut self, buffer: BufferId) -> DeviceResult<()> {
        self.bind_vertex_buffer_impl(buffer)
    }

    fn draw(&mut self, vertex_count: u32) -> DeviceResult<()> {
        self.draw_impl(vertex_count, 0)
    }

    fn draw_range(&mut self, first_vertex: u32, vertex_count: u32) -> DeviceResult<()> {
        self.draw_impl(vertex_count, first_vertex)
    }

    fn bind_index_buffer(&mut self, buffer: BufferId) -> DeviceResult<()> {
        self.bind_index_buffer_impl(buffer)
    }

    fn draw_indexed(
        &mut self,
        index_count: u32,
        first_index: u32,
        vertex_offset: i32,
    ) -> DeviceResult<()> {
        self.draw_indexed_impl(index_count, first_index, vertex_offset)
    }

    fn create_sampler(&mut self, state: SamplerState) -> DeviceResult<SamplerId> {
        self.create_sampler_impl(state)
    }

    fn free_sampler(&mut self, sampler: SamplerId) {
        self.free_sampler_impl(sampler);
    }

    fn shader_descriptor_sets(&self, shader: ShaderId) -> DeviceResult<Vec<DescriptorSetLayout>> {
        Ok(self.shader(shader)?.descriptor_sets.clone())
    }

    fn create_uniform_set(
        &mut self,
        shader: ShaderId,
        set: u32,
        bindings: &[UniformBinding],
    ) -> DeviceResult<UniformSetId> {
        self.create_uniform_set_impl(shader, set, bindings)
    }

    fn free_uniform_set(&mut self, set: UniformSetId) {
        self.free_uniform_set_impl(set);
    }

    fn bind_uniform_set(
        &mut self,
        pipeline: PipelineId,
        set: UniformSetId,
        first_set: u32,
    ) -> DeviceResult<()> {
        self.bind_uniform_set_impl(pipeline, set, first_set)
    }

    fn allocation_count(&self) -> usize {
        self.buffers.len()
            + self.textures.len()
            + self.shaders.len()
            + self.pipelines.len()
            + self.samplers.len()
            + self.uniform_sets.len()
    }

    fn end_render_pass(&mut self) -> DeviceResult<()> {
        self.end_render_pass_impl()
    }

    fn submit(&mut self) -> DeviceResult<()> {
        self.submit_impl()
    }

    fn discard_frame(&mut self) {
        self.discard_frame_impl();
    }
}

fn pick_physical_device(instance: &Instance) -> DeviceResult<(vk::PhysicalDevice, u32)> {
    // SAFETY: the instance is live.
    let devices = unsafe { instance.enumerate_physical_devices() }
        .map_err(|error| DeviceError::vulkan("vkEnumeratePhysicalDevices", error))?;
    for physical in devices {
        // SAFETY: `physical` came from `instance`.
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        for (index, family) in families.iter().enumerate() {
            if family.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
                return Ok((physical, index as u32));
            }
        }
    }
    Err(DeviceError::NoVulkanDevice(
        "no physical device exposes a graphics queue".to_string(),
    ))
}

fn allocate_primary_command_buffer(
    device: &Device,
    pool: vk::CommandPool,
) -> DeviceResult<vk::CommandBuffer> {
    let info = vk::CommandBufferAllocateInfo::default()
        .command_pool(pool)
        .level(vk::CommandBufferLevel::PRIMARY)
        .command_buffer_count(1);
    // SAFETY: the pool belongs to the device and outlives the command buffer.
    let buffers = unsafe { device.allocate_command_buffers(&info) }
        .map_err(|error| DeviceError::vulkan("vkAllocateCommandBuffers", error))?;
    buffers.first().copied().ok_or_else(|| {
        DeviceError::NoVulkanDevice("command buffer allocation was empty".to_string())
    })
}

fn device_info(properties: &vk::PhysicalDeviceProperties, total_device_memory: u64) -> DeviceInfo {
    // SAFETY: Vulkan guarantees NUL-terminated device and driver names.
    let name = unsafe { CStr::from_ptr(properties.device_name.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    let vendor = match properties.vendor_id {
        0x10de => "NVIDIA".to_string(),
        0x1002 => "AMD".to_string(),
        0x8086 => "Intel".to_string(),
        0x10005 => "Mesa".to_string(),
        other => format!("0x{other:04x}"),
    };
    let major = vk::api_version_major(properties.api_version);
    let minor = vk::api_version_minor(properties.api_version);
    let patch = vk::api_version_patch(properties.api_version);
    DeviceInfo {
        name,
        vendor,
        driver: "Vulkan".to_string(),
        api_version: format!("{major}.{minor}.{patch}"),
        total_device_memory,
    }
}

fn texture_usage(usage: TextureUsage) -> vk::ImageUsageFlags {
    let mut flags = vk::ImageUsageFlags::empty();
    if usage.contains(TextureUsage::SAMPLING) {
        flags |= vk::ImageUsageFlags::SAMPLED;
    }
    if usage.contains(TextureUsage::COLOR_ATTACHMENT) {
        flags |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
    }
    if usage.contains(TextureUsage::DEPTH_STENCIL_ATTACHMENT) {
        flags |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
    }
    if usage.contains(TextureUsage::STORAGE) {
        flags |= vk::ImageUsageFlags::STORAGE;
    }
    if usage.contains(TextureUsage::CAN_UPDATE)
        || usage.contains(TextureUsage::CAN_COPY_TO)
        || usage.contains(TextureUsage::COLOR_ATTACHMENT)
    {
        flags |= vk::ImageUsageFlags::TRANSFER_DST;
    }
    if usage.contains(TextureUsage::CAN_COPY_FROM) || usage.contains(TextureUsage::CPU_READ) {
        flags |= vk::ImageUsageFlags::TRANSFER_SRC;
    }
    flags
}

fn buffer_usage(usage: BufferUsage) -> vk::BufferUsageFlags {
    let mut flags = vk::BufferUsageFlags::empty();
    if usage.contains(BufferUsage::TRANSFER_FROM) {
        flags |= vk::BufferUsageFlags::TRANSFER_SRC;
    }
    if usage.contains(BufferUsage::TRANSFER_TO) {
        flags |= vk::BufferUsageFlags::TRANSFER_DST;
    }
    if usage.contains(BufferUsage::TEXEL) {
        flags |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
    }
    if usage.contains(BufferUsage::UNIFORM) {
        flags |= vk::BufferUsageFlags::UNIFORM_BUFFER;
    }
    if usage.contains(BufferUsage::STORAGE) {
        flags |= vk::BufferUsageFlags::STORAGE_BUFFER;
    }
    if usage.contains(BufferUsage::INDEX) {
        flags |= vk::BufferUsageFlags::INDEX_BUFFER;
    }
    if usage.contains(BufferUsage::VERTEX) {
        flags |= vk::BufferUsageFlags::VERTEX_BUFFER;
    }
    if usage.contains(BufferUsage::INDIRECT) {
        flags |= vk::BufferUsageFlags::INDIRECT_BUFFER;
    }
    flags
}

fn texture_format(format: DataFormat) -> vk::Format {
    match format {
        DataFormat::R8Unorm => vk::Format::R8_UNORM,
        DataFormat::Rg8Unorm => vk::Format::R8G8_UNORM,
        DataFormat::Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
        DataFormat::Rgba8Srgb => vk::Format::R8G8B8A8_SRGB,
        DataFormat::Bgra8Unorm => vk::Format::B8G8R8A8_UNORM,
        DataFormat::Bgra8Srgb => vk::Format::B8G8R8A8_SRGB,
        DataFormat::R32Sfloat => vk::Format::R32_SFLOAT,
        DataFormat::Rgba16Sfloat => vk::Format::R16G16B16A16_SFLOAT,
        DataFormat::D32Sfloat => vk::Format::D32_SFLOAT,
        DataFormat::D24UnormS8Uint => vk::Format::D24_UNORM_S8_UINT,
    }
}

fn choose_depth_format(instance: &Instance, physical_device: vk::PhysicalDevice) -> DataFormat {
    for format in [DataFormat::D32Sfloat, DataFormat::D24UnormS8Uint] {
        // SAFETY: the instance and physical device are live.
        let properties = unsafe {
            instance.get_physical_device_format_properties(physical_device, texture_format(format))
        };
        if properties
            .optimal_tiling_features
            .contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT)
        {
            return format;
        }
    }
    DataFormat::D32Sfloat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_bits_match_upstream_layout() {
        assert_eq!(BufferUsage::TRANSFER_FROM.bits(), 1);
        assert_eq!(BufferUsage::VERTEX.bits(), 1 << 7);
        assert_eq!(TextureUsage::COLOR_ATTACHMENT.bits(), 1 << 1);
        assert_eq!(DataFormat::Rgba8Unorm.bytes_per_pixel(), 4);
    }

    #[test]
    fn texture_format_sizes_are_tightly_packed() {
        let format = TextureFormat {
            width: 4,
            height: 4,
            format: DataFormat::Rgba8Unorm,
            usage: TextureUsage::COLOR_ATTACHMENT,
            mipmaps: 2,
            layers: 1,
            samples: 1,
        };
        assert_eq!(format.bytes_per_layer(), 4 * 4 * 4 + 2 * 2 * 4);
    }
}
