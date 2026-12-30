//! Isolated scene playback for the editor.
//!
//! Upstream reference: `editor/run/editor_run_bar.cpp` (`play_main_scene`,
//! `play_current_scene`, `stop_playing`) and `editor/editor_interface.cpp`.
//! Godot launches the project in a separate process, so runtime mutations can
//! never touch the edited scene. Bodot keeps playback in-process but duplicates
//! the scene subtree first and gives the copy its own `Vm`; the editor's open
//! `SceneSession` remains the untouched authoring tree.

use crate::EditorResult;
use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use bodot_core::variant::Variant;
use bodot_modules::gdscript::{init_gdscript_classes, Vm};
use bodot_scene::node::{
    DUPLICATE_GROUPS, DUPLICATE_SCRIPTS, DUPLICATE_SIGNALS, DUPLICATE_USE_INSTANTIATION,
};
use std::path::PathBuf;

const PLAY_DUPLICATE_FLAGS: i64 =
    DUPLICATE_SIGNALS | DUPLICATE_GROUPS | DUPLICATE_SCRIPTS | DUPLICATE_USE_INSTANTIATION;

/// A running copy of one scene. `root` is the duplicate, never the editor's
/// node, and `vm` owns every script instance attached to that duplicate.
pub struct PlaySession {
    root: Option<ObjectHandle>,
    vm: Vm,
    scene_path: String,
}

impl Default for PlaySession {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaySession {
    pub fn new() -> Self {
        Self {
            root: None,
            vm: Vm::new(),
            scene_path: String::new(),
        }
    }

    pub fn is_playing(&self) -> bool {
        self.root.is_some()
    }

    pub fn root(&self) -> Option<&ObjectHandle> {
        self.root.as_ref()
    }

    pub fn scene_path(&self) -> &str {
        &self.scene_path
    }

    pub fn vm(&self) -> &Vm {
        &self.vm
    }

    pub fn vm_mut(&mut self) -> &mut Vm {
        &mut self.vm
    }

    pub fn output(&self) -> &[String] {
        self.vm.output()
    }

    pub fn take_output(&mut self) -> Vec<String> {
        self.vm.take_output()
    }

    /// Duplicates `editor_root`, attaches scripts to the copy, and dispatches
    /// `_ready` children-first. The caller keeps ownership of `editor_root`.
    pub fn play_root(
        &mut self,
        editor_root: &ObjectHandle,
        scene_path: &str,
        project_dir: Option<PathBuf>,
    ) -> EditorResult<()> {
        self.stop();
        init_gdscript_classes();

        let duplicate = editor_root
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .call("duplicate", &[Variant::Int(PLAY_DUPLICATE_FLAGS)])
            .map_err(|error| format!("cannot duplicate scene for playback: {error}"))?;
        let Variant::Object(id) = duplicate else {
            return Err("scene duplicate did not return an Object".to_string());
        };
        let root = ObjectDb::get(ObjectId::from_raw(id))
            .ok_or_else(|| "scene duplicate is no longer alive".to_string())?;

        let mut vm = Vm::new();
        if let Some(dir) = project_dir {
            vm.set_project_root(dir);
        }
        vm.attach_tree_scripts(&root)
            .map_err(|error| format!("cannot attach scene scripts: {error}"))?;
        vm.ready_all()
            .map_err(|error| format!("scene _ready failed: {error}"))?;

        self.root = Some(root);
        self.vm = vm;
        self.scene_path = scene_path.to_string();
        Ok(())
    }

    /// Runs one `_process` frame. Returns the number of scripts that received
    /// the callback.
    pub fn tick(&mut self, delta: f64) -> EditorResult<usize> {
        if !self.is_playing() {
            return Err("no scene is playing".to_string());
        }
        self.vm
            .process_all(delta)
            .map_err(|error| format!("scene _process failed: {error}"))
    }

    /// Runs one `_physics_process` frame.
    pub fn physics_tick(&mut self, delta: f64) -> EditorResult<usize> {
        if !self.is_playing() {
            return Err("no scene is playing".to_string());
        }
        self.vm
            .physics_process_all(delta)
            .map_err(|error| format!("scene _physics_process failed: {error}"))
    }

    /// Reads a member from the script instance attached to `node` in the
    /// playback copy. The editor's own node is never passed here.
    pub fn member_for_node(&mut self, node: &ObjectHandle, name: &str) -> Option<Variant> {
        let id = self.vm.script_object_id(node)?;
        self.vm.member(&Variant::Object(id), name)
    }

    pub fn script_object_id(&mut self, node: &ObjectHandle) -> Option<u64> {
        self.vm.script_object_id(node)
    }

    /// Stops playback and drops the duplicate plus every script instance. The
    /// editor's open scene is not touched.
    pub fn stop(&mut self) {
        self.root = None;
        self.vm = Vm::new();
        self.scene_path.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_modules::gdscript::new_gdscript;
    use bodot_scene::init_scene_classes;
    use bodot_scene::node::make_node;

    fn id(handle: &ObjectHandle) -> u64 {
        handle
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get_instance_id()
            .get_id()
    }

    fn rotation(handle: &ObjectHandle) -> f64 {
        match handle
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get("rotation")
        {
            Variant::Float(rotation) => rotation,
            other => panic!("expected float rotation, got {other:?}"),
        }
    }

    #[test]
    fn playback_runs_on_a_copy_and_leaves_the_editor_tree_untouched() {
        init_scene_classes();
        let root = make_node("Node2D", "Root").unwrap();
        let child = make_node("Node2D", "Player").unwrap();
        {
            let script = new_gdscript(
                "extends Node2D\n\
                 var ticks := 0\n\
                 func _ready():\n\
                 \tprint(\"ready\")\n\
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
            let mut root_object = root.lock().unwrap_or_else(|error| error.into_inner());
            bodot_scene::node::attach_child(&mut root_object, &child).unwrap();
        }
        assert_eq!(rotation(&child), 0.0);

        let mut play = PlaySession::new();
        play.play_root(&root, "res://main.tscn", None).unwrap();
        assert!(play.is_playing());
        assert_eq!(play.output(), &["ready".to_string()]);
        assert_eq!(play.tick(1.0 / 60.0).unwrap(), 1);

        let play_root = play.root().unwrap().clone();
        let play_child = bodot_core::object::ObjectDb::get(ObjectId::from_raw({
            let root_object = play_root.lock().unwrap_or_else(|error| error.into_inner());
            root_object.node().unwrap().children[0]
        }))
        .unwrap();
        assert!(
            (rotation(&play_child) - 0.1).abs() < 1e-6,
            "playback rotation was {}",
            rotation(&play_child)
        );
        assert_eq!(rotation(&child), 0.0);
        assert_eq!(
            play.member_for_node(&play_child, "ticks"),
            Some(Variant::Int(1))
        );

        play.stop();
        assert!(!play.is_playing());
        assert!(play.root().is_none());
        assert!(play.output().is_empty());
        assert!(id(&child) != 0);
    }

    #[test]
    fn tick_without_playback_is_an_error() {
        let mut play = PlaySession::new();
        assert!(play.tick(1.0).is_err());
        assert!(play.physics_tick(1.0).is_err());
    }
}
