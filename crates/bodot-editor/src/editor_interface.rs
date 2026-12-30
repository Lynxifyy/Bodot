//! The `EditorInterface` surface exposed to editor plugins and GDScript.
//!
//! Upstream reference: `editor/editor_interface.{h,cpp}` and
//! `doc/classes/EditorInterface.xml`. Only methods with real editor state are
//! registered. The rest stay in `missing_methods`, where the parity manifest
//! can report them, instead of being stubbed to `Nil`.

use crate::inspector::InspectorModel;
use crate::layout::{DockId, EditorLayout, MainScreen};
use crate::play_session::PlaySession;
use crate::scene_session::{SceneId, SceneSession};
use crate::script_editor::ScriptEditor;
use crate::selection_history::EditorSelectionHistory;
use crate::EditorResult;
use bodot_core::error::Error;
use bodot_core::io::project::ProjectSettings;
use bodot_core::object::{
    class_db, named_method, register_class, ClassInfo, MethodFlags, Object, ObjectDb, ObjectId,
    PropertyDef, PropertyInfo,
};
use bodot_core::string::GString;
use bodot_core::variant::{Array, PackedStringArray, Variant, VariantType};
use bodot_modules::gdscript::init_gdscript_classes;
use bodot_scene::{init_scene_classes, load_scene};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The methods intentionally left absent. The parity manifest lists the same
/// names under `missing_methods`; this constant keeps the surface honest at
/// compile time and in tests.
pub const MISSING_METHODS: &[&str] = &[
    "add_root_node",
    "edit_script",
    "get_base_control",
    "get_command_palette",
    "get_dock_by_name",
    "get_editor_main_screen",
    "get_editor_paths",
    "get_editor_settings",
    "get_editor_theme",
    "get_editor_toaster",
    "get_editor_undo_redo",
    "get_editor_viewport_2d",
    "get_editor_viewport_3d",
    "get_file_system_dock",
    "get_inspector",
    "get_node_3d_rotate_snap",
    "get_node_3d_scale_snap",
    "get_node_3d_translate_snap",
    "get_resource_filesystem",
    "get_resource_previewer",
    "get_scene_paint_2d",
    "get_script_editor",
    "is_node_3d_snap_enabled",
    "make_mesh_previews",
    "popup_create_dialog",
    "popup_dialog",
    "popup_dialog_centered",
    "popup_dialog_centered_clamped",
    "popup_dialog_centered_ratio",
    "popup_method_selector",
    "popup_node_selector",
    "popup_property_selector",
    "popup_quick_open",
    "restart_editor",
    "select_file",
];

struct MethodSpec {
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    ret: VariantType,
}

const fn spec(
    name: &'static str,
    args: &'static [(&'static str, VariantType)],
    ret: VariantType,
) -> MethodSpec {
    MethodSpec { name, args, ret }
}

const METHODS: &[MethodSpec] = &[
    spec("close_scene", &[], VariantType::Int),
    spec(
        "edit_node",
        &[("node", VariantType::Object)],
        VariantType::Nil,
    ),
    spec(
        "edit_resource",
        &[("resource", VariantType::Object)],
        VariantType::Nil,
    ),
    spec("get_current_directory", &[], VariantType::String),
    spec("get_current_feature_profile", &[], VariantType::String),
    spec("get_current_path", &[], VariantType::String),
    spec("get_edited_scene_root", &[], VariantType::Object),
    spec("get_editor_language", &[], VariantType::String),
    spec("get_editor_scale", &[], VariantType::Float),
    spec("get_open_scene_roots", &[], VariantType::Array),
    spec("get_open_scenes", &[], VariantType::PackedStringArray),
    spec("get_playing_scene", &[], VariantType::String),
    spec("get_selection", &[], VariantType::Object),
    spec("get_selected_paths", &[], VariantType::PackedStringArray),
    spec("get_unsaved_scenes", &[], VariantType::PackedStringArray),
    spec(
        "inspect_object",
        &[
            ("object", VariantType::Object),
            ("for_property", VariantType::String),
            ("inspector_only", VariantType::Bool),
        ],
        VariantType::Nil,
    ),
    spec("is_exiting", &[], VariantType::Bool),
    spec("is_multi_window_enabled", &[], VariantType::Bool),
    spec(
        "is_object_edited",
        &[("object", VariantType::Object)],
        VariantType::Bool,
    ),
    spec(
        "is_plugin_enabled",
        &[("plugin", VariantType::String)],
        VariantType::Bool,
    ),
    spec("is_playing_scene", &[], VariantType::Bool),
    spec("mark_scene_as_unsaved", &[], VariantType::Nil),
    spec(
        "open_scene_from_path",
        &[
            ("scene_filepath", VariantType::String),
            ("set_inherited", VariantType::Bool),
        ],
        VariantType::Nil,
    ),
    spec("play_current_scene", &[], VariantType::Nil),
    spec(
        "play_custom_scene",
        &[("scene_filepath", VariantType::String)],
        VariantType::Nil,
    ),
    spec("play_main_scene", &[], VariantType::Nil),
    spec(
        "reload_scene_from_path",
        &[("scene_filepath", VariantType::String)],
        VariantType::Nil,
    ),
    spec("save_all_scenes", &[], VariantType::Nil),
    spec("save_scene", &[], VariantType::Int),
    spec(
        "save_scene_as",
        &[
            ("path", VariantType::String),
            ("with_preview", VariantType::Bool),
        ],
        VariantType::Nil,
    ),
    spec(
        "set_current_feature_profile",
        &[("profile_name", VariantType::String)],
        VariantType::Nil,
    ),
    spec(
        "set_main_screen_editor",
        &[("name", VariantType::String)],
        VariantType::Nil,
    ),
    spec(
        "set_object_edited",
        &[
            ("object", VariantType::Object),
            ("edited", VariantType::Bool),
        ],
        VariantType::Nil,
    ),
    spec(
        "set_plugin_enabled",
        &[
            ("plugin", VariantType::String),
            ("enabled", VariantType::Bool),
        ],
        VariantType::Nil,
    ),
    spec("stop_playing_scene", &[], VariantType::Nil),
];

fn default_args(name: &str) -> Vec<Variant> {
    match name {
        "open_scene_from_path" => vec![Variant::Bool(false)],
        "inspect_object" => vec![
            Variant::String(GString::from_utf8("")),
            Variant::Bool(false),
        ],
        "save_scene_as" => vec![Variant::Bool(true)],
        _ => Vec::new(),
    }
}

/// Typed editor state behind the `EditorInterface` singleton. The visual shell
/// renders `layout`, `session` and `inspector`; no widget tree is implied here.
pub struct EditorInterface {
    session: SceneSession,
    layout: EditorLayout,
    inspector: Option<InspectorModel>,
    inspected_property: Option<String>,
    plugins: BTreeSet<String>,
    edited_objects: BTreeSet<u64>,
    selection_history: EditorSelectionHistory,
    script_editor: ScriptEditor,
    play: PlaySession,
    project_dir: Option<PathBuf>,
    feature_profile: String,
    language: String,
    exiting: bool,
    distraction_free_mode: bool,
    movie_maker_enabled: bool,
}

impl Default for EditorInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorInterface {
    pub fn new() -> Self {
        Self::with_layout(EditorLayout::desktop(
            bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720),
            1.0,
        ))
    }

    pub fn with_layout(layout: EditorLayout) -> Self {
        Self {
            session: SceneSession::new(),
            layout,
            inspector: None,
            inspected_property: None,
            plugins: BTreeSet::new(),
            edited_objects: BTreeSet::new(),
            selection_history: EditorSelectionHistory::default(),
            script_editor: ScriptEditor::new(),
            play: PlaySession::new(),
            project_dir: None,
            feature_profile: String::new(),
            language: "en".to_string(),
            exiting: false,
            distraction_free_mode: false,
            movie_maker_enabled: false,
        }
    }

    pub fn session(&self) -> &SceneSession {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut SceneSession {
        &mut self.session
    }

    pub fn layout(&self) -> &EditorLayout {
        &self.layout
    }

    pub fn layout_mut(&mut self) -> &mut EditorLayout {
        &mut self.layout
    }

    pub fn script_editor(&self) -> &ScriptEditor {
        &self.script_editor
    }

    pub fn script_editor_mut(&mut self) -> &mut ScriptEditor {
        &mut self.script_editor
    }

    pub fn play_session(&self) -> &PlaySession {
        &self.play
    }

    pub fn play_session_mut(&mut self) -> &mut PlaySession {
        &mut self.play
    }

    pub fn project_dir(&self) -> Option<&Path> {
        self.project_dir.as_deref()
    }

    pub fn set_project_dir(&mut self, dir: impl Into<PathBuf>) {
        self.project_dir = Some(dir.into());
    }

    pub fn is_playing_scene(&self) -> bool {
        self.play.is_playing()
    }

    /// The `res://` path passed to the current playback session, or an empty
    /// string when nothing is playing.
    pub fn playing_scene(&self) -> &str {
        self.play.scene_path()
    }

    /// Runs a duplicate of the active scene. Unsaved editor changes are
    /// included because the copy is made from the live tree, not from disk.
    pub fn play_current_scene(&mut self) -> EditorResult<()> {
        self.play.stop();
        let root = self
            .session
            .active_root()
            .ok_or_else(|| "no active scene to play".to_string())?;
        let path = self.session.active_path().unwrap_or("").to_string();
        let project_dir = self.project_dir.clone().or_else(|| {
            (!path.is_empty() && !path.starts_with("res://"))
                .then(|| Path::new(&path).parent().map(Path::to_path_buf))
                .flatten()
        });
        self.play.play_root(&root, &path, project_dir)
    }

    /// Loads `application/run/main_scene` from the project and plays it.
    pub fn play_main_scene(&mut self) -> EditorResult<()> {
        self.play.stop();
        let dir = match self.project_dir.clone() {
            Some(dir) => dir,
            None => std::env::current_dir()
                .map_err(|error| format!("cannot determine the project directory: {error}"))?,
        };
        let settings = ProjectSettings::load(&dir).map_err(|error| {
            format!(
                "cannot load project.godot from {}: {error:?}",
                dir.display()
            )
        })?;
        let main = settings.main_scene();
        if main.is_empty() {
            return Err("project.godot has no application/run/main_scene".to_string());
        }
        self.project_dir = Some(dir);
        self.play_custom_scene(&main)
    }

    /// Loads and plays a scene path chosen by the user. `res://` paths use the
    /// current project directory; absolute paths infer it from the file.
    pub fn play_custom_scene(&mut self, path: &str) -> EditorResult<()> {
        self.play.stop();
        init_gdscript_classes();
        init_scene_classes();
        let project_dir = self.project_dir.clone().or_else(|| {
            (!path.starts_with("res://"))
                .then(|| Path::new(path).parent().map(Path::to_path_buf))
                .flatten()
        });
        let root =
            load_scene(path).map_err(|error| format!("cannot load scene {path}: {error:?}"))?;
        if let Some(dir) = project_dir.clone() {
            self.project_dir = Some(dir.clone());
        }
        self.play.play_root(&root, path, project_dir)
    }

    pub fn stop_playing_scene(&mut self) {
        self.play.stop();
    }

    /// Persists dock extents, ratios, visibility and the main screen through
    /// `ConfigFile`, matching the editor layout file Godot writes.
    pub fn save_layout(&self, path: &str) -> EditorResult<()> {
        crate::layout_config::save_layout(&self.layout, path)
            .map_err(|error| format!("failed to save editor layout: {error:?}"))
    }

    /// Loads a layout file into the current window geometry. Invalid values are
    /// clamped by the same paths as an interactive dock resize.
    pub fn load_layout(&mut self, path: &str) -> EditorResult<()> {
        crate::layout_config::load_layout(&mut self.layout, path)
            .map_err(|error| format!("failed to load editor layout: {error:?}"))
    }

    pub fn inspector(&self) -> Option<&InspectorModel> {
        self.inspector.as_ref()
    }

    pub fn inspected_property(&self) -> Option<&str> {
        self.inspected_property.as_deref()
    }

    pub fn open_scene(&mut self, path: &str) -> EditorResult<SceneId> {
        self.session.open_scene(path)
    }

    pub fn reload_scene(&mut self, path: &str) -> EditorResult<SceneId> {
        self.session.reload_scene(path)
    }

    pub fn inspect_object(&mut self, id: u64, property: Option<&str>) -> EditorResult<()> {
        self.inspect_object_inner(id, property, true)
    }

    fn inspect_object_inner(
        &mut self,
        id: u64,
        property: Option<&str>,
        record_history: bool,
    ) -> EditorResult<()> {
        let handle = ObjectDb::get(ObjectId::from_raw(id))
            .ok_or_else(|| format!("object {id} is no longer alive"))?;
        self.inspector = Some(InspectorModel::inspect(&handle)?);
        self.inspected_property = property.map(str::to_string);
        if record_history {
            self.selection_history.visit(id);
        }
        Ok(())
    }

    pub fn selection_history(&self) -> &EditorSelectionHistory {
        &self.selection_history
    }

    /// Moves to the previous inspected object. Dead objects are dropped from
    /// the history before navigating so the inspector never lands on a stale
    /// ID.
    pub fn history_back(&mut self) -> EditorResult<Option<u64>> {
        self.prune_history();
        let Some(id) = self.selection_history.back() else {
            return Ok(None);
        };
        self.inspect_object_inner(id, None, false)?;
        Ok(Some(id))
    }

    pub fn history_forward(&mut self) -> EditorResult<Option<u64>> {
        self.prune_history();
        let Some(id) = self.selection_history.forward() else {
            return Ok(None);
        };
        self.inspect_object_inner(id, None, false)?;
        Ok(Some(id))
    }

    fn prune_history(&mut self) {
        self.selection_history
            .retain_alive(|id| ObjectDb::get(ObjectId::from_raw(id)).is_some());
    }

    pub fn edit_node(&mut self, id: u64) -> EditorResult<()> {
        if !self.session.select(id) {
            return Err(format!("{id} is not a node"));
        }
        self.inspect_object(id, None)
    }

    pub fn edit_resource(&mut self, id: u64) -> EditorResult<()> {
        self.inspect_object(id, None)
    }

    pub fn selected_paths(&self) -> Vec<String> {
        self.session.selected_paths()
    }

    pub fn main_screen(&self) -> MainScreen {
        self.layout.main_screen
    }

    pub fn set_main_screen(&mut self, name: &str) -> EditorResult<()> {
        let screen =
            MainScreen::from_name(name).ok_or_else(|| format!("unknown main screen {name:?}"))?;
        self.layout.set_main_screen(screen);
        Ok(())
    }

    pub fn open_paths(&self) -> Vec<String> {
        self.session.open_paths()
    }

    pub fn unsaved_paths(&mut self) -> Vec<String> {
        self.session.unsaved_paths()
    }

    pub fn edited_scene_root(&self) -> Option<u64> {
        self.session.active_root().map(|root| {
            root.lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_instance_id()
                .get_id()
        })
    }

    pub fn set_object_edited(&mut self, id: u64, edited: bool) {
        if edited {
            self.edited_objects.insert(id);
        } else {
            self.edited_objects.remove(&id);
        }
    }

    pub fn is_object_edited(&self, id: u64) -> bool {
        self.edited_objects.contains(&id)
    }

    pub fn set_plugin_enabled(&mut self, plugin: &str, enabled: bool) {
        if enabled {
            self.plugins.insert(plugin.to_string());
        } else {
            self.plugins.remove(plugin);
        }
    }

    pub fn is_plugin_enabled(&self, plugin: &str) -> bool {
        self.plugins.contains(plugin)
    }

    pub fn feature_profile(&self) -> &str {
        &self.feature_profile
    }

    pub fn set_feature_profile(&mut self, profile: &str) {
        self.feature_profile = profile.to_string();
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn is_exiting(&self) -> bool {
        self.exiting
    }

    pub fn set_exiting(&mut self, exiting: bool) {
        self.exiting = exiting;
    }

    pub fn is_multi_window_enabled(&self) -> bool {
        false
    }

    pub fn distraction_free_mode(&self) -> bool {
        self.distraction_free_mode
    }

    pub fn set_distraction_free_mode(&mut self, enabled: bool) {
        self.distraction_free_mode = enabled;
    }

    pub fn movie_maker_enabled(&self) -> bool {
        self.movie_maker_enabled
    }

    pub fn set_movie_maker_enabled(&mut self, enabled: bool) {
        self.movie_maker_enabled = enabled;
    }

    pub fn missing_methods() -> &'static [&'static str] {
        MISSING_METHODS
    }

    pub fn dock(&self, id: DockId) -> Option<&crate::layout::DockSpec> {
        self.layout.dock(id)
    }
}

#[derive(Default)]
struct EditorInterfaceState {
    editor: EditorInterface,
}

fn state(object: &Object) -> Option<&EditorInterfaceState> {
    object.state::<EditorInterfaceState>()
}

fn state_mut(object: &mut Object) -> Option<&mut EditorInterfaceState> {
    object.state_mut::<EditorInterfaceState>()
}

fn arg_str(args: &[Variant], index: usize, default: &str) -> String {
    match args.get(index) {
        Some(Variant::String(value)) => value.to_string(),
        _ => default.to_string(),
    }
}

fn arg_bool(args: &[Variant], index: usize, default: bool) -> bool {
    match args.get(index) {
        Some(Variant::Bool(value)) => *value,
        _ => default,
    }
}

fn arg_object(args: &[Variant], index: usize) -> EditorResult<u64> {
    match args.get(index) {
        Some(Variant::Object(id)) if *id != 0 => Ok(*id),
        _ => Err("expected an Object argument".to_string()),
    }
}

fn string_array(values: impl IntoIterator<Item = String>) -> Variant {
    Variant::PackedStringArray(PackedStringArray(
        values
            .into_iter()
            .map(|value| GString::from_utf8(&value))
            .collect(),
    ))
}

fn dispatch(object: &mut Object, name: &str, args: &[Variant]) -> Result<Variant, String> {
    let editor = &mut state_mut(object)
        .ok_or_else(|| "EditorInterface state is missing".to_string())?
        .editor;
    Ok(match name {
        "close_scene" => Variant::Int(if editor.session.close_active().is_some() {
            Error::Ok as i64
        } else {
            Error::DoesNotExist as i64
        }),
        "edit_node" => {
            editor.edit_node(arg_object(args, 0)?)?;
            Variant::Nil
        }
        "edit_resource" => {
            editor.edit_resource(arg_object(args, 0)?)?;
            Variant::Nil
        }
        "get_current_directory" => Variant::String(GString::from_utf8(
            editor
                .session
                .active_path()
                .and_then(|path| Path::new(path).parent())
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default()
                .as_str(),
        )),
        "get_current_feature_profile" => {
            Variant::String(GString::from_utf8(editor.feature_profile()))
        }
        "get_current_path" => Variant::String(GString::from_utf8(
            editor.session.active_path().unwrap_or(""),
        )),
        "get_edited_scene_root" => Variant::Object(editor.edited_scene_root().unwrap_or(0)),
        "get_editor_language" => Variant::String(GString::from_utf8(editor.language())),
        "get_editor_scale" => Variant::Float(editor.layout.scale as f64),
        "get_open_scene_roots" => Variant::Array(Array::from_vec(
            editor
                .session
                .scenes()
                .iter()
                .map(|scene| {
                    Variant::Object(
                        scene
                            .root()
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .get_instance_id()
                            .get_id(),
                    )
                })
                .collect(),
        )),
        "get_open_scenes" => string_array(editor.open_paths()),
        "get_playing_scene" => Variant::String(GString::from_utf8(editor.playing_scene())),
        "get_selection" => Variant::Object(editor.session.selection().object_id()),
        "get_selected_paths" => string_array(editor.selected_paths()),
        "get_unsaved_scenes" => string_array(editor.unsaved_paths()),
        "inspect_object" => {
            let property = arg_str(args, 1, "");
            editor.inspect_object(
                arg_object(args, 0)?,
                if property.is_empty() {
                    None
                } else {
                    Some(property.as_str())
                },
            )?;
            Variant::Nil
        }
        "is_exiting" => Variant::Bool(editor.is_exiting()),
        "is_multi_window_enabled" => Variant::Bool(editor.is_multi_window_enabled()),
        "is_object_edited" => Variant::Bool(editor.is_object_edited(arg_object(args, 0)?)),
        "is_plugin_enabled" => Variant::Bool(editor.is_plugin_enabled(&arg_str(args, 0, ""))),
        "is_playing_scene" => Variant::Bool(editor.is_playing_scene()),
        "mark_scene_as_unsaved" => {
            if let Some(history) = editor.session.active_history() {
                editor.session.undo_manager_mut().mark_unsaved(history);
            }
            Variant::Nil
        }
        "open_scene_from_path" => {
            editor.open_scene(&arg_str(args, 0, ""))?;
            Variant::Nil
        }
        "play_current_scene" => {
            editor.play_current_scene()?;
            Variant::Nil
        }
        "play_custom_scene" => {
            editor.play_custom_scene(&arg_str(args, 0, ""))?;
            Variant::Nil
        }
        "play_main_scene" => {
            editor.play_main_scene()?;
            Variant::Nil
        }
        "reload_scene_from_path" => {
            editor.reload_scene(&arg_str(args, 0, ""))?;
            Variant::Nil
        }
        "save_all_scenes" => {
            editor.session.save_all()?;
            Variant::Nil
        }
        "save_scene" => Variant::Int(match editor.session.save_active() {
            Ok(()) => Error::Ok as i64,
            Err(_) => Error::CantCreate as i64,
        }),
        "save_scene_as" => {
            editor.session.save_active_as(&arg_str(args, 0, ""))?;
            Variant::Nil
        }
        "set_current_feature_profile" => {
            editor.set_feature_profile(&arg_str(args, 0, ""));
            Variant::Nil
        }
        "set_main_screen_editor" => {
            editor.set_main_screen(&arg_str(args, 0, ""))?;
            Variant::Nil
        }
        "set_object_edited" => {
            editor.set_object_edited(arg_object(args, 0)?, arg_bool(args, 1, false));
            Variant::Nil
        }
        "set_plugin_enabled" => {
            editor.set_plugin_enabled(&arg_str(args, 0, ""), arg_bool(args, 1, false));
            Variant::Nil
        }
        "stop_playing_scene" => {
            editor.stop_playing_scene();
            Variant::Nil
        }
        other => return Err(format!("EditorInterface has no method '{other}'")),
    })
}

fn get_distraction_free_mode(object: &Object) -> Variant {
    Variant::Bool(
        state(object)
            .map(|state| state.editor.distraction_free_mode())
            .unwrap_or(false),
    )
}

fn set_distraction_free_mode(object: &mut Object, value: Variant) {
    if let Some(state) = state_mut(object) {
        state.editor.set_distraction_free_mode(value.as_bool());
    }
}

fn get_movie_maker_enabled(object: &Object) -> Variant {
    Variant::Bool(
        state(object)
            .map(|state| state.editor.movie_maker_enabled())
            .unwrap_or(false),
    )
}

fn set_movie_maker_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = state_mut(object) {
        state.editor.set_movie_maker_enabled(value.as_bool());
    }
}

fn class_info() -> ClassInfo {
    let mut info = ClassInfo::new("EditorInterface", Some("Object"))
        .constructor(|| Box::new(EditorInterfaceState::default()))
        .property(PropertyDef {
            info: PropertyInfo::new("distraction_free_mode", VariantType::Bool),
            getter: Some(get_distraction_free_mode),
            setter: Some(set_distraction_free_mode),
            default: Some(Variant::Bool(false)),
        })
        .property(PropertyDef {
            info: PropertyInfo::new("movie_maker_enabled", VariantType::Bool),
            getter: Some(get_movie_maker_enabled),
            setter: Some(set_movie_maker_enabled),
            default: Some(Variant::Bool(false)),
        });
    for spec in METHODS {
        info = info.method(named_method(
            spec.name,
            spec.args,
            &default_args(spec.name),
            spec.ret,
            MethodFlags(MethodFlags::NORMAL),
            dispatch,
        ));
    }
    info
}

/// Registers the editor classes after the scene layer. Idempotent.
pub fn init_editor_classes() {
    bodot_scene::init_scene_classes();
    crate::editor_selection::init_editor_selection_class();
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        register_class(class_info()).ok();
    });
}

/// `EditorInterface` is not exposed as a scene class until this is called.
pub fn editor_class_registered() -> bool {
    class_db().class_exists("EditorInterface")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_session::node_path;
    use bodot_modules::gdscript::new_gdscript;
    use bodot_scene::node::make_node;

    #[test]
    fn typed_surface_tracks_scene_selection_and_missing_methods() {
        let _guard = crate::test_serial();
        init_editor_classes();
        let mut editor = EditorInterface::new();
        let root = make_node("Node2D", "Root").unwrap();
        let child = make_node("Node2D", "Child").unwrap();
        let child_id = child.lock().unwrap().get_instance_id().get_id();
        assert!(
            editor.session.select(child_id)
                || editor
                    .session
                    .select(root.lock().unwrap().get_instance_id().get_id())
        );
        editor.edit_node(child_id).unwrap();
        assert_eq!(editor.inspector().unwrap().class_name(), "Node2D");
        assert_eq!(editor.selected_paths(), vec!["/Child".to_string()]);
        assert_eq!(editor.main_screen(), MainScreen::View2D);
        editor.set_main_screen("Script").unwrap();
        assert_eq!(editor.main_screen(), MainScreen::Script);
        assert!(!EditorInterface::missing_methods().contains(&"get_selection"));
        assert!(!EditorInterface::missing_methods().contains(&"get_edited_scene_root"));
        assert!(editor.set_main_screen("Nope").is_err());
    }

    #[test]
    fn inspected_objects_navigate_back_and_forward() {
        let _guard = crate::test_serial();
        init_editor_classes();
        let mut editor = EditorInterface::new();
        let root = make_node("Node2D", "Root").unwrap();
        let child = make_node("Node2D", "Child").unwrap();
        let root_id = root.lock().unwrap().get_instance_id().get_id();
        let child_id = child.lock().unwrap().get_instance_id().get_id();
        editor.inspect_object(root_id, None).unwrap();
        editor.inspect_object(child_id, None).unwrap();
        assert_eq!(editor.selection_history().len(), 2);
        assert_eq!(editor.history_back().unwrap(), Some(root_id));
        assert_eq!(editor.inspector().unwrap().object_id(), root_id);
        assert_eq!(editor.history_back().unwrap(), None);
        assert_eq!(editor.history_forward().unwrap(), Some(child_id));
        assert_eq!(editor.inspector().unwrap().object_id(), child_id);
        assert_eq!(editor.history_forward().unwrap(), None);
    }

    #[test]
    fn classdb_surface_dispatches_real_state_and_rejects_absent_methods() {
        let _guard = crate::test_serial();
        init_editor_classes();
        let handle = class_db().instantiate("EditorInterface").unwrap();
        let mut object = handle.lock().unwrap();
        assert_eq!(
            object.call("get_editor_scale", &[]).unwrap(),
            Variant::Float(1.0)
        );
        object
            .call(
                "set_main_screen_editor",
                &[Variant::String(GString::from_utf8("3D"))],
            )
            .unwrap();
        object
            .call(
                "set_current_feature_profile",
                &[Variant::String(GString::from_utf8("mobile"))],
            )
            .unwrap();
        assert_eq!(
            object.call("get_current_feature_profile", &[]).unwrap(),
            Variant::String(GString::from_utf8("mobile"))
        );
        assert_eq!(object.get("distraction_free_mode"), Variant::Bool(false));
        object.set("distraction_free_mode", Variant::Bool(true));
        assert_eq!(object.get("distraction_free_mode"), Variant::Bool(true));
        let Variant::Object(selection) = object.call("get_selection", &[]).unwrap() else {
            panic!("expected an EditorSelection object");
        };
        assert!(ObjectDb::get(ObjectId::from_raw(selection)).is_some());
        assert_eq!(
            object.call("is_playing_scene", &[]).unwrap(),
            Variant::Bool(false)
        );
        assert_eq!(
            object.call("get_playing_scene", &[]).unwrap(),
            Variant::String(GString::default())
        );
        assert!(object.call("play_current_scene", &[]).is_err());
        object.call("stop_playing_scene", &[]).unwrap();
        assert!(object.call("play_main_scene", &[]).is_err());
        assert!(!EditorInterface::missing_methods().contains(&"get_playing_scene"));
        assert!(!EditorInterface::missing_methods().contains(&"play_custom_scene"));
        assert!(!EditorInterface::missing_methods().contains(&"stop_playing_scene"));
    }

    #[test]
    fn open_scene_surface_reports_root_and_paths() {
        let _guard = crate::test_serial();
        init_editor_classes();
        let dir =
            std::env::temp_dir().join(format!("bodot-editor-interface-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("main.tscn");
        let path_text = path.to_string_lossy().to_string();
        let mut editor = EditorInterface::new();
        editor
            .session_mut()
            .create_scene(Some(&path_text), "Node2D", "Root")
            .unwrap();
        editor.session_mut().save_active().unwrap();
        let root_id = editor.edited_scene_root().unwrap();
        let handle = class_db().instantiate("EditorInterface").unwrap();
        {
            let mut object = handle.lock().unwrap();
            object
                .call(
                    "open_scene_from_path",
                    &[Variant::String(GString::from_utf8(&path_text))],
                )
                .unwrap();
            let Variant::Array(roots) = object.call("get_open_scene_roots", &[]).unwrap() else {
                panic!("expected Array");
            };
            assert_eq!(roots.size(), 1);
            let Variant::PackedStringArray(paths) = object.call("get_open_scenes", &[]).unwrap()
            else {
                panic!("expected PackedStringArray");
            };
            assert_eq!(paths.as_slice()[0].to_string(), path_text);
            assert_eq!(
                object.call("get_current_path", &[]).unwrap(),
                Variant::String(GString::from_utf8(&path_text))
            );
            assert_eq!(
                object.call("get_current_directory", &[]).unwrap(),
                Variant::String(GString::from_utf8(&dir.to_string_lossy()))
            );
        }
        let _ = node_path(root_id);
        std::fs::remove_file(&path).ok();
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn play_current_scene_runs_a_duplicate_of_the_live_editor_tree() {
        let _guard = crate::test_serial();
        init_editor_classes();
        let dir =
            std::env::temp_dir().join(format!("bodot-editor-play-current-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("main.tscn");
        let mut editor = EditorInterface::new();
        editor.set_project_dir(&dir);
        editor
            .session_mut()
            .create_scene(Some(&path.to_string_lossy()), "Node2D", "Root")
            .unwrap();
        let root_id = editor.edited_scene_root().unwrap();
        let child = editor
            .session_mut()
            .add_child(root_id, "Node2D", "Player")
            .unwrap();
        let script = new_gdscript(
            "extends Node2D\n\
             var ticks := 0\n\
             func _ready():\n\
             \tprint(\"played\")\n\
             func _process(delta):\n\
             \tticks += 1\n\
             \trotation += 0.1\n",
            "res://player.gd",
        )
        .unwrap();
        child
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .set_script(Some(script));
        let child_id = child.lock().unwrap().get_instance_id().get_id();

        editor.play_current_scene().unwrap();
        assert!(editor.is_playing_scene());
        assert_eq!(editor.play_session().output(), &["played".to_string()]);
        editor.play_session_mut().tick(1.0 / 60.0).unwrap();
        let play_root = editor.play_session().root().unwrap().clone();
        let play_child = {
            let play_object = play_root.lock().unwrap();
            ObjectDb::get(ObjectId::from_raw(play_object.node().unwrap().children[0])).unwrap()
        };
        assert_eq!(
            editor
                .play_session_mut()
                .member_for_node(&play_child, "ticks"),
            Some(Variant::Int(1))
        );
        assert_eq!(
            ObjectDb::get(ObjectId::from_raw(child_id))
                .unwrap()
                .lock()
                .unwrap()
                .get("rotation"),
            Variant::Float(0.0)
        );

        editor.stop_playing_scene();
        assert!(!editor.is_playing_scene());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn play_main_scene_loads_the_project_setting_and_dispatches_ready() {
        let _guard = crate::test_serial();
        init_editor_classes();
        let dir =
            std::env::temp_dir().join(format!("bodot-editor-play-main-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("project.godot"),
            "config_version=5\n\n[application]\n\nrun/main_scene=\"res://main.tscn\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.gd"),
            "extends Node2D\nfunc _ready():\n\tprint(\"main-ready\")\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.tscn"),
            "[gd_scene load_steps=2 format=3]\n\n\
             [ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1_main\"]\n\n\
             [node name=\"Main\" type=\"Node2D\"]\n\
             script = ExtResource(\"1_main\")\n",
        )
        .unwrap();

        let mut editor = EditorInterface::new();
        editor.set_project_dir(&dir);
        editor.play_main_scene().unwrap();
        assert!(editor.is_playing_scene());
        assert_eq!(editor.play_session().output(), &["main-ready".to_string()]);
        assert_eq!(editor.play_session().scene_path(), "res://main.tscn");
        assert_eq!(editor.playing_scene(), "res://main.tscn");

        editor.stop_playing_scene();
        assert!(!editor.is_playing_scene());
        editor
            .play_custom_scene(&dir.join("main.tscn").to_string_lossy())
            .unwrap();
        assert_eq!(editor.play_session().output(), &["main-ready".to_string()]);
        assert_eq!(
            editor.playing_scene(),
            dir.join("main.tscn").to_string_lossy()
        );
        editor.stop_playing_scene();
        std::fs::remove_dir_all(&dir).ok();
    }
}
