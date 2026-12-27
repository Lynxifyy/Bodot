//! Android runtime core.
//!
//! Upstream reference:
//! `platform/android/display_server_android.{h,cpp}`,
//! `platform/android/os_android.{h,cpp}`,
//! `platform/android/android_input_handler.{h,cpp}` and
//! `platform/android/java/lib/src/main/java/org/godotengine/godot/Godot.kt`.
//!
//! The modules here deliberately avoid JNI types so lifecycle, input, insets
//! and pacing can be tested without a device. [`ffi`] is the only module that
//! touches the NDK.

pub mod display;
pub mod input;
pub mod insets;
pub mod lifecycle;
pub mod pacing;

#[cfg(target_os = "android")]
pub mod ffi;

pub use display::AndroidDisplayBackend;
pub use input::{GamepadState, HapticRequest, Haptics, MotionFrame, PointerSample, TouchInput};
pub use insets::{DisplayCutout, DisplayMetrics, DisplayRotation, EdgeInsets, WindowInsets};
pub use lifecycle::{
    AndroidLifecycle, LifecycleEffect, LifecycleError, LifecycleEvent, MemoryTrimLevel,
    NativeWindowHandle, Phase, SurfaceToken,
};
pub use pacing::{FramePacer, FramePolicy, PacingConfig, ThermalStatus};
