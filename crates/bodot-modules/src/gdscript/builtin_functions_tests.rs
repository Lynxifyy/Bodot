//! `@GlobalScope` runtime builtins: math, random, hashing, serialization and the
//! `Object`/`RID` helpers, exercised through the VM.

use std::sync::Arc;

use crate::gdscript::compiler::compile;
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

#[test]
fn evaluates_trigonometry_and_logarithms() {
    let output = run("func _ready() -> void:\n\
         \tprint(is_equal_approx(sin(0.0), 0.0))\n\
         \tprint(is_equal_approx(cos(0.0), 1.0))\n\
         \tprint(is_equal_approx(sin(PI / 2.0), 1.0))\n\
         \tprint(is_equal_approx(atan2(1.0, 1.0), PI / 4.0))\n\
         \tprint(is_equal_approx(log(exp(2.0)), 2.0))\n\
         \tprint(is_equal_approx(deg_to_rad(180.0), PI))\n\
         \tprint(is_equal_approx(rad_to_deg(PI), 180.0))\n\
         \tprint(is_equal_approx(tanh(0.0), 0.0))\n");
    assert_eq!(output, vec!["true"; 8]);
}

#[test]
fn evaluates_interpolation_helpers() {
    let output = run("func _ready() -> void:\n\
         \tprint(pingpong(0.0, 1.0), \" \", pingpong(1.0, 1.0), \" \", pingpong(2.0, 1.0))\n\
         \tprint(smoothstep(0.0, 1.0, 0.5))\n\
         \tprint(ease(0.5, 1.0))\n\
         \tprint(move_toward(0.0, 10.0, 4.0), \" \", move_toward(9.0, 10.0, 4.0))\n\
         \tprint(is_equal_approx(lerp_angle(0.0, PI / 2.0, 0.5), PI / 4.0))\n\
         \tprint(posmod(-1, 3), \" \", posmod(7, 3))\n\
         \tprint(is_finite(1.0), \" \", is_finite(INF), \" \", is_finite(NAN))\n");
    assert_eq!(
        output,
        vec![
            "0 1 0",
            "0.5",
            "0.5",
            "4 10",
            "true",
            "2 1",
            "true false false"
        ]
    );
}

#[test]
fn evaluates_cubic_and_bezier() {
    let output = run(
        "func _ready() -> void:\n\
         \tprint(cubic_interpolate(0.0, 1.0, 0.0, 1.0, 0.0), \" \", cubic_interpolate(0.0, 1.0, 0.0, 1.0, 1.0))\n\
         \tprint(is_equal_approx(cubic_interpolate(0.0, 1.0, 0.0, 1.0, 0.5), 0.5))\n\
         \tprint(bezier_interpolate(0.0, 0.0, 1.0, 1.0, 0.5))\n\
         \tprint(bezier_derivative(0.0, 0.0, 1.0, 1.0, 0.0))\n\
         \tprint(is_equal_approx(cubic_interpolate_angle(0.0, PI / 2.0, 0.0, PI / 2.0, 0.5), PI / 4.0))\n",
    );
    assert_eq!(output, vec!["0 1", "true", "0.5", "0", "true"]);
}

#[test]
fn random_functions_are_seedable() {
    let output = run("func _ready() -> void:\n\
         \tseed(42)\n\
         \tvar first := randi()\n\
         \tvar second := randf()\n\
         \tseed(42)\n\
         \tprint(first == randi())\n\
         \tprint(second == randf())\n\
         \tprint(randi_range(3, 3))\n\
         \tprint(randf_range(1.0, 1.0))\n\
         \tprint(randi_range(0, 9) >= 0 and randi_range(0, 9) <= 9)\n\
         \tprint(randf() >= 0.0 and randf() <= 1.0)\n\
         \tvar state := rand_from_seed(7)\n\
         \tprint(state.size(), \" \", state[0] != 7)\n\
         \tvar gaussian := randfn(0.0, 1.0)\n\
         \tprint(gaussian is float)\n");
    assert_eq!(
        output,
        vec!["true", "true", "3", "1", "true", "true", "2 true", "true"]
    );
}

#[test]
fn variant_text_round_trips() {
    let output = run("func _ready() -> void:\n\
         \tvar data := {\"a\": 1, \"b\": \"two\", \"c\": [1, 2, 3]}\n\
         \tvar text := var_to_str(data)\n\
         \tvar restored = str_to_var(text)\n\
         \tprint(restored.a, \" \", restored.b, \" \", restored.c[2])\n\
         \tprint(var_to_str(Vector2(1.5, -2.0)))\n\
         \tprint(var_to_str(\"line\\nbreak\"))\n");
    assert_eq!(
        output,
        vec!["1 two 3", "Vector2(1.5, -2.0)", "\"line\\nbreak\""]
    );
}

#[test]
fn variant_bytes_round_trip() {
    let output = run("func _ready() -> void:\n\
         \tvar packed := var_to_bytes([1, \"two\", 3.5])\n\
         \tprint(packed is PackedByteArray)\n\
         \tvar restored = bytes_to_var(packed)\n\
         \tprint(restored[0], \" \", restored[1], \" \", restored[2])\n");
    assert_eq!(output, vec!["true", "1 two 3.5"]);
}

#[test]
fn identity_hash_and_conversion_helpers() {
    let output = run("func _ready() -> void:\n\
         \tprint(is_same(1, 1.0), \" \", is_same(1, 1), \" \", is_same(NAN, NAN))\n\
         \tprint(hash(\"abc\") == hash(\"abc\"), \" \", hash(\"abc\") == hash(\"abd\"))\n\
         \tprint(type_convert(\"12\", TYPE_INT), \" \", type_convert(1, TYPE_STRING))\n\
         \tprint(error_string(0))\n\
         \tprint(typeof(rid_from_int64(7)) == TYPE_RID)\n\
         \tprint(instance_from_id(0) == null, \" \", is_instance_id_valid(0))\n");
    assert_eq!(
        output,
        vec![
            "false true true",
            "true false",
            "12 1",
            "OK",
            "true",
            "true false"
        ]
    );
}

#[test]
fn print_rich_and_verbose_reach_the_output() {
    let output = run("func _ready() -> void:\n\
         \tprint_rich(\"rich\")\n\
         \tprint_verbose(\"verbose\")\n");
    assert_eq!(output, vec!["rich", "verbose"]);
}

#[test]
fn unknown_builtin_still_reports_a_runtime_error() {
    let (script, errors) = parse("func _ready() -> void:\n\tnonexistent_builtin()\n");
    assert!(errors.is_empty());
    let compiled = compile(&script).expect("compile");
    let mut vm = Vm::new();
    let instance = vm.instantiate(Arc::new(compiled)).expect("instantiate");
    let error = vm.ready(&instance).expect_err("expected an error");
    assert!(error.contains("nonexistent_builtin"), "{error}");
}

#[test]
fn negative_integer_literals_keep_their_sign() {
    let output = run("func _ready() -> void:\n\
         \tprint(-2, \" \", -2.5)\n\
         \tprint(min(-3, 1), \" \", max(-3, 1))\n\
         \tprint(posmod(-1, 3), \" \", posmod(-2, 3), \" \", posmod(5, -2))\n\
         \tvar value := -7\n\
         \tprint(value)\n");
    assert_eq!(output, vec!["-2 -2.5", "-3 1", "2 1 -1", "-7"]);
}

#[test]
fn builtin_constants_are_literals() {
    let output = run("func _ready() -> void:\n\
         \tprint(is_equal_approx(PI, 3.141592653589793))\n\
         \tprint(is_equal_approx(TAU, PI * 2.0))\n\
         \tprint(INF > 1.0, \" \", NAN != NAN)\n");
    assert_eq!(output, vec!["true", "true", "true true"]);
}

#[test]
fn is_accepts_builtin_type_names() {
    let output = run("func _ready() -> void:\n\
         \tvar bytes := PackedByteArray([1, 2])\n\
         \tprint(bytes is PackedByteArray, \" \", bytes is PackedInt32Array)\n\
         \tprint(1 is int, \" \", 1.0 is float, \" \", \"a\" is String)\n\
         \tprint([1] is Array, \" \", {} is Dictionary)\n");
    assert_eq!(output, vec!["true false", "true true true", "true true"]);
}

#[test]
fn packed_arrays_expose_read_only_methods() {
    let output = run("func _ready() -> void:\n\
         \tvar values := PackedInt32Array([3, 1, 2])\n\
         \tprint(values.size(), \" \", values.is_empty(), \" \", values.has(1))\n\
         \tprint(values.find(2), \" \", values.rfind(3), \" \", values.count(9))\n\
         \tprint(values.slice(1).size(), \" \", values.duplicate().size())\n\
         \tprint(values.reverse()[0], \" \", values[0])\n\
         \tprint(values.to_array() is Array)\n\
         \tvar names := PackedStringArray([\"a\", \"b\"])\n\
         \tprint(names.join(\"-\"), \" \", names.size())\n\
         \tvar bytes := \"hi\".to_utf8_buffer()\n\
         \tprint(bytes.size())\n");
    assert_eq!(
        output,
        vec!["3 false true", "2 0 0", "2 3", "2 3", "true", "a-b 2", "2"]
    );
}

#[test]
fn dictionaries_support_dot_access() {
    let output = run("func _ready() -> void:\n\
         \tvar data := {\"name\": \"bodot\", \"count\": 2}\n\
         \tprint(data.name, \" \", data.count)\n\
         \tprint(data.missing == null)\n");
    assert_eq!(output, vec!["bodot 2", "true"]);
}
