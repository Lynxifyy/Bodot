//! `OS` and `Engine` singletons, mirroring `core/os/os.h` and
//! `core/config/engine.h` for the parts that do not need a window or a driver.

use crate::io::fs;
use crate::io::project::singleton_get;
use crate::string::GString;
use crate::variant::{Dictionary, Variant};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

/// Bodot's reported engine version. Project compatibility targets 4.8.
pub const VERSION_MAJOR: i64 = 4;
pub const VERSION_MINOR: i64 = 8;
pub const VERSION_PATCH: i64 = 0;
pub const VERSION_STATUS: &str = "stable";
pub const VERSION_HEX: i64 = 0x040800;
pub const VERSION_STRING: &str = "4.8.0-stable";
pub const VERSION_FULL_NAME: &str = "Bodot Engine 4.8.0-stable";

pub struct Engine {
    frames_drawn: AtomicU64,
    process_frames: AtomicU64,
    physics_frames: AtomicU64,
    target_fps: AtomicU32,
    max_fps: AtomicU32,
    time_scale: Mutex<f64>,
    in_physics_frame: AtomicBool,
    editor_hint: AtomicBool,
}

fn engine_cell() -> &'static Engine {
    static ENGINE: std::sync::OnceLock<Engine> = std::sync::OnceLock::new();
    ENGINE.get_or_init(|| Engine {
        frames_drawn: AtomicU64::new(0),
        process_frames: AtomicU64::new(0),
        physics_frames: AtomicU64::new(0),
        target_fps: AtomicU32::new(0),
        max_fps: AtomicU32::new(0),
        time_scale: Mutex::new(1.0),
        in_physics_frame: AtomicBool::new(false),
        editor_hint: AtomicBool::new(false),
    })
}

pub fn engine() -> &'static Engine {
    engine_cell()
}

impl Engine {
    /// `Engine.get_version_info()`.
    pub fn get_version_info(&self) -> Dictionary {
        let dict = Dictionary::new();
        let s = |v: &str| Variant::String(GString::from_utf8(v));
        dict.insert(s("major"), Variant::Int(VERSION_MAJOR));
        dict.insert(s("minor"), Variant::Int(VERSION_MINOR));
        dict.insert(s("patch"), Variant::Int(VERSION_PATCH));
        dict.insert(s("hex"), Variant::Int(VERSION_HEX));
        dict.insert(s("status"), s(VERSION_STATUS));
        dict.insert(s("build"), s("bodot"));
        dict.insert(s("hash"), s("bodot"));
        dict.insert(s("timestamp"), Variant::Int(0));
        dict.insert(s("string"), s(VERSION_STRING));
        dict
    }

    pub fn get_version_string(&self) -> String {
        VERSION_FULL_NAME.to_string()
    }

    pub fn get_frames_drawn(&self) -> u64 {
        self.frames_drawn.load(Ordering::SeqCst)
    }

    pub fn get_process_frames(&self) -> u64 {
        self.process_frames.load(Ordering::SeqCst)
    }

    pub fn get_physics_frames(&self) -> u64 {
        self.physics_frames.load(Ordering::SeqCst)
    }

    pub fn is_in_physics_frame(&self) -> bool {
        self.in_physics_frame.load(Ordering::SeqCst)
    }

    pub fn set_in_physics_frame(&self, value: bool) {
        self.in_physics_frame.store(value, Ordering::SeqCst);
    }

    pub fn is_editor_hint(&self) -> bool {
        self.editor_hint.load(Ordering::SeqCst)
    }

    pub fn set_editor_hint(&self, value: bool) {
        self.editor_hint.store(value, Ordering::SeqCst);
    }

    pub fn get_target_fps(&self) -> u32 {
        self.target_fps.load(Ordering::SeqCst)
    }

    pub fn set_target_fps(&self, fps: u32) {
        self.target_fps.store(fps, Ordering::SeqCst);
    }

    pub fn get_max_fps(&self) -> u32 {
        self.max_fps.load(Ordering::SeqCst)
    }

    pub fn set_max_fps(&self, fps: u32) {
        self.max_fps.store(fps, Ordering::SeqCst);
    }

    pub fn get_time_scale(&self) -> f64 {
        *self.time_scale.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_time_scale(&self, scale: f64) {
        *self.time_scale.lock().unwrap_or_else(|e| e.into_inner()) = scale.max(0.0);
    }

    pub fn get_physics_ticks_per_second(&self) -> i64 {
        singleton_get("physics/common/physics_ticks_per_second").as_int()
    }

    pub fn set_physics_ticks_per_second(&self, ticks: i64) {
        crate::io::project::singleton_set(
            "physics/common/physics_ticks_per_second",
            Variant::Int(ticks.max(1)),
        );
    }

    /// Advances the frame counters; the main loop calls this each iteration.
    pub fn on_frame(&self, physics: bool) {
        self.frames_drawn.fetch_add(1, Ordering::SeqCst);
        if physics {
            self.physics_frames.fetch_add(1, Ordering::SeqCst);
        } else {
            self.process_frames.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// `OS` singleton.
pub struct Os;

impl Os {
    pub fn get_name() -> &'static str {
        if cfg!(target_os = "linux") {
            "Linux"
        } else if cfg!(target_os = "windows") {
            "Windows"
        } else if cfg!(target_os = "macos") {
            "macOS"
        } else if cfg!(target_os = "android") {
            "Android"
        } else if cfg!(target_os = "ios") {
            "iOS"
        } else {
            "Unknown"
        }
    }

    pub fn get_distribution_name() -> &'static str {
        std::env::consts::OS
    }

    pub fn get_version() -> &'static str {
        "unknown"
    }

    pub fn get_processor_count() -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    }

    pub fn get_ticks_msec() -> u64 {
        crate::time::get_ticks_msec()
    }

    pub fn get_ticks_usec() -> u64 {
        crate::time::get_ticks_usec()
    }

    pub fn get_unix_time() -> f64 {
        crate::time::get_unix_time_from_system()
    }

    pub fn delay_msec(msec: u64) {
        std::thread::sleep(std::time::Duration::from_millis(msec));
    }

    pub fn delay_usec(usec: u64) {
        std::thread::sleep(std::time::Duration::from_micros(usec));
    }

    pub fn get_cmdline_args() -> Vec<String> {
        std::env::args().collect()
    }

    pub fn get_executable_path() -> String {
        std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn get_environment(variable: &str) -> String {
        std::env::var(variable).unwrap_or_default()
    }

    pub fn has_environment(variable: &str) -> bool {
        std::env::var_os(variable).is_some()
    }

    pub fn get_user_data_dir() -> String {
        fs::user_data_dir().to_string_lossy().into_owned()
    }

    pub fn get_data_dir() -> String {
        fs::project_dir().to_string_lossy().into_owned()
    }

    pub fn get_config_dir() -> String {
        dir_or("XDG_CONFIG_HOME", ".config")
    }

    pub fn get_cache_dir() -> String {
        dir_or("XDG_CACHE_HOME", ".cache")
    }

    pub fn get_temp_dir() -> String {
        std::env::temp_dir().to_string_lossy().into_owned()
    }

    pub fn get_locale() -> String {
        std::env::var("LANG")
            .unwrap_or_else(|_| "en".to_string())
            .split('.')
            .next()
            .unwrap_or("en")
            .to_string()
    }

    pub fn has_feature(feature: &str) -> bool {
        let feature = feature.to_ascii_lowercase();
        if feature == "bodot" {
            return true;
        }
        match feature.as_str() {
            "linux" => cfg!(target_os = "linux"),
            "windows" => cfg!(target_os = "windows"),
            "macos" => cfg!(target_os = "macos"),
            "android" => cfg!(target_os = "android"),
            "ios" => cfg!(target_os = "ios"),
            "web" => cfg!(target_arch = "wasm32"),
            "x86_64" => cfg!(target_arch = "x86_64"),
            "arm64" => cfg!(target_arch = "aarch64"),
            "debug" => cfg!(debug_assertions),
            "editor" => false,
            "single-window" => true,
            "vulkan" | "rendering_device" => false,
            "opengl3" => false,
            _ => false,
        }
    }

    pub fn get_static_memory_usage() -> u64 {
        crate::memory::global_budget().used()
    }
}

fn dir_or(env: &str, fallback: &str) -> String {
    match std::env::var(env) {
        Ok(value) if !value.is_empty() => value,
        _ => {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home)
                .join(fallback)
                .to_string_lossy()
                .into_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_info_matches_4_8() {
        let info = engine().get_version_info();
        assert_eq!(info.get(&Variant::String(GString::from_utf8("major"))), Some(Variant::Int(4)));
        assert_eq!(info.get(&Variant::String(GString::from_utf8("minor"))), Some(Variant::Int(8)));
        assert_eq!(info.get(&Variant::String(GString::from_utf8("patch"))), Some(Variant::Int(0)));
        assert_eq!(info.get(&Variant::String(GString::from_utf8("hex"))), Some(Variant::Int(0x040800)));
        assert_eq!(
            info.get(&Variant::String(GString::from_utf8("string"))),
            Some(Variant::String(GString::from_utf8("4.8.0-stable")))
        );
        assert_eq!(engine().get_version_string(), "Bodot Engine 4.8.0-stable");
    }

    #[test]
    fn frame_counters_and_settings() {
        let e = engine();
        let before = e.get_process_frames();
        e.on_frame(false);
        e.on_frame(true);
        assert_eq!(e.get_process_frames(), before + 1);
        assert!(e.get_physics_frames() >= 1);
        e.set_target_fps(120);
        assert_eq!(e.get_target_fps(), 120);
        e.set_time_scale(0.5);
        assert_eq!(e.get_time_scale(), 0.5);
        e.set_time_scale(-1.0);
        assert_eq!(e.get_time_scale(), 0.0);
        e.set_in_physics_frame(true);
        assert!(e.is_in_physics_frame());
        e.set_in_physics_frame(false);
        e.set_editor_hint(true);
        assert!(e.is_editor_hint());
        e.set_editor_hint(false);
    }

    #[test]
    fn physics_ticks_come_from_project_settings() {
        crate::io::project::replace_singleton(crate::io::project::ProjectSettings::new());
        assert_eq!(engine().get_physics_ticks_per_second(), 60);
        engine().set_physics_ticks_per_second(120);
        assert_eq!(engine().get_physics_ticks_per_second(), 120);
        engine().set_physics_ticks_per_second(0);
        assert_eq!(engine().get_physics_ticks_per_second(), 1);
    }

    #[test]
    fn os_reports_host_information() {
        assert!(!Os::get_name().is_empty());
        assert!(Os::get_processor_count() >= 1);
        assert!(!Os::get_cmdline_args().is_empty());
        assert!(Os::get_ticks_msec() > 0);
        assert!(Os::has_feature("bodot"));
        assert_eq!(Os::has_feature("linux"), cfg!(target_os = "linux"));
        assert!(!Os::get_temp_dir().is_empty());
        assert!(!Os::get_config_dir().is_empty());
        assert!(!Os::get_locale().is_empty());
    }

    #[test]
    fn delay_is_at_least_requested() {
        let start = Os::get_ticks_usec();
        Os::delay_msec(5);
        assert!(Os::get_ticks_usec() - start >= 4_000);
    }
}
