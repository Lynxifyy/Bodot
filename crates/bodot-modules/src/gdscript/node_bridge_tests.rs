//! Node bridge tests: GDScript attached to real engine nodes.

use std::sync::Arc;

use bodot_core::object::ObjectHandle;
use bodot_core::variant::Variant;
use bodot_scene::{make_node, NOTIFICATION_READY};

use crate::gdscript::bytecode::CompiledScript;
use crate::gdscript::compiler::{compile, compile_with_id};
use crate::gdscript::parser::parse;
use crate::gdscript::vm::Vm;

fn compiled(source: &str) -> Arc<CompiledScript> {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected parse errors: {errors:?}");
    Arc::new(compile(&script).expect("compile"))
}

fn node(class: &str, name: &str) -> ObjectHandle {
    make_node(class, name).expect("node")
}

#[test]
fn attaches_scripts_and_dispatches_ready() {
    let root = node("Node", "Root");
    let mut vm = Vm::new();
    vm.attach_script(
        &root,
        compiled("extends Node\n\nfunc _ready() -> void:\n\tprint(\"ready on \", name)\n"),
    )
    .expect("attach");

    assert!(vm.has_script(&root));
    let ran = vm.notification(&root, NOTIFICATION_READY).expect("ready");
    assert!(ran);
    assert_eq!(vm.take_output(), vec!["ready on Root"]);
}

#[test]
fn scripts_read_and_write_native_properties() {
    let root = node("Node", "Root");
    let mut vm = Vm::new();
    vm.attach_script(
        &root,
        compiled(
            "extends Node\n\nvar visits := 0\n\nfunc _ready() -> void:\n\tname = \"Renamed\"\n\tvisits += 1\n\tprint(name, \" \", visits)\n",
        ),
    )
    .expect("attach");

    vm.notification(&root, NOTIFICATION_READY).expect("ready");
    assert_eq!(vm.take_output(), vec!["Renamed 1"]);
    assert_eq!(
        root.lock().unwrap().node().map(|node| node.name.clone()),
        Some("Renamed".to_string())
    );
}

#[test]
fn scripts_call_native_methods() {
    let root = node("Node", "Root");
    let child = node("Node", "Child");
    let mut vm = Vm::new();
    vm.attach_script(
        &root,
        compiled(
            "extends Node\n\nfunc _ready() -> void:\n\tvar other = get_node(\"Child\")\n\tprint(other.name)\n",
        ),
    )
    .expect("attach");

    let child_id = child.lock().unwrap().get_instance_id().get_id();
    root.lock()
        .unwrap()
        .call("add_child", &[Variant::Object(child_id)])
        .expect("add_child");

    vm.notification(&root, NOTIFICATION_READY).expect("ready");
    assert_eq!(vm.take_output(), vec!["Child"]);
}

#[test]
fn process_callbacks_receive_delta() {
    let root = node("Node", "Root");
    let mut vm = Vm::new();
    vm.attach_script(
        &root,
        compiled(
            "extends Node\n\nvar total := 0.0\n\nfunc _process(delta: float) -> void:\n\ttotal += delta\n\tprint(total)\n",
        ),
    )
    .expect("attach");

    assert!(vm.process(&root, 0.5).expect("process"));
    assert!(vm.process(&root, 0.25).expect("process"));
    assert_eq!(vm.take_output(), vec!["0.5", "0.75"]);
}

#[test]
fn detaching_removes_the_script() {
    let root = node("Node", "Root");
    let mut vm = Vm::new();
    vm.attach_script(
        &root,
        compiled("extends Node\n\nfunc _ready() -> void:\n\tprint(\"ready\")\n"),
    )
    .expect("attach");
    assert!(vm.detach_script(&root));
    assert!(!vm.has_script(&root));
    assert!(!vm.notification(&root, NOTIFICATION_READY).expect("ready"));
    assert!(vm.take_output().is_empty());
}

fn temp_project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bodot-node-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp project");
    dir
}

#[test]
fn instantiate_on_node_uses_the_native_base_of_the_chain() {
    let dir = temp_project("chain");
    std::fs::write(
        dir.join("base.gd"),
        "extends Node\n\nfunc label() -> String:\n\treturn \"base:\" + name\n",
    )
    .expect("write base");
    std::fs::write(
        dir.join("child.gd"),
        "extends \"res://base.gd\"\n\nfunc _ready() -> void:\n\tprint(\"ready \", label())\n",
    )
    .expect("write child");

    let source = std::fs::read_to_string(dir.join("child.gd")).expect("read child");
    let (script, errors) = parse(&source);
    assert!(errors.is_empty(), "{errors:?}");
    let compiled = Arc::new(compile_with_id(&script, "child.gd").expect("compile"));

    let mut vm = Vm::new();
    vm.set_project_root(dir.clone());
    assert_eq!(vm.native_base_class(compiled.clone()), Some("Node".to_string()));
    let instance = vm.instantiate_on_node(compiled, "Hero").expect("instantiate");
    vm.ready(&instance).expect("ready");
    assert_eq!(vm.take_output(), vec!["ready base:Hero"]);

    let _ = std::fs::remove_dir_all(&dir);
}
