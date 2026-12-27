//! End-to-end tests for the hardware RenderingDevice boundary.

use std::path::PathBuf;

use bodot_core::io::image::{ImageFormat, ImageState};
use bodot_core::io::png::{decode_png, encode_png};
use bodot_drivers::{
    BufferMemory, BufferUsage, ClearColor, CullMode, DeviceError, PipelineDescriptor, Primitive,
    RenderingDevice, ShaderStageCode, TextureFormat, TextureUsage, VertexAttribute, VertexFormat,
};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;

fn open_device() -> Option<RenderingDevice> {
    match RenderingDevice::new() {
        Ok(device) => Some(device),
        Err(error) => {
            eprintln!("skipping GPU test: {error}");
            None
        }
    }
}

fn triangle_vertices() -> Vec<u8> {
    // Framebuffer pixels (8, 56), (56, 56), (32, 8), converted to Vulkan NDC.
    let vertices = [-0.75f32, 0.75f32, 0.75f32, 0.75f32, 0.0f32, -0.75f32];
    vertices
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn render_triangle(device: &mut RenderingDevice) -> Vec<u8> {
    let texture = device
        .create_texture(TextureFormat::rgba8(
            WIDTH,
            HEIGHT,
            TextureUsage::COLOR_ATTACHMENT | TextureUsage::CAN_COPY_FROM,
        ))
        .expect("offscreen color texture");
    let vertices = device
        .create_buffer_with_data(
            24,
            &triangle_vertices(),
            BufferUsage::VERTEX,
            BufferMemory::Gpu,
        )
        .expect("vertex buffer");
    let shader = device
        .create_shader(&[
            ShaderStageCode::vertex(include_bytes!("../shaders/triangle.vert.spv").to_vec()),
            ShaderStageCode::fragment(include_bytes!("../shaders/triangle.frag.spv").to_vec()),
        ])
        .expect("triangle shader");
    let pipeline = device
        .create_pipeline(&PipelineDescriptor {
            shader,
            color_format: bodot_drivers::DataFormat::Rgba8Unorm,
            vertex_stride: 8,
            vertex_attributes: vec![VertexAttribute {
                location: 0,
                offset: 0,
                format: VertexFormat::Float2,
            }],
            primitive: Primitive::Triangles,
            cull_mode: CullMode::Disabled,
            blend: false,
        })
        .expect("graphics pipeline");

    device
        .begin_render_pass(
            texture,
            ClearColor::new(16.0 / 255.0, 24.0 / 255.0, 32.0 / 255.0, 1.0),
        )
        .expect("begin pass");
    device.bind_pipeline(pipeline).expect("bind pipeline");
    device.bind_vertex_buffer(vertices).expect("bind vertices");
    device.draw(3).expect("draw triangle");
    device.end_render_pass().expect("end pass");
    device.submit().expect("submit");
    let pixels = device.texture_data(texture, 0).expect("read pixels");
    assert_eq!(pixels.len(), (WIDTH * HEIGHT * 4) as usize);
    pixels
}

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/triangle.png")
}

#[test]
fn offscreen_triangle_matches_golden_png() {
    let Some(mut device) = open_device() else {
        return;
    };
    assert!(!device.device_info().name.is_empty());
    assert_eq!(device.driver_name(), "vulkan");
    let pixels = render_triangle(&mut device);

    if std::env::var_os("BODOT_UPDATE_GOLDEN").is_some() {
        let image = ImageState {
            width: WIDTH as i32,
            height: HEIGHT as i32,
            mipmaps: false,
            format: ImageFormat::Rgba8 as i32,
            data: pixels,
        };
        std::fs::write(golden_path(), encode_png(&image).expect("encode golden"))
            .expect("write golden");
        return;
    }

    let golden = decode_png(&std::fs::read(golden_path()).expect("read golden PNG"))
        .expect("decode golden PNG");
    assert_eq!(golden.width, WIDTH as i32);
    assert_eq!(golden.height, HEIGHT as i32);
    assert_eq!(golden.format, ImageFormat::Rgba8 as i32);
    assert_eq!(golden.data, pixels);
}

#[test]
fn device_buffer_round_trip_reports_invalid_ranges() {
    let Some(mut device) = open_device() else {
        return;
    };
    let buffer = device
        .create_buffer(64, BufferUsage::TRANSFER_FROM, BufferMemory::Gpu)
        .expect("buffer");
    device
        .update_buffer(buffer, 4, &[1, 2, 3, 4])
        .expect("update");
    let read = device.read_buffer(buffer, 4, 4).expect("read");
    assert_eq!(read, vec![1, 2, 3, 4]);

    let error = device.read_buffer(buffer, 62, 4).unwrap_err();
    assert!(matches!(error, DeviceError::InvalidArgument(_)));
    device.free_buffer(buffer);
}

#[test]
fn sampler_and_uniform_set_bind_a_texture() {
    use bodot_drivers::{
        DescriptorBinding, DescriptorKind, SamplerFilter, SamplerRepeatMode, SamplerState,
        UniformBinding, UniformValue,
    };

    let Some(mut device) = open_device() else {
        return;
    };
    let baseline = device.allocation_count();
    let pixels = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let texture = device
        .create_texture_with_data(
            TextureFormat::rgba8(2, 2, TextureUsage::SAMPLING | TextureUsage::CAN_UPDATE),
            &[pixels],
        )
        .expect("texture");
    let sampler = device
        .create_sampler(SamplerState {
            mag_filter: SamplerFilter::Nearest,
            min_filter: SamplerFilter::Nearest,
            repeat_u: SamplerRepeatMode::ClampToEdge,
            repeat_v: SamplerRepeatMode::ClampToEdge,
            ..SamplerState::default()
        })
        .expect("sampler");
    let shader = device
        .create_shader(&[
            ShaderStageCode::vertex(include_bytes!("../shaders/textured.vert.spv").to_vec()),
            ShaderStageCode::fragment(include_bytes!("../shaders/textured.frag.spv").to_vec()),
        ])
        .expect("textured shader");
    assert_eq!(
        device.shader_descriptor_sets(shader).expect("reflection"),
        vec![bodot_drivers::DescriptorSetLayout {
            bindings: vec![DescriptorBinding {
                binding: 0,
                kind: DescriptorKind::CombinedImageSampler,
                count: 1,
            }],
        }]
    );
    let uniform_set = device
        .create_uniform_set(
            shader,
            0,
            &[UniformBinding {
                binding: 0,
                values: vec![UniformValue::CombinedImageSampler { sampler, texture }],
            }],
        )
        .expect("uniform set");
    let pipeline = device
        .create_pipeline(&PipelineDescriptor {
            shader,
            color_format: bodot_drivers::DataFormat::Rgba8Unorm,
            vertex_stride: 32,
            vertex_attributes: vec![
                VertexAttribute {
                    location: 0,
                    offset: 0,
                    format: VertexFormat::Float2,
                },
                VertexAttribute {
                    location: 1,
                    offset: 8,
                    format: VertexFormat::Float2,
                },
                VertexAttribute {
                    location: 2,
                    offset: 16,
                    format: VertexFormat::Float4,
                },
            ],
            primitive: Primitive::Triangles,
            cull_mode: CullMode::Disabled,
            blend: false,
        })
        .expect("textured pipeline");

    let mut vertices = Vec::new();
    for (position, uv) in [
        ([-1.0f32, -1.0], [0.0f32, 0.0f32]),
        ([1.0, -1.0], [1.0, 0.0]),
        ([1.0, 1.0], [1.0, 1.0]),
        ([-1.0, -1.0], [0.0, 0.0]),
        ([1.0, 1.0], [1.0, 1.0]),
        ([-1.0, 1.0], [0.0, 1.0]),
    ] {
        for value in position.into_iter().chain(uv).chain([1.0, 1.0, 1.0, 1.0]) {
            vertices.extend_from_slice(&value.to_le_bytes());
        }
    }
    let vertex_buffer = device
        .create_buffer_with_data(
            vertices.len() as u64,
            &vertices,
            BufferUsage::VERTEX,
            BufferMemory::Gpu,
        )
        .expect("vertices");
    let target = device
        .create_texture(TextureFormat::rgba8(
            8,
            8,
            TextureUsage::COLOR_ATTACHMENT | TextureUsage::CAN_COPY_FROM,
        ))
        .expect("target");

    device
        .begin_render_pass(target, ClearColor::new(0.0, 0.0, 0.0, 1.0))
        .expect("begin pass");
    device.bind_pipeline(pipeline).expect("pipeline");
    device.bind_vertex_buffer(vertex_buffer).expect("vertices");
    device
        .bind_uniform_set(pipeline, uniform_set, 0)
        .expect("uniform set");
    device.draw(6).expect("draw");
    device.end_render_pass().expect("end pass");
    device.submit().expect("submit");
    let frame = device.texture_data(target, 0).expect("readback");
    let at = |x: usize, y: usize| {
        let offset = (y * 8 + x) * 4;
        [
            frame[offset],
            frame[offset + 1],
            frame[offset + 2],
            frame[offset + 3],
        ]
    };
    assert_eq!(at(2, 2), [255, 0, 0, 255]);
    assert_eq!(at(5, 2), [0, 255, 0, 255]);
    assert_eq!(at(2, 5), [0, 0, 255, 255]);
    assert_eq!(at(5, 5), [255, 255, 255, 255]);

    device.free_uniform_set(uniform_set);
    device.free_sampler(sampler);
    device.free_pipeline(pipeline);
    device.free_shader(shader);
    device.free_buffer(vertex_buffer);
    device.free_texture(texture);
    device.free_texture(target);
    assert_eq!(device.allocation_count(), baseline);
}
