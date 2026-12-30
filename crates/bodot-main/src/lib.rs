//! Bodot `main` layer: argument parsing and the headless main loop.

use bodot_core::engine::{VERSION_FULL_NAME, VERSION_STRING};
use bodot_core::error::{Error, Result};
use bodot_core::io::fs;
use bodot_core::io::project::ProjectSettings;
use bodot_scene::scene_tree::{create_scene_tree, should_quit, tick, SceneTreeState};
use bodot_scene::{change_scene, init_scene_classes};
use bodot_servers::init_server_classes;
use std::path::PathBuf;

/// Parsed command line (`main/main.cpp` argument subset implemented so far).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunConfig {
    pub path: Option<PathBuf>,
    pub headless: bool,
    pub scene: Option<String>,
    pub quit_after: Option<u64>,
    pub check_only: bool,
    /// Render one frame of the main scene to a PNG and exit (`--render`).
    pub render: Option<String>,
    /// Parse a GDScript file and exit (`--parse-script`).
    pub parse_script: Option<PathBuf>,
    /// Parse and analyze a GDScript file, then exit (`--check-script`).
    pub check_script: Option<PathBuf>,
    /// Compile and run a GDScript file, then exit (`--run-script`).
    pub run_script: Option<PathBuf>,
    pub render_size: (i32, i32),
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
  --render <file>     Draw one frame of the main scene to a PNG and exit
  --render-size <WxH> Framebuffer size for --render (default 1152x648)
  --parse-script <f>  Parse a GDScript file and report syntax errors, then exit
  --check-script <f>  Parse and analyze a GDScript file, then exit
                      (with --path, resolves class_name from the project)
  --run-script <f>    Compile and run a GDScript file (calls _init and _ready)
  --version           Print engine version information
  --help              Show this help
";

/// Parses engine arguments. Unknown options are rejected, as upstream does.
pub fn parse_args(args: &[String]) -> std::result::Result<RunConfig, String> {
    let mut config = RunConfig {
        render_size: (1152, 648),
        ..RunConfig::default()
    };
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--headless" => config.headless = true,
            "--check-only" => config.check_only = true,
            "--render" => {
                i += 1;
                let value = args.get(i).ok_or("--render requires an output path")?;
                config.render = Some(value.clone());
            }
            "--parse-script" => {
                i += 1;
                let value = args.get(i).ok_or("--parse-script requires a file path")?;
                config.parse_script = Some(PathBuf::from(value));
            }
            "--check-script" => {
                i += 1;
                let value = args.get(i).ok_or("--check-script requires a file path")?;
                config.check_script = Some(PathBuf::from(value));
            }
            "--run-script" => {
                i += 1;
                let value = args.get(i).ok_or("--run-script requires a file path")?;
                config.run_script = Some(PathBuf::from(value));
            }
            "--render-size" => {
                i += 1;
                let value = args.get(i).ok_or("--render-size requires <WxH>")?;
                let (w, h) = value
                    .split_once('x')
                    .ok_or_else(|| format!("invalid render size '{value}' (expected WxH)"))?;
                let width = w
                    .parse::<i32>()
                    .map_err(|_| format!("invalid width '{w}'"))?;
                let height = h
                    .parse::<i32>()
                    .map_err(|_| format!("invalid height '{h}'"))?;
                if width <= 0 || height <= 0 {
                    return Err(format!("invalid render size '{value}'"));
                }
                config.render_size = (width, height);
            }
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

/// Canvas transform of the first enabled, current `Camera2D` under `root`, else
/// identity (upstream's default when no camera is active).
pub fn current_canvas_transform(
    root: &bodot_core::object::ObjectHandle,
) -> bodot_core::math::Transform2D {
    use bodot_core::object::ObjectId;
    let mut stack = vec![root.clone()];
    while let Some(handle) = stack.pop() {
        let (children, canvas) = {
            let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
            let children = object
                .node()
                .map(|node| node.children.clone())
                .unwrap_or_default();
            let is_camera = object
                .state::<bodot_scene::camera_2d::Camera2DState>()
                .map(|camera| camera.current && camera.enabled)
                .unwrap_or(false);
            let canvas = if is_camera {
                match object.call("get_canvas_transform", &[]) {
                    Ok(bodot_core::variant::Variant::Transform2D(transform)) => Some(transform),
                    _ => None,
                }
            } else {
                None
            };
            (children, canvas)
        };
        if let Some(transform) = canvas {
            return transform;
        }
        for child in children {
            if let Some(child) = bodot_core::object::ObjectDb::get(ObjectId::from_raw(child)) {
                stack.push(child);
            }
        }
    }
    bodot_core::math::Transform2D::IDENTITY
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
    if let Some(path) = &config.run_script {
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(err) => {
                eprintln!("bodot: cannot read '{}': {err}", path.display());
                return Ok(1);
            }
        };
        let (script, parse_errors) = bodot_modules::gdscript::parse(&source);
        if !parse_errors.is_empty() {
            for error in &parse_errors {
                eprintln!("{error}");
            }
            eprintln!(
                "bodot: {} parse error(s) in '{}'",
                parse_errors.len(),
                path.display()
            );
            return Ok(1);
        }
        init_scene_classes();
        init_server_classes();
        bodot_editor::init_editor_classes();
        let analysis = bodot_modules::gdscript::analyze(&script);
        for warning in &analysis.warnings {
            eprintln!("warning: {warning}");
        }
        if !analysis.errors.is_empty() {
            for error in &analysis.errors {
                eprintln!("{error}");
            }
            eprintln!(
                "bodot: {} analysis error(s) in '{}'",
                analysis.errors.len(),
                path.display()
            );
            return Ok(1);
        }
        let compiled = match bodot_modules::gdscript::compile(&script) {
            Ok(compiled) => std::sync::Arc::new(compiled),
            Err(errors) => {
                for error in &errors {
                    eprintln!("{error}");
                }
                eprintln!(
                    "bodot: {} compile error(s) in '{}'",
                    errors.len(),
                    path.display()
                );
                return Ok(1);
            }
        };
        let mut vm = bodot_modules::gdscript::Vm::with_echo();
        if let Some(root) = &config.path {
            vm.set_project_root(root.clone());
        }
        let instance = match vm.instantiate_on_node(compiled, "Main") {
            Ok(instance) => instance,
            Err(message) => {
                eprintln!("{message}");
                return Ok(1);
            }
        };
        if let Err(message) = vm.ready(&instance) {
            eprintln!("{message}");
            return Ok(1);
        }
        if let Some(frames) = config.quit_after {
            for _ in 0..frames {
                if let Err(message) = vm.process_all(1.0 / 60.0) {
                    eprintln!("{message}");
                    return Ok(1);
                }
                if let Err(message) = vm.physics_process_all(1.0 / 60.0) {
                    eprintln!("{message}");
                    return Ok(1);
                }
            }
        }
        if vm.is_pending(&instance) || vm.suspended_count() > 0 {
            eprintln!(
                "bodot: script suspended awaiting a signal ({} coroutine(s)); nothing left to resume it",
                vm.suspended_count()
            );
        }
        return Ok(0);
    }
    if let Some(path) = &config.check_script {
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(err) => {
                eprintln!("bodot: cannot read '{}': {err}", path.display());
                return Ok(1);
            }
        };
        let (script, parse_errors) = bodot_modules::gdscript::parse(&source);
        if !parse_errors.is_empty() {
            for error in &parse_errors {
                eprintln!("{error}");
            }
            eprintln!(
                "bodot: {} parse error(s) in '{}'",
                parse_errors.len(),
                path.display()
            );
            return Ok(1);
        }
        init_scene_classes();
        init_server_classes();
        bodot_editor::init_editor_classes();
        let cache = config
            .path
            .as_ref()
            .map(|dir| bodot_modules::gdscript::ClassCache::scan(dir))
            .unwrap_or_default();
        let analysis = bodot_modules::gdscript::analyze_with_class_cache(&script, &cache);
        for warning in &analysis.warnings {
            eprintln!("warning: {warning}");
        }
        if analysis.errors.is_empty() {
            println!(
                "bodot: '{}' checked successfully ({} member(s), {} expression(s) typed, {} class_name(s) cached, {} warning(s))",
                path.display(),
                analysis.members.len(),
                analysis.types.len(),
                cache.len(),
                analysis.warnings.len()
            );
            return Ok(0);
        }
        for error in &analysis.errors {
            eprintln!("{error}");
        }
        eprintln!(
            "bodot: {} analysis error(s) in '{}'",
            analysis.errors.len(),
            path.display()
        );
        return Ok(1);
    }
    if let Some(path) = &config.parse_script {
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(err) => {
                eprintln!("bodot: cannot read '{}': {err}", path.display());
                return Ok(1);
            }
        };
        let (script, errors) = bodot_modules::gdscript::parse(&source);
        if errors.is_empty() {
            println!(
                "bodot: '{}' parsed successfully ({} top-level member(s))",
                path.display(),
                script.class.members.len()
            );
            return Ok(0);
        }
        for error in &errors {
            eprintln!("{}", error);
        }
        eprintln!(
            "bodot: {} parse error(s) in '{}'",
            errors.len(),
            path.display()
        );
        return Ok(1);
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
    init_server_classes();
    bodot_editor::init_editor_classes();
    bodot_modules::gdscript::init_gdscript_classes();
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
        if let Some(output) = &config.render {
            let root = tree_obj
                .state::<SceneTreeState>()
                .and_then(|state| {
                    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(
                        state.current_scene,
                    ))
                })
                .ok_or(Error::InvalidData)?;
            let canvas = current_canvas_transform(&root);
            let (width, height) = config.render_size;
            let renderer =
                bodot_scene::canvas_renderer::render_tree(&root, canvas, (width, height));
            let image = bodot_core::io::image::make_image(
                width,
                height,
                bodot_core::io::image::ImageFormat::Rgba8,
            );
            if let Some(state) = image
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .state_mut::<bodot_core::io::image::ImageState>()
            {
                state.data = renderer.pixels.clone();
            }
            let saved = image.lock().unwrap_or_else(|e| e.into_inner()).call(
                "save_png",
                &[bodot_core::variant::Variant::String(output.as_str().into())],
            );
            match saved {
                Ok(_) => println!("bodot: rendered '{scene_path}' to {output}"),
                Err(err) => {
                    eprintln!("bodot: failed to write '{output}': {err}");
                    return Ok(1);
                }
            }
            return Ok(0);
        }
    }
    let mut vm = bodot_modules::gdscript::Vm::with_echo();
    if let Some(root) = &config.path {
        vm.set_project_root(root.clone());
    }
    if let bodot_core::variant::Variant::String(main_loop) =
        settings.get_setting("application/run/main_loop_type")
    {
        if !main_loop.is_empty() {
            if let Err(message) = vm.attach_main_loop_script(&tree, main_loop.as_str()) {
                eprintln!("{message}");
                return Ok(1);
            }
        }
    }
    let scene_root = {
        let tree_obj = tree.lock().unwrap_or_else(|e| e.into_inner());
        tree_obj.state::<SceneTreeState>().map(|state| state.root)
    };
    if let Some(root) = scene_root.and_then(|id| {
        bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
    }) {
        if let Err(message) = vm.attach_tree_scripts(&root) {
            eprintln!("{message}");
            return Ok(1);
        }
        if let Err(message) = vm.ready_all() {
            eprintln!("{message}");
            return Ok(1);
        }
    }
    let frame_limit = config.quit_after;
    let mut frames = 0u64;
    loop {
        if let Err(message) = vm.process_all(1.0 / 60.0) {
            eprintln!("{message}");
            return Ok(1);
        }
        if let Err(message) = vm.physics_process_all(1.0 / 60.0) {
            eprintln!("{message}");
            return Ok(1);
        }
        let mut quit = match vm.main_loop_process(&tree, 1.0 / 60.0) {
            Ok(Some(quit)) => quit,
            Ok(None) => false,
            Err(message) => {
                eprintln!("{message}");
                return Ok(1);
            }
        };
        let paused = {
            let mut tree_obj = tree.lock().unwrap_or_else(|e| e.into_inner());
            if !config.headless {
                // Windowing arrives with `bodot-platform`; the headless loop is
                // the same main loop without present/input steps.
            }
            tick(&mut tree_obj, 1.0 / 60.0, false)?;
            let state = tree_obj
                .state::<SceneTreeState>()
                .ok_or(Error::InvalidData)?;
            quit |= should_quit(&tree_obj);
            state.paused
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
    fn render_writes_a_png_of_the_requested_size() {
        let _guard = serial();
        let dir = temp_project("render");
        std::fs::write(
            dir.join("project.godot"),
            "[application]\n\nrun/main_scene=\"res://main.tscn\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.tscn"),
            "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Node2D\"]\n\n[node name=\"Camera\" type=\"Camera2D\" parent=\".\"]\n",
        )
        .unwrap();
        let output = dir.join("frame.png");
        let config = RunConfig {
            path: Some(dir.clone()),
            render: Some(output.to_string_lossy().to_string()),
            render_size: (64, 32),
            ..RunConfig::default()
        };
        assert_eq!(run(&config).unwrap(), 0);
        let png = std::fs::read(&output).unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(u32::from_be_bytes([png[16], png[17], png[18], png[19]]), 64);
        assert_eq!(u32::from_be_bytes([png[20], png[21], png[22], png[23]]), 32);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn runs_scripts_loaded_from_a_scene() {
        let _guard = serial();
        let dir = temp_project("scene-script");
        std::fs::write(
            dir.join("project.godot"),
            "[application]\n\nrun/main_scene=\"res://main.tscn\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.tscn"),
            "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1_main\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1_main\")\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.gd"),
            "extends Node\n\nvar ticks := 0\n\nfunc _ready() -> void:\n\tticks += 1\n\nfunc _process(delta: float) -> void:\n\tticks += 1\n",
        )
        .unwrap();
        fs::set_project_dir(&dir);
        let config = RunConfig {
            path: Some(dir.clone()),
            quit_after: Some(2),
            ..RunConfig::default()
        };
        assert_eq!(run(&config).unwrap(), 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    fn main_loop_project(name: &str, loop_source: &str) -> std::path::PathBuf {
        let dir = temp_project(name);
        std::fs::write(
            dir.join("project.godot"),
            "[application]\n\nrun/main_scene=\"res://main.tscn\"\nrun/main_loop_type=\"res://loop.gd\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.tscn"),
            "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node\"]\n",
        )
        .unwrap();
        std::fs::write(dir.join("loop.gd"), loop_source).unwrap();
        fs::set_project_dir(&dir);
        bodot_core::io::resource_loader::ResourceLoader::clear_cache();
        dir
    }

    #[test]
    fn custom_main_loop_drives_the_frame_loop() {
        let _guard = serial();
        let dir = main_loop_project(
            "main-loop",
            "extends SceneTree\n\nvar frames := 0\n\nfunc _process(delta: float) -> bool:\n\tframes += 1\n\treturn frames >= 2\n",
        );
        let config = RunConfig {
            path: Some(dir.clone()),
            headless: true,
            quit_after: Some(100),
            ..RunConfig::default()
        };
        assert_eq!(run(&config).unwrap(), 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn main_loop_script_errors_abort_the_run() {
        let _guard = serial();
        let dir = main_loop_project(
            "main-loop-error",
            "extends SceneTree\n\nfunc _process(delta: float) -> bool:\n\tmissing_method()\n\treturn false\n",
        );
        let config = RunConfig {
            path: Some(dir.clone()),
            headless: true,
            quit_after: Some(3),
            ..RunConfig::default()
        };
        assert_eq!(run(&config).unwrap(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_main_loop_script_is_reported() {
        let _guard = serial();
        let dir = temp_project("main-loop-missing");
        std::fs::write(
            dir.join("project.godot"),
            "[application]\n\nrun/main_scene=\"res://main.tscn\"\nrun/main_loop_type=\"res://nope.gd\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.tscn"),
            "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node\"]\n",
        )
        .unwrap();
        fs::set_project_dir(&dir);
        bodot_core::io::resource_loader::ResourceLoader::clear_cache();
        let config = RunConfig {
            path: Some(dir.clone()),
            headless: true,
            quit_after: Some(1),
            ..RunConfig::default()
        };
        assert_eq!(run(&config).unwrap(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn render_arguments_are_parsed() {
        let args: Vec<String> = ["--render", "/tmp/frame.png", "--render-size", "320x240"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let config = parse_args(&args).unwrap();
        assert_eq!(config.render.as_deref(), Some("/tmp/frame.png"));
        assert_eq!(config.render_size, (320, 240));
        assert!(parse_args(&["--render-size".to_string(), "320".to_string()]).is_err());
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
