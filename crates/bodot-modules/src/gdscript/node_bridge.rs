//! Runs GDScript on real engine objects: scripts attached to nodes keep their
//! own instance state, read and write native properties and methods, and get
//! their `_enter_tree`/`_ready`/`_process`/`_physics_process` callbacks.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use bodot_core::variant::Variant;
use bodot_scene::{NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE, NOTIFICATION_READY};

use super::bytecode::CompiledScript;
use super::vm::{find_in_chain, Instance, Outcome, Vm, NEXT_OBJECT_ID};

impl Vm {
    /// Attaches `script` to a native object (usually a `Node`).
    ///
    /// Member initializers and `_init` run immediately; lifecycle callbacks run
    /// when [`Vm::notification`] or [`Vm::process`] is called.
    pub fn attach_script(
        &mut self,
        node: &ObjectHandle,
        script: Arc<CompiledScript>,
    ) -> Result<(), String> {
        let native_id = node
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        let chain = self.script_chain(script)?;
        if let Some(previous) = self.node_instances.remove(&native_id) {
            self.objects.remove(&previous);
        }
        let id = self.insert_instance(&chain, Some(node.clone()), Some(native_id));
        self.node_instances.insert(native_id, id);
        for (index, script) in chain.iter().enumerate().rev() {
            if let Some(init) = script.init.clone() {
                self.exec(id, index, &init, Vec::new())?;
            }
        }
        if let Some((index, constructor)) = find_in_chain(&chain, "_init") {
            let constructor = constructor.clone();
            self.exec(id, index, &constructor, Vec::new())?;
        }
        Ok(())
    }

    /// The native base class of a script chain (`extends Node`, ...), if any.
    pub fn native_base_class(&mut self, script: Arc<CompiledScript>) -> Option<String> {
        let chain = self.script_chain(script).ok()?;
        let base = chain.last()?.extends.clone()?;
        if super::native_classes::is_native_class(&base) {
            Some(base)
        } else {
            None
        }
    }

    /// Instantiates `script` on a real node of its native base class, falling
    /// back to a script-only instance when the chain has no native base.
    pub fn instantiate_on_node(
        &mut self,
        script: Arc<CompiledScript>,
        name: &str,
    ) -> Result<Variant, String> {
        let Some(class) = self.native_base_class(script.clone()) else {
            return self.instantiate(script);
        };
        let node = bodot_scene::make_node(&class, name)
            .map_err(|err| format!("cannot create '{class}': {err:?}"))?;
        self.attach_script(&node, script)?;
        let id = node
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        Ok(Variant::Object(id))
    }

    /// Removes the script attached to `node`, if any.
    pub fn detach_script(&mut self, node: &ObjectHandle) -> bool {
        let native_id = node
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        match self.node_instances.remove(&native_id) {
            Some(id) => {
                self.objects.remove(&id);
                true
            }
            None => false,
        }
    }

    /// The VM instance id backing `node`'s attached script.
    pub fn script_object_id(&mut self, node: &ObjectHandle) -> Option<u64> {
        let native_id = node
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        self.node_instances.get(&native_id).copied()
    }

    pub fn has_script(&mut self, node: &ObjectHandle) -> bool {
        self.script_object_id(node).is_some()
    }

    /// Dispatches a node notification (`NOTIFICATION_ENTER_TREE`, `_EXIT_TREE`,
    /// `_READY`) to the attached script. Returns whether a callback ran.
    pub fn notification(&mut self, node: &ObjectHandle, what: i32) -> Result<bool, String> {
        let name = match what {
            NOTIFICATION_ENTER_TREE => "_enter_tree",
            NOTIFICATION_EXIT_TREE => "_exit_tree",
            NOTIFICATION_READY => "_ready",
            _ => return Ok(false),
        };
        let Some(id) = self.script_object_id(node) else {
            return Ok(false);
        };
        if what == NOTIFICATION_READY {
            if let Some(instance) = self.objects.get_mut(&id) {
                instance.ready_sent = true;
            }
        }
        self.call_lifecycle(id, name, Vec::new())
    }

    /// Calls `_process(delta)` on the attached script.
    pub fn process(&mut self, node: &ObjectHandle, delta: f64) -> Result<bool, String> {
        let Some(id) = self.script_object_id(node) else {
            return Ok(false);
        };
        self.call_lifecycle(id, "_process", vec![Variant::Float(delta)])
    }

    /// Calls `_physics_process(delta)` on the attached script.
    pub fn physics_process(&mut self, node: &ObjectHandle, delta: f64) -> Result<bool, String> {
        let Some(id) = self.script_object_id(node) else {
            return Ok(false);
        };
        self.call_lifecycle(id, "_physics_process", vec![Variant::Float(delta)])
    }

    fn insert_instance(
        &mut self,
        chain: &[Arc<CompiledScript>],
        object: Option<ObjectHandle>,
        native_id: Option<u64>,
    ) -> u64 {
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
                scripts: chain.to_vec(),
                members,
                object,
                native_id,
                ready_sent: false,
            },
        );
        id
    }

    fn call_lifecycle(&mut self, id: u64, name: &str, args: Vec<Variant>) -> Result<bool, String> {
        let scripts = match self.objects.get(&id) {
            Some(instance) => instance.scripts.clone(),
            None => return Ok(false),
        };
        match find_in_chain(&scripts, name) {
            Some((index, function)) => {
                let function = function.clone();
                self.exec(id, index, &function, args)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

impl Vm {
    /// Attaches the `GDScript` resource stored on `node` through `Object.script`.
    ///
    /// Returns whether a script was attached. Sources are compiled once per path.
    pub fn attach_script_object(&mut self, node: &ObjectHandle) -> Result<bool, String> {
        let script = node.lock().unwrap_or_else(|e| e.into_inner()).get_script();
        let Some(script) = script else {
            return Ok(false);
        };
        let Some(state) = crate::gdscript::script_resource::gdscript_state(&script) else {
            return Ok(false);
        };
        let cache_key = (!state.path.is_empty()).then(|| state.path.clone());
        let compiled = match cache_key
            .as_ref()
            .and_then(|key| self.script_cache.get(key))
        {
            Some(compiled) => compiled.clone(),
            None => {
                let (parsed, errors) = crate::gdscript::parser::parse(&state.source);
                if !errors.is_empty() {
                    return Err(format!(
                        "GDScript '{}' has {} parse error(s): {}",
                        state.path,
                        errors.len(),
                        errors[0]
                    ));
                }
                let compiled = Arc::new(crate::gdscript::compiler::compile(&parsed).map_err(
                    |errors| {
                        format!(
                            "GDScript '{}' has {} compile error(s): {}",
                            state.path,
                            errors.len(),
                            errors[0]
                        )
                    },
                )?);
                if let Some(key) = cache_key {
                    self.script_cache.insert(key, compiled.clone());
                }
                compiled
            }
        };
        self.attach_script(node, compiled)?;
        Ok(true)
    }

    /// Attaches the script of every node in the subtree rooted at `root`.
    pub fn attach_tree_scripts(&mut self, root: &ObjectHandle) -> Result<usize, String> {
        let mut stack = vec![root.clone()];
        let mut attached = 0;
        while let Some(handle) = stack.pop() {
            if self.attach_script_object(&handle)? {
                attached += 1;
            }
            let children = handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .node()
                .map(|node| node.children.clone())
                .unwrap_or_default();
            for child in children {
                if let Some(child) =
                    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(child))
                {
                    stack.push(child);
                }
            }
        }
        Ok(attached)
    }

    /// Dispatches `_ready` to every attached script that has not had it yet.
    ///
    /// Children are attached after their parents, so descending ids give the
    /// children-first order Godot uses.
    pub fn ready_all(&mut self) -> Result<usize, String> {
        let mut ids: Vec<u64> = self
            .objects
            .iter()
            .filter(|(_, instance)| instance.native_id.is_some() && !instance.ready_sent)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        let mut count = 0;
        for id in ids {
            if let Some(instance) = self.objects.get_mut(&id) {
                instance.ready_sent = true;
            }
            if self.call_lifecycle(id, "_ready", Vec::new())? {
                count += 1;
            }
        }
        Ok(count)
    }

    /// Calls `_process(delta)` on every attached script that defines it.
    pub fn process_all(&mut self, delta: f64) -> Result<usize, String> {
        self.call_all("_process", delta)
    }

    /// Calls `_physics_process(delta)` on every attached script that defines it.
    pub fn physics_process_all(&mut self, delta: f64) -> Result<usize, String> {
        self.call_all("_physics_process", delta)
    }

    /// Calls a lifecycle method and returns its value, or `None` when no
    /// attached script defines it.
    fn call_lifecycle_value(
        &mut self,
        id: u64,
        name: &str,
        args: Vec<Variant>,
    ) -> Result<Option<Variant>, String> {
        let scripts = match self.objects.get(&id) {
            Some(instance) => instance.scripts.clone(),
            None => return Ok(None),
        };
        match find_in_chain(&scripts, name) {
            Some((index, function)) => {
                let function = function.clone();
                Ok(Some(match self.exec(id, index, &function, args)? {
                    Outcome::Value(value) => value,
                    Outcome::Suspended(coroutine) => Variant::Object(coroutine),
                }))
            }
            None => Ok(None),
        }
    }

    /// Attaches the project's `application/run/main_loop_type` script (a `.gd`
    /// path or a `class_name`) to the scene tree object.
    pub fn attach_main_loop_script(
        &mut self,
        tree: &ObjectHandle,
        reference: &str,
    ) -> Result<bool, String> {
        if matches!(reference, "" | "SceneTree" | "MainLoop") {
            return Ok(false);
        }
        let path = self.resolve_path(reference)?;
        let source = std::fs::read_to_string(&path)
            .map_err(|err| format!("Cannot load main loop script '{reference}': {err}"))?;
        let script =
            crate::gdscript::script_resource::new_gdscript(&source, &path.to_string_lossy())
                .map_err(|err| format!("Cannot load main loop script '{reference}': {err}"))?;
        let script_id = script
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        tree.lock()
            .unwrap_or_else(|e| e.into_inner())
            .set("script", Variant::Object(script_id));
        Ok(true)
    }

    /// `MainLoop._process(delta)`: a script on the scene tree object can drive the
    /// loop. Returns `Some(quit)` when the script defines `_process` and its return
    /// value decides whether the loop stops.
    pub fn main_loop_process(
        &mut self,
        tree: &ObjectHandle,
        delta: f64,
    ) -> Result<Option<bool>, String> {
        let script = tree.lock().unwrap_or_else(|e| e.into_inner()).get_script();
        if script.is_none() {
            return Ok(None);
        }
        if !self.has_script(tree) {
            self.attach_script_object(tree)?;
        }
        let native_id = tree
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        let Some(id) = self.node_instances.get(&native_id).copied() else {
            return Ok(None);
        };
        match self.call_lifecycle_value(id, "_process", vec![Variant::Float(delta)])? {
            Some(value) => Ok(Some(value.as_bool())),
            None => Ok(None),
        }
    }

    fn call_all(&mut self, name: &str, delta: f64) -> Result<usize, String> {
        let physics = name == "_physics_process";
        let mut ids: Vec<u64> = self
            .objects
            .iter()
            .filter(|(_, instance)| {
                instance.native_id.is_some() && find_in_chain(&instance.scripts, name).is_some()
            })
            .filter(|(_, instance)| {
                instance
                    .native_id
                    .and_then(|id| ObjectDb::get(ObjectId::from_raw(id)).map(|handle| (id, handle)))
                    .map(|(native_id, handle)| {
                        let enabled = {
                            let object = handle.lock().unwrap_or_else(|e| e.into_inner());
                            match object.node() {
                                // A node only ticks while it is in a tree whose
                                // process mode and pause state let it.
                                Some(node) if physics => !node.physics_process_disabled,
                                Some(node) => !node.process_disabled,
                                // Non-node scripts (SceneTree, RefCounted) are
                                // never gated by node state.
                                None => return true,
                            }
                        };
                        enabled && bodot_scene::scene_tree::can_process_id(native_id)
                    })
                    .unwrap_or(false)
            })
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        let mut count = 0;
        for id in ids {
            if self.call_lifecycle(id, name, vec![Variant::Float(delta)])? {
                count += 1;
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
#[path = "node_bridge_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "scene_loop_tests.rs"]
mod scene_loop_tests;
