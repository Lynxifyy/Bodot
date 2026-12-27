//! Textured canvas path: RenderingServer RID -> GPU texture -> batched frame.
//!
//! The texture is a 4×4 checker so nearest-neighbour sampling is easy to read
//! back exactly. The second rectangle uses a sub-region and a tint, covering
//! region UVs and per-command modulation in one golden image.

use std::path::PathBuf;

use bodot_core::io::image::{ImageFormat, ImageState};
use bodot_core::io::png::{decode_png, encode_png};
use bodot_core::math::{Color, Rect2};
use bodot_core::object::Object;
use bodot_core::variant::Variant;
use bodot_drivers::ClearColor;

use bodot_servers::rendering::{self, canvas, collect, gpu_storage, init_rendering, scene};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/canvas_textured.png")
}

fn checker() -> Vec<u8> {
    let colours = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 255],
    ];
    let mut pixels = Vec::with_capacity(16 * 4);
    for y in 0..4 {
        for x in 0..4 {
            pixels.extend_from_slice(&colours[(x + y) % 4]);
        }
    }
    pixels
}

#[test]
fn textured_canvas_renders_a_golden_frame() {
    init_rendering();
    let baseline = match gpu_storage::allocation_count() {
        Ok(count) => count,
        Err(error) => {
            eprintln!("skipping GPU test: {error}");
            return;
        }
    };
    let viewport = scene::viewport_create();
    let canvas_id = canvas::canvas_create();
    scene::viewport_set_size(viewport, WIDTH as i32, HEIGHT as i32, 1);
    scene::viewport_set_active(viewport, true);
    scene::viewport_attach_canvas(viewport, canvas_id);
    let item = canvas::canvas_item_create();
    assert!(canvas::canvas_item_set_parent(item, canvas_id));

    let server = Object::new("RenderingServer").expect("RenderingServer is registered");
    let image = Object::new("Image").expect("Image is registered");
    {
        let mut image = image.lock().expect("image lock");
        *image.state_mut::<ImageState>().expect("image state") = ImageState {
            width: 4,
            height: 4,
            mipmaps: false,
            format: ImageFormat::Rgba8 as i32,
            data: checker(),
        };
    }
    let image_id = image.lock().expect("image lock").get_instance_id().get_id();
    let texture = {
        let mut server = server.lock().expect("server lock");
        match server.call("texture_2d_create", &[Variant::Object(image_id)]) {
            Ok(Variant::Rid(rid)) => rid,
            Ok(other) => panic!("texture_2d_create returned {other:?}"),
            Err(error) => {
                eprintln!("skipping GPU test: {error}");
                return;
            }
        }
    };
    assert_eq!(
        gpu_storage::texture_2d_get(texture).expect("texture readback"),
        checker()
    );
    let readback = server
        .lock()
        .expect("server lock")
        .call("texture_2d_get", &[Variant::Rid(texture)])
        .expect("texture_2d_get");
    let Variant::Object(readback_id) = readback else {
        panic!("texture_2d_get did not return an Image");
    };
    let readback =
        bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(readback_id))
            .expect("readback Image is live");
    assert_eq!(
        readback
            .lock()
            .expect("readback lock")
            .state::<ImageState>()
            .expect("readback state")
            .data,
        checker()
    );
    let solid_blue = [0u8, 0, 255, 255].repeat(16);
    let updated = Object::new("Image").expect("Image is registered");
    {
        let mut updated = updated.lock().expect("image lock");
        *updated.state_mut::<ImageState>().expect("image state") = ImageState {
            width: 4,
            height: 4,
            mipmaps: false,
            format: ImageFormat::Rgba8 as i32,
            data: solid_blue.clone(),
        };
    }
    let updated_id = updated
        .lock()
        .expect("image lock")
        .get_instance_id()
        .get_id();
    server
        .lock()
        .expect("server lock")
        .call(
            "texture_2d_update",
            &[
                Variant::Rid(texture),
                Variant::Object(updated_id),
                Variant::Int(0),
            ],
        )
        .expect("texture_2d_update");
    assert_eq!(
        gpu_storage::texture_2d_get(texture).expect("updated readback"),
        solid_blue
    );
    server
        .lock()
        .expect("server lock")
        .call(
            "texture_2d_update",
            &[
                Variant::Rid(texture),
                Variant::Object(image_id),
                Variant::Int(0),
            ],
        )
        .expect("restore checker");
    canvas::canvas_item_add_texture_rect(
        item,
        Rect2::from_xywh(0.0, 0.0, 32.0, 32.0),
        texture,
        false,
        Color::WHITE,
        false,
    );
    canvas::canvas_item_add_texture_rect_region(
        item,
        Rect2::from_xywh(32.0, 0.0, 32.0, 32.0),
        texture,
        Rect2::from_xywh(0.0, 0.0, 2.0, 2.0),
        Color::new(0.5, 1.0, 1.0, 1.0),
        false,
        true,
    );
    collect::draw();

    let frame = rendering::render_viewport(viewport, ClearColor::new(0.0, 0.0, 0.0, 1.0))
        .expect("render textured canvas");
    assert_eq!(frame.stats.triangles, 4);
    assert_eq!(frame.stats.skipped_commands, 0);
    let at = |x: u32, y: u32| {
        let offset = ((y * frame.width + x) * 4) as usize;
        [
            frame.pixels[offset],
            frame.pixels[offset + 1],
            frame.pixels[offset + 2],
            frame.pixels[offset + 3],
        ]
    };
    assert_eq!(at(4, 4), [255, 0, 0, 255]);
    assert_eq!(at(40, 4), [128, 0, 0, 255]);
    assert_eq!(at(40, 20), [0, 255, 0, 255]);
    assert_eq!(at(60, 60), [0, 0, 0, 255]);

    if std::env::var_os("BODOT_UPDATE_GOLDEN").is_some() {
        let image = ImageState {
            width: WIDTH as i32,
            height: HEIGHT as i32,
            mipmaps: false,
            format: ImageFormat::Rgba8 as i32,
            data: frame.pixels,
        };
        std::fs::write(golden_path(), encode_png(&image).expect("encode golden"))
            .expect("write golden");
    } else {
        let golden = decode_png(&std::fs::read(golden_path()).expect("read golden PNG"))
            .expect("decode golden PNG");
        assert_eq!(golden.width, WIDTH as i32);
        assert_eq!(golden.height, HEIGHT as i32);
        assert_eq!(golden.format, ImageFormat::Rgba8 as i32);
        assert_eq!(golden.data, frame.pixels);
    }

    server
        .lock()
        .expect("server lock")
        .call("texture_2d_free", &[Variant::Rid(texture)])
        .expect("texture_2d_free");
    canvas::canvas_item_free(item);
    canvas::canvas_free(canvas_id);
    scene::viewport_free(viewport);
    assert_eq!(
        gpu_storage::allocation_count().expect("allocation count"),
        baseline
    );
}

#[test]
fn mesh_surface_buffers_are_owned_by_the_gpu_storage() {
    let baseline = match gpu_storage::allocation_count() {
        Ok(count) => count,
        Err(error) => {
            eprintln!("skipping GPU test: {error}");
            return;
        }
    };
    let mesh = scene::mesh_create();
    let vertex = scene::MeshVertex {
        position: bodot_core::math::Vector3::ZERO,
        normal: bodot_core::math::Vector3::new(0.0, 0.0, 1.0),
        color: bodot_core::math::Color::WHITE,
        uv: bodot_core::math::Vector2::ZERO,
    };
    gpu_storage::mesh_add_surface(
        mesh,
        scene::MeshSurface {
            primitive: scene::MeshPrimitive::Triangles,
            vertices: vec![vertex; 3],
            indices: vec![0, 1, 2],
        },
    )
    .expect("record mesh surface");
    assert_eq!(scene::mesh_get_surface_count(mesh), 1);
    gpu_storage::mesh_upload(mesh).expect("upload mesh surface");
    assert_eq!(gpu_storage::mesh_surface_info(mesh, 0), Some((3, 3)));
    gpu_storage::mesh_add_surface(
        mesh,
        scene::MeshSurface {
            primitive: scene::MeshPrimitive::Triangles,
            vertices: vec![vertex; 3],
            indices: vec![0, 1, 2],
        },
    )
    .expect("record second surface");
    gpu_storage::mesh_upload(mesh).expect("refresh mesh buffers");
    assert_eq!(gpu_storage::mesh_surface_info(mesh, 1), Some((3, 3)));
    scene::mesh_free(mesh);
    assert_eq!(scene::mesh_get_surface_count(mesh), 0);
    assert_eq!(
        gpu_storage::allocation_count().expect("allocation count"),
        baseline
    );
}
