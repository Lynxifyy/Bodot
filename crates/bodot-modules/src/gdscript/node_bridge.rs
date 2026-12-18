//! Runs GDScript on real engine objects: scripts attached to nodes keep their
//! own instance state, read and write native properties and methods, and get
//! their `_enter_tree`/`_ready`/`_process`/`_physics_process` callbacks.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use bodot_core::object::ObjectHandle;
use bodot_core::variant::Variant;
use bodot_scene::{NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE, NOTIFICATION_READY};

use super::bytecode::CompiledScript;
use super::vm::{find_in_chain, Instance, Vm, NEXT_OBJECT_ID};

impl Vm {
    /// Attaches `script` to a native object (usually a `Node`).
    ///
    /// Member initializers and `_init` run immediately; lifecycle callbacks run
    /// when [`Vm::notification`] or [`Vm::process`] is called.
    pub fn attach_script(
        &mut self,
        node: &ObjectHandle,
        script: Rc<CompiledScript>,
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
    pub fn native_base_class(&mut self, script: Rc<CompiledScript>) -> Option<String> {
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
        script: Rc<CompiledScript>,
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
        chain: &[Rc<CompiledScript>],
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
            },
        );
        id
    }

    fn call_lifecycle(
        &mut self,
        id: u64,
        name: &str,
        args: Vec<Variant>,
    ) -> Result<bool, String> {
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

#[cfg(test)]
#[path = "node_bridge_tests.rs"]
mod tests;
