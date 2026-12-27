//! Integration tests through the platform-neutral `DisplayBackend` trait.
//!
//! These exercise the same calls the display server makes: lifecycle, surface
//! recreation, window/screen queries, IME state and the mobile input stream.

use bodot_core::math::{Rect2i, Vector2, Vector2i};
use bodot_platform::android::display::AndroidDisplayBackend;
use bodot_platform::android::input::{MotionAction, MotionFrame, PointerSample};
use bodot_platform::android::insets::{DisplayCutout, DisplayMetrics, EdgeInsets, WindowInsets};
use bodot_platform::android::lifecycle::{LifecycleEvent, MemoryTrimLevel, NativeWindowHandle};
use bodot_platform::android::pacing::ThermalStatus;
use bodot_servers::display::{
    DisplayBackend, DisplayEvent, GestureEvent, LifecycleState, MobileInputEvent,
    VirtualKeyboardRequest, VirtualKeyboardType, MAIN_WINDOW_ID,
};

fn portrait() -> AndroidDisplayBackend {
    AndroidDisplayBackend::new(
        DisplayMetrics::new(1080, 2400, 420),
        WindowInsets::new(EdgeInsets::vertical(80), DisplayCutout::none()),
    )
}

fn down(id: u64, position: Vector2, time: u64) -> MotionFrame {
    MotionFrame {
        action: MotionAction::Down,
        changed_pointer: Some(id),
        pointers: vec![PointerSample::finger(id, position)],
        time_millis: time,
    }
}

fn up(id: u64, position: Vector2, time: u64) -> MotionFrame {
    MotionFrame {
        action: MotionAction::Up,
        changed_pointer: Some(id),
        pointers: vec![PointerSample::finger(id, position)],
        time_millis: time,
    }
}

#[test]
fn trait_window_and_surface_lifecycle_survive_recreation_at_a_new_size() {
    let mut backend = portrait();
    assert_eq!(backend.window_ids(), vec![MAIN_WINDOW_ID]);
    assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);

    backend.lifecycle(LifecycleState::Resumed);
    let first = backend
        .surface_created(1080, 2400, NativeWindowHandle::new(0x1000))
        .unwrap();
    let info = backend.window_info(MAIN_WINDOW_ID).unwrap();
    assert!(info.drawable);
    assert!(info.focused);
    assert_eq!(info.size, Vector2i::new(1080, 2400));

    backend.surface_changed(720, 1600).unwrap();
    assert_eq!(
        backend.window_info(MAIN_WINDOW_ID).unwrap().size,
        Vector2i::new(720, 1600)
    );
    assert!(backend
        .process_events()
        .contains(&DisplayEvent::WindowResized {
            window: MAIN_WINDOW_ID,
            size: Vector2i::new(720, 1600),
        }));

    backend.surface_destroyed().unwrap();
    assert!(!backend.lifecycle_state().is_current(first));
    assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
    assert!(backend
        .process_events()
        .contains(&DisplayEvent::Lifecycle(LifecycleState::SurfaceLost)));

    let second = backend
        .surface_created(720, 1600, NativeWindowHandle::new(0x2000))
        .unwrap();
    assert_ne!(first.generation, second.generation);
    assert!(backend.lifecycle_state().is_current(second));
    assert!(backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
}

#[test]
fn trait_safe_area_and_ime_match_the_usable_viewport() {
    let mut backend = AndroidDisplayBackend::new(
        DisplayMetrics::new(1080, 2400, 420),
        WindowInsets::new(
            EdgeInsets::new(0, 63, 0, 84),
            DisplayCutout::new(
                EdgeInsets::new(0, 120, 0, 0),
                vec![Rect2i::from_xywh(390, 0, 300, 120)],
            ),
        )
        .with_ime(EdgeInsets::new(0, 0, 0, 900)),
    );
    backend.lifecycle(LifecycleState::Resumed);

    let screen = backend.screen_info(0).unwrap();
    assert_eq!(screen.safe_area, Rect2i::from_xywh(0, 120, 1080, 2196));
    assert_eq!(screen.usable_rect, Rect2i::from_xywh(0, 120, 1080, 1380));
    assert_eq!(screen.cutouts, vec![Rect2i::from_xywh(390, 0, 300, 120)]);
    assert_eq!(backend.virtual_keyboard_height(), 900);
    assert!(backend.ime_state().active);

    backend
        .show_virtual_keyboard(
            MAIN_WINDOW_ID,
            VirtualKeyboardRequest {
                existing_text: "name".to_string(),
                position: Rect2i::from_xywh(100, 1500, 400, 80),
                kind: VirtualKeyboardType::Default,
                max_length: 64,
                cursor_start: 4,
                cursor_end: 4,
            },
        )
        .unwrap();
    assert_eq!(backend.ime_state().cursor, Vector2i::new(100, 1500));

    backend.hide_virtual_keyboard().unwrap();
    assert_eq!(backend.virtual_keyboard_height(), 0);
    assert_eq!(
        backend.screen_info(0).unwrap().usable_rect,
        Rect2i::from_xywh(0, 120, 1080, 2196)
    );
}

#[test]
fn trait_touch_stream_produces_taps_and_pause_cancels_active_pointers() {
    let mut backend = portrait();
    backend.lifecycle(LifecycleState::Resumed);
    backend
        .surface_created(1080, 2400, NativeWindowHandle::NONE)
        .unwrap();

    backend
        .dispatch_motion(&down(4, Vector2::new(10.0, 10.0), 0))
        .unwrap();
    backend
        .dispatch_motion(&up(4, Vector2::new(10.0, 10.0), 40))
        .unwrap();
    let touch = backend.drain_mobile_input();
    assert!(matches!(
        touch.as_slice(),
        [MobileInputEvent::Touch(down), MobileInputEvent::Touch(up)]
            if down.point.id == 4 && up.point.id == 4
    ));
    backend.advance_input(400);
    assert!(backend.drain_mobile_input().iter().any(|event| matches!(
        event,
        MobileInputEvent::Gesture(GestureEvent::Tap { position })
            if *position == Vector2::new(10.0, 10.0)
    )));

    backend
        .dispatch_motion(&down(9, Vector2::new(20.0, 20.0), 500))
        .unwrap();
    backend.lifecycle(LifecycleState::Paused);
    assert!(backend.drain_mobile_input().iter().any(|event| matches!(
        event,
        MobileInputEvent::Touch(touch)
            if touch.point.id == 9 && touch.phase == bodot_servers::display::TouchPhase::Cancel
    )));
    assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
    assert!(backend.surface().is_some());
}

#[test]
fn trait_thermal_and_memory_events_reach_pacing_and_state() {
    let mut backend = portrait();
    backend.lifecycle(LifecycleState::Resumed);
    backend
        .surface_created(1080, 2400, NativeWindowHandle::new(0x10))
        .unwrap();

    backend.set_thermal_status(ThermalStatus::Critical).unwrap();
    assert_eq!(backend.pacing_policy().effective_fps, 15);
    assert!(backend
        .process_events()
        .contains(&DisplayEvent::Lifecycle(LifecycleState::ThermalCritical)));

    backend.set_thermal_status(ThermalStatus::Nominal).unwrap();
    assert_eq!(backend.pacing_policy().effective_fps, 15);
    backend.advance_time(0.5);
    assert_eq!(backend.pacing_policy().effective_fps, 20);

    backend.trim_memory(MemoryTrimLevel::RunningLow).unwrap();
    assert_eq!(backend.memory_trim(), Some(MemoryTrimLevel::RunningLow));
    backend.trim_memory(MemoryTrimLevel::Complete).unwrap();
    assert_eq!(backend.memory_trim(), Some(MemoryTrimLevel::Complete));
}

#[test]
fn explicit_lifecycle_events_can_drive_the_backend_without_the_coarse_hook() {
    let mut backend = portrait();
    backend.apply_event(LifecycleEvent::Start).unwrap();
    backend.apply_event(LifecycleEvent::Resume).unwrap();
    backend
        .apply_event(LifecycleEvent::SurfaceCreated {
            width: 1080,
            height: 2400,
            native_window: NativeWindowHandle::new(0x99),
        })
        .unwrap();
    assert!(backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
    backend.apply_event(LifecycleEvent::Stop).unwrap();
    assert!(backend.surface().is_none());
    assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
}
