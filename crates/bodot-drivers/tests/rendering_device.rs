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
