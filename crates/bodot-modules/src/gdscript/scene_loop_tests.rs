//! Scene-loop tests: `Object.script` GDScript resources attached to a node tree,
//! `_ready` dispatch and per-frame `_process`/`_physics_process` ticks.

use bodot_core::object::ObjectHandle;
use bodot_core::variant::Variant;
use bodot_scene::make_node;

use crate::gdscript::script_resource::new_gdscript;
use crate::gdscript::vm::Vm;

fn node(class: &str, name: &str) -> ObjectHandle {
    make_node(class, name).expect("node")
}

fn with_script(node: &ObjectHandle, source: &str) {
    let script = new_gdscript(source, "").expect("script");
    let script_id = script.lock().unwrap().get_instance_id().get_id();
    node.lock()
        .unwrap()
        .set("script", Variant::Object(script_id));
}

fn add_child(parent: &ObjectHandle, child: &ObjectHandle) {
    let child_id = child.lock().unwrap().get_instance_id().get_id();
    parent
        .lock()
        .unwrap()
        .call("add_child", &[Variant::Object(child_id)])
        .expect("add_child");
}

#[test]
fn attach_script_object_runs_ready() {
    let root = node("Node", "Root");
    with_script(
        &root,
        "extends Node\n\nfunc _ready() -> void:\n\tprint(\"ready \", name)\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&root).expect("attach"));
    assert!(vm.has_script(&root));
    assert_eq!(vm.ready_all().expect("ready"), 1);
    assert_eq!(vm.take_output(), vec!["ready Root"]);
    assert_eq!(vm.ready_all().expect("ready again"), 0);
}

#[test]
fn attach_tree_scripts_attaches_children() {
    let root = node("Node", "Root");
    let child = node("Node", "Child");
    add_child(&root, &child);
    with_script(
        &root,
        "extends Node\n\nfunc _ready() -> void:\n\tprint(\"parent\")\n",
    );
    with_script(
        &child,
        "extends Node\n\nfunc _ready() -> void:\n\tprint(\"child\")\n",
    );

    let mut vm = Vm::new();
    assert_eq!(vm.attach_tree_scripts(&root).expect("attach tree"), 2);
    assert_eq!(vm.ready_all().expect("ready"), 2);
    assert_eq!(vm.take_output(), vec!["child", "parent"]);
}

#[test]
fn process_all_ticks_every_frame() {
    let a = node("Node", "A");
    let b = node("Node", "B");
    let quiet = node("Node", "Quiet");
    with_script(
        &a,
        "extends Node\n\nvar frames := 0\n\nfunc _process(delta: float) -> void:\n\tframes += 1\n\tprint(name, \" \", frames, \" \", delta)\n",
    );
    with_script(
        &b,
        "extends Node\n\nfunc _physics_process(delta: float) -> void:\n\tprint(\"physics \", name)\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&a).expect("a"));
    assert!(vm.attach_script_object(&b).expect("b"));
    assert!(!vm.attach_script_object(&quiet).expect("quiet"));

    assert_eq!(vm.process_all(0.5).expect("process"), 1);
    assert_eq!(vm.process_all(0.5).expect("process"), 1);
    assert_eq!(vm.physics_process_all(1.0 / 60.0).expect("physics"), 1);
    assert_eq!(vm.take_output(), vec!["A 1 0.5", "A 2 0.5", "physics B"]);
}

#[test]
fn ready_runs_before_process_in_the_driven_loop() {
    let root = node("Node", "Root");
    with_script(
        &root,
        "extends Node\n\nfunc _ready() -> void:\n\tprint(\"ready\")\n\nfunc _process(delta: float) -> void:\n\tprint(\"tick\")\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&root).expect("attach"));
    vm.ready_all().expect("ready");
    for _ in 0..2 {
        vm.process_all(1.0 / 60.0).expect("process");
    }
    assert_eq!(vm.take_output(), vec!["ready", "tick", "tick"]);
}

#[test]
fn set_process_false_skips_process_but_keeps_ready() {
    let root = node("Node", "Root");
    with_script(
        &root,
        "extends Node\n\nvar frames := 0\n\nfunc _ready() -> void:\n\tset_process(false)\n\tprint(\"ready \", is_processing())\n\nfunc _process(delta: float) -> void:\n\tframes += 1\n\tprint(\"frame \", frames)\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&root).expect("attach"));
    assert_eq!(vm.ready_all().expect("ready"), 1);
    assert_eq!(vm.process_all(0.5).expect("process"), 0);
    assert_eq!(vm.take_output(), vec!["ready false"]);
}

#[test]
fn set_physics_process_false_skips_physics_only() {
    let root = node("Node", "Root");
    with_script(
        &root,
        "extends Node\n\nfunc _ready() -> void:\n\tset_physics_process(false)\n\tprint(\"ready \", is_physics_processing())\n\nfunc _physics_process(delta: float) -> void:\n\tprint(\"physics\")\n\nfunc _process(delta: float) -> void:\n\tprint(\"process\")\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&root).expect("attach"));
    assert_eq!(vm.ready_all().expect("ready"), 1);
    assert_eq!(vm.physics_process_all(0.5).expect("physics"), 0);
    assert_eq!(vm.process_all(0.5).expect("process"), 1);
    assert_eq!(vm.take_output(), vec!["ready false", "process"]);
}

#[test]
fn process_flags_can_be_reenabled() {
    let root = node("Node", "Root");
    with_script(
        &root,
        "extends Node\n\nvar frames := 0\n\nfunc _process(delta: float) -> void:\n\tframes += 1\n\tprint(\"frame \", frames)\n\tset_process(false)\n\nfunc _physics_process(delta: float) -> void:\n\tset_process(true)\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&root).expect("attach"));
    assert_eq!(vm.ready_all().expect("ready"), 0);
    assert_eq!(vm.process_all(0.5).expect("first"), 1);
    assert_eq!(vm.process_all(0.5).expect("gated"), 0);
    assert_eq!(vm.physics_process_all(0.5).expect("reenable"), 1);
    assert_eq!(vm.process_all(0.5).expect("second"), 1);
    assert_eq!(vm.take_output(), vec!["frame 1", "frame 2"]);
}

#[test]
fn scripted_scene_tree_can_quit_the_loop() {
    let tree = bodot_scene::scene_tree::create_scene_tree().expect("tree");
    with_script(
        &tree,
        "extends SceneTree\n\nvar frames := 0\n\nfunc _process(delta: float) -> bool:\n\tframes += 1\n\tprint(\"tick \", frames)\n\treturn frames >= 2\n",
    );

    let mut vm = Vm::new();
    assert_eq!(
        vm.main_loop_process(&tree, 0.5).expect("first"),
        Some(false)
    );
    assert_eq!(
        vm.main_loop_process(&tree, 0.5).expect("second"),
        Some(true)
    );
    assert_eq!(vm.take_output(), vec!["tick 1", "tick 2"]);
}

#[test]
fn scene_tree_without_script_keeps_the_default_loop() {
    let tree = bodot_scene::scene_tree::create_scene_tree().expect("tree");
    let mut vm = Vm::new();
    assert_eq!(vm.main_loop_process(&tree, 0.5).expect("loop"), None);
    assert!(vm.take_output().is_empty());
}

/// Root node of a fresh `SceneTree`, so the tests below run "in tree".
fn tree_root() -> (ObjectHandle, ObjectHandle) {
    let tree = bodot_scene::scene_tree::create_scene_tree().expect("tree");
    let root_id = tree
        .lock()
        .unwrap()
        .state::<bodot_scene::scene_tree::SceneTreeState>()
        .expect("state")
        .root;
    let root = bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(root_id))
        .expect("root");
    (tree, root)
}

fn set_pause(tree: &ObjectHandle, paused: bool) {
    tree.lock()
        .unwrap()
        .call("set_pause", &[Variant::Bool(paused)])
        .expect("set_pause");
}

#[test]
fn process_mode_disabled_stops_process() {
    let (_tree, root) = tree_root();
    let node = node("Node", "Frozen");
    add_child(&root, &node);
    with_script(
        &node,
        "extends Node\n\nfunc _ready() -> void:\n\tprocess_mode = PROCESS_MODE_DISABLED\n\tprint(\"can_process \", can_process())\n\nfunc _process(delta: float) -> void:\n\tprint(\"frame\")\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&node).expect("attach"));
    assert_eq!(vm.ready_all().expect("ready"), 1);
    assert_eq!(vm.process_all(0.5).expect("process"), 0);
    assert_eq!(vm.take_output(), vec!["can_process false"]);
}

#[test]
fn paused_tree_only_runs_always_and_when_paused() {
    let (tree, root) = tree_root();
    let pausable = node("Node", "Pausable");
    let always = node("Node", "Always");
    let when_paused = node("Node", "WhenPaused");
    add_child(&root, &pausable);
    add_child(&root, &always);
    add_child(&root, &when_paused);
    with_script(
        &pausable,
        "extends Node\n\nfunc _ready() -> void:\n\tprint(\"pausable \", can_process())\n\nfunc _process(delta: float) -> void:\n\tprint(\"pausable frame\")\n",
    );
    with_script(
        &always,
        "extends Node\n\nfunc _ready() -> void:\n\tprocess_mode = PROCESS_MODE_ALWAYS\n\nfunc _process(delta: float) -> void:\n\tprint(\"always frame\")\n",
    );
    with_script(
        &when_paused,
        "extends Node\n\nfunc _ready() -> void:\n\tprocess_mode = PROCESS_MODE_WHEN_PAUSED\n\nfunc _process(delta: float) -> void:\n\tprint(\"when_paused frame\")\n",
    );

    let mut vm = Vm::new();
    for handle in [&pausable, &always, &when_paused] {
        assert!(vm.attach_script_object(handle).expect("attach"));
    }
    assert_eq!(vm.ready_all().expect("ready"), 3);
    assert_eq!(vm.take_output(), vec!["pausable true"]);

    assert_eq!(vm.process_all(0.5).expect("running"), 2);
    assert_eq!(
        vm.take_output(),
        vec!["pausable frame", "always frame"],
        "WHEN_PAUSED stays idle while the tree runs"
    );

    set_pause(&tree, true);
    assert_eq!(vm.process_all(0.5).expect("paused"), 2);
    assert_eq!(
        vm.take_output(),
        vec!["always frame", "when_paused frame"],
        "PAUSABLE stops while paused, ALWAYS keeps running"
    );
}

#[test]
fn process_mode_inherits_from_the_parent() {
    let (_tree, root) = tree_root();
    let parent = node("Node", "Parent");
    add_child(&root, &parent);
    parent
        .lock()
        .unwrap()
        .set("process_mode", Variant::Int(4)); // PROCESS_MODE_DISABLED
    let child = node("Node", "Child");
    add_child(&parent, &child);
    with_script(
        &child,
        "extends Node\n\nfunc _ready() -> void:\n\tprint(\"mode \", process_mode, \" \", can_process())\n\nfunc _process(delta: float) -> void:\n\tprint(\"frame\")\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&child).expect("attach"));
    assert_eq!(vm.ready_all().expect("ready"), 1);
    assert_eq!(vm.process_all(0.5).expect("process"), 0);
    assert_eq!(
        vm.take_output(),
        vec!["mode 0 false"],
        "the child keeps INHERIT but inherits DISABLED"
    );
}

#[test]
fn nodes_that_leave_the_tree_stop_processing() {
    let (_tree, root) = tree_root();
    let node = node("Node", "Leaver");
    add_child(&root, &node);
    with_script(
        &node,
        "extends Node\n\nfunc _process(delta: float) -> void:\n\tprint(\"frame\")\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&node).expect("attach"));
    assert_eq!(vm.ready_all().expect("ready"), 0);
    assert_eq!(vm.process_all(0.5).expect("in tree"), 1);

    let node_id = node.lock().unwrap().get_instance_id().get_id();
    root.lock()
        .unwrap()
        .call("remove_child", &[Variant::Object(node_id)])
        .expect("remove_child");
    assert_eq!(vm.process_all(0.5).expect("out of tree"), 0);
    assert_eq!(vm.take_output(), vec!["frame"]);
}

#[test]
fn physics_process_honours_process_mode() {
    let (_tree, root) = tree_root();
    let node = node("Node", "Frozen");
    add_child(&root, &node);
    with_script(
        &node,
        "extends Node\n\nfunc _ready() -> void:\n\tprocess_mode = PROCESS_MODE_DISABLED\n\nfunc _physics_process(delta: float) -> void:\n\tprint(\"physics\")\n",
    );

    let mut vm = Vm::new();
    assert!(vm.attach_script_object(&node).expect("attach"));
    assert_eq!(vm.ready_all().expect("ready"), 1);
    assert_eq!(vm.physics_process_all(0.5).expect("physics"), 0);
    assert!(vm.take_output().is_empty());
}
