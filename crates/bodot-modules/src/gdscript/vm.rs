//! GDScript VM: executes [`CompiledScript`] bytecode.
//!
//! The engine's VM (`gdscript_vm.cpp`) is a register machine; this one is a
//! stack machine over the same `Variant` values. Script instances live in a
//! heap owned by the VM and are referenced as `Variant::Object(id)`, which is
//! how the rest of the engine refers to objects too.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use bodot_core::math::{Color, Rect2, Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i};
use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use bodot_core::string::GString;
use bodot_core::string_name::StringName;
use bodot_core::variant::{
    evaluate, Array, Callable, Dictionary, PackedByteArray, PackedColorArray, PackedFloat32Array,
    PackedFloat64Array, PackedInt32Array, PackedInt64Array, PackedStringArray, PackedVector2Array,
    PackedVector3Array, PackedVector4Array, Signal, Variant, VariantOperator,
};

use super::bytecode::{CompiledFunction, CompiledScript, Op};

/// Script object ids are unique for the whole process so the shared signal
/// table cannot mix connections between VMs. They start above the native
/// `ObjectId` range so the two id spaces never overlap.
pub(super) static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1 << 40);

/// Coroutine ids live above both the native and script object id ranges.
pub(super) static NEXT_COROUTINE_ID: AtomicU64 = AtomicU64::new(1 << 48);

/// Result of running one bytecode frame.
pub(super) enum Outcome {
    Value(Variant),
    /// The frame suspended; the id names the coroutine holding its state.
    Suspended(u64),
}

/// A saved bytecode frame, resumed by [`Vm::resume`].
pub(super) struct Frame {
    pub(super) self_id: u64,
    pub(super) script_index: usize,
    pub(super) function: CompiledFunction,
    pub(super) ip: usize,
    pub(super) locals: Vec<Variant>,
    pub(super) stack: Vec<Variant>,
}

/// What a suspended frame is waiting for.
pub(super) enum Awaited {
    Signal { object: u64, signal: String },
    Coroutine(u64),
}

pub(super) struct Suspended {
    pub(super) frame: Frame,
    pub(super) awaited: Awaited,
    /// Coroutine awaiting this one, resumed with its return value.
    pub(super) waiter: Option<u64>,
}

pub(super) struct Instance {
    /// Most derived script first; later entries are its ancestors.
    pub(super) scripts: Vec<Rc<CompiledScript>>,
    pub(super) members: HashMap<String, Variant>,
    /// Native object backing this instance when a script is attached to a node.
    pub(super) object: Option<ObjectHandle>,
    pub(super) native_id: Option<u64>,
    /// `_ready` has been dispatched for this instance.
    pub(super) ready_sent: bool,
}

/// A stack-based GDScript virtual machine.
pub struct Vm {
    pub(super) objects: HashMap<u64, Instance>,
    /// Native object id -> script instance id for nodes with an attached script.
    pub(super) node_instances: HashMap<u64, u64>,
    /// Suspended frames keyed by coroutine id.
    pub(super) coroutines: HashMap<u64, Suspended>,
    pub(super) resume_depth: usize,
    output: Vec<String>,
    errors: Vec<String>,
    echo: bool,
    depth: usize,
    project_root: Option<std::path::PathBuf>,
    pub(super) script_cache: HashMap<String, Rc<CompiledScript>>,
    registered: HashMap<String, Rc<CompiledScript>>,
    class_paths: Option<HashMap<String, std::path::PathBuf>>,
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

impl Vm {
    pub fn new() -> Self {
        Self {
            objects: HashMap::new(),
            node_instances: HashMap::new(),
            coroutines: HashMap::new(),
            resume_depth: 0,
            output: Vec::new(),
            errors: Vec::new(),
            echo: false,
            depth: 0,
            project_root: None,
            script_cache: HashMap::new(),
            registered: HashMap::new(),
            class_paths: None,
        }
    }

    /// Echoes `print` output to stdout/stderr as well as capturing it.
    pub fn with_echo() -> Self {
        let mut vm = Self::new();
        vm.echo = true;
        vm
    }

    /// Reads a member of a script instance (used by tests and embedders).
    pub fn member(&self, object: &Variant, name: &str) -> Option<Variant> {
        let Variant::Object(id) = object else {
            return None;
        };
        self.objects
            .get(id)
            .and_then(|instance| instance.members.get(name).cloned())
    }

    /// Sets the project directory used to resolve `res://` and `class_name`.
    pub fn set_project_root(&mut self, root: impl Into<std::path::PathBuf>) {
        self.project_root = Some(root.into());
        self.class_paths = None;
    }

    /// Registers a compiled script under a `class_name`.
    pub fn register_script(&mut self, class_name: &str, script: Rc<CompiledScript>) {
        self.registered.insert(class_name.to_string(), script);
    }

    /// Resolves `extends "res://..."` / `extends ClassName` to a compiled script.
    fn resolve_script(&mut self, reference: &str) -> Result<Rc<CompiledScript>, String> {
        if let Some(script) = self.registered.get(reference) {
            return Ok(script.clone());
        }
        let path = self.resolve_path(reference)?;
        let key = path.to_string_lossy().to_string();
        if let Some(script) = self.script_cache.get(&key) {
            return Ok(script.clone());
        }
        let source = std::fs::read_to_string(&path)
            .map_err(|err| format!("Cannot load script '{reference}': {err}"))?;
        let (parsed, errors) = super::parser::parse(&source);
        if let Some(error) = errors.first() {
            return Err(format!("Cannot parse script '{reference}': {error}"));
        }
        let compiled = super::compiler::compile_with_id(&parsed, &key)
            .map_err(|errors| format!("Cannot compile script '{reference}': {}", errors[0]))?;
        let compiled = Rc::new(compiled);
        self.script_cache.insert(key, compiled.clone());
        Ok(compiled)
    }

    pub(super) fn resolve_path(&mut self, reference: &str) -> Result<std::path::PathBuf, String> {
        if let Some(rest) = reference.strip_prefix("res://") {
            let root = self.project_root.clone().ok_or_else(|| {
                format!("Cannot resolve '{reference}' without a project root (--path).")
            })?;
            return Ok(root.join(rest));
        }
        if let Some(root) = &self.project_root {
            let candidate = root.join(reference);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
        let direct = std::path::PathBuf::from(reference);
        if direct.exists() {
            return Ok(direct);
        }
        if let Some(root) = self.project_root.clone() {
            if self.class_paths.is_none() {
                self.class_paths = Some(scan_class_paths(&root));
            }
            if let Some(path) = self
                .class_paths
                .as_ref()
                .and_then(|paths| paths.get(reference))
            {
                return Ok(path.clone());
            }
        }
        Err(format!("Cannot find script '{reference}'."))
    }

    pub(super) fn script_chain(
        &mut self,
        script: Rc<CompiledScript>,
    ) -> Result<Vec<Rc<CompiledScript>>, String> {
        let mut chain = vec![script.clone()];
        let mut current = script;
        let mut seen: Vec<String> = Vec::new();
        loop {
            let reference = current
                .extends_path
                .clone()
                .or_else(|| current.extends.clone());
            let Some(reference) = reference else {
                break;
            };
            if seen.iter().any(|item| item == &reference) {
                return Err(format!("Cyclic script inheritance through '{reference}'."));
            }
            seen.push(reference.clone());
            match self.resolve_script(&reference) {
                Ok(parent) => {
                    chain.push(parent.clone());
                    current = parent;
                }
                Err(error) => {
                    if super::native_classes::is_native_class(&reference) {
                        break;
                    }
                    return Err(error);
                }
            }
        }
        Ok(chain)
    }

    pub fn output(&self) -> &[String] {
        &self.output
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn take_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.output)
    }

    fn write_line(&mut self, line: String) {
        if self.echo {
            println!("{line}");
        }
        self.output.push(line);
    }

    fn write_error(&mut self, line: String) {
        if self.echo {
            eprintln!("{line}");
        }
        self.errors.push(line);
    }

    /// Creates an instance and runs its member initializers and `_init`.
    pub fn instantiate(&mut self, script: Rc<CompiledScript>) -> Result<Variant, String> {
        self.instantiate_with(script, Vec::new())
    }

    pub fn instantiate_with(
        &mut self,
        script: Rc<CompiledScript>,
        args: Vec<Variant>,
    ) -> Result<Variant, String> {
        let chain = self.script_chain(script)?;
        let id = NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed);
        let mut members = HashMap::new();
        for script in chain.iter().rev() {
            for (name, default) in script.members.iter().zip(script.member_defaults.iter()) {
                members.insert(name.clone(), default.clone().unwrap_or(Variant::Nil));
            }
        }
        self.objects.insert(
            id,
            Instance {
                scripts: chain.clone(),
                members,
                object: None,
                native_id: None,
                ready_sent: false,
            },
        );
        for (index, script) in chain.iter().enumerate().rev() {
            if let Some(init) = script.init.clone() {
                self.exec(id, index, &init, Vec::new())?;
            }
        }
        if let Some((index, constructor)) = find_in_chain(&chain, "_init") {
            let constructor = constructor.clone();
            self.exec(id, index, &constructor, args)?;
        }
        Ok(Variant::Object(id))
    }

    /// Calls a method on a script instance (or a builtin value).
    pub fn call_method(
        &mut self,
        object: &Variant,
        name: &str,
        args: Vec<Variant>,
    ) -> Result<Variant, String> {
        let Variant::Object(id) = object else {
            return self.call_builtin_method(object, name, args);
        };
        if !self.objects.contains_key(id) {
            if let Some(vm_id) = self.node_instances.get(id).copied() {
                return self.call_method(&Variant::Object(vm_id), name, args);
            }
            let Some(handle) = native_handle(*id) else {
                return Err("Invalid instance.".to_string());
            };
            let mut native = handle.lock().unwrap_or_else(|e| e.into_inner());
            if !native.has_method(name) {
                return Err(format!(
                    "Invalid call. Nonexistent function '{name}' in base '{}'.",
                    native.get_class_name()
                ));
            }
            return native.call(name, &args);
        }
        if let Some(value) = self.call_object_signal_method(*id, name, &args)? {
            return Ok(value);
        }
        let (scripts, native) = match self.objects.get(id) {
            Some(instance) => (instance.scripts.clone(), instance.object.clone()),
            None => return Err("Invalid instance.".to_string()),
        };
        if let Some((index, function)) = find_in_chain(&scripts, name) {
            let function = function.clone();
            return match self.exec(*id, index, &function, args)? {
                Outcome::Value(value) => Ok(value),
                Outcome::Suspended(coroutine) => Ok(Variant::Object(coroutine)),
            };
        }
        if let Some(handle) = native {
            let mut native = handle.lock().unwrap_or_else(|e| e.into_inner());
            if native.has_method(name) {
                return native.call(name, &args);
            }
        }
        Err(format!(
            "Invalid call. Nonexistent function '{name}' in base '{}'.",
            scripts
                .first()
                .and_then(|script| script.name.as_deref())
                .unwrap_or("<script>")
        ))
    }

    /// Calls a method of the script instance's `_ready`, if it has one.
    pub fn ready(&mut self, object: &Variant) -> Result<Option<Variant>, String> {
        let Variant::Object(id) = object else {
            return Err("Invalid instance.".to_string());
        };
        if !self.objects.contains_key(id) {
            if let Some(vm_id) = self.node_instances.get(id).copied() {
                return self.ready(&Variant::Object(vm_id));
            }
            return Err("Invalid instance.".to_string());
        }
        let scripts = match self.objects.get(id) {
            Some(instance) => instance.scripts.clone(),
            None => return Err("Invalid instance.".to_string()),
        };
        match find_in_chain(&scripts, "_ready") {
            Some((index, function)) => {
                let function = function.clone();
                if let Some(instance) = self.objects.get_mut(id) {
                    instance.ready_sent = true;
                }
                match self.exec(*id, index, &function, Vec::new())? {
                    Outcome::Value(value) => Ok(Some(value)),
                    Outcome::Suspended(coroutine) => Ok(Some(Variant::Object(coroutine))),
                }
            }
            None => Ok(None),
        }
    }

    pub(super) fn exec(
        &mut self,
        self_id: u64,
        script_index: usize,
        function: &CompiledFunction,
        args: Vec<Variant>,
    ) -> Result<Outcome, String> {
        self.depth += 1;
        if self.depth > 256 {
            self.depth -= 1;
            return Err("Stack overflow (too many nested calls).".to_string());
        }
        let result = self.exec_inner(self_id, script_index, function, args);
        self.depth -= 1;
        result.map_err(|message| {
            format!("SCRIPT ERROR: {message}\n          at: {}()", function.name)
        })
    }

    fn exec_inner(
        &mut self,
        self_id: u64,
        script_index: usize,
        function: &CompiledFunction,
        args: Vec<Variant>,
    ) -> Result<Outcome, String> {
        let locals = Self::make_locals(function, args)?;
        self.exec_inner_from(
            self_id,
            script_index,
            function,
            locals,
            Vec::with_capacity(16),
            0,
        )
    }

    /// Builds the local slots for a call, checking the argument count.
    fn make_locals(
        function: &CompiledFunction,
        args: Vec<Variant>,
    ) -> Result<Vec<Variant>, String> {
        let mut locals = vec![Variant::Nil; function.slots as usize];
        let fixed = if function.rest {
            function.params.len().saturating_sub(1)
        } else {
            function.params.len()
        };
        if args.len() < fixed {
            return Err(format!(
                "Too few arguments for \"{}\" (expected {fixed}, got {}).",
                function.name,
                args.len()
            ));
        }
        if !function.rest && args.len() > fixed {
            return Err(format!(
                "Too many arguments for \"{}\" (expected {fixed}, got {}).",
                function.name,
                args.len()
            ));
        }
        for (index, value) in args.iter().take(fixed).enumerate() {
            locals[index] = value.clone();
        }
        if function.rest {
            let extra = if args.len() > fixed {
                args[fixed..].to_vec()
            } else {
                Vec::new()
            };
            locals[fixed] = Variant::Array(Array::from_vec(extra));
        }
        Ok(locals)
    }

    /// Runs a frame from a saved (or fresh) instruction pointer and stack.
    fn exec_inner_from(
        &mut self,
        self_id: u64,
        script_index: usize,
        function: &CompiledFunction,
        mut locals: Vec<Variant>,
        mut stack: Vec<Variant>,
        mut ip: usize,
    ) -> Result<Outcome, String> {
        while ip < function.code.len() {
            let op = &function.code[ip];
            ip += 1;
            match op {
                Op::Const(index) => stack.push(function.constant(*index).clone()),
                Op::Nil => stack.push(Variant::Nil),
                Op::True => stack.push(Variant::Bool(true)),
                Op::False => stack.push(Variant::Bool(false)),
                Op::LoadLocal(slot) => {
                    let value = locals
                        .get(*slot as usize)
                        .cloned()
                        .ok_or_else(|| format!("Invalid local slot {slot}."))?;
                    stack.push(value);
                }
                Op::StoreLocal(slot) => {
                    let value = pop(&mut stack)?;
                    *locals
                        .get_mut(*slot as usize)
                        .ok_or_else(|| format!("Invalid local slot {slot}."))? = value;
                }
                Op::LoadSelf => stack.push(Variant::Object(self_id)),
                Op::LoadMember(index) => {
                    let base = pop(&mut stack)?;
                    let name = function.constant_name(*index);
                    let value = self.get_member(&base, name)?;
                    stack.push(value);
                }
                Op::StoreMember(index) | Op::StoreMemberKeep(index) => {
                    let value = pop(&mut stack)?;
                    let base = pop(&mut stack)?;
                    let name = function.constant_name(*index);
                    self.set_member(&base, name, value.clone())?;
                    if matches!(op, Op::StoreMemberKeep(_)) {
                        stack.push(value);
                    }
                }
                Op::Pop => {
                    pop(&mut stack)?;
                }
                Op::Dup => {
                    let value = stack
                        .last()
                        .cloned()
                        .ok_or_else(|| "Stack underflow.".to_string())?;
                    stack.push(value);
                }
                Op::Swap => {
                    let a = pop(&mut stack)?;
                    let b = pop(&mut stack)?;
                    stack.push(a);
                    stack.push(b);
                }
                Op::Add
                | Op::Sub
                | Op::Mul
                | Op::Div
                | Op::Mod
                | Op::Pow
                | Op::BitAnd
                | Op::BitOr
                | Op::BitXor
                | Op::Shl
                | Op::Shr
                | Op::Eq
                | Op::Ne
                | Op::Lt
                | Op::Le
                | Op::Gt
                | Op::Ge
                | Op::In => {
                    let right = pop(&mut stack)?;
                    let left = pop(&mut stack)?;
                    let operator = binary_operator(op).expect("binary op");
                    let value = evaluate(operator, &left, &right)?;
                    stack.push(value);
                }
                Op::Neg | Op::Not | Op::BitNot => {
                    let value = pop(&mut stack)?;
                    let operator = match op {
                        Op::Neg => VariantOperator::Negate,
                        Op::Not => VariantOperator::Not,
                        _ => VariantOperator::BitNegate,
                    };
                    stack.push(evaluate(operator, &value, &Variant::Nil)?);
                }
                Op::Jump(target) => ip = *target as usize,
                Op::JumpIfFalse(target) => {
                    let value = pop(&mut stack)?;
                    if !value.as_bool() {
                        ip = *target as usize;
                    }
                }
                Op::JumpIfTrue(target) => {
                    let value = pop(&mut stack)?;
                    if value.as_bool() {
                        ip = *target as usize;
                    }
                }
                Op::JumpIfFalseKeep(target) => {
                    let value = stack.last().ok_or_else(|| "Stack underflow.".to_string())?;
                    if !value.as_bool() {
                        ip = *target as usize;
                    }
                }
                Op::JumpIfTrueKeep(target) => {
                    let value = stack.last().ok_or_else(|| "Stack underflow.".to_string())?;
                    if value.as_bool() {
                        ip = *target as usize;
                    }
                }
                Op::Call { name, argc } => {
                    let name = function.constant_name(*name).to_string();
                    let args = pop_args(&mut stack, *argc)?;
                    let scripts = match self.objects.get(&self_id) {
                        Some(instance) => instance.scripts.clone(),
                        None => return Err("Invalid instance.".to_string()),
                    };
                    let value = match find_in_chain(&scripts, &name) {
                        Some((index, callee)) => {
                            let callee = callee.clone();
                            match self.exec(self_id, index, &callee, args)? {
                                Outcome::Value(value) => value,
                                Outcome::Suspended(id) => Variant::Object(id),
                            }
                        }
                        None => match self.call_object_signal_method(self_id, &name, &args)? {
                            Some(value) => value,
                            None => match self.call_native_method(self_id, &name, &args) {
                                Some(result) => result?,
                                None => self.call_builtin(&name, args)?,
                            },
                        },
                    };
                    stack.push(value);
                }
                Op::CallMethod { name, argc } => {
                    let name = function.constant_name(*name).to_string();
                    let args = pop_args(&mut stack, *argc)?;
                    let base = pop(&mut stack)?;
                    let value = self.call_method(&base, &name, args)?;
                    stack.push(value);
                }
                Op::Return => {
                    return Ok(Outcome::Value(stack.pop().unwrap_or(Variant::Nil)));
                }
                Op::Await => {
                    let value = pop(&mut stack)?;
                    let awaited = match &value {
                        Variant::Signal(signal) => Some(Awaited::Signal {
                            object: signal.object,
                            signal: signal.name.to_string(),
                        }),
                        Variant::Object(id) if self.coroutines.contains_key(id) => {
                            Some(Awaited::Coroutine(*id))
                        }
                        _ => None,
                    };
                    let Some(awaited) = awaited else {
                        // Awaiting a plain value (or a finished call) continues at once.
                        stack.push(value);
                        continue;
                    };
                    let frame = Frame {
                        self_id,
                        script_index,
                        function: function.clone(),
                        ip,
                        locals: locals.clone(),
                        stack: std::mem::take(&mut stack),
                    };
                    let id = self.suspend_frame(frame, awaited);
                    if let Awaited::Coroutine(callee) = self.coroutines[&id].awaited {
                        if let Some(suspended) = self.coroutines.get_mut(&callee) {
                            suspended.waiter = Some(id);
                        }
                    }
                    return Ok(Outcome::Suspended(id));
                }
                Op::BuildArray(count) => {
                    let mut values = vec![Variant::Nil; *count as usize];
                    for index in (0..*count as usize).rev() {
                        values[index] = pop(&mut stack)?;
                    }
                    stack.push(Variant::Array(Array::from_vec(values)));
                }
                Op::BuildDict(count) => {
                    let mut pairs = Vec::with_capacity(*count as usize);
                    for _ in 0..*count {
                        let value = pop(&mut stack)?;
                        let key = pop(&mut stack)?;
                        pairs.push((key, value));
                    }
                    let dictionary = Dictionary::new();
                    for (key, value) in pairs.into_iter().rev() {
                        dictionary.insert(key, value);
                    }
                    stack.push(Variant::Dictionary(dictionary));
                }
                Op::Index => {
                    let index = pop(&mut stack)?;
                    let base = pop(&mut stack)?;
                    stack.push(index_get(&base, &index)?);
                }
                Op::StoreIndex | Op::StoreIndexKeep => {
                    let value = pop(&mut stack)?;
                    let index = pop(&mut stack)?;
                    let base = pop(&mut stack)?;
                    index_set(&base, &index, value.clone())?;
                    if matches!(op, Op::StoreIndexKeep) {
                        stack.push(value);
                    }
                }
                Op::IterInit(slot) => {
                    let value = pop(&mut stack)?;
                    let items = iter_items(&value)?;
                    *locals
                        .get_mut(*slot as usize)
                        .ok_or_else(|| format!("Invalid local slot {slot}."))? =
                        Variant::Array(Array::from_vec(items));
                }
                Op::IterNext {
                    iter,
                    index,
                    target,
                    end,
                } => {
                    let items = match locals.get(*iter as usize) {
                        Some(Variant::Array(array)) => array.clone(),
                        _ => return Err("Invalid iteration state.".to_string()),
                    };
                    let current = match locals.get(*index as usize) {
                        Some(Variant::Int(value)) => *value,
                        _ => 0,
                    };
                    if current < 0 || current as usize >= items.size() {
                        ip = *end as usize;
                    } else {
                        locals[*target as usize] =
                            items.get(current as usize).unwrap_or(Variant::Nil);
                        locals[*index as usize] = Variant::Int(current + 1);
                    }
                }
                Op::Error(index) => {
                    return Err(function.constant_name(*index).to_string());
                }
                Op::TypeTest(index) => {
                    let value = pop(&mut stack)?;
                    let name = function.constant_name(*index);
                    stack.push(Variant::Bool(type_matches(&value, name)));
                }
                Op::AssertFail => {
                    let message = pop(&mut stack)?;
                    return Err(format!("Assertion failed: {}", gd_string(&message)));
                }
                Op::MakeCallable(index) => {
                    let name = function.constant_name(*index);
                    stack.push(Variant::Callable(Callable::Object {
                        object: self_id,
                        method: StringName::new(name),
                    }));
                }
                Op::CallValue { argc } => {
                    let args = pop_args(&mut stack, *argc)?;
                    let callable = pop(&mut stack)?;
                    stack.push(self.call_callable(&callable, args)?);
                }
                Op::CallSuper { name, argc } => {
                    let name = function.constant_name(*name).to_string();
                    let args = pop_args(&mut stack, *argc)?;
                    let scripts = match self.objects.get(&self_id) {
                        Some(instance) => instance.scripts.clone(),
                        None => return Err("Invalid instance.".to_string()),
                    };
                    let parents = scripts.get(script_index + 1..).unwrap_or_default();
                    match find_in_chain(parents, &name) {
                        Some((offset, callee)) => {
                            let callee = callee.clone();
                            let value = match self.exec(
                                self_id,
                                script_index + 1 + offset,
                                &callee,
                                args,
                            )? {
                                Outcome::Value(value) => value,
                                Outcome::Suspended(id) => Variant::Object(id),
                            };
                            stack.push(value);
                        }
                        None => {
                            return Err(format!("super: no parent implementation of '{name}()'."))
                        }
                    }
                }
            }
        }
        Ok(Outcome::Value(Variant::Nil))
    }

    /// Calls a native method on the object backing a script instance.
    fn call_native_method(
        &mut self,
        self_id: u64,
        name: &str,
        args: &[Variant],
    ) -> Option<Result<Variant, String>> {
        let handle = self
            .objects
            .get(&self_id)
            .and_then(|instance| instance.object.clone())?;
        let mut native = handle.lock().unwrap_or_else(|e| e.into_inner());
        if !native.has_method(name) {
            return None;
        }
        Some(native.call(name, args))
    }

    /// Saves a frame that is waiting for `awaited`, returning its coroutine id.
    fn suspend_frame(&mut self, frame: Frame, awaited: Awaited) -> u64 {
        let id = NEXT_COROUTINE_ID.fetch_add(1, Ordering::Relaxed);
        self.coroutines.insert(
            id,
            Suspended {
                frame,
                awaited,
                waiter: None,
            },
        );
        id
    }

    /// Whether `value` is a coroutine that has not finished yet.
    pub fn is_pending(&self, value: &Variant) -> bool {
        matches!(value, Variant::Object(id) if self.coroutines.contains_key(id))
    }

    /// Number of suspended frames.
    pub fn suspended_count(&self) -> usize {
        self.coroutines.len()
    }

    /// Resumes coroutine `id`, pushing `value` as the result of its `await`.
    pub fn resume(&mut self, id: u64, value: Variant) -> Result<(), String> {
        self.resume_depth += 1;
        if self.resume_depth > 32 {
            self.resume_depth -= 1;
            return Err("Too many nested awaits (possible signal loop).".to_string());
        }
        let result = self.resume_loop(id, value);
        self.resume_depth -= 1;
        result
    }

    fn resume_loop(&mut self, id: u64, value: Variant) -> Result<(), String> {
        let mut next = (id, value);
        loop {
            let Some(suspended) = self.coroutines.remove(&next.0) else {
                return Ok(());
            };
            let Suspended {
                frame,
                waiter,
                awaited: _,
            } = suspended;
            let Frame {
                self_id,
                script_index,
                function,
                ip,
                locals,
                mut stack,
            } = frame;
            stack.push(next.1);
            let outcome =
                self.exec_inner_from(self_id, script_index, &function, locals, stack, ip)?;
            match outcome {
                Outcome::Value(value) => match waiter {
                    Some(waiter) => next = (waiter, value),
                    None => return Ok(()),
                },
                Outcome::Suspended(_) => return Ok(()),
            }
        }
    }

    /// Resumes every coroutine awaiting `signal` on `object`.
    fn resume_awaiters(
        &mut self,
        object: u64,
        signal: &str,
        args: &[Variant],
    ) -> Result<(), String> {
        let value = match args {
            [] => Variant::Nil,
            [single] => single.clone(),
            many => Variant::Array(Array::from_vec(many.to_vec())),
        };
        let waiting: Vec<u64> = self
            .coroutines
            .iter()
            .filter(|(_, suspended)| {
                matches!(
                    &suspended.awaited,
                    Awaited::Signal { object: target, signal: name }
                        if *target == object && name == signal
                )
            })
            .map(|(id, _)| *id)
            .collect();
        for id in waiting {
            self.resume(id, value.clone())?;
        }
        Ok(())
    }

    /// Handles `Object.emit_signal()`/`connect()`/`disconnect()`/`is_connected()`.
    fn call_object_signal_method(
        &mut self,
        id: u64,
        name: &str,
        args: &[Variant],
    ) -> Result<Option<Variant>, String> {
        if !matches!(
            name,
            "emit_signal" | "connect" | "disconnect" | "is_connected"
        ) {
            return Ok(None);
        }
        let Some(signal_name) = args.first().and_then(signal_name) else {
            return Err(format!(
                "{name}() expects a signal name as its first argument."
            ));
        };
        let signal_id = self
            .objects
            .get(&id)
            .and_then(|instance| instance.native_id)
            .unwrap_or(id);
        let signal = Signal::new(signal_id, &signal_name);
        match name {
            "emit_signal" => {
                let rest = args.get(1..).unwrap_or_default().to_vec();
                for callable in signal.get_connections() {
                    self.call_callable(&Variant::Callable(callable), rest.clone())?;
                }
                self.resume_awaiters(signal_id, &signal_name, &rest)?;
                Ok(Some(Variant::Nil))
            }
            "connect" | "disconnect" => {
                let Some(Variant::Callable(callable)) = args.get(1) else {
                    return Err(format!(
                        "{name}() expects a Callable as its second argument."
                    ));
                };
                if name == "connect" {
                    signal.connect(callable.clone());
                } else {
                    signal.disconnect(callable);
                }
                Ok(Some(Variant::Nil))
            }
            _ => {
                let Some(Variant::Callable(callable)) = args.get(1) else {
                    return Err(
                        "is_connected() expects a Callable as its second argument.".to_string()
                    );
                };
                Ok(Some(Variant::Bool(signal.is_connected(callable))))
            }
        }
    }

    /// Invokes a `Callable` value (lambdas, method references, custom callables).
    fn call_callable(&mut self, callable: &Variant, args: Vec<Variant>) -> Result<Variant, String> {
        match callable {
            Variant::Callable(Callable::Object { object, method }) => {
                self.call_method(&Variant::Object(*object), method.as_str(), args)
            }
            Variant::Callable(Callable::Custom(function)) => Ok(function(&args)),
            other => Err(format!("Invalid callable of type '{}'.", other.type_name())),
        }
    }

    fn get_member(&mut self, base: &Variant, name: &str) -> Result<Variant, String> {
        match base {
            Variant::Object(id) => {
                if let Some(instance) = self.objects.get(id) {
                    if let Some(value) = instance.members.get(name) {
                        return Ok(value.clone());
                    }
                    let scripts = instance.scripts.clone();
                    let native = instance.object.clone();
                    let signal_id = instance.native_id.unwrap_or(*id);
                    if scripts
                        .iter()
                        .any(|script| script.signals.iter().any(|signal| signal == name))
                    {
                        return Ok(Variant::Signal(Signal::new(signal_id, name)));
                    }
                    if find_in_chain(&scripts, name).is_some() {
                        return Ok(Variant::Callable(Callable::Object {
                            object: *id,
                            method: StringName::new(name),
                        }));
                    }
                    if let Some(handle) = native {
                        let mut native = handle.lock().unwrap_or_else(|e| e.into_inner());
                        if native.has_property(name) {
                            return Ok(native.get(name));
                        }
                        if native.has_method(name) {
                            return Ok(Variant::Callable(Callable::Object {
                                object: *id,
                                method: StringName::new(name),
                            }));
                        }
                    }
                    return Ok(Variant::Nil);
                }
                if let Some(vm_id) = self.node_instances.get(id).copied() {
                    return self.get_member(&Variant::Object(vm_id), name);
                }
                let Some(handle) = native_handle(*id) else {
                    return Err("Invalid instance.".to_string());
                };
                let mut native = handle.lock().unwrap_or_else(|e| e.into_inner());
                if native.has_property(name) {
                    return Ok(native.get(name));
                }
                if native.has_method(name) {
                    return Ok(Variant::Callable(Callable::Object {
                        object: *id,
                        method: StringName::new(name),
                    }));
                }
                Ok(Variant::Nil)
            }
            Variant::Dictionary(dictionary) => {
                let key = Variant::String(GString::from_utf8(name));
                if let Some(value) = dictionary.get(&key) {
                    return Ok(value);
                }
                let key = Variant::StringName(StringName::new(name));
                Ok(dictionary.get(&key).unwrap_or(Variant::Nil))
            }
            Variant::Vector2(value) => match name {
                "x" => Ok(Variant::Float(value.x as f64)),
                "y" => Ok(Variant::Float(value.y as f64)),
                _ => invalid_member(base, name),
            },
            Variant::Vector2i(value) => match name {
                "x" => Ok(Variant::Int(value.x as i64)),
                "y" => Ok(Variant::Int(value.y as i64)),
                _ => invalid_member(base, name),
            },
            Variant::Vector3(value) => match name {
                "x" => Ok(Variant::Float(value.x as f64)),
                "y" => Ok(Variant::Float(value.y as f64)),
                "z" => Ok(Variant::Float(value.z as f64)),
                _ => invalid_member(base, name),
            },
            Variant::Vector3i(value) => match name {
                "x" => Ok(Variant::Int(value.x as i64)),
                "y" => Ok(Variant::Int(value.y as i64)),
                "z" => Ok(Variant::Int(value.z as i64)),
                _ => invalid_member(base, name),
            },
            Variant::Vector4(value) => match name {
                "x" => Ok(Variant::Float(value.x as f64)),
                "y" => Ok(Variant::Float(value.y as f64)),
                "z" => Ok(Variant::Float(value.z as f64)),
                "w" => Ok(Variant::Float(value.w as f64)),
                _ => invalid_member(base, name),
            },
            Variant::Vector4i(value) => match name {
                "x" => Ok(Variant::Int(value.x as i64)),
                "y" => Ok(Variant::Int(value.y as i64)),
                "z" => Ok(Variant::Int(value.z as i64)),
                "w" => Ok(Variant::Int(value.w as i64)),
                _ => invalid_member(base, name),
            },
            Variant::Color(value) => match name {
                "r" => Ok(Variant::Float(value.r as f64)),
                "g" => Ok(Variant::Float(value.g as f64)),
                "b" => Ok(Variant::Float(value.b as f64)),
                "a" => Ok(Variant::Float(value.a as f64)),
                _ => invalid_member(base, name),
            },
            Variant::Rect2(value) => match name {
                "position" => Ok(Variant::Vector2(value.position)),
                "size" => Ok(Variant::Vector2(value.size)),
                _ => invalid_member(base, name),
            },
            _ => invalid_member(base, name),
        }
    }

    fn set_member(&mut self, base: &Variant, name: &str, value: Variant) -> Result<(), String> {
        match base {
            Variant::Object(id) => {
                if let Some(instance) = self.objects.get_mut(id) {
                    if instance.members.contains_key(name) {
                        instance.members.insert(name.to_string(), value);
                        return Ok(());
                    }
                    if let Some(handle) = instance.object.clone() {
                        handle
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .set(name, value);
                        return Ok(());
                    }
                    instance.members.insert(name.to_string(), value);
                    return Ok(());
                }
                if let Some(vm_id) = self.node_instances.get(id).copied() {
                    return self.set_member(&Variant::Object(vm_id), name, value);
                }
                let Some(handle) = native_handle(*id) else {
                    return Err("Invalid instance.".to_string());
                };
                handle
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .set(name, value);
                Ok(())
            }
            _ => Err(format!(
                "Invalid set index '{name}' (on base: '{}').",
                base.type_name()
            )),
        }
    }

    fn call_builtin(&mut self, name: &str, args: Vec<Variant>) -> Result<Variant, String> {
        let argument = |index: usize| -> Result<&Variant, String> {
            args.get(index)
                .ok_or_else(|| format!("Too few arguments for '{name}()'."))
        };
        match name {
            "print" | "printraw" | "print_debug" | "prints" | "printt" | "print_rich"
            | "print_verbose" => {
                let separator = match name {
                    "prints" => " ",
                    "printt" => "\t",
                    _ => "",
                };
                let text = args
                    .iter()
                    .map(gd_string)
                    .collect::<Vec<_>>()
                    .join(separator);
                self.write_line(text);
                Ok(Variant::Nil)
            }
            "printerr" | "push_error" | "push_warning" => {
                let prefix = match name {
                    "push_error" => "USER ERROR: ",
                    "push_warning" => "USER WARNING: ",
                    _ => "",
                };
                let text = args.iter().map(gd_string).collect::<Vec<_>>().join("");
                self.write_error(format!("{prefix}{text}"));
                Ok(Variant::Nil)
            }
            "print_stack" | "breakpoint" => Ok(Variant::Nil),
            "str" => Ok(Variant::String(GString::from_utf8(
                &args.iter().map(gd_string).collect::<Vec<_>>().join(""),
            ))),
            "len" => {
                let value = argument(0)?;
                let length = match value {
                    Variant::String(text) => text.length(),
                    Variant::StringName(text) => text.as_str().chars().count(),
                    Variant::Array(array) => array.size(),
                    Variant::Dictionary(dictionary) => dictionary.size(),
                    Variant::PackedByteArray(array) => array.size(),
                    Variant::PackedInt32Array(array) => array.size(),
                    Variant::PackedInt64Array(array) => array.size(),
                    Variant::PackedFloat32Array(array) => array.size(),
                    Variant::PackedFloat64Array(array) => array.size(),
                    Variant::PackedStringArray(array) => array.size(),
                    Variant::PackedVector2Array(array) => array.size(),
                    Variant::PackedVector3Array(array) => array.size(),
                    Variant::PackedColorArray(array) => array.size(),
                    Variant::PackedVector4Array(array) => array.size(),
                    _ => {
                        return Err(format!(
                            "Invalid argument for 'len()': '{}'.",
                            value.type_name()
                        ))
                    }
                };
                Ok(Variant::Int(length as i64))
            }
            "range" => {
                let (from, to, step) = match args.len() {
                    1 => (0, to_int(&args[0])?, 1),
                    2 => (to_int(&args[0])?, to_int(&args[1])?, 1),
                    3 => (to_int(&args[0])?, to_int(&args[1])?, to_int(&args[2])?),
                    _ => return Err("Invalid argument count for 'range()'.".to_string()),
                };
                if step == 0 {
                    return Err("'range()' step cannot be 0.".to_string());
                }
                let mut values = Vec::new();
                let mut current = from;
                while (step > 0 && current < to) || (step < 0 && current > to) {
                    values.push(Variant::Int(current));
                    current += step;
                }
                Ok(Variant::Array(Array::from_vec(values)))
            }
            "int" => Ok(Variant::Int(match args.first() {
                Some(value) => to_int(value)?,
                None => 0,
            })),
            "float" => Ok(Variant::Float(match args.first() {
                Some(value) => to_float(value)?,
                None => 0.0,
            })),
            "bool" => Ok(Variant::Bool(
                args.first().map(Variant::as_bool).unwrap_or(false),
            )),
            "String" => Ok(Variant::String(GString::from_utf8(
                &args.first().map(gd_string).unwrap_or_default(),
            ))),
            "abs" | "absi" | "absf" => match argument(0)? {
                Variant::Int(value) => Ok(Variant::Int(value.abs())),
                Variant::Float(value) => Ok(Variant::Float(value.abs())),
                other => Err(format!(
                    "Invalid argument for 'abs()': '{}'.",
                    other.type_name()
                )),
            },
            "sign" | "signi" | "signf" => match argument(0)? {
                Variant::Int(value) => Ok(Variant::Int(value.signum())),
                Variant::Float(value) => Ok(Variant::Float(value.signum())),
                other => Err(format!(
                    "Invalid argument for 'sign()': '{}'.",
                    other.type_name()
                )),
            },
            "min" | "max" | "mini" | "maxi" | "minf" | "maxf" => {
                let a = argument(0)?;
                let b = argument(1)?;
                let take_a = if name.starts_with("min") {
                    less(a, b)?
                } else {
                    !less(a, b)? && a != b
                };
                Ok(if take_a { a.clone() } else { b.clone() })
            }
            "clamp" | "clampi" | "clampf" => {
                let value = argument(0)?.clone();
                let low = argument(1)?.clone();
                let high = argument(2)?.clone();
                let value = if less(&value, &low)? { low } else { value };
                Ok(if less(&high, &value)? { high } else { value })
            }
            "floor" | "floorf" => Ok(Variant::Float(to_float(argument(0)?)?.floor())),
            "floori" => Ok(Variant::Int(to_float(argument(0)?)?.floor() as i64)),
            "ceil" | "ceilf" => Ok(Variant::Float(to_float(argument(0)?)?.ceil())),
            "ceili" => Ok(Variant::Int(to_float(argument(0)?)?.ceil() as i64)),
            "round" | "roundf" => Ok(Variant::Float(to_float(argument(0)?)?.round())),
            "roundi" => Ok(Variant::Int(to_float(argument(0)?)?.round() as i64)),
            "sqrt" => Ok(Variant::Float(to_float(argument(0)?)?.sqrt())),
            "pow" => Ok(Variant::Float(
                to_float(argument(0)?)?.powf(to_float(argument(1)?)?),
            )),
            "fmod" => Ok(Variant::Float(
                to_float(argument(0)?)? % to_float(argument(1)?)?,
            )),
            "fposmod" => {
                let a = to_float(argument(0)?)?;
                let b = to_float(argument(1)?)?;
                Ok(Variant::Float(a.rem_euclid(b)))
            }
            "wrapf" => {
                let value = to_float(argument(0)?)?;
                let low = to_float(argument(1)?)?;
                let high = to_float(argument(2)?)?;
                let range = high - low;
                if range == 0.0 {
                    return Ok(Variant::Float(low));
                }
                Ok(Variant::Float(low + (value - low).rem_euclid(range)))
            }
            "wrapi" => {
                let value = to_int(argument(0)?)?;
                let low = to_int(argument(1)?)?;
                let high = to_int(argument(2)?)?;
                let range = high - low;
                if range == 0 {
                    return Ok(Variant::Int(low));
                }
                Ok(Variant::Int(low + (value - low).rem_euclid(range)))
            }
            "snapped" | "snappedf" => {
                let value = to_float(argument(0)?)?;
                let step = to_float(argument(1)?)?;
                if step == 0.0 {
                    return Ok(Variant::Float(0.0));
                }
                Ok(Variant::Float((value / step).round() * step))
            }
            "snappedi" => {
                let value = to_int(argument(0)?)?;
                let step = to_int(argument(1)?)?;
                if step == 0 {
                    return Ok(Variant::Int(0));
                }
                Ok(Variant::Int(
                    (value as f64 / step as f64).round() as i64 * step,
                ))
            }
            "lerp" | "lerpf" => {
                let from = to_float(argument(0)?)?;
                let to = to_float(argument(1)?)?;
                let weight = to_float(argument(2)?)?;
                Ok(Variant::Float(from + (to - from) * weight))
            }
            "inverse_lerp" => {
                let from = to_float(argument(0)?)?;
                let to = to_float(argument(1)?)?;
                let value = to_float(argument(2)?)?;
                if from == to {
                    return Ok(Variant::Float(0.0));
                }
                Ok(Variant::Float((value - from) / (to - from)))
            }
            "remap" => {
                let value = to_float(argument(0)?)?;
                let in_low = to_float(argument(1)?)?;
                let in_high = to_float(argument(2)?)?;
                let out_low = to_float(argument(3)?)?;
                let out_high = to_float(argument(4)?)?;
                if in_low == in_high {
                    return Ok(Variant::Float(out_low));
                }
                Ok(Variant::Float(
                    out_low + (value - in_low) * (out_high - out_low) / (in_high - in_low),
                ))
            }
            "is_equal_approx" => {
                let a = to_float(argument(0)?)?;
                let b = to_float(argument(1)?)?;
                Ok(Variant::Bool((a - b).abs() < 1e-6))
            }
            "is_zero_approx" => Ok(Variant::Bool(to_float(argument(0)?)?.abs() < 1e-6)),
            "is_nan" => Ok(Variant::Bool(to_float(argument(0)?)?.is_nan())),
            "is_inf" => Ok(Variant::Bool(to_float(argument(0)?)?.is_infinite())),
            "typeof" => Ok(Variant::Int(argument(0)?.type_() as u8 as i64)),
            "type_string" => Ok(Variant::String(GString::from_utf8(
                argument(0)?.type_name(),
            ))),
            "char" => {
                let code = to_int(argument(0)?)?;
                let character = char::from_u32(code as u32).unwrap_or('\u{fffd}');
                Ok(Variant::String(GString::from_utf8(&character.to_string())))
            }
            "ord" => match argument(0)? {
                Variant::String(text) => Ok(Variant::Int(
                    text.as_str().chars().next().map(|c| c as i64).unwrap_or(0),
                )),
                other => Err(format!(
                    "Invalid argument for 'ord()': '{}'.",
                    other.type_name()
                )),
            },
            "nearest_po2" => {
                let value = to_int(argument(0)?)?;
                let mut power = 1i64;
                while power < value {
                    power <<= 1;
                }
                Ok(Variant::Int(power))
            }
            "step_decimals" => {
                let mut value = to_float(argument(0)?)?.abs();
                for decimals in 0..=16 {
                    if (value - value.round()).abs() < 1e-6 {
                        return Ok(Variant::Int(decimals));
                    }
                    value *= 10.0;
                }
                Ok(Variant::Int(16))
            }
            "linear_to_db" => Ok(Variant::Float(20.0 * to_float(argument(0)?)?.log10())),
            "db_to_linear" => Ok(Variant::Float(10f64.powf(to_float(argument(0)?)? / 20.0))),
            "is_instance_valid" => Ok(Variant::Bool(match argument(0)? {
                Variant::Object(id) => self.objects.contains_key(id),
                Variant::Nil => false,
                _ => true,
            })),
            "Vector2" => Ok(Variant::Vector2(Vector2 {
                x: to_float(argument(0)?)? as f32,
                y: to_float(argument(1)?)? as f32,
            })),
            "Vector2i" => Ok(Variant::Vector2i(Vector2i {
                x: to_int(argument(0)?)? as i32,
                y: to_int(argument(1)?)? as i32,
            })),
            "Vector3" => Ok(Variant::Vector3(Vector3 {
                x: to_float(argument(0)?)? as f32,
                y: to_float(argument(1)?)? as f32,
                z: to_float(argument(2)?)? as f32,
            })),
            "Vector3i" => Ok(Variant::Vector3i(Vector3i {
                x: to_int(argument(0)?)? as i32,
                y: to_int(argument(1)?)? as i32,
                z: to_int(argument(2)?)? as i32,
            })),
            "Vector4" => Ok(Variant::Vector4(Vector4 {
                x: to_float(argument(0)?)? as f32,
                y: to_float(argument(1)?)? as f32,
                z: to_float(argument(2)?)? as f32,
                w: to_float(argument(3)?)? as f32,
            })),
            "Vector4i" => Ok(Variant::Vector4i(Vector4i {
                x: to_int(argument(0)?)? as i32,
                y: to_int(argument(1)?)? as i32,
                z: to_int(argument(2)?)? as i32,
                w: to_int(argument(3)?)? as i32,
            })),
            "Color" => {
                let r = to_float(argument(0)?)? as f32;
                let g = to_float(argument(1)?)? as f32;
                let b = to_float(argument(2)?)? as f32;
                let a = args.get(3).map(|value| to_float(value)).transpose()?;
                Ok(Variant::Color(Color {
                    r,
                    g,
                    b,
                    a: a.unwrap_or(1.0) as f32,
                }))
            }
            "Rect2" => {
                let position = Vector2 {
                    x: to_float(argument(0)?)? as f32,
                    y: to_float(argument(1)?)? as f32,
                };
                let size = Vector2 {
                    x: to_float(argument(2)?)? as f32,
                    y: to_float(argument(3)?)? as f32,
                };
                Ok(Variant::Rect2(Rect2 { position, size }))
            }
            _ => match super::builtin_functions::call(name, &args) {
                Some(result) => result,
                None => Err(format!(
                    "Builtin function '{name}()' is not implemented in the VM yet."
                )),
            },
        }
    }

    fn call_builtin_method(
        &mut self,
        base: &Variant,
        name: &str,
        args: Vec<Variant>,
    ) -> Result<Variant, String> {
        let argument = |index: usize| -> Result<&Variant, String> {
            args.get(index)
                .ok_or_else(|| format!("Too few arguments for '{name}()'."))
        };
        match base {
            Variant::String(text) => match name {
                "length" => Ok(Variant::Int(text.length() as i64)),
                "is_empty" => Ok(Variant::Bool(text.is_empty())),
                "to_upper" => Ok(Variant::String(GString::from_utf8(
                    &text.as_str().to_uppercase(),
                ))),
                "to_lower" => Ok(Variant::String(GString::from_utf8(
                    &text.as_str().to_lowercase(),
                ))),
                "strip_edges" => Ok(Variant::String(GString::from_utf8(text.as_str().trim()))),
                "contains" => Ok(Variant::Bool(
                    text.as_str().contains(to_string(argument(0)?)?.as_str()),
                )),
                "begins_with" => Ok(Variant::Bool(
                    text.as_str().starts_with(to_string(argument(0)?)?.as_str()),
                )),
                "ends_with" => Ok(Variant::Bool(
                    text.as_str().ends_with(to_string(argument(0)?)?.as_str()),
                )),
                "find" => {
                    let needle = to_string(argument(0)?)?;
                    let from = args
                        .get(1)
                        .map(|value| to_int(value))
                        .transpose()?
                        .unwrap_or(0);
                    Ok(Variant::Int(text.find(&needle, from)))
                }
                "replace" => {
                    let from = to_string(argument(0)?)?;
                    let to = to_string(argument(1)?)?;
                    Ok(Variant::String(GString::from_utf8(
                        &text.as_str().replace(from.as_str(), to.as_str()),
                    )))
                }
                "substr" => {
                    let from = to_int(argument(0)?)?;
                    let length = args
                        .get(1)
                        .map(|value| to_int(value))
                        .transpose()?
                        .unwrap_or(-1);
                    Ok(Variant::String(text.substr(from, length)))
                }
                "repeat" => {
                    let count = to_int(argument(0)?)?.max(0) as usize;
                    Ok(Variant::String(GString::from_utf8(
                        &text.as_str().repeat(count),
                    )))
                }
                "split" => {
                    let separator = to_string(argument(0)?)?;
                    let parts: Vec<String> = if separator.is_empty() {
                        text.as_str().chars().map(|c| c.to_string()).collect()
                    } else {
                        text.as_str()
                            .split(separator.as_str())
                            .map(|part| part.to_string())
                            .collect()
                    };
                    Ok(Variant::PackedStringArray(
                        bodot_core::variant::PackedStringArray(
                            parts
                                .into_iter()
                                .map(|part| GString::from_utf8(&part))
                                .collect(),
                        ),
                    ))
                }
                "to_int" => Ok(Variant::Int(
                    text.as_str().trim().parse::<i64>().unwrap_or(0),
                )),
                "to_float" => Ok(Variant::Float(
                    text.as_str().trim().parse::<f64>().unwrap_or(0.0),
                )),
                "to_utf8_buffer" => Ok(Variant::PackedByteArray(PackedByteArray(
                    text.as_str().as_bytes().to_vec(),
                ))),
                "to_utf16_buffer" => {
                    let mut bytes = Vec::new();
                    for unit in text.as_str().encode_utf16() {
                        bytes.extend_from_slice(&unit.to_le_bytes());
                    }
                    Ok(Variant::PackedByteArray(PackedByteArray(bytes)))
                }
                "to_utf32_buffer" => {
                    let mut bytes = Vec::new();
                    for ch in text.as_str().chars() {
                        bytes.extend_from_slice(&(ch as u32).to_le_bytes());
                    }
                    Ok(Variant::PackedByteArray(PackedByteArray(bytes)))
                }
                "hex_encode" => Ok(Variant::String(GString::from_utf8(
                    &text
                        .as_str()
                        .bytes()
                        .map(|byte| format!("{byte:02x}"))
                        .collect::<String>(),
                ))),
                _ => Err(format!("String has no method '{name}()' in the VM yet.")),
            },
            Variant::Array(array) => match name {
                "size" => Ok(Variant::Int(array.size() as i64)),
                "is_empty" => Ok(Variant::Bool(array.is_empty())),
                "has" => Ok(Variant::Bool(array.has(argument(0)?))),
                "push_back" | "append" => {
                    array.push_back(argument(0)?.clone());
                    Ok(Variant::Nil)
                }
                "push_front" => {
                    array.push_front(argument(0)?.clone());
                    Ok(Variant::Nil)
                }
                "pop_back" => Ok(array.pop_back()),
                "pop_front" => Ok(array.pop_front()),
                "front" => Ok(array.get(0).unwrap_or(Variant::Nil)),
                "back" => Ok(if array.is_empty() {
                    Variant::Nil
                } else {
                    array.get(array.size() - 1).unwrap_or(Variant::Nil)
                }),
                "clear" => {
                    array.clear();
                    Ok(Variant::Nil)
                }
                "erase" => {
                    let position = array.find(argument(0)?, 0);
                    if position >= 0 {
                        array.remove_at(position as usize);
                    }
                    Ok(Variant::Nil)
                }
                "find" => {
                    let from = args
                        .get(1)
                        .map(|value| to_int(value))
                        .transpose()?
                        .unwrap_or(0);
                    Ok(Variant::Int(array.find(argument(0)?, from.max(0) as usize)))
                }
                "duplicate" => Ok(Variant::Array(array.duplicate())),
                "slice" => {
                    let begin = to_int(argument(0)?)?.max(0) as usize;
                    let end = args
                        .get(1)
                        .map(|value| to_int(value))
                        .transpose()?
                        .map(|value| value.max(0) as usize)
                        .unwrap_or_else(|| array.size());
                    let values = array.to_vec();
                    let end = end.min(values.len());
                    let begin = begin.min(end);
                    Ok(Variant::Array(Array::from_vec(values[begin..end].to_vec())))
                }
                "reverse" => {
                    let mut values = array.to_vec();
                    values.reverse();
                    for (index, value) in values.into_iter().enumerate() {
                        array.set(index, value);
                    }
                    Ok(Variant::Nil)
                }
                "map" => {
                    let callable = argument(0)?.clone();
                    let mut mapped = Vec::new();
                    for value in array.to_vec() {
                        mapped.push(self.call_callable(&callable, vec![value])?);
                    }
                    Ok(Variant::Array(Array::from_vec(mapped)))
                }
                "filter" => {
                    let callable = argument(0)?.clone();
                    let mut kept = Vec::new();
                    for value in array.to_vec() {
                        let keep = self.call_callable(&callable, vec![value.clone()])?;
                        if keep.as_bool() {
                            kept.push(value);
                        }
                    }
                    Ok(Variant::Array(Array::from_vec(kept)))
                }
                "reduce" => {
                    let callable = argument(0)?.clone();
                    let mut accumulator = args.get(1).cloned().unwrap_or(Variant::Nil);
                    for value in array.to_vec() {
                        accumulator = self.call_callable(&callable, vec![accumulator, value])?;
                    }
                    Ok(accumulator)
                }
                "any" => {
                    let callable = argument(0)?.clone();
                    for value in array.to_vec() {
                        if self.call_callable(&callable, vec![value])?.as_bool() {
                            return Ok(Variant::Bool(true));
                        }
                    }
                    Ok(Variant::Bool(false))
                }
                "all" => {
                    let callable = argument(0)?.clone();
                    for value in array.to_vec() {
                        if !self.call_callable(&callable, vec![value])?.as_bool() {
                            return Ok(Variant::Bool(false));
                        }
                    }
                    Ok(Variant::Bool(true))
                }
                _ => Err(format!("Array has no method '{name}()' in the VM yet.")),
            },
            Variant::Dictionary(dictionary) => match name {
                "size" => Ok(Variant::Int(dictionary.size() as i64)),
                "is_empty" => Ok(Variant::Bool(dictionary.is_empty())),
                "has" => Ok(Variant::Bool(dictionary.has(argument(0)?))),
                "get" => {
                    let key = argument(0)?;
                    let default = args.get(1).cloned().unwrap_or(Variant::Nil);
                    Ok(dictionary.get(key).unwrap_or(default))
                }
                "keys" => Ok(Variant::Array(Array::from_vec(dictionary.keys()))),
                "values" => Ok(Variant::Array(Array::from_vec(dictionary.values()))),
                "erase" => {
                    dictionary.erase(argument(0)?);
                    Ok(Variant::Nil)
                }
                "clear" => {
                    dictionary.clear();
                    Ok(Variant::Nil)
                }
                "duplicate" => Ok(Variant::Dictionary(dictionary.duplicate())),
                _ => Err(format!(
                    "Dictionary has no method '{name}()' in the VM yet."
                )),
            },
            Variant::PackedStringArray(array) => match name {
                "size" => Ok(Variant::Int(array.size() as i64)),
                "is_empty" => Ok(Variant::Bool(array.is_empty())),
                "has" => Ok(Variant::Bool(
                    array
                        .0
                        .contains(&GString::from_utf8(&to_string(argument(0)?)?)),
                )),
                "join" => {
                    let separator = to_string(argument(0)?)?;
                    let parts: Vec<String> = array
                        .0
                        .iter()
                        .map(|part| part.as_str().to_string())
                        .collect();
                    Ok(Variant::String(GString::from_utf8(&parts.join(&separator))))
                }
                _ => Err(format!(
                    "PackedStringArray has no method '{name}()' in the VM yet."
                )),
            },
            Variant::Signal(signal) => match name {
                "emit" => {
                    for callable in signal.get_connections() {
                        self.call_callable(&Variant::Callable(callable), args.clone())?;
                    }
                    let (object, name) = (signal.object, signal.name.to_string());
                    self.resume_awaiters(object, &name, &args)?;
                    Ok(Variant::Nil)
                }
                "connect" | "disconnect" => {
                    let Some(Variant::Callable(callable)) = args.first() else {
                        return Err(format!("{name}() expects a Callable."));
                    };
                    if name == "connect" {
                        signal.connect(callable.clone());
                    } else {
                        signal.disconnect(callable);
                    }
                    Ok(Variant::Nil)
                }
                "is_connected" => {
                    let Some(Variant::Callable(callable)) = args.first() else {
                        return Err("is_connected() expects a Callable.".to_string());
                    };
                    Ok(Variant::Bool(signal.is_connected(callable)))
                }
                "get_name" => Ok(Variant::StringName(signal.get_name())),
                _ => Err(format!("Signal has no method '{name}()' in the VM yet.")),
            },
            Variant::Callable(callable) => match name {
                "call" => self.call_callable(base, args),
                "is_valid" => Ok(Variant::Bool(callable.is_valid())),
                _ => Err(format!("Callable has no method '{name}()' in the VM yet.")),
            },
            Variant::Vector2(value) => match name {
                "length" => Ok(Variant::Float((value.length()) as f64)),
                "length_squared" => Ok(Variant::Float((value.length_squared()) as f64)),
                "normalized" => Ok(Variant::Vector2(value.normalized())),
                "distance_to" => {
                    let other = to_vector2(argument(0)?)?;
                    Ok(Variant::Float(value.distance_to(other) as f64))
                }
                "dot" => {
                    let other = to_vector2(argument(0)?)?;
                    Ok(Variant::Float(value.dot(other) as f64))
                }
                _ => Err(format!("Vector2 has no method '{name}()' in the VM yet.")),
            },
            Variant::Vector2i(value) => match name {
                "length" => Ok(Variant::Float((value.length()) as f64)),
                "length_squared" => Ok(Variant::Int(value.length_squared() as i64)),
                _ => Err(format!("Vector2i has no method '{name}()' in the VM yet.")),
            },
            Variant::Vector3(value) => match name {
                "length" => Ok(Variant::Float((value.length()) as f64)),
                "length_squared" => Ok(Variant::Float((value.length_squared()) as f64)),
                "normalized" => Ok(Variant::Vector3(value.normalized())),
                "dot" => {
                    let other = to_vector3(argument(0)?)?;
                    Ok(Variant::Float(value.dot(other) as f64))
                }
                "cross" => {
                    let other = to_vector3(argument(0)?)?;
                    Ok(Variant::Vector3(value.cross(other)))
                }
                _ => Err(format!("Vector3 has no method '{name}()' in the VM yet.")),
            },
            Variant::PackedByteArray(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &u8| Variant::Int(i64::from(*value)),
                &|value: &Variant| match value {
                    Variant::Int(raw) => Some(*raw as u8),
                    Variant::Float(raw) => Some(*raw as u8),
                    _ => None,
                },
                &|values: Vec<u8>| Variant::PackedByteArray(PackedByteArray(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedByteArray", name)),
            Variant::PackedInt32Array(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &i32| Variant::Int(i64::from(*value)),
                &|value: &Variant| match value {
                    Variant::Int(raw) => Some(*raw as i32),
                    Variant::Float(raw) => Some(*raw as i32),
                    _ => None,
                },
                &|values: Vec<i32>| Variant::PackedInt32Array(PackedInt32Array(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedInt32Array", name)),
            Variant::PackedInt64Array(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &i64| Variant::Int(*value),
                &|value: &Variant| match value {
                    Variant::Int(raw) => Some(*raw),
                    Variant::Float(raw) => Some(*raw as i64),
                    _ => None,
                },
                &|values: Vec<i64>| Variant::PackedInt64Array(PackedInt64Array(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedInt64Array", name)),
            Variant::PackedFloat32Array(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &f32| Variant::Float(f64::from(*value)),
                &|value: &Variant| match value {
                    Variant::Float(raw) => Some(*raw as f32),
                    Variant::Int(raw) => Some(*raw as f32),
                    _ => None,
                },
                &|values: Vec<f32>| Variant::PackedFloat32Array(PackedFloat32Array(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedFloat32Array", name)),
            Variant::PackedFloat64Array(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &f64| Variant::Float(*value),
                &|value: &Variant| match value {
                    Variant::Float(raw) => Some(*raw),
                    Variant::Int(raw) => Some(*raw as f64),
                    _ => None,
                },
                &|values: Vec<f64>| Variant::PackedFloat64Array(PackedFloat64Array(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedFloat64Array", name)),
            Variant::PackedStringArray(array) => {
                if name == "join" {
                    let separator = match argument(0)? {
                        Variant::String(text) => text.as_str().to_string(),
                        other => other.type_name().to_string(),
                    };
                    let parts: Vec<&str> = array.0.iter().map(|part| part.as_str()).collect();
                    return Ok(Variant::String(GString::from_utf8(&parts.join(&separator))));
                }
                packed_method(
                    &array.0,
                    name,
                    &args,
                    &|value: &GString| Variant::String(value.clone()),
                    &|value: &Variant| match value {
                        Variant::String(text) => Some(text.clone()),
                        Variant::StringName(text) => Some(GString::from_utf8(text.as_str())),
                        _ => None,
                    },
                    &|values: Vec<GString>| Variant::PackedStringArray(PackedStringArray(values)),
                )
                .unwrap_or_else(|| packed_missing("PackedStringArray", name))
            }
            Variant::PackedVector2Array(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &Vector2| Variant::Vector2(*value),
                &|value: &Variant| match value {
                    Variant::Vector2(raw) => Some(*raw),
                    _ => None,
                },
                &|values: Vec<Vector2>| Variant::PackedVector2Array(PackedVector2Array(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedVector2Array", name)),
            Variant::PackedVector3Array(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &Vector3| Variant::Vector3(*value),
                &|value: &Variant| match value {
                    Variant::Vector3(raw) => Some(*raw),
                    _ => None,
                },
                &|values: Vec<Vector3>| Variant::PackedVector3Array(PackedVector3Array(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedVector3Array", name)),
            Variant::PackedVector4Array(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &Vector4| Variant::Vector4(*value),
                &|value: &Variant| match value {
                    Variant::Vector4(raw) => Some(*raw),
                    _ => None,
                },
                &|values: Vec<Vector4>| Variant::PackedVector4Array(PackedVector4Array(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedVector4Array", name)),
            Variant::PackedColorArray(array) => packed_method(
                &array.0,
                name,
                &args,
                &|value: &Color| Variant::Color(*value),
                &|value: &Variant| match value {
                    Variant::Color(raw) => Some(*raw),
                    _ => None,
                },
                &|values: Vec<Color>| Variant::PackedColorArray(PackedColorArray(values)),
            )
            .unwrap_or_else(|| packed_missing("PackedColorArray", name)),
            other => Err(format!(
                "Invalid call. Nonexistent function '{name}' in base '{}'.",
                other.type_name()
            )),
        }
    }
}

/// Finds a function in an inheritance chain, returning its script index.
pub(super) fn find_in_chain<'a>(
    scripts: &'a [Rc<CompiledScript>],
    name: &str,
) -> Option<(usize, &'a CompiledFunction)> {
    scripts
        .iter()
        .enumerate()
        .find_map(|(index, script)| script.function(name).map(|function| (index, function)))
}

/// Maps `class_name` declarations to script paths under `root`.
fn scan_class_paths(root: &std::path::Path) -> HashMap<String, std::path::PathBuf> {
    let mut paths = HashMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path
                    .file_name()
                    .map(|name| name != ".godot")
                    .unwrap_or(false)
                {
                    stack.push(path);
                }
                continue;
            }
            if path
                .extension()
                .map(|extension| extension != "gd")
                .unwrap_or(true)
            {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(&path) else {
                continue;
            };
            for line in source.lines() {
                let line = line.trim();
                let Some(rest) = line.strip_prefix("class_name ") else {
                    continue;
                };
                let name = rest.split_whitespace().next().unwrap_or_default();
                if !name.is_empty() {
                    paths.insert(name.to_string(), path.clone());
                }
                break;
            }
        }
    }
    paths
}

fn native_handle(id: u64) -> Option<ObjectHandle> {
    ObjectDb::get(ObjectId::from_raw(id))
}

fn signal_name(value: &Variant) -> Option<String> {
    match value {
        Variant::String(name) => Some(name.as_str().to_string()),
        Variant::StringName(name) => Some(name.as_str().to_string()),
        _ => None,
    }
}

fn packed_missing(type_name: &str, name: &str) -> Result<Variant, String> {
    Err(format!(
        "{type_name} has no method '{name}()' in the VM yet."
    ))
}

/// Read-only `Packed*Array` methods. Mutators need reference-counted packed
/// storage (the VM holds a copy on the stack), so they are not exposed yet.
fn packed_method<T: Clone + PartialEq>(
    values: &[T],
    name: &str,
    args: &[Variant],
    to_variant: &dyn Fn(&T) -> Variant,
    from_variant: &dyn Fn(&Variant) -> Option<T>,
    rebuild: &dyn Fn(Vec<T>) -> Variant,
) -> Option<Result<Variant, String>> {
    let needle = || args.first().and_then(from_variant);
    let offset = |value: i64, length: usize| -> usize {
        let length = length as i64;
        let index = if value < 0 { length + value } else { value };
        index.clamp(0, length) as usize
    };
    Some(match name {
        "size" => Ok(Variant::Int(values.len() as i64)),
        "is_empty" => Ok(Variant::Bool(values.is_empty())),
        "has" => match needle() {
            Some(target) => Ok(Variant::Bool(values.contains(&target))),
            None => Ok(Variant::Bool(false)),
        },
        "count" => match needle() {
            Some(target) => Ok(Variant::Int(
                values.iter().filter(|v| **v == target).count() as i64,
            )),
            None => Ok(Variant::Int(0)),
        },
        "find" => match needle() {
            Some(target) => Ok(Variant::Int(
                values
                    .iter()
                    .position(|v| *v == target)
                    .map(|i| i as i64)
                    .unwrap_or(-1),
            )),
            None => Ok(Variant::Int(-1)),
        },
        "rfind" => match needle() {
            Some(target) => Ok(Variant::Int(
                values
                    .iter()
                    .rposition(|v| *v == target)
                    .map(|i| i as i64)
                    .unwrap_or(-1),
            )),
            None => Ok(Variant::Int(-1)),
        },
        "slice" => {
            let begin = offset(args.first().map(|v| v.as_int()).unwrap_or(0), values.len());
            let end = offset(
                args.get(1)
                    .map(|v| v.as_int())
                    .unwrap_or(values.len() as i64),
                values.len(),
            );
            let end = end.max(begin);
            Ok(rebuild(values[begin..end].to_vec()))
        }
        "duplicate" => Ok(rebuild(values.to_vec())),
        "reverse" => {
            let mut reversed = values.to_vec();
            reversed.reverse();
            Ok(rebuild(reversed))
        }
        "to_array" => Ok(Variant::Array(Array::from_vec(
            values.iter().map(to_variant).collect(),
        ))),
        _ => return None,
    })
}

fn pop(stack: &mut Vec<Variant>) -> Result<Variant, String> {
    stack.pop().ok_or_else(|| "Stack underflow.".to_string())
}

fn pop_args(stack: &mut Vec<Variant>, count: u16) -> Result<Vec<Variant>, String> {
    let mut args = vec![Variant::Nil; count as usize];
    for index in (0..count as usize).rev() {
        args[index] = pop(stack)?;
    }
    Ok(args)
}

fn binary_operator(op: &Op) -> Option<VariantOperator> {
    Some(match op {
        Op::Add => VariantOperator::Add,
        Op::Sub => VariantOperator::Subtract,
        Op::Mul => VariantOperator::Multiply,
        Op::Div => VariantOperator::Divide,
        Op::Mod => VariantOperator::Module,
        Op::Pow => VariantOperator::Power,
        Op::BitAnd => VariantOperator::BitAnd,
        Op::BitOr => VariantOperator::BitOr,
        Op::BitXor => VariantOperator::BitXor,
        Op::Shl => VariantOperator::ShiftLeft,
        Op::Shr => VariantOperator::ShiftRight,
        Op::Eq => VariantOperator::Equal,
        Op::Ne => VariantOperator::NotEqual,
        Op::Lt => VariantOperator::Less,
        Op::Le => VariantOperator::LessEqual,
        Op::Gt => VariantOperator::Greater,
        Op::Ge => VariantOperator::GreaterEqual,
        Op::In => VariantOperator::In,
        _ => return None,
    })
}

fn invalid_member(base: &Variant, name: &str) -> Result<Variant, String> {
    Err(format!(
        "Invalid get index '{name}' (on base: '{}').",
        base.type_name()
    ))
}

fn less(a: &Variant, b: &Variant) -> Result<bool, String> {
    match evaluate(VariantOperator::Less, a, b)? {
        Variant::Bool(value) => Ok(value),
        _ => Err("Comparison did not produce a boolean.".to_string()),
    }
}

fn to_int(value: &Variant) -> Result<i64, String> {
    match value {
        Variant::Int(value) => Ok(*value),
        Variant::Float(value) => Ok(*value as i64),
        Variant::Bool(value) => Ok(*value as i64),
        Variant::String(text) => Ok(text.as_str().trim().parse::<i64>().unwrap_or(0)),
        Variant::Nil => Ok(0),
        other => Err(format!("Cannot convert '{}' to int.", other.type_name())),
    }
}

fn to_float(value: &Variant) -> Result<f64, String> {
    match value {
        Variant::Int(value) => Ok(*value as f64),
        Variant::Float(value) => Ok(*value),
        Variant::Bool(value) => Ok(*value as i64 as f64),
        Variant::String(text) => Ok(text.as_str().trim().parse::<f64>().unwrap_or(0.0)),
        Variant::Nil => Ok(0.0),
        other => Err(format!("Cannot convert '{}' to float.", other.type_name())),
    }
}

fn to_string(value: &Variant) -> Result<String, String> {
    Ok(match value {
        Variant::String(text) => text.as_str().to_string(),
        Variant::StringName(text) => text.as_str().to_string(),
        other => gd_string(other),
    })
}

fn to_vector2(value: &Variant) -> Result<Vector2, String> {
    match value {
        Variant::Vector2(vector) => Ok(*vector),
        other => Err(format!("Expected Vector2, got '{}'.", other.type_name())),
    }
}

fn to_vector3(value: &Variant) -> Result<Vector3, String> {
    match value {
        Variant::Vector3(vector) => Ok(*vector),
        other => Err(format!("Expected Vector3, got '{}'.", other.type_name())),
    }
}

/// Godot's `str()` formatting: floats drop a trailing `.0`, null prints `null`.
pub fn gd_string(value: &Variant) -> String {
    match value {
        Variant::Nil => "null".to_string(),
        Variant::Bool(value) => value.to_string(),
        Variant::Int(value) => value.to_string(),
        Variant::Float(value) => gd_float(*value),
        Variant::String(text) => text.as_str().to_string(),
        Variant::StringName(text) => text.as_str().to_string(),
        Variant::Array(array) => {
            let parts: Vec<String> = array.to_vec().iter().map(gd_string).collect();
            format!("[{}]", parts.join(", "))
        }
        Variant::Dictionary(dictionary) => {
            let parts: Vec<String> = dictionary
                .entries()
                .iter()
                .map(|(key, value)| format!("{}: {}", gd_string(key), gd_string(value)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        Variant::PackedStringArray(array) => {
            let parts: Vec<String> = array
                .0
                .iter()
                .map(|part| format!("\"{}\"", part.as_str()))
                .collect();
            format!("[{}]", parts.join(", "))
        }
        other => other.to_string(),
    }
}

fn gd_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    if value == value.trunc() && value.abs() < 1e16 {
        return format!("{}", value as i64);
    }
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn type_matches(value: &Variant, name: &str) -> bool {
    if value.type_name() == name {
        return true;
    }
    match name {
        "int" => matches!(value, Variant::Int(_)),
        "float" => matches!(value, Variant::Float(_)),
        "bool" => matches!(value, Variant::Bool(_)),
        "Node" | "Object" | "Resource" => matches!(value, Variant::Object(_)),
        _ => false,
    }
}

fn iter_items(value: &Variant) -> Result<Vec<Variant>, String> {
    Ok(match value {
        Variant::Array(array) => array.to_vec(),
        Variant::String(text) => text
            .as_str()
            .chars()
            .map(|character| Variant::String(GString::from_utf8(&character.to_string())))
            .collect(),
        Variant::Dictionary(dictionary) => dictionary.keys(),
        Variant::PackedStringArray(array) => array
            .0
            .iter()
            .map(|part| Variant::String(part.clone()))
            .collect(),
        Variant::PackedByteArray(array) => array
            .0
            .iter()
            .map(|value| Variant::Int(*value as i64))
            .collect(),
        Variant::PackedInt32Array(array) => array
            .0
            .iter()
            .map(|value| Variant::Int(*value as i64))
            .collect(),
        Variant::PackedInt64Array(array) => {
            array.0.iter().map(|value| Variant::Int(*value)).collect()
        }
        Variant::PackedFloat32Array(array) => array
            .0
            .iter()
            .map(|value| Variant::Float(*value as f64))
            .collect(),
        Variant::PackedFloat64Array(array) => {
            array.0.iter().map(|value| Variant::Float(*value)).collect()
        }
        other => {
            return Err(format!(
                "Cannot iterate over value of type '{}'.",
                other.type_name()
            ))
        }
    })
}

fn index_get(base: &Variant, index: &Variant) -> Result<Variant, String> {
    match (base, index) {
        (Variant::Array(array), Variant::Int(raw)) => {
            let length = array.size() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            Ok(array.get(position as usize).unwrap_or(Variant::Nil))
        }
        (Variant::String(text), Variant::Int(raw)) => {
            let chars: Vec<char> = text.as_str().chars().collect();
            let length = chars.len() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            Ok(Variant::String(GString::from_utf8(
                &chars[position as usize].to_string(),
            )))
        }
        (Variant::Dictionary(dictionary), key) => Ok(dictionary.get(key).unwrap_or(Variant::Nil)),
        (Variant::PackedStringArray(array), Variant::Int(raw)) => {
            let length = array.0.len() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            Ok(Variant::String(array.0[position as usize].clone()))
        }
        (Variant::PackedInt32Array(array), Variant::Int(raw)) => {
            let length = array.0.len() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            Ok(Variant::Int(array.0[position as usize] as i64))
        }
        (Variant::PackedInt64Array(array), Variant::Int(raw)) => {
            let length = array.0.len() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            Ok(Variant::Int(array.0[position as usize]))
        }
        (Variant::PackedFloat64Array(array), Variant::Int(raw)) => {
            let length = array.0.len() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            Ok(Variant::Float(array.0[position as usize]))
        }
        (Variant::PackedFloat32Array(array), Variant::Int(raw)) => {
            let length = array.0.len() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            Ok(Variant::Float(array.0[position as usize] as f64))
        }
        (Variant::Vector2(value), Variant::Int(raw)) => match raw {
            0 => Ok(Variant::Float(value.x as f64)),
            1 => Ok(Variant::Float(value.y as f64)),
            _ => Err(format!(
                "Index p_index = {raw} is out of bounds (size = 2)."
            )),
        },
        (Variant::Vector3(value), Variant::Int(raw)) => match raw {
            0 => Ok(Variant::Float(value.x as f64)),
            1 => Ok(Variant::Float(value.y as f64)),
            2 => Ok(Variant::Float(value.z as f64)),
            _ => Err(format!(
                "Index p_index = {raw} is out of bounds (size = 3)."
            )),
        },
        _ => Err(format!(
            "Invalid index of type '{}' on base '{}'.",
            index.type_name(),
            base.type_name()
        )),
    }
}

fn index_set(base: &Variant, index: &Variant, value: Variant) -> Result<(), String> {
    match (base, index) {
        (Variant::Array(array), Variant::Int(raw)) => {
            let length = array.size() as i64;
            let position = if *raw < 0 { length + raw } else { *raw };
            if position < 0 || position >= length {
                return Err(format!(
                    "Index p_index = {raw} is out of bounds (size = {length})."
                ));
            }
            array.set(position as usize, value);
            Ok(())
        }
        (Variant::Dictionary(dictionary), key) => {
            dictionary.insert(key.clone(), value);
            Ok(())
        }
        _ => Err(format!(
            "Invalid set index of type '{}' on base '{}'.",
            index.type_name(),
            base.type_name()
        )),
    }
}

#[cfg(test)]
#[path = "vm_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "await_tests.rs"]
mod await_tests;
