//! Open scenes, active selection and scene-tree mutations.
//!
//! Upstream reference: `editor/editor_data.{h,cpp}` (`EditedScene`) and
//! `editor/docks/scene_tree_dock.{h,cpp}`. Saving and loading go through the
//! real `.tscn` resource path from `bodot-scene`; the session only owns editor
//! state and undo history.

use crate::editor_selection::EditorSelection;
use crate::inspector::InspectorModel;
use crate::undo_redo::{
    AddNode, EditorCommand, EditorUndoRedoManager, HistoryId, InsertNode, RemoveNode, RenameNode,
    ReparentNode,
};
use crate::EditorResult;
use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use bodot_core::variant::Variant;
use bodot_scene::node::{make_node, DUPLICATE_GROUPS, DUPLICATE_SCRIPTS, DUPLICATE_SIGNALS};
use bodot_scene::{init_scene_classes, load_scene, save_scene, set_scene_owner};
use std::collections::BTreeMap;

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
    selection: EditorSelection,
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
            selection: EditorSelection::new(),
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
            self.selection.clear();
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
        self.selection.clear();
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
        self.selection.clear();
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
        self.selection.clear();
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
        self.selection.clear();
        self.active = self.scenes.last().map(|scene| scene.id);
        Some(scene)
    }

    pub fn is_dirty(&mut self) -> bool {
        self.active
            .map(|id| self.undo.is_unsaved(id))
            .unwrap_or(false)
    }

    pub fn selection(&self) -> &EditorSelection {
        &self.selection
    }

    /// Replaces the selection with one node. Kept for callers that predate
    /// multi-selection; the dock uses `select_add`/`select_remove`.
    pub fn select(&mut self, id: u64) -> bool {
        if !is_node(id) {
            return false;
        }
        self.selection.clear();
        self.selection.add_node(id);
        self.selection.flush();
        true
    }

    pub fn select_only(&mut self, id: u64) -> bool {
        self.select(id)
    }

    pub fn select_add(&mut self, id: u64) -> bool {
        if !is_node(id) {
            return false;
        }
        let changed = self.selection.add_node(id);
        if changed {
            self.selection.flush();
        }
        changed
    }

    pub fn select_remove(&mut self, id: u64) -> bool {
        let changed = self.selection.remove_node(id);
        if changed {
            self.selection.flush();
        }
        changed
    }

    /// Replaces the selection in one change notification. Box selection uses
    /// this so one release never emits a burst of intermediate states.
    pub fn set_selection(&mut self, ids: impl IntoIterator<Item = u64>) -> bool {
        let before = self.selection.selected_ids();
        let ids: Vec<u64> = ids.into_iter().filter(|id| is_node(*id)).collect();
        if before == ids {
            return false;
        }
        self.selection.clear();
        for id in ids {
            self.selection.add_node(id);
        }
        self.selection.flush();
        true
    }

    pub fn clear_selection(&mut self) -> bool {
        let changed = self.selection.clear();
        if changed {
            self.selection.flush();
        }
        changed
    }

    pub fn selected_ids(&self) -> Vec<u64> {
        self.selection
            .selected_ids()
            .into_iter()
            .filter(|id| ObjectDb::get(ObjectId::from_raw(*id)).is_some())
            .collect()
    }

    pub fn top_selected_ids(&self) -> Vec<u64> {
        self.selection
            .top_selected_ids()
            .into_iter()
            .filter(|id| ObjectDb::get(ObjectId::from_raw(*id)).is_some())
            .collect()
    }

    pub fn is_selected(&self, id: u64) -> bool {
        self.selection.is_selected(id)
    }

    pub fn selected(&self) -> Option<u64> {
        self.top_selected_ids().into_iter().next()
    }

    pub fn selected_paths(&self) -> Vec<String> {
        self.top_selected_ids()
            .into_iter()
            .filter_map(node_path)
            .collect()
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
        if self.selection.remove_node(id) {
            self.selection.flush();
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

    pub fn add_child_selected(
        &mut self,
        parent: u64,
        class: &str,
        name: &str,
    ) -> EditorResult<ObjectHandle> {
        let child = self.add_child(parent, class, name)?;
        self.select_only(object_id(&child));
        Ok(child)
    }

    /// Duplicates every top-level selected node, inserting each copy after its
    /// source. The whole batch is one undo action, and the duplicates become
    /// the new selection, matching `SceneTreeDock::TOOL_DUPLICATE`.
    pub fn duplicate_selected(&mut self) -> EditorResult<Vec<u64>> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        let root = self
            .active_root()
            .ok_or_else(|| "no active scene root".to_string())?;
        let root_id = object_id(&root);
        let ids = self.top_selected_ids();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        if ids.contains(&root_id) {
            return Err("the scene root cannot be duplicated".to_string());
        }

        let flags = DUPLICATE_SIGNALS | DUPLICATE_GROUPS | DUPLICATE_SCRIPTS;
        let mut commands: Vec<Box<dyn crate::undo_redo::EditorCommand>> = Vec::new();
        let mut duplicates = Vec::new();
        let mut inserted: BTreeMap<u64, usize> = BTreeMap::new();
        for id in ids {
            let handle = ObjectDb::get(ObjectId::from_raw(id))
                .ok_or_else(|| format!("node {id} is no longer alive"))?;
            let (parent_id, source_index) = parent_and_index(&handle)?;
            let parent = ObjectDb::get(ObjectId::from_raw(parent_id))
                .ok_or_else(|| format!("parent {parent_id} is no longer alive"))?;
            let duplicated = handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .call("duplicate", &[Variant::Int(flags)])
                .map_err(|e| format!("cannot duplicate node {id}: {e}"))?;
            let Variant::Object(duplicate_id) = duplicated else {
                return Err("Node.duplicate did not return a node".to_string());
            };
            let duplicate = ObjectDb::get(ObjectId::from_raw(duplicate_id))
                .ok_or_else(|| "duplicated node disappeared".to_string())?;
            let count = inserted.entry(parent_id).or_insert(0);
            let index = source_index + 1 + *count;
            *count += 1;
            commands.push(Box::new(InsertNode::new(&parent, duplicate, index)));
            duplicates.push(duplicate_id);
        }
        self.undo.commit(history, "Duplicate Node(s)", commands)?;
        self.refresh_owners();
        self.selection.clear();
        for id in &duplicates {
            self.selection.add_node(*id);
        }
        self.selection.flush();
        Ok(duplicates)
    }

    /// Deletes every top-level selected node as one undo action. Undo restores
    /// each node at its original sibling index; the selection stays empty.
    pub fn delete_selected(&mut self) -> EditorResult<usize> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        let root_id = self
            .active_root()
            .as_ref()
            .map(object_id)
            .ok_or_else(|| "no active scene root".to_string())?;
        let ids = self.top_selected_ids();
        if ids.is_empty() {
            return Ok(0);
        }
        if ids.contains(&root_id) {
            return Err("the scene root cannot be deleted".to_string());
        }

        let mut commands: Vec<Box<dyn crate::undo_redo::EditorCommand>> = Vec::new();
        for id in &ids {
            let handle = ObjectDb::get(ObjectId::from_raw(*id))
                .ok_or_else(|| format!("node {id} is no longer alive"))?;
            let (parent_id, _) = parent_and_index(&handle)?;
            let parent = ObjectDb::get(ObjectId::from_raw(parent_id))
                .ok_or_else(|| format!("parent {parent_id} is no longer alive"))?;
            commands.push(Box::new(RemoveNode::new(&parent, handle)?));
        }
        self.undo.commit(history, "Delete Node(s)", commands)?;
        self.refresh_owners();
        let mut removed = 0;
        for id in &ids {
            if self.selection.remove_node(*id) {
                removed += 1;
            }
        }
        self.selection.flush();
        Ok(removed)
    }

    /// Reparents the top-level selection as one undo action. `index` is the
    /// insertion position in `new_parent`; each following node is inserted one
    /// slot later so the batch keeps its relative order.
    pub fn reparent_selected(&mut self, new_parent: u64, index: usize) -> EditorResult<usize> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        let parent = ObjectDb::get(ObjectId::from_raw(new_parent))
            .ok_or_else(|| format!("parent {new_parent} is no longer alive"))?;
        let ids = self.top_selected_ids();
        if ids.is_empty() {
            return Ok(0);
        }
        if ids.contains(&new_parent) {
            return Err("a node cannot be reparented to itself".to_string());
        }
        for id in &ids {
            if is_ancestor(*id, new_parent) {
                return Err("a node cannot be reparented into its own subtree".to_string());
            }
        }

        let mut commands: Vec<Box<dyn crate::undo_redo::EditorCommand>> = Vec::new();
        for (offset, id) in ids.iter().enumerate() {
            let handle = ObjectDb::get(ObjectId::from_raw(*id))
                .ok_or_else(|| format!("node {id} is no longer alive"))?;
            commands.push(Box::new(ReparentNode::new(
                &handle,
                &parent,
                index + offset,
            )?));
        }
        let count = commands.len();
        self.undo.commit(history, "Reparent Node(s)", commands)?;
        self.refresh_owners();
        Ok(count)
    }

    pub fn rename_selected(&mut self, name: &str) -> EditorResult<()> {
        let ids = self.top_selected_ids();
        match ids.as_slice() {
            [id] => self.rename_node(*id, name),
            [] => Err("no node is selected".to_string()),
            _ => Err("batch rename is not implemented".to_string()),
        }
    }

    /// Commits one grouped editor action, used by viewport drags. Keeping this
    /// on the session ensures owner metadata is refreshed after the action.
    pub fn commit_transform(
        &mut self,
        name: &str,
        commands: Vec<Box<dyn EditorCommand>>,
    ) -> EditorResult<()> {
        let history = self.active.ok_or_else(|| "no active scene".to_string())?;
        self.undo.commit(history, name, commands)?;
        self.refresh_owners();
        Ok(())
    }

    /// Undo with the inspector kept in lockstep. The shell calls this for the
    /// Ctrl+Z path; the plain `undo` remains useful for headless sessions.
    pub fn undo_and_refresh(&mut self, inspector: &mut InspectorModel) -> EditorResult<bool> {
        let changed = self.undo()?;
        if changed {
            inspector.refresh()?;
        }
        Ok(changed)
    }

    pub fn redo_and_refresh(&mut self, inspector: &mut InspectorModel) -> EditorResult<bool> {
        let changed = self.redo()?;
        if changed {
            inspector.refresh()?;
        }
        Ok(changed)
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
        let mut changed = false;
        for id in self.selection.selected_ids() {
            if ObjectDb::get(ObjectId::from_raw(id)).is_none() {
                changed |= self.selection.remove_node(id);
            }
        }
        if changed {
            self.selection.flush();
        }
    }

    fn refresh_owners(&self) {
        if let Some(root) = self.active_root() {
            set_scene_owner(&root);
        }
    }
}

fn object_id(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

fn is_node(id: u64) -> bool {
    ObjectDb::get(ObjectId::from_raw(id))
        .map(|handle| {
            handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .node()
                .is_some()
        })
        .unwrap_or(false)
}

fn parent_and_index(handle: &ObjectHandle) -> EditorResult<(u64, usize)> {
    let (parent, id) = {
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let node = object.node().ok_or_else(|| "not a node".to_string())?;
        let parent = node
            .parent
            .ok_or_else(|| "node has no parent".to_string())?;
        (parent, object.get_instance_id().get_id())
    };
    let parent_handle =
        ObjectDb::get(ObjectId::from_raw(parent)).ok_or_else(|| "parent is gone".to_string())?;
    let index = parent_handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .node()
        .and_then(|node| node.children.iter().position(|child| *child == id))
        .ok_or_else(|| "node is not a child of its recorded parent".to_string())?;
    Ok((parent, index))
}

fn is_ancestor(ancestor: u64, node: u64) -> bool {
    let mut cursor = Some(node);
    while let Some(current) = cursor {
        if current == ancestor {
            return true;
        }
        cursor = ObjectDb::get(ObjectId::from_raw(current)).and_then(|handle| {
            handle
                .lock()
                .ok()
                .and_then(|object| object.node().and_then(|n| n.parent))
        });
    }
    false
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
