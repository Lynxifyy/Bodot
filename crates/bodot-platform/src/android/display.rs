//! `DisplayBackend` implementation for Android.
//!
//! Upstream reference:
//! `platform/android/display_server_android.cpp` for the single main window,
//! display size, safe area/cutouts, virtual keyboard and `window_can_draw`,
//! plus `platform/android/java/.../Godot.kt` for lifecycle ordering.
//!
//! This backend owns state only. The JNI layer feeds it `surface_created`,
//! `dispatch_motion`, insets and thermal/battery updates; Vulkan surface
//! creation and presentation stay in the driver.

use std::collections::VecDeque;

use bodot_core::math::{Rect2i, Vector2i};
use bodot_servers::display::{
    BackendCapabilities, CursorShape, DisplayBackend, DisplayError, DisplayEvent, ImeState,
    LifecycleState, MobileInputEvent, MouseMode, ScreenInfo, ScreenOrientation, VSyncMode,
    VirtualKeyboardRequest, WindowFlag, WindowId, WindowInfo, WindowMode, WindowSpec,
    INVALID_SCREEN, MAIN_WINDOW_ID,
};

use super::input::{Haptics, InputError, MotionFrame, TouchInput};
use super::insets::{DisplayMetrics, EdgeInsets, ViewportLayout, WindowInsets};
use super::lifecycle::{
    AndroidLifecycle, LifecycleEffect, LifecycleError, LifecycleEvent, MemoryTrimLevel,
    NativeWindowHandle, Phase, SurfaceToken,
};
use super::pacing::{FramePacer, FramePolicy, PacingConfig, ThermalStatus};

#[derive(Clone, Debug)]
struct WindowRecord {
    info: WindowInfo,
    shown: bool,
}

/// Android display backend. One main window, one screen, real lifecycle and
/// touch state; subwindows and emulated desktop features are intentionally
/// absent.
#[derive(Clone, Debug)]
pub struct AndroidDisplayBackend {
    window: Option<WindowRecord>,
    screen: ScreenInfo,
    metrics: DisplayMetrics,
    insets: WindowInsets,
    layout: ViewportLayout,
    lifecycle: AndroidLifecycle,
    events: VecDeque<DisplayEvent>,
    mobile_events: VecDeque<MobileInputEvent>,
    input: TouchInput,
    haptics: Haptics,
    pacer: FramePacer,
    ime: ImeState,
    clipboard: String,
    clipboard_set: bool,
    mouse_mode: MouseMode,
    cursor_shape: CursorShape,
    activity_handle: u64,
    requested_orientation: ScreenOrientation,
}

impl AndroidDisplayBackend {
    pub fn new(metrics: DisplayMetrics, insets: WindowInsets) -> Self {
        let layout = metrics.viewport(insets.clone());
        let screen = screen_info(metrics, &layout);
        let ime_active = insets.ime_visible;
        let ime_exclusion = layout.ime_rect.unwrap_or_default();
        let info = WindowInfo {
            id: MAIN_WINDOW_ID,
            title: "Bodot".to_string(),
            position: Vector2i::ZERO,
            size: layout.window.size,
            size_with_decorations: layout.window.size,
            mode: WindowMode::Fullscreen,
            vsync: VSyncMode::Enabled,
            flags: 0,
            focused: false,
            drawable: false,
            current_screen: 0,
            min_size: Vector2i::ZERO,
            max_size: Vector2i::new(i32::MAX, i32::MAX),
            transient_parent: None,
            attached_instance_id: 0,
        };
        Self {
            window: Some(WindowRecord { info, shown: true }),
            screen,
            metrics,
            insets,
            layout,
            lifecycle: AndroidLifecycle::new(),
            events: VecDeque::new(),
            mobile_events: VecDeque::new(),
            input: TouchInput::default(),
            haptics: Haptics::default(),
            pacer: FramePacer::new(PacingConfig::default()),
            ime: ImeState {
                active: ime_active,
                cursor: Vector2i::ZERO,
                exclusion_rect: ime_exclusion,
            },
            clipboard: String::new(),
            clipboard_set: false,
            mouse_mode: MouseMode::Visible,
            cursor_shape: CursorShape::Arrow,
            activity_handle: 0,
            requested_orientation: metrics.orientation(),
        }
    }

    pub fn metrics(&self) -> DisplayMetrics {
        self.metrics
    }

    pub fn insets(&self) -> &WindowInsets {
        &self.insets
    }

    pub fn layout(&self) -> &ViewportLayout {
        &self.layout
    }

    pub fn lifecycle_state(&self) -> &AndroidLifecycle {
        &self.lifecycle
    }

    pub fn surface(&self) -> Option<SurfaceToken> {
        self.lifecycle.surface()
    }

    pub fn phase(&self) -> Phase {
        self.lifecycle.phase()
    }

    pub fn memory_trim(&self) -> Option<MemoryTrimLevel> {
        self.lifecycle.memory_trim()
    }

    pub fn thermal_status(&self) -> ThermalStatus {
        self.pacer.thermal_status()
    }

    pub fn pacing_policy(&self) -> FramePolicy {
        self.pacer.policy()
    }

    pub fn requested_orientation(&self) -> ScreenOrientation {
        self.requested_orientation
    }

    pub fn haptics(&self) -> &Haptics {
        &self.haptics
    }

    pub fn haptics_mut(&mut self) -> &mut Haptics {
        &mut self.haptics
    }

    pub fn set_activity_handle(&mut self, handle: u64) {
        self.activity_handle = handle;
    }

    pub fn set_insets(&mut self, insets: WindowInsets) {
        self.insets = insets;
        self.rebuild_layout();
        self.ime.active = self.insets.ime_visible;
        self.ime.exclusion_rect = self.layout.ime_rect.unwrap_or_default();
    }

    pub fn set_battery(&mut self, percent: u8, charging: bool) {
        self.pacer.set_battery(percent, charging);
    }

    /// Advances cooling recovery. Call once per rendered frame.
    pub fn advance_time(&mut self, delta_secs: f32) {
        self.pacer.update(delta_secs);
    }

    pub fn set_thermal_status(&mut self, status: ThermalStatus) -> Result<(), LifecycleError> {
        self.apply_event(LifecycleEvent::Thermal(status))
    }

    pub fn trim_memory(&mut self, level: MemoryTrimLevel) -> Result<(), LifecycleError> {
        self.apply_event(LifecycleEvent::MemoryTrim(level))
    }

    pub fn set_focus(&mut self, focused: bool) -> Result<(), LifecycleError> {
        self.apply_event(LifecycleEvent::FocusChanged(focused))
    }

    pub fn surface_created(
        &mut self,
        width: i32,
        height: i32,
        native_window: NativeWindowHandle,
    ) -> Result<SurfaceToken, LifecycleError> {
        let effects = self.lifecycle.apply(LifecycleEvent::SurfaceCreated {
            width,
            height,
            native_window,
        })?;
        let token = effects.iter().find_map(|effect| match effect {
            LifecycleEffect::SurfaceCreated(token) => Some(*token),
            _ => None,
        });
        self.handle_effects(effects);
        token.ok_or(LifecycleError::NoSurface)
    }

    pub fn surface_changed(&mut self, width: i32, height: i32) -> Result<(), LifecycleError> {
        self.apply_event(LifecycleEvent::SurfaceChanged { width, height })
    }

    pub fn surface_destroyed(&mut self) -> Result<(), LifecycleError> {
        self.apply_event(LifecycleEvent::SurfaceDestroyed)
    }

    pub fn dispatch_motion(
        &mut self,
        frame: &MotionFrame,
    ) -> Result<Vec<MobileInputEvent>, InputError> {
        let events = self.input.process(frame)?;
        self.mobile_events.extend(events.iter().copied());
        Ok(events)
    }

    pub fn advance_input(&mut self, now_millis: u64) -> Vec<MobileInputEvent> {
        let events = self.input.advance(now_millis);
        self.mobile_events.extend(events.iter().copied());
        events
    }

    pub fn cancel_input(&mut self) -> Vec<MobileInputEvent> {
        let events = self.input.cancel();
        self.mobile_events.extend(events.iter().copied());
        events
    }

    pub fn apply_event(&mut self, event: LifecycleEvent) -> Result<(), LifecycleError> {
        let effects = self.lifecycle.apply(event)?;
        self.handle_effects(effects);
        Ok(())
    }

    fn handle_effects(&mut self, effects: Vec<LifecycleEffect>) {
        for effect in effects {
            match effect {
                LifecycleEffect::PhaseChanged(phase) => {
                    let coarse = match phase {
                        Phase::Resumed => LifecycleState::Resumed,
                        Phase::Paused | Phase::Stopped => LifecycleState::Paused,
                        Phase::Init | Phase::Started => continue,
                    };
                    if matches!(phase, Phase::Paused | Phase::Stopped) {
                        self.cancel_input();
                    }
                    self.events.push_back(DisplayEvent::Lifecycle(coarse));
                }
                LifecycleEffect::FocusChanged(focused) => {
                    self.events.push_back(DisplayEvent::WindowFocusChanged {
                        window: MAIN_WINDOW_ID,
                        focused,
                    });
                    if !focused {
                        self.cancel_input();
                    }
                }
                LifecycleEffect::SurfaceCreated(token) => {
                    self.resize_window(token.size);
                    self.events
                        .push_back(DisplayEvent::Lifecycle(LifecycleState::SurfaceRestored));
                }
                LifecycleEffect::SurfaceChanged { current, .. } => {
                    self.resize_window(current.size);
                    self.events.push_back(DisplayEvent::WindowResized {
                        window: MAIN_WINDOW_ID,
                        size: current.size,
                    });
                }
                LifecycleEffect::SurfaceLost(_) => {
                    self.cancel_input();
                    self.events
                        .push_back(DisplayEvent::Lifecycle(LifecycleState::SurfaceLost));
                }
                LifecycleEffect::MemoryTrim(_) => {}
                LifecycleEffect::ThermalChanged(status) => {
                    self.pacer.set_thermal_status(status);
                    if matches!(
                        status,
                        ThermalStatus::Critical
                            | ThermalStatus::Emergency
                            | ThermalStatus::Shutdown
                    ) {
                        self.events
                            .push_back(DisplayEvent::Lifecycle(LifecycleState::ThermalCritical));
                    }
                }
            }
        }
    }

    fn resize_window(&mut self, size: Vector2i) {
        let size = Vector2i::new(size.x.max(1), size.y.max(1));
        if self.metrics.window_rect().size == size {
            return;
        }
        self.metrics.width = size.x;
        self.metrics.height = size.y;
        self.rebuild_layout();
    }

    fn rebuild_layout(&mut self) {
        self.layout = self.metrics.viewport(self.insets.clone());
        self.screen = screen_info(self.metrics, &self.layout);
        if let Some(window) = self.window.as_mut() {
            window.info.size = self.layout.window.size;
            window.info.size_with_decorations = self.layout.window.size;
            window.info.position = Vector2i::ZERO;
        }
    }

    fn window_mut(&mut self, window: WindowId) -> Result<&mut WindowRecord, DisplayError> {
        if window != MAIN_WINDOW_ID {
            return Err(DisplayError::UnknownWindow(window));
        }
        self.window
            .as_mut()
            .ok_or(DisplayError::UnknownWindow(window))
    }

    fn window_info_for(&self, window: WindowId) -> Option<WindowInfo> {
        let record = self.window.as_ref().filter(|_| window == MAIN_WINDOW_ID)?;
        let mut info = record.info.clone();
        info.focused = self.lifecycle.focused();
        info.drawable = self.can_draw_now();
        Some(info)
    }

    fn can_draw_now(&self) -> bool {
        self.window.as_ref().is_some_and(|window| window.shown)
            && self.lifecycle.phase() == Phase::Resumed
            && self.lifecycle.surface().is_some()
    }
}

fn screen_info(metrics: DisplayMetrics, layout: &ViewportLayout) -> ScreenInfo {
    ScreenInfo {
        position: Vector2i::ZERO,
        size: layout.window.size,
        usable_rect: layout.usable_rect,
        dpi: metrics.density_dpi as i64,
        scale: metrics.density_scale(),
        refresh_rate: metrics.refresh_rate,
        orientation: metrics.orientation(),
        safe_area: layout.safe_area,
        cutouts: layout.cutout_rects.clone(),
    }
}

impl DisplayBackend for AndroidDisplayBackend {
    fn name(&self) -> &'static str {
        "android"
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            subwindows: false,
            touchscreen: true,
            stylus: true,
            gamepads: true,
            haptics: true,
            mouse: false,
            mouse_warp: false,
            clipboard: true,
            primary_clipboard: false,
            cursor_shape: false,
            custom_cursor_shape: false,
            ime: true,
            virtual_keyboard: true,
            safe_area_cutouts: true,
            surface_recreation: true,
            orientation: true,
            keep_screen_on: true,
            native_dialogs: false,
            screen_capture: false,
            text_to_speech: false,
            accessibility: false,
            global_menu: false,
            status_indicator: false,
            hardware_keyboard: false,
        }
    }

    fn screen_count(&self) -> usize {
        1
    }

    fn primary_screen(&self) -> i64 {
        0
    }

    fn screen_info(&self, screen: i64) -> Option<ScreenInfo> {
        (screen == 0 || screen == INVALID_SCREEN).then(|| self.screen.clone())
    }

    fn screen_orientation(&self) -> ScreenOrientation {
        self.screen.orientation
    }

    fn set_screen_orientation(
        &mut self,
        screen: i64,
        orientation: ScreenOrientation,
    ) -> Result<(), DisplayError> {
        if screen != 0 && screen != INVALID_SCREEN {
            return Err(DisplayError::InvalidScreen(screen));
        }
        self.requested_orientation = orientation;
        Ok(())
    }

    fn window_ids(&self) -> Vec<WindowId> {
        self.window
            .as_ref()
            .map(|_| vec![MAIN_WINDOW_ID])
            .unwrap_or_default()
    }

    fn window_info(&self, window: WindowId) -> Option<WindowInfo> {
        self.window_info_for(window)
    }

    fn create_window(&mut self, spec: WindowSpec) -> Result<WindowId, DisplayError> {
        if self.window.is_some() {
            return Err(DisplayError::InvalidValue(
                "Android exposes only the main window".to_string(),
            ));
        }
        if spec.size.x <= 0 || spec.size.y <= 0 {
            return Err(DisplayError::InvalidValue(format!(
                "invalid window size {}x{}",
                spec.size.x, spec.size.y
            )));
        }
        let info = WindowInfo {
            id: MAIN_WINDOW_ID,
            title: spec.title,
            position: Vector2i::ZERO,
            size: self.layout.window.size,
            size_with_decorations: self.layout.window.size,
            mode: spec.mode,
            vsync: spec.vsync,
            flags: spec.flags,
            focused: false,
            drawable: false,
            current_screen: 0,
            min_size: Vector2i::ZERO,
            max_size: Vector2i::new(i32::MAX, i32::MAX),
            transient_parent: None,
            attached_instance_id: 0,
        };
        self.window = Some(WindowRecord { info, shown: true });
        Ok(MAIN_WINDOW_ID)
    }

    fn destroy_window(&mut self, window: WindowId) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        if self.lifecycle.surface().is_some() {
            if let Ok(effects) = self.lifecycle.apply(LifecycleEvent::SurfaceDestroyed) {
                self.handle_effects(effects);
            }
        }
        self.cancel_input();
        self.window = None;
        Ok(())
    }

    fn show_window(&mut self, window: WindowId) -> Result<(), DisplayError> {
        self.window_mut(window)?.shown = true;
        Ok(())
    }

    fn set_window_title(&mut self, window: WindowId, title: &str) -> Result<(), DisplayError> {
        self.window_mut(window)?.info.title = title.to_string();
        Ok(())
    }

    fn set_window_size(&mut self, window: WindowId, _size: Vector2i) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        Err(DisplayError::Unsupported(
            "resizing the Android main window",
        ))
    }

    fn set_window_position(
        &mut self,
        window: WindowId,
        _position: Vector2i,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        Err(DisplayError::Unsupported("moving the Android main window"))
    }

    fn set_window_mode(&mut self, window: WindowId, mode: WindowMode) -> Result<(), DisplayError> {
        // Android only toggles immersive mode; non-fullscreen requests report
        // maximized, matching DisplayServerAndroid.
        let applied = match mode {
            WindowMode::Fullscreen | WindowMode::ExclusiveFullscreen => WindowMode::Fullscreen,
            _ => WindowMode::Maximized,
        };
        self.window_mut(window)?.info.mode = applied;
        Ok(())
    }

    fn set_window_vsync(&mut self, window: WindowId, vsync: VSyncMode) -> Result<(), DisplayError> {
        self.window_mut(window)?.info.vsync = vsync;
        Ok(())
    }

    fn set_window_flag(
        &mut self,
        window: WindowId,
        _flag: WindowFlag,
        _enabled: bool,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        Err(DisplayError::Unsupported("Android window flags"))
    }

    fn set_window_min_size(
        &mut self,
        window: WindowId,
        _size: Vector2i,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        Err(DisplayError::Unsupported("Android minimum window size"))
    }

    fn set_window_max_size(
        &mut self,
        window: WindowId,
        _size: Vector2i,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        Err(DisplayError::Unsupported("Android maximum window size"))
    }

    fn set_window_transient(
        &mut self,
        window: WindowId,
        _parent: WindowId,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        Err(DisplayError::Unsupported("Android transient windows"))
    }

    fn set_window_current_screen(
        &mut self,
        window: WindowId,
        screen: i64,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        if screen == 0 || screen == INVALID_SCREEN {
            Ok(())
        } else {
            Err(DisplayError::InvalidScreen(screen))
        }
    }

    fn move_window_to_foreground(&mut self, window: WindowId) -> Result<(), DisplayError> {
        self.window_mut(window).map(|_| ())
    }

    fn request_window_attention(&mut self, window: WindowId) -> Result<(), DisplayError> {
        self.window_mut(window).map(|_| ())
    }

    fn set_window_attached_instance(
        &mut self,
        window: WindowId,
        instance: u64,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?.info.attached_instance_id = instance;
        Ok(())
    }

    fn window_at(&self, position: Vector2i) -> Option<WindowId> {
        let record = self.window.as_ref()?;
        let rect = Rect2i::new(record.info.position, record.info.size);
        (position.x >= rect.position.x
            && position.y >= rect.position.y
            && position.x < rect.position.x + rect.size.x
            && position.y < rect.position.y + rect.size.y)
            .then_some(MAIN_WINDOW_ID)
    }

    fn native_handle(&self, window: WindowId, handle_type: i64) -> i64 {
        if window != MAIN_WINDOW_ID {
            return 0;
        }
        match handle_type {
            1 => self.activity_handle as i64,
            _ => 0,
        }
    }

    fn clipboard(&self) -> String {
        self.clipboard.clone()
    }

    fn clipboard_is_set(&self) -> bool {
        self.clipboard_set
    }

    fn set_clipboard(&mut self, text: &str) {
        self.clipboard = text.to_string();
        self.clipboard_set = true;
    }

    fn primary_clipboard(&self) -> String {
        String::new()
    }

    fn primary_clipboard_is_set(&self) -> bool {
        false
    }

    fn set_primary_clipboard(&mut self, _text: &str) {}

    fn mouse_position(&self) -> Vector2i {
        Vector2i::ZERO
    }

    fn mouse_mode(&self) -> MouseMode {
        self.mouse_mode
    }

    fn set_mouse_mode(&mut self, mode: MouseMode) -> Result<(), DisplayError> {
        self.mouse_mode = mode;
        Ok(())
    }

    fn warp_mouse(&mut self, _position: Vector2i) -> Result<(), DisplayError> {
        Err(DisplayError::Unsupported("Android mouse warping"))
    }

    fn cursor_shape(&self) -> CursorShape {
        self.cursor_shape
    }

    fn set_cursor_shape(&mut self, shape: CursorShape) -> Result<(), DisplayError> {
        self.cursor_shape = shape;
        Ok(())
    }

    fn process_events(&mut self) -> Vec<DisplayEvent> {
        self.events.drain(..).collect()
    }

    fn drain_mobile_input(&mut self) -> Vec<MobileInputEvent> {
        self.mobile_events.drain(..).collect()
    }

    fn lifecycle(&mut self, state: LifecycleState) {
        let effects = match self.lifecycle.sync(state) {
            Ok(effects) => effects,
            Err(_) => return,
        };
        if state == LifecycleState::SurfaceRestored
            && self.lifecycle.surface().is_none()
            && self.lifecycle.phase().can_own_surface()
        {
            let size = self.layout.window.size;
            if let Ok(effects) = self.lifecycle.apply(LifecycleEvent::SurfaceCreated {
                width: size.x,
                height: size.y,
                native_window: NativeWindowHandle::NONE,
            }) {
                self.handle_effects(effects);
            }
        }
        self.handle_effects(effects);
    }

    fn ime_state(&self) -> ImeState {
        self.ime.clone()
    }

    fn set_ime_state(&mut self, window: WindowId, state: ImeState) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        self.ime = state;
        Ok(())
    }

    fn show_virtual_keyboard(
        &mut self,
        window: WindowId,
        request: VirtualKeyboardRequest,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?;
        self.ime.active = true;
        self.ime.cursor = request.position.position;
        Ok(())
    }

    fn hide_virtual_keyboard(&mut self) -> Result<(), DisplayError> {
        self.ime.active = false;
        self.ime.exclusion_rect = Rect2i::default();
        self.insets.ime_visible = false;
        self.insets.ime = EdgeInsets::ZERO;
        self.rebuild_layout();
        Ok(())
    }

    fn virtual_keyboard_height(&self) -> i64 {
        self.layout
            .ime_rect
            .map(|rect| rect.size.y.max(0) as i64)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_servers::display::DisplayFeature;

    use crate::android::insets::DisplayCutout;

    fn backend() -> AndroidDisplayBackend {
        AndroidDisplayBackend::new(
            DisplayMetrics::new(1080, 2400, 420),
            WindowInsets::default(),
        )
    }

    #[test]
    fn capabilities_describe_the_android_feature_set_without_emulating_desktop() {
        let backend = backend();
        assert_eq!(backend.name(), "android");
        assert!(backend.has_feature(DisplayFeature::Touchscreen));
        assert!(backend.has_feature(DisplayFeature::Ime));
        assert!(backend.has_feature(DisplayFeature::VirtualKeyboard));
        assert!(!backend.has_feature(DisplayFeature::Subwindows));
        assert!(!backend.has_feature(DisplayFeature::ClipboardPrimary));
    }

    #[test]
    fn only_the_main_window_can_be_created_and_resized_by_the_platform() {
        let mut backend = backend();
        assert_eq!(backend.window_ids(), vec![MAIN_WINDOW_ID]);
        assert!(matches!(
            backend.set_window_size(MAIN_WINDOW_ID, Vector2i::new(1, 1)),
            Err(DisplayError::Unsupported(_))
        ));
        assert!(matches!(
            backend.create_window(WindowSpec::new("second", Vector2i::new(10, 10))),
            Err(DisplayError::InvalidValue(_))
        ));
    }

    #[test]
    fn window_mode_reduces_to_android_immersive_or_maximized() {
        let mut backend = backend();
        backend
            .set_window_mode(MAIN_WINDOW_ID, WindowMode::Windowed)
            .unwrap();
        assert_eq!(
            backend.window_info(MAIN_WINDOW_ID).unwrap().mode,
            WindowMode::Maximized
        );
        backend
            .set_window_mode(MAIN_WINDOW_ID, WindowMode::ExclusiveFullscreen)
            .unwrap();
        assert_eq!(
            backend.window_info(MAIN_WINDOW_ID).unwrap().mode,
            WindowMode::Fullscreen
        );
    }

    #[test]
    fn surface_size_and_drawability_follow_lifecycle() {
        let mut backend = backend();
        assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
        backend.lifecycle(LifecycleState::Resumed);
        backend
            .surface_created(1080, 2400, NativeWindowHandle::new(0x55))
            .unwrap();
        let info = backend.window_info(MAIN_WINDOW_ID).unwrap();
        assert!(info.drawable);
        assert!(info.focused);

        backend.surface_changed(720, 1600).unwrap();
        assert_eq!(
            backend.window_info(MAIN_WINDOW_ID).unwrap().size,
            Vector2i::new(720, 1600)
        );

        backend.lifecycle(LifecycleState::Paused);
        assert!(!backend.window_info(MAIN_WINDOW_ID).unwrap().drawable);
        assert!(backend.surface().is_some());
    }

    #[test]
    fn dismissing_the_keyboard_restores_the_safe_area_immediately() {
        let mut backend = AndroidDisplayBackend::new(
            DisplayMetrics::new(1080, 2400, 420),
            WindowInsets::new(EdgeInsets::vertical(80), DisplayCutout::none())
                .with_ime(EdgeInsets::new(0, 0, 0, 900)),
        );
        backend.lifecycle(LifecycleState::Resumed);
        assert_eq!(
            backend.screen_info(0).unwrap().usable_rect,
            Rect2i::from_xywh(0, 80, 1080, 1420)
        );
        assert_eq!(backend.virtual_keyboard_height(), 900);
        assert!(backend.ime_state().active);

        backend.hide_virtual_keyboard().unwrap();
        assert_eq!(backend.virtual_keyboard_height(), 0);
        assert_eq!(
            backend.screen_info(0).unwrap().usable_rect,
            Rect2i::from_xywh(0, 80, 1080, 2240)
        );
    }
}
