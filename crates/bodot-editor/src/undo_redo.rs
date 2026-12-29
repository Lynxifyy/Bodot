//! Scene-scoped undo/redo history.
//!
//! Upstream reference: `editor/editor_undo_redo_manager.{h,cpp}` and
//! `core/object/undo_redo.{h,cpp}`. An action is a named, ordered group of
//! typed commands. Redo runs commands forward; undo runs them in reverse, so a
//! composite node edit returns to its exact previous state.

use crate::EditorResult;
use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use bodot_core::variant::Variant;
use bodot_scene::node::{attach_child, remove_child_handle};
use std::collections::BTreeMap;

pub type HistoryId = i32;
pub const GLOBAL_HISTORY: HistoryId = 0;
pub const INVALID_HISTORY: HistoryId = -99;

/// A reversible editor mutation. Commands own the state they need to run in
/// both directions; object handles are kept alive by the command until the
/// history is cleared.
pub trait EditorCommand: Send + Sync {
    fn redo(&mut self) -> EditorResult<()>;
    fn undo(&mut self) -> EditorResult<()>;
}

fn object(id: u64) -> EditorResult<ObjectHandle> {
    ObjectDb::get(ObjectId::from_raw(id)).ok_or_else(|| format!("object {id} is no longer alive"))
}

fn object_id(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

fn move_child_to_index(parent: &mut bodot_core::object::Object, child_id: u64, index: usize) {
    if let Some(node) = parent.node_mut() {
        if let Some(pos) = node.children.iter().position(|id| *id == child_id) {
            let id = node.children.remove(pos);
            let index = index.min(node.children.len());
            node.children.insert(index, id);
        }
    }
}

/// A property edit recorded with the value before the action.
pub struct PropertyEdit {
    object: u64,
    property: String,
    before: Variant,
    after: Variant,
}

impl PropertyEdit {
    pub fn new(handle: &ObjectHandle, property: &str, after: Variant) -> Self {
        let before = handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(property);
        Self::with_values(handle, property, before, after)
    }

    pub fn with_values(
        handle: &ObjectHandle,
        property: &str,
        before: Variant,
        after: Variant,
    ) -> Self {
        Self {
            object: object_id(handle),
            property: property.to_string(),
            before,
            after,
        }
    }

    pub fn property(&self) -> &str {
        &self.property
    }
}

impl EditorCommand for PropertyEdit {
    fn redo(&mut self) -> EditorResult<()> {
        object(self.object)?
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set(&self.property, self.after.clone());
        Ok(())
    }

    fn undo(&mut self) -> EditorResult<()> {
        object(self.object)?
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set(&self.property, self.before.clone());
        Ok(())
    }
}

/// Adds an unattached node to a parent. The child handle is retained by the
/// command so undoing the add does not destroy it.
pub struct AddNode {
    parent: u64,
    child: ObjectHandle,
}

impl AddNode {
    pub fn new(parent: &ObjectHandle, child: ObjectHandle) -> Self {
        Self {
            parent: object_id(parent),
            child,
        }
    }
}

impl EditorCommand for AddNode {
    fn redo(&mut self) -> EditorResult<()> {
        let parent = object(self.parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        attach_child(&mut parent, &self.child).map_err(|e| format!("{e:?}"))
    }

    fn undo(&mut self) -> EditorResult<()> {
        let parent = object(self.parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        remove_child_handle(&mut parent, &self.child);
        Ok(())
    }
}

/// Adds a node at a specific sibling index. Used by duplicate and paste-like
/// actions where appending would lose the source order.
pub struct InsertNode {
    parent: u64,
    child: ObjectHandle,
    index: usize,
}

impl InsertNode {
    pub fn new(parent: &ObjectHandle, child: ObjectHandle, index: usize) -> Self {
        Self {
            parent: object_id(parent),
            child,
            index,
        }
    }
}

impl EditorCommand for InsertNode {
    fn redo(&mut self) -> EditorResult<()> {
        let parent = object(self.parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        attach_child(&mut parent, &self.child).map_err(|e| format!("{e:?}"))?;
        move_child_to_index(&mut parent, object_id(&self.child), self.index);
        Ok(())
    }

    fn undo(&mut self) -> EditorResult<()> {
        let parent = object(self.parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        remove_child_handle(&mut parent, &self.child);
        Ok(())
    }
}

/// Removes a node, remembering its parent and sibling index.
pub struct RemoveNode {
    parent: u64,
    child: ObjectHandle,
    index: usize,
}

impl RemoveNode {
    pub fn new(parent: &ObjectHandle, child: ObjectHandle) -> EditorResult<Self> {
        let index = {
            let parent = parent.lock().unwrap_or_else(|e| e.into_inner());
            let child_id = object_id(&child);
            parent
                .node()
                .and_then(|node| node.children.iter().position(|id| *id == child_id))
                .ok_or_else(|| "node is not a child of that parent".to_string())?
        };
        Ok(Self {
            parent: object_id(parent),
            child,
            index,
        })
    }
}

impl EditorCommand for RemoveNode {
    fn redo(&mut self) -> EditorResult<()> {
        let parent = object(self.parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        remove_child_handle(&mut parent, &self.child);
        Ok(())
    }

    fn undo(&mut self) -> EditorResult<()> {
        let parent = object(self.parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        attach_child(&mut parent, &self.child).map_err(|e| format!("{e:?}"))?;
        move_child_to_index(&mut parent, object_id(&self.child), self.index);
        Ok(())
    }
}

/// Renames a node while keeping the parent's cached child name in sync.
pub struct RenameNode {
    node: u64,
    before: String,
    after: String,
}

impl RenameNode {
    pub fn new(handle: &ObjectHandle, after: &str) -> Self {
        let before = handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node()
            .map(|node| node.name.clone())
            .unwrap_or_default();
        Self {
            node: object_id(handle),
            before,
            after: after.to_string(),
        }
    }
}

impl EditorCommand for RenameNode {
    fn redo(&mut self) -> EditorResult<()> {
        object(self.node)?
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set("name", Variant::String(self.after.clone().into()));
        Ok(())
    }

    fn undo(&mut self) -> EditorResult<()> {
        object(self.node)?
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set("name", Variant::String(self.before.clone().into()));
        Ok(())
    }
}

/// Moves a node between parents or to another sibling index.
pub struct ReparentNode {
    node: ObjectHandle,
    old_parent: u64,
    new_parent: u64,
    old_index: usize,
    new_index: usize,
}

impl ReparentNode {
    pub fn new(
        node: &ObjectHandle,
        new_parent: &ObjectHandle,
        new_index: usize,
    ) -> EditorResult<Self> {
        let (old_parent, old_index) = {
            let node_guard = node.lock().unwrap_or_else(|e| e.into_inner());
            let data = node_guard.node().ok_or_else(|| "not a node".to_string())?;
            let old_parent = data
                .parent
                .ok_or_else(|| "node has no parent".to_string())?;
            let parent = object(old_parent)?;
            let parent = parent.lock().unwrap_or_else(|e| e.into_inner());
            let id = node_guard.get_instance_id().get_id();
            let index = parent
                .node()
                .and_then(|p| p.children.iter().position(|child| *child == id))
                .unwrap_or(0);
            (old_parent, index)
        };
        Ok(Self {
            node: node.clone(),
            old_parent,
            new_parent: object_id(new_parent),
            old_index,
            new_index,
        })
    }
}

impl ReparentNode {
    fn detach(&self) -> EditorResult<()> {
        let old_parent = self
            .node
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node()
            .and_then(|node| node.parent);
        if let Some(old_parent) = old_parent {
            let handle = object(old_parent)?;
            let mut parent = handle.lock().unwrap_or_else(|e| e.into_inner());
            remove_child_handle(&mut parent, &self.node);
        }
        Ok(())
    }
}

impl EditorCommand for ReparentNode {
    fn redo(&mut self) -> EditorResult<()> {
        self.detach()?;
        let parent = object(self.new_parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        attach_child(&mut parent, &self.node).map_err(|e| format!("{e:?}"))?;
        move_child_to_index(&mut parent, object_id(&self.node), self.new_index);
        Ok(())
    }

    fn undo(&mut self) -> EditorResult<()> {
        self.detach()?;
        let parent = object(self.old_parent)?;
        let mut parent = parent.lock().unwrap_or_else(|e| e.into_inner());
        attach_child(&mut parent, &self.node).map_err(|e| format!("{e:?}"))?;
        move_child_to_index(&mut parent, object_id(&self.node), self.old_index);
        Ok(())
    }
}

struct Action {
    name: String,
    revision: u64,
    commands: Vec<Box<dyn EditorCommand>>,
}

impl Action {
    fn redo(&mut self) -> EditorResult<()> {
        for command in &mut self.commands {
            command.redo()?;
        }
        Ok(())
    }

    fn undo(&mut self) -> EditorResult<()> {
        for command in self.commands.iter_mut().rev() {
            command.undo()?;
        }
        Ok(())
    }
}

struct History {
    actions: Vec<Action>,
    redo: Vec<Action>,
    /// Revision that was last written to disk; `None` means forced unsaved.
    saved: Option<u64>,
}

impl History {
    fn new() -> Self {
        Self {
            actions: Vec::new(),
            redo: Vec::new(),
            saved: Some(0),
        }
    }

    fn revision(&self) -> u64 {
        self.actions.last().map(|a| a.revision).unwrap_or(0)
    }

    fn is_unsaved(&self) -> bool {
        self.saved != Some(self.revision())
    }
}

/// Named undo histories. Each open scene owns one history; `GLOBAL_HISTORY`
/// is reserved for editor-wide actions.
#[derive(Default)]
pub struct EditorUndoRedoManager {
    histories: BTreeMap<HistoryId, History>,
    next_revision: u64,
}

impl EditorUndoRedoManager {
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure(&mut self, history: HistoryId) -> &mut History {
        self.histories.entry(history).or_insert_with(History::new)
    }

    pub fn history_ids(&self) -> Vec<HistoryId> {
        self.histories.keys().copied().collect()
    }

    /// Commits a named action, running its commands immediately. If a command
    /// fails, already executed commands are rolled back and nothing is stored.
    pub fn commit(
        &mut self,
        history: HistoryId,
        name: &str,
        mut commands: Vec<Box<dyn EditorCommand>>,
    ) -> EditorResult<()> {
        for (executed, command) in commands.iter_mut().enumerate() {
            if let Err(error) = command.redo() {
                for command in commands[..executed].iter_mut().rev() {
                    let _ = command.undo();
                }
                return Err(error);
            }
        }
        self.next_revision += 1;
        let action = Action {
            name: name.to_string(),
            revision: self.next_revision,
            commands,
        };
        let history = self.ensure(history);
        history.actions.push(action);
        history.redo.clear();
        Ok(())
    }

    pub fn undo(&mut self, history: HistoryId) -> EditorResult<bool> {
        let history = self.ensure(history);
        let Some(mut action) = history.actions.pop() else {
            return Ok(false);
        };
        if let Err(error) = action.undo() {
            history.actions.push(action);
            return Err(error);
        }
        history.redo.push(action);
        Ok(true)
    }

    pub fn redo(&mut self, history: HistoryId) -> EditorResult<bool> {
        let history = self.ensure(history);
        let Some(mut action) = history.redo.pop() else {
            return Ok(false);
        };
        if let Err(error) = action.redo() {
            history.redo.push(action);
            return Err(error);
        }
        history.actions.push(action);
        Ok(true)
    }

    pub fn has_undo(&mut self, history: HistoryId) -> bool {
        !self.ensure(history).actions.is_empty()
    }

    pub fn has_redo(&mut self, history: HistoryId) -> bool {
        !self.ensure(history).redo.is_empty()
    }

    pub fn undo_name(&mut self, history: HistoryId) -> Option<String> {
        self.ensure(history)
            .actions
            .last()
            .map(|action| action.name.clone())
    }

    pub fn redo_name(&mut self, history: HistoryId) -> Option<String> {
        self.ensure(history)
            .redo
            .last()
            .map(|action| action.name.clone())
    }

    pub fn current_action_name(&mut self, history: HistoryId) -> Option<String> {
        self.undo_name(history)
    }

    pub fn action_count(&mut self, history: HistoryId) -> usize {
        self.ensure(history).actions.len()
    }

    pub fn mark_saved(&mut self, history: HistoryId) {
        let history = self.ensure(history);
        history.saved = Some(history.revision());
    }

    pub fn mark_unsaved(&mut self, history: HistoryId) {
        self.ensure(history).saved = None;
    }

    pub fn is_unsaved(&mut self, history: HistoryId) -> bool {
        self.ensure(history).is_unsaved()
    }

    pub fn clear(&mut self, history: HistoryId) {
        let history = self.ensure(history);
        history.actions.clear();
        history.redo.clear();
        history.saved = Some(0);
    }

    pub fn discard(&mut self, history: HistoryId) {
        self.histories.remove(&history);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_scene::init_scene_classes;
    use bodot_scene::node::make_node;

    fn object_id(handle: &ObjectHandle) -> u64 {
        handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id()
    }

    #[test]
    fn grouped_edits_undo_to_clean_and_redo_forward() {
        let _guard = crate::test_serial();
        init_scene_classes();
        let parent = make_node("Node", "Root").unwrap();
        let mut manager = EditorUndoRedoManager::new();
        let history = 1;

        let child = make_node("Node", "Child").unwrap();
        manager
            .commit(
                history,
                "Add Child",
                vec![Box::new(AddNode::new(&parent, child.clone()))],
            )
            .unwrap();
        assert!(manager.is_unsaved(history));
        assert_eq!(
            parent.lock().unwrap().node().unwrap().children,
            vec![object_id(&child)]
        );

        manager
            .commit(
                history,
                "Rename Child",
                vec![Box::new(RenameNode::new(&child, "Renamed"))],
            )
            .unwrap();
        manager
            .commit(
                history,
                "Edit Name",
                vec![Box::new(PropertyEdit::new(
                    &child,
                    "name",
                    Variant::String("Final".into()),
                ))],
            )
            .unwrap();
        assert_eq!(
            child.lock().unwrap().get("name").as_string().as_str(),
            "Final"
        );

        assert!(manager.undo(history).unwrap());
        assert_eq!(
            child.lock().unwrap().get("name").as_string().as_str(),
            "Renamed"
        );
        assert!(manager.undo(history).unwrap());
        assert_eq!(
            child.lock().unwrap().get("name").as_string().as_str(),
            "Child"
        );
        assert!(manager.undo(history).unwrap());
        assert!(parent.lock().unwrap().node().unwrap().children.is_empty());
        assert!(!manager.is_unsaved(history));

        assert!(manager.redo(history).unwrap());
        assert!(manager.redo(history).unwrap());
        assert!(manager.redo(history).unwrap());
        assert_eq!(
            child.lock().unwrap().get("name").as_string().as_str(),
            "Final"
        );
        assert!(manager.is_unsaved(history));

        manager.mark_saved(history);
        assert!(!manager.is_unsaved(history));
        assert!(manager.undo(history).unwrap());
        assert!(manager.is_unsaved(history));
    }
}
