//! `Object`, `RefCounted`, `ObjectID` and `ClassDB`, mirroring
//! `core/object/object.h`, `core/object/ref_counted.h` and
//! `core/object/class_db.h`.

use crate::error::{Error, Result};
use crate::rid::RidAllocator;
use crate::string_name::StringName;
use crate::variant::{Callable, Dictionary, Signal, Variant};
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};

/// `Object::Notification` constants shared by every object.
pub mod notification {
    pub const POSTINITIALIZE: i32 = 0;
    pub const PREDELETE: i32 = 1;
    pub const EXTENSION_RELOADED: i32 = 2;
}

/// Connection flags (`Object::ConnectFlags`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConnectFlags(pub u32);

impl ConnectFlags {
    pub const DEFERRED: u32 = 1;
    pub const PERSIST: u32 = 2;
    pub const ONE_SHOT: u32 = 4;
    pub const REFERENCE_COUNTED: u32 = 8;
    pub const INHERITED: u32 = 16;

    pub const fn new() -> Self {
        Self(0)
    }

    pub fn with(self, flag: u32) -> Self {
        Self(self.0 | flag)
    }

    pub fn has(self, flag: u32) -> bool {
        self.0 & flag != 0
    }
}

/// `PROPERTY_USAGE_*` bits used by the inspector and serialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropertyUsage(pub u32);

impl PropertyUsage {
    pub const NONE: u32 = 0;
    pub const STORAGE: u32 = 2;
    pub const EDITOR: u32 = 4;
    pub const INTERNAL: u32 = 8;
    pub const CHECKABLE: u32 = 16;
    pub const CHECKED: u32 = 32;
    pub const GROUP: u32 = 64;
    pub const CATEGORY: u32 = 128;
    pub const SUBGROUP: u32 = 256;
    pub const CLASS_IS_BITFIELD: u32 = 512;
    pub const NO_INSTANCE_STATE: u32 = 1024;
    pub const RESTART_IF_CHANGED: u32 = 2048;
    pub const SCRIPT_VARIABLE: u32 = 4096;
    pub const STORE_IF_NULL: u32 = 8192;
    pub const UPDATE_ALL_IF_MODIFIED: u32 = 16384;
    pub const READ_ONLY: u32 = 32768;
    pub const DEFAULT: u32 = Self::STORAGE | Self::EDITOR;

    pub const fn new(bits: u32) -> Self {
        Self(bits)
    }

    pub fn has(self, bit: u32) -> bool {
        self.0 & bit != 0
    }
}

impl Default for PropertyUsage {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

/// `METHOD_FLAG_*` bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MethodFlags(pub u32);

impl MethodFlags {
    pub const NORMAL: u32 = 1;
    pub const EDITOR: u32 = 2;
    pub const CONST: u32 = 4;
    pub const VIRTUAL: u32 = 8;
    pub const VARARG: u32 = 16;
    pub const STATIC: u32 = 32;
    pub const OBJECT_CORE: u32 = 64;
    pub const VIRTUAL_REQUIRED: u32 = 128;

    pub fn has(self, bit: u32) -> bool {
        self.0 & bit != 0
    }
}

/// A reflected method argument or return value.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyInfo {
    pub name: StringName,
    pub type_: crate::variant::VariantType,
    pub class_name: StringName,
    pub hint: u32,
    pub hint_string: String,
    pub usage: PropertyUsage,
}

impl PropertyInfo {
    pub fn new(name: &str, type_: crate::variant::VariantType) -> Self {
        Self {
            name: StringName::new(name),
            type_,
            class_name: StringName::new(""),
            hint: 0,
            hint_string: String::new(),
            usage: PropertyUsage::default(),
        }
    }
}

pub type MethodFn = fn(&mut Object, &[Variant]) -> std::result::Result<Variant, String>;
/// A handler shared by several methods that needs the invoked name (builtin
/// types dispatch 100+ methods through one table).
pub type NamedMethodFn =
    fn(&mut Object, &str, &[Variant]) -> std::result::Result<Variant, String>;
pub type GetterFn = fn(&Object) -> Variant;
pub type SetterFn = fn(&mut Object, Variant);
pub type NotificationFn = fn(&mut Object, i32);
pub type CtorFn = fn() -> Box<dyn Any + Send + Sync>;

/// A registered method.
#[derive(Clone)]
pub struct MethodInfo {
    pub name: StringName,
    pub flags: MethodFlags,
    pub args: Vec<PropertyInfo>,
    pub return_info: PropertyInfo,
    /// Values for trailing optional arguments (`default_arguments` upstream).
    pub defaults: Vec<Variant>,
    pub call: MethodFn,
    /// Set for table-dispatched methods; takes precedence over `call`.
    pub named_call: Option<NamedMethodFn>,
}

impl MethodInfo {
    pub fn invoke(
        &self,
        object: &mut Object,
        args: &[Variant],
    ) -> std::result::Result<Variant, String> {
        match self.named_call {
            Some(handler) => handler(object, self.name.as_str(), args),
            None => (self.call)(object, args),
        }
    }
}

/// A registered property.
#[derive(Clone)]
pub struct PropertyDef {
    pub info: PropertyInfo,
    pub getter: Option<GetterFn>,
    pub setter: Option<SetterFn>,
    pub default: Option<Variant>,
}

/// A registered signal.
#[derive(Clone, Debug, PartialEq)]
pub struct SignalInfo {
    pub name: StringName,
    pub args: Vec<PropertyInfo>,
}

/// One class's metadata (`ClassDB::ClassInfo`).
#[derive(Clone)]
pub struct ClassInfo {
    pub name: StringName,
    pub parent: Option<StringName>,
    pub methods: Vec<MethodInfo>,
    pub properties: Vec<PropertyDef>,
    /// Properties whose getter needs the property name (engine singletons).
    pub named_properties: Vec<NamedProperty>,
    pub signals: Vec<SignalInfo>,
    pub constants: Vec<(StringName, i64)>,
    pub ctor: Option<CtorFn>,
    pub notification: Option<NotificationFn>,
    pub is_refcounted: bool,
    pub is_instantiable: bool,
    pub is_abstract: bool,
}

impl ClassInfo {
    pub fn new(name: &str, parent: Option<&str>) -> Self {
        Self {
            name: StringName::new(name),
            parent: parent.map(StringName::new),
            methods: Vec::new(),
            properties: Vec::new(),
            named_properties: Vec::new(),
            signals: Vec::new(),
            constants: Vec::new(),
            ctor: None,
            notification: None,
            is_refcounted: false,
            is_instantiable: true,
            is_abstract: false,
        }
    }

    pub fn constructor(mut self, ctor: CtorFn) -> Self {
        self.ctor = Some(ctor);
        self
    }

    /// Registers a property whose getter receives the property name; used for
    /// tables such as the `@GlobalScope` engine singletons.
    pub fn named_property(
        mut self,
        name: &str,
        type_: crate::variant::VariantType,
        getter: NamedGetterFn,
    ) -> Self {
        self.properties.push(PropertyDef {
            info: PropertyInfo::new(name, type_),
            getter: None,
            setter: None,
            default: None,
        });
        self.named_properties.push(NamedProperty {
            name: StringName::new(name),
            getter,
        });
        self
    }

    pub fn refcounted(mut self, value: bool) -> Self {
        self.is_refcounted = value;
        self
    }

    pub fn abstract_class(mut self) -> Self {
        self.is_abstract = true;
        self.is_instantiable = false;
        self
    }

    pub fn notification_handler(mut self, f: NotificationFn) -> Self {
        self.notification = Some(f);
        self
    }

    pub fn method(mut self, method: MethodInfo) -> Self {
        self.methods.push(method);
        self
    }

    pub fn property(mut self, property: PropertyDef) -> Self {
        self.properties.push(property);
        self
    }

    pub fn signal(mut self, signal: SignalInfo) -> Self {
        self.signals.push(signal);
        self
    }

    pub fn constant(mut self, name: &str, value: i64) -> Self {
        self.constants.push((StringName::new(name), value));
        self
    }
}

/// Convenience builders for method/property/signal definitions.
/// Declares a method with trailing optional arguments.
pub fn method_with_defaults(
    name: &str,
    args: &[(&str, crate::variant::VariantType)],
    defaults: &[Variant],
    return_type: crate::variant::VariantType,
    call: MethodFn,
) -> MethodInfo {
    let mut info = method(name, args, return_type, call);
    info.defaults = defaults.to_vec();
    info
}

pub fn method(name: &str, args: &[(&str, crate::variant::VariantType)], return_type: crate::variant::VariantType, call: MethodFn) -> MethodInfo {
    MethodInfo {
        name: StringName::new(name),
        flags: MethodFlags(MethodFlags::NORMAL),
        args: args.iter().map(|(n, t)| PropertyInfo::new(n, *t)).collect(),
        return_info: PropertyInfo::new("", return_type),
        defaults: Vec::new(),
        call,
        named_call: None,
    }
}

/// A method dispatched through a shared name-aware handler, e.g. the `String`
/// builtin table. `call` is a placeholder: `invoke` prefers `named_call`.
pub fn named_method(
    name: &str,
    args: &[(&str, crate::variant::VariantType)],
    defaults: &[Variant],
    return_type: crate::variant::VariantType,
    flags: MethodFlags,
    handler: NamedMethodFn,
) -> MethodInfo {
    let mut info = method(name, args, return_type, unnamed_method);
    info.defaults = defaults.to_vec();
    info.flags = flags;
    info.named_call = Some(handler);
    info
}

fn unnamed_method(
    _object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Err("internal error: named method invoked without a name".to_string())
}

/// Declares a vararg method (`METHOD_FLAG_VARARG`), whose callable arity is not
/// checked against `args`.
pub fn method_vararg(
    name: &str,
    args: &[(&str, crate::variant::VariantType)],
    return_type: crate::variant::VariantType,
    call: MethodFn,
) -> MethodInfo {
    let mut info = method(name, args, return_type, call);
    info.flags = MethodFlags(MethodFlags::NORMAL | MethodFlags::VARARG);
    info
}

pub fn property(name: &str, type_: crate::variant::VariantType, getter: GetterFn, setter: SetterFn) -> PropertyDef {
    PropertyDef {
        info: PropertyInfo::new(name, type_),
        getter: Some(getter),
        setter: Some(setter),
        default: None,
    }
}

pub fn signal(name: &str, args: &[(&str, crate::variant::VariantType)]) -> SignalInfo {
    SignalInfo {
        name: StringName::new(name),
        args: args.iter().map(|(n, t)| PropertyInfo::new(n, *t)).collect(),
    }
}

/// The global class registry (`ClassDB`).
pub struct ClassDb {
    classes: RwLock<HashMap<StringName, ClassInfo>>,
}

/// A property getter that needs the property name (tables of engine singletons).
pub type NamedGetterFn = fn(&Object, &str) -> Variant;

#[derive(Clone, Copy)]
pub struct NamedProperty {
    pub name: StringName,
    pub getter: NamedGetterFn,
}

impl ClassDb {
    fn new() -> Self {
        Self {
            classes: RwLock::new(HashMap::new()),
        }
    }

    pub fn register(&self, info: ClassInfo) -> Result<()> {
        let mut classes = self.classes.write().unwrap_or_else(|e| e.into_inner());
        if let Some(parent) = info.parent {
            if !classes.contains_key(&parent) {
                return Err(Error::InvalidParameter);
            }
        }
        classes.insert(info.name, info);
        Ok(())
    }

    /// Every registered class name, for `ClassDB.get_class_list`.
    pub fn class_names(&self) -> Vec<StringName> {
        self.classes
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .keys()
            .cloned()
            .collect()
    }

    pub fn class_exists(&self, class: &str) -> bool {
        let classes = self.classes.read().unwrap_or_else(|e| e.into_inner());
        classes.contains_key(&StringName::new(class))
    }

    pub fn get_class(&self, class: &str) -> Option<ClassInfo> {
        let classes = self.classes.read().unwrap_or_else(|e| e.into_inner());
        classes.get(&StringName::new(class)).cloned()
    }

    /// Sets the usage flags of a registered property.
    pub fn set_property_usage(&self, class: &str, property: &str, usage: u32) -> bool {
        let mut classes = self.classes.write().unwrap_or_else(|e| e.into_inner());
        let Some(info) = classes.get_mut(&StringName::new(class)) else {
            return false;
        };
        let Some(prop) = info
            .properties
            .iter_mut()
            .find(|p| p.info.name.as_str() == property)
        else {
            return false;
        };
        prop.info.usage = PropertyUsage::new(usage);
        true
    }

    pub fn get_parent_class(&self, class: &str) -> Option<StringName> {
        self.get_class(class).and_then(|c| c.parent)
    }

    /// True when `class` is `inherits` or a descendant of it.
    pub fn is_parent_class(&self, class: &str, inherits: &str) -> bool {
        let mut current = Some(StringName::new(class));
        let target = StringName::new(inherits);
        while let Some(name) = current {
            if name == target {
                return true;
            }
            current = self.get_class(&name.to_string()).and_then(|c| c.parent);
        }
        false
    }

    /// Class chain from the root to `class`.
    pub fn class_chain(&self, class: &str) -> Vec<ClassInfo> {
        let mut chain = Vec::new();
        let mut current = Some(StringName::new(class));
        while let Some(name) = current {
            match self.get_class(&name.to_string()) {
                Some(info) => {
                    current = info.parent;
                    chain.push(info);
                }
                None => break,
            }
        }
        chain.reverse();
        chain
    }

    pub fn is_refcounted(&self, class: &str) -> bool {
        self.class_chain(class).iter().any(|c| c.is_refcounted)
    }

    pub fn can_instantiate(&self, class: &str) -> bool {
        self.get_class(class)
            .map(|c| c.is_instantiable && c.ctor.is_some())
            .unwrap_or(false)
    }

    /// Properties in Godot order: base classes first, derived last.
    pub fn get_property_list(&self, class: &str) -> Vec<PropertyInfo> {
        self.class_chain(class)
            .iter()
            .flat_map(|c| c.properties.iter().map(|p| p.info.clone()))
            .collect()
    }

    pub fn get_method_list(&self, class: &str) -> Vec<MethodInfo> {
        self.class_chain(class)
            .iter()
            .flat_map(|c| c.methods.iter().cloned())
            .collect()
    }

    pub fn get_signal_list(&self, class: &str) -> Vec<SignalInfo> {
        self.class_chain(class)
            .iter()
            .flat_map(|c| c.signals.iter().cloned())
            .collect()
    }

    pub fn get_integer_constant_list(&self, class: &str) -> Vec<(StringName, i64)> {
        self.class_chain(class)
            .iter()
            .flat_map(|c| c.constants.iter().cloned())
            .collect()
    }

    pub fn has_method(&self, class: &str, method: &str) -> bool {
        self.class_chain(class)
            .iter()
            .any(|c| c.methods.iter().any(|m| m.name == StringName::new(method)))
    }

    pub fn has_signal(&self, class: &str, signal: &str) -> bool {
        self.class_chain(class)
            .iter()
            .any(|c| c.signals.iter().any(|s| s.name == StringName::new(signal)))
    }

    pub fn has_property(&self, class: &str, property: &str) -> bool {
        self.class_chain(class)
            .iter()
            .any(|c| c.properties.iter().any(|p| p.info.name == StringName::new(property)))
    }

    /// Finds a name-aware property getter in the class chain.
    pub fn find_named_property(&self, class: &str, property: &str) -> Option<NamedGetterFn> {
        let chain = self.class_chain(class);
        let target = StringName::new(property);
        chain
            .iter()
            .rev()
            .find_map(|c| c.named_properties.iter().find(|p| p.name == target).map(|p| p.getter))
    }

    /// Finds a property definition in the class chain (derived wins).
    pub fn find_property(&self, class: &str, property: &str) -> Option<PropertyDef> {
        let chain = self.class_chain(class);
        let target = StringName::new(property);
        chain
            .iter()
            .rev()
            .find_map(|c| c.properties.iter().find(|p| p.info.name == target).cloned())
    }

    /// Resolves a property whose registered name contains an `{index}` slot
    /// (`point_{index}/position`, `item/{index}/mesh`) against a concrete name.
    pub fn find_indexed_property(&self, class: &str, property: &str) -> Option<PropertyDef> {
        let chain = self.class_chain(class);
        chain.iter().rev().find_map(|c| {
            c.properties
                .iter()
                .find(|p| matches_indexed_name(p.info.name.as_str(), property))
                .cloned()
        })
    }

    pub fn find_method(&self, class: &str, method: &str) -> Option<MethodInfo> {
        let chain = self.class_chain(class);
        let target = StringName::new(method);
        chain
            .iter()
            .rev()
            .find_map(|c| c.methods.iter().find(|m| m.name == target).cloned())
    }

    pub fn get_class_list(&self) -> Vec<StringName> {
        let classes = self.classes.read().unwrap_or_else(|e| e.into_inner());
        let mut list: Vec<StringName> = classes.keys().copied().collect();
        list.sort();
        list
    }

    /// Classes that directly or indirectly inherit `class`.
    pub fn get_inheriters_from_class(&self, class: &str) -> Vec<StringName> {
        let target = StringName::new(class);
        let mut out: Vec<StringName> = self
            .get_class_list()
            .into_iter()
            .filter(|c| *c != target && self.is_parent_class(&c.to_string(), class))
            .collect();
        out.sort();
        out
    }

    /// Instantiates a class, returning `None` for abstract/non-registered ones.
    pub fn instantiate(&self, class: &str) -> Option<ObjectHandle> {
        let info = self.get_class(class)?;
        if !info.is_instantiable {
            return None;
        }
        info.ctor?;
        // Every class in the chain contributes its own state object, so a `VBoxContainer`
        // carries `ControlState` *and* `BoxContainerState`. Upstream gets this from C++
        // inheritance; we get it by instantiating the chain base-first.
        let mut states = Vec::new();
        for base in self.class_chain(class) {
            if let Some(ctor) = base.ctor {
                states.push(ctor());
            }
        }
        Some(Object::create(info.name, states, info.is_refcounted))
    }

    pub fn notification_handler(&self, class: &str) -> Option<NotificationFn> {
        self.get_class(class).and_then(|c| c.notification)
    }

    pub fn constants_of(&self, class: &str) -> Vec<(StringName, i64)> {
        self.get_integer_constant_list(class)
    }
}

fn class_db_cell() -> &'static ClassDb {
    static DB: OnceLock<ClassDb> = OnceLock::new();
    DB.get_or_init(ClassDb::new)
}

pub fn class_db() -> &'static ClassDb {
    class_db_cell()
}

/// Registers a class in the global `ClassDB`.
/// True when `pattern` contains `{index}` and `name` matches it with digits in
/// the slot.
fn matches_indexed_name(pattern: &str, name: &str) -> bool {
    let Some(slot) = pattern.find("{index}") else {
        return false;
    };
    let (prefix, rest) = pattern.split_at(slot);
    let suffix = &rest["{index}".len()..];
    let Some(middle) = name
        .strip_prefix(prefix)
        .and_then(|tail| tail.strip_suffix(suffix))
    else {
        return false;
    };
    !middle.is_empty() && middle.bytes().all(|byte| byte.is_ascii_digit())
}

thread_local! {
    static CURRENT_INDEXED_PROPERTY: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The concrete name of the indexed property currently being resolved
/// (`point_3/position`), for getters and setters of `{index}` properties.
pub fn current_indexed_property() -> Option<String> {
    CURRENT_INDEXED_PROPERTY.with(|stack| stack.borrow().last().cloned())
}

/// The `{index}` number of the property currently being resolved, if any.
pub fn current_indexed_index() -> Option<i64> {
    let name = current_indexed_property()?;
    let start = name.find(|c: char| c.is_ascii_digit())?;
    let digits: String = name[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn with_indexed_property<T>(name: &str, action: impl FnOnce() -> T) -> T {
    CURRENT_INDEXED_PROPERTY.with(|stack| stack.borrow_mut().push(name.to_string()));
    let result = action();
    CURRENT_INDEXED_PROPERTY.with(|stack| {
        stack.borrow_mut().pop();
    });
    result
}

pub fn register_class(info: ClassInfo) -> Result<()> {
    class_db().register(info)
}

/// Registers `Object` and `RefCounted`, the roots of every class hierarchy.
/// Idempotent and safe to call from any thread.
pub fn init_object_classes() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        if !class_db().class_exists("Object") {
            class_db()
                .register(
                    ClassInfo::new("Object", None)
                        .constructor(|| Box::new(()))
                        .property(PropertyDef {
                            info: PropertyInfo::new("script", crate::variant::VariantType::Object),
                            getter: Some(get_script_property),
                            setter: Some(set_script_property),
                            default: Some(crate::variant::Variant::Nil),
                        }),
                )
                .ok();
        }
        if !class_db().class_exists("RefCounted") {
            class_db()
                .register(
                    ClassInfo::new("RefCounted", Some("Object"))
                        .constructor(|| Box::new(()))
                        .refcounted(true),
                )
                .ok();
        }
    });
}

/// An object instance id. `0` is invalid; the high 32 bits are a validator so
/// freed ids never alias a new object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(u64);

impl ObjectId {
    pub const fn invalid() -> Self {
        Self(0)
    }

    /// Wraps a raw 64-bit id (used by binary decoding).
    pub const fn from_raw(id: u64) -> Self {
        Self(id)
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    pub const fn get_id(self) -> u64 {
        self.0
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

fn object_id_allocator() -> &'static RidAllocator<()> {
    static ALLOC: OnceLock<RidAllocator<()>> = OnceLock::new();
    ALLOC.get_or_init(RidAllocator::new)
}

fn object_registry() -> &'static RwLock<HashMap<u64, ObjectHandle>> {
    static REGISTRY: OnceLock<RwLock<HashMap<u64, ObjectHandle>>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(HashMap::new()))
}

type DeferredCall = (ObjectId, StringName, Vec<Variant>);

fn deferred_queue() -> &'static Mutex<Vec<DeferredCall>> {
    static QUEUE: OnceLock<Mutex<Vec<DeferredCall>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

fn deletion_queue() -> &'static Mutex<Vec<ObjectId>> {
    static QUEUE: OnceLock<Mutex<Vec<ObjectId>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

/// A shared object handle (`Ref<Object>` / raw `Object *` in C++ terms).
pub type ObjectHandle = Arc<Mutex<Object>>;

/// Fields every `Node`-derived class shares (`scene/main/node.h`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeData {
    pub name: String,
    pub parent: Option<u64>,
    pub children: Vec<u64>,
    /// Child names, kept in sync with `children` so path lookups never need to
    /// lock a child while its own method is running.
    pub child_names: std::collections::HashMap<u64, String>,
    pub owner: Option<u64>,
    pub groups: Vec<StringName>,
    pub process_mode: i64,
    /// `Node.set_process(false)`; the VM skips `_process` while set.
    pub process_disabled: bool,
    /// `Node.set_physics_process(false)`; the VM skips `_physics_process`.
    pub physics_process_disabled: bool,
    pub scene_file_path: String,
    pub internal: bool,
    pub in_tree: bool,
    /// Set the first time the node enters a `SceneTree`. Standalone nodes (the
    /// `--run-script` harness) never get one and keep processing outside a tree.
    pub tree_entered: bool,
    pub ready_sent: bool,
}

impl NodeData {
    /// Finds a direct child id by the cached name. Callers that can afford to
    /// lock children should fall back to a scan when this misses.
    pub fn child_id(&self, name: &str) -> Option<u64> {
        self.children
            .iter()
            .copied()
            .find(|id| self.child_names.get(id).map(|n| n == name).unwrap_or(false))
    }
}

/// `Resource` state shared by every `Resource`-derived class
/// (`core/io/resource.h` fields that live on the base class).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResourceInfo {
    pub path: String,
    pub scene_unique_id: String,
    pub resource_name: String,
    pub local_to_scene: bool,
}

/// A `Object` instance.
pub struct Object {
    id: ObjectId,
    rid: crate::rid::Rid,
    class: StringName,
    states: Vec<Box<dyn Any + Send + Sync>>,
    /// Values for properties without native accessors and for dynamic props.
    props: Vec<(StringName, Variant)>,
    metadata: Vec<(StringName, Variant)>,
    script: Option<ObjectHandle>,
    ref_count: AtomicU32,
    refcounted: bool,
    queued_delete: bool,
    block_signals: u32,
    resource: ResourceInfo,
    is_resource: bool,
    node: Option<NodeData>,
}

impl Object {
    fn create(
        class: StringName,
        states: Vec<Box<dyn Any + Send + Sync>>,
        refcounted: bool,
    ) -> ObjectHandle {
        let rid = object_id_allocator().allocate(());
        let id = ObjectId(rid.get_id());
        let is_resource = class_db().is_parent_class(&class.to_string(), "Resource");
        let is_node = class_db().is_parent_class(&class.to_string(), "Node");
        let handle = Arc::new(Mutex::new(Self {
            id,
            rid,
            class,
            states,
            props: Vec::new(),
            metadata: Vec::new(),
            script: None,
            ref_count: AtomicU32::new(0),
            refcounted,
            queued_delete: false,
            block_signals: 0,
            resource: ResourceInfo::default(),
            is_resource,
            node: if is_node { Some(NodeData::default()) } else { None },
        }));
        object_registry()
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.0, handle.clone());
        handle
    }

    /// Creates an instance of `class` through `ClassDB`.
    pub fn new(class: &str) -> Option<ObjectHandle> {
        class_db().instantiate(class)
    }

    pub fn get_class(&self) -> StringName {
        self.class
    }

    pub fn get_class_name(&self) -> String {
        self.class.to_string()
    }

    pub fn get_instance_id(&self) -> ObjectId {
        self.id
    }

    pub fn is_class(&self, class: &str) -> bool {
        class_db().is_parent_class(&self.class.to_string(), class)
    }

    pub fn is_refcounted(&self) -> bool {
        self.refcounted
    }

    /// True when the class inherits `Resource`.
    pub fn is_resource(&self) -> bool {
        self.is_resource
    }

    /// True when the class inherits `Node`.
    pub fn is_node(&self) -> bool {
        self.node.is_some()
    }

    pub fn node(&self) -> Option<&NodeData> {
        self.node.as_ref()
    }

    pub fn node_mut(&mut self) -> Option<&mut NodeData> {
        self.node.as_mut()
    }

    pub fn resource(&self) -> &ResourceInfo {
        &self.resource
    }

    pub fn resource_mut(&mut self) -> &mut ResourceInfo {
        &mut self.resource
    }

    /// Built-in resources carry a `scene_unique_id` (Godot: `is_built_in()`).
    pub fn is_built_in(&self) -> bool {
        !self.resource.scene_unique_id.is_empty()
    }

    pub fn get_path(&self) -> &str {
        &self.resource.path
    }

    pub fn set_path(&mut self, path: &str) {
        self.resource.path = path.to_string();
    }

    pub fn get_reference_count(&self) -> u32 {
        self.ref_count.load(Ordering::SeqCst)
    }

    pub fn reference(&self) -> u32 {
        self.ref_count.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Decrements the refcount; returns true when the object must be freed.
    pub fn unreference(&self) -> bool {
        let previous = self.ref_count.fetch_sub(1, Ordering::SeqCst);
        previous <= 1
    }

    pub fn set_script(&mut self, script: Option<ObjectHandle>) {
        self.script = script;
    }

    pub fn get_script(&self) -> Option<ObjectHandle> {
        self.script.clone()
    }
    /// `Object.script` property getter: the attached script object, or `Nil`.
    fn script_property(&self) -> crate::variant::Variant {
        match &self.script {
            Some(handle) => crate::variant::Variant::Object(
                handle
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get_instance_id()
                    .get_id(),
            ),
            None => crate::variant::Variant::Nil,
        }
    }

    pub fn has_script(&self) -> bool {
        self.script.is_some()
    }

    pub fn is_queued_for_deletion(&self) -> bool {
        self.queued_delete
    }

    /// Defers deletion to the end of the frame (`Node.queue_free` semantics).
    pub fn queue_free(&mut self) {
        if !self.queued_delete {
            self.queued_delete = true;
            deletion_queue()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(self.id);
        }
    }

    pub fn cancel_free(&mut self) {
        self.queued_delete = false;
    }

    pub fn block_signals(&mut self, block: bool) {
        if block {
            self.block_signals += 1;
        } else {
            self.block_signals = self.block_signals.saturating_sub(1);
        }
    }

    pub fn are_signals_blocked(&self) -> bool {
        self.block_signals > 0
    }

    /// Access to native class state.
    pub fn state<T: 'static>(&self) -> Option<&T> {
        // Most derived state wins: `VBoxContainer` and `BoxContainer` share a state type.
        self.states
            .iter()
            .rev()
            .find_map(|state| state.downcast_ref::<T>())
    }

    pub fn state_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.states
            .iter_mut()
            .rev()
            .find_map(|state| state.downcast_mut::<T>())
    }

    /// Adds a state object when the class chain did not provide one.
    pub fn add_state<T: 'static + Send + Sync>(&mut self, value: T) {
        if self.state::<T>().is_none() {
            self.states.push(Box::new(value));
        }
    }

    pub fn set_state<T: 'static>(&mut self, value: T) -> bool {
        if let Some(slot) = self.state_mut::<T>() {
            *slot = value;
            true
        } else {
            false
        }
    }

    // ----- Properties -------------------------------------------------------

    pub fn set(&mut self, name: &str, value: Variant) {
        if let Some(def) = class_db().find_property(&self.class.to_string(), name) {
            if let Some(setter) = def.setter {
                setter(self, value);
                return;
            }
        }
        if class_db().find_named_property(&self.class.to_string(), name).is_some() {
            return; // Read-only engine singleton property.
        }
        if let Some(def) = class_db().find_indexed_property(&self.class.to_string(), name) {
            if let Some(setter) = def.setter {
                with_indexed_property(name, || setter(self, value));
                return;
            }
        }
        let key = StringName::new(name);
        if let Some(entry) = self.props.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = value;
        } else {
            self.props.push((key, value));
        }
    }

    pub fn get(&self, name: &str) -> Variant {
        if let Some(def) = class_db().find_property(&self.class.to_string(), name) {
            if let Some(getter) = def.getter {
                return getter(self);
            }
        }
        if let Some(getter) = class_db().find_named_property(&self.class.to_string(), name) {
            return getter(self, name);
        }
        if let Some(def) = class_db().find_indexed_property(&self.class.to_string(), name) {
            if let Some(getter) = def.getter {
                return with_indexed_property(name, || getter(self));
            }
        }
        let key = StringName::new(name);
        self.props
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or(Variant::Nil)
    }

    pub fn has_property(&self, name: &str) -> bool {
        class_db().has_property(&self.class.to_string(), name)
            || class_db()
                .find_indexed_property(&self.class.to_string(), name)
                .is_some()
            || self.props.iter().any(|(k, _)| *k == StringName::new(name))
    }

    pub fn get_property_list(&self) -> Vec<PropertyInfo> {
        let mut list = class_db().get_property_list(&self.class.to_string());
        for (name, value) in &self.props {
            if !list.iter().any(|p| p.name == *name) {
                let mut info = PropertyInfo::new(&name.to_string(), value.type_());
                info.usage = PropertyUsage::new(PropertyUsage::STORAGE | PropertyUsage::SCRIPT_VARIABLE);
                list.push(info);
            }
        }
        list
    }

    // ----- Metadata ---------------------------------------------------------

    pub fn set_meta(&mut self, name: &str, value: Variant) {
        let key = StringName::new(name);
        if let Some(entry) = self.metadata.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = value;
        } else {
            self.metadata.push((key, value));
        }
    }

    pub fn get_meta(&self, name: &str) -> Variant {
        let key = StringName::new(name);
        self.metadata
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or(Variant::Nil)
    }

    pub fn has_meta(&self, name: &str) -> bool {
        let key = StringName::new(name);
        self.metadata.iter().any(|(k, _)| *k == key)
    }

    pub fn remove_meta(&mut self, name: &str) {
        let key = StringName::new(name);
        self.metadata.retain(|(k, _)| *k != key);
    }

    pub fn get_meta_list(&self) -> Vec<StringName> {
        self.metadata.iter().map(|(k, _)| *k).collect()
    }

    // ----- Methods ----------------------------------------------------------

    pub fn has_method(&self, method: &str) -> bool {
        class_db().has_method(&self.class.to_string(), method)
    }

    pub fn get_method_list(&self) -> Vec<MethodInfo> {
        class_db().get_method_list(&self.class.to_string())
    }

    /// Calls a native method. Errors match upstream's message shape.
    pub fn call(&mut self, method: &str, args: &[Variant]) -> std::result::Result<Variant, String> {
        match class_db().find_method(&self.class.to_string(), method) {
            Some(info) => {
                if !info.flags.has(MethodFlags::VARARG)
                    && (args.len() > info.args.len()
                        || args.len() + info.defaults.len() < info.args.len())
                {
                    return Err(format!(
                        "Error calling method '{}' on '{}': expected {} arguments, got {}",
                        method,
                        self.class,
                        info.args.len(),
                        args.len()
                    ));
                }
                let mut call_args = args.to_vec();
                let missing = info.args.len().saturating_sub(call_args.len());
                if missing > 0 {
                    let skip = info.defaults.len() - missing;
                    call_args.extend(info.defaults[skip..].iter().cloned());
                }
                info.invoke(self, &call_args)
            }
            None => Err(format!(
                "Invalid call. Nonexistent function '{}' in base '{}'.",
                method, self.class
            )),
        }
    }

    /// Queues a call for the idle part of the frame (`call_deferred`).
    pub fn call_deferred(&self, method: &str, args: Vec<Variant>) {
        deferred_queue()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((self.id, StringName::new(method), args));
    }

    /// Delivers a notification, derived classes first.
    pub fn notification(&mut self, what: i32) {
        let chain = class_db().class_chain(&self.class.to_string());
        for info in chain.iter().rev() {
            if let Some(handler) = info.notification {
                handler(self, what);
            }
        }
    }

    // ----- Signals ----------------------------------------------------------

    pub fn has_signal(&self, signal: &str) -> bool {
        class_db().has_signal(&self.class.to_string(), signal)
    }

    pub fn get_signal_list(&self) -> Vec<SignalInfo> {
        class_db().get_signal_list(&self.class.to_string())
    }

    pub fn connect(&self, signal: &str, callable: Callable) -> Result<()> {
        if !self.has_signal(signal) {
            return Err(Error::InvalidParameter);
        }
        Signal::new(self.id.0, signal).connect(callable);
        Ok(())
    }

    pub fn disconnect(&self, signal: &str, callable: &Callable) -> Result<()> {
        if !self.has_signal(signal) {
            return Err(Error::InvalidParameter);
        }
        if Signal::new(self.id.0, signal).disconnect(callable) {
            Ok(())
        } else {
            Err(Error::InvalidParameter)
        }
    }

    pub fn is_connected(&self, signal: &str, callable: &Callable) -> bool {
        Signal::new(self.id.0, signal).is_connected(callable)
    }

    pub fn emit_signal(&self, signal: &str, args: &[Variant]) -> Result<()> {
        if !self.has_signal(signal) {
            return Err(Error::InvalidParameter);
        }
        if self.block_signals > 0 {
            return Ok(());
        }
        if Signal::new(self.id.0, signal).emit(args).iter().any(|r| r.is_err()) {
            return Err(Error::InvalidData);
        }
        Ok(())
    }
}

impl std::fmt::Display for Object {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{}#{}>", self.class, self.id.0)
    }
}

fn get_script_property(object: &Object) -> crate::variant::Variant {
    object.script_property()
}

fn set_script_property(object: &mut Object, value: crate::variant::Variant) {
    match value {
        crate::variant::Variant::Object(id) => {
            object.set_script(ObjectDb::get(ObjectId::from_raw(id)));
        }
        _ => object.set_script(None),
    }
}

/// `ObjectDB`: the id → instance table plus deferred/free queues.
pub struct ObjectDb;

impl ObjectDb {
    pub fn get(id: ObjectId) -> Option<ObjectHandle> {
        object_registry()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id.0)
            .cloned()
    }

    pub fn object_count() -> usize {
        object_registry()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Frees an object immediately (invalidating its id).
    pub fn free(id: ObjectId) -> bool {
        let removed = object_registry()
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id.0);
        if let Some(handle) = removed {
            if let Ok(mut object) = handle.lock() {
                let rid = object.rid;
                object.notification(notification::PREDELETE);
                object_id_allocator().free(rid);
            }
            true
        } else {
            false
        }
    }

    /// Decrements a refcounted object, freeing it at zero.
    pub fn unreference(id: ObjectId) -> bool {
        let Some(handle) = Self::get(id) else {
            return false;
        };
        let should_free = {
            let object = lock(&handle);
            object.unreference()
        };
        if should_free {
            Self::free(id);
        }
        true
    }

    pub fn reference(id: ObjectId) {
        if let Some(handle) = Self::get(id) {
            lock(&handle).reference();
        }
    }

    /// Runs queued deferred calls.
    pub fn flush_deferred_calls() -> usize {
        let calls: Vec<_> = {
            let mut queue = deferred_queue().lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *queue)
        };
        let mut executed = 0;
        for (id, method, args) in calls {
            if let Some(handle) = Self::get(id) {
                let mut object = lock(&handle);
                if object.call(&method.to_string(), &args).is_ok() {
                    executed += 1;
                }
            }
        }
        executed
    }

    /// Frees every object queued with `queue_free`.
    pub fn flush_queued_deletions() -> usize {
        // Nodes remove themselves from their parent when freed, as upstream's
        // `Node::~Node` does.
        let pending = {
            let queue = deletion_queue();
            let mut queue = queue.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *queue)
        };
        for id in &pending {
            let raw = id.get_id();
            let Some(handle) = Self::get(*id) else { continue };
            let parent = handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .node()
                .and_then(|n| n.parent);
            if let Some(parent) = parent.and_then(|id| Self::get(ObjectId::from_raw(id))) {
                let mut parent_obj = parent.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(node) = parent_obj.node_mut() {
                    node.children.retain(|child| *child != raw);
                    node.child_names.remove(&raw);
                }
            }
        }
        {
            let mut queue = deletion_queue().lock().unwrap_or_else(|e| e.into_inner());
            queue.extend(pending);
        }
        Self::drain_deletions()
    }

    fn drain_deletions() -> usize {
        let ids: Vec<_> = {
            let mut queue = deletion_queue().lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *queue)
        };
        let mut freed = 0;
        for id in ids {
            if Self::free(id) {
                freed += 1;
            }
        }
        freed
    }

    /// Test helper: drops every live object.
    pub fn clear() {
        let ids: Vec<ObjectId> = object_registry()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .map(|k| ObjectId(*k))
            .collect();
        for id in ids {
            Self::free(id);
        }
    }
}

fn lock(handle: &ObjectHandle) -> MutexGuard<'_, Object> {
    handle.lock().unwrap_or_else(|e| e.into_inner())
}

/// `Ref<T>`-style helpers for refcounted objects.
pub struct Ref {
    id: ObjectId,
}

impl Ref {
    pub fn new(handle: &ObjectHandle) -> Option<Self> {
        let id = {
            let object = lock(handle);
            if !object.is_refcounted() {
                return None;
            }
            object.reference();
            object.get_instance_id()
        };
        Some(Self { id })
    }

    pub fn from_id(id: ObjectId) -> Option<Self> {
        ObjectDb::get(id)?;
        ObjectDb::reference(id);
        Some(Self { id })
    }

    pub fn get(&self) -> Option<ObjectHandle> {
        ObjectDb::get(self.id)
    }

    pub fn is_valid(&self) -> bool {
        self.id.is_valid() && ObjectDb::get(self.id).is_some()
    }

    pub fn id(&self) -> ObjectId {
        self.id
    }
}

impl Clone for Ref {
    fn clone(&self) -> Self {
        ObjectDb::reference(self.id);
        Self { id: self.id }
    }
}

impl Drop for Ref {
    fn drop(&mut self) {
        ObjectDb::unreference(self.id);
    }
}

/// Serializes an object's properties the way `Object::get_property_list`
/// storage flags require (used by scene/resource savers).
pub fn stored_properties(object: &Object) -> Dictionary {
    let dict = Dictionary::new();
    for info in object.get_property_list() {
        if info.usage.has(PropertyUsage::STORAGE) {
            dict.insert(
                Variant::StringName(info.name),
                object.get(&info.name.to_string()),
            );
        }
    }
    dict
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::variant::VariantType;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    #[derive(Default)]
    struct CounterState {
        value: i64,
        notifications: Vec<i32>,
    }

    fn counter_get_value(object: &Object) -> Variant {
        Variant::Int(object.state::<CounterState>().map(|s| s.value).unwrap_or(0))
    }

    fn counter_set_value(object: &mut Object, value: Variant) {
        if let Some(state) = object.state_mut::<CounterState>() {
            state.value = value.as_int();
        }
    }

    fn counter_add(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
        let state = object
            .state_mut::<CounterState>()
            .ok_or_else(|| "Counter without state".to_string())?;
        state.value += args.first().map(|v| v.as_int()).unwrap_or(0);
        Ok(Variant::Int(state.value))
    }

    fn counter_emit_changed(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
        object.emit_signal("changed", &[Variant::Int(counter_get_value(object).as_int())])
            .map_err(|_| "emit failed".to_string())?;
        Ok(Variant::Nil)
    }

    fn counter_notification(object: &mut Object, what: i32) {
        if let Some(state) = object.state_mut::<CounterState>() {
            state.notifications.push(what);
        }
    }

    fn base_get_id(object: &Object) -> Variant {
        Variant::StringName(object.get_class())
    }

    fn register_test_classes() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            register_class(
                ClassInfo::new("BaseObject", None)
                    .constructor(|| Box::new(()))
                    .property(PropertyDef {
                        info: PropertyInfo::new("class_name_prop", VariantType::StringName),
                        getter: Some(base_get_id),
                        setter: None,
                        default: None,
                    })
                    .constant("BASE_CONSTANT", 7),
            )
            .unwrap();
            register_class(
                ClassInfo::new("Counter", Some("BaseObject"))
                    .constructor(|| Box::new(CounterState::default()))
                    .refcounted(true)
                    .notification_handler(counter_notification)
                    .property(property(
                        "value",
                        VariantType::Int,
                        counter_get_value,
                        counter_set_value,
                    ))
                    .method(method(
                        "add",
                        &[("amount", VariantType::Int)],
                        VariantType::Int,
                        counter_add,
                    ))
                    .method(method("emit_changed", &[], VariantType::Nil, counter_emit_changed))
                    .signal(signal("changed", &[("value", VariantType::Int)]))
                    .constant("MAX_VALUE", 100),
            )
            .unwrap();
            register_class(ClassInfo::new("AbstractThing", Some("BaseObject")).abstract_class()).unwrap();
        });
    }

    #[test]
    fn classdb_hierarchy_and_reflection() {
        register_test_classes();
        let db = class_db();
        assert!(db.class_exists("Counter"));
        assert_eq!(db.get_parent_class("Counter"), Some(StringName::new("BaseObject")));
        assert!(db.is_parent_class("Counter", "BaseObject"));
        assert!(!db.is_parent_class("BaseObject", "Counter"));
        assert!(db.is_refcounted("Counter"));
        assert!(!db.is_refcounted("BaseObject"));

        let props: Vec<String> = db
            .get_property_list("Counter")
            .iter()
            .map(|p| p.name.to_string())
            .collect();
        assert_eq!(props, vec!["class_name_prop", "value"]);

        let methods: Vec<String> = db
            .get_method_list("Counter")
            .iter()
            .map(|m| m.name.to_string())
            .collect();
        assert_eq!(methods, vec!["add", "emit_changed"]);
        assert!(db.has_method("Counter", "add"));
        assert!(db.has_signal("Counter", "changed"));
        assert!(!db.has_signal("Counter", "missing"));
        assert_eq!(
            db.constants_of("Counter"),
            vec![(StringName::new("BASE_CONSTANT"), 7), (StringName::new("MAX_VALUE"), 100)]
        );
        assert!(db.get_inheriters_from_class("BaseObject").contains(&StringName::new("Counter")));
        assert!(!db.can_instantiate("AbstractThing"));
        assert!(db.can_instantiate("Counter"));
    }

    #[test]
    fn object_properties_methods_and_signals() {
        register_test_classes();
        let handle = Object::new("Counter").unwrap();
        {
            let mut object = lock(&handle);
            assert_eq!(object.get_class(), StringName::new("Counter"));
            assert!(object.is_class("BaseObject"));
            object.set("value", Variant::Int(10));
            assert_eq!(object.get("value"), Variant::Int(10));
            assert_eq!(object.call("add", &[Variant::Int(5)]).unwrap(), Variant::Int(15));
            assert!(object.call("add", &[]).is_err(), "arity is checked");
            assert!(object.call("nope", &[]).is_err());
            // Unknown properties fall back to dynamic storage.
            object.set("dynamic", Variant::String(crate::string::GString::from_utf8("x")));
            assert_eq!(
                object.get("dynamic"),
                Variant::String(crate::string::GString::from_utf8("x"))
            );
            assert!(object.get_property_list().iter().any(|p| p.name == StringName::new("dynamic")));
        }

        let calls = Arc::new(AtomicUsize::new(0));
        let calls2 = calls.clone();
        let callable = Callable::custom(move |args: &[Variant]| {
            assert_eq!(args[0].as_int(), 15);
            calls2.fetch_add(1, AtomicOrdering::SeqCst);
            Variant::Nil
        });
        {
            let object = lock(&handle);
            object.connect("changed", callable.clone()).unwrap();
            assert!(object.is_connected("changed", &callable));
            assert!(object.connect("missing", callable.clone()).is_err());
        }
        {
            let mut object = lock(&handle);
            object.call("emit_changed", &[]).unwrap();
        }
        assert_eq!(calls.load(AtomicOrdering::SeqCst), 1);
        {
            let object = lock(&handle);
            object.emit_signal("changed", &[Variant::Int(15)]).unwrap();
            assert!(object.disconnect("changed", &callable).is_ok());
            object.emit_signal("changed", &[Variant::Int(15)]).unwrap();
        }
        assert_eq!(calls.load(AtomicOrdering::SeqCst), 2);
    }

    #[test]
    fn signals_can_be_blocked() {
        register_test_classes();
        let handle = Object::new("Counter").unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits2 = hits.clone();
        let callable = Callable::custom(move |_| {
            hits2.fetch_add(1, AtomicOrdering::SeqCst);
            Variant::Nil
        });
        let mut object = lock(&handle);
        object.connect("changed", callable).unwrap();
        object.block_signals(true);
        object.emit_signal("changed", &[Variant::Int(0)]).unwrap();
        assert_eq!(hits.load(AtomicOrdering::SeqCst), 0);
        object.block_signals(false);
        object.emit_signal("changed", &[Variant::Int(0)]).unwrap();
        assert_eq!(hits.load(AtomicOrdering::SeqCst), 1);
    }

    #[test]
    fn metadata_roundtrip() {
        register_test_classes();
        let handle = Object::new("Counter").unwrap();
        let mut object = lock(&handle);
        object.set_meta("note", Variant::Int(3));
        assert!(object.has_meta("note"));
        assert_eq!(object.get_meta("note"), Variant::Int(3));
        object.set_meta("note", Variant::Int(4));
        assert_eq!(object.get_meta("note"), Variant::Int(4));
        assert_eq!(object.get_meta_list(), vec![StringName::new("note")]);
        object.remove_meta("note");
        assert!(!object.has_meta("note"));
        assert_eq!(object.get_meta("note"), Variant::Nil);
    }

    #[test]
    fn notifications_reach_derived_first() {
        register_test_classes();
        let handle = Object::new("Counter").unwrap();
        {
            let mut object = lock(&handle);
            object.notification(notification::POSTINITIALIZE);
            object.notification(notification::PREDELETE);
            let state = object.state::<CounterState>().unwrap();
            assert_eq!(state.notifications, vec![notification::POSTINITIALIZE, notification::PREDELETE]);
        }
    }

    #[test]
    fn refcounted_lifetime() {
        register_test_classes();
        let handle = Object::new("Counter").unwrap();
        let id = lock(&handle).get_instance_id();
        assert_eq!(lock(&handle).get_reference_count(), 0);
        let r = Ref::new(&handle).unwrap();
        assert_eq!(lock(&handle).get_reference_count(), 1);
        let r2 = r.clone();
        assert_eq!(lock(&handle).get_reference_count(), 2);
        drop(r);
        assert!(ObjectDb::get(id).is_some());
        drop(r2);
        assert!(ObjectDb::get(id).is_none(), "last reference frees the object");
    }

    #[test]
    fn queued_deletion_and_deferred_calls() {
        register_test_classes();
        let handle = Object::new("Counter").unwrap();
        let id = lock(&handle).get_instance_id();
        {
            let object = lock(&handle);
            object.call_deferred("add", vec![Variant::Int(9)]);
        }
        assert_eq!(ObjectDb::flush_deferred_calls(), 1);
        assert_eq!(lock(&handle).get("value"), Variant::Int(9));
        {
            let mut object = lock(&handle);
            object.queue_free();
            assert!(object.is_queued_for_deletion());
        }
        assert_eq!(ObjectDb::flush_queued_deletions(), 1);
        assert!(ObjectDb::get(id).is_none());
    }

    #[test]
    fn stale_ids_never_alias_new_objects() {
        register_test_classes();
        let a = Object::new("Counter").unwrap();
        let id_a = lock(&a).get_instance_id();
        ObjectDb::free(id_a);
        let b = Object::new("Counter").unwrap();
        let id_b = lock(&b).get_instance_id();
        assert_ne!(id_a, id_b);
        assert!(ObjectDb::get(id_a).is_none());
        assert!(ObjectDb::get(id_b).is_some());
    }

    #[test]
    fn object_string_matches_upstream_shape() {
        register_test_classes();
        let handle = Object::new("Counter").unwrap();
        let object = lock(&handle);
        assert_eq!(object.to_string(), format!("<Counter#{}>", object.get_instance_id().get_id()));
    }
}
