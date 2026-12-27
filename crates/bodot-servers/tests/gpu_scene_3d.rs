//! 3D scene path: RenderingServer mesh arrays -> depth-tested indexed Vulkan draws.
//!
//! The cube has a different vertex colour on each face. The camera looks down
//! -Z, so the front face and two side faces are visible. Depth testing makes the
//! result independent of the order `collect::draw` submits the instance's
//! surfaces.

use std::path::PathBuf;

use bodot_core::io::image::{ImageFormat, ImageState};
use bodot_core::io::png::{decode_png, encode_png};
use bodot_core::math::{Color, Transform3D, Vector3};
use bodot_core::object::Object;
use bodot_core::variant::{
    Array as VariantArray, PackedColorArray, PackedInt32Array, PackedVector3Array, Variant,
};
use bodot_drivers::ClearColor;

use bodot_servers::rendering::{camera, collect, gpu_storage, init_rendering, scene};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;
const PRIMITIVE_TRIANGLES: i64 = 3;

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/scene_3d.png")
}

fn cube_arrays() -> VariantArray {
    let half = 0.7f32;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let faces = [
        (
            [
                Vector3::new(-half, -half, half),
                Vector3::new(half, -half, half),
                Vector3::new(half, half, half),
                Vector3::new(-half, half, half),
            ],
            Color::new(0.9, 0.15, 0.12, 1.0),
        ),
        (
            [
                Vector3::new(half, -half, -half),
                Vector3::new(-half, -half, -half),
                Vector3::new(-half, half, -half),
                Vector3::new(half, half, -half),
            ],
            Color::new(0.12, 0.25, 0.9, 1.0),
        ),
        (
            [
                Vector3::new(half, -half, half),
                Vector3::new(half, -half, -half),
                Vector3::new(half, half, -half),
                Vector3::new(half, half, half),
            ],
            Color::new(0.15, 0.8, 0.25, 1.0),
        ),
        (
            [
                Vector3::new(-half, -half, -half),
                Vector3::new(-half, -half, half),
                Vector3::new(-half, half, half),
                Vector3::new(-half, half, -half),
            ],
            Color::new(0.95, 0.75, 0.12, 1.0),
        ),
        (
            [
                Vector3::new(-half, half, half),
                Vector3::new(half, half, half),
                Vector3::new(half, half, -half),
                Vector3::new(-half, half, -half),
            ],
            Color::new(0.15, 0.8, 0.85, 1.0),
        ),
        (
            [
                Vector3::new(-half, -half, -half),
                Vector3::new(half, -half, -half),
                Vector3::new(half, -half, half),
                Vector3::new(-half, -half, half),
            ],
            Color::new(0.8, 0.2, 0.8, 1.0),
        ),
    ];
    let mut indices = Vec::new();
    for (face, (vertices, color)) in faces.into_iter().enumerate() {
        let base = face as i32 * 4;
        positions.extend(vertices);
        colors.extend([color; 4]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let mut arrays = vec![Variant::Nil; 13];
    arrays[0] = Variant::PackedVector3Array(PackedVector3Array(positions));
    arrays[3] = Variant::PackedColorArray(PackedColorArray(colors));
    arrays[12] = Variant::PackedInt32Array(PackedInt32Array(indices));
    VariantArray::from_vec(arrays)
}

#[test]
fn rendering_server_draws_a_depth_tested_3d_golden_frame() {
    init_rendering();
    let baseline_allocations = match gpu_storage::allocation_count() {
        Ok(count) => count,
        Err(error) => {
            eprintln!("skipping GPU test: {error}");
            return;
        }
    };
    let baseline_memory = gpu_storage::memory_stats().expect("baseline memory");

    let viewport = scene::viewport_create();
    let scenario = scene::scenario_create();
    let camera_rid = camera::camera_create();
    let mesh = scene::mesh_create();
    scene::viewport_set_size(viewport, WIDTH as i32, HEIGHT as i32, 1);
    scene::viewport_set_active(viewport, true);
    scene::viewport_set_scenario(viewport, scenario);
    camera::camera_set_perspective(camera_rid, 60.0, 1.0, 0.1, 20.0);
    camera::camera_set_transform(
        camera_rid,
        Transform3D::new(
            bodot_core::math::Basis::IDENTITY,
            Vector3::new(0.0, 0.0, -3.0),
        ),
    );

    let server = Object::new("RenderingServer").expect("RenderingServer is registered");
    let result = server.lock().expect("server lock").call(
        "mesh_add_surface_from_arrays",
        &[
            Variant::Rid(mesh),
            Variant::Int(PRIMITIVE_TRIANGLES),
            Variant::Array(cube_arrays()),
        ],
    );
    assert!(result.is_ok(), "mesh_add_surface_from_arrays: {result:?}");
    assert_eq!(scene::mesh_get_surface_count(mesh), 1);

    let instance = scene::instance_create();
    scene::instance_set_scenario(instance, scenario);
    scene::instance_set_base(instance, mesh);
    scene::instance_set_transform(
        instance,
        Transform3D::new(
            bodot_core::math::Basis::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), 0.6)
                .rotated(Vector3::new(1.0, 0.0, 0.0), 0.35),
            Vector3::ZERO,
        ),
    );
    scene::instance_set_visible(instance, true);
    scene::viewport_attach_camera(viewport, camera_rid);
    collect::draw();

    let frame = gpu_storage::render_viewport(viewport, ClearColor::new(0.02, 0.03, 0.05, 1.0))
        .expect("render 3D scene");
    assert_eq!(frame.width, WIDTH);
    assert_eq!(frame.height, HEIGHT);
    assert_eq!(frame.stats.triangles, 12);

    if std::env::var_os("BODOT_UPDATE_GOLDEN").is_some() {
        let image = ImageState {
            width: WIDTH as i32,
            height: HEIGHT as i32,
            mipmaps: false,
            format: ImageFormat::Rgba8 as i32,
            data: frame.pixels.clone(),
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

    collect::free_rid(instance);
    collect::free_rid(camera_rid);
    collect::free_rid(scenario);
    collect::free_rid(viewport);
    collect::free_rid(mesh);
    assert_eq!(
        gpu_storage::allocation_count().expect("allocation count"),
        baseline_allocations
    );
    assert_eq!(
        gpu_storage::memory_stats().expect("final memory"),
        baseline_memory
    );
}
