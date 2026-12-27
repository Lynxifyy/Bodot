//! Platform-neutral display backend boundary.
//!
//! Upstream `servers/display/display_server.h` is a single virtual object with
//! every platform implementing hundreds of methods. Bodot keeps the public
//! `DisplayServer` surface in `class.rs` and puts the platform-specific state
//! behind this trait. A backend owns windows and screen state; the class layer
//! only translates Variants, defaults and screen selectors.
//!
//! Android will implement this trait in `bodot-platform`, including the
//! lifecycle and IME extension points below, without changing `DisplayServer`.

use std::fmt;

use bodot_core::math::{Rect2i, Vector2, Vector2i};

pub type WindowId = i64;

pub const MAIN_WINDOW_ID: WindowId = 0;
pub const INVALID_WINDOW_ID: WindowId = -1;
pub const INVALID_SCREEN: i64 = -1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    Windowed = 0,
    Minimized = 1,
    Maximized = 2,
    Fullscreen = 3,
    ExclusiveFullscreen = 4,
}

impl WindowMode {
    pub fn from_i64(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::Windowed,
            1 => Self::Minimized,
            2 => Self::Maximized,
            3 => Self::Fullscreen,
            4 => Self::ExclusiveFullscreen,
            _ => return None,
        })
    }

    pub fn as_i64(self) -> i64 {
        self as i64
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VSyncMode {
    Disabled = 0,
    #[default]
    Enabled = 1,
    Adaptive = 2,
    Mailbox = 3,
}

impl VSyncMode {
    pub fn from_i64(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::Disabled,
            1 => Self::Enabled,
            2 => Self::Adaptive,
            3 => Self::Mailbox,
            _ => return None,
        })
    }

    pub fn as_i64(self) -> i64 {
        self as i64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowFlag {
    ResizeDisabled = 0,
    Borderless = 1,
    AlwaysOnTop = 2,
    Transparent = 3,
    NoFocus = 4,
    Popup = 5,
    ExtendToTitle = 6,
    MousePassthrough = 7,
    SharpCorners = 8,
    ExcludeFromCapture = 9,
    PopupWmHint = 10,
    MinimizeDisabled = 11,
    MaximizeDisabled = 12,
}

impl WindowFlag {
    pub const MAX: i64 = 13;

    pub fn from_i64(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::ResizeDisabled,
            1 => Self::Borderless,
            2 => Self::AlwaysOnTop,
            3 => Self::Transparent,
            4 => Self::NoFocus,
            5 => Self::Popup,
            6 => Self::ExtendToTitle,
            7 => Self::MousePassthrough,
            8 => Self::SharpCorners,
            9 => Self::ExcludeFromCapture,
            10 => Self::PopupWmHint,
            11 => Self::MinimizeDisabled,
            12 => Self::MaximizeDisabled,
            _ => return None,
        })
    }

    pub const fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayFeature {
    GlobalMenu = 0,
    Subwindows = 1,
    Touchscreen = 2,
    Mouse = 3,
    MouseWarp = 4,
    Clipboard = 5,
    VirtualKeyboard = 6,
    CursorShape = 7,
    CustomCursorShape = 8,
    NativeDialog = 9,
    Ime = 10,
    WindowTransparency = 11,
    Hidpi = 12,
    Icon = 13,
    NativeIcon = 14,
    Orientation = 15,
    SwapBuffers = 16,
    KeepScreenOn = 17,
    ClipboardPrimary = 18,
    TextToSpeech = 19,
    ExtendToTitle = 20,
    ScreenCapture = 21,
    StatusIndicator = 22,
    NativeHelp = 23,
    NativeDialogInput = 24,
    NativeDialogFile = 25,
    NativeDialogFileExtra = 26,
    WindowDrag = 27,
    ScreenExcludeFromCapture = 28,
    WindowEmbedding = 29,
    NativeDialogFileMime = 30,
    EmojiAndSymbolPicker = 31,
    NativeColorPicker = 32,
    SelfFittingWindows = 33,
    AccessibilityScreenReader = 34,
    HdrOutput = 35,
    PipMode = 36,
    Embedded = 37,
}

impl DisplayFeature {
    pub fn from_i64(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::GlobalMenu,
            1 => Self::Subwindows,
            2 => Self::Touchscreen,
            3 => Self::Mouse,
            4 => Self::MouseWarp,
            5 => Self::Clipboard,
            6 => Self::VirtualKeyboard,
            7 => Self::CursorShape,
            8 => Self::CustomCursorShape,
            9 => Self::NativeDialog,
            10 => Self::Ime,
            11 => Self::WindowTransparency,
            12 => Self::Hidpi,
            13 => Self::Icon,
            14 => Self::NativeIcon,
            15 => Self::Orientation,
            16 => Self::SwapBuffers,
            17 => Self::KeepScreenOn,
            18 => Self::ClipboardPrimary,
            19 => Self::TextToSpeech,
            20 => Self::ExtendToTitle,
            21 => Self::ScreenCapture,
            22 => Self::StatusIndicator,
            23 => Self::NativeHelp,
            24 => Self::NativeDialogInput,
            25 => Self::NativeDialogFile,
            26 => Self::NativeDialogFileExtra,
            27 => Self::WindowDrag,
            28 => Self::ScreenExcludeFromCapture,
            29 => Self::WindowEmbedding,
            30 => Self::NativeDialogFileMime,
            31 => Self::EmojiAndSymbolPicker,
            32 => Self::NativeColorPicker,
            33 => Self::SelfFittingWindows,
            34 => Self::AccessibilityScreenReader,
            35 => Self::HdrOutput,
            36 => Self::PipMode,
            37 => Self::Embedded,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenOrientation {
    Landscape = 0,
    Portrait = 1,
    ReverseLandscape = 2,
    ReversePortrait = 3,
    SensorLandscape = 4,
    SensorPortrait = 5,
    Sensor = 6,
}

impl ScreenOrientation {
    pub fn from_i64(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::Landscape,
            1 => Self::Portrait,
            2 => Self::ReverseLandscape,
            3 => Self::ReversePortrait,
            4 => Self::SensorLandscape,
            5 => Self::SensorPortrait,
            6 => Self::Sensor,
            _ => return None,
        })
    }

    pub fn as_i64(self) -> i64 {
        self as i64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseMode {
    Visible = 0,
    Hidden = 1,
    Captured = 2,
    Confined = 3,
    ConfinedHidden = 4,
}

impl MouseMode {
    pub fn from_i64(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::Visible,
            1 => Self::Hidden,
            2 => Self::Captured,
            3 => Self::Confined,
            4 => Self::ConfinedHidden,
            _ => return None,
        })
    }

    pub fn as_i64(self) -> i64 {
        self as i64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Arrow = 0,
    Ibeam = 1,
    PointingHand = 2,
    Cross = 3,
    Wait = 4,
    Busy = 5,
    Drag = 6,
    CanDrop = 7,
    Forbidden = 8,
    Vsize = 9,
    Hsize = 10,
    Bdiagsize = 11,
    Fdiagsize = 12,
    Move = 13,
    Vsplit = 14,
    Hsplit = 15,
    Help = 16,
}

const CURSOR_SHAPES: [CursorShape; 17] = [
    CursorShape::Arrow,
    CursorShape::Ibeam,
    CursorShape::PointingHand,
    CursorShape::Cross,
    CursorShape::Wait,
    CursorShape::Busy,
    CursorShape::Drag,
    CursorShape::CanDrop,
    CursorShape::Forbidden,
    CursorShape::Vsize,
    CursorShape::Hsize,
    CursorShape::Bdiagsize,
    CursorShape::Fdiagsize,
    CursorShape::Move,
    CursorShape::Vsplit,
    CursorShape::Hsplit,
    CursorShape::Help,
];

impl CursorShape {
    pub const COUNT: usize = CURSOR_SHAPES.len();

    pub fn from_i64(value: i64) -> Option<Self> {
        usize::try_from(value)
            .ok()
            .and_then(|index| CURSOR_SHAPES.get(index).copied())
    }

    pub fn as_i64(self) -> i64 {
        self as i64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VirtualKeyboardType {
    Default = 0,
    Multiline = 1,
    Number = 2,
    NumberDecimal = 3,
    Phone = 4,
    EmailAddress = 5,
    Password = 6,
    Url = 7,
}

impl VirtualKeyboardType {
    pub fn from_i64(value: i64) -> Option<Self> {
        Some(match value {
            0 => Self::Default,
            1 => Self::Multiline,
            2 => Self::Number,
            3 => Self::NumberDecimal,
            4 => Self::Phone,
            5 => Self::EmailAddress,
            6 => Self::Password,
            7 => Self::Url,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub subwindows: bool,
    pub touchscreen: bool,
    pub stylus: bool,
    pub gamepads: bool,
    pub haptics: bool,
    pub mouse: bool,
    pub mouse_warp: bool,
    pub clipboard: bool,
    pub primary_clipboard: bool,
    pub cursor_shape: bool,
    pub custom_cursor_shape: bool,
    pub ime: bool,
    pub virtual_keyboard: bool,
    pub safe_area_cutouts: bool,
    pub surface_recreation: bool,
    pub orientation: bool,
    pub keep_screen_on: bool,
    pub native_dialogs: bool,
    pub screen_capture: bool,
    pub text_to_speech: bool,
    pub accessibility: bool,
    pub global_menu: bool,
    pub status_indicator: bool,
    pub hardware_keyboard: bool,
}

impl BackendCapabilities {
    pub fn has_feature(self, feature: DisplayFeature) -> bool {
        match feature {
            DisplayFeature::GlobalMenu => self.global_menu,
            DisplayFeature::Subwindows => self.subwindows,
            DisplayFeature::Touchscreen => self.touchscreen,
            DisplayFeature::Mouse => self.mouse,
            DisplayFeature::MouseWarp => self.mouse_warp,
            DisplayFeature::Clipboard => self.clipboard,
            DisplayFeature::VirtualKeyboard => self.virtual_keyboard,
            DisplayFeature::CursorShape => self.cursor_shape,
            DisplayFeature::CustomCursorShape => self.custom_cursor_shape,
            DisplayFeature::NativeDialog
            | DisplayFeature::NativeDialogInput
            | DisplayFeature::NativeDialogFile
            | DisplayFeature::NativeDialogFileExtra
            | DisplayFeature::NativeDialogFileMime => self.native_dialogs,
            DisplayFeature::Ime => self.ime,
            DisplayFeature::Orientation => self.orientation,
            DisplayFeature::KeepScreenOn => self.keep_screen_on,
            DisplayFeature::ClipboardPrimary => self.primary_clipboard,
            DisplayFeature::TextToSpeech => self.text_to_speech,
            DisplayFeature::ScreenCapture => self.screen_capture,
            DisplayFeature::StatusIndicator => self.status_indicator,
            DisplayFeature::AccessibilityScreenReader => self.accessibility,
            _ => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WindowSpec {
    pub title: String,
    pub position: Vector2i,
    pub size: Vector2i,
    pub mode: WindowMode,
    pub vsync: VSyncMode,
    pub flags: u32,
    pub transient_parent: Option<WindowId>,
    pub exclusive: bool,
}

impl WindowSpec {
    pub fn new(title: impl Into<String>, size: Vector2i) -> Self {
        Self {
            title: title.into(),
            position: Vector2i::ZERO,
            size,
            mode: WindowMode::Windowed,
            vsync: VSyncMode::Enabled,
            flags: 0,
            transient_parent: None,
            exclusive: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    pub position: Vector2i,
    pub size: Vector2i,
    pub size_with_decorations: Vector2i,
    pub mode: WindowMode,
    pub vsync: VSyncMode,
    pub flags: u32,
    pub focused: bool,
    pub drawable: bool,
    pub current_screen: i64,
    pub min_size: Vector2i,
    pub max_size: Vector2i,
    pub transient_parent: Option<WindowId>,
    pub attached_instance_id: u64,
}

#[derive(Clone, Debug)]
pub struct ScreenInfo {
    pub position: Vector2i,
    pub size: Vector2i,
    pub usable_rect: Rect2i,
    pub dpi: i64,
    pub scale: f64,
    pub refresh_rate: f64,
    pub orientation: ScreenOrientation,
    pub safe_area: Rect2i,
    pub cutouts: Vec<Rect2i>,
}

impl ScreenInfo {
    pub fn new(size: Vector2i) -> Self {
        let full = Rect2i::new(Vector2i::ZERO, size);
        Self {
            position: Vector2i::ZERO,
            size,
            usable_rect: full,
            dpi: 96,
            scale: 1.0,
            refresh_rate: -1.0,
            orientation: ScreenOrientation::Landscape,
            safe_area: full,
            cutouts: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayEvent {
    WindowCloseRequested(WindowId),
    WindowFocusChanged {
        window: WindowId,
        focused: bool,
    },
    WindowMoved {
        window: WindowId,
        position: Vector2i,
    },
    WindowResized {
        window: WindowId,
        size: Vector2i,
    },
    /// Coarse mobile lifecycle notification. Android also exposes the richer
    /// [`MobileInputEvent`] stream below the window-event queue.
    Lifecycle(LifecycleState),
}

/// Phase of a single pointer in a touch stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One pointer sample. Android pointer IDs stay stable from `Down` to `Up`;
/// pressure, tilt and orientation are zero for tools that do not report them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchPoint {
    pub id: u64,
    pub position: Vector2,
    pub pressure: f32,
    pub tilt: Vector2,
    pub orientation: f32,
    pub stylus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchEvent {
    pub phase: TouchPhase,
    pub point: TouchPoint,
}

/// Platform-neutral gestures recognized from the touch stream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GestureEvent {
    Tap { position: Vector2 },
    DoubleTap { position: Vector2 },
    LongPress { position: Vector2 },
    Pan { position: Vector2, delta: Vector2 },
    Pinch { center: Vector2, scale: f32 },
    Rotate { center: Vector2, radians: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MobileInputEvent {
    Touch(TouchEvent),
    Gesture(GestureEvent),
}

/// Lifecycle extension point for mobile backends. Desktop backends leave the
/// default no-op implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleState {
    Resumed,
    Paused,
    SurfaceLost,
    SurfaceRestored,
    LowMemory,
    ThermalCritical,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImeState {
    pub active: bool,
    pub cursor: Vector2i,
    pub exclusion_rect: Rect2i,
}

#[derive(Clone, Debug)]
pub struct VirtualKeyboardRequest {
    pub existing_text: String,
    pub position: Rect2i,
    pub kind: VirtualKeyboardType,
    pub max_length: i64,
    pub cursor_start: i64,
    pub cursor_end: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayError {
    Unavailable(String),
    UnknownWindow(WindowId),
    InvalidScreen(i64),
    InvalidValue(String),
    Unsupported(&'static str),
}

impl fmt::Display for DisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(message) => write!(f, "display backend unavailable: {message}"),
            Self::UnknownWindow(id) => write!(f, "invalid window id {id}"),
            Self::InvalidScreen(index) => write!(f, "invalid screen index {index}"),
            Self::InvalidValue(message) => write!(f, "invalid display value: {message}"),
            Self::Unsupported(operation) => {
                write!(f, "display backend does not support {operation}")
            }
        }
    }
}

impl std::error::Error for DisplayError {}

/// A platform display implementation.
///
/// The trait intentionally exposes window/screen state rather than a method
/// for every `DisplayServer` class method. This keeps a backend small and makes
/// it impossible to accidentally register a class method a backend cannot
/// satisfy.
pub trait DisplayBackend: Send {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> BackendCapabilities;

    fn has_feature(&self, feature: DisplayFeature) -> bool {
        self.capabilities().has_feature(feature)
    }

    fn is_touchscreen_available(&self) -> bool {
        self.capabilities().touchscreen
    }

    fn has_hardware_keyboard(&self) -> bool {
        self.capabilities().hardware_keyboard
    }

    fn screen_count(&self) -> usize;
    fn primary_screen(&self) -> i64;
    fn screen_info(&self, screen: i64) -> Option<ScreenInfo>;
    fn screen_orientation(&self) -> ScreenOrientation;

    fn set_screen_orientation(
        &mut self,
        _screen: i64,
        _orientation: ScreenOrientation,
    ) -> Result<(), DisplayError> {
        Err(DisplayError::Unsupported("screen orientation changes"))
    }

    fn window_ids(&self) -> Vec<WindowId>;
    fn window_info(&self, window: WindowId) -> Option<WindowInfo>;
    fn create_window(&mut self, spec: WindowSpec) -> Result<WindowId, DisplayError>;
    fn destroy_window(&mut self, window: WindowId) -> Result<(), DisplayError>;
    fn show_window(&mut self, window: WindowId) -> Result<(), DisplayError>;
    fn set_window_title(&mut self, window: WindowId, title: &str) -> Result<(), DisplayError>;
    fn set_window_size(&mut self, window: WindowId, size: Vector2i) -> Result<(), DisplayError>;
    fn set_window_position(
        &mut self,
        window: WindowId,
        position: Vector2i,
    ) -> Result<(), DisplayError>;
    fn set_window_mode(&mut self, window: WindowId, mode: WindowMode) -> Result<(), DisplayError>;
    fn set_window_vsync(&mut self, window: WindowId, vsync: VSyncMode) -> Result<(), DisplayError>;
    fn set_window_flag(
        &mut self,
        window: WindowId,
        flag: WindowFlag,
        enabled: bool,
    ) -> Result<(), DisplayError>;
    fn set_window_min_size(&mut self, window: WindowId, size: Vector2i)
        -> Result<(), DisplayError>;
    fn set_window_max_size(&mut self, window: WindowId, size: Vector2i)
        -> Result<(), DisplayError>;
    fn set_window_transient(
        &mut self,
        window: WindowId,
        parent: WindowId,
    ) -> Result<(), DisplayError>;
    fn set_window_current_screen(
        &mut self,
        window: WindowId,
        screen: i64,
    ) -> Result<(), DisplayError>;
    fn move_window_to_foreground(&mut self, window: WindowId) -> Result<(), DisplayError>;
    fn request_window_attention(&mut self, window: WindowId) -> Result<(), DisplayError>;
    fn set_window_attached_instance(
        &mut self,
        window: WindowId,
        instance: u64,
    ) -> Result<(), DisplayError>;
    fn window_at(&self, position: Vector2i) -> Option<WindowId>;
    fn native_handle(&self, window: WindowId, handle_type: i64) -> i64;

    fn clipboard(&self) -> String;
    fn clipboard_is_set(&self) -> bool;
    fn set_clipboard(&mut self, text: &str);
    fn primary_clipboard(&self) -> String;
    fn primary_clipboard_is_set(&self) -> bool;
    fn set_primary_clipboard(&mut self, text: &str);

    fn mouse_position(&self) -> Vector2i;
    fn mouse_mode(&self) -> MouseMode;
    fn set_mouse_mode(&mut self, mode: MouseMode) -> Result<(), DisplayError>;
    fn warp_mouse(&mut self, position: Vector2i) -> Result<(), DisplayError>;
    fn cursor_shape(&self) -> CursorShape;
    fn set_cursor_shape(&mut self, shape: CursorShape) -> Result<(), DisplayError>;

    fn process_events(&mut self) -> Vec<DisplayEvent>;

    /// Drains touch and gesture events. Desktop backends return an empty list.
    fn drain_mobile_input(&mut self) -> Vec<MobileInputEvent> {
        Vec::new()
    }

    /// Mobile lifecycle hook. Android implements this; desktop backends keep
    /// the default no-op.
    fn lifecycle(&mut self, _state: LifecycleState) {}

    fn ime_state(&self) -> ImeState {
        ImeState::default()
    }

    fn set_ime_state(&mut self, _window: WindowId, _state: ImeState) -> Result<(), DisplayError> {
        Err(DisplayError::Unsupported("IME"))
    }

    fn show_virtual_keyboard(
        &mut self,
        _window: WindowId,
        _request: VirtualKeyboardRequest,
    ) -> Result<(), DisplayError> {
        Err(DisplayError::Unsupported("virtual keyboard"))
    }

    fn hide_virtual_keyboard(&mut self) -> Result<(), DisplayError> {
        Err(DisplayError::Unsupported("virtual keyboard"))
    }

    fn virtual_keyboard_height(&self) -> i64 {
        0
    }
}
