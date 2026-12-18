//! GDScript 2.0 parser, ported from `modules/gdscript/gdscript_parser.cpp`.
//!
//! The parser consumes the token stream produced by [`Tokenizer`] with the
//! same Pratt precedence machine upstream uses (including its exact rule table)
//! and builds the AST in [`super::ast`]. It reports errors instead of aborting,
//! so a malformed file still yields the tree parts that parsed.

use super::ast::*;
use super::tokenizer::{Token, TokenType, Tokenizer};
use bodot_core::variant::Variant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Prec {
    None = 0,
    Assignment,
    Cast,
    Ternary,
    LogicOr,
    LogicAnd,
    LogicNot,
    ContentTest,
    Comparison,
    BitOr,
    BitXor,
    BitAnd,
    BitShift,
    AdditionSubtraction,
    Factor,
    Sign,
    BitNot,
    Power,
    TypeTest,
    Await,
    Call,
    Attribute,
    Subscript,
    Primary,
}

fn next_prec(p: Prec) -> Prec {
    match p {
        Prec::None => Prec::Assignment,
        Prec::Assignment => Prec::Cast,
        Prec::Cast => Prec::Ternary,
        Prec::Ternary => Prec::LogicOr,
        Prec::LogicOr => Prec::LogicAnd,
        Prec::LogicAnd => Prec::LogicNot,
        Prec::LogicNot => Prec::ContentTest,
        Prec::ContentTest => Prec::Comparison,
        Prec::Comparison => Prec::BitOr,
        Prec::BitOr => Prec::BitXor,
        Prec::BitXor => Prec::BitAnd,
        Prec::BitAnd => Prec::BitShift,
        Prec::BitShift => Prec::AdditionSubtraction,
        Prec::AdditionSubtraction => Prec::Factor,
        Prec::Factor => Prec::Sign,
        Prec::Sign => Prec::BitNot,
        Prec::BitNot => Prec::Power,
        Prec::Power => Prec::TypeTest,
        Prec::TypeTest => Prec::Await,
        Prec::Await => Prec::Call,
        Prec::Call => Prec::Attribute,
        Prec::Attribute => Prec::Subscript,
        Prec::Subscript => Prec::Primary,
        Prec::Primary => Prec::Primary,
    }
}

// Annotation target flags, matching `AnnotationInfo::TargetKind`.
const T_SCRIPT: u32 = 1 << 0;
const T_CLASS: u32 = 1 << 1;
const T_VARIABLE: u32 = 1 << 2;
const T_CONSTANT: u32 = 1 << 3;
const T_SIGNAL: u32 = 1 << 4;
const T_FUNCTION: u32 = 1 << 5;
const T_STATEMENT: u32 = 1 << 6;
const T_STANDALONE: u32 = 1 << 7;
const T_CLASS_LEVEL: u32 = T_CLASS | T_VARIABLE | T_CONSTANT | T_SIGNAL | T_FUNCTION;

fn annotation_targets(name: &str) -> Option<u32> {
    Some(match name {
        "@tool" | "@icon" | "@static_unload" => T_SCRIPT,
        "@abstract" => T_SCRIPT | T_CLASS | T_FUNCTION,
        "@onready" => T_VARIABLE,
        "@export"
        | "@export_enum"
        | "@export_file"
        | "@export_file_path"
        | "@export_dir"
        | "@export_global_file"
        | "@export_global_dir"
        | "@export_multiline"
        | "@export_placeholder"
        | "@export_range"
        | "@export_exp_easing"
        | "@export_color_no_alpha"
        | "@export_node_path"
        | "@export_flags"
        | "@export_flags_2d_render"
        | "@export_flags_2d_physics"
        | "@export_flags_2d_navigation"
        | "@export_flags_3d_render"
        | "@export_flags_3d_physics"
        | "@export_flags_3d_navigation"
        | "@export_flags_avoidance"
        | "@export_storage"
        | "@export_custom"
        | "@export_tool_button" => T_VARIABLE,
        "@export_category" | "@export_group" | "@export_subgroup" => T_STANDALONE,
        "@warning_ignore" => T_CLASS_LEVEL | T_STATEMENT,
        "@warning_ignore_start" | "@warning_ignore_restore" => T_STANDALONE,
        "@rpc" => T_FUNCTION,
        _ => return None,
    })
}

fn applies(name: &str, target: u32) -> bool {
    annotation_targets(name).is_some_and(|t| t & target != 0)
}

#[derive(Clone, Copy)]
enum PrefixKind {
    Identifier,
    Literal,
    Unary,
    GetNode,
    Await,
    Lambda,
    Preload,
    SelfExpr,
    Grouping,
    Array,
    Dictionary,
    BuiltinConstant,
    Yield,
    Call,
}

#[derive(Clone, Copy)]
enum InfixKind {
    Binary,
    Ternary,
    Assignment,
    Cast,
    TypeTest,
    NotIn,
    Attribute,
    Subscript,
    Call,
    Invalid,
}

fn prefix_kind(t: TokenType) -> Option<PrefixKind> {
    use PrefixKind::*;
    Some(match t {
        TokenType::Identifier => Identifier,
        TokenType::Literal => Literal,
        TokenType::Plus
        | TokenType::Minus
        | TokenType::Tilde
        | TokenType::Not
        | TokenType::Bang => Unary,
        TokenType::Percent | TokenType::Dollar => GetNode,
        TokenType::Await => Await,
        TokenType::Func => Lambda,
        TokenType::Preload => Preload,
        TokenType::Self_ => SelfExpr,
        TokenType::ParenthesisOpen => Grouping,
        TokenType::BracketOpen => Array,
        TokenType::BraceOpen => Dictionary,
        TokenType::ConstPi | TokenType::ConstTau | TokenType::ConstInf | TokenType::ConstNan => {
            BuiltinConstant
        }
        TokenType::Yield => Yield,
        TokenType::Super => Call,
        _ => return None,
    })
}

fn infix_prec(t: TokenType) -> Prec {
    match t {
        TokenType::Less
        | TokenType::LessEqual
        | TokenType::Greater
        | TokenType::GreaterEqual
        | TokenType::EqualEqual
        | TokenType::BangEqual => Prec::Comparison,
        TokenType::And | TokenType::AmpersandAmpersand => Prec::LogicAnd,
        TokenType::Or | TokenType::PipePipe => Prec::LogicOr,
        TokenType::Not => Prec::ContentTest,
        TokenType::Ampersand => Prec::BitAnd,
        TokenType::Pipe => Prec::BitOr,
        TokenType::Caret => Prec::BitXor,
        TokenType::LessLess | TokenType::GreaterGreater => Prec::BitShift,
        TokenType::Plus | TokenType::Minus => Prec::AdditionSubtraction,
        TokenType::Star | TokenType::Slash | TokenType::Percent => Prec::Factor,
        TokenType::StarStar => Prec::Power,
        TokenType::Equal
        | TokenType::PlusEqual
        | TokenType::MinusEqual
        | TokenType::StarEqual
        | TokenType::StarStarEqual
        | TokenType::SlashEqual
        | TokenType::PercentEqual
        | TokenType::LessLessEqual
        | TokenType::GreaterGreaterEqual
        | TokenType::AmpersandEqual
        | TokenType::PipeEqual
        | TokenType::CaretEqual => Prec::Assignment,
        TokenType::If => Prec::Ternary,
        TokenType::As => Prec::Cast,
        TokenType::TkIn => Prec::ContentTest,
        TokenType::Is => Prec::TypeTest,
        TokenType::BracketOpen => Prec::Subscript,
        TokenType::ParenthesisOpen => Prec::Call,
        TokenType::Period => Prec::Attribute,
        TokenType::QuestionMark => Prec::Cast,
        _ => Prec::None,
    }
}

fn infix_kind(t: TokenType) -> Option<InfixKind> {
    use InfixKind::*;
    Some(match t {
        TokenType::Less
        | TokenType::LessEqual
        | TokenType::Greater
        | TokenType::GreaterEqual
        | TokenType::EqualEqual
        | TokenType::BangEqual
        | TokenType::And
        | TokenType::AmpersandAmpersand
        | TokenType::Or
        | TokenType::PipePipe
        | TokenType::Ampersand
        | TokenType::Pipe
        | TokenType::Caret
        | TokenType::LessLess
        | TokenType::GreaterGreater
        | TokenType::Plus
        | TokenType::Minus
        | TokenType::Star
        | TokenType::Slash
        | TokenType::Percent
        | TokenType::StarStar
        | TokenType::TkIn => Binary,
        TokenType::Not => NotIn,
        TokenType::Equal
        | TokenType::PlusEqual
        | TokenType::MinusEqual
        | TokenType::StarEqual
        | TokenType::StarStarEqual
        | TokenType::SlashEqual
        | TokenType::PercentEqual
        | TokenType::LessLessEqual
        | TokenType::GreaterGreaterEqual
        | TokenType::AmpersandEqual
        | TokenType::PipeEqual
        | TokenType::CaretEqual => Assignment,
        TokenType::If => Ternary,
        TokenType::As => Cast,
        TokenType::Is => TypeTest,
        TokenType::BracketOpen => Subscript,
        TokenType::ParenthesisOpen => Call,
        TokenType::Period => Attribute,
        TokenType::QuestionMark => Invalid,
        _ => return None,
    })
}

fn binary_op(t: TokenType) -> BinaryOp {
    match t {
        TokenType::Plus => BinaryOp::Add,
        TokenType::Minus => BinaryOp::Sub,
        TokenType::Star => BinaryOp::Mul,
        TokenType::Slash => BinaryOp::Div,
        TokenType::Percent => BinaryOp::Mod,
        TokenType::StarStar => BinaryOp::Pow,
        TokenType::LessLess => BinaryOp::ShiftLeft,
        TokenType::GreaterGreater => BinaryOp::ShiftRight,
        TokenType::Ampersand => BinaryOp::BitAnd,
        TokenType::Pipe => BinaryOp::BitOr,
        TokenType::Caret => BinaryOp::BitXor,
        TokenType::And | TokenType::AmpersandAmpersand => BinaryOp::LogicAnd,
        TokenType::Or | TokenType::PipePipe => BinaryOp::LogicOr,
        TokenType::TkIn => BinaryOp::In,
        TokenType::EqualEqual => BinaryOp::Equal,
        TokenType::BangEqual => BinaryOp::NotEqual,
        TokenType::Less => BinaryOp::Less,
        TokenType::LessEqual => BinaryOp::LessEqual,
        TokenType::Greater => BinaryOp::Greater,
        TokenType::GreaterEqual => BinaryOp::GreaterEqual,
        _ => BinaryOp::Add,
    }
}

fn assign_op(t: TokenType) -> AssignOp {
    match t {
        TokenType::Equal => AssignOp::None,
        TokenType::PlusEqual => AssignOp::Add,
        TokenType::MinusEqual => AssignOp::Sub,
        TokenType::StarEqual => AssignOp::Mul,
        TokenType::StarStarEqual => AssignOp::Pow,
        TokenType::SlashEqual => AssignOp::Div,
        TokenType::PercentEqual => AssignOp::Mod,
        TokenType::LessLessEqual => AssignOp::ShiftLeft,
        TokenType::GreaterGreaterEqual => AssignOp::ShiftRight,
        TokenType::AmpersandEqual => AssignOp::BitAnd,
        TokenType::PipeEqual => AssignOp::BitOr,
        TokenType::CaretEqual => AssignOp::BitXor,
        _ => AssignOp::None,
    }
}

pub struct Parser {
    tokenizer: Tokenizer,
    current: Token,
    previous: Token,
    errors: Vec<ParseError>,
    multiline_stack: Vec<bool>,
    annotation_stack: Vec<Annotation>,
    can_break: bool,
    can_continue: bool,
    in_lambda: bool,
    lambda_ended: bool,
    current_function_is_static: bool,
    current_function_name: Option<String>,
    coroutine_stack: Vec<bool>,
}

impl Parser {
    pub fn new() -> Self {
        Self {
            tokenizer: Tokenizer::new(),
            current: Token::new(TokenType::Empty),
            previous: Token::new(TokenType::Empty),
            errors: Vec::new(),
            multiline_stack: Vec::new(),
            annotation_stack: Vec::new(),
            can_break: false,
            can_continue: false,
            in_lambda: false,
            lambda_ended: false,
            current_function_is_static: false,
            current_function_name: None,
            coroutine_stack: Vec::new(),
        }
    }

    /// Parses a whole GDScript source file.
    pub fn parse_source(&mut self, source: &str) -> (Script, Vec<ParseError>) {
        self.tokenizer.set_source_code(source);
        self.current = self.tokenizer.scan();
        self.previous = Token::new(TokenType::Empty);
        self.parse_program()
    }

    fn advance(&mut self) -> Token {
        let next = self.tokenizer.scan();
        self.previous = std::mem::replace(&mut self.current, next);
        self.previous.clone()
    }

    fn check(&self, t: TokenType) -> bool {
        self.current.type_ == t
    }

    fn match_(&mut self, t: TokenType) -> bool {
        if self.check(t) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn consume(&mut self, t: TokenType, message: impl Into<String>) -> bool {
        if self.check(t) {
            self.advance();
            true
        } else {
            self.error(message);
            false
        }
    }

    fn error(&mut self, message: impl Into<String>) {
        self.errors.push(ParseError::new(
            message,
            self.current.start_line,
            self.current.start_column,
        ));
    }

    fn is_at_end(&self) -> bool {
        self.current.type_ == TokenType::TkEof
    }

    fn is_statement_end(&self) -> bool {
        self.lambda_ended || self.in_lambda || self.is_statement_end_token()
    }

    fn is_statement_end_token(&self) -> bool {
        matches!(
            self.current.type_,
            TokenType::Newline | TokenType::Semicolon | TokenType::TkEof
        )
    }

    fn push_multiline(&mut self, state: bool) {
        self.multiline_stack.push(state);
        self.tokenizer.set_multiline_mode(state);
    }

    fn pop_multiline(&mut self) {
        self.multiline_stack.pop();
        let state = *self.multiline_stack.last().unwrap_or(&false);
        self.tokenizer.set_multiline_mode(state);
    }

    fn end_statement(&mut self, context: &str) {
        let mut found = false;
        while self.is_statement_end() && !self.is_at_end() {
            if self.is_statement_end_token() {
                self.advance();
            } else if self.lambda_ended {
                self.lambda_ended = false;
                found = true;
                break;
            } else {
                if !found {
                    self.lambda_ended = true;
                    found = true;
                }
                break;
            }
            found = true;
        }
        if !found && !self.is_at_end() {
            let name = self.current.name();
            self.error(format!(
                "Expected end of statement after {}, found \"{}\" instead.",
                context, name
            ));
        }
    }

    fn flush_annotations_to(&mut self, out: &mut Vec<Annotation>) {
        out.append(&mut self.annotation_stack);
    }

    fn take_annotations(&mut self, target: u32, kind: &str) -> Vec<Annotation> {
        let stack = std::mem::take(&mut self.annotation_stack);
        let mut out = Vec::new();
        for annotation in stack {
            if applies(&annotation.name, target) {
                out.push(annotation);
            } else {
                self.errors.push(ParseError::new(
                    format!(
                        "Annotation \"{}\" cannot be applied to a {}.",
                        annotation.name, kind
                    ),
                    annotation.line,
                    1,
                ));
            }
        }
        out
    }

    fn parse_program(&mut self) -> (Script, Vec<ParseError>) {
        let mut head = ClassNode {
            line: 1,
            ..Default::default()
        };
        let mut can_have_class_or_extends = true;

        while !self.check(TokenType::TkEof) {
            if self.match_(TokenType::Annotation) {
                if let Some(annotation) =
                    self.parse_annotation(T_SCRIPT | T_CLASS_LEVEL | T_STANDALONE)
                {
                    if applies(&annotation.name, T_CLASS) {
                        // Could apply to the head or to a following inner class.
                        self.annotation_stack.push(annotation);
                    } else if applies(&annotation.name, T_SCRIPT) {
                        self.flush_annotations_to(&mut head.annotations);
                        head.annotations.push(annotation);
                    } else if applies(&annotation.name, T_STANDALONE) {
                        if self.previous.type_ != TokenType::Newline {
                            self.error("Expected newline after a standalone annotation.");
                        }
                        if matches!(
                            annotation.name.as_str(),
                            "@export_category" | "@export_group" | "@export_subgroup"
                        ) {
                            head.groups.push(annotation);
                            can_have_class_or_extends = false;
                            break;
                        } else if matches!(
                            annotation.name.as_str(),
                            "@warning_ignore_start" | "@warning_ignore_restore"
                        ) {
                            // Resolved and applied in the parser.
                        } else {
                            self.error("Unexpected standalone annotation.");
                        }
                    } else {
                        self.annotation_stack.push(annotation);
                        can_have_class_or_extends = false;
                        break;
                    }
                }
            } else if !self.parse_standalone_string() {
                break;
            }
        }

        while can_have_class_or_extends {
            match self.current.type_ {
                TokenType::ClassName => {
                    self.flush_annotations_to(&mut head.annotations);
                    self.advance();
                    if head.name.is_some() {
                        self.error("\"class_name\" can only be used once.");
                    } else {
                        self.parse_class_name(&mut head);
                    }
                }
                TokenType::Extends => {
                    self.flush_annotations_to(&mut head.annotations);
                    self.advance();
                    if head.extends_used {
                        self.error("\"extends\" can only be used once.");
                    } else {
                        self.parse_extends(&mut head);
                        self.end_statement("superclass");
                    }
                }
                TokenType::TkEof => {
                    self.flush_annotations_to(&mut head.annotations);
                    can_have_class_or_extends = false;
                }
                TokenType::Literal => {
                    if !self.parse_standalone_string() {
                        can_have_class_or_extends = false;
                    }
                }
                _ => can_have_class_or_extends = false,
            }
        }

        self.parse_class_body(&mut head, true);

        if !self.check(TokenType::TkEof) {
            self.error("Expected end of file.");
        }

        let unused = std::mem::take(&mut self.annotation_stack);
        for annotation in unused {
            self.errors.push(ParseError::new(
                format!(
                    "Annotation \"{}\" does not precede a valid target, so it will have no effect.",
                    annotation.name
                ),
                annotation.line,
                1,
            ));
        }

        (Script { class: head }, std::mem::take(&mut self.errors))
    }

    fn parse_class_name(&mut self, class: &mut ClassNode) {
        if self.consume(
            TokenType::Identifier,
            "Expected identifier for the global class name after \"class_name\".",
        ) {
            class.name = Some(self.previous.identifier().to_string());
        }

        if self.match_(TokenType::Extends) {
            self.parse_extends(class);
            self.end_statement("superclass");
        } else {
            self.end_statement("class_name statement");
        }
    }

    fn parse_extends(&mut self, class: &mut ClassNode) {
        class.extends_used = true;

        if self.match_(TokenType::Literal) {
            match self.previous.literal_string() {
                Some(path) => class.extends_path = Some(path.to_string()),
                None => self.error("Only strings or identifiers can be used after \"extends\"."),
            }
            if !self.match_(TokenType::Period) {
                return;
            }
        }

        if !self.consume(
            TokenType::Identifier,
            "Expected superclass name after \"extends\".",
        ) {
            return;
        }
        class
            .extends_chain
            .push(self.previous.identifier().to_string());

        while self.match_(TokenType::Period) {
            if self.consume(
                TokenType::Identifier,
                "Expected superclass name after \".\".",
            ) {
                class
                    .extends_chain
                    .push(self.previous.identifier().to_string());
            }
        }
    }

    fn parse_class(&mut self, is_static: bool) -> Option<ClassNode> {
        let mut class = ClassNode {
            line: self.current.start_line,
            ..Default::default()
        };
        let _ = is_static;

        if self.consume(
            TokenType::Identifier,
            "Expected identifier for the class name after \"class\".",
        ) {
            class.name = Some(self.previous.identifier().to_string());
        }

        if self.match_(TokenType::Extends) {
            self.parse_extends(&mut class);
        }

        self.consume(TokenType::Colon, "Expected \":\" after class declaration.");

        let multiline = self.match_(TokenType::Newline);

        if multiline
            && !self.consume(
                TokenType::Indent,
                "Expected indented block after class declaration.",
            )
        {
            return Some(class);
        }

        if self.match_(TokenType::Extends) {
            if class.extends_used {
                self.error("Cannot use \"extends\" more than once in the same class.");
            }
            self.parse_extends(&mut class);
            self.end_statement("superclass");
        }

        self.parse_class_body(&mut class, multiline);

        if multiline {
            self.consume(
                TokenType::Dedent,
                "Missing unindent at the end of the class body.",
            );
        }

        Some(class)
    }

    fn add_member(&mut self, class: &mut ClassNode, member: Member, kind: &str) {
        if let Some(name) = member.name() {
            if !name.is_empty() {
                if let Some(previous) = class.members.iter().find(|m| m.name() == Some(name)) {
                    let previous_kind = match previous {
                        Member::Class(_) => "class",
                        Member::Function(_) => "function",
                        Member::Variable(_) => "variable",
                        Member::Constant(_) => "constant",
                        Member::Signal(_) => "signal",
                        Member::Enum(_) => "enum",
                        Member::EnumValue(_) => "enum value",
                    };
                    let (line, column) = (self.previous.start_line, self.previous.start_column);
                    self.errors.push(ParseError::new(
                        format!(
                            "{} \"{}\" has the same name as a previously declared {}.",
                            kind, name, previous_kind
                        ),
                        line,
                        column,
                    ));
                    return;
                }
            }
        }
        class.members.push(member);
    }

    fn parse_class_body(&mut self, class: &mut ClassNode, multiline: bool) {
        let mut class_end = false;
        let mut next_is_static = false;
        while !class_end && !self.is_at_end() {
            let token_type = self.current.type_;
            match token_type {
                TokenType::Var => {
                    self.advance();
                    if let Some(mut variable) = self.parse_variable(next_is_static, true) {
                        variable.annotations = self.take_annotations(T_VARIABLE, "variable");
                        self.add_member(class, Member::Variable(variable), "Variable");
                    } else {
                        self.take_annotations(T_VARIABLE, "variable");
                    }
                }
                TokenType::TkConst => {
                    self.advance();
                    if let Some(mut constant) = self.parse_constant(false) {
                        constant.annotations = self.take_annotations(T_CONSTANT, "constant");
                        self.add_member(class, Member::Constant(constant), "Constant");
                    } else {
                        self.take_annotations(T_CONSTANT, "constant");
                    }
                }
                TokenType::Signal => {
                    self.advance();
                    if let Some(mut signal) = self.parse_signal() {
                        signal.annotations = self.take_annotations(T_SIGNAL, "signal");
                        self.add_member(class, Member::Signal(signal), "Signal");
                    } else {
                        self.take_annotations(T_SIGNAL, "signal");
                    }
                }
                TokenType::Func => {
                    self.advance();
                    if let Some(mut function) = self.parse_function(next_is_static) {
                        function.annotations = self.take_annotations(T_FUNCTION, "function");
                        self.add_member(class, Member::Function(function), "Function");
                    } else {
                        self.take_annotations(T_FUNCTION, "function");
                    }
                }
                TokenType::Class => {
                    self.advance();
                    if let Some(mut inner) = self.parse_class(next_is_static) {
                        inner.annotations = self.take_annotations(T_CLASS, "class");
                        self.add_member(class, Member::Class(inner), "Class");
                    } else {
                        self.take_annotations(T_CLASS, "class");
                    }
                }
                TokenType::Enum => {
                    self.advance();
                    if let Some(enum_node) = self.parse_enum() {
                        self.add_member(class, Member::Enum(enum_node), "Enum");
                    }
                }
                TokenType::Static => {
                    self.advance();
                    next_is_static = true;
                    if !self.check(TokenType::Func) && !self.check(TokenType::Var) {
                        self.error("Expected \"func\" or \"var\" after \"static\".");
                    }
                }
                TokenType::Annotation => {
                    self.advance();
                    if let Some(annotation) = self.parse_annotation(T_CLASS_LEVEL | T_STANDALONE) {
                        if applies(&annotation.name, T_STANDALONE) {
                            if self.previous.type_ != TokenType::Newline {
                                self.error("Expected newline after a standalone annotation.");
                            }
                            if matches!(
                                annotation.name.as_str(),
                                "@export_category" | "@export_group" | "@export_subgroup"
                            ) {
                                class.groups.push(annotation);
                            } else if matches!(
                                annotation.name.as_str(),
                                "@warning_ignore_start" | "@warning_ignore_restore"
                            ) {
                                // Resolved and applied in the parser.
                            } else {
                                self.error("Unexpected standalone annotation.");
                            }
                        } else {
                            self.annotation_stack.push(annotation);
                        }
                    }
                }
                TokenType::Pass => {
                    self.advance();
                    self.end_statement("\"pass\"");
                }
                TokenType::Dedent => {
                    class_end = true;
                }
                TokenType::Literal => {
                    if !self.parse_standalone_string() {
                        self.advance();
                        self.error("Unexpected literal in class body.");
                    }
                }
                _ => {
                    self.advance();
                    let identifier = self.previous.identifier().to_string();
                    match identifier.as_str() {
                        "export" => self.error(
                            "The \"export\" keyword was removed in Godot 4. Use an export annotation (\"@export\", \"@export_range\", etc.) instead.",
                        ),
                        "tool" => self.error(
                            "The \"tool\" keyword was removed in Godot 4. Use the \"@tool\" annotation instead.",
                        ),
                        "onready" => self.error(
                            "The \"onready\" keyword was removed in Godot 4. Use the \"@onready\" annotation instead.",
                        ),
                        _ => {
                            let debug_name = self.previous.debug_name();
                            self.error(format!("Unexpected {} in class body.", debug_name));
                        }
                    }
                }
            }
            if token_type != TokenType::Static {
                next_is_static = false;
            }
            if !multiline {
                class_end = true;
            }
        }
    }

    fn parse_variable(&mut self, is_static: bool, allow_property: bool) -> Option<VariableNode> {
        let mut variable = VariableNode {
            is_static,
            line: self.current.start_line,
            ..Default::default()
        };

        if !self.consume(
            TokenType::Identifier,
            "Expected variable name after \"var\".",
        ) {
            return None;
        }

        variable.name = self.previous.identifier().to_string();

        if self.match_(TokenType::Colon) {
            if self.check(TokenType::Newline) {
                if allow_property {
                    self.advance();
                    return self.parse_property(variable, true);
                } else {
                    self.error("Expected type after \":\"");
                    return None;
                }
            } else if self.check(TokenType::Equal) {
                variable.infer_datatype = true;
            } else {
                if allow_property && self.check(TokenType::Identifier) {
                    let name = self.current.identifier().to_string();
                    if name == "get" || name == "set" {
                        return self.parse_property(variable, false);
                    }
                }
                variable.type_ = self.parse_type(false);
            }
        }

        if self.match_(TokenType::Equal) {
            variable.initializer = self.parse_expression(false, false);
            if variable.initializer.is_none() {
                self.error("Expected expression for variable initial value after \"=\".");
            }
        }

        if allow_property && self.match_(TokenType::Colon) {
            if self.match_(TokenType::Newline) {
                return self.parse_property(variable, true);
            } else {
                return self.parse_property(variable, false);
            }
        }

        self.end_statement("variable declaration");
        Some(variable)
    }

    fn parse_property(
        &mut self,
        mut variable: VariableNode,
        need_indent: bool,
    ) -> Option<VariableNode> {
        if need_indent
            && !self.consume(
                TokenType::Indent,
                "Expected indented block for property after \":\".",
            )
        {
            return Some(variable);
        }

        if !self.consume(
            TokenType::Identifier,
            "Expected \"get\" or \"set\" for property declaration.",
        ) {
            return Some(variable);
        }

        let mut function_name = self.previous.identifier().to_string();

        if self.check(TokenType::Equal) {
            variable.property = PropertyKind::SetGet;
        } else {
            variable.property = PropertyKind::Inline;
            if !need_indent {
                self.error("Property with inline code must go to an indented block.");
            }
        }

        let mut getter_used = false;
        let mut setter_used = false;

        for i in 0..2 {
            if function_name == "set" {
                if setter_used {
                    self.error("Properties can only have one setter.");
                } else {
                    self.parse_property_setter(&mut variable);
                    setter_used = true;
                }
            } else if function_name == "get" {
                if getter_used {
                    self.error("Properties can only have one getter.");
                } else {
                    self.parse_property_getter(&mut variable);
                    getter_used = true;
                }
            } else {
                self.error("Expected \"get\" or \"set\" for property declaration.");
            }

            if i == 0 && variable.property == PropertyKind::SetGet {
                if self.match_(TokenType::Comma) {
                    if self.match_(TokenType::Newline) && !need_indent {
                        self.error("Inline setter/getter setting cannot span across multiple lines (use \"\\\\\" if needed).");
                    }
                } else {
                    break;
                }
            }

            if !self.match_(TokenType::Identifier) {
                break;
            }
            function_name = self.previous.identifier().to_string();
        }

        if variable.property == PropertyKind::SetGet {
            self.end_statement("property declaration");
        }

        if need_indent {
            self.consume(
                TokenType::Dedent,
                "Expected end of indented block for property.",
            );
        }

        Some(variable)
    }

    fn parse_property_setter(&mut self, variable: &mut VariableNode) {
        match variable.property {
            PropertyKind::Inline => {
                let mut function = FunctionNode {
                    name: Some(format!("@{}_setter", variable.name)),
                    is_static: variable.is_static,
                    ..Default::default()
                };

                self.consume(TokenType::ParenthesisOpen, "Expected \"(\" after \"set\".");

                if self.consume(
                    TokenType::Identifier,
                    "Expected parameter name after \"(\".",
                ) {
                    function.parameters.push(Parameter {
                        name: self.previous.identifier().to_string(),
                        line: self.previous.start_line,
                        ..Default::default()
                    });
                }

                self.consume(
                    TokenType::ParenthesisClose,
                    "Expected \")\" after parameter name.",
                );
                self.consume(TokenType::Colon, "Expected \":\" after \")\".");

                function.body = Some(self.parse_suite("setter declaration", None, false));
                variable.setter = Some(Box::new(function));
            }
            PropertyKind::SetGet => {
                self.consume(TokenType::Equal, "Expected \"=\" after \"set\"");
                if self.consume(
                    TokenType::Identifier,
                    "Expected setter function name after \"=\".",
                ) {
                    variable.setter_method = Some(self.previous.identifier().to_string());
                }
            }
            PropertyKind::None => {}
        }
    }

    fn parse_property_getter(&mut self, variable: &mut VariableNode) {
        match variable.property {
            PropertyKind::Inline => {
                let mut function = FunctionNode {
                    name: Some(format!("@{}_getter", variable.name)),
                    is_static: variable.is_static,
                    ..Default::default()
                };

                if self.match_(TokenType::ParenthesisOpen) {
                    self.consume(
                        TokenType::ParenthesisClose,
                        "Expected \")\" after \"get(\".",
                    );
                    self.consume(TokenType::Colon, "Expected \":\" after \"get()\".");
                } else {
                    self.consume(TokenType::Colon, "Expected \":\" or \"(\" after \"get\".");
                }

                function.body = Some(self.parse_suite("getter declaration", None, false));
                variable.getter = Some(Box::new(function));
            }
            PropertyKind::SetGet => {
                self.consume(TokenType::Equal, "Expected \"=\" after \"get\"");
                if self.consume(
                    TokenType::Identifier,
                    "Expected getter function name after \"=\".",
                ) {
                    variable.getter_method = Some(self.previous.identifier().to_string());
                }
            }
            PropertyKind::None => {}
        }
    }

    fn parse_constant(&mut self, is_static: bool) -> Option<ConstantNode> {
        let mut constant = ConstantNode {
            is_static,
            line: self.current.start_line,
            ..Default::default()
        };

        if !self.consume(
            TokenType::Identifier,
            "Expected constant name after \"const\".",
        ) {
            return None;
        }
        constant.name = self.previous.identifier().to_string();

        if self.match_(TokenType::Colon) {
            if self.check(TokenType::Equal) {
                constant.infer_datatype = true;
            } else {
                constant.type_ = self.parse_type(false);
            }
        }

        if self.consume(
            TokenType::Equal,
            "Expected initializer after constant name.",
        ) {
            constant.value = self.parse_expression(false, false);
            if constant.value.is_none() {
                self.error("Expected initializer expression for constant.");
                return None;
            }
        } else {
            return None;
        }

        self.end_statement("constant declaration");
        Some(constant)
    }

    fn parse_parameter(&mut self) -> Option<Parameter> {
        if !self.consume(TokenType::Identifier, "Expected parameter name.") {
            return None;
        }

        let mut parameter = Parameter {
            name: self.previous.identifier().to_string(),
            line: self.previous.start_line,
            ..Default::default()
        };

        if self.match_(TokenType::Colon) {
            if self.check(TokenType::Equal) {
                parameter.infer_datatype = true;
            } else {
                parameter.type_ = self.parse_type(false);
            }
        }

        if self.match_(TokenType::Equal) {
            parameter.default_value = self.parse_expression(false, false);
        }

        Some(parameter)
    }

    fn parse_signal(&mut self) -> Option<SignalNode> {
        let mut signal = SignalNode {
            line: self.current.start_line,
            ..Default::default()
        };

        if !self.consume(
            TokenType::Identifier,
            "Expected signal name after \"signal\".",
        ) {
            return None;
        }
        signal.name = self.previous.identifier().to_string();

        if self.check(TokenType::ParenthesisOpen) {
            self.push_multiline(true);
            self.advance();
            loop {
                if self.check(TokenType::ParenthesisClose) {
                    break;
                }

                let parameter = match self.parse_parameter() {
                    Some(parameter) => parameter,
                    None => {
                        self.error("Expected signal parameter name.");
                        break;
                    }
                };

                if parameter.default_value.is_some() {
                    self.error("Signal parameters cannot have a default value.");
                }
                if signal.parameters.iter().any(|p| p.name == parameter.name) {
                    self.error(format!(
                        "Parameter with name \"{}\" was already declared for this signal.",
                        parameter.name
                    ));
                } else {
                    signal.parameters.push(parameter);
                }

                if !self.match_(TokenType::Comma) || self.is_at_end() {
                    break;
                }
            }

            self.pop_multiline();
            self.consume(
                TokenType::ParenthesisClose,
                "Expected closing \")\" after signal parameters.",
            );
        }

        self.end_statement("signal declaration");
        Some(signal)
    }

    fn parse_enum(&mut self) -> Option<EnumNode> {
        let mut enum_node = EnumNode {
            line: self.current.start_line,
            ..Default::default()
        };

        if self.match_(TokenType::Identifier) {
            enum_node.name = Some(self.previous.identifier().to_string());
        }

        self.push_multiline(true);
        self.consume(TokenType::BraceOpen, "Expected \"{\" after \"enum\".");

        loop {
            if self.check(TokenType::BraceClose) {
                break;
            }

            if !self.consume(TokenType::Identifier, "Expected identifier for enum key.") {
                break;
            }

            let mut value = EnumValue {
                name: self.previous.identifier().to_string(),
                line: self.previous.start_line,
                value: None,
            };

            if enum_node.values.iter().any(|v| v.name == value.name) {
                self.error(format!("Name \"{}\" was already in this enum.", value.name));
            }

            if self.match_(TokenType::Equal) {
                value.value = self.parse_expression(false, false);
                if value.value.is_none() {
                    self.error("Expected expression value after \"=\".");
                }
            }

            enum_node.values.push(value);

            if !self.match_(TokenType::Comma) {
                break;
            }
        }

        self.pop_multiline();
        self.consume(TokenType::BraceClose, "Expected closing \"}\" for enum.");
        self.end_statement("enum");
        Some(enum_node)
    }

    fn parse_function(&mut self, is_static: bool) -> Option<FunctionNode> {
        let mut function = FunctionNode {
            is_static,
            line: self.current.start_line,
            ..Default::default()
        };

        if !self.consume(
            TokenType::Identifier,
            "Expected function name after \"func\".",
        ) {
            return None;
        }
        function.name = Some(self.previous.identifier().to_string());

        let saved_static = self.current_function_is_static;
        let saved_name = self.current_function_name.clone();
        self.current_function_is_static = is_static;
        self.current_function_name = function.name.clone();
        self.coroutine_stack.push(false);

        let mut body = Suite::default();
        self.push_multiline(true);
        self.consume(
            TokenType::ParenthesisOpen,
            "Expected opening \"(\" after function name.",
        );

        let has_body = self.parse_function_signature(&mut function, &mut body, "function");

        if !has_body {
            self.end_statement("bodyless function declaration");
            function.is_abstract = true;
            function.body = Some(Suite::default());
        } else {
            function.body = Some(self.parse_suite("function declaration", Some(body), false));
        }

        function.is_coroutine = self.coroutine_stack.pop().unwrap_or(false);
        self.current_function_is_static = saved_static;
        self.current_function_name = saved_name;

        Some(function)
    }

    fn parse_function_signature(
        &mut self,
        function: &mut FunctionNode,
        _body: &mut Suite,
        kind: &str,
    ) -> bool {
        if !self.check(TokenType::ParenthesisClose) && !self.is_at_end() {
            let mut default_used = false;
            loop {
                if self.check(TokenType::ParenthesisClose) {
                    break;
                }

                let is_rest = self.match_(TokenType::PeriodPeriodPeriod);
                let parameter = match self.parse_parameter() {
                    Some(parameter) => parameter,
                    None => break,
                };

                let mut push = true;
                if function.rest_parameter.is_some() {
                    self.error("Cannot have parameters after the rest parameter.");
                    push = false;
                }
                if parameter.default_value.is_some() {
                    if is_rest {
                        self.error("The rest parameter cannot have a default value.");
                        push = false;
                    } else {
                        default_used = true;
                    }
                } else if default_used && !is_rest {
                    self.error("Cannot have mandatory parameters after optional parameters.");
                    push = false;
                }
                if function.parameters.iter().any(|p| p.name == parameter.name) {
                    self.error(format!(
                        "Parameter with name \"{}\" was already declared for this {}.",
                        parameter.name, kind
                    ));
                    push = false;
                }

                if push {
                    if is_rest {
                        function.rest_parameter = Some(parameter);
                    } else {
                        function.parameters.push(parameter);
                    }
                }

                if !self.match_(TokenType::Comma) {
                    break;
                }
            }
        }

        self.pop_multiline();
        self.consume(
            TokenType::ParenthesisClose,
            format!("Expected closing \")\" after {} parameters.", kind),
        );

        if self.match_(TokenType::ForwardArrow) {
            function.return_type = self.parse_type(true);
            if function.return_type.is_none() {
                self.error("Expected return type or \"void\" after \"->\".");
            }
        }

        if kind == "lambda" {
            self.consume(TokenType::Colon, "Expected \":\" after lambda declaration.")
        } else {
            self.match_(TokenType::Colon)
        }
    }

    fn parse_annotation(&mut self, valid_targets: u32) -> Option<Annotation> {
        let mut annotation = Annotation {
            name: self.previous.identifier().to_string(),
            arguments: Vec::new(),
            line: self.previous.start_line,
        };

        let mut valid = true;

        match annotation_targets(&annotation.name) {
            None => {
                match annotation.name.as_str() {
                    "@deprecated" => self.error(
                        "\"@deprecated\" annotation does not exist. Use \"## @deprecated: Reason here.\" instead.",
                    ),
                    "@experimental" => self.error(
                        "\"@experimental\" annotation does not exist. Use \"## @experimental: Reason here.\" instead.",
                    ),
                    "@tutorial" => self.error(
                        "\"@tutorial\" annotation does not exist. Use \"## @tutorial(Title): https://example.com\" instead.",
                    ),
                    _ => {
                        let name = annotation.name.clone();
                        self.error(format!("Unrecognized annotation: \"{}\".", name));
                    }
                }
                valid = false;
            }
            Some(targets) => {
                if targets & valid_targets == 0 {
                    if targets & T_SCRIPT != 0 {
                        let name = annotation.name.clone();
                        self.error(format!(
                            "Annotation \"{}\" must be at the top of the script, before \"extends\" and \"class_name\".",
                            name
                        ));
                    } else {
                        let name = annotation.name.clone();
                        self.error(format!(
                            "Annotation \"{}\" is not allowed in this level.",
                            name
                        ));
                    }
                    valid = false;
                }
            }
        }

        if self.check(TokenType::ParenthesisOpen) {
            self.push_multiline(true);
            self.advance();
            loop {
                if self.check(TokenType::ParenthesisClose) {
                    break;
                }

                match self.parse_expression(false, false) {
                    Some(argument) => annotation.arguments.push(argument),
                    None => {
                        self.error("Expected expression as the annotation argument.");
                        valid = false;
                    }
                }

                if !self.match_(TokenType::Comma) {
                    break;
                }
            }
            self.pop_multiline();
            self.consume(
                TokenType::ParenthesisClose,
                "Expected \")\" after annotation arguments.",
            );
        }

        // A newline after an annotation is optional.
        self.match_(TokenType::Newline);

        if valid {
            Some(annotation)
        } else {
            None
        }
    }

    fn parse_suite(&mut self, context: &str, suite: Option<Suite>, for_lambda: bool) -> Suite {
        let mut suite = suite.unwrap_or_default();

        let multiline = self.match_(TokenType::Newline);

        if multiline
            && !self.consume(
                TokenType::Indent,
                format!("Expected indented block after {}.", context),
            )
        {
            return suite;
        }

        let mut error_count = 0;

        loop {
            if self.is_at_end()
                || (!multiline
                    && self.previous.type_ == TokenType::Semicolon
                    && self.check(TokenType::Newline))
            {
                break;
            }

            match self.parse_statement() {
                Some(statement) => suite.statements.push(statement),
                None => {
                    error_count += 1;
                    if error_count > 100 {
                        self.error("Too many statement errors.");
                        break;
                    }
                }
            }

            if !(multiline || self.previous.type_ == TokenType::Semicolon)
                || self.check(TokenType::Dedent)
                || self.lambda_ended
                || self.is_at_end()
            {
                break;
            }
        }

        if multiline {
            if !self.lambda_ended {
                self.consume(
                    TokenType::Dedent,
                    format!("Missing unindent at the end of {}.", context),
                );
            } else {
                self.match_(TokenType::Dedent);
            }
        } else if self.previous.type_ == TokenType::Semicolon {
            self.consume(
                TokenType::Newline,
                format!("Expected newline after \";\" at the end of {}.", context),
            );
        }

        if for_lambda {
            self.lambda_ended = true;
        }

        suite
    }

    fn parse_statement(&mut self) -> Option<Stmt> {
        match self.current.type_ {
            TokenType::Pass => {
                self.advance();
                self.end_statement("\"pass\"");
                Some(Stmt::Pass)
            }
            TokenType::Var => {
                self.advance();
                self.parse_variable(false, false).map(Stmt::Var)
            }
            TokenType::TkConst => {
                self.advance();
                self.parse_constant(false).map(Stmt::Const)
            }
            TokenType::If => {
                self.advance();
                self.parse_if("if")
            }
            TokenType::For => {
                self.advance();
                self.parse_for()
            }
            TokenType::While => {
                self.advance();
                self.parse_while()
            }
            TokenType::Match => {
                self.advance();
                self.parse_match()
            }
            TokenType::Break => {
                self.advance();
                if !self.can_break {
                    self.error("Cannot use \"break\" outside of a loop.");
                }
                self.end_statement("\"break\"");
                Some(Stmt::Break)
            }
            TokenType::Continue => {
                self.advance();
                if !self.can_continue {
                    self.error("Cannot use \"continue\" outside of a loop.");
                }
                self.end_statement("\"continue\"");
                Some(Stmt::Continue)
            }
            TokenType::Return => {
                self.advance();
                // Inside a lambda the value may continue the surrounding
                // expression even though `is_statement_end()` is true there.
                let has_value = if self.is_statement_end() {
                    self.in_lambda && !self.is_statement_end_token()
                } else {
                    !self.lambda_ended
                };
                let value = if has_value {
                    self.parse_expression(false, false)
                } else {
                    None
                };
                self.end_statement("return statement");
                Some(Stmt::Return(value))
            }
            TokenType::Breakpoint => {
                self.advance();
                self.end_statement("\"breakpoint\"");
                Some(Stmt::Breakpoint)
            }
            TokenType::Assert => {
                self.advance();
                self.parse_assert()
            }
            TokenType::Annotation => {
                self.advance();
                if let Some(annotation) = self.parse_annotation(T_STATEMENT | T_STANDALONE) {
                    if applies(&annotation.name, T_STANDALONE) {
                        if self.previous.type_ != TokenType::Newline {
                            self.error("Expected newline after a standalone annotation.");
                        }
                        if !matches!(
                            annotation.name.as_str(),
                            "@warning_ignore_start" | "@warning_ignore_restore"
                        ) {
                            self.error("Unexpected standalone annotation.");
                        }
                    } else {
                        self.annotation_stack.push(annotation);
                    }
                }
                None
            }
            _ => {
                let expression = self.parse_expression(true, false);
                match expression {
                    Some(expression) => {
                        self.end_statement("expression");
                        Some(Stmt::Expr(expression))
                    }
                    None => {
                        if self.in_lambda {
                            self.lambda_ended = true;
                            None
                        } else {
                            self.advance();
                            let name = self.previous.name();
                            self.error(format!("Expected statement, found \"{}\" instead.", name));
                            None
                        }
                    }
                }
            }
        }
    }

    fn parse_assert(&mut self) -> Option<Stmt> {
        self.push_multiline(true);
        self.consume(
            TokenType::ParenthesisOpen,
            "Expected \"(\" after \"assert\".",
        );

        let condition = self.parse_expression(false, false);
        if condition.is_none() {
            self.error("Expected expression to assert.");
            self.pop_multiline();
            return None;
        }

        let mut message = None;
        if self.match_(TokenType::Comma) && !self.check(TokenType::ParenthesisClose) {
            message = self.parse_expression(false, false);
            if message.is_none() {
                self.error("Expected error message for assert after \",\".");
                self.pop_multiline();
                return None;
            }
            self.match_(TokenType::Comma);
        }

        self.pop_multiline();
        self.consume(
            TokenType::ParenthesisClose,
            "Expected \")\" after assert expression.",
        );
        self.end_statement("\"assert\"");

        Some(Stmt::Assert {
            condition: condition.unwrap(),
            message,
        })
    }

    fn parse_for(&mut self) -> Option<Stmt> {
        let mut variable = String::new();
        if self.consume(
            TokenType::Identifier,
            "Expected loop variable name after \"for\".",
        ) {
            variable = self.previous.identifier().to_string();
        }

        let mut datatype = None;
        if self.match_(TokenType::Colon) {
            datatype = self.parse_type(false);
            if datatype.is_none() {
                self.error("Expected type specifier after \":\".");
            }
        }

        if datatype.is_none() {
            self.consume(
                TokenType::TkIn,
                "Expected \"in\" or \":\" after \"for\" variable name.",
            );
        } else {
            self.consume(
                TokenType::TkIn,
                "Expected \"in\" after \"for\" variable type specifier.",
            );
        }

        let iter = self.parse_expression(false, false);
        if iter.is_none() {
            self.error("Expected iterable after \"in\".");
        }

        if !self.match_(TokenType::Colon) {
            let name = self.current.name();
            self.error(format!(
                "Expected \":\" after \"for\" condition, found \"{}\" instead.",
                name
            ));
        }

        let could_break = self.can_break;
        let could_continue = self.can_continue;
        self.can_break = true;
        self.can_continue = true;

        let suite = Suite {
            is_in_loop: true,
            ..Default::default()
        };
        let body = self.parse_suite("\"for\" block", Some(suite), false);

        self.can_break = could_break;
        self.can_continue = could_continue;

        Some(Stmt::For {
            variable,
            datatype,
            iter: iter.unwrap_or(Expr::Literal(Variant::Nil)),
            body,
        })
    }

    fn parse_if(&mut self, token: &str) -> Option<Stmt> {
        let condition = self.parse_expression(false, false);
        if condition.is_none() {
            self.error(format!(
                "Expected conditional expression after \"{}\".",
                token
            ));
        }

        if !self.match_(TokenType::Colon) {
            let name = self.current.name();
            self.error(format!(
                "Expected \":\" after {} condition, found \"{}\" instead.",
                token, name
            ));
        }

        let true_block = self.parse_suite(&format!("\"{}\" block", token), None, false);

        let false_block = if self.match_(TokenType::Elif) {
            let inner = self.parse_if("elif")?;
            let mut suite = Suite::default();
            suite.statements.push(inner);
            Some(suite)
        } else if self.match_(TokenType::Else) {
            self.consume(TokenType::Colon, "Expected \":\" after \"else\".");
            Some(self.parse_suite("\"else\" block", None, false))
        } else {
            None
        };

        Some(Stmt::If {
            condition: condition.unwrap_or(Expr::Literal(Variant::Nil)),
            true_block,
            false_block,
        })
    }

    fn parse_while(&mut self) -> Option<Stmt> {
        let condition = self.parse_expression(false, false);
        if condition.is_none() {
            self.error("Expected conditional expression after \"while\".");
        }

        if !self.match_(TokenType::Colon) {
            let name = self.current.name();
            self.error(format!(
                "Expected \":\" after \"while\" condition, found \"{}\" instead.",
                name
            ));
        }

        let could_break = self.can_break;
        let could_continue = self.can_continue;
        self.can_break = true;
        self.can_continue = true;

        let suite = Suite {
            is_in_loop: true,
            ..Default::default()
        };
        let body = self.parse_suite("\"while\" block", Some(suite), false);

        self.can_break = could_break;
        self.can_continue = could_continue;

        Some(Stmt::While {
            condition: condition.unwrap_or(Expr::Literal(Variant::Nil)),
            body,
        })
    }

    fn parse_match(&mut self) -> Option<Stmt> {
        let test = self.parse_expression(false, false);
        if test.is_none() {
            self.error("Expected expression to test after \"match\".");
        }

        self.consume(
            TokenType::Colon,
            "Expected \":\" after \"match\" expression.",
        );
        self.consume(
            TokenType::Newline,
            "Expected a newline after \"match\" statement.",
        );

        if !self.consume(
            TokenType::Indent,
            "Expected an indented block after \"match\" statement.",
        ) {
            return Some(Stmt::Match {
                test: test.unwrap_or(Expr::Literal(Variant::Nil)),
                branches: Vec::new(),
            });
        }

        let mut branches = Vec::new();

        while !self.check(TokenType::Dedent) && !self.is_at_end() {
            if self.match_(TokenType::Pass) {
                self.consume(TokenType::Newline, "Expected newline after \"pass\".");
                continue;
            }

            if self.match_(TokenType::Annotation) {
                self.parse_annotation(T_STATEMENT);
                continue;
            }

            match self.parse_match_branch() {
                Some(branch) => branches.push(branch),
                None => {
                    self.advance();
                }
            }
        }

        self.consume(
            TokenType::Dedent,
            "Expected an indented block after \"match\" statement.",
        );

        Some(Stmt::Match {
            test: test.unwrap_or(Expr::Literal(Variant::Nil)),
            branches,
        })
    }

    fn parse_match_branch(&mut self) -> Option<MatchBranch> {
        let mut patterns = Vec::new();

        loop {
            if let Some(pattern) = self.parse_match_pattern() {
                patterns.push(pattern);
            }
            if !self.match_(TokenType::Comma) {
                break;
            }
        }

        if patterns.is_empty() {
            self.error("No pattern found for \"match\" branch.");
        }

        let guard = if self.match_(TokenType::When) {
            let guard = self.parse_expression(false, false);
            if guard.is_none() {
                self.error("Expected expression for pattern guard after \"when\".");
            }
            guard
        } else {
            None
        };

        if !self.consume(TokenType::Colon, "Expected \":\" after \"match\" patterns.") {
            return None;
        }

        let body = self.parse_suite("match pattern block", None, false);

        Some(MatchBranch {
            patterns,
            guard,
            body,
        })
    }

    fn parse_match_pattern(&mut self) -> Option<Pattern> {
        match self.current.type_ {
            TokenType::Var => {
                self.advance();
                if !self.consume(TokenType::Identifier, "Expected bind name after \"var\".") {
                    return None;
                }
                Some(Pattern::Bind(self.previous.identifier().to_string()))
            }
            TokenType::Underscore => {
                self.advance();
                Some(Pattern::Wildcard)
            }
            TokenType::PeriodPeriod => {
                self.advance();
                Some(Pattern::Rest)
            }
            TokenType::BracketOpen => {
                self.advance();
                let mut items = Vec::new();
                loop {
                    if self.is_at_end() || self.check(TokenType::BracketClose) {
                        break;
                    }
                    if let Some(pattern) = self.parse_match_pattern() {
                        items.push(pattern);
                    }
                    if !self.match_(TokenType::Comma) {
                        break;
                    }
                }
                self.consume(
                    TokenType::BracketClose,
                    "Expected \"]\" to close the array pattern.",
                );
                Some(Pattern::Array(items))
            }
            TokenType::BraceOpen => {
                self.advance();
                let mut items = Vec::new();
                loop {
                    if self.check(TokenType::BraceClose) || self.is_at_end() {
                        break;
                    }
                    if self.match_(TokenType::PeriodPeriod) {
                        items.push((None, Pattern::Rest));
                    } else {
                        let key = self.parse_expression(false, false);
                        if key.is_none() {
                            self.error("Expected expression as key for dictionary pattern.");
                        }
                        if self.match_(TokenType::Colon) {
                            if let Some(value) = self.parse_match_pattern() {
                                items.push((key, value));
                            }
                        } else {
                            items.push((key, Pattern::Wildcard));
                        }
                    }
                    if !self.match_(TokenType::Comma) {
                        break;
                    }
                }
                self.consume(
                    TokenType::BraceClose,
                    "Expected \"}\" to close the dictionary pattern.",
                );
                Some(Pattern::Dictionary(items))
            }
            _ => {
                let expression = self.parse_expression(false, false);
                match expression {
                    None => {
                        self.error("Expected expression for match pattern.");
                        None
                    }
                    Some(expression) => match expression {
                        Expr::Literal(value) => Some(Pattern::Literal(value)),
                        other => Some(Pattern::Expression(other)),
                    },
                }
            }
        }
    }

    fn parse_precedence(
        &mut self,
        precedence: Prec,
        can_assign: bool,
        stop_on_assign: bool,
    ) -> Option<Expr> {
        match self.current.type_ {
            TokenType::ParenthesisOpen | TokenType::BraceOpen | TokenType::BracketOpen => {
                self.push_multiline(true)
            }
            _ => {}
        }

        let mut token_type = self.current.type_;
        // `PI`/`TAU`/`INF`/`NAN` are valid identifiers in member position but
        // literals in prefix position.
        if self.current.is_identifier()
            && !matches!(
                token_type,
                TokenType::ConstPi
                    | TokenType::ConstInf
                    | TokenType::ConstNan
                    | TokenType::ConstTau
            )
        {
            token_type = TokenType::Identifier;
        }

        let prefix = prefix_kind(token_type)?;

        self.advance();

        let mut previous_operand = self.parse_prefix(prefix, can_assign);

        while (precedence as u8) <= (infix_prec(self.current.type_) as u8) {
            if previous_operand.is_none()
                || (stop_on_assign && self.current.type_ == TokenType::Equal)
                || self.lambda_ended
            {
                return previous_operand;
            }

            match self.current.type_ {
                TokenType::ParenthesisOpen | TokenType::BracketOpen => self.push_multiline(true),
                _ => {}
            }

            let token = self.advance();
            let infix = match infix_kind(token.type_) {
                Some(infix) => infix,
                None => return previous_operand,
            };

            previous_operand = self.parse_infix(infix, previous_operand, can_assign);
        }

        previous_operand
    }

    fn parse_expression(&mut self, can_assign: bool, stop_on_assign: bool) -> Option<Expr> {
        self.parse_precedence(Prec::Assignment, can_assign, stop_on_assign)
    }

    fn parse_prefix(&mut self, prefix: PrefixKind, can_assign: bool) -> Option<Expr> {
        match prefix {
            PrefixKind::Identifier => {
                Some(Expr::Identifier(self.previous.identifier().to_string()))
            }
            PrefixKind::Literal => Some(Expr::Literal(
                self.previous.literal.clone().unwrap_or(Variant::Nil),
            )),
            PrefixKind::Unary => self.parse_unary_operator(),
            PrefixKind::GetNode => self.parse_get_node(),
            PrefixKind::Await => {
                if let Some(coroutine) = self.coroutine_stack.last_mut() {
                    *coroutine = true;
                }
                let element = self.parse_precedence(Prec::Await, false, false);
                if element.is_none() {
                    self.error("Expected signal or coroutine after \"await\".");
                }
                Some(Expr::Await(Box::new(
                    element.unwrap_or(Expr::Literal(Variant::Nil)),
                )))
            }
            PrefixKind::Lambda => self.parse_lambda(),
            PrefixKind::Preload => self.parse_preload(),
            PrefixKind::SelfExpr => Some(Expr::Self_),
            PrefixKind::Grouping => self.parse_grouping(),
            PrefixKind::Array => self.parse_array(),
            PrefixKind::Dictionary => self.parse_dictionary(),
            PrefixKind::BuiltinConstant => {
                let value = match self.previous.type_ {
                    TokenType::ConstPi => std::f64::consts::PI,
                    TokenType::ConstTau => std::f64::consts::TAU,
                    TokenType::ConstInf => f64::INFINITY,
                    TokenType::ConstNan => f64::NAN,
                    _ => 0.0,
                };
                Some(Expr::Literal(Variant::Float(value)))
            }
            PrefixKind::Yield => {
                self.error("\"yield\" was removed in Godot 4. Use \"await\" instead.");
                None
            }
            PrefixKind::Call => self.parse_call(None, can_assign),
        }
    }

    fn parse_infix(
        &mut self,
        infix: InfixKind,
        previous_operand: Option<Expr>,
        can_assign: bool,
    ) -> Option<Expr> {
        match infix {
            InfixKind::Binary => self.parse_binary_operator(previous_operand),
            InfixKind::NotIn => self.parse_binary_not_in_operator(previous_operand),
            InfixKind::Ternary => self.parse_ternary_operator(previous_operand),
            InfixKind::Assignment => self.parse_assignment(previous_operand, can_assign),
            InfixKind::Cast => self.parse_cast(previous_operand),
            InfixKind::TypeTest => self.parse_type_test(previous_operand),
            InfixKind::Attribute => self.parse_attribute(previous_operand),
            InfixKind::Subscript => self.parse_subscript(previous_operand),
            InfixKind::Call => self.parse_call(previous_operand, can_assign),
            InfixKind::Invalid => {
                self.error(
                    "Unexpected \"?\". If you want a ternary operator, use \"truthy_value if true_condition else falsy_value\".",
                );
                previous_operand
            }
        }
    }

    fn parse_unary_operator(&mut self) -> Option<Expr> {
        let op_type = self.previous.type_;
        let (op, operand_prec, message) = match op_type {
            TokenType::Minus => (
                UnaryOp::Negative,
                Prec::Sign,
                "Expected expression after \"-\" operator.",
            ),
            TokenType::Plus => (
                UnaryOp::Positive,
                Prec::Sign,
                "Expected expression after \"+\" operator.",
            ),
            TokenType::Tilde => (
                UnaryOp::Complement,
                Prec::BitNot,
                "Expected expression after \"~\" operator.",
            ),
            TokenType::Not => (
                UnaryOp::LogicNot,
                Prec::LogicNot,
                "Expected expression after \"not\" operator.",
            ),
            TokenType::Bang => (
                UnaryOp::LogicNot,
                Prec::LogicNot,
                "Expected expression after \"!\" operator.",
            ),
            _ => return None,
        };

        let operand = self.parse_precedence(operand_prec, false, false);
        if operand.is_none() {
            self.error(message);
        }

        Some(Expr::Unary {
            op,
            operand: Box::new(operand.unwrap_or(Expr::Literal(Variant::Nil))),
        })
    }

    fn parse_binary_not_in_operator(&mut self, left: Option<Expr>) -> Option<Expr> {
        self.consume(
            TokenType::TkIn,
            "Expected \"in\" after \"not\" in content-test operator.",
        );
        let in_operation = self.parse_binary_operator(left);
        Some(Expr::Unary {
            op: UnaryOp::LogicNot,
            operand: Box::new(in_operation.unwrap_or(Expr::Literal(Variant::Nil))),
        })
    }

    fn parse_binary_operator(&mut self, left: Option<Expr>) -> Option<Expr> {
        let op_token = self.previous.type_;
        let precedence = next_prec(infix_prec(op_token));
        let right = self.parse_precedence(precedence, false, false);

        if right.is_none() {
            let name = self.previous.name();
            self.error(format!("Expected expression after \"{}\" operator.", name));
        }

        Some(Expr::Binary {
            op: binary_op(op_token),
            left: Box::new(left.unwrap_or(Expr::Literal(Variant::Nil))),
            right: Box::new(right.unwrap_or(Expr::Literal(Variant::Nil))),
        })
    }

    fn parse_ternary_operator(&mut self, left: Option<Expr>) -> Option<Expr> {
        let true_expr = left.unwrap_or(Expr::Literal(Variant::Nil));
        let condition = self.parse_precedence(Prec::Ternary, false, false);
        if condition.is_none() {
            self.error("Expected expression as ternary condition after \"if\".");
        }

        self.consume(
            TokenType::Else,
            "Expected \"else\" after ternary operator condition.",
        );

        let false_expr = self.parse_precedence(Prec::Ternary, false, false);
        if false_expr.is_none() {
            self.error("Expected expression after \"else\".");
        }

        Some(Expr::Ternary {
            true_expr: Box::new(true_expr),
            condition: Box::new(condition.unwrap_or(Expr::Literal(Variant::Nil))),
            false_expr: Box::new(false_expr.unwrap_or(Expr::Literal(Variant::Nil))),
        })
    }

    fn parse_assignment(&mut self, left: Option<Expr>, can_assign: bool) -> Option<Expr> {
        if !can_assign {
            self.error("Assignment is not allowed inside an expression.");
            return self.parse_expression(false, false);
        }

        let assignee = match left {
            Some(expr) => expr,
            None => return self.parse_expression(false, false),
        };

        if !matches!(
            assignee,
            Expr::Identifier(_) | Expr::Attribute { .. } | Expr::Subscript { .. }
        ) {
            self.error(
                "Only identifier, attribute access, and subscription access can be used as assignment target.",
            );
            return self.parse_expression(false, false);
        }

        let op = assign_op(self.previous.type_);
        let value = self.parse_expression(false, false);
        if value.is_none() {
            self.error("Expected an expression after \"=\".");
        }

        Some(Expr::Assignment {
            op,
            assignee: Box::new(assignee),
            value: Box::new(value.unwrap_or(Expr::Literal(Variant::Nil))),
        })
    }

    fn parse_array(&mut self) -> Option<Expr> {
        let mut elements = Vec::new();

        if !self.check(TokenType::BracketClose) {
            loop {
                if self.check(TokenType::BracketClose) {
                    break;
                }

                match self.parse_expression(false, false) {
                    Some(element) => elements.push(element),
                    None => self.error("Expected expression as array element."),
                }

                if !self.match_(TokenType::Comma) || self.is_at_end() {
                    break;
                }
            }
        }

        self.pop_multiline();
        self.consume(
            TokenType::BracketClose,
            "Expected closing \"]\" after array elements.",
        );

        Some(Expr::Array(elements))
    }

    fn parse_dictionary(&mut self) -> Option<Expr> {
        let mut elements = Vec::new();
        let mut style = DictStyle::Python;
        let mut decided_style = false;

        if !self.check(TokenType::BraceClose) {
            loop {
                if self.check(TokenType::BraceClose) {
                    break;
                }

                let key = self.parse_expression(false, true);

                if key.is_none() {
                    self.error("Expected expression as dictionary key.");
                }

                if !decided_style {
                    match self.current.type_ {
                        TokenType::Colon => style = DictStyle::Python,
                        TokenType::Equal => style = DictStyle::Lua,
                        _ => self.error("Expected \":\" or \"=\" after dictionary key."),
                    }
                    decided_style = true;
                }

                match style {
                    DictStyle::Lua => {
                        if let Some(key) = &key {
                            let valid = matches!(key, Expr::Identifier(_))
                                || matches!(key, Expr::Literal(Variant::String(_)));
                            if !valid {
                                self.error("Expected identifier or string as Lua-style dictionary key (e.g \"{ key = value }\").");
                            }
                        }
                        if !self.match_(TokenType::Equal) {
                            if self.match_(TokenType::Colon) {
                                self.error("Expected \"=\" after dictionary key. Mixing dictionary styles is not allowed.");
                                self.advance();
                            } else {
                                self.error("Expected \"=\" after dictionary key.");
                            }
                        }
                    }
                    DictStyle::Python => {
                        if !self.match_(TokenType::Colon) {
                            if self.match_(TokenType::Equal) {
                                self.error("Expected \":\" after dictionary key. Mixing dictionary styles is not allowed.");
                                self.advance();
                            } else {
                                self.error("Expected \":\" after dictionary key.");
                            }
                        }
                    }
                }

                let value = self.parse_expression(false, false);
                if value.is_none() {
                    self.error("Expected expression as dictionary value.");
                }

                match (key, value) {
                    (Some(key), Some(value)) => elements.push((key, value)),
                    (Some(key), None) => {
                        elements.push((key, Expr::Literal(Variant::Nil)));
                    }
                    (None, Some(value)) => {
                        elements.push((Expr::Literal(Variant::Nil), value));
                    }
                    (None, None) => {}
                }

                if !self.match_(TokenType::Comma) || self.is_at_end() {
                    break;
                }
            }
        }

        self.pop_multiline();
        self.consume(
            TokenType::BraceClose,
            "Expected closing \"}\" after dictionary elements.",
        );

        Some(Expr::Dictionary { elements, style })
    }

    fn parse_grouping(&mut self) -> Option<Expr> {
        let grouped = self.parse_expression(false, false);
        self.pop_multiline();
        if grouped.is_none() {
            self.error("Expected grouping expression.");
        } else {
            self.consume(
                TokenType::ParenthesisClose,
                "Expected closing \")\" after grouping expression.",
            );
        }
        grouped
    }

    fn parse_attribute(&mut self, left: Option<Expr>) -> Option<Expr> {
        let base = left.unwrap_or(Expr::Literal(Variant::Nil));

        if self.current.is_node_name() {
            // Keywords are allowed after "." for attribute access.
            self.advance();
            let name = self.previous.identifier().to_string();
            return Some(Expr::Attribute {
                base: Box::new(base),
                name,
            });
        }

        if !self.consume(
            TokenType::Identifier,
            "Expected identifier after \".\" for attribute access.",
        ) {
            return Some(Expr::Attribute {
                base: Box::new(base),
                name: String::new(),
            });
        }

        let name = self.previous.identifier().to_string();
        Some(Expr::Attribute {
            base: Box::new(base),
            name,
        })
    }

    fn parse_subscript(&mut self, left: Option<Expr>) -> Option<Expr> {
        let base = left.unwrap_or(Expr::Literal(Variant::Nil));
        let index = self.parse_expression(false, false);

        if index.is_none() {
            self.error("Expected expression after \"[\".");
        }

        self.pop_multiline();
        self.consume(
            TokenType::BracketClose,
            "Expected \"]\" after subscription index.",
        );

        Some(Expr::Subscript {
            base: Box::new(base),
            index: Box::new(index.unwrap_or(Expr::Literal(Variant::Nil))),
        })
    }

    fn parse_cast(&mut self, left: Option<Expr>) -> Option<Expr> {
        let operand = left.unwrap_or(Expr::Literal(Variant::Nil));
        let cast_type = self.parse_type(false);

        if cast_type.is_none() {
            self.error("Expected type specifier after \"as\".");
            return Some(operand);
        }

        Some(Expr::Cast {
            operand: Box::new(operand),
            cast_type: cast_type.unwrap(),
        })
    }

    fn parse_type_test(&mut self, left: Option<Expr>) -> Option<Expr> {
        let negated = self.match_(TokenType::Not);
        let operand = left.unwrap_or(Expr::Literal(Variant::Nil));
        let test_type = self.parse_type(false);

        if test_type.is_none() {
            if negated {
                self.error("Expected type specifier after \"is not\".");
            } else {
                self.error("Expected type specifier after \"is\".");
            }
            return Some(operand);
        }

        let type_test = Expr::TypeTest {
            operand: Box::new(operand),
            test_type: test_type.unwrap(),
        };

        if negated {
            Some(Expr::Unary {
                op: UnaryOp::LogicNot,
                operand: Box::new(type_test),
            })
        } else {
            Some(type_test)
        }
    }

    fn parse_call(&mut self, callee: Option<Expr>, _can_assign: bool) -> Option<Expr> {
        let is_super = self.previous.type_ == TokenType::Super;
        let mut function_name = String::new();
        let mut callee = callee;

        if is_super {
            if self.check(TokenType::ParenthesisOpen) {
                self.push_multiline(true);
                self.advance();
                function_name = self
                    .current_function_name
                    .clone()
                    .unwrap_or_else(|| "<anonymous>".to_string());
            } else {
                self.consume(
                    TokenType::Period,
                    "Expected \".\" or \"(\" after \"super\".",
                );
                if !self.consume(TokenType::Identifier, "Expected function name after \".\".") {
                    return None;
                }
                let name = self.previous.identifier().to_string();
                callee = Some(Expr::Identifier(name.clone()));
                function_name = name;

                if self.check(TokenType::ParenthesisOpen) {
                    self.push_multiline(true);
                    self.advance();
                } else {
                    self.error("Expected \"(\" after function name.");
                    return None;
                }
            }
        } else {
            match &callee {
                None => {
                    self.error("Cannot call on an expression. Use \".call()\" if it's a Callable.")
                }
                Some(Expr::Identifier(name)) => function_name = name.clone(),
                Some(Expr::Attribute { name, .. }) => function_name = name.clone(),
                Some(_) => {
                    self.error("Cannot call on an expression. Use \".call()\" if it's a Callable.")
                }
            }
        }

        let mut arguments = Vec::new();

        loop {
            if self.check(TokenType::ParenthesisClose) {
                break;
            }

            match self.parse_expression(false, false) {
                Some(argument) => arguments.push(argument),
                None => self.error("Expected expression as the function argument."),
            }

            if !self.match_(TokenType::Comma) {
                break;
            }
        }

        self.pop_multiline();
        self.consume(
            TokenType::ParenthesisClose,
            "Expected closing \")\" after call arguments.",
        );

        Some(Expr::Call {
            callee: callee.map(Box::new),
            function_name,
            is_super,
            arguments,
        })
    }

    fn parse_get_node(&mut self) -> Option<Expr> {
        if !self.current.is_node_name()
            && !self.check(TokenType::Literal)
            && !self.check(TokenType::Slash)
            && !self.check(TokenType::Percent)
        {
            let name = self.previous.name();
            self.error(format!(
                "Expected node path as string or identifier after \"{}\".",
                name
            ));
            return None;
        }

        if self.check(TokenType::Literal) && self.current.literal_string().is_none() {
            let name = self.previous.name();
            self.error(format!(
                "Expected node path as string or identifier after \"{}\".",
                name
            ));
            return None;
        }

        let use_dollar = self.previous.type_ == TokenType::Dollar;
        let mut full_path = String::new();

        #[derive(PartialEq)]
        enum PathState {
            Start,
            Slash,
            Percent,
            NodeName,
        }
        let mut path_state = PathState::Start;

        if use_dollar {
            self.match_(TokenType::Slash);
        }

        loop {
            if self.previous.type_ == TokenType::Percent {
                if path_state != PathState::Start && path_state != PathState::Slash {
                    self.error("\"%\" is only valid in the beginning of a node name (either after \"$\" or after \"/\")");
                    return None;
                }
                full_path.push('%');
                path_state = PathState::Percent;
            } else if self.previous.type_ == TokenType::Slash {
                if path_state != PathState::Start && path_state != PathState::NodeName {
                    self.error(
                        "\"/\" is only valid at the beginning of the path or after a node name.",
                    );
                    return None;
                }
                full_path.push('/');
                path_state = PathState::Slash;
            }

            if self.match_(TokenType::Literal) {
                match self.previous.literal_string() {
                    Some(segment) => full_path.push_str(segment),
                    None => {
                        let name = self.previous.name();
                        self.error(format!(
                            "Expected node path as string or identifier after \"{}\".",
                            name
                        ));
                        return None;
                    }
                }
                path_state = PathState::NodeName;
            } else if self.current.is_node_name() {
                self.advance();
                full_path.push_str(self.previous.identifier());
                path_state = PathState::NodeName;
            } else if !self.check(TokenType::Slash) && !self.check(TokenType::Percent) {
                let name = self.current.name();
                self.error(format!("Unexpected \"{}\" in node path.", name));
                return None;
            }

            if !(self.match_(TokenType::Slash) || self.match_(TokenType::Percent)) {
                break;
            }
        }

        Some(Expr::GetNode {
            full_path,
            use_dollar,
        })
    }

    fn parse_preload(&mut self) -> Option<Expr> {
        self.push_multiline(true);
        self.consume(
            TokenType::ParenthesisOpen,
            "Expected \"(\" after \"preload\".",
        );

        let path = self.parse_expression(false, false);
        if path.is_none() {
            self.error("Expected resource path after \"(\".");
        }

        self.match_(TokenType::Comma);
        self.pop_multiline();
        self.consume(
            TokenType::ParenthesisClose,
            "Expected \")\" after preload path.",
        );

        Some(Expr::Preload {
            path: Box::new(path.unwrap_or(Expr::Literal(Variant::Nil))),
        })
    }

    fn parse_lambda(&mut self) -> Option<Expr> {
        let mut function = FunctionNode {
            is_static: self.current_function_is_static,
            is_lambda: true,
            ..Default::default()
        };

        if self.match_(TokenType::Identifier) {
            function.name = Some(self.previous.identifier().to_string());
        }

        let multiline_context = *self.multiline_stack.last().unwrap_or(&false);

        self.push_multiline(false);
        if multiline_context {
            self.tokenizer.push_expression_indented_block();
        }
        self.push_multiline(true);

        self.consume(
            TokenType::ParenthesisOpen,
            "Expected opening \"(\" after \"func\".",
        );

        let saved_static = self.current_function_is_static;
        let saved_name = self.current_function_name.clone();
        self.current_function_is_static = function.is_static;
        self.current_function_name = function.name.clone();
        self.coroutine_stack.push(false);

        let mut body = Suite::default();
        self.parse_function_signature(&mut function, &mut body, "lambda");

        let previous_in_lambda = self.in_lambda;
        self.in_lambda = true;
        let could_break = self.can_break;
        let could_continue = self.can_continue;
        self.can_break = false;
        self.can_continue = false;

        function.body = Some(self.parse_suite("lambda declaration", Some(body), true));

        self.pop_multiline();

        if multiline_context {
            // Skip the spurious dedent/indent/newline tokens that belong to the
            // surrounding multiline expression, not to the lambda.
            while matches!(
                self.current.type_,
                TokenType::Dedent | TokenType::Indent | TokenType::Newline
            ) {
                self.current = self.tokenizer.scan();
            }
            self.tokenizer.pop_expression_indented_block();
        }

        function.is_coroutine = self.coroutine_stack.pop().unwrap_or(false);
        self.current_function_is_static = saved_static;
        self.current_function_name = saved_name;
        self.in_lambda = previous_in_lambda;
        self.can_break = could_break;
        self.can_continue = could_continue;

        Some(Expr::Lambda(Box::new(function)))
    }

    fn parse_type(&mut self, allow_void: bool) -> Option<TypeNode> {
        if !self.match_(TokenType::Identifier) {
            if self.match_(TokenType::TkVoid) {
                if allow_void {
                    return Some(TypeNode::void());
                } else {
                    self.error("\"void\" is only allowed for a function return type.");
                }
            }
            return None;
        }

        let mut type_node = TypeNode {
            chain: vec![self.previous.identifier().to_string()],
            ..Default::default()
        };

        if self.match_(TokenType::BracketOpen) {
            let mut first_pass = true;
            loop {
                match self.parse_type(false) {
                    Some(container_type) => {
                        if !container_type.container_types.is_empty() {
                            self.error("Nested typed collections are not supported.");
                        }
                        type_node.container_types.push(container_type);
                    }
                    None => {
                        self.error(format!(
                            "Expected type for collection after \"{}\".",
                            if first_pass { "[" } else { "," }
                        ));
                        return None;
                    }
                }
                first_pass = false;
                if !self.match_(TokenType::Comma) {
                    break;
                }
            }
            self.consume(
                TokenType::BracketClose,
                "Expected closing \"]\" after collection type.",
            );
            return Some(type_node);
        }

        while self.match_(TokenType::Period) {
            if self.consume(
                TokenType::Identifier,
                "Expected inner type name after \".\".",
            ) {
                type_node.chain.push(self.previous.identifier().to_string());
            }
        }

        Some(type_node)
    }

    fn parse_standalone_string(&mut self) -> bool {
        if self.check(TokenType::Literal) && self.current.literal_string().is_some() {
            self.advance();
            if !self.match_(TokenType::Newline) {
                self.error("Expected newline after comment string.");
            }
            return true;
        }
        false
    }
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

/// Parses `source` and returns the syntax tree plus any parse errors.
pub fn parse(source: &str) -> (Script, Vec<ParseError>) {
    Parser::new().parse_source(source)
}

#[cfg(test)]
#[path = "parser_tests.rs"]
mod tests;
