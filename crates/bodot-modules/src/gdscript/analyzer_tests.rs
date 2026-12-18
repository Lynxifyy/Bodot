//! Analyzer tests: name resolution, type inference and the semantic checks
//! that mirror `gdscript_analyzer.cpp`.

use super::*;
use crate::gdscript::class_cache::ClassCache;
use crate::gdscript::parser::parse;

fn parse_script(source: &str) -> Script {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected parse errors: {errors:?}");
    script
}

fn analyze_ok(source: &str) -> (Script, Analysis) {
    let script = parse_script(source);
    let analysis = analyze(&script);
    assert!(
        analysis.errors.is_empty(),
        "unexpected analysis errors: {:?}",
        analysis
            .errors
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>()
    );
    (script, analysis)
}

fn analyze_errors(source: &str) -> Vec<ParseError> {
    let script = parse_script(source);
    let analysis = analyze(&script);
    assert!(
        !analysis.errors.is_empty(),
        "expected analysis errors, got none"
    );
    analysis.errors
}

fn messages(errors: &[ParseError]) -> String {
    errors
        .iter()
        .map(|error| error.message.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn function<'a>(script: &'a Script, name: &str) -> &'a FunctionNode {
    script
        .class
        .members
        .iter()
        .find_map(|member| match member {
            Member::Function(function) if function.name.as_deref() == Some(name) => Some(function),
            _ => None,
        })
        .unwrap_or_else(|| panic!("function {name} not found"))
}

fn local<'a>(function: &'a FunctionNode, name: &str) -> &'a VariableNode {
    function
        .body
        .as_ref()
        .expect("function body")
        .statements
        .iter()
        .find_map(|statement| match statement {
            Stmt::Var(variable) if variable.name == name => Some(variable),
            _ => None,
        })
        .unwrap_or_else(|| panic!("local {name} not found"))
}

fn local_type(analysis: &Analysis, function: &FunctionNode, name: &str) -> GDScriptType {
    let variable = local(function, name);
    let initializer = variable.initializer.as_ref().expect("initializer");
    analysis
        .type_of(initializer)
        .cloned()
        .unwrap_or_else(|| panic!("no type recorded for {name}"))
}

fn register_probe_class() {
    use bodot_core::object::{
        class_db, register_class, ClassInfo, PropertyDef, PropertyInfo,
    };
    use bodot_core::variant::VariantType;
    use std::sync::Once;

    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if !class_db().class_exists("Object") {
            register_class(ClassInfo::new("Object", None)).ok();
        }
        let mut info = ClassInfo::new("BodotAnalyzerProbe", Some("Object"));
        info.properties.push(PropertyDef {
            info: PropertyInfo::new("speed", VariantType::Float),
            getter: None,
            setter: None,
            default: None,
        });
        register_class(info).ok();
    });
}

#[test]
fn accepts_a_typed_script() {
    analyze_ok(
        "class_name Player\n\
         extends Node2D\n\
         \n\
         signal hit(damage: int)\n\
         enum State { IDLE, RUN }\n\
         const MAX_HEALTH: int = 100\n\
         var health: int = MAX_HEALTH\n\
         var speed := 120.0\n\
         var target: Node2D\n\
         \n\
         func _ready() -> void:\n\
         \thealth = 50\n\
         \tvar label := \"hp: \" + str(health)\n\
         \tprint(label, speed, target, State.IDLE, MAX_HEALTH)\n\
         \n\
         func damage(amount: int) -> int:\n\
         \thealth -= amount\n\
         \tif health <= 0:\n\
         \t\thit.emit(amount)\n\
         \t\treturn 0\n\
         \treturn health\n\
         \n\
         func spawn() -> Player:\n\
         \treturn Player.new()\n",
    );
}

#[test]
fn reports_unknown_identifiers() {
    let errors = analyze_errors("func f() -> void:\n\tprint(missing)\n");
    assert!(messages(&errors).contains("Identifier \"missing\" not declared in the current scope."));
}

#[test]
fn reports_use_before_declaration() {
    let errors = analyze_errors("func f() -> void:\n\tprint(later)\n\tvar later := 1\n");
    assert!(messages(&errors).contains("Identifier \"later\" not declared in the current scope."));
}

#[test]
fn reports_duplicate_locals() {
    let errors = analyze_errors("func f() -> void:\n\tvar x := 1\n\tvar x := 2\n");
    assert!(messages(&errors)
        .contains("There is already a variable named \"x\" declared in this scope."));
}

#[test]
fn allows_shadowing_in_nested_scopes() {
    analyze_ok(
        "func f() -> void:\n\
         \tvar x := 1\n\
         \tif true:\n\
         \t\tvar x := 2\n\
         \t\tprint(x)\n\
         \tprint(x)\n",
    );
}

#[test]
fn reports_assignment_to_constants() {
    let errors = analyze_errors(
        "const LIMIT = 10\nfunc f() -> void:\n\tLIMIT = 5\n\tconst LOCAL = 1\n\tLOCAL = 2\n",
    );
    let text = messages(&errors);
    assert_eq!(
        text.matches("Cannot assign a new value to a constant.")
            .count(),
        2,
        "{text}"
    );
}

#[test]
fn reports_declared_type_mismatch() {
    let errors = analyze_errors("func f() -> void:\n\tvar x: int = \"text\"\n");
    assert!(messages(&errors).contains(
        "Cannot assign a value of type \"String\" to variable \"x\" of type \"int\"."
    ));
}

#[test]
fn widens_int_to_float() {
    analyze_ok("func f() -> void:\n\tvar x: float = 1\n\tvar y: float = 2.5\n");
}

#[test]
fn reports_return_type_mismatch() {
    let errors = analyze_errors("func f() -> int:\n\treturn \"text\"\n");
    assert!(messages(&errors).contains(
        "Cannot return value of type \"String\" because the function return type is \"int\"."
    ));
}

#[test]
fn reports_return_value_in_void_function() {
    let errors = analyze_errors("func f() -> void:\n\treturn 1\n");
    assert!(messages(&errors).contains("Cannot return a value from a void function."));
}

#[test]
fn reports_missing_return_value() {
    let errors = analyze_errors("func f() -> int:\n\treturn\n");
    assert!(messages(&errors)
        .contains("Cannot return without a value because the function return type is \"int\"."));
}

#[test]
fn reports_too_few_arguments() {
    let errors = analyze_errors(
        "func add(a: int, b: int) -> int:\n\treturn a + b\nfunc f() -> void:\n\tadd(1)\n",
    );
    assert!(messages(&errors)
        .contains("Too few arguments for \"add()\" call: expected at least 2, but got 1."));
}

#[test]
fn reports_too_many_arguments() {
    let errors = analyze_errors(
        "func add(a: int, b: int = 0) -> int:\n\treturn a + b\nfunc f() -> void:\n\tadd(1, 2, 3)\n",
    );
    assert!(messages(&errors)
        .contains("Too many arguments for \"add()\" call: expected at most 2, but got 3."));
}

#[test]
fn rest_parameters_allow_extra_arguments() {
    analyze_ok(
        "func log_all(first: int, ...rest) -> void:\n\tprint(first, rest)\n\
         func f() -> void:\n\tlog_all(1, 2, 3, 4)\n",
    );
}

#[test]
fn checks_method_call_arguments_on_self() {
    let errors = analyze_errors(
        "func add(a: int, b: int) -> int:\n\treturn a + b\nfunc f() -> void:\n\tself.add(1)\n",
    );
    assert!(messages(&errors)
        .contains("Too few arguments for \"add()\" call: expected at least 2, but got 1."));
}

#[test]
fn infers_expression_types() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar a = 1 + 2.0\n\
         \tvar b = \"x\" + \"y\"\n\
         \tvar c = 1 < 2\n\
         \tvar d = [1, 2]\n\
         \tvar e = {\"k\": 1}\n\
         \tvar g = -1\n\
         \tvar h = 1 if true else 2\n\
         \tvar i = 7 / 2\n\
         \tvar j = 7 % 2\n\
         \tvar k = not true\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "a"), GDScriptType::Float);
    assert_eq!(local_type(&analysis, f, "b"), GDScriptType::String);
    assert_eq!(local_type(&analysis, f, "c"), GDScriptType::Bool);
    assert_eq!(local_type(&analysis, f, "d"), GDScriptType::Array(None));
    assert_eq!(
        local_type(&analysis, f, "e"),
        GDScriptType::Dictionary(None, None)
    );
    assert_eq!(local_type(&analysis, f, "g"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "h"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "i"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "j"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "k"), GDScriptType::Bool);
}

#[test]
fn resolves_enums_and_constants() {
    let (script, analysis) = analyze_ok(
        "enum State { IDLE, RUN }\n\
         const LIMIT = 5\n\
         func f() -> void:\n\
         \tvar a = State.RUN\n\
         \tvar b = LIMIT\n\
         \tvar c = IDLE\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "a"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "b"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "c"), GDScriptType::Int);
}

#[test]
fn infers_typed_array_elements_in_for_loops() {
    analyze_ok(
        "func f() -> void:\n\
         \tvar values: Array[int] = [1, 2]\n\
         \tfor value in values:\n\
         \t\tprint(value + 1)\n",
    );
}

#[test]
fn match_bindings_are_scoped_to_their_branch() {
    analyze_ok(
        "func f(x: int) -> void:\n\
         \tmatch x:\n\
         \t\t1:\n\
         \t\t\tpass\n\
         \t\tvar other when other > 0:\n\
         \t\t\tprint(other)\n\
         \t\t_:\n\
         \t\t\tpass\n",
    );
}

#[test]
fn resolves_builtins_and_singletons() {
    analyze_ok(
        "func f() -> void:\n\
         \tprint(Input.is_action_pressed(\"ui_accept\"))\n\
         \tvar v := Vector2(1, 2)\n\
         \tvar c := Color(1, 1, 1)\n\
         \tprint(v, c, Engine.get_frames_per_second())\n",
    );
}

#[test]
fn reads_native_property_types_from_class_db() {
    register_probe_class();
    let (script, analysis) =
        analyze_ok("func f(node: BodotAnalyzerProbe) -> void:\n\tvar s = node.speed\n");
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "s"), GDScriptType::Float);
}

#[test]
fn resolves_inner_class_constants() {
    let (script, analysis) = analyze_ok(
        "class Inner:\n\
         \tconst VALUE = 1\n\
         func f() -> void:\n\
         \tvar v = Inner.VALUE\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "v"), GDScriptType::Int);
}

#[test]
fn lambdas_are_callables_with_typed_parameters() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar cb = func(x: int) -> int:\n\
         \t\treturn x + 1\n\
         \tvar r = cb.call(1)\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "cb"), GDScriptType::Callable);
}

#[test]
fn accepts_native_classes_from_the_upstream_list() {
    analyze_ok(
        "var body: CharacterBody2D\n\
         func f() -> void:\n\
         \tvar tween := create_tween()\n\
         \tprint(body, tween)\n",
    );
}

#[test]
fn self_member_access_resolves() {
    let (script, analysis) = analyze_ok(
        "var health: int = 10\n\
         func f() -> void:\n\
         \tself.health = 5\n\
         \tvar total = self.health + 1\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "total"), GDScriptType::Int);
}

#[test]
fn untyped_array_literal_fits_typed_array_declaration() {
    analyze_ok("func f() -> void:\n\tvar values: Array[int] = [1, 2, 3]\n");
}

fn analyze_warnings(source: &str) -> (Script, Analysis) {
    let script = parse_script(source);
    let analysis = analyze(&script);
    assert!(
        analysis.errors.is_empty(),
        "unexpected errors: {:?}",
        analysis
            .errors
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        !analysis.warnings.is_empty(),
        "expected warnings, got none"
    );
    (script, analysis)
}

fn warning_text(analysis: &Analysis) -> String {
    analysis
        .warnings
        .iter()
        .map(|warning| warning.message.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_no_warnings(analysis: &Analysis) {
    assert!(
        analysis.warnings.is_empty(),
        "unexpected warnings: {:?}",
        analysis
            .warnings
            .iter()
            .map(|warning| warning.message.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn warns_about_unused_locals() {
    let (_, analysis) = analyze_warnings("func f() -> void:\n\tvar unused := 1\n");
    assert!(warning_text(&analysis).contains(
        "The local variable \"unused\" is declared but never used in the block."
    ));
}

#[test]
fn underscore_prefix_silences_unused_warnings() {
    let script = parse_script(
        "func f(_value: int) -> void:\n\tvar _unused := 1\n\tpass\n",
    );
    let analysis = analyze(&script);
    assert!(analysis.errors.is_empty());
    assert_no_warnings(&analysis);
}

#[test]
fn warns_about_unused_parameters() {
    let (_, analysis) = analyze_warnings("func f(value: int) -> void:\n\tpass\n");
    assert!(warning_text(&analysis)
        .contains("The parameter \"value\" is unused in this function."));
}

#[test]
fn warns_about_unused_local_constants() {
    let (_, analysis) = analyze_warnings("func f() -> void:\n\tconst UNUSED = 1\n");
    assert!(warning_text(&analysis).contains(
        "The local constant \"UNUSED\" is declared but never used in the block."
    ));
}

#[test]
fn does_not_warn_about_used_locals() {
    let script = parse_script(
        "func f() -> void:\n\
         \tvar used := 1\n\
         \tif true:\n\
         \t\tprint(used)\n\
         \tvar cb := func() -> int:\n\
         \t\treturn used\n\
         \tprint(cb)\n",
    );
    let analysis = analyze(&script);
    assert!(analysis.errors.is_empty());
    assert_no_warnings(&analysis);
}

#[test]
fn warns_about_shadowed_locals() {
    let (_, analysis) = analyze_warnings(
        "func f() -> void:\n\
         \tvar value := 1\n\
         \tif true:\n\
         \t\tvar value := 2\n\
         \t\tprint(value)\n\
         \tprint(value)\n",
    );
    assert!(warning_text(&analysis)
        .contains("The local variable \"value\" is shadowing an already-declared variable at line 2."));
}

#[test]
fn warns_about_shadowed_class_members() {
    let (_, analysis) = analyze_warnings(
        "var health: int = 10\nfunc f() -> void:\n\tvar health := 5\n\tprint(health)\n",
    );
    assert!(warning_text(&analysis)
        .contains("The local variable \"health\" is shadowing an already-declared class member."));
}

#[test]
fn warns_about_standalone_expressions() {
    let (_, analysis) = analyze_warnings("func f() -> void:\n\t1 + 1\n");
    assert!(warning_text(&analysis).contains("Standalone expression (the line has no effect)."));
}

#[test]
fn does_not_warn_about_calls_as_statements() {
    let script = parse_script("func f() -> void:\n\tprint(\"x\")\n");
    let analysis = analyze(&script);
    assert!(analysis.errors.is_empty());
    assert_no_warnings(&analysis);
}

#[test]
fn warns_about_unused_for_variables() {
    let (_, analysis) = analyze_warnings("func f() -> void:\n\tfor i in range(3):\n\t\tpass\n");
    assert!(warning_text(&analysis)
        .contains("The local variable \"i\" is declared but never used in the block."));
}

#[test]
fn types_builtin_math_constants() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar a = Vector2.ZERO\n\
         \tvar b = Color.WHITE\n\
         \tvar c = Basis.IDENTITY\n\
         \tvar d = Transform3D.IDENTITY\n\
         \tvar e = Plane.PLANE_XY\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "a"), GDScriptType::Vector2);
    assert_eq!(local_type(&analysis, f, "b"), GDScriptType::Color);
    assert_eq!(local_type(&analysis, f, "c"), GDScriptType::Basis);
    assert_eq!(local_type(&analysis, f, "d"), GDScriptType::Transform3D);
    assert_eq!(local_type(&analysis, f, "e"), GDScriptType::Plane);
}

#[test]
fn types_global_integer_constants() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\tvar a = TYPE_INT\n\tvar b = KEY_ESCAPE\n\tvar c = MOUSE_BUTTON_LEFT\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "a"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "b"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "c"), GDScriptType::Int);
}

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let index = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "bodot-analyzer-{tag}-{}-{index}",
        std::process::id()
    ))
}

#[test]
fn class_cache_resolves_script_classes() {
    let dir = unique_temp_dir("cache");
    std::fs::create_dir_all(dir.join(".godot")).expect("create dir");
    std::fs::write(dir.join("player.gd"), "class_name Player\nextends Node2D\n")
        .expect("write player");
    std::fs::write(dir.join(".godot").join("hidden.gd"), "class_name Hidden\n")
        .expect("write hidden");

    let cache = ClassCache::scan(&dir);
    assert!(cache.contains("Player"));
    assert!(!cache.contains("Hidden"));

    let script = parse_script("func f() -> void:\n\tvar p = Player.new()\n\tprint(p)\n");
    let with_cache = analyze_with_class_cache(&script, &cache);
    assert!(
        with_cache.errors.is_empty(),
        "unexpected errors: {:?}",
        with_cache
            .errors
            .iter()
            .map(|error| error.message.as_str())
            .collect::<Vec<_>>()
    );
    let without_cache = analyze(&script);
    assert!(!without_cache.errors.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn types_await_of_a_coroutine() {
    let (script, analysis) = analyze_ok(
        "func work() -> int:\n\
         \tawait get_tree().process_frame\n\
         \treturn 1\n\
         \n\
         func f() -> void:\n\
         \tvar result = await work()\n\
         \tprint(result)\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "result"), GDScriptType::Int);
    assert_no_warnings(&analysis);
}

#[test]
fn warns_about_redundant_await() {
    let (script, analysis) = analyze_warnings(
        "func work() -> int:\n\
         \treturn 1\n\
         \n\
         func f() -> void:\n\
         \tvar result = await work()\n\
         \tprint(result)\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "result"), GDScriptType::Int);
    assert!(warning_text(&analysis).contains(
        "\"await\" keyword is unnecessary because the expression isn't a coroutine nor a signal."
    ));
}

#[test]
fn warns_about_missing_await() {
    let (_, analysis) = analyze_warnings(
        "func work() -> int:\n\
         \tawait get_tree().process_frame\n\
         \treturn 1\n\
         \n\
         func f() -> void:\n\
         \twork()\n",
    );
    assert!(warning_text(&analysis)
        .contains("\"await\" keyword might be desired because the expression is a coroutine."));
}

#[test]
fn warns_about_integer_division() {
    let (_, analysis) = analyze_warnings("func f() -> void:\n\tprint(5 / 2)\n");
    assert!(warning_text(&analysis)
        .contains("Integer division. Decimal part will be discarded."));

    let script = parse_script("func f() -> void:\n\tprint(5.0 / 2)\n");
    let analysis = analyze(&script);
    assert!(analysis.errors.is_empty());
    assert_no_warnings(&analysis);
}

#[test]
fn warns_about_narrowing_declarations() {
    let (_, analysis) = analyze_warnings("func f() -> void:\n\tvar x: int = 1.5\n\tprint(x)\n");
    assert!(warning_text(&analysis)
        .contains("Narrowing conversion (float is converted to int and loses precision)."));
}

#[test]
fn warns_about_narrowing_assignments() {
    let (_, analysis) =
        analyze_warnings("func f() -> void:\n\tvar x: int = 0\n\tx = 1.5\n\tprint(x)\n");
    assert!(warning_text(&analysis)
        .contains("Narrowing conversion (float is converted to int and loses precision)."));
}

#[test]
fn warns_about_narrowing_returns() {
    let (_, analysis) = analyze_warnings("func f() -> int:\n\treturn 1.5\n");
    assert!(warning_text(&analysis)
        .contains("Narrowing conversion (float is converted to int and loses precision)."));
}

#[test]
fn warns_about_narrowing_arguments() {
    let (_, analysis) = analyze_warnings(
        "func g(v: int) -> void:\n\tprint(v)\n\nfunc f() -> void:\n\tg(1.5)\n",
    );
    assert!(warning_text(&analysis)
        .contains("Narrowing conversion (float is converted to int and loses precision)."));
}

#[test]
fn warns_about_unused_signals() {
    let (_, analysis) = analyze_warnings("signal hit\nfunc f() -> void:\n\tpass\n");
    assert!(warning_text(&analysis)
        .contains("The signal \"hit\" is declared but never explicitly used in the class."));
}

#[test]
fn signal_usage_is_tracked() {
    for source in [
        "signal hit\nfunc f() -> void:\n\thit.emit()\n",
        "signal hit\nfunc f() -> void:\n\temit_signal(\"hit\")\n",
    ] {
        let script = parse_script(source);
        let analysis = analyze(&script);
        assert!(analysis.errors.is_empty(), "{:?}", analysis.errors);
        assert_no_warnings(&analysis);
    }
}

#[test]
fn types_polymorphic_builtins() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar a = abs(-1)\n\
         \tvar b = min(1, 2.0)\n\
         \tvar c = max(1, 2)\n\
         \tvar d = lerp(Vector2.ZERO, Vector2.ONE, 0.5)\n\
         \tvar e = snapped(1.5, 0.5)\n\
         \tprint(a, b, c, d, e)\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "a"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "b"), GDScriptType::Float);
    assert_eq!(local_type(&analysis, f, "c"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "d"), GDScriptType::Vector2);
    assert_eq!(local_type(&analysis, f, "e"), GDScriptType::Float);
}

#[test]
fn types_typed_array_methods() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar numbers: Array[int] = [1, 2, 3]\n\
         \tvar first = numbers.front()\n\
         \tvar picked = numbers.pick_random()\n\
         \tvar copy = numbers.duplicate()\n\
         \tvar found = numbers.has(1)\n\
         \tvar count = numbers.size()\n\
         \tprint(first, picked, copy, found, count)\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "first"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "picked"), GDScriptType::Int);
    assert_eq!(
        local_type(&analysis, f, "copy"),
        GDScriptType::array_of(GDScriptType::Int)
    );
    assert_eq!(local_type(&analysis, f, "found"), GDScriptType::Bool);
    assert_eq!(local_type(&analysis, f, "count"), GDScriptType::Int);
}

#[test]
fn types_typed_dictionary_methods() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar scores: Dictionary[String, int] = {}\n\
         \tvar value = scores.get(\"a\")\n\
         \tvar keys = scores.keys()\n\
         \tvar values = scores.values()\n\
         \tprint(value, keys, values)\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "value"), GDScriptType::Int);
    assert_eq!(
        local_type(&analysis, f, "keys"),
        GDScriptType::array_of(GDScriptType::String)
    );
    assert_eq!(
        local_type(&analysis, f, "values"),
        GDScriptType::array_of(GDScriptType::Int)
    );
}

#[test]
fn types_string_and_packed_methods() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar text := \"a,b\"\n\
         \tvar parts = text.split(\",\")\n\
         \tvar upper = text.to_upper()\n\
         \tvar amount = text.length()\n\
         \tvar joined = parts.join(\"|\")\n\
         \tprint(parts, upper, amount, joined)\n",
    );
    let f = function(&script, "f");
    assert_eq!(
        local_type(&analysis, f, "parts"),
        GDScriptType::PackedStringArray
    );
    assert_eq!(local_type(&analysis, f, "upper"), GDScriptType::String);
    assert_eq!(local_type(&analysis, f, "amount"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "joined"), GDScriptType::String);
}

#[test]
fn warns_about_unreachable_code() {
    let (_, analysis) =
        analyze_warnings("func f() -> int:\n\treturn 1\n\tprint(\"never\")\n");
    assert!(warning_text(&analysis)
        .contains("Unreachable code (statement after return) in function \"f()\"."));
}

#[test]
fn warns_about_unused_private_class_variables() {
    let (_, analysis) = analyze_warnings("var _cache: int = 0\nfunc f() -> void:\n\tpass\n");
    assert!(warning_text(&analysis)
        .contains("The class variable \"_cache\" is declared but never used in the class."));

    let script = parse_script("var _cache: int = 0\nfunc f() -> void:\n\tprint(_cache)\n");
    let analysis = analyze(&script);
    assert!(analysis.errors.is_empty());
    assert_no_warnings(&analysis);
}

#[test]
fn warns_about_shadowed_globals() {
    let (_, analysis) = analyze_warnings("func f() -> void:\n\tvar print := 1\n\tprint(print)\n");
    assert!(warning_text(&analysis)
        .contains("The local variable \"print\" has the same name as a built-in function."));
}

#[test]
fn property_accessors_are_checked() {
    let (_, analysis) = analyze_warnings(
        "var health: int = 100:\n\
         \tget = get_health,\n\
         \tset = set_health\n\
         \n\
         func get_health() -> float:\n\
         \treturn 100.0\n\
         \n\
         func set_health(value: int) -> void:\n\
         \tprint(value)\n",
    );
    assert!(warning_text(&analysis)
        .contains("Narrowing conversion (float is converted to int and loses precision)."));

    let script = parse_script(
        "var health: int = 100:\n\
         \tget = get_health\n\
         \n\
         func get_health() -> String:\n\
         \treturn \"x\"\n",
    );
    let analysis = analyze(&script);
    assert!(analysis.errors.iter().any(|error| error
        .message
        .contains("cannot be used as getter for a property of type \"int\"")));
}

#[test]
fn empty_scripts_warn() {
    let script = parse_script("");
    let analysis = analyze(&script);
    assert!(analysis.errors.is_empty());
    assert!(analysis
        .warnings
        .iter()
        .any(|warning| warning.message == "Empty script file."));
}

#[test]
fn warns_about_unsafe_member_access() {
    let (_, analysis) = analyze_warnings(
        "func f(target) -> void:\n\
         \ttarget.health = 1\n\
         \ttarget.take_damage(2)\n",
    );
    let text = warning_text(&analysis);
    assert!(text.contains(
        "The property \"health\" is not present on the inferred type \"Variant\" (but may be present on a subtype)."
    ));
    assert!(text.contains(
        "The method \"take_damage()\" is not present on the inferred type \"Variant\" (but may be present on a subtype)."
    ));
}

#[test]
fn warns_about_unsafe_cast_and_call_argument() {
    let (_, analysis) = analyze_warnings(
        "func g(value) -> void:\n\
         \tvar health := value as int\n\
         \tdamage(value)\n\
         \n\
         func damage(amount: int) -> void:\n\
         \tprint(amount)\n",
    );
    let text = warning_text(&analysis);
    assert!(text.contains("Casting \"Variant\" to \"int\" is unsafe."));
    assert!(text.contains(
        "The argument 1 of the function \"damage()\" requires the subtype \"int\" but the supertype \"Variant\" was provided."
    ));
}

#[test]
fn warns_about_int_as_enum() {
    let (_, analysis) = analyze_warnings(
        "enum State { IDLE, RUN }\n\
         func f() -> void:\n\
         \tvar state: State = 1\n\
         \tstate = 2\n",
    );
    let text = warning_text(&analysis);
    assert_eq!(
        text.matches("Integer used when an enum value is expected.").count(),
        2
    );

    let script = parse_script(
        "enum State { IDLE, RUN }\n\
         func f() -> void:\n\
         \tvar state: State = State.IDLE\n\
         \tstate = State.RUN\n\
         \tprint(state)\n",
    );
    let analysis = analyze(&script);
    assert!(analysis.errors.is_empty());
    assert_no_warnings(&analysis);
}

#[test]
fn warns_about_constant_asserts() {
    let (_, analysis) =
        analyze_warnings("func f() -> void:\n\tassert(true)\n\tassert(false)\n");
    let text = warning_text(&analysis);
    assert!(text.contains("Assert statement is redundant because the expression is always true."));
    assert!(
        text.contains("Assert statement will raise an error because the expression is always false.")
    );
}

#[test]
fn warns_about_enum_variables_without_default() {
    let (_, analysis) = analyze_warnings(
        "enum State { IDLE }\n\
         func f() -> void:\n\
         \tvar state: State\n\
         \tprint(state)\n",
    );
    assert!(warning_text(&analysis).contains(
        "The variable \"state\" has an enum type and does not set an explicit default value. The default will be set to \"0\"."
    ));
}

#[test]
fn types_generated_global_functions() {
    let (script, analysis) = analyze_ok(
        "func f() -> void:\n\
         \tvar text := var_to_str(1)\n\
         \tvar error := error_string(0)\n\
         \tvar wrapped := wrapi(5, 0, 3)\n\
         \tvar angle := lerp_angle(0.0, 1.0, 0.5)\n\
         \tvar joy := JOY_BUTTON_A\n\
         \tprint(text, error, wrapped, angle, joy)\n",
    );
    let f = function(&script, "f");
    assert_eq!(local_type(&analysis, f, "text"), GDScriptType::String);
    assert_eq!(local_type(&analysis, f, "error"), GDScriptType::String);
    assert_eq!(local_type(&analysis, f, "wrapped"), GDScriptType::Int);
    assert_eq!(local_type(&analysis, f, "angle"), GDScriptType::Float);
    assert_eq!(local_type(&analysis, f, "joy"), GDScriptType::Int);
}
