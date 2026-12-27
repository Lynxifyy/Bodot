//! End-to-end A3 → RenderingDevice frame test.
//!
//! The scene is deliberately small and numeric so the golden PNG changes only
//! when canvas traversal or GPU translation changes, not when a font or OS
//! theme does.

use std::path::PathBuf;

use bodot_core::io::image::{ImageFormat, ImageState};
use bodot_core::io::png::{decode_png, encode_png};
use bodot_core::math::{Color, Rect2};
use bodot_drivers::{ClearColor, RenderingDevice};

use bodot_servers::rendering::{canvas, collect, gpu_submit, init_rendering, scene};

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

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/canvas.png")
}

#[test]
fn rendering_device_renders_a3_canvas_golden() {
    // Integration tests use a separate process; no shared lock is available.
    init_rendering();
    let viewport = scene::viewport_create();
    let canvas_id = canvas::canvas_create();
    scene::viewport_set_size(viewport, WIDTH as i32, HEIGHT as i32, 1);
    scene::viewport_set_active(viewport, true);
    scene::viewport_attach_canvas(viewport, canvas_id);
    let item = canvas::canvas_item_create();
    assert!(canvas::canvas_item_set_parent(item, canvas_id));
    canvas::canvas_item_add_rect(
        item,
        Rect2::from_xywh(0.0, 0.0, 64.0, 64.0),
        Color::new(0.1, 0.1, 0.15, 1.0),
        false,
    );
    canvas::canvas_item_add_rect(
        item,
        Rect2::from_xywh(8.0, 8.0, 32.0, 32.0),
        Color::new(0.9, 0.3, 0.2, 1.0),
        false,
    );
    canvas::canvas_item_add_rect(
        item,
        Rect2::from_xywh(24.0, 24.0, 32.0, 24.0),
        Color::new(0.2, 0.6, 0.9, 0.75),
        false,
    );
    collect::draw();

    let Some(mut device) = open_device() else {
        return;
    };
    let frame =
        gpu_submit::submit_viewport(&mut device, viewport, ClearColor::new(0.0, 0.0, 0.0, 1.0))
            .expect("render A3 commands");
    assert_eq!(frame.width, WIDTH);
    assert_eq!(frame.height, HEIGHT);
    assert_eq!(frame.stats.triangles, 6);
    assert_eq!(frame.stats.skipped_commands, 0);
    let pixels = device
        .texture_data(frame.texture, 0)
        .expect("read rendered frame");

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

    device.free_texture(frame.texture);
}
