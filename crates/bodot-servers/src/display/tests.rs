use bodot_core::math::Vector2i;
use bodot_core::object::Object;
use bodot_core::variant::Variant;

use super::backend::{
    DisplayBackend, DisplayEvent, MouseMode, ScreenOrientation, WindowFlag, WindowMode, WindowSpec,
    MAIN_WINDOW_ID,
};
use super::class::{init_display_classes, DisplayServerState};
use super::headless::HeadlessBackend;

fn setup() {
    init_display_classes();
}

fn headless_object() -> std::sync::Arc<std::sync::Mutex<Object>> {
    setup();
    let server = Object::new("DisplayServer").expect("DisplayServer is registered");
    assert!(server
        .lock()
        .unwrap()
        .set_state(DisplayServerState::headless()));
    server
}

#[test]
fn display_server_class_exposes_only_working_headless_methods() {
    let server = headless_object();
    let mut server = server.lock().unwrap();

    assert_eq!(
        server.call("get_name", &[]).unwrap(),
        Variant::String(bodot_core::string::GString::from_utf8("headless"))
    );
    assert_eq!(
        server.call("has_feature", &[Variant::Int(5)]).unwrap(),
        Variant::Bool(true)
    );
    assert_eq!(
        server.call("has_feature", &[Variant::Int(2)]).unwrap(),
        Variant::Bool(false)
    );
    assert_eq!(
        server.call("get_screen_count", &[]).unwrap(),
        Variant::Int(1)
    );
    assert_eq!(
        server.call("screen_get_size", &[]).unwrap(),
        Variant::Vector2i(Vector2i::new(1280, 720))
    );
    assert_eq!(
        server.call("screen_get_dpi", &[]).unwrap(),
        Variant::Int(96)
    );

    assert_eq!(
        server.call("window_get_size", &[]).unwrap(),
        Variant::Vector2i(Vector2i::new(1152, 648))
    );
    server
        .call(
            "window_set_size",
            &[Variant::Vector2i(Vector2i::new(800, 450))],
        )
        .unwrap();
    assert_eq!(
        server.call("window_get_size", &[]).unwrap(),
        Variant::Vector2i(Vector2i::new(800, 450))
    );

    server
        .call(
            "window_set_position",
            &[Variant::Vector2i(Vector2i::new(12, 34))],
        )
        .unwrap();
    assert_eq!(
        server.call("window_get_position", &[]).unwrap(),
        Variant::Vector2i(Vector2i::new(12, 34))
    );

    server
        .call(
            "window_set_mode",
            &[Variant::Int(WindowMode::Fullscreen.as_i64())],
        )
        .unwrap();
    assert_eq!(
        server.call("window_get_mode", &[]).unwrap(),
        Variant::Int(WindowMode::Fullscreen.as_i64())
    );

    server
        .call(
            "window_set_flag",
            &[
                Variant::Int(WindowFlag::AlwaysOnTop as i64),
                Variant::Bool(true),
            ],
        )
        .unwrap();
    assert_eq!(
        server
            .call(
                "window_get_flag",
                &[Variant::Int(WindowFlag::AlwaysOnTop as i64)]
            )
            .unwrap(),
        Variant::Bool(true)
    );

    server
        .call(
            "window_set_min_size",
            &[Variant::Vector2i(Vector2i::new(320, 200))],
        )
        .unwrap();
    server
        .call(
            "window_set_max_size",
            &[Variant::Vector2i(Vector2i::new(1920, 1080))],
        )
        .unwrap();
    assert_eq!(
        server.call("window_get_min_size", &[]).unwrap(),
        Variant::Vector2i(Vector2i::new(320, 200))
    );
    assert_eq!(
        server.call("window_get_max_size", &[]).unwrap(),
        Variant::Vector2i(Vector2i::new(1920, 1080))
    );

    server.call("window_move_to_foreground", &[]).unwrap();
    server.call("window_request_attention", &[]).unwrap();
    assert_eq!(
        server.call("window_is_focused", &[]).unwrap(),
        Variant::Bool(true)
    );
    assert_eq!(
        server.call("window_can_draw", &[]).unwrap(),
        Variant::Bool(true)
    );

    server
        .call(
            "clipboard_set",
            &[Variant::String(bodot_core::string::GString::from_utf8(
                "hello Bodot",
            ))],
        )
        .unwrap();
    assert_eq!(
        server.call("clipboard_has", &[]).unwrap(),
        Variant::Bool(true)
    );
    assert_eq!(
        server.call("clipboard_get", &[]).unwrap(),
        Variant::String(bodot_core::string::GString::from_utf8("hello Bodot"))
    );

    match server.call("get_window_list", &[]).unwrap() {
        Variant::PackedInt32Array(ids) => assert_eq!(ids.as_slice(), &[0]),
        other => panic!("expected window list, got {other:?}"),
    }
    assert_eq!(
        server
            .call(
                "get_window_at_screen_position",
                &[Variant::Vector2i(Vector2i::new(20, 40))]
            )
            .unwrap(),
        Variant::Int(0)
    );
    assert_eq!(
        server
            .call(
                "get_screen_from_rect",
                &[Variant::Rect2(bodot_core::math::Rect2::from_xywh(
                    0.0, 0.0, 64.0, 64.0
                ))]
            )
            .unwrap(),
        Variant::Int(0)
    );
    assert_eq!(
        server.call("window_get_current_screen", &[]).unwrap(),
        Variant::Int(0)
    );
    assert_eq!(
        server
            .call("window_get_native_handle", &[Variant::Int(1)])
            .unwrap(),
        Variant::Int(0)
    );
    assert_eq!(
        server.call("window_get_attached_instance_id", &[]).unwrap(),
        Variant::Int(0)
    );
    assert_eq!(
        server.call("get_display_safe_area", &[]).unwrap(),
        Variant::Rect2i(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720))
    );
    match server.call("get_display_cutouts", &[]).unwrap() {
        Variant::Array(cutouts) => assert!(cutouts.is_empty()),
        other => panic!("expected cutout array, got {other:?}"),
    }
    server
        .call("screen_set_orientation", &[Variant::Int(1)])
        .unwrap();
    assert_eq!(
        server.call("screen_get_orientation", &[]).unwrap(),
        Variant::Int(1)
    );
    server
        .call(
            "mouse_set_mode",
            &[Variant::Int(MouseMode::Hidden.as_i64())],
        )
        .unwrap();
    assert_eq!(
        server.call("mouse_get_mode", &[]).unwrap(),
        Variant::Int(MouseMode::Hidden.as_i64())
    );
    server
        .call("warp_mouse", &[Variant::Vector2i(Vector2i::new(9, 11))])
        .unwrap();
    assert_eq!(
        server.call("mouse_get_position", &[]).unwrap(),
        Variant::Vector2i(Vector2i::new(9, 11))
    );
    server
        .call(
            "cursor_set_shape",
            &[Variant::Int(super::backend::CursorShape::Ibeam.as_i64())],
        )
        .unwrap();
    assert_eq!(
        server.call("cursor_get_shape", &[]).unwrap(),
        Variant::Int(super::backend::CursorShape::Ibeam.as_i64())
    );
    assert!(server.call("window_get_size", &[Variant::Int(99)]).is_err());
    server.call("process_events", &[]).unwrap();
}

#[test]
fn headless_backend_owns_window_lifecycle_and_events() {
    let mut backend = HeadlessBackend::with_title_and_size("Bodot", Vector2i::new(640, 480));
    assert_eq!(backend.name(), "headless");
    assert_eq!(backend.window_ids(), vec![MAIN_WINDOW_ID]);
    assert_eq!(backend.window_info(MAIN_WINDOW_ID).unwrap().title, "Bodot");

    backend.set_window_title(MAIN_WINDOW_ID, "Renamed").unwrap();
    backend
        .set_window_size(MAIN_WINDOW_ID, Vector2i::new(320, 240))
        .unwrap();
    backend
        .set_window_position(MAIN_WINDOW_ID, Vector2i::new(10, 20))
        .unwrap();
    backend
        .set_window_mode(MAIN_WINDOW_ID, WindowMode::Minimized)
        .unwrap();
    assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
    backend
        .set_window_mode(MAIN_WINDOW_ID, WindowMode::Windowed)
        .unwrap();
    backend.show_window(MAIN_WINDOW_ID).unwrap();
    assert!(backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
    assert_eq!(
        backend.window_at(Vector2i::new(15, 25)),
        Some(MAIN_WINDOW_ID)
    );
    assert_eq!(backend.window_at(Vector2i::new(400, 400)), None);

    let mut child_spec = WindowSpec::new("Popup", Vector2i::new(100, 80));
    child_spec.position = Vector2i::new(40, 40);
    let child = backend.create_window(child_spec).unwrap();
    assert_eq!(backend.window_ids(), vec![MAIN_WINDOW_ID, child]);
    backend.set_window_transient(child, MAIN_WINDOW_ID).unwrap();
    assert_eq!(
        backend.window_info(child).unwrap().transient_parent,
        Some(MAIN_WINDOW_ID)
    );
    backend.move_window_to_foreground(child).unwrap();
    assert!(backend.window_info(child).unwrap().focused);
    assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().focused);

    backend.push_event(DisplayEvent::WindowCloseRequested(child));
    assert_eq!(
        backend.process_events(),
        vec![DisplayEvent::WindowCloseRequested(child)]
    );

    assert!(backend.destroy_window(MAIN_WINDOW_ID).is_err());
    assert!(backend.destroy_window(999).is_err());
    backend.destroy_window(child).unwrap();
    assert_eq!(backend.window_ids(), vec![MAIN_WINDOW_ID]);

    backend
        .set_screen_orientation(0, ScreenOrientation::Portrait)
        .unwrap();
    assert_eq!(backend.screen_orientation(), ScreenOrientation::Portrait);
    assert_eq!(
        backend.screen_info(0).unwrap().size,
        Vector2i::new(1280, 720)
    );
    assert!(backend.screen_info(5).is_none());

    backend.set_clipboard("clip");
    assert_eq!(backend.clipboard(), "clip");
    assert!(backend.clipboard_is_set());
    backend.set_mouse_mode(MouseMode::Hidden).unwrap();
    assert_eq!(backend.mouse_mode(), MouseMode::Hidden);
    backend.warp_mouse(Vector2i::new(5, 6)).unwrap();
    assert_eq!(backend.mouse_position(), Vector2i::new(5, 6));
}

#[cfg(target_os = "linux")]
#[test]
fn x11_backend_drives_a_real_window_when_display_is_available() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("skipping X11 test: DISPLAY is not set");
        return;
    }
    use super::x11::X11Backend;

    let mut backend =
        X11Backend::connect(WindowSpec::new("Bodot X11 test", Vector2i::new(320, 240)))
            .expect("connect to DISPLAY");
    assert_eq!(backend.name(), "X11");
    assert_eq!(backend.screen_count(), 1);
    assert!(backend.screen_info(0).unwrap().size.x > 0);
    assert_eq!(
        backend.window_info(MAIN_WINDOW_ID).unwrap().title,
        "Bodot X11 test"
    );

    backend
        .set_window_title(MAIN_WINDOW_ID, "Bodot X11 renamed")
        .unwrap();
    assert_eq!(
        backend.window_info(MAIN_WINDOW_ID).unwrap().title,
        "Bodot X11 renamed"
    );
    backend
        .set_window_size(MAIN_WINDOW_ID, Vector2i::new(400, 300))
        .unwrap();
    backend
        .set_window_position(MAIN_WINDOW_ID, Vector2i::new(25, 35))
        .unwrap();
    let info = backend.window_info(MAIN_WINDOW_ID).unwrap();
    assert_eq!(info.size, Vector2i::new(400, 300));
    assert_eq!(info.position, Vector2i::new(25, 35));
    backend
        .set_window_flag(MAIN_WINDOW_ID, WindowFlag::Borderless, true)
        .unwrap();
    assert!(backend.window_info(MAIN_WINDOW_ID).unwrap().flags & WindowFlag::Borderless.bit() != 0);
    backend
        .set_window_flag(MAIN_WINDOW_ID, WindowFlag::Borderless, false)
        .unwrap();
    backend
        .set_window_mode(MAIN_WINDOW_ID, WindowMode::Windowed)
        .unwrap();
    backend.move_window_to_foreground(MAIN_WINDOW_ID).unwrap();
    backend.request_window_attention(MAIN_WINDOW_ID).unwrap();
    backend.set_clipboard("x11 clipboard");
    assert_eq!(backend.clipboard(), "x11 clipboard");
    backend
        .set_cursor_shape(super::backend::CursorShape::Ibeam)
        .unwrap();
    assert_eq!(backend.cursor_shape(), super::backend::CursorShape::Ibeam);
    backend.process_events();

    let mut child_spec = WindowSpec::new("X11 child", Vector2i::new(64, 48));
    child_spec.position = Vector2i::new(50, 50);
    let child = backend.create_window(child_spec).unwrap();
    assert!(backend.window_ids().contains(&child));
    backend.set_window_transient(child, MAIN_WINDOW_ID).unwrap();
    backend.destroy_window(child).unwrap();
    assert!(!backend.window_ids().contains(&child));
}
