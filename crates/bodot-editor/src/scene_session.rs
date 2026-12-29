//! Open scenes, active selection and scene-tree mutations.
//!
//! Upstream reference: `editor/editor_data.{h,cpp}` (`EditedScene`) and
//! `editor/docks/scene_tree_dock.{h,cpp}`. Saving and loading go through the
//! real `.tscn` resource path from `bodot-scene`; the session only owns editor
//! state and undo history.

use crate::undo_redo::{
    AddNode, EditorUndoRedoManager, HistoryId, RemoveNode, RenameNode, ReparentNode,
};
use crate::EditorResult;
use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use bodot_scene::node::make_node;
use bodot_scene::{init_scene_classes, load_scene, save_scene, set_scene_owner};

pub type SceneId = i32;

#[derive(Clone)]
pub struct OpenScene {
    id: SceneId,
    path: String,
    root: ObjectHandle,
}

impl OpenScene {
    pub fn id(&self) -> SceneId {
        self.id
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn root(&self) -> &ObjectHandle {
        &self.root
    }
}

/// The editor's open-scene list. Each scene owns an undo history with the same
/// id, matching `EditorData::EditedScene::history_id` upstream.
pub struct SceneSession {
    scenes: Vec<OpenScene>,
    active: Option<SceneId>,
    next_id: SceneId,
    undo: EditorUndoRedoManager,
    selected: Option<u64>,
}

impl Default for SceneSession {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneSession {
    pub fn new() -> Self {
        Self {
            scenes: Vec::new(),
            active: None,
            next_id: 1,
            undo: EditorUndoRedoManager::new(),
            selected: None,
        }
    }

    pub fn scenes(&self) -> &[OpenScene] {
        &self.scenes
    }

    pub fn active(&self) -> Option<&OpenScene> {
        self.active
            .and_then(|id| self.scenes.iter().find(|scene| scene.id == id))
    }

    pub fn active_id(&self) -> Option<SceneId> {
        self.active
    }

    pub fn active_root(&self) -> Option<ObjectHandle> {
        self.active().map(|scene| scene.root.clone())
    }

    pub fn active_path(&self) -> Option<&str> {
        self.active().map(|scene| scene.path.as_str())
    }

    pub fn active_history(&self) -> Option<HistoryId> {
        self.active
    }

    pub fn undo_manager(&self) -> &EditorUndoRedoManager {
        &self.undo
    }

    pub fn undo_manager_mut(&mut self) -> &mut EditorUndoRedoManager {
        &mut self.undo
    }

    pub fn set_active(&mut self, id: SceneId) -> bool {
        if self.scenes.iter().any(|scene| scene.id == id) {
            self.active = Some(id);
            self.selected = None;
            true
        } else {
            false
        }
    }

    pub fn open_paths(&self) -> Vec<String> {
        self.scenes.iter().map(|scene| scene.path.clone()).collect()
    }

    pub fn unsaved_paths(&mut self) -> Vec<String> {
        let ids: Vec<SceneId> = self.scenes.iter().map(|scene| scene.id).collect();
        ids.into_iter()
            .filter(|id| self.undo.is_unsaved(*id))
            .filter_map(|id| {
                self.scenes
                    .iter()
                    .find(|scene| scene.id == id)
                    .map(|scene| scene.path.clone())
            })
            .collect()
    }

    /// Creates a new scene. A new scene is unsaved even before the first edit,
    /// matching Godot's untitled-scene state.
    pub fn create_scene(
        &mut self,
        path: Option<&str>,
        root_class: &str,
        root_name: &str,
    ) -> EditorResult<SceneId> {
        init_scene_classes();
        let root = make_node(root_class, root_name)
            .map_err(|e| format!("cannot create {root_class} root: {e:?}"))?;
        if let Some(path) = path {
            root.lock().unwrap_or_else(|e| e.into_inner()).set(
                "scene_file_path",
                bodot_core::variant::Variant::String(path.into()),
            );
        }
        let id = self.next_id;
        self.next_id += 1;
        self.undo.mark_unsaved(id);
        self.scenes.push(OpenScene {
            id,
            path: path.unwrap_or("").to_string(),
            root,
        });
        self.active = Some(id);
        self.selected = None;
        Ok(id)
    }

    /// Opens a scene from disk, or activates it when it is already open.
    pub fn open_scene(&mut self, path: &str) -> EditorResult<SceneId> {
        if let Some(scene) = self.scenes.iter().find(|scene| scene.path == path) {
            let id = scene.id;
            self.active = Some(id);
            return Ok(id);
        }
        init_scene_classes();
        let root = load_scene(path).map_err(|e| format!("cannot load {path}: {e:?}"))?;
        let id = self.next_id;
        self.next_id += 1;
        self.undo.mark_saved(id);
        self.scenes.push(OpenScene {
            id,
            path: path.to_string(),
            root,
        });
        self.active = Some(id);
        self.selected = None;
        Ok(id)
    }

    pub fn save_active(&mut self) -> EditorResult<()> {
        let id = self.active.ok_or_else(|| "no active scene".to_string())?;
        let (root, path) = self
            .scenes
            .iter()
            .find(|scene| scene.id == id)
            .map(|scene| (scene.root.clone(), scene.path.clone()))
            .ok_or_else(|| "active scene is missing".to_string())?;
        if path.is_empty() {
            return Err("scene has no path; use save_active_as".to_string());
        }
        save_scene(&root, &path).map_err(|e| format!("cannot save {path}: {e:?}"))?;
        self.undo.mark_saved(id);
        Ok(())
    }

    pub fn save_scene(&mut self, id: SceneId) -> EditorResult<()> {
        let (root, path) = self
            .scenes
            .iter()
            .find(|scene| scene.id == id)
            .map(|scene| (scene.root.clone(), scene.path.clone()))
            .ok_or_else(|| format!("scene {id} is not open"))?;
        if path.is_empty() {
            return Err("scene has no path".to_string());
        }
        save_scene(&root, &path).map_err(|e| format!("cannot save {path}: {e:?}"))?;
        self.undo.mark_saved(id);
        Ok(())
    }

    pub fn save_all(&mut self) -> EditorResult<usize> {
        let ids: Vec<SceneId> = self.scenes.iter().map(|scene| scene.id).collect();
        let mut saved = 0;
        for id in ids {
            self.save_scene(id)?;
            saved += 1;
        }
        Ok(saved)
    }

    pub fn reload_scene(&mut self, path: &str) -> EditorResult<SceneId> {
        let Some(scene) = self.scenes.iter_mut().find(|scene| scene.path == path) else {
            return self.open_scene(path);
        };
        let root = load_scene(path).map_err(|e| format!("cannot reload {path}: {e:?}"))?;
        scene.root = root;
        let id = scene.id;
        self.undo.mark_saved(id);
        self.selected = None;
        Ok(id)
    }

    pub fn save_active_as(&mut self, path: &str) -> EditorResult<()> {
        let id = self.active.ok_or_else(|| "no active scene".to_string())?;
        if let Some(scene) = self.scenes.iter_mut().find(|scene| scene.id == id) {
            scene.path = path.to_string();
            scene.root.lock().unwrap_or_else(|e| e.into_inner()).set(
                "scene_file_path",
                bodot_core::variant::Variant::String(path.into()),
            );
        }
        self.save_active()
    }

    pub fn close_active(&mut self) -> Option<OpenScene> {
        let id = self.active?;
        let index = self.scenes.iter().position(|scene| scene.id == id)?;
        let scene = self.scenes.remove(index);
        self.undo.discard(id);
        self.selected = None;
        self.active = self.scenes.last().map(|scene| scene.id);
        Some(scene)
    }

    pub fn is_dirty(&mut self) -> bool {
        self.active
            .map(|id| self.undo.is_unsaved(id))
            .unwrap_or(false)
    }

    pub fn select(&mut self, id: u64) -> bool {
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            return false;
        };
        if handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node()
            .is_none()
        {
            return false;
        }
        self.selected = Some(id);
        true
    }

    pub fn selected(&self) -> Option<u64> {
        self.selected
            .filter(|id| ObjectDb::get(ObjectId::from_raw(*id)).is_some())
    }

    pub fn selected_paths(&self) -> Vec<String> {
        self.selected.into_iter().filter_map(node_path).collect()
    }

    pub fn add_child(
        &mut self,
        parent: u64,
        class: &str,
        name: &str,
    ) -> EditorResult<ObjectHandle> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        let parent_handle = ObjectDb::get(ObjectId::from_raw(parent))
            .ok_or_else(|| format!("parent {parent} is no longer alive"))?;
        let child = make_node(class, name).map_err(|e| format!("cannot create {class}: {e:?}"))?;
        self.undo.commit(
            history,
            &format!("Add {class}"),
            vec![Box::new(AddNode::new(&parent_handle, child.clone()))],
        )?;
        self.refresh_owners();
        Ok(child)
    }

    pub fn remove_node(&mut self, id: u64) -> EditorResult<()> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        let handle = ObjectDb::get(ObjectId::from_raw(id))
            .ok_or_else(|| format!("node {id} is no longer alive"))?;
        let parent = handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node()
            .and_then(|node| node.parent)
            .ok_or_else(|| "cannot remove a scene root".to_string())?;
        let parent_handle = ObjectDb::get(ObjectId::from_raw(parent))
            .ok_or_else(|| format!("parent {parent} is no longer alive"))?;
        let command = RemoveNode::new(&parent_handle, handle.clone())?;
        self.undo
            .commit(history, "Delete Node", vec![Box::new(command)])?;
        self.refresh_owners();
        if self.selected == Some(id) {
            self.selected = None;
        }
        Ok(())
    }

    pub fn rename_node(&mut self, id: u64, name: &str) -> EditorResult<()> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        let handle = ObjectDb::get(ObjectId::from_raw(id))
            .ok_or_else(|| format!("node {id} is no longer alive"))?;
        let current = handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get("name")
            .as_string()
            .to_string();
        if current == name {
            return Ok(());
        }
        self.undo.commit(
            history,
            "Rename Node",
            vec![Box::new(RenameNode::new(&handle, name))],
        )?;
        self.refresh_owners();
        Ok(())
    }

    pub fn reparent_node(&mut self, id: u64, new_parent: u64, index: usize) -> EditorResult<()> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        let handle = ObjectDb::get(ObjectId::from_raw(id))
            .ok_or_else(|| format!("node {id} is no longer alive"))?;
        let parent = ObjectDb::get(ObjectId::from_raw(new_parent))
            .ok_or_else(|| format!("parent {new_parent} is no longer alive"))?;
        let command = ReparentNode::new(&handle, &parent, index)?;
        self.undo
            .commit(history, "Move Node", vec![Box::new(command)])?;
        self.refresh_owners();
        Ok(())
    }

    pub fn undo(&mut self) -> EditorResult<bool> {
        let Some(history) = self.active else {
            return Ok(false);
        };
        let changed = self.undo.undo(history)?;
        if changed {
            self.refresh_owners();
            self.drop_dead_selection();
        }
        Ok(changed)
    }

    pub fn redo(&mut self) -> EditorResult<bool> {
        let Some(history) = self.active else {
            return Ok(false);
        };
        let changed = self.undo.redo(history)?;
        if changed {
            self.refresh_owners();
            self.drop_dead_selection();
        }
        Ok(changed)
    }

    fn drop_dead_selection(&mut self) {
        if let Some(id) = self.selected {
            if ObjectDb::get(ObjectId::from_raw(id)).is_none() {
                self.selected = None;
            }
        }
    }

    fn refresh_owners(&self) {
        if let Some(root) = self.active_root() {
            set_scene_owner(&root);
        }
    }
}

pub fn node_path(id: u64) -> Option<String> {
    let mut names = Vec::new();
    let mut cursor = Some(id);
    while let Some(current) = cursor {
        let handle = ObjectDb::get(ObjectId::from_raw(current))?;
        let guard = handle.lock().unwrap_or_else(|e| e.into_inner());
        let node = guard.node()?;
        names.push(node.name.clone());
        cursor = node.parent;
    }
    names.reverse();
    Some(format!("/{}", names.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspector::InspectorModel;
    use bodot_core::math::Vector2;
    use bodot_core::variant::Variant;
    use std::path::PathBuf;

    fn temp_scene(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("bodot-editor-scene-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("main.tscn")
    }

    fn id(handle: &ObjectHandle) -> u64 {
        handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id()
    }

    #[test]
    fn edit_save_reload_preserves_hierarchy_and_properties() {
        let _guard = crate::test_serial();
        init_scene_classes();
        let path = temp_scene("round-trip");
        let path_text = path.to_string_lossy().to_string();
        let mut session = SceneSession::new();
        session
            .create_scene(Some(&path_text), "Node2D", "Root")
            .unwrap();
        let root = session.active_root().unwrap();
        let child = session.add_child(id(&root), "Node2D", "Child").unwrap();
        session.rename_node(id(&child), "Player").unwrap();
        let mut inspector = InspectorModel::inspect(&child).unwrap();
        let history = session.active_history().unwrap();
        inspector
            .set_property(
                session.undo_manager_mut(),
                history,
                "position",
                Variant::Vector2(Vector2::new(12.0, -4.0)),
            )
            .unwrap();
        assert!(session.is_dirty());
        session.save_active().unwrap();
        assert!(!session.is_dirty());

        let loaded = load_scene(&path_text).unwrap();
        let loaded_root = loaded.lock().unwrap();
        assert_eq!(loaded_root.get("name").as_string().as_str(), "Root");
        let children = loaded_root.node().unwrap().children.clone();
        assert_eq!(children.len(), 1);
        drop(loaded_root);
        let child_handle = ObjectDb::get(ObjectId::from_raw(children[0])).expect("child survives");
        let child = child_handle.lock().unwrap();
        assert_eq!(child.get("name").as_string().as_str(), "Player");
        assert_eq!(
            child.get("position"),
            Variant::Vector2(Vector2::new(12.0, -4.0))
        );
        std::fs::remove_file(&path).ok();
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn close_and_reopen_scene_uses_the_saved_document() {
        let _guard = crate::test_serial();
        init_scene_classes();
        let path = temp_scene("reopen");
        let path_text = path.to_string_lossy().to_string();
        let mut session = SceneSession::new();
        session
            .create_scene(Some(&path_text), "Node2D", "Root")
            .unwrap();
        session.save_active().unwrap();
        session.close_active();
        assert!(session.active().is_none());
        let id = session.open_scene(&path_text).unwrap();
        assert_eq!(session.active_id(), Some(id));
        assert_eq!(session.active_path(), Some(path_text.as_str()));
        assert_eq!(session.selected_paths(), Vec::<String>::new());
        std::fs::remove_file(&path).ok();
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
