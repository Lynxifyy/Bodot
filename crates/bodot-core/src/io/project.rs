//! Project settings, mirroring `core/config/project_settings.*`.
//!
//! Reads `project.godot` and, when present, applies `project.bodot` overrides
//! (Bodot's native project file).

use super::config_file::ConfigFile;
use super::fs::{self, FileAccess, Mode};
use crate::error::{Error, Result};
use crate::string::GString;
use crate::variant::{Array, Dictionary, Variant};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub const PROJECT_GODOT: &str = "project.godot";
pub const PROJECT_BODOT: &str = "project.bodot";
pub const CONFIG_VERSION: i64 = 5;

pub struct ProjectSettings {
    settings: HashMap<String, Variant>,
    order: Vec<String>,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        let mut s = Self {
            settings: HashMap::new(),
            order: Vec::new(),
        };
        s.set("application/config/name", Variant::String(GString::from_utf8("Bodot Project")));
        s.set("application/config/features", Variant::PackedStringArray(crate::variant::PackedStringArray(vec![
            GString::from_utf8("4.8"),
        ])));
        s.set("application/run/main_scene", Variant::String(GString::from_utf8("")));
        s.set("application/config/icon", Variant::String(GString::from_utf8("res://icon.svg")));
        s.set("rendering/renderer/rendering_method", Variant::String(GString::from_utf8("forward_plus")));
        s.set("display/window/size/viewport_width", Variant::Int(1152));
        s.set("display/window/size/viewport_height", Variant::Int(648));
        s.set("physics/common/physics_ticks_per_second", Variant::Int(60));
        s.set("debug/settings/stdout/verbose_stdout", Variant::Bool(false));
        s.set("application/config/autoloads", Variant::Dictionary(Dictionary::new()));
        s.set("input", Variant::Dictionary(Dictionary::new()));
        s
    }
}

impl ProjectSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: &str, value: Variant) {
        if !self.settings.contains_key(key) {
            self.order.push(key.to_string());
        }
        self.settings.insert(key.to_string(), value);
    }

    pub fn get(&self, key: &str) -> Option<Variant> {
        self.settings.get(key).cloned()
    }

    pub fn has(&self, key: &str) -> bool {
        self.settings.contains_key(key)
    }

    pub fn erase(&mut self, key: &str) {
        self.settings.remove(key);
        self.order.retain(|k| k != key);
    }

    pub fn get_setting(&self, key: &str) -> Variant {
        self.get(key).unwrap_or(Variant::Nil)
    }

    pub fn get_setting_with_override(&self, key: &str) -> Variant {
        // Project overrides take precedence over engine defaults by design;
        // defaults are already stored here, so this is a direct lookup.
        self.get_setting(key)
    }

    pub fn property_list(&self) -> Vec<String> {
        self.order.clone()
    }

    /// Loads `project.godot` (and `project.bodot` overrides) from `dir`.
    pub fn load(dir: impl AsRef<std::path::Path>) -> Result<Self> {
        let dir = dir.as_ref();
        fs::set_project_dir(dir);
        let godot = dir.join(PROJECT_GODOT);
        let bodot = dir.join(PROJECT_BODOT);
        if !godot.is_file() && !bodot.is_file() {
            return Err(Error::FileNotFound);
        }
        let mut settings = Self::new();
        if godot.is_file() {
            settings.apply_config(&ConfigFile::load(&godot.to_string_lossy())?);
        }
        if bodot.is_file() {
            settings.apply_config(&ConfigFile::load(&bodot.to_string_lossy())?);
        }
        Ok(settings)
    }

    fn apply_config(&mut self, config: &ConfigFile) {
        for section in config.get_sections() {
            for key in config.get_section_keys(&section) {
                if let Some(value) = config.get_value(Some(&section), &key) {
                    self.set(&format!("{section}/{key}"), value);
                }
            }
        }
        // The `input` and `autoload` sections are dictionaries keyed by name.
        if config.has_section("input") {
            let mut dict = Dictionary::new();
            for key in config.get_section_keys("input") {
                if let Some(v) = config.get_value(Some("input"), &key) {
                    dict.insert(Variant::String(GString::from_utf8(&key)), v);
                }
            }
            self.set("input", Variant::Dictionary(dict));
        }
        if config.has_section("autoload") {
            let mut dict = Dictionary::new();
            for key in config.get_section_keys("autoload") {
                if let Some(v) = config.get_value(Some("autoload"), &key) {
                    dict.insert(Variant::String(GString::from_utf8(&key)), v);
                }
            }
            self.set("application/config/autoloads", Variant::Dictionary(dict));
        }
    }

    pub fn config_version(&self) -> i64 {
        self.get("config_version")
            .map(|v| v.as_int())
            .unwrap_or(CONFIG_VERSION)
    }

    pub fn project_name(&self) -> String {
        self.get_setting("application/config/name").as_string().to_string()
    }

    pub fn main_scene(&self) -> String {
        self.get_setting("application/run/main_scene").as_string().to_string()
    }

    pub fn autoloads(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Some(Variant::Dictionary(dict)) = self.get("application/config/autoloads") {
            for (k, v) in dict.entries() {
                out.push((k.as_string().to_string(), v.as_string().to_string()));
            }
        }
        out
    }

    /// Input actions and their event dictionaries (`input/<action>`).
    pub fn input_actions(&self) -> Vec<(String, Variant)> {
        match self.get("input") {
            Some(Variant::Dictionary(dict)) => dict
                .entries()
                .into_iter()
                .map(|(k, v)| (k.as_string().to_string(), v))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Writes `project.godot` in the same section layout Godot uses.
    pub fn save(&self, dir: impl AsRef<std::path::Path>) -> Result<()> {
        let dir = dir.as_ref();
        let mut config = ConfigFile::new();
        config.set_value(None, "config_version", Variant::Int(CONFIG_VERSION));
        for key in &self.order {
            if key == "input" || key == "application/config/autoloads" {
                continue;
            }
            if let Some(value) = self.settings.get(key) {
                let (section, name) = match key.split_once('/') {
                    Some((s, n)) => (s.to_string(), n.to_string()),
                    None => continue,
                };
                config.set_value(Some(section), &name, value.clone());
            }
        }
        if let Some(Variant::Dictionary(dict)) = self.get("input") {
            for (k, v) in dict.entries() {
                config.set_value(Some("input".to_string()), &k.as_string().to_string(), v);
            }
        }
        if let Some(Variant::Dictionary(dict)) = self.get("application/config/autoloads") {
            for (k, v) in dict.entries() {
                config.set_value(Some("autoload".to_string()), &k.as_string().to_string(), v);
            }
        }
        let path = dir.join(PROJECT_GODOT);
        let mut f = FileAccess::open(&path.to_string_lossy(), Mode::Write)?;
        f.store_string(&config.serialize());
        f.close();
        Ok(())
    }
}

fn global() -> &'static Mutex<ProjectSettings> {
    static SETTINGS: OnceLock<Mutex<ProjectSettings>> = OnceLock::new();
    SETTINGS.get_or_init(|| Mutex::new(ProjectSettings::new()))
}

pub fn singleton_get(key: &str) -> Variant {
    global().lock().unwrap_or_else(|e| e.into_inner()).get_setting(key)
}

pub fn singleton_set(key: &str, value: Variant) {
    global().lock().unwrap_or_else(|e| e.into_inner()).set(key, value);
}

pub fn singleton_has(key: &str) -> bool {
    global().lock().unwrap_or_else(|e| e.into_inner()).has(key)
}

pub fn replace_singleton(settings: ProjectSettings) {
    *global().lock().unwrap_or_else(|e| e.into_inner()) = settings;
}

pub fn with_singleton<R>(f: impl FnOnce(&ProjectSettings) -> R) -> R {
    f(&global().lock().unwrap_or_else(|e| e.into_inner()))
}

/// Returns the dictionary of input actions, as `InputMap` consumes it.
pub fn input_map() -> Dictionary {
    match singleton_get("input") {
        Variant::Dictionary(d) => d,
        _ => Dictionary::new(),
    }
}

pub fn array_setting(key: &str) -> Array {
    match singleton_get(key) {
        Variant::Array(a) => a,
        _ => Array::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bodot-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn loads_project_godot_with_defaults() {
        let _guard = crate::io::test_serial();
        let dir = temp_dir("load");
        std::fs::write(
            dir.join(PROJECT_GODOT),
            r#"; Engine configuration file.
config_version=5

[application]

config/name="My Game"
run/main_scene="res://main.tscn"
config/features=PackedStringArray("4.8", "Forward Plus")

[input]

jump={
"deadzone": 0.5,
"events": []
}
"#,
        )
        .unwrap();

        let settings = ProjectSettings::load(&dir).unwrap();
        assert_eq!(settings.project_name(), "My Game");
        assert_eq!(settings.main_scene(), "res://main.tscn");
        assert_eq!(settings.get_setting("display/window/size/viewport_width"), Variant::Int(1152));
        let actions = settings.input_actions();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].0, "jump");
    }

    #[test]
    fn bodot_overrides_project_godot() {
        let _guard = crate::io::test_serial();
        let dir = temp_dir("override");
        std::fs::write(
            dir.join(PROJECT_GODOT),
            "config_version=5\n\n[application]\n\nconfig/name=\"Old\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join(PROJECT_BODOT),
            "[application]\nconfig/name=\"Bodot Native\"\n",
        )
        .unwrap();
        let settings = ProjectSettings::load(&dir).unwrap();
        assert_eq!(settings.project_name(), "Bodot Native");
    }

    #[test]
    fn missing_project_reports_not_found() {
        let _guard = crate::io::test_serial();
        let dir = temp_dir("missing");
        assert!(matches!(ProjectSettings::load(&dir), Err(Error::FileNotFound)));
    }

    #[test]
    fn save_and_reload_roundtrip() {
        let _guard = crate::io::test_serial();
        let dir = temp_dir("save");
        let mut settings = ProjectSettings::new();
        settings.set("application/config/name", Variant::String(GString::from_utf8("Saved")));
        settings.set("display/window/size/viewport_width", Variant::Int(800));
        let mut autoloads = Dictionary::new();
        autoloads.insert(
            Variant::String(GString::from_utf8("Game")),
            Variant::String(GString::from_utf8("*res://game.gd")),
        );
        settings.set("application/config/autoloads", Variant::Dictionary(autoloads));
        settings.save(&dir).unwrap();

        let reloaded = ProjectSettings::load(&dir).unwrap();
        assert_eq!(reloaded.project_name(), "Saved");
        assert_eq!(reloaded.get_setting("display/window/size/viewport_width"), Variant::Int(800));
        assert_eq!(reloaded.autoloads(), vec![("Game".to_string(), "*res://game.gd".to_string())]);
    }

    #[test]
    fn singleton_accessors() {
        replace_singleton(ProjectSettings::new());
        singleton_set("application/config/name", Variant::String(GString::from_utf8("Singleton")));
        assert_eq!(singleton_get("application/config/name").as_string(), GString::from_utf8("Singleton"));
        assert!(singleton_has("application/config/name"));
        assert!(input_map().is_empty());
    }
}
