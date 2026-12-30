//! VM tests: compile a script, run it and compare the `print` output.

use std::sync::Arc;

use bodot_core::variant::Variant;

use crate::gdscript::compiler::{compile, compile_with_id};
use crate::gdscript::parser::parse;
use crate::gdscript::vm::Vm;

fn run(source: &str) -> Vec<String> {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected parse errors: {errors:?}");
    let compiled = compile(&script).expect("compile");
    let mut vm = Vm::new();
    let instance = vm.instantiate(Arc::new(compiled)).expect("instantiate");
    vm.ready(&instance).expect("ready");
    vm.take_output()
}

fn run_error(source: &str) -> String {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected parse errors: {errors:?}");
    let compiled = compile(&script).expect("compile");
    let mut vm = Vm::new();
    let instance = vm.instantiate(Arc::new(compiled)).expect("instantiate");
    vm.ready(&instance).expect_err("expected a runtime error")
}

#[test]
fn runs_arithmetic_and_printing() {
    let output = run(
        "func _ready() -> void:\n\
         \tprint(1 + 2 * 3)\n\
         \tprint(7 / 2)\n\
         \tprint(7.0 / 2.0)\n\
         \tprint(\"a\" + \"b\")\n\
         \tprint(10 % 3)\n",
    );
    assert_eq!(output, vec!["7", "3", "3.5", "ab", "1"]);
}

#[test]
fn runs_control_flow() {
    let output = run(
        "func _ready() -> void:\n\
         \tvar total := 0\n\
         \tfor i in range(5):\n\
         \t\tif i == 2:\n\
         \t\t\tcontinue\n\
         \t\ttotal += i\n\
         \tvar n := 0\n\
         \twhile n < 3:\n\
         \t\tn += 1\n\
         \tprint(total, \" \", n)\n",
    );
    assert_eq!(output, vec!["8 3"]);
}

#[test]
fn runs_functions_and_recursion() {
    let output = run(
        "func fib(n: int) -> int:\n\
         \tif n < 2:\n\
         \t\treturn n\n\
         \treturn fib(n - 1) + fib(n - 2)\n\
         \n\
         func _ready() -> void:\n\
         \tprint(fib(10))\n",
    );
    assert_eq!(output, vec!["55"]);
}

#[test]
fn runs_members_and_methods() {
    let output = run(
        "var health: int = 10\n\
         \n\
         func damage(amount: int) -> void:\n\
         \thealth -= amount\n\
         \n\
         func _ready() -> void:\n\
         \tdamage(3)\n\
         \tprint(health)\n\
         \tprint(self.health)\n",
    );
    assert_eq!(output, vec!["7", "7"]);
}

#[test]
fn runs_arrays_and_dictionaries() {
    let output = run(
        "func _ready() -> void:\n\
         \tvar values := [1, 2, 3]\n\
         \tvalues.push_back(4)\n\
         \tvar total := 0\n\
         \tfor value in values:\n\
         \t\ttotal += value\n\
         \tvar scores := {\"a\": 1, \"b\": 2}\n\
         \tscores[\"c\"] = 3\n\
         \tprint(total, \" \", scores[\"c\"], \" \", values.size())\n",
    );
    assert_eq!(output, vec!["10 3 4"]);
}

#[test]
fn runs_string_methods() {
    let output = run(
        "func _ready() -> void:\n\
         \tvar text := \"Hello\"\n\
         \tprint(text.to_lower(), \" \", text.length())\n\
         \tvar parts := \"a,b,c\".split(\",\")\n\
         \tprint(parts.size(), \" \", parts[1])\n\
         \tprint(\"a,b,,c\".split(\",\", false).size())\n\
         \tprint(\"banana\".count(\"na\"))\n\
         \tprint(\"{0}-{1}\".format([\"x\", 2]))\n\
         \tprint(\"5\".pad_decimals(2))\n",
    );
    assert_eq!(
        output,
        vec!["hello 5", "3 b", "3", "2", "x-2", "5.00"]
    );
}

#[test]
fn runs_ternary_and_logic() {
    let output = run(
        "func _ready() -> void:\n\
         \tvar a := 3\n\
         \tprint(\"big\" if a > 2 else \"small\")\n\
         \tprint(true and false, \" \", not false, \" \", 1 == 1)\n",
    );
    assert_eq!(output, vec!["big", "false true true"]);
}

#[test]
fn runs_class_constants_and_enums() {
    let output = run(
        "const MAX := 10\n\
         enum State { IDLE, RUN }\n\
         \n\
         func _ready() -> void:\n\
         \tprint(MAX, \" \", State.RUN)\n",
    );
    assert_eq!(output, vec!["10 1"]);
}

#[test]
fn runs_builtin_math() {
    let output = run(
        "func _ready() -> void:\n\
         \tprint(abs(-5), \" \", max(3, 7), \" \", floor(2.9), \" \", typeof(1))\n",
    );
    assert_eq!(output, vec!["5 7 2 2"]);
}

#[test]
fn runs_member_initializers_and_init() {
    let (script, errors) = parse(
        "var counter: int = 1 + 1\n\
         \n\
         func _init() -> void:\n\
         \tcounter += 1\n",
    );
    assert!(errors.is_empty(), "{errors:?}");
    let compiled = compile(&script).expect("compile");
    let mut vm = Vm::new();
    let instance = vm.instantiate(Arc::new(compiled)).expect("instantiate");
    let Variant::Object(id) = instance else {
        panic!("expected an instance");
    };
    assert_eq!(vm.member(&Variant::Object(id), "counter"), Some(Variant::Int(3)));
}

#[test]
fn reports_runtime_errors() {
    let message = run_error(
        "func _ready() -> void:\n\
         \tvar values := []\n\
         \tprint(values[2])\n",
    );
    assert!(message.contains("out of bounds"), "{message}");
}

#[test]
fn reports_assertion_failures() {
    let message = run_error(
        "func _ready() -> void:\n\
         \tassert(1 == 2, \"one is not two\")\n",
    );
    assert!(message.contains("Assertion failed"), "{message}");
}

#[test]
fn runs_match_statements() {
    let output = run(
        "func describe(value: int) -> String:\n\
         \tmatch value:\n\
         \t\t0:\n\
         \t\t\treturn \"zero\"\n\
         \t\t1, 2:\n\
         \t\t\treturn \"small\"\n\
         \t\t_:\n\
         \t\t\treturn \"big\"\n\
         \n\
         func _ready() -> void:\n\
         \tprint(describe(0), \" \", describe(2), \" \", describe(9))\n",
    );
    assert_eq!(output, vec!["zero small big"]);
}

#[test]
fn runs_match_with_bindings_and_guards() {
    let output = run(
        "func _ready() -> void:\n\
         \tfor value in [1, 2, 3]:\n\
         \t\tmatch value:\n\
         \t\t\tvar x when x > 2:\n\
         \t\t\t\tprint(\"large \", x)\n\
         \t\t\t_:\n\
         \t\t\t\tprint(\"small \", value)\n",
    );
    assert_eq!(output, vec!["small 1", "small 2", "large 3"]);
}

#[test]
fn runs_array_patterns() {
    let output = run(
        "func _ready() -> void:\n\
         \tvar pair := [3, 4]\n\
         \tmatch pair:\n\
         \t\t[1, var second]:\n\
         \t\t\tprint(\"one and \", second)\n\
         \t\t[var first, var second]:\n\
         \t\t\tprint(\"two: \", first + second)\n\
         \t\t_:\n\
         \t\t\tprint(\"other\")\n",
    );
    assert_eq!(output, vec!["two: 7"]);
}

#[test]
fn runs_lambdas_and_callables() {
    let output = run(
        "func _ready() -> void:\n\
         \tvar double := func(value: int) -> int:\n\
         \t\treturn value * 2\n\
         \tprint(double.call(4))\n\
         \tvar values := [1, 2, 3]\n\
         \tprint(values.map(double))\n\
         \tvar is_even := func(value: int) -> bool:\n\
         \t\treturn value % 2 == 0\n\
         \tprint(values.filter(is_even))\n\
         \tvar add := func(a: int, b: int) -> int:\n\
         \t\treturn a + b\n\
         \tprint(values.reduce(add, 0))\n",
    );
    assert_eq!(output, vec!["8", "[2, 4, 6]", "[2]", "6"]);
}

#[test]
fn runs_method_references() {
    let output = run(
        "func greet(name: String) -> String:\n\
         \treturn \"hi \" + name\n\
         \n\
         func _ready() -> void:\n\
         \tvar callback := greet\n\
         \tprint(callback.call(\"bodot\"))\n\
         \tprint(self.greet(\"self\"))\n",
    );
    assert_eq!(output, vec!["hi bodot", "hi self"]);
}

#[test]
fn runs_signal_connect_and_emit() {
    let output = run(
        "signal died\n\
         \n\
         var deaths := 0\n\
         \n\
         func on_died(reason: String) -> void:\n\
         \tdeaths += 1\n\
         \tprint(\"died: \", reason)\n\
         \n\
         func _ready() -> void:\n\
         \tdied.connect(on_died)\n\
         \tdied.emit(\"fire\")\n\
         \tprint(\"deaths=\", deaths)\n\
         \tdied.disconnect(on_died)\n\
         \tdied.emit(\"again\")\n\
         \tprint(\"deaths=\", deaths)\n",
    );
    assert_eq!(output, vec!["died: fire", "deaths=1", "deaths=1"]);
}

#[test]
fn runs_emit_signal_with_lambda_connection() {
    let output = run(
        "signal scored\n\
         \n\
         var total := 0\n\
         \n\
         func _ready() -> void:\n\
         \tvar add_points := func(points: int) -> void:\n\
         \t\ttotal += points\n\
         \tscored.connect(add_points)\n\
         \temit_signal(\"scored\", 3)\n\
         \temit_signal(\"scored\", 4)\n\
         \tprint(total, \" \", scored.is_connected(add_points))\n",
    );
    assert_eq!(output, vec!["7 true"]);
}

fn temp_project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bodot-vm-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp project");
    dir
}

fn write_script(dir: &std::path::Path, name: &str, source: &str) {
    std::fs::write(dir.join(name), source).expect("write script");
}

#[test]
fn runs_inherited_members_and_super_calls() {
    let dir = temp_project("inherit");
    write_script(
        &dir,
        "base.gd",
        "extends Node\n\nvar label := \"base\"\n\nfunc describe() -> String:\n\treturn \"base:\" + label\n",
    );
    write_script(
        &dir,
        "child.gd",
        "extends \"res://base.gd\"\n\nfunc describe() -> String:\n\treturn \"child(\" + super.describe() + \")\"\n\nfunc _ready() -> void:\n\tprint(label)\n\tprint(describe())\n",
    );

    let source = std::fs::read_to_string(dir.join("child.gd")).expect("read child");
    let (script, errors) = parse(&source);
    assert!(errors.is_empty(), "{errors:?}");
    let compiled = compile_with_id(&script, "child.gd").expect("compile");

    let mut vm = Vm::new();
    vm.set_project_root(dir.clone());
    let instance = vm.instantiate(Arc::new(compiled)).expect("instantiate");
    vm.ready(&instance).expect("ready");
    assert_eq!(vm.take_output(), vec!["base", "child(base:base)"]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resolves_class_name_inheritance() {
    let dir = temp_project("classname");
    write_script(
        &dir,
        "animal.gd",
        "class_name Animal\nextends Node\n\nfunc speak() -> String:\n\treturn \"...\"\n",
    );
    write_script(
        &dir,
        "dog.gd",
        "extends Animal\n\nfunc speak() -> String:\n\treturn \"woof \" + super.speak()\n",
    );

    let source = std::fs::read_to_string(dir.join("dog.gd")).expect("read dog");
    let (script, errors) = parse(&source);
    assert!(errors.is_empty(), "{errors:?}");
    let compiled = compile_with_id(&script, "dog.gd").expect("compile");

    let mut vm = Vm::new();
    vm.set_project_root(dir.clone());
    let instance = vm.instantiate(Arc::new(compiled)).expect("instantiate");
    let spoken = vm
        .call_method(&instance, "speak", Vec::new())
        .expect("speak");
    assert_eq!(spoken, Variant::String(bodot_core::string::GString::from_utf8("woof ...")));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reports_missing_parent_methods_for_super() {
    let dir = temp_project("super-missing");
    write_script(
        &dir,
        "base.gd",
        "extends Node\n\nfunc hello() -> String:\n\treturn \"hi\"\n",
    );
    write_script(
        &dir,
        "child.gd",
        "extends \"res://base.gd\"\n\nfunc hello() -> String:\n\treturn super.goodbye()\n",
    );

    let source = std::fs::read_to_string(dir.join("child.gd")).expect("read child");
    let (script, errors) = parse(&source);
    assert!(errors.is_empty(), "{errors:?}");
    let compiled = compile_with_id(&script, "child.gd").expect("compile");

    let mut vm = Vm::new();
    vm.set_project_root(dir.clone());
    let instance = vm.instantiate(Arc::new(compiled)).expect("instantiate");
    let error = vm
        .call_method(&instance, "hello", Vec::new())
        .expect_err("expected a super error");
    assert!(error.contains("super"), "{error}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runs_string_name_and_node_path_methods() {
    let output = run(
        "func _ready() -> void:\n\
         \tvar name := StringName(\"Player/Sprite\")\n\
         \tprint(name.length(), \" \", name.get_extension(), \" \", name.to_lower())\n\
         \tvar path := NodePath(\"A/B:pos.x\")\n\
         \tprint(path.get_name_count(), \" \", path.get_concatenated_names(), \" \", path.get_subname_count())\n\
         \tprint(path.get_as_property_path())\n",
    );
    assert_eq!(output, vec!["13  player/sprite", "2 A/B 1", ":A/B:pos.x"]);
}

#[test]
fn loads_engine_singletons_as_real_objects() {
    bodot_scene::init_bag_classes();
    let output = run(
        "func _ready() -> void:\n\
         \tprint(Engine.get_architecture_name() != \"\")\n\
         \tprint(Time.get_ticks_msec() >= 0)\n\
         \tprint(Engine.has_singleton(\"Engine\"))\n",
    );
    assert_eq!(output, vec!["true", "true", "true"]);
}

#[test]
fn unimplemented_singleton_reports_a_runtime_error() {
    bodot_scene::init_bag_classes();
    let error = run_error(
        "func _ready() -> void:\n\
         \tvar input := Input\n",
    );
    assert!(error.contains("not implemented"), "{error}");
}
