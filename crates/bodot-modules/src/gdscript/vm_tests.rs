//! VM tests: compile a script, run it and compare the `print` output.

use std::rc::Rc;

use bodot_core::variant::Variant;

use crate::gdscript::compiler::compile;
use crate::gdscript::parser::parse;
use crate::gdscript::vm::Vm;

fn run(source: &str) -> Vec<String> {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected parse errors: {errors:?}");
    let compiled = compile(&script).expect("compile");
    let mut vm = Vm::new();
    let instance = vm.instantiate(Rc::new(compiled)).expect("instantiate");
    vm.ready(&instance).expect("ready");
    vm.take_output()
}

fn run_error(source: &str) -> String {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected parse errors: {errors:?}");
    let compiled = compile(&script).expect("compile");
    let mut vm = Vm::new();
    let instance = vm.instantiate(Rc::new(compiled)).expect("instantiate");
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
         \tprint(parts.size(), \" \", parts[1])\n",
    );
    assert_eq!(output, vec!["hello 5", "3 b"]);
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
    let instance = vm.instantiate(Rc::new(compiled)).expect("instantiate");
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
