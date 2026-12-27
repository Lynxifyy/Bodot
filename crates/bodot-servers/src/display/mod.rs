//! `DisplayServer` backends and the class wrapper.
//!
//! The backend trait mirrors the platform split in `servers/display/` and
//! `platform/*/`; the wrapper registers only methods with a real implementation.

mod backend;
mod class;
mod constants;
mod headless;

#[cfg(target_os = "linux")]
mod x11;

#[cfg(test)]
mod tests;

pub use backend::{
    BackendCapabilities, CursorShape, DisplayBackend, DisplayError, DisplayEvent, DisplayFeature,
    GestureEvent, ImeState, LifecycleState, MobileInputEvent, MouseMode, ScreenInfo,
    ScreenOrientation, TouchEvent, TouchPhase, TouchPoint, VSyncMode, VirtualKeyboardRequest,
    VirtualKeyboardType, WindowFlag, WindowId, WindowInfo, WindowMode, WindowSpec, INVALID_SCREEN,
    INVALID_WINDOW_ID, MAIN_WINDOW_ID,
};
pub use class::{init_display_classes, DisplayServerState};
