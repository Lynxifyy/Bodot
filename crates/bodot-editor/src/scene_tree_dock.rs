//! Scene-tree dock view model and actions.
//!
//! Upstream reference: `editor/docks/scene_tree_dock.{h,cpp}` and
//! `editor/scene/scene_tree_editor.{h,cpp}`. The dock flattens the edited scene
//! into visible rows, applies the filter to node names and classes, owns the
//! expand/collapse state, and routes mutations through the session's undo
//! manager. Widget drawing lives in `editor_renderer`.

use crate::scene_session::{node_path, SceneSession};
use crate::EditorResult;
use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneTreeRow {
    pub node: u64,
    pub depth: usize,
    pub path: String,
    pub name: String,
    pub class: String,
    pub has_children: bool,
    pub expanded: bool,
    pub selected: bool,
}

#[derive(Default)]
pub struct SceneTreeDock {
    filter: String,
    expanded: BTreeSet<u64>,
    rows: Vec<SceneTreeRow>,
    initialized: bool,
}

impl SceneTreeDock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rows(&self) -> &[SceneTreeRow] {
        &self.rows
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn is_expanded(&self, id: u64) -> bool {
        self.expanded.contains(&id)
    }

    pub fn row_for_node(&self, id: u64) -> Option<usize> {
        self.rows.iter().position(|row| row.node == id)
    }

    /// Rebuilds the flattened rows. The first rebuild expands the scene root;
    /// later rebuilds preserve the user's expand/collapse state.
    pub fn rebuild(&mut self, session: &SceneSession) {
        self.rows.clear();
        let Some(root) = session.active_root() else {
            return;
        };
        let root_id = object_id(&root);
        if !self.initialized {
            self.expanded.insert(root_id);
            self.initialized = true;
        }
        let terms: Vec<String> = self
            .filter
            .split_whitespace()
            .map(|term| term.to_lowercase())
            .collect();
        let filtering = !terms.is_empty();
        let selection = session.selection();
        let mut rows = Vec::new();
        collect(
            &root,
            0,
            &terms,
            filtering,
            &self.expanded,
            selection,
            &mut rows,
        );
        self.rows = rows;
    }

    pub fn set_filter(&mut self, session: &SceneSession, filter: &str) {
        self.filter = filter.to_string();
        self.rebuild(session);
    }

    pub fn toggle_expanded(&mut self, session: &SceneSession, id: u64) -> bool {
        if !self.expanded.remove(&id) {
            self.expanded.insert(id);
        }
        self.rebuild(session);
        self.is_expanded(id)
    }

    pub fn set_expanded(&mut self, session: &SceneSession, id: u64, expanded: bool) {
        if expanded {
            self.expanded.insert(id);
        } else {
            self.expanded.remove(&id);
        }
        self.rebuild(session);
    }

    /// Applies a row click. With `additive`, an already-selected row is
    /// removed; otherwise the row replaces the selection.
    pub fn select_row(
        &mut self,
        session: &mut SceneSession,
        row: usize,
        additive: bool,
    ) -> EditorResult<bool> {
        let id = self
            .rows
            .get(row)
            .map(|row| row.node)
            .ok_or_else(|| format!("scene-tree row {row} does not exist"))?;
        let changed = if additive {
            if session.is_selected(id) {
                session.select_remove(id)
            } else {
                session.select_add(id)
            }
        } else {
            session.select_only(id)
        };
        self.rebuild(session);
        Ok(changed)
    }

    pub fn select_all(&mut self, session: &mut SceneSession) -> EditorResult<()> {
        let ids: Vec<u64> = self.rows.iter().map(|row| row.node).collect();
        session.clear_selection();
        for id in ids {
            session.select_add(id);
        }
        self.rebuild(session);
        Ok(())
    }

    pub fn add_child(
        &mut self,
        session: &mut SceneSession,
        parent: u64,
        class: &str,
        name: &str,
    ) -> EditorResult<u64> {
        let child = session.add_child_selected(parent, class, name)?;
        let id = object_id(&child);
        self.expanded.insert(parent);
        self.rebuild(session);
        Ok(id)
    }

    pub fn duplicate_selected(&mut self, session: &mut SceneSession) -> EditorResult<Vec<u64>> {
        let duplicates = session.duplicate_selected()?;
        self.rebuild(session);
        Ok(duplicates)
    }

    pub fn delete_selected(&mut self, session: &mut SceneSession) -> EditorResult<usize> {
        let removed = session.delete_selected()?;
        self.rebuild(session);
        Ok(removed)
    }

    pub fn reparent_selected(
        &mut self,
        session: &mut SceneSession,
        new_parent: u64,
        index: usize,
    ) -> EditorResult<usize> {
        let moved = session.reparent_selected(new_parent, index)?;
        self.expanded.insert(new_parent);
        self.rebuild(session);
        Ok(moved)
    }

    pub fn rename_selected(&mut self, session: &mut SceneSession, name: &str) -> EditorResult<()> {
        session.rename_selected(name)?;
        self.rebuild(session);
        Ok(())
    }
}

fn object_id(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

fn collect(
    handle: &ObjectHandle,
    depth: usize,
    terms: &[String],
    filtering: bool,
    expanded: &BTreeSet<u64>,
    selection: &crate::editor_selection::EditorSelection,
    rows: &mut Vec<SceneTreeRow>,
) -> bool {
    let (id, name, class, children) = {
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let Some(node) = object.node() else {
            return false;
        };
        (
            object.get_instance_id().get_id(),
            node.name.clone(),
            object.get_class_name(),
            node.children.clone(),
        )
    };
    let is_expanded = filtering || expanded.contains(&id);
    let start = rows.len();
    let mut child_keep = false;
    if is_expanded {
        for child_id in children.iter().copied() {
            if let Some(child) = ObjectDb::get(ObjectId::from_raw(child_id)) {
                child_keep |= collect(
                    &child,
                    depth + 1,
                    terms,
                    filtering,
                    expanded,
                    selection,
                    rows,
                );
            }
        }
    }
    let self_matches = !filtering || matches_terms(&name, &class, terms);
    if filtering && !self_matches && !child_keep {
        rows.truncate(start);
        return false;
    }
    rows.insert(
        start,
        SceneTreeRow {
            node: id,
            depth,
            path: node_path(id).unwrap_or_default(),
            name,
            class,
            has_children: !children.is_empty(),
            expanded: is_expanded && !children.is_empty(),
            selected: selection.is_selected(id),
        },
    );
    true
}

fn matches_terms(name: &str, class: &str, terms: &[String]) -> bool {
    terms.iter().all(|term| {
        if let Some(wanted) = term.strip_prefix("type:") {
            class.to_lowercase().contains(wanted)
        } else {
            name.to_lowercase().contains(term) || class.to_lowercase().contains(term)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_selection::EditorSelection;
    use bodot_scene::init_scene_classes;

    fn id(handle: &ObjectHandle) -> u64 {
        object_id(handle)
    }

    fn root_children(session: &SceneSession) -> Vec<u64> {
        session
            .active_root()
            .unwrap()
            .lock()
            .unwrap()
            .node()
            .unwrap()
            .children
            .clone()
    }

    fn scene() -> (SceneSession, u64, u64, u64, u64) {
        init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node2D", "Root").unwrap();
        let root = id(&session.active_root().unwrap());
        let a = id(&session.add_child(root, "Node2D", "Alpha").unwrap());
        let b = id(&session.add_child(root, "Node2D", "Beta").unwrap());
        let a1 = id(&session.add_child(a, "Node", "AlphaChild").unwrap());
        (session, root, a, b, a1)
    }

    #[test]
    fn filter_expand_and_multi_selection() {
        let _guard = crate::test_serial();
        let (mut session, root, a, b, a1) = scene();
        let mut dock = SceneTreeDock::new();
        dock.rebuild(&session);
        assert_eq!(dock.rows().len(), 3, "root plus Alpha and Beta");
        assert_eq!(dock.rows()[0].node, root);

        assert!(dock.toggle_expanded(&session, a));
        assert_eq!(dock.rows().len(), 4);
        assert_eq!(dock.row_for_node(a1), Some(2));

        dock.set_filter(&session, "alpha");
        assert_eq!(
            dock.rows().iter().map(|row| row.node).collect::<Vec<_>>(),
            vec![root, a, a1]
        );
        dock.set_filter(&session, "type:node");
        assert!(dock.rows().iter().any(|row| row.node == a1));
        dock.set_filter(&session, "");

        dock.rebuild(&session);
        let row_a = dock.row_for_node(a).unwrap();
        let row_b = dock.row_for_node(b).unwrap();
        dock.select_row(&mut session, row_a, false).unwrap();
        dock.select_row(&mut session, row_b, true).unwrap();
        assert_eq!(session.selected_ids(), vec![a, b]);
        dock.rebuild(&session);
        assert!(
            dock.rows()
                .iter()
                .find(|row| row.node == a)
                .unwrap()
                .selected
        );
        let row_b = dock.row_for_node(b).unwrap();
        dock.select_row(&mut session, row_b, true).unwrap();
        assert_eq!(session.selected_ids(), vec![a]);
    }

    #[test]
    fn duplicate_delete_and_reparent_restore_with_undo() {
        let _guard = crate::test_serial();
        let (mut session, _root, a, b, a1) = scene();
        let mut dock = SceneTreeDock::new();
        dock.rebuild(&session);

        session.select_only(a);
        let duplicates = dock.duplicate_selected(&mut session).unwrap();
        assert_eq!(duplicates.len(), 1);
        let duplicate = duplicates[0];
        assert_eq!(session.selected_ids(), vec![duplicate]);
        assert_eq!(root_children(&session), vec![a, duplicate, b]);
        assert!(session.undo().unwrap());
        assert_eq!(root_children(&session), vec![a, b]);
        assert!(session.redo().unwrap());
        assert_eq!(root_children(&session), vec![a, duplicate, b]);

        session.clear_selection();
        session.select_only(a);
        assert_eq!(dock.delete_selected(&mut session).unwrap(), 1);
        assert_eq!(root_children(&session), vec![duplicate, b]);
        assert!(session.undo().unwrap());
        assert_eq!(root_children(&session), vec![a, duplicate, b]);
        assert!(ObjectDb::get(ObjectId::from_raw(a1)).is_some());

        session.clear_selection();
        session.select_only(b);
        assert_eq!(dock.reparent_selected(&mut session, a, 0).unwrap(), 1);
        assert_eq!(root_children(&session), vec![a, duplicate]);
        assert!(session.undo().unwrap());
        assert_eq!(root_children(&session), vec![a, duplicate, b]);
    }

    #[test]
    fn rename_and_add_child_update_rows() {
        let _guard = crate::test_serial();
        let (mut session, root, a, _, _) = scene();
        let mut dock = SceneTreeDock::new();
        dock.rebuild(&session);
        session.select_only(a);
        dock.rename_selected(&mut session, "Renamed").unwrap();
        assert!(dock.rows().iter().any(|row| row.name == "Renamed"));
        let added = dock.add_child(&mut session, root, "Node", "Added").unwrap();
        assert!(dock.rows().iter().any(|row| row.node == added));
        assert_eq!(session.selected_ids(), vec![added]);
    }

    #[test]
    fn selection_object_is_shared_with_the_session() {
        let _guard = crate::test_serial();
        let (mut session, _, a, _, _) = scene();
        let selection = session.selection().clone();
        session.select_only(a);
        assert!(selection.is_selected(a));
        assert_eq!(selection.object_id(), session.selection().object_id());
        let _ = EditorSelection::from_handle(selection.object());
    }
}
