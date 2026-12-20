//! `SceneTree` and the minimal `Viewport`/`Window` chain it needs,
//! mirroring `scene/main/scene_tree.cpp`, `viewport.cpp` and `window.cpp`.
//!
//! Rendering, input routing and timers attach to this tree once
//! `bodot-servers`/`bodot-platform` land; the process/physics tick and node
//! lifecycle semantics are complete here.

use crate::node::{
    init_node_classes, set_in_tree, NOTIFICATION_PHYSICS_PROCESS, NOTIFICATION_PROCESS,
};
use bodot_core::error::{Error, Result};
use bodot_core::math::Vector2i;
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, Object, ObjectHandle,
    PropertyDef, PropertyInfo,
};
use bodot_core::variant::{Variant, VariantType};

pub const PROCESS_MODE_INHERIT: i64 = 0;
pub const PROCESS_MODE_PAUSABLE: i64 = 1;
pub const PROCESS_MODE_WHEN_PAUSED: i64 = 2;
pub const PROCESS_MODE_ALWAYS: i64 = 3;
pub const PROCESS_MODE_DISABLED: i64 = 4;

#[derive(Clone, Debug, Default)]
pub struct ViewportState {
    pub size: Vector2i,
}

#[derive(Clone, Debug)]
#[derive(Default)]
pub struct SceneTreeState {
    pub root: u64,
    pub current_scene: u64,
    pub frame: u64,
    pub paused: bool,
    pub quit: bool,
    pub exit_code: i64,
    /// Default 2D physics space, created on first use.
    pub space_2d: Option<bodot_core::rid::Rid>,
}

/// The process-wide default 2D space, created on first use. Nodes reach it
/// without walking to their tree, so entering the tree never locks an ancestor
/// that is already locked.
pub fn default_2d_space() -> bodot_core::rid::Rid {
    static SPACE: std::sync::Mutex<Option<bodot_core::rid::Rid>> = std::sync::Mutex::new(None);
    let mut slot = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(rid) = *slot {
        if bodot_servers::physics_2d::space_snapshot(rid).is_some() {
            return rid;
        }
    }
    let rid = bodot_servers::physics_2d::physics_server()
        .spaces
        .allocate(bodot_servers::physics_2d::Space::default());
    *slot = Some(rid);
    rid
}

/// The process-wide default 3D space, created on first use.
pub fn default_3d_space() -> bodot_core::rid::Rid {
    static SPACE: std::sync::Mutex<Option<bodot_core::rid::Rid>> = std::sync::Mutex::new(None);
    let mut slot = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(rid) = *slot {
        if bodot_servers::physics_3d::space_snapshot(rid).is_some() {
            return rid;
        }
    }
    let rid = bodot_servers::physics_3d::physics_server_3d()
        .spaces
        .allocate(bodot_servers::physics_3d::Space3D::default());
    *slot = Some(rid);
    rid
}

/// Returns the tree's default 2D space, creating it on first use.
pub fn world_2d_space(tree: &mut Object) -> bodot_core::rid::Rid {
    let rid = default_2d_space();
    if let Some(state) = tree.state_mut::<SceneTreeState>() {
        state.space_2d = Some(rid);
    }
    rid
}


fn handle_of(id: u64) -> Option<ObjectHandle> {
    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
}

fn id_of(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id()
}

/// Registers `MainLoop`, `SceneTree`, `Viewport` and `Window` (idempotent).
pub fn init_scene_tree_classes() {
    init_node_classes();
    if class_db().class_exists("SceneTree") {
        return;
    }
    register_class(ClassInfo::new("MainLoop", Some("Object")).constructor(|| Box::new(()))).unwrap();
    register_class(
        ClassInfo::new("Viewport", Some("Node"))
            .constructor(|| Box::new(ViewportState::default()))
            .property(PropertyDef {
                info: PropertyInfo::new("size", VariantType::Vector2i),
                getter: Some(viewport_get_size),
                setter: Some(viewport_set_size),
                default: Some(Variant::Vector2i(Vector2i::ZERO)),
            }),
    )
    .unwrap();
    register_class(
        ClassInfo::new("Window", Some("Viewport"))
            .constructor(|| Box::new(ViewportState::default()))
            .property(PropertyDef {
                info: PropertyInfo::new("title", VariantType::String),
                getter: Some(window_get_title),
                setter: Some(window_set_title),
                default: None,
            }),
    )
    .unwrap();
    register_class(
        ClassInfo::new("SceneTree", Some("MainLoop"))
            .constructor(|| Box::new(SceneTreeState::default()))
            .method(method("get_root", &[], VariantType::Object, m_get_root))
            .method(method("get_frame", &[], VariantType::Int, m_get_frame))
            .method(method("get_current_scene", &[], VariantType::Object, m_get_current_scene))
            .method(method(
                "change_scene_to_file",
                &[("path", VariantType::String)],
                VariantType::Int,
                m_change_scene,
            ))
            .method(method_with_defaults(
                "quit",
                &[("exit_code", VariantType::Int)],
                &[Variant::Int(0)],
                VariantType::Nil,
                m_quit,
            ))
            .method(method("process", &[("delta", VariantType::Float)], VariantType::Nil, m_process))
            .method(method(
                "physics_process",
                &[("delta", VariantType::Float)],
                VariantType::Nil,
                m_physics_process,
            ))
            .method(method("get_node_count", &[], VariantType::Int, m_get_node_count))
            .method(method("set_pause", &[("enabled", VariantType::Bool)], VariantType::Nil, m_set_pause))
            .method(method("is_paused", &[], VariantType::Bool, m_is_paused)),
    )
    .unwrap();
}

fn viewport_get_size(object: &Object) -> Variant {
    Variant::Vector2i(
        object
            .state::<ViewportState>()
            .map(|s| s.size)
            .unwrap_or(Vector2i::ZERO),
    )
}

fn viewport_set_size(object: &mut Object, value: Variant) {
    if let Variant::Vector2i(size) = value {
        if let Some(state) = object.state_mut::<ViewportState>() {
            state.size = size;
        }
    }
}

fn window_get_title(object: &Object) -> Variant {
    object.get_meta("title")
}

fn window_set_title(object: &mut Object, value: Variant) {
    object.set_meta("title", value);
}

/// Creates a `SceneTree` with a `root` `Window` already inside the tree.
pub fn create_scene_tree() -> Result<ObjectHandle> {
    init_scene_tree_classes();
    let tree = class_db().instantiate("SceneTree").ok_or(Error::InvalidData)?;
    let root = class_db().instantiate("Window").ok_or(Error::InvalidData)?;
    {
        let mut root_obj = root.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(node) = root_obj.node_mut() {
            node.name = "root".to_string();
        }
        root_obj.set_meta("scene_tree", Variant::Object(id_of(&tree)));
    }
    set_in_tree(&root, true);
    {
        let mut tree_obj = tree.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = tree_obj.state_mut::<SceneTreeState>() {
            state.root = id_of(&root);
        }
    }
    Ok(tree)
}

fn state_of(object: &Object) -> Result<&SceneTreeState> {
    object.state::<SceneTreeState>().ok_or(Error::InvalidParameter)
}

fn state_of_mut(object: &mut Object) -> Result<&mut SceneTreeState> {
    object.state_mut::<SceneTreeState>().ok_or(Error::InvalidParameter)
}

fn m_get_root(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Object(state_of(object).map_err(|e| format!("{e:?}"))?.root))
}

fn m_get_frame(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(
        state_of(object).map_err(|e| format!("{e:?}"))?.frame as i64,
    ))
}

fn m_get_current_scene(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Object(
        state_of(object).map_err(|e| format!("{e:?}"))?.current_scene,
    ))
}

fn m_get_node_count(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let root = state_of(object).map_err(|e| format!("{e:?}"))?.root;
    let mut count = 0;
    if let Some(root) = handle_of(root) {
        let mut stack = vec![root];
        while let Some(handle) = stack.pop() {
            count += 1;
            if let Ok(obj) = handle.lock() {
                if let Some(node) = obj.node() {
                    stack.extend(node.children.iter().filter_map(|id| handle_of(*id)));
                }
            }
        }
    }
    Ok(Variant::Int(count))
}

fn m_quit(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let code = args.first().map(|v| v.as_int()).unwrap_or(0);
    let state = state_of_mut(object).map_err(|e| format!("{e:?}"))?;
    state.quit = true;
    state.exit_code = code;
    Ok(Variant::Nil)
}

fn m_set_pause(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let enabled = args.first().map(|v| v.as_bool()).unwrap_or(false);
    state_of_mut(object).map_err(|e| format!("{e:?}"))?.paused = enabled;
    Ok(Variant::Nil)
}

fn m_is_paused(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(
        state_of(object).map_err(|e| format!("{e:?}"))?.paused,
    ))
}

fn m_change_scene(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let path = args
        .first()
        .map(|v| v.as_string().to_string())
        .unwrap_or_default();
    change_scene(object, &path).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Int(0))
}

fn m_process(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let delta = args.first().map(|v| v.as_float()).unwrap_or(0.0);
    tick(object, delta, false).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Nil)
}

fn m_physics_process(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let delta = args.first().map(|v| v.as_float()).unwrap_or(0.0);
    tick(object, delta, true).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Nil)
}

/// Loads a scene and replaces the current one (deferred deletion of the old).
pub fn change_scene(tree: &mut Object, path: &str) -> Result<()> {
    let new_root = crate::packed_scene::load_scene(path)?;
    let root_id = state_of(tree)?.root;
    let old = state_of(tree)?.current_scene;
    let root = handle_of(root_id).ok_or(Error::InvalidData)?;
    {
        let mut root_obj = root.lock().unwrap_or_else(|e| e.into_inner());
        if old != 0 {
            if let Some(old_handle) = handle_of(old) {
                crate::node::remove_child_handle(&mut root_obj, &old_handle);
                old_handle
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .queue_free();
            }
        }
        crate::node::attach_child(&mut root_obj, &new_root)?;
    }
    {
        let mut new_obj = new_root.lock().unwrap_or_else(|e| e.into_inner());
        new_obj.set_path(path);
        if let Some(node) = new_obj.node_mut() {
            node.scene_file_path = path.to_string();
        }
    }
    let state = state_of_mut(tree)?;
    state.current_scene = id_of(&new_root);
    Ok(())
}

/// The root of the parent chain that starts at `parent`.
fn root_from(parent: Option<u64>) -> Option<u64> {
    let mut current = parent?;
    loop {
        let handle = handle_of(current)?;
        let next = {
            let object = handle.lock().unwrap_or_else(|e| e.into_inner());
            object.node()?.parent
        };
        match next {
            Some(parent) => current = parent,
            None => return Some(current),
        }
    }
}

/// The `SceneTree` owning `id`, read from the root node's `scene_tree` meta.
pub fn tree_of_id(id: u64) -> Option<ObjectHandle> {
    let parent = {
        let handle = handle_of(id)?;
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        object.node()?.parent
    };
    let root_id = match parent {
        Some(parent) => root_from(Some(parent))?,
        None => id,
    };
    let tree = {
        let root = handle_of(root_id)?;
        let object = root.lock().unwrap_or_else(|e| e.into_inner());
        object.get_meta("scene_tree")
    };
    match tree {
        Variant::Object(tree_id) if tree_id != 0 => handle_of(tree_id),
        _ => None,
    }
}

/// Whether the tree owning `root` is paused, for a root whose lock we hold.
fn paused_of_root_object(root: &Object) -> bool {
    let Variant::Object(tree_id) = root.get_meta("scene_tree") else {
        return false;
    };
    handle_of(tree_id)
        .and_then(|tree| {
            tree.lock()
                .unwrap_or_else(|e| e.into_inner())
                .state::<SceneTreeState>()
                .map(|state| state.paused)
        })
        .unwrap_or(false)
}

/// [`paused_of_root_object`] for a root looked up by id.
fn paused_of_root(root_id: u64) -> bool {
    let Some(root) = handle_of(root_id) else {
        return false;
    };
    let object = root.lock().unwrap_or_else(|e| e.into_inner());
    paused_of_root_object(&object)
}

/// `mode` with `PROCESS_MODE_INHERIT` resolved through `parent`'s ancestors.
/// The topmost node inherits `PROCESS_MODE_PAUSABLE`, as upstream's root does.
fn resolve_process_mode(mode: i64, parent: Option<u64>) -> i64 {
    let mut mode = mode;
    let mut parent = parent;
    while mode == PROCESS_MODE_INHERIT {
        let Some(id) = parent else {
            return PROCESS_MODE_PAUSABLE;
        };
        let Some(handle) = handle_of(id) else {
            return PROCESS_MODE_PAUSABLE;
        };
        let (next_mode, next_parent) = {
            let object = handle.lock().unwrap_or_else(|e| e.into_inner());
            match object.node() {
                Some(node) => (node.process_mode, node.parent),
                None => return PROCESS_MODE_PAUSABLE,
            }
        };
        mode = next_mode;
        parent = next_parent;
    }
    mode
}

fn allows_process(mode: i64, paused: bool) -> bool {
    match mode {
        PROCESS_MODE_DISABLED => false,
        PROCESS_MODE_ALWAYS => true,
        PROCESS_MODE_WHEN_PAUSED => paused,
        _ => !paused,
    }
}

/// Effective process mode of `id` (`INHERIT` resolved through its ancestors).
pub fn effective_process_mode(id: u64) -> i64 {
    let Some(handle) = handle_of(id) else {
        return PROCESS_MODE_PAUSABLE;
    };
    let (mode, parent) = {
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        match object.node() {
            Some(node) => (node.process_mode, node.parent),
            None => return PROCESS_MODE_PAUSABLE,
        }
    };
    resolve_process_mode(mode, parent)
}

/// [`can_process_object`] for a known pause state. Never touches the
/// `SceneTree`, so it is safe while the tree lock is held (as `tick` does).
pub fn can_process_with(object: &Object, paused: bool) -> bool {
    let Some(node) = object.node() else {
        return false;
    };
    if !node.in_tree {
        // Nodes that never entered a tree (headless `--run-script` harness)
        // are driven by the VM directly; nodes that left one stop processing.
        return !node.tree_entered;
    }
    allows_process(resolve_process_mode(node.process_mode, node.parent), paused)
}

/// `true` when `object` receives process notifications right now: in the tree
/// and its process mode allows it for the current pause state.
///
/// Takes `&Object` because callers usually hold its lock; ancestors are looked
/// up by id instead of being re-locked through a handle.
pub fn can_process_object(object: &Object) -> bool {
    let Some(node) = object.node() else {
        return false;
    };
    if !node.in_tree {
        return !node.tree_entered;
    }
    // The root is `object` itself when it has no parent: read its meta through
    // the lock we already hold instead of re-locking it.
    let paused = match node.parent {
        Some(parent) => match root_from(Some(parent)) {
            Some(root) => paused_of_root(root),
            None => return false,
        },
        None => paused_of_root_object(object),
    };
    can_process_with(object, paused)
}

/// [`can_process_object`] for an id (locks the object).
pub fn can_process_id(id: u64) -> bool {
    let Some(handle) = handle_of(id) else {
        return false;
    };
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    can_process_object(&object)
}

thread_local! {
    static FRAME_DELTA: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// The delta of the frame currently being processed (0 outside `tick`).
pub fn frame_delta() -> f64 {
    FRAME_DELTA.with(|delta| delta.get())
}

/// One main-loop iteration: notifications, deferred calls, deletions.
pub fn tick(tree: &mut Object, delta: f64, physics: bool) -> Result<()> {
    FRAME_DELTA.with(|frame| frame.set(delta));
    if physics {
        world_2d_space(tree);
        crate::physics_2d_nodes::flush_dirty_shapes();
        bodot_servers::physics_2d::space::step(delta as f32);
        default_3d_space();
        crate::physics_3d_nodes::flush_dirty_shapes_3d();
        crate::joints_3d::flush_joints();
        bodot_servers::physics_3d::step(delta as f32);
    }
    let root = state_of(tree)?.root;
    let paused = state_of(tree)?.paused;
    let Some(root) = handle_of(root) else {
        return Err(Error::InvalidData);
    };
    let mut order = Vec::new();
    collect_preorder(&root, &mut order);
    for id in order {
        let Some(handle) = handle_of(id) else { continue };
        let mut obj = handle.lock().unwrap_or_else(|e| e.into_inner());
        if can_process_with(&obj, paused) {
            obj.notification(if physics {
                NOTIFICATION_PHYSICS_PROCESS
            } else {
                NOTIFICATION_PROCESS
            });
        }
    }
    bodot_core::object::ObjectDb::flush_deferred_calls();
    bodot_core::object::ObjectDb::flush_queued_deletions();
    if !physics {
        state_of_mut(tree)?.frame += 1;
    }
    Ok(())
}

fn collect_preorder(handle: &ObjectHandle, out: &mut Vec<u64>) {
    let (id, children) = {
        let obj = handle.lock().unwrap_or_else(|e| e.into_inner());
        (
            obj.get_instance_id().get_id(),
            obj.node().map(|n| n.children.clone()).unwrap_or_default(),
        )
    };
    out.push(id);
    for child in children {
        if let Some(child) = handle_of(child) {
            collect_preorder(&child, out);
        }
    }
}

/// True once `quit()` has been called.
pub fn should_quit(tree: &Object) -> bool {
    tree.state::<SceneTreeState>().map(|s| s.quit).unwrap_or(true)
}

pub fn exit_code(tree: &Object) -> i64 {
    tree.state::<SceneTreeState>()
        .map(|s| s.exit_code)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::make_node;
    use std::sync::atomic::{AtomicI64, Ordering};

    static PROCESS_COUNT: AtomicI64 = AtomicI64::new(0);

    #[derive(Default)]
    struct CounterState;

    fn counter_notification(_object: &mut Object, what: i32) {
        if what == NOTIFICATION_PROCESS {
            PROCESS_COUNT.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn register_counter() {
        init_scene_tree_classes();
        if class_db().class_exists("CounterNode") {
            return;
        }
        register_class(
            ClassInfo::new("CounterNode", Some("Node"))
                .constructor(|| Box::new(CounterState))
                .notification_handler(counter_notification),
        )
        .unwrap();
    }

    #[test]
    fn tree_creates_root_window() {
        let _guard = crate::test_serial();
        let tree = create_scene_tree().unwrap();
        let tree_obj = tree.lock().unwrap();
        let root_id = tree_obj.state::<SceneTreeState>().unwrap().root;
        assert_ne!(root_id, 0);
        drop(tree_obj);
        let root = handle_of(root_id).unwrap();
        let root_obj = root.lock().unwrap();
        assert_eq!(root_obj.get_class().to_string(), "Window");
        assert_eq!(root_obj.node().unwrap().name, "root");
        assert!(root_obj.node().unwrap().in_tree);
    }

    #[test]
    fn nodes_enter_and_leave_the_tree() {
        let _guard = crate::test_serial();
        let tree = create_scene_tree().unwrap();
        let root_id = tree.lock().unwrap().state::<SceneTreeState>().unwrap().root;
        let root = handle_of(root_id).unwrap();
        let child = make_node("Node", "Child").unwrap();
        assert!(!child.lock().unwrap().node().unwrap().in_tree);
        {
            let mut root_obj = root.lock().unwrap();
            crate::node::attach_child(&mut root_obj, &child).unwrap();
        }
        assert!(child.lock().unwrap().node().unwrap().in_tree);
        let tree_id = {
            let mut child_obj = child.lock().unwrap();
            child_obj.call("get_tree", &[]).unwrap()
        };
        assert_eq!(tree_id, Variant::Object(id_of(&tree)));
        {
            let mut root_obj = root.lock().unwrap();
            crate::node::remove_child_handle(&mut root_obj, &child);
        }
        assert!(!child.lock().unwrap().node().unwrap().in_tree);
    }

    #[test]
    fn process_notifies_nodes_and_advances_frame() {
        let _guard = crate::test_serial();
        register_counter();
        let tree = create_scene_tree().unwrap();
        let root_id = tree.lock().unwrap().state::<SceneTreeState>().unwrap().root;
        let root = handle_of(root_id).unwrap();
        let counter = make_node("CounterNode", "Counter").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            crate::node::attach_child(&mut root_obj, &counter).unwrap();
        }
        PROCESS_COUNT.store(0, Ordering::SeqCst);
        {
            let mut tree_obj = tree.lock().unwrap();
            tree_obj.call("process", &[Variant::Float(1.0 / 60.0)]).unwrap();
            tree_obj.call("process", &[Variant::Float(1.0 / 60.0)]).unwrap();
            assert_eq!(tree_obj.call("get_frame", &[]).unwrap(), Variant::Int(2));
        }
        assert_eq!(PROCESS_COUNT.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn paused_tree_skips_pausable_nodes() {
        let _guard = crate::test_serial();
        register_counter();
        let tree = create_scene_tree().unwrap();
        let root_id = tree.lock().unwrap().state::<SceneTreeState>().unwrap().root;
        let root = handle_of(root_id).unwrap();
        let counter = make_node("CounterNode", "Counter").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            crate::node::attach_child(&mut root_obj, &counter).unwrap();
        }
        PROCESS_COUNT.store(0, Ordering::SeqCst);
        {
            let mut tree_obj = tree.lock().unwrap();
            tree_obj.call("set_pause", &[Variant::Bool(true)]).unwrap();
            tree_obj.call("process", &[Variant::Float(0.016)]).unwrap();
        }
        assert_eq!(PROCESS_COUNT.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn queued_free_removes_node_after_tick() {
        let _guard = crate::test_serial();
        let tree = create_scene_tree().unwrap();
        let root_id = tree.lock().unwrap().state::<SceneTreeState>().unwrap().root;
        let root = handle_of(root_id).unwrap();
        let child = make_node("Node", "Doomed").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            crate::node::attach_child(&mut root_obj, &child).unwrap();
        }
        {
            let mut child_obj = child.lock().unwrap();
            child_obj.call("queue_free", &[]).unwrap();
        }
        {
            let mut tree_obj = tree.lock().unwrap();
            tree_obj.call("process", &[Variant::Float(0.016)]).unwrap();
        }
        let root_obj = root.lock().unwrap();
        assert!(root_obj.node().unwrap().children.is_empty());
        assert!(!root_obj.node().unwrap().child_names.values().any(|n| n == "Doomed"));
    }

    #[test]
    fn quit_records_exit_code() {
        let _guard = crate::test_serial();
        let tree = create_scene_tree().unwrap();
        let mut tree_obj = tree.lock().unwrap();
        tree_obj.call("quit", &[Variant::Int(3)]).unwrap();
        assert!(should_quit(&tree_obj));
        assert_eq!(exit_code(&tree_obj), 3);
    }

    #[test]
    fn change_scene_replaces_current_scene() {
        let _guard = crate::test_serial();
        register_counter();
        let dir = std::env::temp_dir().join(format!("bodot-tree-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        bodot_core::io::fs::set_project_dir(&dir);
        let text = "[gd_scene load_steps=2 format=3]\n\n[node name=\"Level\" type=\"Node\"]\n";
        bodot_core::io::fs::FileAccess::write_file("res://level.tscn", text.as_bytes()).unwrap();
        bodot_core::io::resource_loader::ResourceLoader::clear_cache();

        let tree = create_scene_tree().unwrap();
        {
            let mut tree_obj = tree.lock().unwrap();
            let result = tree_obj.call(
                "change_scene_to_file",
                &[Variant::String(bodot_core::string::GString::from_utf8(
                    "res://level.tscn",
                ))],
            );
            assert_eq!(result.unwrap(), Variant::Int(0));
            let current = tree_obj.call("get_current_scene", &[]).unwrap();
            let Variant::Object(id) = current else { panic!("expected scene") };
            let scene = handle_of(id).unwrap();
            let scene_obj = scene.lock().unwrap();
            assert_eq!(scene_obj.node().unwrap().name, "Level");
            assert!(scene_obj.node().unwrap().in_tree);
        }
    }
}
