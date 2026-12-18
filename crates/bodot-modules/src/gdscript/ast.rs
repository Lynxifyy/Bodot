//! GDScript 2.0 AST, mirroring the node kinds in
//! `modules/gdscript/gdscript_parser.h`.
//!
//! This is the parser's output: a syntax tree only. Name resolution, type
//! inference, warnings and bytecode belong to the analyzer/compiler stages
//! (`gdscript_analyzer.cpp`, `gdscript_byte_codegen.cpp`), which are not
//! implemented yet. Every node keeps the source line of its declaration.

use bodot_core::variant::Variant;

#[derive(Clone, Debug)]
pub struct ParseError {
    pub message: String,
    pub line: i32,
    pub column: i32,
}

impl ParseError {
    pub fn new(message: impl Into<String>, line: i32, column: i32) -> Self {
        Self {
            message: message.into(),
            line,
            column,
        }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Script {
    pub class: ClassNode,
}

#[derive(Clone, Debug, Default)]
pub struct ClassNode {
    pub name: Option<String>,
    pub extends_path: Option<String>,
    pub extends_chain: Vec<String>,
    pub extends_used: bool,
    pub members: Vec<Member>,
    pub annotations: Vec<Annotation>,
    /// `@export_category` / `@export_group` / `@export_subgroup` markers.
    pub groups: Vec<Annotation>,
    pub line: i32,
}

#[derive(Clone, Debug)]
pub enum Member {
    Class(ClassNode),
    Function(FunctionNode),
    Variable(VariableNode),
    Constant(ConstantNode),
    Signal(SignalNode),
    Enum(EnumNode),
    EnumValue(EnumValue),
}

impl Member {
    pub fn name(&self) -> Option<&str> {
        match self {
            Member::Class(c) => c.name.as_deref(),
            Member::Function(f) => f.name.as_deref(),
            Member::Variable(v) => Some(&v.name),
            Member::Constant(c) => Some(&c.name),
            Member::Signal(s) => Some(&s.name),
            Member::Enum(e) => e.name.as_deref(),
            Member::EnumValue(v) => Some(&v.name),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Annotation {
    pub name: String,
    pub arguments: Vec<Expr>,
    pub line: i32,
}

#[derive(Clone, Debug, Default)]
pub struct TypeNode {
    pub chain: Vec<String>,
    pub container_types: Vec<TypeNode>,
    pub is_void: bool,
}

impl TypeNode {
    pub fn void() -> Self {
        Self {
            is_void: true,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Parameter {
    pub name: String,
    pub type_: Option<TypeNode>,
    pub infer_datatype: bool,
    pub default_value: Option<Expr>,
    pub is_rest: bool,
    pub line: i32,
}

#[derive(Clone, Debug, Default)]
pub struct FunctionNode {
    pub name: Option<String>,
    pub parameters: Vec<Parameter>,
    pub rest_parameter: Option<Parameter>,
    pub return_type: Option<TypeNode>,
    pub is_static: bool,
    pub is_abstract: bool,
    pub is_coroutine: bool,
    pub is_lambda: bool,
    pub body: Option<Suite>,
    pub annotations: Vec<Annotation>,
    pub line: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PropertyKind {
    #[default]
    None,
    Inline,
    SetGet,
}

#[derive(Clone, Debug, Default)]
pub struct VariableNode {
    pub name: String,
    pub is_static: bool,
    pub type_: Option<TypeNode>,
    pub infer_datatype: bool,
    pub initializer: Option<Expr>,
    pub property: PropertyKind,
    pub setter: Option<Box<FunctionNode>>,
    pub getter: Option<Box<FunctionNode>>,
    pub setter_method: Option<String>,
    pub getter_method: Option<String>,
    pub annotations: Vec<Annotation>,
    pub line: i32,
}

#[derive(Clone, Debug, Default)]
pub struct ConstantNode {
    pub name: String,
    pub is_static: bool,
    pub type_: Option<TypeNode>,
    pub infer_datatype: bool,
    pub value: Option<Expr>,
    pub annotations: Vec<Annotation>,
    pub line: i32,
}

#[derive(Clone, Debug, Default)]
pub struct SignalNode {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub annotations: Vec<Annotation>,
    pub line: i32,
}

#[derive(Clone, Debug, Default)]
pub struct EnumNode {
    pub name: Option<String>,
    pub values: Vec<EnumValue>,
    pub line: i32,
}

#[derive(Clone, Debug, Default)]
pub struct EnumValue {
    pub name: String,
    pub value: Option<Expr>,
    pub line: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Suite {
    pub statements: Vec<Stmt>,
    pub is_in_loop: bool,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Pass,
    Break,
    Continue,
    Breakpoint,
    Var(VariableNode),
    Const(ConstantNode),
    If {
        condition: Expr,
        true_block: Suite,
        false_block: Option<Suite>,
    },
    For {
        variable: String,
        datatype: Option<TypeNode>,
        iter: Expr,
        body: Suite,
    },
    While {
        condition: Expr,
        body: Suite,
    },
    Match {
        test: Expr,
        branches: Vec<MatchBranch>,
    },
    Return(Option<Expr>),
    Assert {
        condition: Expr,
        message: Option<Expr>,
    },
    Expr(Expr),
}

#[derive(Clone, Debug, Default)]
pub struct MatchBranch {
    pub patterns: Vec<Pattern>,
    pub guard: Option<Expr>,
    pub body: Suite,
}

#[derive(Clone, Debug)]
pub enum Pattern {
    Literal(Variant),
    Expression(Expr),
    Bind(String),
    Wildcard,
    Rest,
    Array(Vec<Pattern>),
    Dictionary(Vec<(Option<Expr>, Pattern)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictStyle {
    Python,
    Lua,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Negative,
    Positive,
    Complement,
    LogicNot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    ShiftLeft,
    ShiftRight,
    BitAnd,
    BitOr,
    BitXor,
    LogicAnd,
    LogicOr,
    In,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    None,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    ShiftLeft,
    ShiftRight,
    BitAnd,
    BitOr,
    BitXor,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Literal(Variant),
    Identifier(String),
    Self_,
    Array(Vec<Expr>),
    Dictionary {
        elements: Vec<(Expr, Expr)>,
        style: DictStyle,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Ternary {
        true_expr: Box<Expr>,
        condition: Box<Expr>,
        false_expr: Box<Expr>,
    },
    Assignment {
        op: AssignOp,
        assignee: Box<Expr>,
        value: Box<Expr>,
    },
    Await(Box<Expr>),
    Call {
        callee: Option<Box<Expr>>,
        function_name: String,
        is_super: bool,
        arguments: Vec<Expr>,
    },
    Attribute {
        base: Box<Expr>,
        name: String,
    },
    Subscript {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Cast {
        operand: Box<Expr>,
        cast_type: TypeNode,
    },
    TypeTest {
        operand: Box<Expr>,
        test_type: TypeNode,
    },
    GetNode {
        full_path: String,
        use_dollar: bool,
    },
    Preload {
        path: Box<Expr>,
    },
    Lambda(Box<FunctionNode>),
}

impl Expr {
    pub fn as_literal(&self) -> Option<&Variant> {
        match self {
            Expr::Literal(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_identifier(&self) -> Option<&str> {
        match self {
            Expr::Identifier(name) => Some(name),
            _ => None,
        }
    }
}
