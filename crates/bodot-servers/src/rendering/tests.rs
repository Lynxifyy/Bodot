use std::sync::MutexGuard;

use bodot_core::math::{Aabb, Basis, Color, Rect2, Transform2D, Transform3D, Vector2, Vector3};
use bodot_core::object::Object;
use bodot_core::rid::Rid;
use bodot_core::variant::{Array as VariantArray, PackedInt32Array, PackedVector3Array, Variant};

use super::camera;
use super::canvas;
use super::collect;
use super::command::{CanvasItemDraw, RenderCommand};
use super::scene;

fn lock() -> MutexGuard<'static, ()> {
    super::test_lock()
}

fn setup() {
    super::reset_for_tests();
    super::init_rendering();
}

fn canvas_draws() -> Vec<super::CanvasDraw> {
    collect::command_buffer()
        .into_iter()
        .filter_map(|command| match command {
            RenderCommand::Canvas(draw) => Some(draw),
            RenderCommand::SceneInstance(_) => None,
        })
        .collect()
}

fn scene_draws() -> Vec<super::SceneInstanceDraw> {
    collect::command_buffer()
        .into_iter()
        .filter_map(|command| match command {
            RenderCommand::SceneInstance(draw) => Some(draw),
            RenderCommand::Canvas(_) => None,
        })
        .collect()
}

#[test]
fn thousand_canvas_items_are_deterministic_and_cull_correctly() {
    let _guard = lock();
    setup();
    let viewport = scene::viewport_create();
    let canvas = canvas::canvas_create();
    scene::viewport_set_active(viewport, true);
    scene::viewport_attach_canvas(viewport, canvas);
    scene::viewport_set_canvas_cull_mask(viewport, 1);
    let mut items = Vec::new();
    for i in 0..1000 {
        let item = canvas::canvas_item_create();
        assert!(canvas::canvas_item_set_parent(item, canvas));
        canvas::canvas_item_set_visible(item, i % 10 != 0);
        canvas::canvas_item_set_visibility_layer(item, if i % 4 == 0 { 2 } else { 1 });
        canvas::canvas_item_add_rect(
            item,
            Rect2::from_xywh(i as f32, 0.0, 1.0, 1.0),
            Color::new(1.0, 1.0, 1.0, 1.0),
            false,
        );
        items.push(item);
    }

    let frame = collect::frame_number();
    collect::draw();
    assert_eq!(collect::frame_number(), frame + 1);
    let first = collect::command_buffer();
    assert_eq!(first.len(), 700);
    let expected: Vec<Rid> = items
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 10 != 0 && i % 4 != 0)
        .map(|(_, item)| *item)
        .collect();
    let actual: Vec<Rid> = first
        .iter()
        .map(|command| match command {
            RenderCommand::Canvas(draw) => draw.item,
            RenderCommand::SceneInstance(_) => panic!("unexpected 3D command"),
        })
        .collect();
    assert_eq!(actual, expected);

    collect::draw();
    assert_eq!(collect::command_buffer(), first);

    for item in items {
        assert!(collect::free_rid(item));
    }
    assert!(collect::free_rid(canvas));
    assert!(collect::free_rid(viewport));
}

#[test]
fn canvas_hierarchy_applies_transform_modulation_and_z_order() {
    let _guard = lock();
    setup();
    let viewport = scene::viewport_create();
    let canvas = canvas::canvas_create();
    scene::viewport_set_active(viewport, true);
    scene::viewport_attach_canvas(viewport, canvas);
    scene::viewport_set_canvas_transform(
        viewport,
        canvas,
        Transform2D::new(0.0, Vector2::new(100.0, 0.0)),
    );

    let back = canvas::canvas_item_create();
    canvas::canvas_item_set_parent(back, canvas);
    canvas::canvas_item_set_z_index(back, -2);
    canvas::canvas_item_add_rect(
        back,
        Rect2::from_xywh(0.0, 0.0, 1.0, 1.0),
        Color::new(1.0, 0.0, 0.0, 1.0),
        false,
    );

    let parent = canvas::canvas_item_create();
    canvas::canvas_item_set_parent(parent, canvas);
    canvas::canvas_item_set_transform(parent, Transform2D::new(0.0, Vector2::new(10.0, 20.0)));
    canvas::canvas_item_set_z_index(parent, 1);
    canvas::canvas_item_set_modulate(parent, Color::new(0.5, 1.0, 1.0, 1.0));
    canvas::canvas_item_add_rect(
        parent,
        Rect2::from_xywh(0.0, 0.0, 2.0, 2.0),
        Color::new(1.0, 1.0, 1.0, 1.0),
        false,
    );

    let child = canvas::canvas_item_create();
    canvas::canvas_item_set_parent(child, parent);
    canvas::canvas_item_set_transform(child, Transform2D::new(0.0, Vector2::new(5.0, 5.0)));
    canvas::canvas_item_set_z_index(child, 0);
    canvas::canvas_item_set_self_modulate(child, Color::new(1.0, 0.5, 1.0, 1.0));
    canvas::canvas_item_add_rect(
        child,
        Rect2::from_xywh(0.0, 0.0, 1.0, 1.0),
        Color::new(1.0, 1.0, 1.0, 1.0),
        false,
    );

    let front = canvas::canvas_item_create();
    canvas::canvas_item_set_parent(front, canvas);
    canvas::canvas_item_set_z_index(front, 3);
    canvas::canvas_item_add_rect(
        front,
        Rect2::from_xywh(0.0, 0.0, 1.0, 1.0),
        Color::new(0.0, 0.0, 1.0, 1.0),
        false,
    );

    collect::draw();
    let draws = canvas_draws();
    assert_eq!(draws.len(), 4);
    assert_eq!(draws[0].item, back);
    assert_eq!(draws[1].item, parent);
    assert_eq!(draws[2].item, child);
    assert_eq!(draws[3].item, front);
    assert_eq!(draws[2].z_index, 1);
    assert_eq!(draws[2].transform.get_origin(), Vector2::new(115.0, 25.0));
    assert_eq!(draws[2].modulate, Color::new(0.5, 0.5, 1.0, 1.0));
    match &draws[2].draw {
        CanvasItemDraw::Rect { color, .. } => {
            assert_eq!(*color, Color::new(0.5, 0.5, 1.0, 1.0));
        }
        other => panic!("expected a rect, got {other:?}"),
    }

    for rid in [back, parent, child, front, canvas, viewport] {
        assert!(collect::free_rid(rid));
    }
}

#[test]
fn thousand_instances_are_culled_by_camera_mask_and_sorted_by_depth() {
    let _guard = lock();
    setup();
    let viewport = scene::viewport_create();
    let scenario = scene::scenario_create();
    let camera = camera::camera_create();
    let mesh = scene::mesh_create();
    scene::viewport_set_active(viewport, true);
    scene::viewport_set_scenario(viewport, scenario);
    scene::viewport_set_size(viewport, 640, 360, 1);
    camera::camera_set_perspective(camera, 75.0, 16.0 / 9.0, 0.05, 100.0);
    camera::camera_set_transform(camera, Transform3D::IDENTITY);
    camera::camera_set_cull_mask(camera, 1);

    let mut culled = Vec::new();
    for transform in [
        Transform3D::new(Basis::IDENTITY, Vector3::new(1000.0, 0.0, -1.0)),
        Transform3D::new(Basis::IDENTITY, Vector3::new(-1000.0, 0.0, -1.0)),
        Transform3D::new(Basis::IDENTITY, Vector3::new(0.0, 0.0, 2.0)),
        Transform3D::new(Basis::IDENTITY, Vector3::new(0.0, 0.0, -2000.0)),
    ] {
        let instance = scene::instance_create();
        scene::instance_set_scenario(instance, scenario);
        scene::instance_set_base(instance, mesh);
        scene::instance_set_transform(instance, transform);
        scene::instance_set_custom_aabb(
            instance,
            Some(Aabb::new(
                Vector3::new(-0.1, -0.1, -0.1),
                Vector3::new(0.2, 0.2, 0.2),
            )),
        );
        culled.push(instance);
    }
    let unbased = scene::instance_create();
    scene::instance_set_scenario(unbased, scenario);
    scene::instance_set_transform(
        unbased,
        Transform3D::new(Basis::IDENTITY, Vector3::new(0.0, 0.0, -1.0)),
    );
    culled.push(unbased);

    let mut instances = Vec::new();
    for i in 0..1000 {
        let instance = scene::instance_create();
        scene::instance_set_scenario(instance, scenario);
        scene::instance_set_base(instance, mesh);
        scene::instance_set_transform(
            instance,
            Transform3D::new(
                bodot_core::math::Basis::IDENTITY,
                Vector3::new(0.0, 0.0, -1.0 - i as f32 * 0.001),
            ),
        );
        scene::instance_set_layers(instance, if i % 2 == 0 { 1 } else { 2 });
        scene::instance_set_custom_aabb(
            instance,
            Some(Aabb::new(
                Vector3::new(-0.1, -0.1, -0.1),
                Vector3::new(0.2, 0.2, 0.2),
            )),
        );
        instances.push(instance);
    }

    collect::draw();
    assert!(scene_draws().is_empty(), "no camera is attached yet");

    scene::viewport_attach_camera(viewport, camera);
    collect::draw();
    let draws = scene_draws();
    assert_eq!(draws.len(), 500);
    let expected: Vec<Rid> = instances
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == 0)
        .map(|(_, instance)| *instance)
        .collect();
    assert_eq!(
        draws.iter().map(|draw| draw.instance).collect::<Vec<_>>(),
        expected
    );
    assert!(draws
        .windows(2)
        .all(|pair| pair[0].distance <= pair[1].distance));

    for instance in instances.into_iter().chain(culled) {
        assert!(collect::free_rid(instance));
    }
    assert!(collect::free_rid(mesh));
    assert!(collect::free_rid(camera));
    assert!(collect::free_rid(viewport));
    assert!(collect::free_rid(scenario));
}

#[test]
fn free_rid_tears_down_every_cross_reference() {
    let _guard = lock();
    setup();
    let viewport = scene::viewport_create();
    let child_viewport = scene::viewport_create();
    scene::viewport_set_parent_viewport(child_viewport, viewport);
    let scenario = scene::scenario_create();
    let camera = camera::camera_create();
    let mesh = scene::mesh_create();
    let canvas = canvas::canvas_create();
    scene::viewport_set_active(viewport, true);
    scene::viewport_set_scenario(viewport, scenario);
    scene::viewport_attach_camera(viewport, camera);
    scene::viewport_attach_canvas(viewport, canvas);

    let instance = scene::instance_create();
    scene::instance_set_scenario(instance, scenario);
    scene::instance_set_base(instance, mesh);
    let parent = canvas::canvas_item_create();
    canvas::canvas_item_set_parent(parent, canvas);
    canvas::canvas_item_add_rect(
        parent,
        Rect2::from_xywh(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
        false,
    );
    let child = canvas::canvas_item_create();
    canvas::canvas_item_set_parent(child, parent);

    collect::draw();
    assert_eq!(collect::command_count(), 2);

    assert!(collect::free_rid(child));
    assert!(!collect::has(child));
    assert_eq!(canvas::canvas_item_get(parent).unwrap().children.len(), 0);

    assert!(collect::free_rid(canvas));
    assert!(!collect::has(canvas));
    assert_eq!(canvas::canvas_item_get(parent).unwrap().parent, Rid::none());
    assert!(scene::viewport_get(viewport).unwrap().canvases.is_empty());

    assert!(collect::free_rid(camera));
    assert!(!collect::has(camera));
    assert_eq!(scene::viewport_get(viewport).unwrap().camera, Rid::none());

    assert!(collect::free_rid(parent));
    assert!(!collect::has(parent));

    assert!(collect::free_rid(scenario));
    assert!(!collect::has(scenario));
    assert_eq!(scene::instance_get(instance).unwrap().scenario, Rid::none());

    assert!(collect::free_rid(mesh));
    assert!(!collect::has(mesh));
    assert_eq!(scene::instance_get(instance).unwrap().base, Rid::none());

    assert!(collect::free_rid(instance));
    assert!(!collect::has(instance));
    assert!(collect::free_rid(viewport));
    assert!(!collect::has(viewport));
    assert_eq!(
        scene::viewport_get(child_viewport).unwrap().parent_viewport,
        Rid::none()
    );
    assert!(collect::free_rid(child_viewport));
}

#[test]
fn rendering_server_is_a_registered_object_with_real_methods() {
    let _guard = lock();
    setup();
    let server = Object::new("RenderingServer").expect("RenderingServer is registered");
    let mut object = server.lock().unwrap();
    assert_eq!(object.get("render_loop_enabled"), Variant::Bool(true));
    object.set("render_loop_enabled", Variant::Bool(false));
    assert_eq!(object.get("render_loop_enabled"), Variant::Bool(false));

    let mesh = object.call("mesh_create", &[]).unwrap();
    let mesh_rid = match &mesh {
        Variant::Rid(rid) if rid.is_valid() => *rid,
        other => panic!("expected a valid RID, got {other:?}"),
    };
    let surface_count = object
        .call("mesh_get_surface_count", std::slice::from_ref(&mesh))
        .unwrap();
    assert_eq!(surface_count, Variant::Int(0));
    object
        .call("force_draw", &[Variant::Bool(false), Variant::Float(0.0)])
        .unwrap();
    object.call("free_rid", &[mesh]).unwrap();
    assert!(!collect::has(mesh_rid));
}

#[test]
fn mesh_arrays_are_cpu_resident_without_a_gpu() {
    let _guard = lock();
    setup();
    let mesh = scene::mesh_create();
    let mut arrays = vec![Variant::Nil; 13];
    arrays[0] = Variant::PackedVector3Array(PackedVector3Array(vec![
        Vector3::new(-1.0, -1.0, 0.0),
        Vector3::new(1.0, -1.0, 0.0),
        Vector3::new(0.0, 1.0, 0.0),
    ]));
    arrays[12] = Variant::PackedInt32Array(PackedInt32Array(vec![0, 1, 2]));
    let server = Object::new("RenderingServer").expect("RenderingServer is registered");
    server
        .lock()
        .expect("server lock")
        .call(
            "mesh_add_surface_from_arrays",
            &[
                Variant::Rid(mesh),
                Variant::Int(3),
                Variant::Array(VariantArray::from_vec(arrays)),
            ],
        )
        .expect("mesh surface arrays");
    assert_eq!(scene::mesh_get_surface_count(mesh), 1);
    assert!(collect::free_rid(mesh));
    assert_eq!(scene::mesh_get_surface_count(mesh), 0);
}
