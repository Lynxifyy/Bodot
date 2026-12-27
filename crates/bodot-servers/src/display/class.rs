//! `DisplayServer` class surface.
//!
//! Mirrors `servers/display/display_server.cpp`. Only methods backed by a real
//! window/screen operation are registered; native dialogs, tray icons, TTS,
//! accessibility and screen capture stay visible in `parity_manifest.json`
//! until their platform implementations exist.

use std::sync::{Mutex, MutexGuard, OnceLock};

use bodot_core::math::{Rect2, Rect2i, Vector2, Vector2i};
use bodot_core::object::{
    method, method_with_defaults, register_class, signal, ClassInfo, MethodFn, Object,
};
use bodot_core::string::GString;
use bodot_core::variant::{Array, PackedInt32Array, Variant, VariantType};

use super::backend::{
    CursorShape, DisplayBackend, DisplayError, DisplayFeature, MouseMode, ScreenOrientation,
    VSyncMode, WindowFlag, WindowId, WindowMode, WindowSpec, INVALID_SCREEN, INVALID_WINDOW_ID,
    MAIN_WINDOW_ID,
};
use super::constants::constants;
use super::headless::HeadlessBackend;
#[cfg(target_os = "linux")]
use super::x11::X11Backend;

const DEFAULT_WINDOW_SIZE: Vector2i = Vector2i::new(1152, 648);

pub struct DisplayServerState {
    backend: Mutex<Box<dyn DisplayBackend>>,
}

impl DisplayServerState {
    pub fn with_backend(backend: Box<dyn DisplayBackend>) -> Self {
        Self {
            backend: Mutex::new(backend),
        }
    }

    pub fn headless() -> Self {
        Self::with_backend(Box::new(HeadlessBackend::with_title_and_size(
            "Bodot",
            DEFAULT_WINDOW_SIZE,
        )))
    }

    #[cfg(target_os = "linux")]
    pub fn x11() -> Result<Self, DisplayError> {
        let spec = WindowSpec::new("Bodot", DEFAULT_WINDOW_SIZE);
        X11Backend::connect(spec).map(|backend| Self::with_backend(Box::new(backend)))
    }

    #[cfg(not(target_os = "linux"))]
    pub fn x11() -> Result<Self, DisplayError> {
        Err(DisplayError::Unavailable(
            "X11 is only available on Linux".to_string(),
        ))
    }

    /// Selects the backend in the same spirit as `DisplayServer::create`.
    /// `BODOT_DISPLAY_DRIVER=headless|x11` overrides the automatic choice;
    /// otherwise X11 is used when `DISPLAY` is set.
    pub fn from_environment() -> Self {
        let requested = std::env::var("BODOT_DISPLAY_DRIVER")
            .ok()
            .map(|value| value.to_ascii_lowercase());
        let use_x11 = match requested.as_deref() {
            Some("headless") => false,
            Some("x11") => true,
            _ => std::env::var_os("DISPLAY").is_some(),
        };
        if use_x11 {
            match Self::x11() {
                Ok(state) => return state,
                Err(error) => {
                    eprintln!("Bodot: X11 display unavailable, using headless: {error}");
                }
            }
        }
        Self::headless()
    }

    pub(crate) fn backend(&self) -> MutexGuard<'_, Box<dyn DisplayBackend>> {
        self.backend
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn state(object: &Object) -> Result<&DisplayServerState, String> {
    object
        .state::<DisplayServerState>()
        .ok_or_else(|| "DisplayServer state is missing".to_string())
}

fn backend(object: &Object) -> Result<MutexGuard<'_, Box<dyn DisplayBackend>>, String> {
    Ok(state(object)?.backend())
}

fn display_error(error: DisplayError) -> String {
    error.to_string()
}

fn arg_int(args: &[Variant], index: usize, fallback: i64) -> i64 {
    match args.get(index) {
        Some(Variant::Int(value)) => *value,
        Some(Variant::Float(value)) => *value as i64,
        _ => fallback,
    }
}

fn arg_bool(args: &[Variant], index: usize, fallback: bool) -> bool {
    match args.get(index) {
        Some(Variant::Bool(value)) => *value,
        _ => fallback,
    }
}

fn arg_string(args: &[Variant], index: usize) -> String {
    match args.get(index) {
        Some(Variant::String(value)) => value.to_string(),
        Some(Variant::StringName(value)) => value.to_string(),
        _ => String::new(),
    }
}

fn arg_vector2i(args: &[Variant], index: usize) -> Vector2i {
    match args.get(index) {
        Some(Variant::Vector2i(value)) => *value,
        _ => Vector2i::ZERO,
    }
}

fn arg_rect2(args: &[Variant], index: usize) -> Rect2 {
    match args.get(index) {
        Some(Variant::Rect2(value)) => *value,
        _ => Rect2::new(Vector2::ZERO, Vector2::ZERO),
    }
}

fn arg_window(args: &[Variant], index: usize) -> WindowId {
    arg_int(args, index, MAIN_WINDOW_ID)
}

fn resolve_screen(backend: &dyn DisplayBackend, requested: i64) -> i64 {
    match requested {
        -1 => backend
            .window_info(MAIN_WINDOW_ID)
            .map(|window| window.current_screen)
            .unwrap_or(INVALID_SCREEN),
        -2 | -3 => backend.primary_screen(),
        -4 => {
            let mouse = backend.mouse_position();
            (0..backend.screen_count() as i64)
                .find(|index| {
                    backend
                        .screen_info(*index)
                        .is_some_and(|screen| rect_contains(screen, mouse))
                })
                .unwrap_or_else(|| backend.primary_screen())
        }
        screen => screen,
    }
}

fn rect_contains(screen: super::backend::ScreenInfo, point: Vector2i) -> bool {
    point.x >= screen.position.x
        && point.y >= screen.position.y
        && point.x < screen.position.x + screen.size.x
        && point.y < screen.position.y + screen.size.y
}

fn screen_or_default(
    object: &Object,
    args: &[Variant],
    index: usize,
) -> Result<Option<super::backend::ScreenInfo>, String> {
    let backend = backend(object)?;
    let screen = resolve_screen(backend.as_ref(), arg_int(args, index, INVALID_SCREEN));
    Ok(backend.screen_info(screen))
}

fn m_get_name(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let name = backend(object)?.name();
    Ok(Variant::String(GString::from_utf8(name)))
}

fn m_has_feature(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let feature = DisplayFeature::from_i64(arg_int(args, 0, -1))
        .ok_or_else(|| "invalid DisplayServer.Feature value".to_string())?;
    Ok(Variant::Bool(backend(object)?.has_feature(feature)))
}

fn m_is_touchscreen_available(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(backend(object)?.is_touchscreen_available()))
}

fn m_has_hardware_keyboard(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(backend(object)?.has_hardware_keyboard()))
}

fn m_process_events(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    backend(object)?.process_events();
    Ok(Variant::Nil)
}

fn m_force_process_and_drop_events(
    object: &mut Object,
    _args: &[Variant],
) -> Result<Variant, String> {
    backend(object)?.process_events();
    Ok(Variant::Nil)
}

fn m_get_screen_count(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(backend(object)?.screen_count() as i64))
}

fn m_get_primary_screen(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(backend(object)?.primary_screen()))
}

fn m_get_keyboard_focus_screen(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(backend(object)?.primary_screen()))
}

fn m_get_screen_from_rect(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let rect = arg_rect2(args, 0);
    let rect = Rect2i::new(
        Vector2i::new(rect.position.x as i32, rect.position.y as i32),
        Vector2i::new(rect.size.x as i32, rect.size.y as i32),
    );
    let backend = backend(object)?;
    let mut best = None;
    let mut best_area = 0;
    for index in 0..backend.screen_count() as i64 {
        if let Some(screen) = backend.screen_info(index) {
            let area = screen.usable_rect.intersection(rect).get_area();
            if area > best_area {
                best_area = area;
                best = Some(index);
            }
        }
    }
    Ok(Variant::Int(best.unwrap_or(INVALID_SCREEN)))
}

fn m_screen_get_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2i(
        screen_or_default(object, args, 0)?
            .map(|screen| screen.position)
            .unwrap_or(Vector2i::ZERO),
    ))
}

fn m_screen_get_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2i(
        screen_or_default(object, args, 0)?
            .map(|screen| screen.size)
            .unwrap_or(Vector2i::ZERO),
    ))
}

fn m_screen_get_usable_rect(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rect2i(
        screen_or_default(object, args, 0)?
            .map(|screen| screen.usable_rect)
            .unwrap_or_else(|| Rect2i::new(Vector2i::ZERO, Vector2i::ZERO)),
    ))
}

fn m_screen_get_dpi(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        screen_or_default(object, args, 0)?
            .map(|screen| screen.dpi)
            .unwrap_or(96),
    ))
}

fn m_screen_get_scale(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        screen_or_default(object, args, 0)?
            .map(|screen| screen.scale)
            .unwrap_or(1.0),
    ))
}

fn m_screen_get_max_scale(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let backend = backend(object)?;
    let mut max_scale = 1.0_f64;
    for index in 0..backend.screen_count() as i64 {
        if let Some(screen) = backend.screen_info(index) {
            max_scale = max_scale.max(screen.scale);
        }
    }
    Ok(Variant::Float(max_scale))
}

fn m_screen_get_refresh_rate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Float(
        screen_or_default(object, args, 0)?
            .map(|screen| screen.refresh_rate)
            .unwrap_or(-1.0),
    ))
}

fn m_screen_get_orientation(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(backend(object)?.screen_orientation().as_i64()))
}

fn m_screen_set_orientation(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let orientation = ScreenOrientation::from_i64(arg_int(args, 0, 0))
        .ok_or_else(|| "invalid DisplayServer.ScreenOrientation value".to_string())?;
    let screen = {
        let backend = backend(object)?;
        resolve_screen(backend.as_ref(), arg_int(args, 1, INVALID_SCREEN))
    };
    backend(object)?
        .set_screen_orientation(screen, orientation)
        .map_err(display_error)?;
    object
        .emit_signal("orientation_changed", &[Variant::Int(orientation.as_i64())])
        .map_err(|error| error.to_string())?;
    Ok(Variant::Nil)
}

fn m_get_display_safe_area(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rect2i(
        screen_or_default(object, args, 0)?
            .map(|screen| screen.safe_area)
            .unwrap_or_else(|| Rect2i::new(Vector2i::ZERO, Vector2i::ZERO)),
    ))
}

fn m_get_display_cutouts(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let cutouts = Array::new();
    if let Some(screen) = screen_or_default(object, args, 0)? {
        for cutout in screen.cutouts {
            cutouts.push_back(Variant::Rect2(Rect2::new(
                Vector2::new(cutout.position.x as f32, cutout.position.y as f32),
                Vector2::new(cutout.size.x as f32, cutout.size.y as f32),
            )));
        }
    }
    Ok(Variant::Array(cutouts))
}

fn m_get_window_list(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let mut ids = PackedInt32Array::new();
    for id in backend(object)?.window_ids() {
        if let Ok(id) = i32::try_from(id) {
            ids.push_back(id);
        }
    }
    Ok(Variant::PackedInt32Array(ids))
}

fn m_get_window_at_screen_position(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    Ok(Variant::Int(
        backend(object)?
            .window_at(arg_vector2i(args, 0))
            .unwrap_or(INVALID_WINDOW_ID),
    ))
}

fn window_info(
    object: &mut Object,
    args: &[Variant],
    index: usize,
) -> Result<super::backend::WindowInfo, String> {
    let id = arg_window(args, index);
    backend(object)?
        .window_info(id)
        .ok_or_else(|| DisplayError::UnknownWindow(id).to_string())
}

fn m_window_get_current_screen(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(window_info(object, args, 0)?.current_screen))
}

fn m_window_set_current_screen(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let screen = {
        let backend = backend(object)?;
        resolve_screen(backend.as_ref(), arg_int(args, 0, INVALID_SCREEN))
    };
    backend(object)?
        .set_window_current_screen(arg_window(args, 1), screen)
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_get_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2i(window_info(object, args, 0)?.position))
}

fn m_window_set_position(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .set_window_position(arg_window(args, 1), arg_vector2i(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_get_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2i(window_info(object, args, 0)?.size))
}

fn m_window_set_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .set_window_size(arg_window(args, 1), arg_vector2i(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_set_title(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .set_window_title(arg_window(args, 1), &arg_string(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_get_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(window_info(object, args, 0)?.mode.as_i64()))
}

fn m_window_set_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mode = WindowMode::from_i64(arg_int(args, 0, -1))
        .ok_or_else(|| "invalid DisplayServer.WindowMode value".to_string())?;
    backend(object)?
        .set_window_mode(arg_window(args, 1), mode)
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_set_vsync_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let vsync = VSyncMode::from_i64(arg_int(args, 0, -1))
        .ok_or_else(|| "invalid DisplayServer.VSyncMode value".to_string())?;
    backend(object)?
        .set_window_vsync(arg_window(args, 1), vsync)
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_get_vsync_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(window_info(object, args, 0)?.vsync.as_i64()))
}

fn m_window_is_maximize_allowed(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let info = window_info(object, args, 0)?;
    let maximize_disabled = info.flags & WindowFlag::MaximizeDisabled.bit() != 0;
    let popup = info.flags & WindowFlag::Popup.bit() != 0;
    Ok(Variant::Bool(
        !maximize_disabled
            && !popup
            && !matches!(
                info.mode,
                WindowMode::Fullscreen | WindowMode::ExclusiveFullscreen
            ),
    ))
}

fn m_window_set_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flag = WindowFlag::from_i64(arg_int(args, 0, -1))
        .ok_or_else(|| "invalid DisplayServer.WindowFlags value".to_string())?;
    backend(object)?
        .set_window_flag(arg_window(args, 2), flag, arg_bool(args, 1, false))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_get_flag(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let flag = WindowFlag::from_i64(arg_int(args, 0, -1))
        .ok_or_else(|| "invalid DisplayServer.WindowFlags value".to_string())?;
    Ok(Variant::Bool(
        window_info(object, args, 1)?.flags & flag.bit() != 0,
    ))
}

fn m_window_set_min_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .set_window_min_size(arg_window(args, 1), arg_vector2i(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_get_min_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2i(window_info(object, args, 0)?.min_size))
}

fn m_window_set_max_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .set_window_max_size(arg_window(args, 1), arg_vector2i(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_get_max_size(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2i(window_info(object, args, 0)?.max_size))
}

fn m_window_set_transient(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .set_window_transient(arg_window(args, 0), arg_window(args, 1))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_move_to_foreground(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .move_window_to_foreground(arg_window(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_request_attention(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .request_window_attention(arg_window(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_window_is_focused(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(window_info(object, args, 0)?.focused))
}

fn m_window_can_draw(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(window_info(object, args, 0)?.drawable))
}

fn m_window_get_native_handle(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let handle_type = arg_int(args, 0, 0);
    let id = arg_window(args, 1);
    Ok(Variant::Int(
        backend(object)?.native_handle(id, handle_type),
    ))
}

fn m_window_get_attached_instance_id(
    object: &mut Object,
    args: &[Variant],
) -> Result<Variant, String> {
    let id = window_info(object, args, 0)?.attached_instance_id;
    Ok(Variant::Int(i64::try_from(id).unwrap_or(0)))
}

fn m_clipboard_set(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?.set_clipboard(&arg_string(args, 0));
    Ok(Variant::Nil)
}

fn m_clipboard_get(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let text = backend(object)?.clipboard();
    Ok(Variant::String(GString::from_utf8(&text)))
}

fn m_clipboard_has(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(backend(object)?.clipboard_is_set()))
}

fn m_clipboard_set_primary(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?.set_primary_clipboard(&arg_string(args, 0));
    Ok(Variant::Nil)
}

fn m_clipboard_get_primary(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let text = backend(object)?.primary_clipboard();
    Ok(Variant::String(GString::from_utf8(&text)))
}

fn m_mouse_set_mode(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let mode = MouseMode::from_i64(arg_int(args, 0, -1))
        .ok_or_else(|| "invalid DisplayServer.MouseMode value".to_string())?;
    backend(object)?
        .set_mouse_mode(mode)
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_mouse_get_mode(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(backend(object)?.mouse_mode().as_i64()))
}

fn m_mouse_get_position(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Vector2i(backend(object)?.mouse_position()))
}

fn m_warp_mouse(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    backend(object)?
        .warp_mouse(arg_vector2i(args, 0))
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_cursor_set_shape(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let shape = CursorShape::from_i64(arg_int(args, 0, -1))
        .ok_or_else(|| "invalid DisplayServer.CursorShape value".to_string())?;
    backend(object)?
        .set_cursor_shape(shape)
        .map_err(display_error)?;
    Ok(Variant::Nil)
}

fn m_cursor_get_shape(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(backend(object)?.cursor_shape().as_i64()))
}

struct MethodDef {
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    defaults: Vec<Variant>,
    ret: VariantType,
    call: MethodFn,
}

fn def(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults: Vec::new(),
        ret,
        call,
    }
}

fn with_defaults(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    default_values: &[Variant],
    ret: VariantType,
    call: MethodFn,
) -> MethodDef {
    MethodDef {
        name,
        args,
        defaults: default_values.to_vec(),
        ret,
        call,
    }
}

const SCREEN_ARG: &[(&str, VariantType)] = &[("screen", VariantType::Int)];
const WINDOW_ARG: &[(&str, VariantType)] = &[("window_id", VariantType::Int)];

fn rows() -> Vec<MethodDef> {
    vec![
        def("get_name", &[], VariantType::String, m_get_name),
        def(
            "has_feature",
            &[("feature", VariantType::Int)],
            VariantType::Bool,
            m_has_feature,
        ),
        def(
            "is_touchscreen_available",
            &[],
            VariantType::Bool,
            m_is_touchscreen_available,
        ),
        def(
            "has_hardware_keyboard",
            &[],
            VariantType::Bool,
            m_has_hardware_keyboard,
        ),
        def("process_events", &[], VariantType::Nil, m_process_events),
        def(
            "force_process_and_drop_events",
            &[],
            VariantType::Nil,
            m_force_process_and_drop_events,
        ),
        def(
            "get_screen_count",
            &[],
            VariantType::Int,
            m_get_screen_count,
        ),
        def(
            "get_primary_screen",
            &[],
            VariantType::Int,
            m_get_primary_screen,
        ),
        def(
            "get_keyboard_focus_screen",
            &[],
            VariantType::Int,
            m_get_keyboard_focus_screen,
        ),
        def(
            "get_screen_from_rect",
            &[("rect", VariantType::Rect2)],
            VariantType::Int,
            m_get_screen_from_rect,
        ),
        with_defaults(
            "screen_get_position",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Vector2i,
            m_screen_get_position,
        ),
        with_defaults(
            "screen_get_size",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Vector2i,
            m_screen_get_size,
        ),
        with_defaults(
            "screen_get_usable_rect",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Rect2i,
            m_screen_get_usable_rect,
        ),
        with_defaults(
            "screen_get_dpi",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Int,
            m_screen_get_dpi,
        ),
        with_defaults(
            "screen_get_scale",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Float,
            m_screen_get_scale,
        ),
        def(
            "screen_get_max_scale",
            &[],
            VariantType::Float,
            m_screen_get_max_scale,
        ),
        with_defaults(
            "screen_get_refresh_rate",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Float,
            m_screen_get_refresh_rate,
        ),
        with_defaults(
            "screen_get_orientation",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Int,
            m_screen_get_orientation,
        ),
        with_defaults(
            "screen_set_orientation",
            &[
                ("orientation", VariantType::Int),
                ("screen", VariantType::Int),
            ],
            &[Variant::Int(-1)],
            VariantType::Nil,
            m_screen_set_orientation,
        ),
        with_defaults(
            "get_display_safe_area",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Rect2i,
            m_get_display_safe_area,
        ),
        with_defaults(
            "get_display_cutouts",
            SCREEN_ARG,
            &[Variant::Int(-1)],
            VariantType::Array,
            m_get_display_cutouts,
        ),
        def(
            "get_window_list",
            &[],
            VariantType::PackedInt32Array,
            m_get_window_list,
        ),
        def(
            "get_window_at_screen_position",
            &[("position", VariantType::Vector2i)],
            VariantType::Int,
            m_get_window_at_screen_position,
        ),
        with_defaults(
            "window_get_current_screen",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Int,
            m_window_get_current_screen,
        ),
        with_defaults(
            "window_set_current_screen",
            &[
                ("screen", VariantType::Int),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_current_screen,
        ),
        with_defaults(
            "window_get_position",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Vector2i,
            m_window_get_position,
        ),
        with_defaults(
            "window_set_position",
            &[
                ("position", VariantType::Vector2i),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_position,
        ),
        with_defaults(
            "window_get_size",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Vector2i,
            m_window_get_size,
        ),
        with_defaults(
            "window_set_size",
            &[
                ("size", VariantType::Vector2i),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_size,
        ),
        with_defaults(
            "window_set_title",
            &[
                ("title", VariantType::String),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_title,
        ),
        with_defaults(
            "window_get_mode",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Int,
            m_window_get_mode,
        ),
        with_defaults(
            "window_set_mode",
            &[("mode", VariantType::Int), ("window_id", VariantType::Int)],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_mode,
        ),
        with_defaults(
            "window_set_vsync_mode",
            &[
                ("vsync_mode", VariantType::Int),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_vsync_mode,
        ),
        with_defaults(
            "window_get_vsync_mode",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Int,
            m_window_get_vsync_mode,
        ),
        with_defaults(
            "window_is_maximize_allowed",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Bool,
            m_window_is_maximize_allowed,
        ),
        with_defaults(
            "window_set_flag",
            &[
                ("flag", VariantType::Int),
                ("enabled", VariantType::Bool),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_flag,
        ),
        with_defaults(
            "window_get_flag",
            &[("flag", VariantType::Int), ("window_id", VariantType::Int)],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Bool,
            m_window_get_flag,
        ),
        with_defaults(
            "window_set_min_size",
            &[
                ("min_size", VariantType::Vector2i),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_min_size,
        ),
        with_defaults(
            "window_get_min_size",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Vector2i,
            m_window_get_min_size,
        ),
        with_defaults(
            "window_set_max_size",
            &[
                ("max_size", VariantType::Vector2i),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_set_max_size,
        ),
        with_defaults(
            "window_get_max_size",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Vector2i,
            m_window_get_max_size,
        ),
        def(
            "window_set_transient",
            &[
                ("window_id", VariantType::Int),
                ("parent_window_id", VariantType::Int),
            ],
            VariantType::Nil,
            m_window_set_transient,
        ),
        with_defaults(
            "window_move_to_foreground",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_move_to_foreground,
        ),
        with_defaults(
            "window_request_attention",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Nil,
            m_window_request_attention,
        ),
        with_defaults(
            "window_is_focused",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Bool,
            m_window_is_focused,
        ),
        with_defaults(
            "window_can_draw",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Bool,
            m_window_can_draw,
        ),
        with_defaults(
            "window_get_native_handle",
            &[
                ("handle_type", VariantType::Int),
                ("window_id", VariantType::Int),
            ],
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Int,
            m_window_get_native_handle,
        ),
        with_defaults(
            "window_get_attached_instance_id",
            WINDOW_ARG,
            &[Variant::Int(MAIN_WINDOW_ID)],
            VariantType::Int,
            m_window_get_attached_instance_id,
        ),
        def(
            "clipboard_set",
            &[("clipboard", VariantType::String)],
            VariantType::Nil,
            m_clipboard_set,
        ),
        def("clipboard_get", &[], VariantType::String, m_clipboard_get),
        def("clipboard_has", &[], VariantType::Bool, m_clipboard_has),
        def(
            "clipboard_set_primary",
            &[("clipboard_primary", VariantType::String)],
            VariantType::Nil,
            m_clipboard_set_primary,
        ),
        def(
            "clipboard_get_primary",
            &[],
            VariantType::String,
            m_clipboard_get_primary,
        ),
        def(
            "mouse_set_mode",
            &[("mouse_mode", VariantType::Int)],
            VariantType::Nil,
            m_mouse_set_mode,
        ),
        def("mouse_get_mode", &[], VariantType::Int, m_mouse_get_mode),
        def(
            "mouse_get_position",
            &[],
            VariantType::Vector2i,
            m_mouse_get_position,
        ),
        def(
            "warp_mouse",
            &[("position", VariantType::Vector2i)],
            VariantType::Nil,
            m_warp_mouse,
        ),
        def(
            "cursor_set_shape",
            &[("shape", VariantType::Int)],
            VariantType::Nil,
            m_cursor_set_shape,
        ),
        def(
            "cursor_get_shape",
            &[],
            VariantType::Int,
            m_cursor_get_shape,
        ),
    ]
}

/// Registers `DisplayServer`. Idempotent.
pub fn init_display_classes() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        bodot_core::object::init_object_classes();
        let mut builder = ClassInfo::new("DisplayServer", Some("Object"))
            .constructor(|| Box::new(DisplayServerState::from_environment()))
            .signal(signal(
                "orientation_changed",
                &[("orientation", VariantType::Int)],
            ));
        for (name, value) in constants() {
            builder = builder.constant(name, *value);
        }
        for method_def in rows() {
            let info = if method_def.defaults.is_empty() {
                method(
                    method_def.name,
                    method_def.args,
                    method_def.ret,
                    method_def.call,
                )
            } else {
                method_with_defaults(
                    method_def.name,
                    method_def.args,
                    &method_def.defaults,
                    method_def.ret,
                    method_def.call,
                )
            };
            builder = builder.method(info);
        }
        register_class(builder).unwrap();
    });
}
