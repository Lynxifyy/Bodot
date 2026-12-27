//! Headless display backend.
//!
//! Upstream `servers/display/display_server_headless.cpp` returns dummy screen
//! values and has no window table. Bodot keeps a small virtual screen and a real
//! window table so scene layout, editor tests and Android-independent code can
//! exercise the same lifecycle they use on a desktop. The difference is
//! intentional and recorded in `PARITY_LOG.md`.

use std::collections::{BTreeMap, VecDeque};

use bodot_core::math::Vector2i;

use super::backend::{
    BackendCapabilities, CursorShape, DisplayBackend, DisplayError, DisplayEvent, MouseMode,
    ScreenInfo, ScreenOrientation, VSyncMode, WindowFlag, WindowId, WindowInfo, WindowMode,
    WindowSpec, INVALID_SCREEN, MAIN_WINDOW_ID,
};

const VIRTUAL_SCREEN_SIZE: Vector2i = Vector2i::new(1280, 720);

#[derive(Clone, Debug)]
struct HeadlessWindow {
    title: String,
    position: Vector2i,
    size: Vector2i,
    mode: WindowMode,
    vsync: VSyncMode,
    flags: u32,
    focused: bool,
    shown: bool,
    min_size: Vector2i,
    max_size: Vector2i,
    transient: Option<WindowId>,
    attached_instance: u64,
    current_screen: i64,
}

impl HeadlessWindow {
    fn from_spec(spec: WindowSpec, current_screen: i64) -> Self {
        Self {
            title: spec.title,
            position: spec.position,
            size: Vector2i::new(spec.size.x.max(1), spec.size.y.max(1)),
            mode: spec.mode,
            vsync: spec.vsync,
            flags: spec.flags,
            focused: false,
            shown: false,
            min_size: Vector2i::ZERO,
            max_size: Vector2i::ZERO,
            transient: spec.transient_parent,
            attached_instance: 0,
            current_screen,
        }
    }

    fn info(&self, id: WindowId) -> WindowInfo {
        WindowInfo {
            id,
            title: self.title.clone(),
            position: self.position,
            size: self.size,
            size_with_decorations: self.size,
            mode: self.mode,
            vsync: self.vsync,
            flags: self.flags,
            focused: self.focused,
            drawable: self.shown && self.mode != WindowMode::Minimized,
            current_screen: self.current_screen,
            min_size: self.min_size,
            max_size: self.max_size,
            transient_parent: self.transient,
            attached_instance_id: self.attached_instance,
        }
    }
}

pub struct HeadlessBackend {
    windows: BTreeMap<WindowId, HeadlessWindow>,
    next_window_id: WindowId,
    screen: ScreenInfo,
    orientation: ScreenOrientation,
    clipboard: Option<String>,
    primary_clipboard: Option<String>,
    mouse_position: Vector2i,
    mouse_mode: MouseMode,
    cursor_shape: CursorShape,
    events: VecDeque<DisplayEvent>,
}

impl HeadlessBackend {
    pub fn new(main_window: WindowSpec) -> Self {
        let mut screen = ScreenInfo::new(VIRTUAL_SCREEN_SIZE);
        screen.refresh_rate = -1.0;
        let mut backend = Self {
            windows: BTreeMap::new(),
            next_window_id: MAIN_WINDOW_ID + 1,
            screen,
            orientation: ScreenOrientation::Landscape,
            clipboard: None,
            primary_clipboard: None,
            mouse_position: Vector2i::ZERO,
            mouse_mode: MouseMode::Visible,
            cursor_shape: CursorShape::Arrow,
            events: VecDeque::new(),
        };
        let mut main = HeadlessWindow::from_spec(main_window, 0);
        main.focused = true;
        main.shown = true;
        backend.windows.insert(MAIN_WINDOW_ID, main);
        backend
    }

    pub fn with_title_and_size(title: impl Into<String>, size: Vector2i) -> Self {
        Self::new(WindowSpec::new(title, size))
    }

    /// Queues an event for the next `process_events` call in tests.
    #[cfg(test)]
    pub fn push_event(&mut self, event: DisplayEvent) {
        self.events.push_back(event);
    }

    fn window_mut(&mut self, id: WindowId) -> Result<&mut HeadlessWindow, DisplayError> {
        self.windows
            .get_mut(&id)
            .ok_or(DisplayError::UnknownWindow(id))
    }

    fn resolution(&self, screen: i64) -> Option<i64> {
        if self.screen_count() == 0 {
            return None;
        }
        if screen == INVALID_SCREEN {
            return Some(0);
        }
        (0..self.screen_count() as i64)
            .contains(&screen)
            .then_some(screen)
    }

    fn apply_orientation(&mut self) {
        self.screen.orientation = self.orientation;
    }
}

impl DisplayBackend for HeadlessBackend {
    fn name(&self) -> &'static str {
        "headless"
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            subwindows: true,
            mouse: true,
            mouse_warp: true,
            clipboard: true,
            primary_clipboard: true,
            orientation: true,
            ..BackendCapabilities::default()
        }
    }

    fn screen_count(&self) -> usize {
        1
    }

    fn primary_screen(&self) -> i64 {
        0
    }

    fn screen_info(&self, screen: i64) -> Option<ScreenInfo> {
        self.resolution(screen).map(|_| self.screen.clone())
    }

    fn screen_orientation(&self) -> ScreenOrientation {
        self.orientation
    }

    fn set_screen_orientation(
        &mut self,
        screen: i64,
        orientation: ScreenOrientation,
    ) -> Result<(), DisplayError> {
        self.resolution(screen)
            .ok_or(DisplayError::InvalidScreen(screen))?;
        self.orientation = orientation;
        self.apply_orientation();
        Ok(())
    }

    fn window_ids(&self) -> Vec<WindowId> {
        self.windows.keys().copied().collect()
    }

    fn window_info(&self, window: WindowId) -> Option<WindowInfo> {
        self.windows.get(&window).map(|data| data.info(window))
    }

    fn create_window(&mut self, spec: WindowSpec) -> Result<WindowId, DisplayError> {
        let id = self.next_window_id;
        self.next_window_id += 1;
        let mut data = HeadlessWindow::from_spec(spec, 0);
        data.shown = true;
        self.windows.insert(id, data);
        Ok(id)
    }

    fn destroy_window(&mut self, window: WindowId) -> Result<(), DisplayError> {
        if window == MAIN_WINDOW_ID {
            return Err(DisplayError::Unsupported("destroying the main window"));
        }
        self.windows
            .remove(&window)
            .map(|_| ())
            .ok_or(DisplayError::UnknownWindow(window))
    }

    fn show_window(&mut self, window: WindowId) -> Result<(), DisplayError> {
        self.window_mut(window)?.shown = true;
        Ok(())
    }

    fn set_window_title(&mut self, window: WindowId, title: &str) -> Result<(), DisplayError> {
        self.window_mut(window)?.title = title.to_string();
        Ok(())
    }

    fn set_window_size(&mut self, window: WindowId, size: Vector2i) -> Result<(), DisplayError> {
        let size = Vector2i::new(size.x.max(1), size.y.max(1));
        let data = self.window_mut(window)?;
        if data.max_size != Vector2i::ZERO && (size.x > data.max_size.x || size.y > data.max_size.y)
        {
            return Err(DisplayError::InvalidValue(
                "window size exceeds the maximum".to_string(),
            ));
        }
        data.size = size;
        Ok(())
    }

    fn set_window_position(
        &mut self,
        window: WindowId,
        position: Vector2i,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?.position = position;
        Ok(())
    }

    fn set_window_mode(&mut self, window: WindowId, mode: WindowMode) -> Result<(), DisplayError> {
        let data = self.window_mut(window)?;
        data.mode = mode;
        if mode == WindowMode::Minimized {
            data.shown = false;
        }
        Ok(())
    }

    fn set_window_vsync(&mut self, window: WindowId, vsync: VSyncMode) -> Result<(), DisplayError> {
        self.window_mut(window)?.vsync = vsync;
        Ok(())
    }

    fn set_window_flag(
        &mut self,
        window: WindowId,
        flag: WindowFlag,
        enabled: bool,
    ) -> Result<(), DisplayError> {
        let data = self.window_mut(window)?;
        if enabled {
            data.flags |= flag.bit();
        } else {
            data.flags &= !flag.bit();
        }
        Ok(())
    }

    fn set_window_min_size(
        &mut self,
        window: WindowId,
        size: Vector2i,
    ) -> Result<(), DisplayError> {
        let data = self.window_mut(window)?;
        if size != Vector2i::ZERO
            && data.max_size != Vector2i::ZERO
            && (size.x > data.max_size.x || size.y > data.max_size.y)
        {
            return Err(DisplayError::InvalidValue(
                "minimum size exceeds the maximum".to_string(),
            ));
        }
        data.min_size = size;
        Ok(())
    }

    fn set_window_max_size(
        &mut self,
        window: WindowId,
        size: Vector2i,
    ) -> Result<(), DisplayError> {
        let data = self.window_mut(window)?;
        if size != Vector2i::ZERO && (size.x < data.min_size.x || size.y < data.min_size.y) {
            return Err(DisplayError::InvalidValue(
                "maximum size is smaller than the minimum".to_string(),
            ));
        }
        data.max_size = size;
        Ok(())
    }

    fn set_window_transient(
        &mut self,
        window: WindowId,
        parent: WindowId,
    ) -> Result<(), DisplayError> {
        if !self.windows.contains_key(&parent) {
            return Err(DisplayError::UnknownWindow(parent));
        }
        self.window_mut(window)?.transient = Some(parent);
        Ok(())
    }

    fn set_window_current_screen(
        &mut self,
        window: WindowId,
        screen: i64,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?.current_screen = self
            .resolution(screen)
            .ok_or(DisplayError::InvalidScreen(screen))?;
        Ok(())
    }

    fn move_window_to_foreground(&mut self, window: WindowId) -> Result<(), DisplayError> {
        if !self.windows.contains_key(&window) {
            return Err(DisplayError::UnknownWindow(window));
        }
        for (id, data) in &mut self.windows {
            data.focused = *id == window;
        }
        Ok(())
    }

    fn request_window_attention(&mut self, window: WindowId) -> Result<(), DisplayError> {
        if self.windows.contains_key(&window) {
            Ok(())
        } else {
            Err(DisplayError::UnknownWindow(window))
        }
    }

    fn set_window_attached_instance(
        &mut self,
        window: WindowId,
        instance: u64,
    ) -> Result<(), DisplayError> {
        self.window_mut(window)?.attached_instance = instance;
        Ok(())
    }

    fn window_at(&self, position: Vector2i) -> Option<WindowId> {
        self.windows.iter().rev().find_map(|(id, data)| {
            (data.shown
                && data.mode != WindowMode::Minimized
                && position.x >= data.position.x
                && position.y >= data.position.y
                && position.x < data.position.x + data.size.x
                && position.y < data.position.y + data.size.y)
                .then_some(*id)
        })
    }

    fn native_handle(&self, _window: WindowId, _handle_type: i64) -> i64 {
        0
    }

    fn clipboard(&self) -> String {
        self.clipboard.clone().unwrap_or_default()
    }

    fn clipboard_is_set(&self) -> bool {
        self.clipboard.is_some()
    }

    fn set_clipboard(&mut self, text: &str) {
        self.clipboard = Some(text.to_string());
    }

    fn primary_clipboard(&self) -> String {
        self.primary_clipboard.clone().unwrap_or_default()
    }

    fn primary_clipboard_is_set(&self) -> bool {
        self.primary_clipboard.is_some()
    }

    fn set_primary_clipboard(&mut self, text: &str) {
        self.primary_clipboard = Some(text.to_string());
    }

    fn mouse_position(&self) -> Vector2i {
        self.mouse_position
    }

    fn mouse_mode(&self) -> MouseMode {
        self.mouse_mode
    }

    fn set_mouse_mode(&mut self, mode: MouseMode) -> Result<(), DisplayError> {
        self.mouse_mode = mode;
        Ok(())
    }

    fn warp_mouse(&mut self, position: Vector2i) -> Result<(), DisplayError> {
        self.mouse_position = position;
        Ok(())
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
}
