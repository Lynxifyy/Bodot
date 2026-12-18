//! GDScript 2.0 front end, mirroring `modules/gdscript`.
//!
//! Implemented: the tokenizer, the parser and analyzer passes 1/2a (symbols,
//! scopes, type inference, warnings, builtin constants, `class_name` cache).
//! Not yet implemented: generic-type solving, the remaining analyzer warnings,
//! the bytecode compiler and VM, and the language server.

pub mod analyzer;
pub mod ast;
pub mod builtin_functions;
pub mod builtins;
pub mod bytecode;
pub mod class_cache;
pub mod compiler;
pub mod native_classes;
pub mod node_bridge;
pub mod parser;
pub mod random;
pub mod script_resource;
pub mod tokenizer;
pub mod vm;

pub use analyzer::{
    analyze, analyze_with_class_cache, Analysis, FunctionSignature, GDScriptType, Symbol,
    SymbolKind,
};
pub use ast::{
    Annotation, AssignOp, BinaryOp, ClassNode, ConstantNode, DictStyle, EnumNode, Expr,
    FunctionNode, Member, Parameter, ParseError, Pattern, PropertyKind, Script, SignalNode, Stmt,
    Suite, TypeNode, UnaryOp, VariableNode,
};
pub use bytecode::{CompiledFunction, CompiledScript, Op};
pub use class_cache::ClassCache;
pub use compiler::{compile, compile_with_id, CompileError};
pub use parser::{parse, Parser};
pub use script_resource::{
    gdscript_state, init_gdscript_classes, is_gdscript, load_gdscript, new_gdscript, GdScriptState,
};
pub use tokenizer::{Token, TokenType, Tokenizer};
pub use vm::Vm;
