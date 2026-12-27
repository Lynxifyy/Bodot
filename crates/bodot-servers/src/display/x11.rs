//! X11 display backend.
//!
//! Mirrors `platform/linuxbsd/x11/display_server_x11.cpp` for window
//! creation/lifetime, geometry, title, focus, EWMH mode/flag requests, screen
//! metrics, pointer queries and the process-local clipboard. The connection is
//! a pure-Rust `x11rb::RustConnection`, so no Xlib headers are required at
//! build time. A real `DISPLAY` is still required at runtime.

use std::collections::BTreeMap;

use bodot_core::math::{Rect2i, Vector2i};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux,
    ConnectionExt, CreateWindowAux, Cursor, EventMask, InputFocus, PropMode, SelectionNotifyEvent,
    SelectionRequestEvent, Window as XWindow, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as WrapperExt;
use x11rb::{COPY_DEPTH_FROM_PARENT, CURRENT_TIME};

use super::backend::{
    BackendCapabilities, CursorShape, DisplayBackend, DisplayError, DisplayEvent, MouseMode,
    ScreenInfo, ScreenOrientation, VSyncMode, WindowFlag, WindowId, WindowInfo, WindowMode,
    WindowSpec, INVALID_SCREEN, MAIN_WINDOW_ID,
};

fn window_event_mask() -> EventMask {
    EventMask::from(
        u32::from(EventMask::EXPOSURE)
            | u32::from(EventMask::STRUCTURE_NOTIFY)
            | u32::from(EventMask::FOCUS_CHANGE)
            | u32::from(EventMask::PROPERTY_CHANGE)
            | u32::from(EventMask::POINTER_MOTION)
            | u32::from(EventMask::BUTTON_PRESS)
            | u32::from(EventMask::BUTTON_RELEASE)
            | u32::from(EventMask::KEY_PRESS)
            | u32::from(EventMask::KEY_RELEASE),
    )
}

#[derive(Clone, Copy)]
struct Atoms {
    wm_protocols: Atom,
    wm_delete: Atom,
    net_wm_name: Atom,
    utf8_string: Atom,
    string: Atom,
    clipboard: Atom,
    primary: Atom,
    targets: Atom,
    net_wm_state: Atom,
    state_fullscreen: Atom,
    state_maximized_vert: Atom,
    state_maximized_horz: Atom,
    state_above: Atom,
    state_demands_attention: Atom,
    net_active_window: Atom,
    net_workarea: Atom,
    motif_wm_hints: Atom,
    wm_normal_hints: Atom,
    wm_transient_for: Atom,
}

impl Atoms {
    fn new(connection: &RustConnection) -> Result<Self, DisplayError> {
        Ok(Self {
            wm_protocols: intern(connection, "WM_PROTOCOLS")?,
            wm_delete: intern(connection, "WM_DELETE_WINDOW")?,
            net_wm_name: intern(connection, "_NET_WM_NAME")?,
            utf8_string: intern(connection, "UTF8_STRING")?,
            string: intern(connection, "STRING")?,
            clipboard: intern(connection, "CLIPBOARD")?,
            primary: intern(connection, "PRIMARY")?,
            targets: intern(connection, "TARGETS")?,
            net_wm_state: intern(connection, "_NET_WM_STATE")?,
            state_fullscreen: intern(connection, "_NET_WM_STATE_FULLSCREEN")?,
            state_maximized_vert: intern(connection, "_NET_WM_STATE_MAXIMIZED_VERT")?,
            state_maximized_horz: intern(connection, "_NET_WM_STATE_MAXIMIZED_HORZ")?,
            state_above: intern(connection, "_NET_WM_STATE_ABOVE")?,
            state_demands_attention: intern(connection, "_NET_WM_STATE_DEMANDS_ATTENTION")?,
            net_active_window: intern(connection, "_NET_ACTIVE_WINDOW")?,
            net_workarea: intern(connection, "_NET_WORKAREA")?,
            motif_wm_hints: intern(connection, "_MOTIF_WM_HINTS")?,
            wm_normal_hints: intern(connection, "WM_NORMAL_HINTS")?,
            wm_transient_for: intern(connection, "WM_TRANSIENT_FOR")?,
        })
    }
}

fn intern(connection: &RustConnection, name: &str) -> Result<Atom, DisplayError> {
    connection
        .intern_atom(false, name.as_bytes())
        .map_err(|error| DisplayError::Unavailable(error.to_string()))?
        .reply()
        .map(|reply| reply.atom)
        .map_err(|error| DisplayError::Unavailable(error.to_string()))
}

struct X11Window {
    xid: XWindow,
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

impl X11Window {
    fn from_spec(spec: WindowSpec, xid: XWindow, current_screen: i64) -> Self {
        Self {
            xid,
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

pub struct X11Backend {
    connection: RustConnection,
    screen_number: usize,
    root: XWindow,
    atoms: Atoms,
    windows: BTreeMap<WindowId, X11Window>,
    next_window_id: WindowId,
    orientation: ScreenOrientation,
    clipboard: Option<String>,
    primary_clipboard: Option<String>,
    mouse_mode: MouseMode,
    cursor_shape: CursorShape,
    cursor_font: u32,
    cursors: [Cursor; CursorShape::COUNT],
}

impl X11Backend {
    pub fn connect(main_window: WindowSpec) -> Result<Self, DisplayError> {
        let (connection, screen_number) = RustConnection::connect(None)
            .map_err(|error| DisplayError::Unavailable(error.to_string()))?;
        let root = connection
            .setup()
            .roots
            .get(screen_number)
            .ok_or_else(|| {
                DisplayError::Unavailable(format!("X11 screen {screen_number} is missing"))
            })?
            .root;
        let atoms = Atoms::new(&connection)?;
        let cursor_font = connection.generate_id().map_err(unavailable)?;
        connection
            .open_font(cursor_font, b"cursor")
            .map_err(unavailable)?;
        let mut backend = Self {
            connection,
            screen_number,
            root,
            atoms,
            windows: BTreeMap::new(),
            next_window_id: MAIN_WINDOW_ID + 1,
            orientation: ScreenOrientation::Landscape,
            clipboard: None,
            primary_clipboard: None,
            mouse_mode: MouseMode::Visible,
            cursor_shape: CursorShape::Arrow,
            cursor_font,
            cursors: [0; CursorShape::COUNT],
        };
        let main = backend.create_window_with_id(MAIN_WINDOW_ID, main_window, true)?;
        backend.windows.insert(MAIN_WINDOW_ID, main);
        backend.connection.flush().map_err(unavailable)?;
        Ok(backend)
    }

    fn create_window_with_id(
        &mut self,
        id: WindowId,
        spec: WindowSpec,
        shown: bool,
    ) -> Result<X11Window, DisplayError> {
        let screen = &self.connection.setup().roots[self.screen_number];
        let xid = self.connection.generate_id().map_err(unavailable)?;
        let size = Vector2i::new(spec.size.x.max(1), spec.size.y.max(1));
        let aux = CreateWindowAux::new()
            .background_pixel(screen.white_pixel)
            .event_mask(window_event_mask());
        self.connection
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                xid,
                self.root,
                i16::try_from(spec.position.x).unwrap_or(0),
                i16::try_from(spec.position.y).unwrap_or(0),
                u16::try_from(size.x).unwrap_or(1),
                u16::try_from(size.y).unwrap_or(1),
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &aux,
            )
            .map_err(unavailable)?;
        self.connection
            .change_property32(
                PropMode::REPLACE,
                xid,
                self.atoms.wm_protocols,
                AtomEnum::ATOM,
                &[self.atoms.wm_delete],
            )
            .map_err(unavailable)?;
        self.set_title_on(xid, &spec.title)?;
        if let Some(parent) = spec.transient_parent {
            if let Some(window) = self.windows.get(&parent) {
                self.connection
                    .change_property32(
                        PropMode::REPLACE,
                        xid,
                        self.atoms.wm_transient_for,
                        AtomEnum::WINDOW,
                        &[window.xid],
                    )
                    .map_err(unavailable)?;
            }
        }
        let mode = spec.mode;
        let mut window = X11Window::from_spec(spec, xid, 0);
        window.shown = shown;
        window.mode = mode;
        if shown {
            self.connection.map_window(xid).map_err(unavailable)?;
        }
        self.apply_flags(&mut window)?;
        self.update_size_hints(&window)?;
        self.apply_mode(&window, mode)?;
        let _ = id;
        Ok(window)
    }

    fn window(&self, id: WindowId) -> Result<&X11Window, DisplayError> {
        self.windows.get(&id).ok_or(DisplayError::UnknownWindow(id))
    }

    fn window_mut(&mut self, id: WindowId) -> Result<&mut X11Window, DisplayError> {
        self.windows
            .get_mut(&id)
            .ok_or(DisplayError::UnknownWindow(id))
    }

    fn id_for_xid(&self, xid: XWindow) -> Option<WindowId> {
        self.windows
            .iter()
            .find_map(|(id, window)| (window.xid == xid).then_some(*id))
    }

    fn set_title_on(&self, xid: XWindow, title: &str) -> Result<(), DisplayError> {
        self.connection
            .change_property8(
                PropMode::REPLACE,
                xid,
                AtomEnum::WM_NAME,
                AtomEnum::STRING,
                title.as_bytes(),
            )
            .map_err(unavailable)?;
        self.connection
            .change_property8(
                PropMode::REPLACE,
                xid,
                self.atoms.net_wm_name,
                self.atoms.utf8_string,
                title.as_bytes(),
            )
            .map_err(unavailable)?;
        Ok(())
    }

    fn send_wm_state(&self, window: &X11Window, action: u32, first: Atom, second: Atom) {
        let event = ClientMessageEvent::new(
            32,
            window.xid,
            self.atoms.net_wm_state,
            [action, first, second, 1, 0],
        );
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = self.connection.send_event(false, self.root, mask, event);
    }

    fn send_client_message(&self, window: &X11Window, atom: Atom, data: [u32; 5]) {
        let event = ClientMessageEvent::new(32, window.xid, atom, data);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = self.connection.send_event(false, self.root, mask, event);
    }

    fn apply_mode(&self, window: &X11Window, mode: WindowMode) -> Result<(), DisplayError> {
        match mode {
            WindowMode::Windowed => {
                self.send_wm_state(
                    window,
                    0,
                    self.atoms.state_fullscreen,
                    self.atoms.state_fullscreen,
                );
                self.send_wm_state(
                    window,
                    0,
                    self.atoms.state_maximized_vert,
                    self.atoms.state_maximized_horz,
                );
                self.connection
                    .map_window(window.xid)
                    .map_err(unavailable)?;
            }
            WindowMode::Minimized => {
                self.connection
                    .unmap_window(window.xid)
                    .map_err(unavailable)?;
            }
            WindowMode::Maximized => {
                self.send_wm_state(
                    window,
                    1,
                    self.atoms.state_maximized_vert,
                    self.atoms.state_maximized_horz,
                );
            }
            WindowMode::Fullscreen | WindowMode::ExclusiveFullscreen => {
                self.send_wm_state(
                    window,
                    1,
                    self.atoms.state_fullscreen,
                    self.atoms.state_fullscreen,
                );
            }
        }
        Ok(())
    }

    fn apply_flags(&self, window: &mut X11Window) -> Result<(), DisplayError> {
        for index in 0..WindowFlag::MAX {
            let flag =
                WindowFlag::from_i64(index).expect("WindowFlag::MAX covers every window flag");
            if window.flags & flag.bit() != 0 {
                self.apply_flag(window, flag, true)?;
            }
        }
        Ok(())
    }

    fn apply_flag(
        &self,
        window: &X11Window,
        flag: WindowFlag,
        enabled: bool,
    ) -> Result<(), DisplayError> {
        match flag {
            WindowFlag::Borderless => {
                let decorations = u32::from(!enabled);
                self.connection
                    .change_property32(
                        PropMode::REPLACE,
                        window.xid,
                        self.atoms.motif_wm_hints,
                        self.atoms.motif_wm_hints,
                        &[2, 0, decorations, 0, 0],
                    )
                    .map_err(unavailable)?;
            }
            WindowFlag::AlwaysOnTop => {
                self.send_wm_state(
                    window,
                    u32::from(enabled),
                    self.atoms.state_above,
                    self.atoms.state_above,
                );
            }
            WindowFlag::ResizeDisabled
            | WindowFlag::MinimizeDisabled
            | WindowFlag::MaximizeDisabled => {
                self.update_motif_decorations(window)?;
                self.update_size_hints(window)?;
            }
            WindowFlag::Transparent
            | WindowFlag::NoFocus
            | WindowFlag::Popup
            | WindowFlag::ExtendToTitle
            | WindowFlag::MousePassthrough
            | WindowFlag::SharpCorners
            | WindowFlag::ExcludeFromCapture
            | WindowFlag::PopupWmHint => {
                return Err(DisplayError::Unsupported(
                    "this X11 window flag without the corresponding extension",
                ));
            }
        }
        Ok(())
    }

    fn update_motif_decorations(&self, window: &X11Window) -> Result<(), DisplayError> {
        let borderless = window.flags & WindowFlag::Borderless.bit() != 0;
        let no_min = window.flags & WindowFlag::MinimizeDisabled.bit() != 0;
        let no_max = window.flags & WindowFlag::MaximizeDisabled.bit() != 0;
        let mut functions = 0x01 | 0x02 | 0x04 | 0x08 | 0x10 | 0x20;
        if no_min {
            functions &= !0x08;
        }
        if no_max {
            functions &= !0x10;
        }
        let decorations = u32::from(!borderless);
        self.connection
            .change_property32(
                PropMode::REPLACE,
                window.xid,
                self.atoms.motif_wm_hints,
                self.atoms.motif_wm_hints,
                &[3, functions, decorations, 0, 0],
            )
            .map_err(unavailable)?;
        Ok(())
    }

    fn update_size_hints(&self, window: &X11Window) -> Result<(), DisplayError> {
        let resize_disabled = window.flags & WindowFlag::ResizeDisabled.bit() != 0;
        let min = if resize_disabled {
            window.size
        } else {
            window.min_size
        };
        let max = if resize_disabled {
            window.size
        } else {
            window.max_size
        };
        let mut flags = 0_u32;
        if min != Vector2i::ZERO {
            flags |= 0x10;
        }
        if max != Vector2i::ZERO {
            flags |= 0x20;
        }
        if flags == 0 {
            return Ok(());
        }
        let values = [
            flags,
            0,
            0,
            min.x.max(0) as u32,
            min.y.max(0) as u32,
            max.x.max(0) as u32,
            max.y.max(0) as u32,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        self.connection
            .change_property32(
                PropMode::REPLACE,
                window.xid,
                self.atoms.wm_normal_hints,
                self.atoms.wm_normal_hints,
                &values,
            )
            .map_err(unavailable)?;
        Ok(())
    }

    fn apply_cursor(&self) -> Result<(), DisplayError> {
        let cursor = if matches!(
            self.mouse_mode,
            MouseMode::Hidden | MouseMode::ConfinedHidden
        ) {
            0
        } else {
            self.cursors[self.cursor_shape.as_i64() as usize]
        };
        for window in self.windows.values() {
            let aux = ChangeWindowAttributesAux::new().cursor(cursor);
            self.connection
                .change_window_attributes(window.xid, &aux)
                .map_err(unavailable)?;
        }
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn ensure_cursor(&mut self, shape: CursorShape) -> Result<Cursor, DisplayError> {
        let index = shape.as_i64() as usize;
        if self.cursors[index] != 0 {
            return Ok(self.cursors[index]);
        }
        let glyph = cursor_glyph(shape);
        let cursor = self.connection.generate_id().map_err(unavailable)?;
        self.connection
            .create_glyph_cursor(
                cursor,
                self.cursor_font,
                self.cursor_font,
                glyph,
                glyph + 1,
                0,
                0,
                0,
                0xffff,
                0xffff,
                0xffff,
            )
            .map_err(unavailable)?;
        self.cursors[index] = cursor;
        Ok(cursor)
    }

    fn answer_selection(&self, event: SelectionRequestEvent) {
        let text = if event.selection == self.atoms.clipboard {
            self.clipboard.as_deref()
        } else if event.selection == self.atoms.primary {
            self.primary_clipboard.as_deref()
        } else {
            None
        };
        let property = if event.property == 0 {
            event.target
        } else {
            event.property
        };
        let mut answer = property;
        if let Some(text) = text {
            let changed = if event.target == self.atoms.targets {
                self.connection
                    .change_property32(
                        PropMode::REPLACE,
                        event.requestor,
                        property,
                        AtomEnum::ATOM,
                        &[self.atoms.utf8_string],
                    )
                    .is_ok()
            } else if event.target == self.atoms.utf8_string || event.target == self.atoms.string {
                self.connection
                    .change_property8(
                        PropMode::REPLACE,
                        event.requestor,
                        property,
                        event.target,
                        text.as_bytes(),
                    )
                    .is_ok()
            } else {
                false
            };
            if !changed {
                answer = 0;
            }
        } else {
            answer = 0;
        }
        let notify = SelectionNotifyEvent {
            response_type: x11rb::protocol::xproto::SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: event.time,
            requestor: event.requestor,
            selection: event.selection,
            target: event.target,
            property: answer,
        };
        let _ = self
            .connection
            .send_event(false, event.requestor, EventMask::NO_EVENT, notify);
    }

    fn screen(&self) -> ScreenInfo {
        let root = &self.connection.setup().roots[self.screen_number];
        let size = Vector2i::new(
            i32::from(root.width_in_pixels),
            i32::from(root.height_in_pixels),
        );
        let mut info = ScreenInfo::new(size);
        if root.width_in_millimeters > 0 {
            info.dpi = (f64::from(root.width_in_pixels) * 25.4
                / f64::from(root.width_in_millimeters))
            .round() as i64;
        }
        info.orientation = self.orientation;
        if let Ok(cookie) = self.connection.get_property(
            false,
            self.root,
            self.atoms.net_workarea,
            AtomEnum::CARDINAL,
            0,
            4,
        ) {
            if let Ok(reply) = cookie.reply() {
                if reply.format == 32 {
                    if let Some(values) = reply.value32() {
                        let values: Vec<u32> = values.take(4).collect();
                        if values.len() == 4 {
                            info.usable_rect = Rect2i::from_xywh(
                                values[0] as i32,
                                values[1] as i32,
                                values[2] as i32,
                                values[3] as i32,
                            );
                        }
                    }
                }
            }
        }
        info
    }
}

fn cursor_glyph(shape: CursorShape) -> u16 {
    match shape {
        CursorShape::Arrow => 68,
        CursorShape::Ibeam => 152,
        CursorShape::PointingHand => 58,
        CursorShape::Cross => 34,
        CursorShape::Wait => 150,
        CursorShape::Busy => 150,
        CursorShape::Drag => 52,
        CursorShape::CanDrop => 58,
        CursorShape::Forbidden => 86,
        CursorShape::Vsize => 116,
        CursorShape::Hsize => 108,
        CursorShape::Bdiagsize => 134,
        CursorShape::Fdiagsize => 136,
        CursorShape::Move => 52,
        CursorShape::Vsplit => 116,
        CursorShape::Hsplit => 108,
        CursorShape::Help => 92,
    }
}

fn unavailable(error: impl std::fmt::Display) -> DisplayError {
    DisplayError::Unavailable(error.to_string())
}

impl DisplayBackend for X11Backend {
    fn name(&self) -> &'static str {
        "X11"
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            subwindows: true,
            mouse: true,
            mouse_warp: true,
            clipboard: true,
            primary_clipboard: true,
            cursor_shape: true,
            hardware_keyboard: true,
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
        (screen == 0 || screen == INVALID_SCREEN).then(|| self.screen())
    }

    fn screen_orientation(&self) -> ScreenOrientation {
        self.orientation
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
        let window = self.create_window_with_id(id, spec, true)?;
        self.windows.insert(id, window);
        self.connection.flush().map_err(unavailable)?;
        Ok(id)
    }

    fn destroy_window(&mut self, window: WindowId) -> Result<(), DisplayError> {
        if window == MAIN_WINDOW_ID {
            return Err(DisplayError::Unsupported("destroying the main window"));
        }
        let data = self
            .windows
            .remove(&window)
            .ok_or(DisplayError::UnknownWindow(window))?;
        self.connection
            .destroy_window(data.xid)
            .map_err(unavailable)?;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn show_window(&mut self, window: WindowId) -> Result<(), DisplayError> {
        let xid = self.window(window)?.xid;
        self.connection.map_window(xid).map_err(unavailable)?;
        self.window_mut(window)?.shown = true;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_title(&mut self, window: WindowId, title: &str) -> Result<(), DisplayError> {
        let xid = self.window(window)?.xid;
        self.set_title_on(xid, title)?;
        self.window_mut(window)?.title = title.to_string();
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_size(&mut self, window: WindowId, size: Vector2i) -> Result<(), DisplayError> {
        let size = Vector2i::new(size.x.max(1), size.y.max(1));
        let data = self.window(window)?;
        if data.max_size != Vector2i::ZERO && (size.x > data.max_size.x || size.y > data.max_size.y)
        {
            return Err(DisplayError::InvalidValue(
                "window size exceeds the maximum".to_string(),
            ));
        }
        let xid = data.xid;
        self.connection
            .configure_window(
                xid,
                &ConfigureWindowAux::new()
                    .width(u32::try_from(size.x).unwrap_or(1))
                    .height(u32::try_from(size.y).unwrap_or(1)),
            )
            .map_err(unavailable)?;
        self.window_mut(window)?.size = size;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_position(
        &mut self,
        window: WindowId,
        position: Vector2i,
    ) -> Result<(), DisplayError> {
        let xid = self.window(window)?.xid;
        self.connection
            .configure_window(xid, &ConfigureWindowAux::new().x(position.x).y(position.y))
            .map_err(unavailable)?;
        self.window_mut(window)?.position = position;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_mode(&mut self, window: WindowId, mode: WindowMode) -> Result<(), DisplayError> {
        self.apply_mode(self.window(window)?, mode)?;
        {
            let data = self.window_mut(window)?;
            data.mode = mode;
            if mode != WindowMode::Minimized {
                data.shown = true;
            }
        }
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_vsync(
        &mut self,
        _window: WindowId,
        _vsync: VSyncMode,
    ) -> Result<(), DisplayError> {
        Err(DisplayError::Unsupported(
            "X11 VSync until the rendering context owns swap intervals",
        ))
    }

    fn set_window_flag(
        &mut self,
        window: WindowId,
        flag: WindowFlag,
        enabled: bool,
    ) -> Result<(), DisplayError> {
        self.apply_flag(self.window(window)?, flag, enabled)?;
        {
            let data = self.window_mut(window)?;
            if enabled {
                data.flags |= flag.bit();
            } else {
                data.flags &= !flag.bit();
            }
        }
        self.update_size_hints(self.window(window)?)?;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_min_size(
        &mut self,
        window: WindowId,
        size: Vector2i,
    ) -> Result<(), DisplayError> {
        let data = self.window(window)?;
        if size != Vector2i::ZERO
            && data.max_size != Vector2i::ZERO
            && (size.x > data.max_size.x || size.y > data.max_size.y)
        {
            return Err(DisplayError::InvalidValue(
                "minimum size exceeds the maximum".to_string(),
            ));
        }
        self.window_mut(window)?.min_size = size;
        self.update_size_hints(self.window(window)?)?;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_max_size(
        &mut self,
        window: WindowId,
        size: Vector2i,
    ) -> Result<(), DisplayError> {
        let data = self.window(window)?;
        if size != Vector2i::ZERO && (size.x < data.min_size.x || size.y < data.min_size.y) {
            return Err(DisplayError::InvalidValue(
                "maximum size is smaller than the minimum".to_string(),
            ));
        }
        self.window_mut(window)?.max_size = size;
        self.update_size_hints(self.window(window)?)?;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_transient(
        &mut self,
        window: WindowId,
        parent: WindowId,
    ) -> Result<(), DisplayError> {
        let parent_xid = self.window(parent)?.xid;
        let xid = self.window(window)?.xid;
        self.connection
            .change_property32(
                PropMode::REPLACE,
                xid,
                self.atoms.wm_transient_for,
                AtomEnum::WINDOW,
                &[parent_xid],
            )
            .map_err(unavailable)?;
        self.window_mut(window)?.transient = Some(parent);
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn set_window_current_screen(
        &mut self,
        window: WindowId,
        screen: i64,
    ) -> Result<(), DisplayError> {
        if screen != 0 && screen != INVALID_SCREEN {
            return Err(DisplayError::InvalidScreen(screen));
        }
        self.window_mut(window)?.current_screen = 0;
        Ok(())
    }

    fn move_window_to_foreground(&mut self, window: WindowId) -> Result<(), DisplayError> {
        let xid = self.window(window)?.xid;
        self.connection.map_window(xid).map_err(unavailable)?;
        self.connection
            .configure_window(
                xid,
                &ConfigureWindowAux::new().stack_mode(x11rb::protocol::xproto::StackMode::ABOVE),
            )
            .map_err(unavailable)?;
        self.send_client_message(
            self.window(window)?,
            self.atoms.net_active_window,
            [1, CURRENT_TIME, 0, 0, 0],
        );
        self.connection
            .set_input_focus(InputFocus::PARENT, xid, CURRENT_TIME)
            .map_err(unavailable)?;
        {
            let data = self.window_mut(window)?;
            data.focused = true;
            data.shown = true;
        }
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn request_window_attention(&mut self, window: WindowId) -> Result<(), DisplayError> {
        let data = self.window(window)?;
        self.send_client_message(
            data,
            self.atoms.net_wm_state,
            [1, self.atoms.state_demands_attention, 0, 1, 0],
        );
        self.connection.flush().map_err(unavailable)?;
        Ok(())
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

    fn native_handle(&self, window: WindowId, handle_type: i64) -> i64 {
        match (handle_type, self.windows.get(&window)) {
            (1, Some(data)) => i64::from(data.xid),
            _ => 0,
        }
    }

    fn clipboard(&self) -> String {
        self.clipboard.clone().unwrap_or_default()
    }

    fn clipboard_is_set(&self) -> bool {
        self.clipboard.is_some()
    }

    fn set_clipboard(&mut self, text: &str) {
        self.clipboard = Some(text.to_string());
        if let Some(main) = self.windows.get(&MAIN_WINDOW_ID) {
            let _ =
                self.connection
                    .set_selection_owner(main.xid, self.atoms.clipboard, CURRENT_TIME);
            let _ = self.connection.flush();
        }
    }

    fn primary_clipboard(&self) -> String {
        self.primary_clipboard.clone().unwrap_or_default()
    }

    fn primary_clipboard_is_set(&self) -> bool {
        self.primary_clipboard.is_some()
    }

    fn set_primary_clipboard(&mut self, text: &str) {
        self.primary_clipboard = Some(text.to_string());
        if let Some(main) = self.windows.get(&MAIN_WINDOW_ID) {
            let _ = self
                .connection
                .set_selection_owner(main.xid, self.atoms.primary, CURRENT_TIME);
            let _ = self.connection.flush();
        }
    }

    fn mouse_position(&self) -> Vector2i {
        self.connection
            .query_pointer(self.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| Vector2i::new(i32::from(reply.root_x), i32::from(reply.root_y)))
            .unwrap_or(Vector2i::ZERO)
    }

    fn mouse_mode(&self) -> MouseMode {
        self.mouse_mode
    }

    fn set_mouse_mode(&mut self, mode: MouseMode) -> Result<(), DisplayError> {
        match mode {
            MouseMode::Visible | MouseMode::Hidden => {
                self.mouse_mode = mode;
                self.apply_cursor()?;
                Ok(())
            }
            MouseMode::Captured | MouseMode::Confined | MouseMode::ConfinedHidden => Err(
                DisplayError::Unsupported("X11 pointer grab until input focus is wired"),
            ),
        }
    }

    fn warp_mouse(&mut self, position: Vector2i) -> Result<(), DisplayError> {
        self.connection
            .warp_pointer(
                0u32,
                self.root,
                0i16,
                0i16,
                0u16,
                0u16,
                i16::try_from(position.x).unwrap_or(0),
                i16::try_from(position.y).unwrap_or(0),
            )
            .map_err(unavailable)?;
        self.connection.flush().map_err(unavailable)?;
        Ok(())
    }

    fn cursor_shape(&self) -> CursorShape {
        self.cursor_shape
    }

    fn set_cursor_shape(&mut self, shape: CursorShape) -> Result<(), DisplayError> {
        self.ensure_cursor(shape)?;
        self.cursor_shape = shape;
        self.apply_cursor()?;
        Ok(())
    }

    fn process_events(&mut self) -> Vec<DisplayEvent> {
        let mut events = Vec::new();
        loop {
            let event = match self.connection.poll_for_event() {
                Ok(Some(event)) => event,
                Ok(None) => break,
                Err(_) => break,
            };
            match event {
                Event::ConfigureNotify(event) => {
                    if let Some(id) = self.id_for_xid(event.window) {
                        if let Some(window) = self.windows.get_mut(&id) {
                            let position = Vector2i::new(i32::from(event.x), i32::from(event.y));
                            let size =
                                Vector2i::new(i32::from(event.width), i32::from(event.height));
                            if window.position != position {
                                window.position = position;
                                events.push(DisplayEvent::WindowMoved {
                                    window: id,
                                    position,
                                });
                            }
                            if window.size != size {
                                window.size = size;
                                events.push(DisplayEvent::WindowResized { window: id, size });
                            }
                        }
                    }
                }
                Event::FocusIn(event) => {
                    if let Some(id) = self.id_for_xid(event.event) {
                        if let Some(window) = self.windows.get_mut(&id) {
                            window.focused = true;
                        }
                        events.push(DisplayEvent::WindowFocusChanged {
                            window: id,
                            focused: true,
                        });
                    }
                }
                Event::FocusOut(event) => {
                    if let Some(id) = self.id_for_xid(event.event) {
                        if let Some(window) = self.windows.get_mut(&id) {
                            window.focused = false;
                        }
                        events.push(DisplayEvent::WindowFocusChanged {
                            window: id,
                            focused: false,
                        });
                    }
                }
                Event::ClientMessage(event) => {
                    let data = event.data.as_data32();
                    if event.type_ == self.atoms.wm_protocols && data[0] == self.atoms.wm_delete {
                        if let Some(id) = self.id_for_xid(event.window) {
                            events.push(DisplayEvent::WindowCloseRequested(id));
                        }
                    }
                }
                Event::SelectionRequest(event) => self.answer_selection(event),
                Event::SelectionClear(event) => {
                    if event.selection == self.atoms.clipboard {
                        self.clipboard = None;
                    } else if event.selection == self.atoms.primary {
                        self.primary_clipboard = None;
                    }
                }
                _ => {}
            }
        }
        let _ = self.connection.flush();
        events
    }
}

impl Drop for X11Backend {
    fn drop(&mut self) {
        let _ = self.connection.close_font(self.cursor_font);
        for cursor in self.cursors {
            if cursor != 0 {
                let _ = self.connection.free_cursor(cursor);
            }
        }
        for window in self.windows.values() {
            if window.xid != self.root {
                let _ = self.connection.destroy_window(window.xid);
            }
        }
        let _ = self.connection.flush();
    }
}
