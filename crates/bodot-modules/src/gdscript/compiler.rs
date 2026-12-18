//! GDScript bytecode compiler: AST -> [`CompiledScript`].
//!
//! This mirrors the lowering done by `gdscript_byte_codegen.cpp`: locals get
//! slots, control flow becomes jumps, calls become name-addressed
//! instructions, and constants are pooled per function. Type analysis is
//! already done by the analyzer; the compiler only folds literal constants and
//! resolves names it needs at runtime (members, enums, globals).

use bodot_core::string::GString;
use bodot_core::variant::{evaluate, Variant, VariantOperator};

use super::ast::*;
use super::bytecode::{CompiledFunction, CompiledScript, Op, Param};

#[derive(Clone, Debug)]
pub struct CompileError {
    pub message: String,
    pub line: i32,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:1: {}", self.line, self.message)
    }
}

/// Compiles a parsed script. Analysis is not repeated here.
pub fn compile(script: &Script) -> Result<CompiledScript, Vec<CompileError>> {
    compile_with_id(script, "")
}

/// Compiles a parsed script, tagging generated lambda names with `id` so
/// scripts that inherit from each other cannot collide.
pub fn compile_with_id(script: &Script, id: &str) -> Result<CompiledScript, Vec<CompileError>> {
    let mut context = Context::new();
    context.script_id = id.to_string();
    context.collect(&script.class);
    context.has_parent = script.class.extends_used;

    for member in &script.class.members {
        if let Member::Function(function) = member {
            if function.body.is_none() || function.is_lambda {
                continue;
            }
            let lowered = context.compile_function(function, None);
            context.functions.push(lowered);
        }
    }

    let init = context.compile_member_init(&script.class);

    let compiled = CompiledScript {
        name: script.class.name.clone(),
        extends: script.class.extends_chain.first().cloned(),
        extends_path: script.class.extends_path.clone(),
        functions: std::mem::take(&mut context.functions),
        members: context.members.clone(),
        member_defaults: context
            .members
            .iter()
            .map(|name| context.member_defaults.get(name).cloned().flatten())
            .collect(),
        signals: context.signals.iter().cloned().collect(),
        init,
    };

    if context.errors.is_empty() {
        Ok(compiled)
    } else {
        Err(context.errors)
    }
}

struct Context {
    members: Vec<String>,
    member_set: std::collections::BTreeSet<String>,
    member_defaults: std::collections::BTreeMap<String, Option<Variant>>,
    signals: std::collections::BTreeSet<String>,
    functions: Vec<CompiledFunction>,
    function_names: std::collections::BTreeSet<String>,
    constants: std::collections::BTreeMap<String, Variant>,
    enums: std::collections::BTreeMap<String, std::collections::BTreeMap<String, i64>>,
    bare_enum_values: std::collections::BTreeMap<String, i64>,
    errors: Vec<CompileError>,
    lambda_counter: usize,
    script_id: String,
    /// True when the script extends something, so unknown names may be
    /// inherited members that only exist in the parent script.
    has_parent: bool,
}

impl Context {
    fn new() -> Self {
        Self {
            members: Vec::new(),
            member_set: std::collections::BTreeSet::new(),
            member_defaults: std::collections::BTreeMap::new(),
            signals: std::collections::BTreeSet::new(),
            functions: Vec::new(),
            function_names: std::collections::BTreeSet::new(),
            constants: std::collections::BTreeMap::new(),
            enums: std::collections::BTreeMap::new(),
            bare_enum_values: std::collections::BTreeMap::new(),
            errors: Vec::new(),
            lambda_counter: 0,
            script_id: String::new(),
            has_parent: false,
        }
    }

    fn collect(&mut self, class: &ClassNode) {
        for member in &class.members {
            match member {
                Member::Variable(variable) => {
                    self.members.push(variable.name.clone());
                    self.member_set.insert(variable.name.clone());
                    self.member_defaults.insert(
                        variable.name.clone(),
                        variable.initializer.as_ref().and_then(const_fold),
                    );
                }
                Member::Constant(constant) => {
                    if let Some(value) = constant.value.as_ref().and_then(const_fold) {
                        self.constants.insert(constant.name.clone(), value);
                    }
                }
                Member::Enum(enum_node) => {
                    let mut next = 0i64;
                    let mut values = std::collections::BTreeMap::new();
                    for value in &enum_node.values {
                        if let Some(Variant::Int(number)) =
                            value.value.as_ref().and_then(const_fold)
                        {
                            next = number;
                        }
                        values.insert(value.name.clone(), next);
                        next += 1;
                    }
                    match &enum_node.name {
                        Some(name) => {
                            self.enums.insert(name.clone(), values);
                        }
                        None => {
                            self.bare_enum_values.extend(values);
                        }
                    }
                }
                Member::Signal(signal) => {
                    self.signals.insert(signal.name.clone());
                }
                Member::Function(function) => {
                    if let Some(name) = &function.name {
                        self.function_names.insert(name.clone());
                    }
                }
                _ => {}
            }
        }
    }

    fn compile_function(
        &mut self,
        function: &FunctionNode,
        name: Option<String>,
    ) -> CompiledFunction {
        let name = name.unwrap_or_else(|| function.name.clone().unwrap_or_default());
        let mut fc = FnCompiler::new(self, name);
        fc.line = function.line;
        fc.push_scope();

        let mut params = Vec::new();
        for parameter in &function.parameters {
            fc.declare(&parameter.name);
            params.push(Param {
                name: parameter.name.clone(),
                default: parameter.default_value.as_ref().and_then(const_fold),
            });
        }
        let rest = function.rest_parameter.is_some();
        if let Some(parameter) = &function.rest_parameter {
            fc.declare(&parameter.name);
            params.push(Param {
                name: parameter.name.clone(),
                default: Some(Variant::Array(Default::default())),
            });
        }

        if let Some(body) = &function.body {
            fc.compile_suite(body);
        }
        fc.emit(Op::Nil);
        fc.emit(Op::Return);

        let (name, slots, code, constants, errors) = fc.finish();
        self.errors.extend(errors);
        CompiledFunction {
            name,
            params,
            slots,
            code,
            constants,
            rest,
        }
    }

    fn compile_member_init(&mut self, class: &ClassNode) -> Option<CompiledFunction> {
        let has_initializer = class.members.iter().any(|member| {
            matches!(member, Member::Variable(variable) if variable.initializer.is_some())
        });
        if !has_initializer {
            return None;
        }
        let mut fc = FnCompiler::new(self, "@init".to_string());
        fc.push_scope();
        for member in &class.members {
            if let Member::Variable(variable) = member {
                if let Some(initializer) = &variable.initializer {
                    fc.line = variable.line;
                    fc.emit(Op::LoadSelf);
                    fc.compile_expr(initializer);
                    let index = fc.const_name(&variable.name);
                    fc.emit(Op::StoreMember(index));
                }
            }
        }
        fc.emit(Op::Nil);
        fc.emit(Op::Return);
        let (name, slots, code, constants, errors) = fc.finish();
        self.errors.extend(errors);
        Some(CompiledFunction {
            name,
            params: Vec::new(),
            slots,
            code,
            constants,
            rest: false,
        })
    }
}

struct Loop {
    breaks: Vec<usize>,
    continues: Vec<usize>,
    continue_target: usize,
}

struct FnCompiler<'a> {
    context: &'a mut Context,
    name: String,
    code: Vec<Op>,
    constants: Vec<Variant>,
    scopes: Vec<Vec<(String, u16)>>,
    next_slot: u16,
    loops: Vec<Loop>,
    errors: Vec<CompileError>,
    line: i32,
}

impl<'a> FnCompiler<'a> {
    fn new(context: &'a mut Context, name: String) -> Self {
        Self {
            context,
            name,
            code: Vec::new(),
            constants: Vec::new(),
            scopes: vec![Vec::new()],
            next_slot: 0,
            loops: Vec::new(),
            errors: Vec::new(),
            line: 1,
        }
    }

    fn finish(self) -> (String, u16, Vec<Op>, Vec<Variant>, Vec<CompileError>) {
        (
            self.name,
            self.next_slot,
            self.code,
            self.constants,
            self.errors,
        )
    }

    fn emit(&mut self, op: Op) -> usize {
        self.code.push(op);
        self.code.len() - 1
    }

    fn here(&self) -> usize {
        self.code.len()
    }

    fn patch(&mut self, at: usize, target: usize) {
        let target = target as u32;
        self.code[at] = match self.code[at] {
            Op::Jump(_) => Op::Jump(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::JumpIfTrue(_) => Op::JumpIfTrue(target),
            Op::JumpIfFalseKeep(_) => Op::JumpIfFalseKeep(target),
            Op::JumpIfTrueKeep(_) => Op::JumpIfTrueKeep(target),
            Op::IterNext {
                iter,
                index,
                target: slot,
                ..
            } => Op::IterNext {
                iter,
                index,
                target: slot,
                end: target,
            },
            ref other => unreachable!("cannot patch {other:?}"),
        };
    }

    fn error(&mut self, message: impl Into<String>) {
        self.errors.push(CompileError {
            message: message.into(),
            line: self.line,
        });
    }

    fn add_const(&mut self, value: Variant) -> u32 {
        // `Variant` equality promotes int/float, so match the type as well:
        // `7` and `7.0` must not share a constant slot.
        if let Some(index) = self
            .constants
            .iter()
            .position(|item| item.type_() == value.type_() && *item == value)
        {
            return index as u32;
        }
        self.constants.push(value);
        (self.constants.len() - 1) as u32
    }

    fn const_name(&mut self, name: &str) -> u32 {
        self.add_const(Variant::String(GString::from_utf8(name)))
    }

    fn push_scope(&mut self) {
        self.scopes.push(Vec::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str) -> u16 {
        let slot = self.next_slot;
        self.next_slot += 1;
        self.scopes
            .last_mut()
            .expect("scope stack is never empty")
            .push((name.to_string(), slot));
        slot
    }

    fn temp_slot(&mut self) -> u16 {
        let slot = self.next_slot;
        self.next_slot += 1;
        slot
    }

    fn resolve(&self, name: &str) -> Option<u16> {
        for scope in self.scopes.iter().rev() {
            for (candidate, slot) in scope.iter().rev() {
                if candidate == name {
                    return Some(*slot);
                }
            }
        }
        None
    }

    fn compile_suite(&mut self, suite: &Suite) {
        self.push_scope();
        for statement in &suite.statements {
            self.compile_stmt(statement);
        }
        self.pop_scope();
    }

    fn compile_stmt(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Pass | Stmt::Breakpoint => {}
            Stmt::Break | Stmt::Continue => {
                if self.loops.is_empty() {
                    self.error("'break'/'continue' outside a loop");
                    return;
                }
                let at = self.emit(Op::Jump(0));
                let current = self.loops.last_mut().expect("checked above");
                if matches!(statement, Stmt::Break) {
                    current.breaks.push(at);
                } else {
                    current.continues.push(at);
                }
            }
            Stmt::Var(variable) => {
                self.line = variable.line;
                match &variable.initializer {
                    Some(initializer) => self.compile_expr(initializer),
                    None => {
                        self.emit(Op::Nil);
                    }
                }
                let slot = self.declare(&variable.name);
                self.emit(Op::StoreLocal(slot));
            }
            Stmt::Const(constant) => {
                self.line = constant.line;
                match &constant.value {
                    Some(value) => self.compile_expr(value),
                    None => {
                        self.emit(Op::Nil);
                    }
                }
                let slot = self.declare(&constant.name);
                self.emit(Op::StoreLocal(slot));
            }
            Stmt::If {
                condition,
                true_block,
                false_block,
            } => {
                self.compile_expr(condition);
                let to_else = self.emit(Op::JumpIfFalse(0));
                self.compile_suite(true_block);
                match false_block {
                    Some(block) => {
                        let to_end = self.emit(Op::Jump(0));
                        let else_target = self.here();
                        self.patch(to_else, else_target);
                        self.compile_suite(block);
                        let end = self.here();
                        self.patch(to_end, end);
                    }
                    None => {
                        let end = self.here();
                        self.patch(to_else, end);
                    }
                }
            }
            Stmt::While { condition, body } => {
                let start = self.here();
                self.compile_expr(condition);
                let exit = self.emit(Op::JumpIfFalse(0));
                self.loops.push(Loop {
                    breaks: Vec::new(),
                    continues: Vec::new(),
                    continue_target: start,
                });
                self.compile_suite(body);
                let loop_ = self.loops.pop().expect("pushed above");
                self.emit(Op::Jump(start as u32));
                let end = self.here();
                self.patch(exit, end);
                for at in loop_.breaks {
                    self.patch(at, end);
                }
                for at in loop_.continues {
                    self.patch(at, start);
                }
            }
            Stmt::For {
                variable,
                iter,
                body,
                ..
            } => {
                let iter_slot = self.temp_slot();
                let index_slot = self.temp_slot();
                self.compile_expr(iter);
                self.emit(Op::IterInit(iter_slot));
                let zero = self.add_const(Variant::Int(0));
                self.emit(Op::Const(zero));
                self.emit(Op::StoreLocal(index_slot));

                self.push_scope();
                let target = self.declare(variable);
                let start = self.here();
                let next = self.emit(Op::IterNext {
                    iter: iter_slot,
                    index: index_slot,
                    target,
                    end: 0,
                });
                self.loops.push(Loop {
                    breaks: Vec::new(),
                    continues: Vec::new(),
                    continue_target: start,
                });
                self.compile_suite(body);
                let loop_ = self.loops.pop().expect("pushed above");
                self.emit(Op::Jump(start as u32));
                let end = self.here();
                self.patch(next, end);
                for at in loop_.breaks {
                    self.patch(at, end);
                }
                for at in loop_.continues {
                    self.patch(at, start);
                }
                self.pop_scope();
            }
            Stmt::Match { test, branches } => self.compile_match(test, branches),
            Stmt::Return(value) => {
                match value {
                    Some(value) => self.compile_expr(value),
                    None => {
                        self.emit(Op::Nil);
                    }
                }
                self.emit(Op::Return);
            }
            Stmt::Assert { condition, message } => {
                self.compile_expr(condition);
                let ok = self.emit(Op::JumpIfTrue(0));
                match message {
                    Some(message) => self.compile_expr(message),
                    None => {
                        let text = self.add_const(Variant::String(GString::from_utf8(
                            "Assertion failed.",
                        )));
                        self.emit(Op::Const(text));
                    }
                }
                self.emit(Op::AssertFail);
                let end = self.here();
                self.patch(ok, end);
            }
            Stmt::Expr(expression) => {
                self.compile_expr(expression);
                self.emit(Op::Pop);
            }
        }
    }

    fn compile_match(&mut self, test: &Expr, branches: &[MatchBranch]) {
        let subject = self.temp_slot();
        self.compile_expr(test);
        self.emit(Op::StoreLocal(subject));
        self.push_scope();

        let mut end_jumps = Vec::new();
        for branch in branches {
            let mut body_jumps = Vec::new();
            for pattern in &branch.patterns {
                let mut fails = Vec::new();
                self.compile_pattern(pattern, subject, &mut fails);
                if let Some(guard) = &branch.guard {
                    self.compile_expr(guard);
                    let jump = self.emit(Op::JumpIfFalse(0));
                    fails.push(jump);
                }
                let success = self.emit(Op::Jump(0));
                body_jumps.push(success);
                let next_pattern = self.here();
                for at in fails {
                    self.patch(at, next_pattern);
                }
            }
            let skip_branch = self.emit(Op::Jump(0));
            let body_start = self.here();
            for at in body_jumps {
                self.patch(at, body_start);
            }
            self.compile_suite(&branch.body);
            let to_end = self.emit(Op::Jump(0));
            end_jumps.push(to_end);
            let next_branch = self.here();
            self.patch(skip_branch, next_branch);
        }

        let end = self.here();
        for at in end_jumps {
            self.patch(at, end);
        }
        self.pop_scope();
    }

    /// Emits tests that jump to a `fails` entry when `pattern` does not match
    /// the value in `slot`; matching falls through (and binds variables).
    fn compile_pattern(&mut self, pattern: &Pattern, slot: u16, fails: &mut Vec<usize>) {
        match pattern {
            Pattern::Literal(value) => {
                self.emit(Op::LoadLocal(slot));
                let index = self.add_const(value.clone());
                self.emit(Op::Const(index));
                self.emit(Op::Eq);
                let jump = self.emit(Op::JumpIfFalse(0));
                fails.push(jump);
            }
            Pattern::Expression(expression) => {
                self.emit(Op::LoadLocal(slot));
                self.compile_expr(expression);
                self.emit(Op::Eq);
                let jump = self.emit(Op::JumpIfFalse(0));
                fails.push(jump);
            }
            Pattern::Bind(name) => {
                self.emit(Op::LoadLocal(slot));
                let bound = self.declare(name);
                self.emit(Op::StoreLocal(bound));
            }
            Pattern::Wildcard | Pattern::Rest => {}
            Pattern::Array(patterns) => {
                self.emit(Op::LoadLocal(slot));
                let name = self.const_name("Array");
                self.emit(Op::TypeTest(name));
                let jump = self.emit(Op::JumpIfFalse(0));
                fails.push(jump);

                let name = self.const_name("len");
                self.emit(Op::LoadLocal(slot));
                self.emit(Op::Call { name, argc: 1 });
                let count = self.add_const(Variant::Int(patterns.len() as i64));
                self.emit(Op::Const(count));
                self.emit(Op::Eq);
                let jump = self.emit(Op::JumpIfFalse(0));
                fails.push(jump);

                for (index, sub) in patterns.iter().enumerate() {
                    let element = self.temp_slot();
                    self.emit(Op::LoadLocal(slot));
                    let position = self.add_const(Variant::Int(index as i64));
                    self.emit(Op::Const(position));
                    self.emit(Op::Index);
                    self.emit(Op::StoreLocal(element));
                    self.compile_pattern(sub, element, fails);
                }
            }
            Pattern::Dictionary(entries) => {
                self.emit(Op::LoadLocal(slot));
                let name = self.const_name("Dictionary");
                self.emit(Op::TypeTest(name));
                let jump = self.emit(Op::JumpIfFalse(0));
                fails.push(jump);

                for (key, sub) in entries {
                    let Some(key) = key else {
                        continue;
                    };
                    self.emit(Op::LoadLocal(slot));
                    self.compile_expr(key);
                    self.emit(Op::In);
                    let jump = self.emit(Op::JumpIfFalse(0));
                    fails.push(jump);

                    let value = self.temp_slot();
                    self.emit(Op::LoadLocal(slot));
                    self.compile_expr(key);
                    self.emit(Op::Index);
                    self.emit(Op::StoreLocal(value));
                    self.compile_pattern(sub, value, fails);
                }
            }
        }
    }

    fn compile_expr(&mut self, expression: &Expr) {
        match expression {
            Expr::Literal(value) => {
                let index = self.add_const(value.clone());
                self.emit(Op::Const(index));
            }
            Expr::Identifier(name) => self.compile_identifier(name),
            Expr::Self_ => {
                self.emit(Op::LoadSelf);
            }
            Expr::Array(elements) => {
                for element in elements {
                    self.compile_expr(element);
                }
                self.emit(Op::BuildArray(elements.len() as u16));
            }
            Expr::Dictionary { elements, .. } => {
                for (key, value) in elements {
                    self.compile_expr(key);
                    self.compile_expr(value);
                }
                self.emit(Op::BuildDict(elements.len() as u16));
            }
            Expr::Unary { op, operand } => {
                self.compile_expr(operand);
                match op {
                    UnaryOp::Negative => {
                        self.emit(Op::Neg);
                    }
                    UnaryOp::Positive => {}
                    UnaryOp::Complement => {
                        self.emit(Op::BitNot);
                    }
                    UnaryOp::LogicNot => {
                        self.emit(Op::Not);
                    }
                }
            }
            Expr::Binary { op, left, right } => match op {
                BinaryOp::LogicAnd => {
                    self.compile_expr(left);
                    let to_end = self.emit(Op::JumpIfFalseKeep(0));
                    self.emit(Op::Pop);
                    self.compile_expr(right);
                    let end = self.here();
                    self.patch(to_end, end);
                }
                BinaryOp::LogicOr => {
                    self.compile_expr(left);
                    let to_end = self.emit(Op::JumpIfTrueKeep(0));
                    self.emit(Op::Pop);
                    self.compile_expr(right);
                    let end = self.here();
                    self.patch(to_end, end);
                }
                other => {
                    self.compile_expr(left);
                    self.compile_expr(right);
                    self.emit(binary_op(*other).expect("logical operators handled above"));
                }
            },
            Expr::Ternary {
                true_expr,
                condition,
                false_expr,
            } => {
                self.compile_expr(condition);
                let to_false = self.emit(Op::JumpIfFalse(0));
                self.compile_expr(true_expr);
                let to_end = self.emit(Op::Jump(0));
                let false_target = self.here();
                self.patch(to_false, false_target);
                self.compile_expr(false_expr);
                let end = self.here();
                self.patch(to_end, end);
            }
            Expr::Assignment {
                op,
                assignee,
                value,
            } => self.compile_assignment(*op, assignee, value),
            Expr::Await(inner) => {
                self.compile_expr(inner);
                self.emit(Op::Await);
            }
            Expr::Call {
                callee,
                function_name,
                is_super,
                arguments,
            } => self.compile_call(callee.as_deref(), function_name, *is_super, arguments),
            Expr::Attribute { base, name } => {
                if let Expr::Identifier(enum_name) = &**base {
                    if let Some(value) = self.enum_value(enum_name, name) {
                        let index = self.add_const(Variant::Int(value));
                        self.emit(Op::Const(index));
                        return;
                    }
                }
                self.compile_expr(base);
                let index = self.const_name(name);
                self.emit(Op::LoadMember(index));
            }
            Expr::Subscript { base, index } => {
                self.compile_expr(base);
                self.compile_expr(index);
                self.emit(Op::Index);
            }
            Expr::Cast { operand, .. } => self.compile_expr(operand),
            Expr::TypeTest { operand, test_type } => {
                self.compile_expr(operand);
                let name = test_type.chain.first().cloned().unwrap_or_default();
                let index = self.const_name(&name);
                self.emit(Op::TypeTest(index));
            }
            Expr::GetNode { .. } => {
                self.emit(Op::Nil);
            }
            Expr::Preload { path } => {
                self.compile_expr(path);
                self.emit(Op::Pop);
                self.emit(Op::Nil);
            }
            Expr::Lambda(function) => {
                let name = format!("lambda@{}#{}", self.context.script_id, self.context.lambda_counter);
                self.context.lambda_counter += 1;
                let lowered = self.context.compile_function(function, Some(name.clone()));
                self.context.functions.push(lowered);
                let index = self.const_name(&name);
                self.emit(Op::MakeCallable(index));
            }
        }
    }

    fn compile_identifier(&mut self, name: &str) {
        if let Some(slot) = self.resolve(name) {
            self.emit(Op::LoadLocal(slot));
            return;
        }
        if let Some(value) = self.context.constants.get(name) {
            let index = self.add_const(value.clone());
            self.emit(Op::Const(index));
            return;
        }
        if let Some(value) = self.context.bare_enum_values.get(name) {
            let index = self.add_const(Variant::Int(*value));
            self.emit(Op::Const(index));
            return;
        }
        if self.context.member_set.contains(name) {
            self.emit(Op::LoadSelf);
            let index = self.const_name(name);
            self.emit(Op::LoadMember(index));
            return;
        }
        if self.context.signals.contains(name) {
            self.emit(Op::LoadSelf);
            let index = self.const_name(name);
            self.emit(Op::LoadMember(index));
            return;
        }
        if self.context.function_names.contains(name) {
            let index = self.const_name(name);
            self.emit(Op::MakeCallable(index));
            return;
        }
        if let Some(value) = super::builtins::global_constant_value(name) {
            let index = self.add_const(value);
            self.emit(Op::Const(index));
            return;
        }
        if super::analyzer::global_singleton(name).is_some() {
            self.emit(Op::Nil);
            return;
        }
        if self.context.has_parent {
            // Inherited members are only known once the parent script loads.
            self.emit(Op::LoadSelf);
            let index = self.const_name(name);
            self.emit(Op::LoadMember(index));
            return;
        }
        self.error(format!("Identifier \"{name}\" not found."));
        self.emit(Op::Nil);
    }

    fn enum_value(&self, enum_name: &str, value_name: &str) -> Option<i64> {
        self.context
            .enums
            .get(enum_name)
            .and_then(|values| values.get(value_name))
            .copied()
    }

    fn compile_assignment(&mut self, op: AssignOp, assignee: &Expr, value: &Expr) {
        let compound = match op {
            AssignOp::None => None,
            other => assign_op(other),
        };
        match assignee {
            Expr::Identifier(name) => {
                if let Some(slot) = self.resolve(name) {
                    match compound {
                        Some(operator) => {
                            self.emit(Op::LoadLocal(slot));
                            self.compile_expr(value);
                            self.emit(operator);
                        }
                        None => self.compile_expr(value),
                    }
                    self.emit(Op::Dup);
                    self.emit(Op::StoreLocal(slot));
                } else if self.context.constants.contains_key(name)
                    || self.context.bare_enum_values.contains_key(name)
                {
                    self.error(format!("Cannot assign a new value to constant \"{name}\"."));
                    self.emit(Op::Nil);
                } else if self.context.member_set.contains(name) {
                    self.emit(Op::LoadSelf);
                    match compound {
                        Some(operator) => {
                            self.emit(Op::LoadSelf);
                            let index = self.const_name(name);
                            self.emit(Op::LoadMember(index));
                            self.compile_expr(value);
                            self.emit(operator);
                        }
                        None => self.compile_expr(value),
                    }
                    let index = self.const_name(name);
                    self.emit(Op::StoreMemberKeep(index));
                } else if self.context.has_parent {
                    self.emit(Op::LoadSelf);
                    match compound {
                        Some(operator) => {
                            self.emit(Op::LoadSelf);
                            let index = self.const_name(name);
                            self.emit(Op::LoadMember(index));
                            self.compile_expr(value);
                            self.emit(operator);
                        }
                        None => self.compile_expr(value),
                    }
                    let index = self.const_name(name);
                    self.emit(Op::StoreMemberKeep(index));
                } else {
                    self.error(format!("Identifier \"{name}\" not found."));
                    self.emit(Op::Nil);
                }
            }
            Expr::Attribute { base, name } => {
                if let Expr::Identifier(enum_name) = &**base {
                    if self.enum_value(enum_name, name).is_some() {
                        self.error(format!("Cannot assign a new value to constant \"{name}\"."));
                        self.emit(Op::Nil);
                        return;
                    }
                }
                self.compile_expr(base);
                match compound {
                    Some(operator) => {
                        self.compile_expr(base);
                        let index = self.const_name(name);
                        self.emit(Op::LoadMember(index));
                        self.compile_expr(value);
                        self.emit(operator);
                    }
                    None => self.compile_expr(value),
                }
                let index = self.const_name(name);
                self.emit(Op::StoreMemberKeep(index));
            }
            Expr::Subscript { base, index } => {
                self.compile_expr(base);
                self.compile_expr(index);
                match compound {
                    Some(operator) => {
                        self.compile_expr(base);
                        self.compile_expr(index);
                        self.emit(Op::Index);
                        self.compile_expr(value);
                        self.emit(operator);
                    }
                    None => self.compile_expr(value),
                }
                self.emit(Op::StoreIndexKeep);
            }
            _ => {
                self.error("Invalid assignment target.");
                self.emit(Op::Nil);
            }
        }
    }

    fn compile_call(
        &mut self,
        callee: Option<&Expr>,
        function_name: &str,
        is_super: bool,
        arguments: &[Expr],
    ) {
        if is_super {
            for argument in arguments {
                self.compile_expr(argument);
            }
            let index = self.const_name(function_name);
            self.emit(Op::CallSuper {
                name: index,
                argc: arguments.len() as u16,
            });
            return;
        }
        match callee {
            None | Some(Expr::Identifier(_)) => {
                for argument in arguments {
                    self.compile_expr(argument);
                }
                let index = self.const_name(function_name);
                self.emit(Op::Call {
                    name: index,
                    argc: arguments.len() as u16,
                });
            }
            Some(Expr::Attribute { base, name }) => {
                self.compile_expr(base);
                for argument in arguments {
                    self.compile_expr(argument);
                }
                let index = self.const_name(name);
                self.emit(Op::CallMethod {
                    name: index,
                    argc: arguments.len() as u16,
                });
            }
            Some(other) => {
                self.compile_expr(other);
                for argument in arguments {
                    self.compile_expr(argument);
                }
                self.emit(Op::CallValue {
                    argc: arguments.len() as u16,
                });
            }
        }
    }
}

fn binary_op(op: BinaryOp) -> Option<Op> {
    Some(match op {
        BinaryOp::Add => Op::Add,
        BinaryOp::Sub => Op::Sub,
        BinaryOp::Mul => Op::Mul,
        BinaryOp::Div => Op::Div,
        BinaryOp::Mod => Op::Mod,
        BinaryOp::Pow => Op::Pow,
        BinaryOp::ShiftLeft => Op::Shl,
        BinaryOp::ShiftRight => Op::Shr,
        BinaryOp::BitAnd => Op::BitAnd,
        BinaryOp::BitOr => Op::BitOr,
        BinaryOp::BitXor => Op::BitXor,
        BinaryOp::In => Op::In,
        BinaryOp::Equal => Op::Eq,
        BinaryOp::NotEqual => Op::Ne,
        BinaryOp::Less => Op::Lt,
        BinaryOp::LessEqual => Op::Le,
        BinaryOp::Greater => Op::Gt,
        BinaryOp::GreaterEqual => Op::Ge,
        BinaryOp::LogicAnd | BinaryOp::LogicOr => return None,
    })
}

fn assign_op(op: AssignOp) -> Option<Op> {
    Some(match op {
        AssignOp::None => return None,
        AssignOp::Add => Op::Add,
        AssignOp::Sub => Op::Sub,
        AssignOp::Mul => Op::Mul,
        AssignOp::Div => Op::Div,
        AssignOp::Mod => Op::Mod,
        AssignOp::Pow => Op::Pow,
        AssignOp::ShiftLeft => Op::Shl,
        AssignOp::ShiftRight => Op::Shr,
        AssignOp::BitAnd => Op::BitAnd,
        AssignOp::BitOr => Op::BitOr,
        AssignOp::BitXor => Op::BitXor,
    })
}

/// Folds literal expressions to a constant, following `Variant::evaluate`.
fn const_fold(expression: &Expr) -> Option<Variant> {
    match expression {
        Expr::Literal(value) => Some(value.clone()),
        Expr::Unary { op, operand } => {
            let value = const_fold(operand)?;
            match op {
                UnaryOp::Negative => evaluate(VariantOperator::Negate, &value, &Variant::Nil).ok(),
                UnaryOp::Positive => Some(value),
                UnaryOp::Complement => {
                    evaluate(VariantOperator::BitNegate, &value, &Variant::Nil).ok()
                }
                UnaryOp::LogicNot => evaluate(VariantOperator::Not, &value, &Variant::Nil).ok(),
            }
        }
        Expr::Binary { op, left, right } => {
            let left = const_fold(left)?;
            let right = const_fold(right)?;
            let operator = match op {
                BinaryOp::Add => VariantOperator::Add,
                BinaryOp::Sub => VariantOperator::Subtract,
                BinaryOp::Mul => VariantOperator::Multiply,
                BinaryOp::Div => VariantOperator::Divide,
                BinaryOp::Mod => VariantOperator::Module,
                BinaryOp::Pow => VariantOperator::Power,
                BinaryOp::ShiftLeft => VariantOperator::ShiftLeft,
                BinaryOp::ShiftRight => VariantOperator::ShiftRight,
                BinaryOp::BitAnd => VariantOperator::BitAnd,
                BinaryOp::BitOr => VariantOperator::BitOr,
                BinaryOp::BitXor => VariantOperator::BitXor,
                BinaryOp::LogicAnd => VariantOperator::And,
                BinaryOp::LogicOr => VariantOperator::Or,
                BinaryOp::In => VariantOperator::In,
                BinaryOp::Equal => VariantOperator::Equal,
                BinaryOp::NotEqual => VariantOperator::NotEqual,
                BinaryOp::Less => VariantOperator::Less,
                BinaryOp::LessEqual => VariantOperator::LessEqual,
                BinaryOp::Greater => VariantOperator::Greater,
                BinaryOp::GreaterEqual => VariantOperator::GreaterEqual,
            };
            evaluate(operator, &left, &right).ok()
        }
        _ => None,
    }
}
