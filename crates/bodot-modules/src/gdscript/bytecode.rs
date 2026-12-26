//! GDScript bytecode: the compiler's output and the VM's input.
//!
//! The real engine compiles to a register machine (`gdscript_byte_codegen.cpp`,
//! `GDScriptFunction`). Bodot uses a compact stack machine instead: operands
//! live on an evaluation stack, locals in a slot array, and calls name their
//! target. Behaviour is what the VM must reproduce; the encoding is ours.

use bodot_core::variant::Variant;

#[derive(Clone, Debug)]
pub enum Op {
    /// Push `constants[index]`.
    Const(u32),
    Nil,
    True,
    False,
    /// Push `locals[slot]`.
    LoadLocal(u16),
    /// Pop into `locals[slot]`.
    StoreLocal(u16),
    /// Push the running instance (`self`).
    LoadSelf,
    /// Push the engine singleton named by `constants[index]` (`Engine`, `OS`, ...).
    LoadSingleton(u32),
    /// Pop a base, push `base.name`.
    LoadMember(u32),
    /// Pop a base and a value, store `value` into `base.name`.
    StoreMember(u32),
    /// Like `StoreMember`, but keeps the value (assignment expressions).
    StoreMemberKeep(u32),
    Pop,
    Dup,
    Swap,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Neg,
    Not,
    BitNot,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    Jump(u32),
    /// Pop a condition and jump when it is falsy.
    JumpIfFalse(u32),
    /// Pop a condition and jump when it is truthy.
    JumpIfTrue(u32),
    /// Keep the condition on the stack (short-circuit `and`/`or`).
    JumpIfFalseKeep(u32),
    JumpIfTrueKeep(u32),
    /// Call a function by name: script function first, then a builtin.
    Call { name: u32, argc: u16 },
    /// Pop a base, then call `base.name(args)`.
    CallMethod { name: u32, argc: u16 },
    Return,
    /// Suspend the frame until the awaited signal fires or the awaited
    /// coroutine finishes; the awaited value is pushed back on resume.
    Await,
    /// Pop `count` values into a new array.
    BuildArray(u16),
    /// Pop `count` key/value pairs into a new dictionary.
    BuildDict(u16),
    /// Pop a base and an index, push `base[index]`.
    Index,
    /// Pop a base, an index and a value; store the value.
    StoreIndex,
    /// Like `StoreIndex`, but keeps the value (assignment expressions).
    StoreIndexKeep,
    /// Pop an iterable and store its items in `locals[slot]`.
    IterInit(u16),
    /// Advance an iteration; jump to `end` when exhausted.
    IterNext {
        iter: u16,
        index: u16,
        target: u16,
        end: u32,
    },
    /// Raise a runtime error with `constants[index]` as the message.
    Error(u32),
    /// Pop a value and check it against the type named by `constants[index]`.
    TypeTest(u32),
    /// Pop a message and raise it as a failed assertion.
    AssertFail,
    /// Push a `Callable` bound to `self` and the function named by `constants[index]`.
    MakeCallable(u32),
    /// Pop a callable, then `argc` arguments, and call it.
    CallValue { argc: u16 },
    /// Call the parent class implementation of `constants[name]`.
    CallSuper { name: u32, argc: u16 },
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    /// Literal default, used when the caller omits the argument.
    pub default: Option<Variant>,
}

#[derive(Clone, Debug)]
pub struct CompiledFunction {
    pub name: String,
    pub params: Vec<Param>,
    /// Number of local slots, parameters included.
    pub slots: u16,
    pub code: Vec<Op>,
    pub constants: Vec<Variant>,
    /// True when the last parameter collects the remaining arguments.
    pub rest: bool,
}

impl CompiledFunction {
    pub fn constant(&self, index: u32) -> &Variant {
        &self.constants[index as usize]
    }

    pub fn constant_name(&self, index: u32) -> &str {
        match self.constant(index) {
            Variant::String(name) => name.as_str(),
            _ => "",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CompiledScript {
    pub name: Option<String>,
    pub extends: Option<String>,
    /// `extends "res://..."` path, kept for the script loader.
    pub extends_path: Option<String>,
    pub functions: Vec<CompiledFunction>,
    pub members: Vec<String>,
    pub signals: Vec<String>,
    /// Initial value of each member before the initializer function runs.
    pub member_defaults: Vec<Option<Variant>>,
    /// Runs the member initializers; `None` when no member has one.
    pub init: Option<CompiledFunction>,
}

impl CompiledScript {
    pub fn function(&self, name: &str) -> Option<&CompiledFunction> {
        self.functions
            .iter()
            .find(|function| function.name == name)
    }
}
