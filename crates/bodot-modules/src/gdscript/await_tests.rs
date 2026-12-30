//! Coroutine tests: `await` suspends a frame until a signal fires or a called
//! coroutine finishes, then resumes with the awaited value.

use std::sync::Arc;

use bodot_core::object::ObjectHandle;
use bodot_core::string::GString;
use bodot_core::variant::Variant;
use bodot_scene::{make_node, NOTIFICATION_READY};

use crate::gdscript::bytecode::CompiledScript;
use crate::gdscript::compiler::compile;
use crate::gdscript::parser::parse;
use crate::gdscript::vm::Vm;

fn compiled(source: &str) -> Arc<CompiledScript> {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected parse errors: {errors:?}");
    Arc::new(compile(&script).expect("compile"))
}

fn setup(source: &str) -> (Vm, ObjectHandle, Variant) {
    let node = make_node("Node", "Root").expect("node");
    let mut vm = Vm::new();
    vm.attach_script(&node, compiled(source)).expect("attach");
    let id = node.lock().unwrap().get_instance_id().get_id();
    (vm, node, Variant::Object(id))
}

fn emit(vm: &mut Vm, instance: &Variant, signal: &str) {
    vm.call_method(
        instance,
        "emit_signal",
        vec![Variant::String(GString::from_utf8(signal))],
    )
    .expect("emit_signal");
}

#[test]
fn await_suspends_until_the_signal_fires() {
    let (mut vm, node, instance) = setup(
        "extends Node\n\nsignal done\n\nfunc _ready() -> void:\n\tprint(\"before\")\n\tawait done\n\tprint(\"after\")\n",
    );
    vm.notification(&node, NOTIFICATION_READY).expect("ready");
    assert_eq!(vm.take_output(), vec!["before"]);
    assert_eq!(vm.suspended_count(), 1);

    emit(&mut vm, &instance, "done");
    assert_eq!(vm.take_output(), vec!["after"]);
    assert_eq!(vm.suspended_count(), 0);
}

#[test]
fn await_resumes_through_signal_emit() {
    let (mut vm, node, instance) = setup(
        "extends Node\n\nsignal done\n\nfunc _ready() -> void:\n\tawait done\n\tprint(\"resumed\")\n\nfunc fire() -> void:\n\tdone.emit()\n",
    );
    vm.notification(&node, NOTIFICATION_READY).expect("ready");
    assert!(vm.take_output().is_empty());

    vm.call_method(&instance, "fire", Vec::new()).expect("fire");
    assert_eq!(vm.take_output(), vec!["resumed"]);
}

#[test]
fn await_coroutine_call_waits_for_it() {
    let (mut vm, node, instance) = setup(
        "extends Node\n\nsignal done\n\nfunc inner() -> int:\n\tawait done\n\tprint(\"inner\")\n\treturn 7\n\nfunc _ready() -> void:\n\tprint(\"start\")\n\tvar value = await inner()\n\tprint(\"outer \", value)\n",
    );
    vm.notification(&node, NOTIFICATION_READY).expect("ready");
    assert_eq!(vm.take_output(), vec!["start"]);
    assert_eq!(vm.suspended_count(), 2);

    emit(&mut vm, &instance, "done");
    assert_eq!(vm.take_output(), vec!["inner", "outer 7"]);
    assert_eq!(vm.suspended_count(), 0);
}

#[test]
fn await_plain_value_continues_immediately() {
    let (mut vm, node, _instance) = setup(
        "extends Node\n\nfunc _ready() -> void:\n\tvar value = await 5\n\tprint(\"value \", value)\n",
    );
    vm.notification(&node, NOTIFICATION_READY).expect("ready");
    assert_eq!(vm.take_output(), vec!["value 5"]);
    assert_eq!(vm.suspended_count(), 0);
}

#[test]
fn awaiting_signal_passes_its_arguments() {
    let (mut vm, node, instance) = setup(
        "extends Node\n\nsignal done\n\nfunc _ready() -> void:\n\tvar single = await done\n\tprint(\"single \", single)\n\tvar pair = await done\n\tprint(\"pair \", pair)\n",
    );
    vm.notification(&node, NOTIFICATION_READY).expect("ready");

    vm.call_method(
        &instance,
        "emit_signal",
        vec![
            Variant::String(GString::from_utf8("done")),
            Variant::Int(3),
        ],
    )
    .expect("emit one");
    assert_eq!(vm.take_output(), vec!["single 3"]);

    vm.call_method(
        &instance,
        "emit_signal",
        vec![
            Variant::String(GString::from_utf8("done")),
            Variant::Int(3),
            Variant::Int(4),
        ],
    )
    .expect("emit two");
    assert_eq!(vm.take_output(), vec!["pair [3, 4]"]);
}

#[test]
fn pending_coroutine_state_is_reported() {
    let (mut vm, _node, instance) = setup(
        "extends Node\n\nsignal done\n\nfunc later() -> int:\n\tawait done\n\treturn 1\n",
    );
    let state = vm.call_method(&instance, "later", Vec::new()).expect("later");
    assert!(vm.is_pending(&state));
    assert_eq!(vm.suspended_count(), 1);

    emit(&mut vm, &instance, "done");
    assert!(!vm.is_pending(&state));
    assert_eq!(vm.suspended_count(), 0);
}

#[test]
fn await_restores_the_operand_stack() {
    let (mut vm, node, instance) = setup(
        "extends Node\n\nsignal done\n\nfunc _ready() -> void:\n\tprint(\"v \", await done, \" end\")\n",
    );
    vm.notification(&node, NOTIFICATION_READY).expect("ready");
    assert!(vm.take_output().is_empty());

    vm.call_method(
        &instance,
        "emit_signal",
        vec![
            Variant::String(GString::from_utf8("done")),
            Variant::Int(9),
        ],
    )
    .expect("emit");
    assert_eq!(vm.take_output(), vec!["v 9 end"]);
}

#[test]
fn await_inside_a_loop_keeps_loop_state() {
    let (mut vm, node, instance) = setup(
        "extends Node\n\nsignal done\n\nfunc _ready() -> void:\n\tvar total := 0\n\tfor i in range(3):\n\t\ttotal += await done\n\tprint(\"total \", total)\n",
    );
    vm.notification(&node, NOTIFICATION_READY).expect("ready");
    for value in 1..=3 {
        vm.call_method(
            &instance,
            "emit_signal",
            vec![
                Variant::String(GString::from_utf8("done")),
                Variant::Int(value),
            ],
        )
        .expect("emit");
    }
    assert_eq!(vm.take_output(), vec!["total 6"]);
    assert_eq!(vm.suspended_count(), 0);
}
