//! Parser and tokenizer tests.
//!
//! The expected shapes below are taken from the upstream parser behaviour
//! (`gdscript_parser.cpp` / `gdscript_tokenizer.cpp`), not from a guess:
//! operator associativity, node-path spelling, property blocks and match
//! patterns all follow the C++ implementation.

use super::*;
use crate::gdscript::tokenizer::{TOKEN_NAMES, TK_MAX};
use bodot_core::variant::Variant;

fn parse_ok(source: &str) -> Script {
    let (script, errors) = parse(source);
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    script
}

fn parse_errors(source: &str) -> Vec<ParseError> {
    let (_, errors) = parse(source);
    assert!(!errors.is_empty(), "expected parse errors");
    errors
}

fn member<'a>(class: &'a ClassNode, name: &str) -> &'a Member {
    class
        .members
        .iter()
        .find(|member| member.name() == Some(name))
        .unwrap_or_else(|| panic!("member {name} not found"))
}

fn function<'a>(class: &'a ClassNode, name: &str) -> &'a FunctionNode {
    match member(class, name) {
        Member::Function(function) => function,
        other => panic!("{name} is not a function: {other:?}"),
    }
}

fn variable<'a>(class: &'a ClassNode, name: &str) -> &'a VariableNode {
    match member(class, name) {
        Member::Variable(variable) => variable,
        other => panic!("{name} is not a variable: {other:?}"),
    }
}

fn initializer(variable: &VariableNode) -> &Expr {
    variable
        .initializer
        .as_ref()
        .unwrap_or_else(|| panic!("{} has no initializer", variable.name))
}

fn statements(function: &FunctionNode) -> &[Stmt] {
    &function
        .body
        .as_ref()
        .unwrap_or_else(|| panic!("function has no body"))
        .statements
}

fn stmt_expr(stmt: &Stmt) -> &Expr {
    match stmt {
        Stmt::Expr(expr) => expr,
        Stmt::Var(variable) => initializer(variable),
        other => panic!("statement has no expression: {other:?}"),
    }
}

fn function_var<'a>(function: &'a FunctionNode, name: &str) -> &'a VariableNode {
    statements(function)
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::Var(variable) if variable.name == name => Some(variable),
            _ => None,
        })
        .unwrap_or_else(|| panic!("local {name} not found"))
}

fn binary(expr: &Expr) -> (BinaryOp, &Expr, &Expr) {
    match expr {
        Expr::Binary { op, left, right } => (*op, left, right),
        other => panic!("expected binary expression, got {other:?}"),
    }
}

#[test]
fn token_names_match_enum() {
    assert_eq!(TOKEN_NAMES.len(), TK_MAX);
    let checks = [
        (TokenType::Annotation, "Annotation"),
        (TokenType::Literal, "Literal"),
        (TokenType::Not, "not"),
        (TokenType::StarStarEqual, "**="),
        (TokenType::When, "when"),
        (TokenType::Yield, "yield"),
        (TokenType::Underscore, "_"),
        (TokenType::Dedent, "Dedent"),
        (TokenType::ConstNan, "NaN"),
        (TokenType::TkEof, "End of file"),
    ];
    for (token_type, name) in checks {
        assert_eq!(Token::new(token_type).name(), name);
    }
}

#[test]
fn tokenizes_numbers_and_operators() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code("var x = 0x1F + 0b1010 + 1_000 + 1.5e3 + 2.5\n");

    let mut literals = Vec::new();
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::TkEof {
            break;
        }
        if token.type_ == TokenType::Literal {
            literals.push(token.literal.clone().unwrap());
        }
    }

    assert_eq!(literals.len(), 5);
    assert!(matches!(literals[0], Variant::Int(31)));
    assert!(matches!(literals[1], Variant::Int(10)));
    assert!(matches!(literals[2], Variant::Int(1000)));
    assert!(matches!(literals[3], Variant::Float(value) if (value - 1500.0).abs() < f64::EPSILON));
    assert!(matches!(literals[4], Variant::Float(value) if (value - 2.5).abs() < f64::EPSILON));
}

#[test]
fn tokenizes_string_forms() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code(
        "var a = \"hi\\n\"\nvar b = r\"c:\\path\"\nvar c = &\"name\"\nvar d = ^\"Path/To\"\nvar e = \"\"\"multi\nline\"\"\"\n",
    );

    let mut literals = Vec::new();
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::TkEof {
            break;
        }
        if token.type_ == TokenType::Literal {
            literals.push(token.literal.clone().unwrap());
        }
    }

    assert_eq!(literals.len(), 5);
    match &literals[0] {
        Variant::String(value) => assert_eq!(value.as_str(), "hi\n"),
        other => panic!("expected string, got {other:?}"),
    }
    match &literals[1] {
        Variant::String(value) => assert_eq!(value.as_str(), "c:\\path"),
        other => panic!("expected raw string, got {other:?}"),
    }
    match &literals[2] {
        Variant::StringName(value) => assert_eq!(value.as_str(), "name"),
        other => panic!("expected StringName, got {other:?}"),
    }
    assert!(matches!(&literals[3], Variant::NodePath(_)));
    match &literals[4] {
        Variant::String(value) => assert_eq!(value.as_str(), "multi\nline"),
        other => panic!("expected multiline string, got {other:?}"),
    }
}

#[test]
fn tokenizes_indentation() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code("func f():\n\tif x:\n\t\tpass\n");

    let mut types = Vec::new();
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::TkEof {
            break;
        }
        types.push(token.type_);
    }

    use TokenType::*;
    assert_eq!(
        types,
        vec![
            Func,
            Identifier,
            ParenthesisOpen,
            ParenthesisClose,
            Colon,
            Newline,
            Indent,
            If,
            Identifier,
            Colon,
            Newline,
            Indent,
            Pass,
            Newline,
            Dedent,
            Dedent,
        ]
    );
}

#[test]
fn reports_invalid_escape() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code("var s = \"bad\\q\"\n");
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::Error {
            match &token.literal {
                Some(Variant::String(message)) => {
                    assert_eq!(message.as_str(), "Invalid escape in string.");
                    return;
                }
                other => panic!("unexpected error payload: {other:?}"),
            }
        }
        if token.type_ == TokenType::TkEof {
            panic!("no error token produced");
        }
    }
}

#[test]
fn reports_unterminated_string() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code("var s = \"unterminated\n");
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::Error {
            match &token.literal {
                Some(Variant::String(message)) => {
                    assert_eq!(message.as_str(), "Unterminated string.");
                    return;
                }
                other => panic!("unexpected error payload: {other:?}"),
            }
        }
        if token.type_ == TokenType::TkEof {
            panic!("no error token produced");
        }
    }
}

#[test]
fn reports_mixed_indentation() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code("func f():\n\tpass\n\t  pass\n");
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::Error {
            match &token.literal {
                Some(Variant::String(message)) => {
                    assert_eq!(
                        message.as_str(),
                        "Mixed use of tabs and spaces for indentation."
                    );
                    return;
                }
                other => panic!("unexpected error payload: {other:?}"),
            }
        }
        if token.type_ == TokenType::TkEof {
            panic!("no error token produced");
        }
    }
}

#[test]
fn parses_class_header_and_members() {
    let script = parse_ok(
        "@tool\nclass_name Player extends Node2D\n\nsignal hit(damage: int, source)\nenum State { IDLE, RUN = 2 }\nconst MAX_SPEED := 100\nstatic var instances = 0\n@export var speed: float = 10.0\nfunc _ready() -> void:\n\tpass\n",
    );

    assert_eq!(script.class.name.as_deref(), Some("Player"));
    assert_eq!(script.class.extends_chain, vec!["Node2D".to_string()]);
    assert!(script
        .class
        .annotations
        .iter()
        .any(|annotation| annotation.name == "@tool"));

    match member(&script.class, "hit") {
        Member::Signal(signal) => {
            assert_eq!(signal.parameters.len(), 2);
            assert_eq!(signal.parameters[0].name, "damage");
            assert_eq!(
                signal.parameters[0].type_.as_ref().unwrap().chain,
                vec!["int".to_string()]
            );
            assert_eq!(signal.parameters[1].name, "source");
        }
        other => panic!("expected signal, got {other:?}"),
    }

    match member(&script.class, "State") {
        Member::Enum(enum_node) => {
            assert_eq!(enum_node.name.as_deref(), Some("State"));
            assert_eq!(enum_node.values[0].name, "IDLE");
            assert_eq!(enum_node.values[1].name, "RUN");
            assert!(matches!(
                enum_node.values[1].value.as_ref().unwrap(),
                Expr::Literal(Variant::Int(2))
            ));
        }
        other => panic!("expected enum, got {other:?}"),
    }

    match member(&script.class, "MAX_SPEED") {
        Member::Constant(constant) => {
            assert!(constant.infer_datatype);
            assert!(matches!(
                constant.value.as_ref().unwrap(),
                Expr::Literal(Variant::Int(100))
            ));
        }
        other => panic!("expected constant, got {other:?}"),
    }

    let instances = variable(&script.class, "instances");
    assert!(instances.is_static);

    let speed = variable(&script.class, "speed");
    assert_eq!(
        speed.type_.as_ref().unwrap().chain,
        vec!["float".to_string()]
    );
    assert!(matches!(initializer(speed), Expr::Literal(Variant::Float(_))));
    assert!(speed
        .annotations
        .iter()
        .any(|annotation| annotation.name == "@export"));

    let ready = function(&script.class, "_ready");
    assert!(ready.return_type.as_ref().unwrap().is_void);
    assert_eq!(statements(ready).len(), 1);
    assert!(matches!(statements(ready)[0], Stmt::Pass));
}

#[test]
fn parses_property_get_and_set_blocks() {
    let script = parse_ok(
        "var health: int = 0:\n\tset(value):\n\t\thealth = value\n\tget:\n\t\treturn health\n",
    );
    let health = variable(&script.class, "health");
    assert_eq!(health.property, PropertyKind::Inline);

    let setter = health.setter.as_ref().unwrap();
    assert_eq!(setter.name.as_deref(), Some("@health_setter"));
    assert_eq!(setter.parameters[0].name, "value");
    assert!(matches!(
        &statements(setter)[0],
        Stmt::Expr(Expr::Assignment { .. })
    ));

    let getter = health.getter.as_ref().unwrap();
    assert_eq!(getter.name.as_deref(), Some("@health_getter"));
    match &statements(getter)[0] {
        Stmt::Return(Some(Expr::Identifier(name))) => assert_eq!(name, "health"),
        other => panic!("expected return health, got {other:?}"),
    }
}

#[test]
fn parses_setget_property() {
    let script = parse_ok("var health: int = 0:\n\tget = _get_health, set = _set_health\n");
    let health = variable(&script.class, "health");
    assert_eq!(health.property, PropertyKind::SetGet);
    assert_eq!(health.getter_method.as_deref(), Some("_get_health"));
    assert_eq!(health.setter_method.as_deref(), Some("_set_health"));
}

#[test]
fn parses_control_flow_and_precedence() {
    let script = parse_ok(
        "func f(a, b = 1, ...rest):\n\tvar x = 1 + 2 * 3 ** 2\n\tif x > 2 and not (a is int):\n\t\tx += 1\n\telif x in [1, 2]:\n\t\tx = -x\n\telse:\n\t\tx = a if b else 0\n\tfor i in range(10):\n\t\tcontinue\n\twhile x < 10:\n\t\tbreak\n\treturn x\n",
    );

    let f = function(&script.class, "f");
    assert_eq!(f.parameters.len(), 2);
    assert_eq!(f.parameters[0].name, "a");
    assert!(f.parameters[0].default_value.is_none());
    assert_eq!(f.parameters[1].name, "b");
    assert!(f.parameters[1].default_value.is_some());
    assert_eq!(f.rest_parameter.as_ref().unwrap().name, "rest");

    // 1 + 2 * 3 ** 2 == 1 + (2 * (3 ** 2))
    let x = function_var(f, "x");
    let (op, left, right) = binary(initializer(x));
    assert_eq!(op, BinaryOp::Add);
    assert!(matches!(left, Expr::Literal(Variant::Int(1))));
    let (op, _, power) = binary(right);
    assert_eq!(op, BinaryOp::Mul);
    let (op, _, exponent) = binary(power);
    assert_eq!(op, BinaryOp::Pow);
    assert!(matches!(exponent, Expr::Literal(Variant::Int(2))));

    let Stmt::If {
        condition,
        true_block: _,
        false_block,
    } = &statements(f)[1]
    else {
        panic!("expected if");
    };
    let (op, _, not_expr) = binary(condition);
    assert_eq!(op, BinaryOp::LogicAnd);
    match not_expr {
        Expr::Unary { op, operand } => {
            assert_eq!(*op, UnaryOp::LogicNot);
            assert!(matches!(**operand, Expr::TypeTest { .. }));
        }
        other => panic!("expected not, got {other:?}"),
    }

    let elif_suite = false_block.as_ref().unwrap();
    let Stmt::If { condition, .. } = &elif_suite.statements[0] else {
        panic!("expected elif");
    };
    let (op, _, _) = binary(condition);
    assert_eq!(op, BinaryOp::In);

    let else_suite = match &elif_suite.statements[0] {
        Stmt::If { false_block, .. } => false_block.as_ref().unwrap(),
        _ => unreachable!(),
    };
    match &else_suite.statements[0] {
        Stmt::Expr(Expr::Assignment { value, .. }) => {
            assert!(matches!(**value, Expr::Ternary { .. }));
        }
        other => panic!("expected ternary assignment, got {other:?}"),
    }

    let Stmt::For {
        variable,
        iter,
        body,
        ..
    } = &statements(f)[2]
    else {
        panic!("expected for");
    };
    assert_eq!(variable, "i");
    assert!(matches!(iter, Expr::Call { function_name, .. } if function_name == "range"));
    assert!(matches!(body.statements[0], Stmt::Continue));

    let Stmt::While { condition, body } = &statements(f)[3] else {
        panic!("expected while");
    };
    assert_eq!(binary(condition).0, BinaryOp::Less);
    assert!(matches!(body.statements[0], Stmt::Break));

    match &statements(f)[4] {
        Stmt::Return(Some(Expr::Identifier(name))) => assert_eq!(name, "x"),
        other => panic!("expected return x, got {other:?}"),
    }
}

#[test]
fn power_stays_left_associative() {
    let script = parse_ok("func f():\n\tvar x = 2 ** 3 ** 2\n");
    let f = function(&script.class, "f");
    let x = function_var(f, "x");
    let (op, left, _) = binary(initializer(x));
    assert_eq!(op, BinaryOp::Pow);
    // (2 ** 3) ** 2: the left side is itself a power node.
    assert_eq!(binary(left).0, BinaryOp::Pow);
}

#[test]
fn parses_node_paths_unique_names_preload_and_lambdas() {
    let script = parse_ok(
        "func f():\n\tvar a = $Player/Sprite2D\n\tvar b = $\"Player/Sprite2D\"\n\tvar c = %HealthBar\n\tvar d = preload(\"res://x.tscn\")\n\tvar e = func(x: int) -> int: return x + 1\n",
    );
    let f = function(&script.class, "f");

    let a = initializer(function_var(f, "a"));
    match a {
        Expr::GetNode {
            full_path,
            use_dollar,
        } => {
            assert_eq!(full_path, "Player/Sprite2D");
            assert!(use_dollar);
        }
        other => panic!("expected node path, got {other:?}"),
    }

    let b = initializer(function_var(f, "b"));
    match b {
        Expr::GetNode {
            full_path,
            use_dollar,
        } => {
            assert_eq!(full_path, "Player/Sprite2D");
            assert!(use_dollar);
        }
        other => panic!("expected node path, got {other:?}"),
    }

    // `%HealthBar` keeps the `%` in the path and is not a `$` access; the
    // analyzer resolves it as a unique-name lookup.
    let c = initializer(function_var(f, "c"));
    match c {
        Expr::GetNode {
            full_path,
            use_dollar,
        } => {
            assert_eq!(full_path, "%HealthBar");
            assert!(!use_dollar);
        }
        other => panic!("expected unique node path, got {other:?}"),
    }

    match initializer(function_var(f, "d")) {
        Expr::Preload { path } => match &**path {
            Expr::Literal(Variant::String(value)) => assert_eq!(value.as_str(), "res://x.tscn"),
            other => panic!("expected string path, got {other:?}"),
        },
        other => panic!("expected preload, got {other:?}"),
    }

    match initializer(function_var(f, "e")) {
        Expr::Lambda(lambda) => {
            assert_eq!(lambda.parameters.len(), 1);
            assert_eq!(lambda.parameters[0].name, "x");
            assert_eq!(
                lambda.parameters[0].type_.as_ref().unwrap().chain,
                vec!["int".to_string()]
            );
            assert_eq!(
                lambda.return_type.as_ref().unwrap().chain,
                vec!["int".to_string()]
            );
            match &lambda.body.as_ref().unwrap().statements[0] {
                Stmt::Return(Some(Expr::Binary { op, .. })) => assert_eq!(*op, BinaryOp::Add),
                other => panic!("expected return x + 1, got {other:?}"),
            }
        }
        other => panic!("expected lambda, got {other:?}"),
    }
}

#[test]
fn parses_ternary_cast_type_test_and_membership() {
    let script = parse_ok(
        "func f(a):\n\tvar x = a as Node2D\n\tvar y = a is Node2D\n\tvar z = a is not Node2D\n\tvar w = a not in [1, 2]\n\tvar t = 1 if a else 2\n",
    );
    let f = function(&script.class, "f");

    assert!(matches!(
        initializer(function_var(f, "x")),
        Expr::Cast { .. }
    ));
    assert!(matches!(
        initializer(function_var(f, "y")),
        Expr::TypeTest { .. }
    ));
    match initializer(function_var(f, "z")) {
        Expr::Unary { op, operand } => {
            assert_eq!(*op, UnaryOp::LogicNot);
            assert!(matches!(**operand, Expr::TypeTest { .. }));
        }
        other => panic!("expected is not, got {other:?}"),
    }
    match initializer(function_var(f, "w")) {
        Expr::Unary { op, operand } => {
            assert_eq!(*op, UnaryOp::LogicNot);
            assert_eq!(binary(operand).0, BinaryOp::In);
        }
        other => panic!("expected not in, got {other:?}"),
    }
    assert!(matches!(
        initializer(function_var(f, "t")),
        Expr::Ternary { .. }
    ));
}

#[test]
fn parses_typed_collections_and_dictionary_styles() {
    let script = parse_ok(
        "var a: Array[int] = [1]\nvar b: Dictionary[String, int] = {\"one\": 1}\nvar c = { key = 1 }\n",
    );

    let a = variable(&script.class, "a");
    let a_type = a.type_.as_ref().unwrap();
    assert_eq!(a_type.chain, vec!["Array".to_string()]);
    assert_eq!(a_type.container_types[0].chain, vec!["int".to_string()]);

    let b = variable(&script.class, "b");
    let b_type = b.type_.as_ref().unwrap();
    assert_eq!(b_type.chain, vec!["Dictionary".to_string()]);
    assert_eq!(b_type.container_types.len(), 2);

    match initializer(variable(&script.class, "c")) {
        Expr::Dictionary { style, elements } => {
            assert_eq!(*style, DictStyle::Lua);
            assert_eq!(elements.len(), 1);
        }
        other => panic!("expected dictionary, got {other:?}"),
    }
}

#[test]
fn parses_multiline_lambda_inside_call() {
    let script = parse_ok(
        "func f():\n\tbtn.pressed.connect(func():\n\t\tprint(\"hi\")\n\t)\n",
    );
    let f = function(&script.class, "f");
    let expr = stmt_expr(&statements(f)[0]);
    match expr {
        Expr::Call {
            function_name,
            arguments,
            ..
        } => {
            assert_eq!(function_name, "connect");
            assert_eq!(arguments.len(), 1);
            match &arguments[0] {
                Expr::Lambda(lambda) => {
                    assert_eq!(lambda.body.as_ref().unwrap().statements.len(), 1);
                }
                other => panic!("expected lambda argument, got {other:?}"),
            }
        }
        other => panic!("expected call, got {other:?}"),
    }
}

#[test]
fn parses_match_branches_and_patterns() {
    let script = parse_ok(
        "func f(x):\n\tmatch x:\n\t\t1, 2:\n\t\t\tpass\n\t\tvar y:\n\t\t\tprint(y)\n\t\t[1, 2, ..]:\n\t\t\tpass\n\t\t{\"k\": var v, ..}:\n\t\t\tprint(v)\n\t\tvar z when z > 0:\n\t\t\tpass\n\t\t_:\n\t\t\tpass\n",
    );
    let f = function(&script.class, "f");
    let Stmt::Match { branches, .. } = &statements(f)[0] else {
        panic!("expected match");
    };
    assert_eq!(branches.len(), 6);
    assert!(matches!(branches[0].patterns[0], Pattern::Literal(Variant::Int(1))));
    assert!(matches!(branches[0].patterns[1], Pattern::Literal(Variant::Int(2))));
    assert!(matches!(branches[1].patterns[0], Pattern::Bind(ref name) if name == "y"));
    match &branches[2].patterns[0] {
        Pattern::Array(items) => {
            assert_eq!(items.len(), 3);
            assert!(matches!(items[2], Pattern::Rest));
        }
        other => panic!("expected array pattern, got {other:?}"),
    }
    match &branches[3].patterns[0] {
        Pattern::Dictionary(items) => {
            assert_eq!(items.len(), 2);
            assert!(matches!(items[0].1, Pattern::Bind(_)));
            assert!(matches!(items[1].1, Pattern::Rest));
        }
        other => panic!("expected dictionary pattern, got {other:?}"),
    }
    assert!(branches[4].guard.is_some());
    assert!(matches!(branches[5].patterns[0], Pattern::Wildcard));
}

#[test]
fn parses_annotations_with_arguments() {
    let script = parse_ok(
        "func f():\n\tpass\n@rpc(\"any_peer\", \"call_local\")\nfunc g():\n\tpass\n@export_range(0, 100, 1)\nvar speed = 1\n",
    );
    let g = function(&script.class, "g");
    assert_eq!(g.annotations.len(), 1);
    assert_eq!(g.annotations[0].name, "@rpc");
    assert_eq!(g.annotations[0].arguments.len(), 2);

    let speed = variable(&script.class, "speed");
    assert_eq!(speed.annotations[0].name, "@export_range");
    assert_eq!(speed.annotations[0].arguments.len(), 3);
}

#[test]
fn modulo_and_unique_name_are_distinct() {
    let script = parse_ok("func f(a, b):\n\tvar x = a % b\n\tvar y = %Health\n");
    let f = function(&script.class, "f");
    assert_eq!(binary(initializer(function_var(f, "x"))).0, BinaryOp::Mod);
    assert!(matches!(
        initializer(function_var(f, "y")),
        Expr::GetNode { .. }
    ));
}

#[test]
fn reports_unknown_annotation() {
    let errors = parse_errors("@bogus\nvar x = 1\n");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("Unrecognized annotation")));
}

#[test]
fn reports_script_annotation_after_extends() {
    let errors = parse_errors("extends Node\n@tool\nvar x = 1\n");
    assert!(errors.iter().any(|error| error
        .message
        .contains("must be at the top of the script")));
}

#[test]
fn reports_missing_function_colon() {
    let errors = parse_errors("func f()\n\tpass\n");
    assert!(!errors.is_empty());
}

#[test]
fn reports_duplicate_member() {
    let errors = parse_errors("var x = 1\nvar x = 2\n");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("has the same name")));
}

#[test]
fn reports_break_outside_loop() {
    let errors = parse_errors("func f():\n\tbreak\n");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("outside of a loop")));
}

#[test]
fn reports_assign_to_non_target() {
    let errors = parse_errors("func f():\n\t1 = 2\n");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("can be used as assignment target")));
}

#[test]
fn integer_literals_saturate() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code(
        "var a = 99999999999999999999999999\nvar b = 0xFFFFFFFFFFFFFFFFFF\nvar c = -0xFFFFFFFFFFFFFFFFFF\n",
    );
    let mut ints = Vec::new();
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::TkEof {
            break;
        }
        if let Some(Variant::Int(value)) = token.literal {
            ints.push(value);
        }
    }
    assert_eq!(ints, vec![i64::MAX, i64::MAX, i64::MIN]);
}

#[test]
fn decodes_unicode_and_surrogate_escapes() {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_source_code(
        r#"var a = "\u00e9"
var b = "\U01F600"
var c = "\uD83D\uDE00"
"#,
    );
    let mut strings = Vec::new();
    loop {
        let token = tokenizer.scan();
        if token.type_ == TokenType::TkEof {
            break;
        }
        if let Some(Variant::String(value)) = token.literal {
            strings.push(value.as_str().to_string());
        }
    }
    assert_eq!(strings, vec!["\u{e9}", "\u{1F600}", "\u{1F600}"]);
}
