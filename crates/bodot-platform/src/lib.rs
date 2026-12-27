//! Bodot platform layer.
//!
//! Desktop shells are thin; Android owns lifecycle, touch and surface state
//! that cannot live in the platform-neutral display server. The Android core
//! is testable on every host, and only the NDK pointer boundary is gated behind
//! `target_os = "android"`.

pub mod android;
