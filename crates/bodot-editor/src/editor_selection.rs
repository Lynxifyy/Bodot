//! The editor's multi-node selection.
//!
//! Upstream reference: `editor/editor_data.{h,cpp}` (`EditorSelection`) and
//! `doc/classes/EditorSelection.xml`. Upstream stores selected nodes by
//! `ObjectID`, keeps insertion order for `get_selected_nodes`, and derives the
//! top-level list by skipping any node whose ancestor is also selected.
//!
//! The scene model here is not attached to a live `SceneTree`, so a node is
//! selectable when it still exists and is a `Node`. The real editor adds the
//! stricter `is_inside_tree()` check before calling `add_node`.

use bodot_core::object::{
    class_db, method, register_class, signal as signal_info, ClassInfo, Object, ObjectDb,
    ObjectHandle, ObjectId,
};
use bodot_core::variant::{Array, Variant, VariantType};
use std::collections::BTreeSet;

#[derive(Default)]
struct EditorSelectionState {
    order: Vec<u64>,
    selected: BTreeSet<u64>,
    changed: bool,
    emitted: bool,
}

impl EditorSelectionState {
    fn add(&mut self, id: u64) -> bool {
        if !self.selected.insert(id) {
            return false;
        }
        self.order.push(id);
        self.changed = true;
        true
    }

    fn remove(&mut self, id: u64) -> bool {
        if !self.selected.remove(&id) {
            return false;
        }
        self.order.retain(|selected| *selected != id);
        self.changed = true;
        true
    }

    fn clear(&mut self) -> bool {
        if self.order.is_empty() {
            return false;
        }
        self.order.clear();
        self.selected.clear();
        self.changed = true;
        true
    }

    fn full_ids(&self) -> Vec<u64> {
        self.order
            .iter()
            .copied()
            .filter(|id| self.selected.contains(id))
            .collect()
    }

    fn top_ids(&self) -> Vec<u64> {
        let full = self.full_ids();
        full.iter()
            .copied()
            .filter(|id| !has_selected_ancestor(*id, &self.selected))
            .collect()
    }
}

fn has_selected_ancestor(id: u64, selected: &BTreeSet<u64>) -> bool {
    let mut seen = BTreeSet::new();
    let mut cursor = parent_of(id);
    while let Some(parent) = cursor {
        if !seen.insert(parent) {
            break;
        }
        if selected.contains(&parent) {
            return true;
        }
        cursor = parent_of(parent);
    }
    false
}

fn parent_of(id: u64) -> Option<u64> {
    let handle = ObjectDb::get(ObjectId::from_raw(id))?;
    let parent = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .node()
        .and_then(|node| node.parent);
    parent
}

fn object_id(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

fn arg_node(args: &[Variant], index: usize) -> Result<u64, String> {
    match args.get(index) {
        Some(Variant::Object(id)) if *id != 0 => Ok(*id),
        _ => Err("expected a Node argument".to_string()),
    }
}

fn state(object: &Object) -> Option<&EditorSelectionState> {
    object.state::<EditorSelectionState>()
}

fn state_mut(object: &mut Object) -> Option<&mut EditorSelectionState> {
    object.state_mut::<EditorSelectionState>()
}

/// A handle to the `EditorSelection` singleton object.
#[derive(Clone)]
pub struct EditorSelection {
    object: ObjectHandle,
}

impl EditorSelection {
    /// Creates the singleton object. `init_editor_classes` registers the class
    /// first, so this is safe from `SceneSession::new` and from tests.
    pub fn new() -> Self {
        crate::init_editor_classes();
        let object = class_db()
            .instantiate("EditorSelection")
            .expect("EditorSelection is registered by init_editor_classes");
        Self { object }
    }

    pub fn from_handle(object: ObjectHandle) -> Self {
        Self { object }
    }

    pub fn object(&self) -> ObjectHandle {
        self.object.clone()
    }

    pub fn object_id(&self) -> u64 {
        object_id(&self.object)
    }

    pub fn add_node(&self, id: u64) -> bool {
        let mut object = self.object.lock().unwrap_or_else(|e| e.into_inner());
        state_mut(&mut object)
            .map(|state| state.add(id))
            .unwrap_or(false)
    }

    pub fn remove_node(&self, id: u64) -> bool {
        let mut object = self.object.lock().unwrap_or_else(|e| e.into_inner());
        state_mut(&mut object)
            .map(|state| state.remove(id))
            .unwrap_or(false)
    }

    pub fn clear(&self) -> bool {
        let mut object = self.object.lock().unwrap_or_else(|e| e.into_inner());
        state_mut(&mut object)
            .map(|state| state.clear())
            .unwrap_or(false)
    }

    pub fn is_selected(&self, id: u64) -> bool {
        let object = self.object.lock().unwrap_or_else(|e| e.into_inner());
        state(&object)
            .map(|state| state.selected.contains(&id))
            .unwrap_or(false)
    }

    pub fn selected_ids(&self) -> Vec<u64> {
        let object = self.object.lock().unwrap_or_else(|e| e.into_inner());
        state(&object)
            .map(EditorSelectionState::full_ids)
            .unwrap_or_default()
    }

    pub fn top_selected_ids(&self) -> Vec<u64> {
        let object = self.object.lock().unwrap_or_else(|e| e.into_inner());
        state(&object)
            .map(EditorSelectionState::top_ids)
            .unwrap_or_default()
    }

    /// Emits one `selection_changed` for all changes since the previous call.
    /// The scene-tree dock calls this after applying a user selection; upstream
    /// does the same from `EditorNode` on the next frame.
    pub fn flush(&self) -> bool {
        let should_emit = {
            let mut object = self.object.lock().unwrap_or_else(|e| e.into_inner());
            let Some(state) = state_mut(&mut object) else {
                return false;
            };
            if !state.changed || state.emitted {
                false
            } else {
                state.changed = false;
                state.emitted = true;
                true
            }
        };
        if !should_emit {
            return false;
        }
        self.object
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .emit_signal("selection_changed", &[])
            .ok();
        let mut object = self.object.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = state_mut(&mut object) {
            state.emitted = false;
        }
        true
    }

    pub fn connect_changed(&self, callable: bodot_core::variant::Callable) -> bool {
        self.object
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .connect("selection_changed", callable)
            .is_ok()
    }
}

impl Default for EditorSelection {
    fn default() -> Self {
        Self::new()
    }
}

fn m_add_node(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = arg_node(args, 0)?;
    let handle = ObjectDb::get(ObjectId::from_raw(id))
        .ok_or_else(|| format!("node {id} is no longer alive"))?;
    if handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .node()
        .is_none()
    {
        return Err(format!("object {id} is not a Node"));
    }
    state_mut(object)
        .ok_or_else(|| "EditorSelection state is missing".to_string())?
        .add(id);
    Ok(Variant::Nil)
}

fn m_remove_node(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let id = arg_node(args, 0)?;
    state_mut(object)
        .ok_or_else(|| "EditorSelection state is missing".to_string())?
        .remove(id);
    Ok(Variant::Nil)
}

fn m_clear(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)
        .ok_or_else(|| "EditorSelection state is missing".to_string())?
        .clear();
    Ok(Variant::Nil)
}

fn selected_array(ids: Vec<u64>) -> Variant {
    Variant::Array(Array::from_vec(
        ids.into_iter().map(Variant::Object).collect(),
    ))
}

fn m_get_selected_nodes(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object).ok_or_else(|| "EditorSelection state is missing".to_string())?;
    Ok(selected_array(state.full_ids()))
}

fn m_get_top_selected_nodes(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object).ok_or_else(|| "EditorSelection state is missing".to_string())?;
    Ok(selected_array(state.top_ids()))
}

fn class_info() -> ClassInfo {
    ClassInfo::new("EditorSelection", Some("Object"))
        .constructor(|| Box::new(EditorSelectionState::default()))
        .method(method(
            "add_node",
            &[("node", VariantType::Object)],
            VariantType::Nil,
            m_add_node,
        ))
        .method(method(
            "remove_node",
            &[("node", VariantType::Object)],
            VariantType::Nil,
            m_remove_node,
        ))
        .method(method("clear", &[], VariantType::Nil, m_clear))
        .method(method(
            "get_selected_nodes",
            &[],
            VariantType::Array,
            m_get_selected_nodes,
        ))
        .method(method(
            "get_top_selected_nodes",
            &[],
            VariantType::Array,
            m_get_top_selected_nodes,
        ))
        .method(method(
            "get_transformable_selected_nodes",
            &[],
            VariantType::Array,
            m_get_top_selected_nodes,
        ))
        .signal(signal_info("selection_changed", &[]))
}

/// Registers `EditorSelection` after the scene layer. Idempotent.
pub fn init_editor_selection_class() {
    if class_db().class_exists("EditorSelection") {
        return;
    }
    register_class(class_info()).ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::variant::Callable;
    use bodot_scene::init_scene_classes;
    use bodot_scene::node::{attach_child, make_node};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn id(handle: &ObjectHandle) -> u64 {
        object_id(handle)
    }

    fn attached_tree() -> (ObjectHandle, ObjectHandle, ObjectHandle) {
        init_scene_classes();
        let root = make_node("Node2D", "Root").unwrap();
        let first = make_node("Node2D", "First").unwrap();
        let second = make_node("Node2D", "Second").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            attach_child(&mut root_obj, &first).unwrap();
            attach_child(&mut root_obj, &second).unwrap();
        }
        (root, first, second)
    }

    #[test]
    fn add_remove_clear_dedup_and_top_selection() {
        let _guard = crate::test_serial();
        let (root, first, second) = attached_tree();
        let selection = EditorSelection::new();
        assert!(selection.add_node(id(&root)));
        assert!(selection.add_node(id(&first)));
        assert!(selection.add_node(id(&second)));
        assert!(!selection.add_node(id(&first)), "duplicate add is a no-op");
        assert_eq!(
            selection.selected_ids(),
            vec![id(&root), id(&first), id(&second)]
        );
        assert_eq!(selection.top_selected_ids(), vec![id(&root)]);

        assert!(selection.remove_node(id(&root)));
        assert_eq!(selection.top_selected_ids(), vec![id(&first), id(&second)]);
        assert!(!selection.remove_node(id(&root)));
        assert!(selection.clear());
        assert!(selection.selected_ids().is_empty());
        assert!(!selection.clear());
    }

    #[test]
    fn selection_changed_is_emitted_once_per_flush() {
        let _guard = crate::test_serial();
        let (root, _, _) = attached_tree();
        let selection = EditorSelection::new();
        let count = Arc::new(AtomicUsize::new(0));
        let observed = count.clone();
        assert!(selection.connect_changed(Callable::custom(move |_| {
            observed.fetch_add(1, Ordering::SeqCst);
            Variant::Nil
        })));

        selection.add_node(id(&root));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        assert!(selection.flush());
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert!(!selection.flush(), "no change since the last flush");
        selection.remove_node(id(&root));
        assert!(selection.flush());
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn classdb_dispatch_uses_the_same_state() {
        let _guard = crate::test_serial();
        let (root, first, _) = attached_tree();
        let selection = EditorSelection::new();
        let handle = selection.object();
        {
            let mut object = handle.lock().unwrap();
            object
                .call("add_node", &[Variant::Object(id(&root))])
                .unwrap();
            object
                .call("add_node", &[Variant::Object(id(&first))])
                .unwrap();
            let Variant::Array(nodes) = object.call("get_selected_nodes", &[]).unwrap() else {
                panic!("expected Array");
            };
            assert_eq!(nodes.size(), 2);
            let Variant::Array(top) = object.call("get_top_selected_nodes", &[]).unwrap() else {
                panic!("expected Array");
            };
            assert_eq!(top.size(), 1);
            object
                .call("remove_node", &[Variant::Object(id(&root))])
                .unwrap();
            let Variant::Array(top) = object
                .call("get_transformable_selected_nodes", &[])
                .unwrap()
            else {
                panic!("expected Array");
            };
            assert_eq!(top.size(), 1);
            object.call("clear", &[]).unwrap();
            let Variant::Array(nodes) = object.call("get_selected_nodes", &[]).unwrap() else {
                panic!("expected Array");
            };
            assert!(nodes.is_empty());
        }
        assert!(selection.selected_ids().is_empty());
    }
}
