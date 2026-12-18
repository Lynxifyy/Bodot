//! GDScript 2.0 front end, mirroring `modules/gdscript`.
//!
//! Implemented: the tokenizer, the parser and analyzer passes 1/2a (symbols,
//! scopes, type inference, warnings, builtin constants, `class_name` cache).
//! Not yet implemented: generic-type solving, the remaining analyzer warnings,
//! the bytecode compiler and VM, and the language server.

pub mod analyzer;
pub mod ast;
pub mod builtins;
pub mod class_cache;
pub mod native_classes;
pub mod parser;
pub mod tokenizer;

pub use analyzer::{
    analyze, analyze_with_class_cache, Analysis, FunctionSignature, GDScriptType, Symbol,
    SymbolKind,
};
pub use class_cache::ClassCache;
pub use ast::{
    Annotation, AssignOp, BinaryOp, ClassNode, ConstantNode, DictStyle, EnumNode, Expr,
    FunctionNode, Member, Parameter, ParseError, Pattern, PropertyKind, Script, SignalNode, Stmt,
    Suite, TypeNode, UnaryOp, VariableNode,
};
pub use parser::{parse, Parser};
pub use tokenizer::{Token, TokenType, Tokenizer};
