//! Golden desktop editor frames through the Vulkan offscreen path.
//!
//! The scene is fixed and the font is the bundled face, so the PNG changes
//! only when editor layout, shaped text or viewport drawing changes. The test
//! skips cleanly when no Vulkan ICD is available; it never fakes a frame.

use std::path::PathBuf;
use std::sync::Mutex;

use bodot_core::io::image::{ImageFormat, ImageState};
use bodot_core::io::png::{decode_png, encode_png};
use bodot_core::math::{Rect2i, Vector3};
use bodot_drivers::ClearColor;
use bodot_editor::{
    EditorLayout, EditorRenderer, InspectorModel, MainScreen, SceneSession, SceneTreeDock,
};

const WIDTH: i32 = 1280;
const HEIGHT: i32 = 720;

static GPU_LOCK: Mutex<()> = Mutex::new(());

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name)
}

fn render(screen: MainScreen) -> Option<Vec<u8>> {
    let _guard = GPU_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    bodot_servers::rendering::init_rendering();
    bodot_scene::init_scene_classes();

    let mut session = SceneSession::new();
    session.create_scene(None, "Node2D", "Root").unwrap();
    let root = session.active_root().unwrap();
    let root_id = root.lock().unwrap().get_instance_id().get_id();
    session.add_child(root_id, "Node2D", "Player").unwrap();
    session.add_child(root_id, "Node", "Camera").unwrap();
    let mut dock = SceneTreeDock::new();
    dock.rebuild(&session);
    let inspector = InspectorModel::inspect(&root).unwrap();

    let mut layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, WIDTH, HEIGHT), 1.0);
    layout.set_main_screen(screen);
    let mut renderer = EditorRenderer::new();
    if screen == MainScreen::View3D {
        renderer.viewports_mut().gizmo_origin = Vector3::ZERO;
    }
    let frame = renderer.render(&layout, &dock, Some(&inspector));
    assert!(!frame.viewport_commands.is_empty());
    assert_eq!(frame.viewport_rect.size.x as i32, WIDTH - 280 - 300);
    assert_eq!(frame.viewport_rect.size.y as i32, HEIGHT - 260);

    match renderer.render_offscreen(ClearColor::new(0.0, 0.0, 0.0, 1.0)) {
        Ok(rendered) => {
            assert_eq!(rendered.width, WIDTH as u32);
            assert_eq!(rendered.height, HEIGHT as u32);
            Some(rendered.pixels)
        }
        Err(error) => {
            eprintln!("skipping editor golden test: {error}");
            None
        }
    }
}

fn compare_or_update(name: &str, pixels: Vec<u8>) {
    let path = golden_path(name);
    if std::env::var_os("BODOT_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let image = ImageState {
            width: WIDTH,
            height: HEIGHT,
            mipmaps: false,
            format: ImageFormat::Rgba8 as i32,
            data: pixels,
        };
        std::fs::write(path, encode_png(&image).expect("encode editor golden"))
            .expect("write editor golden");
        return;
    }

    let golden = decode_png(&std::fs::read(&path).expect("read editor golden"))
        .expect("decode editor golden");
    assert_eq!(golden.width, WIDTH);
    assert_eq!(golden.height, HEIGHT);
    assert_eq!(golden.format, ImageFormat::Rgba8 as i32);
    if golden.data != pixels {
        let index = golden
            .data
            .iter()
            .zip(&pixels)
            .position(|(a, b)| a != b)
            .unwrap_or(golden.data.len().min(pixels.len()));
        let pixel = index / 4;
        panic!(
            "{name} differs at byte {index} (pixel {},{}); rerun with BODOT_UPDATE_GOLDEN=1 after reviewing the frame",
            pixel % WIDTH as usize,
            pixel / WIDTH as usize
        );
    }
}

#[test]
fn desktop_2d_editor_frame_matches_golden() {
    if let Some(pixels) = render(MainScreen::View2D) {
        compare_or_update("editor_2d.png", pixels);
    }
}

#[test]
fn desktop_3d_editor_frame_matches_golden() {
    if let Some(pixels) = render(MainScreen::View3D) {
        compare_or_update("editor_3d.png", pixels);
    }
}
