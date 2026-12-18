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
    node.lock().unwrap().set("script", Variant::Object(script_id));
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
    with_script(&root, "extends Node\n\nfunc _ready() -> void:\n\tprint(\"parent\")\n");
    with_script(&child, "extends Node\n\nfunc _ready() -> void:\n\tprint(\"child\")\n");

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
    assert_eq!(
        vm.take_output(),
        vec!["A 1 0.5", "A 2 0.5", "physics B"]
    );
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
