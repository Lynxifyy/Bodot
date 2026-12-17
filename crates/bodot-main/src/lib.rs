//! Bodot `main` layer: argument parsing and the headless main loop.

use bodot_core::engine::{VERSION_FULL_NAME, VERSION_STRING};
use bodot_core::error::{Error, Result};
use bodot_core::io::fs;
use bodot_core::io::project::ProjectSettings;
use bodot_scene::scene_tree::{create_scene_tree, should_quit, tick, SceneTreeState};
use bodot_scene::{change_scene, init_scene_classes};
use std::path::PathBuf;

/// Parsed command line (`main/main.cpp` argument subset implemented so far).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunConfig {
    pub path: Option<PathBuf>,
    pub headless: bool,
    pub scene: Option<String>,
    pub quit_after: Option<u64>,
    pub check_only: bool,
    pub version: bool,
    pub help: bool,
}

pub const HELP: &str = "\
Bodot Engine 4.8 (compatible with Godot 4.8)

Usage: bodot [options] [scene]

Options:
  --path <dir>        Project directory containing project.godot
  --headless          Run without a window (no renderer yet)
  --quit-after <n>    Quit after n process frames
  --check-only        Load and validate the main scene, then exit
  --version           Print engine version information
  --help              Show this help
";

/// Parses engine arguments. Unknown options are rejected, as upstream does.
pub fn parse_args(args: &[String]) -> std::result::Result<RunConfig, String> {
    let mut config = RunConfig::default();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--headless" => config.headless = true,
            "--check-only" => config.check_only = true,
            "--version" | "-v" => config.version = true,
            "--help" | "-h" | "--?" => config.help = true,
            "--path" | "-path" => {
                i += 1;
                let value = args.get(i).ok_or("--path requires a directory")?;
                config.path = Some(PathBuf::from(value));
            }
            "--quit-after" => {
                i += 1;
                let value = args.get(i).ok_or("--quit-after requires a frame count")?;
                config.quit_after = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| format!("invalid frame count '{value}'"))?,
                );
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option '{other}' (see --help)"));
            }
            scene => config.scene = Some(scene.to_string()),
        }
        i += 1;
    }
    Ok(config)
}

pub fn format_version() -> String {
    format!("{VERSION_FULL_NAME} (godot-compatible {VERSION_STRING})")
}

/// Resolves the main scene path from the project settings or the CLI.
pub fn main_scene(settings: &ProjectSettings, config: &RunConfig) -> Option<String> {
    if let Some(scene) = &config.scene {
        return Some(scene.clone());
    }
    match settings.get_setting("application/run/main_scene") {
        bodot_core::variant::Variant::String(path) if !path.is_empty() => Some(path.to_string()),
        _ => None,
    }
}

/// Runs the engine. Returns the process exit code.
pub fn run(config: &RunConfig) -> Result<i32> {
    if config.version {
        println!("{}", format_version());
        return Ok(0);
    }
    if config.help {
        print!("{HELP}");
        return Ok(0);
    }
    if let Some(dir) = &config.path {
        if !dir.is_dir() {
            eprintln!("bodot: project directory not found: {}", dir.display());
            return Ok(1);
        }
        fs::set_project_dir(dir);
    }
    let settings = ProjectSettings::load(fs::project_dir())?;
    init_scene_classes();
    let scene_path = match main_scene(&settings, config) {
        Some(path) => path,
        None => {
            eprintln!("bodot: no main scene (set application/run/main_scene or pass a scene path)");
            return Ok(1);
        }
    };
    let tree = create_scene_tree()?;
    {
        let mut tree_obj = tree.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(err) = change_scene(&mut tree_obj, &scene_path) {
            eprintln!("bodot: failed to load '{scene_path}': {err:?}");
            return Ok(1);
        }
        if config.check_only {
            println!("bodot: '{scene_path}' loaded successfully");
            return Ok(0);
        }
    }
    let frame_limit = config.quit_after;
    let mut frames = 0u64;
    loop {
        let (quit, paused) = {
            let mut tree_obj = tree.lock().unwrap_or_else(|e| e.into_inner());
            if !config.headless {
                // Windowing arrives with `bodot-platform`; the headless loop is
                // the same main loop without present/input steps.
            }
            tick(&mut tree_obj, 1.0 / 60.0, false)?;
            let state = tree_obj
                .state::<SceneTreeState>()
                .ok_or(Error::InvalidData)?;
            (should_quit(&tree_obj), state.paused)
        };
        let _ = paused;
        frames += 1;
        if quit || frame_limit.map(|limit| frames >= limit).unwrap_or(false) {
            break;
        }
    }
    let code = {
        let tree_obj = tree.lock().unwrap_or_else(|e| e.into_inner());
        bodot_scene::scene_tree::exit_code(&tree_obj)
    };
    Ok(code as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::io::fs::FileAccess;

    fn temp_project(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bodot-main-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn serial() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn parses_engine_arguments() {
        let args: Vec<String> = [
            "--headless",
            "--path",
            "/tmp/project",
            "--quit-after",
            "5",
            "res://main.tscn",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let config = parse_args(&args).unwrap();
        assert!(config.headless);
        assert_eq!(config.path, Some(PathBuf::from("/tmp/project")));
        assert_eq!(config.quit_after, Some(5));
        assert_eq!(config.scene.as_deref(), Some("res://main.tscn"));
        assert!(parse_args(&["--nope".to_string()]).is_err());
        assert!(parse_args(&["--quit-after".to_string()]).is_err());
        assert!(parse_args(&["--quit-after".to_string(), "x".to_string()]).is_err());
    }

    #[test]
    fn version_string_is_godot_compatible() {
        let text = format_version();
        assert!(text.contains("Bodot Engine"));
        assert!(text.contains("4.8.0-stable"));
    }

    #[test]
    fn runs_headless_for_requested_frames() {
        let _guard = serial();
        let dir = temp_project("run");
        fs::set_project_dir(&dir);
        let project = "[application]\n\nconfig/name=\"Test\"\nrun/main_scene=\"res://main.tscn\"\n";
        FileAccess::write_file("res://project.godot", project.as_bytes()).unwrap();
        let scene = "[gd_scene load_steps=2 format=3]\n\n[node name=\"Main\" type=\"Node\"]\n";
        FileAccess::write_file("res://main.tscn", scene.as_bytes()).unwrap();
        bodot_core::io::resource_loader::ResourceLoader::clear_cache();

        let config = RunConfig {
            path: Some(dir.clone()),
            headless: true,
            quit_after: Some(3),
            ..Default::default()
        };
        assert_eq!(run(&config).unwrap(), 0);
    }

    #[test]
    fn check_only_reports_missing_scene() {
        let _guard = serial();
        let dir = temp_project("missing");
        fs::set_project_dir(&dir);
        let project = "[application]\n\nconfig/name=\"Test\"\nrun/main_scene=\"res://nope.tscn\"\n";
        FileAccess::write_file("res://project.godot", project.as_bytes()).unwrap();
        bodot_core::io::resource_loader::ResourceLoader::clear_cache();
        let config = RunConfig {
            path: Some(dir),
            headless: true,
            check_only: true,
            ..Default::default()
        };
        assert_eq!(run(&config).unwrap(), 1);
    }

    #[test]
    fn check_only_loads_scene() {
        let _guard = serial();
        let dir = temp_project("check");
        fs::set_project_dir(&dir);
        let project = "[application]\n\nconfig/name=\"Test\"\nrun/main_scene=\"res://main.tscn\"\n";
        FileAccess::write_file("res://project.godot", project.as_bytes()).unwrap();
        let scene = "[gd_scene load_steps=2 format=3]\n\n[node name=\"Main\" type=\"Node\"]\n";
        FileAccess::write_file("res://main.tscn", scene.as_bytes()).unwrap();
        bodot_core::io::resource_loader::ResourceLoader::clear_cache();
        let config = RunConfig {
            path: Some(dir),
            headless: true,
            check_only: true,
            ..Default::default()
        };
        assert_eq!(run(&config).unwrap(), 0);
    }
}
