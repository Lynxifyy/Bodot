//! GDScript 2.0 front end, mirroring `modules/gdscript`.
//!
//! Implemented: the tokenizer and parser (syntax tree + diagnostics).
//! Not yet implemented: the analyzer (`gdscript_analyzer.cpp`), bytecode
//! compiler and VM, warnings and the language server.

pub mod analyzer;
pub mod ast;
pub mod native_classes;
pub mod parser;
pub mod tokenizer;

pub use analyzer::{analyze, Analysis, FunctionSignature, GDScriptType, Symbol, SymbolKind};
pub use ast::{
    Annotation, AssignOp, BinaryOp, ClassNode, ConstantNode, DictStyle, EnumNode, Expr,
    FunctionNode, Member, Parameter, ParseError, Pattern, PropertyKind, Script, SignalNode, Stmt,
    Suite, TypeNode, UnaryOp, VariableNode,
};
pub use parser::{parse, Parser};
pub use tokenizer::{Token, TokenType, Tokenizer};
