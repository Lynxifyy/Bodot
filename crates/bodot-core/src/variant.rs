//! `Variant`, the engine's dynamically typed value, mirroring
//! `core/variant/variant.h` and `variant_op.cpp`.

use crate::math::{
    Aabb, Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D,
    Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i,
};
use crate::node_path::NodePath;
use crate::rid::Rid;
use crate::string::GString;
use crate::string_name::StringName;
use indexmap::IndexMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, RwLock};

/// `Variant::Type`, in upstream declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum VariantType {
    Nil = 0,
    Bool,
    Int,
    Float,
    String,
    Vector2,
    Vector2i,
    Rect2,
    Rect2i,
    Vector3,
    Vector3i,
    Transform2D,
    Vector4,
    Vector4i,
    Plane,
    Quaternion,
    Aabb,
    Basis,
    Transform3D,
    Projection,
    Color,
    StringName,
    NodePath,
    Rid,
    Object,
    Callable,
    Signal,
    Dictionary,
    Array,
    PackedByteArray,
    PackedInt32Array,
    PackedInt64Array,
    PackedFloat32Array,
    PackedFloat64Array,
    PackedStringArray,
    PackedVector2Array,
    PackedVector3Array,
    PackedColorArray,
    PackedVector4Array,
}

impl VariantType {
    pub fn name(self) -> &'static str {
        match self {
            VariantType::Nil => "Nil",
            VariantType::Bool => "bool",
            VariantType::Int => "int",
            VariantType::Float => "float",
            VariantType::String => "String",
            VariantType::Vector2 => "Vector2",
            VariantType::Vector2i => "Vector2i",
            VariantType::Rect2 => "Rect2",
            VariantType::Rect2i => "Rect2i",
            VariantType::Vector3 => "Vector3",
            VariantType::Vector3i => "Vector3i",
            VariantType::Transform2D => "Transform2D",
            VariantType::Vector4 => "Vector4",
            VariantType::Vector4i => "Vector4i",
            VariantType::Plane => "Plane",
            VariantType::Quaternion => "Quaternion",
            VariantType::Aabb => "AABB",
            VariantType::Basis => "Basis",
            VariantType::Transform3D => "Transform3D",
            VariantType::Projection => "Projection",
            VariantType::Color => "Color",
            VariantType::StringName => "StringName",
            VariantType::NodePath => "NodePath",
            VariantType::Rid => "RID",
            VariantType::Object => "Object",
            VariantType::Callable => "Callable",
            VariantType::Signal => "Signal",
            VariantType::Dictionary => "Dictionary",
            VariantType::Array => "Array",
            VariantType::PackedByteArray => "PackedByteArray",
            VariantType::PackedInt32Array => "PackedInt32Array",
            VariantType::PackedInt64Array => "PackedInt64Array",
            VariantType::PackedFloat32Array => "PackedFloat32Array",
            VariantType::PackedFloat64Array => "PackedFloat64Array",
            VariantType::PackedStringArray => "PackedStringArray",
            VariantType::PackedVector2Array => "PackedVector2Array",
            VariantType::PackedVector3Array => "PackedVector3Array",
            VariantType::PackedColorArray => "PackedColorArray",
            VariantType::PackedVector4Array => "PackedVector4Array",
        }
    }

    pub fn is_numeric(self) -> bool {
        matches!(self, VariantType::Int | VariantType::Float)
    }

    /// Every variant type in upstream declaration order (`Variant::Type`).
    pub const ALL: [VariantType; 39] = [
        VariantType::Nil,
        VariantType::Bool,
        VariantType::Int,
        VariantType::Float,
        VariantType::String,
        VariantType::Vector2,
        VariantType::Vector2i,
        VariantType::Rect2,
        VariantType::Rect2i,
        VariantType::Vector3,
        VariantType::Vector3i,
        VariantType::Transform2D,
        VariantType::Vector4,
        VariantType::Vector4i,
        VariantType::Plane,
        VariantType::Quaternion,
        VariantType::Aabb,
        VariantType::Basis,
        VariantType::Transform3D,
        VariantType::Projection,
        VariantType::Color,
        VariantType::StringName,
        VariantType::NodePath,
        VariantType::Rid,
        VariantType::Object,
        VariantType::Callable,
        VariantType::Signal,
        VariantType::Dictionary,
        VariantType::Array,
        VariantType::PackedByteArray,
        VariantType::PackedInt32Array,
        VariantType::PackedInt64Array,
        VariantType::PackedFloat32Array,
        VariantType::PackedFloat64Array,
        VariantType::PackedStringArray,
        VariantType::PackedVector2Array,
        VariantType::PackedVector3Array,
        VariantType::PackedColorArray,
        VariantType::PackedVector4Array,
    ];

    /// Maps a `TYPE_*` constant to its variant type, or `None` when out of range.
    pub fn from_index(index: i64) -> Option<VariantType> {
        usize::try_from(index).ok().and_then(|i| Self::ALL.get(i).copied())
    }
}

/// Shared array storage: `Array` is a reference type in Godot.
#[derive(Clone, Default)]
pub struct Array {
    data: Arc<RwLock<Vec<Variant>>>,
}

impl Array {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_vec(values: Vec<Variant>) -> Self {
        Self {
            data: Arc::new(RwLock::new(values)),
        }
    }

    pub fn size(&self) -> usize {
        self.data.read().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.size() == 0
    }

    /// Reference identity: `true` when both handles share the same storage,
    /// matching upstream `Array::id()` comparison.
    pub fn ptr_eq(&self, other: &Array) -> bool {
        Arc::ptr_eq(&self.data, &other.data)
    }

    pub fn push_back(&self, v: Variant) {
        self.data.write().unwrap_or_else(|e| e.into_inner()).push(v);
    }

    pub fn push_front(&self, v: Variant) {
        self.data
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(0, v);
    }

    pub fn pop_back(&self) -> Variant {
        self.data
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .pop()
            .unwrap_or(Variant::Nil)
    }

    pub fn pop_front(&self) -> Variant {
        let mut d = self.data.write().unwrap_or_else(|e| e.into_inner());
        if d.is_empty() {
            Variant::Nil
        } else {
            d.remove(0)
        }
    }

    pub fn get(&self, idx: usize) -> Option<Variant> {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(idx)
            .cloned()
    }

    pub fn set(&self, idx: usize, v: Variant) {
        let mut d = self.data.write().unwrap_or_else(|e| e.into_inner());
        if idx < d.len() {
            d[idx] = v;
        }
    }

    pub fn insert(&self, idx: usize, v: Variant) {
        let mut d = self.data.write().unwrap_or_else(|e| e.into_inner());
        if idx <= d.len() {
            d.insert(idx, v);
        }
    }

    pub fn remove_at(&self, idx: usize) -> Variant {
        let mut d = self.data.write().unwrap_or_else(|e| e.into_inner());
        if idx < d.len() {
            d.remove(idx)
        } else {
            Variant::Nil
        }
    }

    pub fn clear(&self) {
        self.data.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn resize(&self, size: usize, fill: Variant) {
        let mut d = self.data.write().unwrap_or_else(|e| e.into_inner());
        d.resize(size, fill);
    }

    pub fn has(&self, v: &Variant) -> bool {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains(v)
    }

    pub fn find(&self, v: &Variant, from: usize) -> i64 {
        let d = self.data.read().unwrap_or_else(|e| e.into_inner());
        for (i, item) in d.iter().enumerate().skip(from) {
            if item == v {
                return i as i64;
            }
        }
        -1
    }

    pub fn to_vec(&self) -> Vec<Variant> {
        self.data.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn duplicate(&self) -> Self {
        Self::from_vec(self.to_vec())
    }
}

impl FromIterator<Variant> for Array {
    fn from_iter<T: IntoIterator<Item = Variant>>(iter: T) -> Self {
        Self::from_vec(iter.into_iter().collect())
    }
}

impl fmt::Debug for Array {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        for (i, v) in self.to_vec().iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{v:?}")?;
        }
        write!(f, "]")
    }
}

#[derive(Clone)]
struct VariantKey(Variant);

impl PartialEq for VariantKey {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for VariantKey {}

impl Hash for VariantKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// Shared dictionary storage; insertion order is preserved like upstream.
#[derive(Clone, Default)]
pub struct Dictionary {
    data: Arc<RwLock<IndexMap<VariantKey, Variant>>>,
}

impl Dictionary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn size(&self) -> usize {
        self.data.read().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.size() == 0
    }

    /// Reference identity, matching upstream `Dictionary::id()` comparison.
    pub fn ptr_eq(&self, other: &Dictionary) -> bool {
        Arc::ptr_eq(&self.data, &other.data)
    }

    pub fn insert(&self, key: Variant, value: Variant) {
        self.data
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(VariantKey(key), value);
    }

    pub fn get(&self, key: &Variant) -> Option<Variant> {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&VariantKey(key.clone()))
            .cloned()
    }

    pub fn has(&self, key: &Variant) -> bool {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(&VariantKey(key.clone()))
    }

    pub fn erase(&self, key: &Variant) -> bool {
        self.data
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .shift_remove(&VariantKey(key.clone()))
            .is_some()
    }

    pub fn clear(&self) {
        self.data.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn keys(&self) -> Vec<Variant> {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .map(|k| k.0.clone())
            .collect()
    }

    pub fn values(&self) -> Vec<Variant> {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .cloned()
            .collect()
    }

    pub fn entries(&self) -> Vec<(Variant, Variant)> {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|(k, v)| (k.0.clone(), v.clone()))
            .collect()
    }

    pub fn duplicate(&self) -> Self {
        let d = Self::new();
        for (k, v) in self.entries() {
            d.insert(k, v);
        }
        d
    }
}

impl fmt::Debug for Dictionary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{")?;
        for (i, (k, v)) in self.entries().iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{k:?}: {v:?}")?;
        }
        write!(f, "}}")
    }
}

macro_rules! packed_array {
    ($name:ident, $elem:ty) => {
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $name(pub Vec<$elem>);

        impl $name {
            pub fn new() -> Self {
                Self(Vec::new())
            }
            pub fn from_slice(values: &[$elem]) -> Self {
                Self(values.to_vec())
            }
            pub fn size(&self) -> usize {
                self.0.len()
            }
            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }
            pub fn push_back(&mut self, v: $elem) {
                self.0.push(v);
            }
            pub fn append(&mut self, other: &Self) {
                self.0.extend_from_slice(&other.0);
            }
            pub fn clear(&mut self) {
                self.0.clear();
            }
            pub fn resize(&mut self, size: usize, fill: $elem) {
                self.0.resize(size, fill);
            }
            pub fn remove_at(&mut self, idx: usize) -> $elem
            where
                $elem: Default,
            {
                if idx < self.0.len() {
                    self.0.remove(idx)
                } else {
                    Default::default()
                }
            }
            pub fn has(&self, v: $elem) -> bool
            where
                $elem: PartialEq,
            {
                self.0.contains(&v)
            }
            pub fn reverse(&mut self) {
                self.0.reverse();
            }
            pub fn as_slice(&self) -> &[$elem] {
                &self.0
            }
        }
    };
}

packed_array!(PackedByteArray, u8);
packed_array!(PackedInt32Array, i32);
packed_array!(PackedInt64Array, i64);
packed_array!(PackedFloat32Array, f32);
packed_array!(PackedFloat64Array, f64);
packed_array!(PackedStringArray, GString);
packed_array!(PackedVector2Array, Vector2);
packed_array!(PackedVector3Array, Vector3);
packed_array!(PackedColorArray, Color);
packed_array!(PackedVector4Array, Vector4);

/// A native closure usable as a `Callable`.
pub type NativeCallable = Arc<dyn Fn(&[Variant]) -> Variant + Send + Sync>;

/// A callable reference: either a native closure or an `Object` method.
#[derive(Clone, Default)]
pub enum Callable {
    Custom(NativeCallable),
    Object { object: u64, method: StringName },
    #[default]
    Invalid,
}

impl Callable {
    pub fn custom(f: impl Fn(&[Variant]) -> Variant + Send + Sync + 'static) -> Self {
        Callable::Custom(Arc::new(f))
    }

    pub fn from_object(object: u64, method: &str) -> Self {
        Callable::Object {
            object,
            method: StringName::new(method),
        }
    }

    pub fn is_valid(&self) -> bool {
        !matches!(self, Callable::Invalid)
    }

    pub fn is_custom(&self) -> bool {
        matches!(self, Callable::Custom(_))
    }

    pub fn get_method(&self) -> StringName {
        match self {
            Callable::Object { method, .. } => *method,
            _ => StringName::new(""),
        }
    }

    pub fn get_object_id(&self) -> u64 {
        match self {
            Callable::Object { object, .. } => *object,
            _ => 0,
        }
    }

    /// Invokes a custom callable. Object-bound callables are dispatched by the
    /// `Object` layer, which owns the instance table.
    pub fn call(&self, args: &[Variant]) -> Result<Variant, String> {
        match self {
            Callable::Custom(f) => Ok(f(args)),
            Callable::Object { method, .. } => Err(format!(
                "Callable to Object method '{method}' requires the Object layer"
            )),
            Callable::Invalid => Err("Invalid callable".to_string()),
        }
    }
}

impl fmt::Debug for Callable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Callable::Custom(_) => write!(f, "Callable(custom)"),
            Callable::Object { object, method } => write!(f, "Callable({object}, {method})"),
            Callable::Invalid => write!(f, "Callable()"),
        }
    }
}

/// A signal handle. Connections are stored per `(object, signal)` like upstream.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signal {
    pub object: u64,
    pub name: StringName,
}

type SignalTable = Mutex<Vec<((u64, StringName), Vec<Callable>)>>;

fn signal_table() -> &'static SignalTable {
    static TABLE: std::sync::OnceLock<SignalTable> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(Vec::new()))
}

impl Signal {
    pub fn new(object: u64, name: &str) -> Self {
        Self {
            object,
            name: StringName::new(name),
        }
    }

    pub fn get_name(&self) -> StringName {
        self.name
    }

    pub fn get_object_id(&self) -> u64 {
        self.object
    }

    pub fn connect(&self, callable: Callable) {
        let mut table = signal_table().lock().unwrap_or_else(|e| e.into_inner());
        let key = (self.object, self.name);
        match table.iter_mut().find(|(k, _)| *k == key) {
            Some((_, list)) => {
                if !list.iter().any(|c| same_callable(c, &callable)) {
                    list.push(callable);
                }
            }
            None => table.push((key, vec![callable])),
        }
    }

    pub fn disconnect(&self, callable: &Callable) -> bool {
        let mut table = signal_table().lock().unwrap_or_else(|e| e.into_inner());
        let key = (self.object, self.name);
        if let Some((_, list)) = table.iter_mut().find(|(k, _)| *k == key) {
            if let Some(pos) = list.iter().position(|c| same_callable(c, callable)) {
                list.remove(pos);
                return true;
            }
        }
        false
    }

    pub fn is_connected(&self, callable: &Callable) -> bool {
        let table = signal_table().lock().unwrap_or_else(|e| e.into_inner());
        table
            .iter()
            .find(|(k, _)| *k == (self.object, self.name))
            .map(|(_, list)| list.iter().any(|c| same_callable(c, callable)))
            .unwrap_or(false)
    }

    pub fn get_connections(&self) -> Vec<Callable> {
        let table = signal_table().lock().unwrap_or_else(|e| e.into_inner());
        table
            .iter()
            .find(|(k, _)| *k == (self.object, self.name))
            .map(|(_, list)| list.clone())
            .unwrap_or_default()
    }

    pub fn emit(&self, args: &[Variant]) -> Vec<Result<Variant, String>> {
        self.get_connections()
            .iter()
            .map(|c| c.call(args))
            .collect()
    }
}

fn same_callable(a: &Callable, b: &Callable) -> bool {
    match (a, b) {
        (Callable::Custom(x), Callable::Custom(y)) => Arc::ptr_eq(x, y),
        (
            Callable::Object { object: o1, method: m1 },
            Callable::Object { object: o2, method: m2 },
        ) => o1 == o2 && m1 == m2,
        (Callable::Invalid, Callable::Invalid) => true,
        _ => false,
    }
}

/// The dynamic value type (`Variant`).
#[derive(Clone, Debug, Default)]
pub enum Variant {
    #[default]
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(GString),
    Vector2(Vector2),
    Vector2i(Vector2i),
    Rect2(Rect2),
    Rect2i(Rect2i),
    Vector3(Vector3),
    Vector3i(Vector3i),
    Transform2D(Transform2D),
    Vector4(Vector4),
    Vector4i(Vector4i),
    Plane(Plane),
    Quaternion(Quaternion),
    Aabb(Aabb),
    Basis(Basis),
    Transform3D(Transform3D),
    Projection(Projection),
    Color(Color),
    StringName(StringName),
    NodePath(NodePath),
    Rid(Rid),
    Object(u64),
    Callable(Callable),
    Signal(Signal),
    Dictionary(Dictionary),
    Array(Array),
    PackedByteArray(PackedByteArray),
    PackedInt32Array(PackedInt32Array),
    PackedInt64Array(PackedInt64Array),
    PackedFloat32Array(PackedFloat32Array),
    PackedFloat64Array(PackedFloat64Array),
    PackedStringArray(PackedStringArray),
    PackedVector2Array(PackedVector2Array),
    PackedVector3Array(PackedVector3Array),
    PackedColorArray(PackedColorArray),
    PackedVector4Array(PackedVector4Array),
}

impl Variant {
    pub fn type_(&self) -> VariantType {
        match self {
            Variant::Nil => VariantType::Nil,
            Variant::Bool(_) => VariantType::Bool,
            Variant::Int(_) => VariantType::Int,
            Variant::Float(_) => VariantType::Float,
            Variant::String(_) => VariantType::String,
            Variant::Vector2(_) => VariantType::Vector2,
            Variant::Vector2i(_) => VariantType::Vector2i,
            Variant::Rect2(_) => VariantType::Rect2,
            Variant::Rect2i(_) => VariantType::Rect2i,
            Variant::Vector3(_) => VariantType::Vector3,
            Variant::Vector3i(_) => VariantType::Vector3i,
            Variant::Transform2D(_) => VariantType::Transform2D,
            Variant::Vector4(_) => VariantType::Vector4,
            Variant::Vector4i(_) => VariantType::Vector4i,
            Variant::Plane(_) => VariantType::Plane,
            Variant::Quaternion(_) => VariantType::Quaternion,
            Variant::Aabb(_) => VariantType::Aabb,
            Variant::Basis(_) => VariantType::Basis,
            Variant::Transform3D(_) => VariantType::Transform3D,
            Variant::Projection(_) => VariantType::Projection,
            Variant::Color(_) => VariantType::Color,
            Variant::StringName(_) => VariantType::StringName,
            Variant::NodePath(_) => VariantType::NodePath,
            Variant::Rid(_) => VariantType::Rid,
            Variant::Object(_) => VariantType::Object,
            Variant::Callable(_) => VariantType::Callable,
            Variant::Signal(_) => VariantType::Signal,
            Variant::Dictionary(_) => VariantType::Dictionary,
            Variant::Array(_) => VariantType::Array,
            Variant::PackedByteArray(_) => VariantType::PackedByteArray,
            Variant::PackedInt32Array(_) => VariantType::PackedInt32Array,
            Variant::PackedInt64Array(_) => VariantType::PackedInt64Array,
            Variant::PackedFloat32Array(_) => VariantType::PackedFloat32Array,
            Variant::PackedFloat64Array(_) => VariantType::PackedFloat64Array,
            Variant::PackedStringArray(_) => VariantType::PackedStringArray,
            Variant::PackedVector2Array(_) => VariantType::PackedVector2Array,
            Variant::PackedVector3Array(_) => VariantType::PackedVector3Array,
            Variant::PackedColorArray(_) => VariantType::PackedColorArray,
            Variant::PackedVector4Array(_) => VariantType::PackedVector4Array,
        }
    }

    pub fn type_name(&self) -> &'static str {
        self.type_().name()
    }

    pub fn is_nil(&self) -> bool {
        matches!(self, Variant::Nil)
    }

    pub fn as_bool(&self) -> bool {
        match self {
            Variant::Nil => false,
            Variant::Bool(b) => *b,
            Variant::Int(i) => *i != 0,
            Variant::Float(f) => *f != 0.0,
            Variant::String(s) => !s.is_empty(),
            Variant::StringName(s) => !s.is_empty(),
            Variant::NodePath(p) => !p.is_empty(),
            Variant::Vector2(v) => *v != Vector2::ZERO,
            Variant::Vector2i(v) => *v != Vector2i::ZERO,
            Variant::Vector3(v) => *v != Vector3::ZERO,
            Variant::Vector3i(v) => *v != Vector3i::ZERO,
            Variant::Vector4(v) => *v != Vector4::ZERO,
            Variant::Vector4i(v) => *v != Vector4i::ZERO,
            Variant::Color(c) => c.r != 0.0 || c.g != 0.0 || c.b != 0.0 || c.a != 0.0,
            Variant::Rid(r) => r.is_valid(),
            Variant::Object(id) => *id != 0,
            Variant::Callable(c) => c.is_valid(),
            Variant::Dictionary(d) => !d.is_empty(),
            Variant::Array(a) => !a.is_empty(),
            Variant::PackedByteArray(a) => !a.is_empty(),
            Variant::PackedInt32Array(a) => !a.is_empty(),
            Variant::PackedInt64Array(a) => !a.is_empty(),
            Variant::PackedFloat32Array(a) => !a.is_empty(),
            Variant::PackedFloat64Array(a) => !a.is_empty(),
            Variant::PackedStringArray(a) => !a.is_empty(),
            Variant::PackedVector2Array(a) => !a.is_empty(),
            Variant::PackedVector3Array(a) => !a.is_empty(),
            Variant::PackedColorArray(a) => !a.is_empty(),
            Variant::PackedVector4Array(a) => !a.is_empty(),
            Variant::Signal(_) => true,
            _ => true,
        }
    }

    pub fn as_int(&self) -> i64 {
        match self {
            Variant::Bool(b) => *b as i64,
            Variant::Int(i) => *i,
            Variant::Float(f) => *f as i64,
            Variant::String(s) => s.to_int(),
            Variant::StringName(s) => s.as_str().parse().unwrap_or(0),
            Variant::Rid(r) => r.get_id() as i64,
            _ => 0,
        }
    }

    pub fn as_float(&self) -> f64 {
        match self {
            Variant::Bool(b) => *b as i64 as f64,
            Variant::Int(i) => *i as f64,
            Variant::Float(f) => *f,
            Variant::String(s) => s.to_float(),
            Variant::StringName(s) => s.as_str().parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }

    pub fn as_string(&self) -> GString {
        match self {
            Variant::String(s) => s.clone(),
            Variant::StringName(s) => GString::from_utf8(s.as_str()),
            Variant::NodePath(p) => GString::from_utf8(&p.to_string()),
            _ => GString::from_utf8(&self.stringify(false)),
        }
    }

    /// `Variant::stringify`, with `quoted` controlling string quoting.
    pub fn stringify(&self, quoted: bool) -> String {
        match self {
            Variant::Nil => "<null>".to_string(),
            Variant::Bool(b) => b.to_string(),
            Variant::Int(i) => i.to_string(),
            Variant::Float(f) => {
                if f.is_nan() {
                    "nan".to_string()
                } else if f.is_infinite() {
                    if *f < 0.0 { "-inf".to_string() } else { "inf".to_string() }
                } else if f.fract() == 0.0 && f.abs() < 1e16 {
                    format!("{f:.1}")
                } else {
                    format!("{f}")
                }
            }
            Variant::String(s) => {
                if quoted {
                    format!("\"{}\"", s.json_escape())
                } else {
                    s.to_string()
                }
            }
            Variant::StringName(s) => {
                if quoted {
                    format!("\"{}\"", GString::from_utf8(s.as_str()).json_escape())
                } else {
                    s.to_string()
                }
            }
            Variant::NodePath(p) => {
                if quoted {
                    format!("\"{p}\"")
                } else {
                    p.to_string()
                }
            }
            Variant::Vector2(v) => v.to_string(),
            Variant::Vector2i(v) => v.to_string(),
            Variant::Rect2(v) => v.to_string(),
            Variant::Rect2i(v) => v.to_string(),
            Variant::Vector3(v) => v.to_string(),
            Variant::Vector3i(v) => v.to_string(),
            Variant::Vector4(v) => v.to_string(),
            Variant::Vector4i(v) => v.to_string(),
            Variant::Transform2D(v) => v.to_string(),
            Variant::Transform3D(v) => v.to_string(),
            Variant::Plane(v) => v.to_string(),
            Variant::Quaternion(v) => v.to_string(),
            Variant::Aabb(v) => v.to_string(),
            Variant::Basis(v) => v.to_string(),
            Variant::Projection(v) => v.to_string(),
            Variant::Color(c) => format!(
                "({}, {}, {}, {})",
                crate::math::fmt_num_public(c.r, 5),
                crate::math::fmt_num_public(c.g, 5),
                crate::math::fmt_num_public(c.b, 5),
                crate::math::fmt_num_public(c.a, 5)
            ),
            Variant::Rid(r) => format!("RID({})", r.get_id()),
            Variant::Object(id) => format!("<Object#{id}>"),
            Variant::Callable(_) => "<Callable>".to_string(),
            Variant::Signal(s) => format!("<Signal#{}:{}>", s.object, s.name),
            Variant::Dictionary(d) => {
                let mut out = String::from("{");
                for (i, (k, v)) in d.entries().iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&k.stringify(true));
                    out.push_str(": ");
                    out.push_str(&v.stringify(true));
                }
                out.push('}');
                out
            }
            Variant::Array(a) => {
                let mut out = String::from("[");
                for (i, v) in a.to_vec().iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&v.stringify(true));
                }
                out.push(']');
                out
            }
            Variant::PackedByteArray(a) => format_packed(&a.0),
            Variant::PackedInt32Array(a) => format_packed(&a.0),
            Variant::PackedInt64Array(a) => format_packed(&a.0),
            Variant::PackedFloat32Array(a) => format_packed(&a.0),
            Variant::PackedFloat64Array(a) => format_packed(&a.0),
            Variant::PackedStringArray(a) => {
                let quoted: Vec<String> = a.0.iter().map(|s| format!("\"{}\"", s.json_escape())).collect();
                format!("[{}]", quoted.join(", "))
            }
            Variant::PackedVector2Array(a) => format_packed(&a.0),
            Variant::PackedVector3Array(a) => format_packed(&a.0),
            Variant::PackedColorArray(a) => format_packed(&a.0),
            Variant::PackedVector4Array(a) => format_packed(&a.0),
        }
    }
}

fn format_packed<T: fmt::Display>(values: &[T]) -> String {
    let parts: Vec<String> = values.iter().map(|v| v.to_string()).collect();
    format!("[{}]", parts.join(", "))
}

impl fmt::Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.stringify(false))
    }
}

impl PartialEq for Variant {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Variant::Nil, Variant::Nil) => true,
            (Variant::Bool(a), Variant::Bool(b)) => a == b,
            (Variant::Int(a), Variant::Int(b)) => a == b,
            (Variant::Float(a), Variant::Float(b)) => a == b,
            (Variant::Int(a), Variant::Float(b)) | (Variant::Float(b), Variant::Int(a)) => *a as f64 == *b,
            (Variant::String(a), Variant::String(b)) => a == b,
            (Variant::StringName(a), Variant::StringName(b)) => a == b,
            (Variant::String(a), Variant::StringName(b)) | (Variant::StringName(b), Variant::String(a)) => {
                a.as_str() == b.as_str()
            }
            (Variant::NodePath(a), Variant::NodePath(b)) => a == b,
            (Variant::Vector2(a), Variant::Vector2(b)) => a == b,
            (Variant::Vector2i(a), Variant::Vector2i(b)) => a == b,
            (Variant::Rect2(a), Variant::Rect2(b)) => a == b,
            (Variant::Rect2i(a), Variant::Rect2i(b)) => a == b,
            (Variant::Vector3(a), Variant::Vector3(b)) => a == b,
            (Variant::Vector3i(a), Variant::Vector3i(b)) => a == b,
            (Variant::Vector4(a), Variant::Vector4(b)) => a == b,
            (Variant::Vector4i(a), Variant::Vector4i(b)) => a == b,
            (Variant::Transform2D(a), Variant::Transform2D(b)) => a == b,
            (Variant::Transform3D(a), Variant::Transform3D(b)) => a == b,
            (Variant::Plane(a), Variant::Plane(b)) => a == b,
            (Variant::Quaternion(a), Variant::Quaternion(b)) => a == b,
            (Variant::Aabb(a), Variant::Aabb(b)) => a == b,
            (Variant::Basis(a), Variant::Basis(b)) => a == b,
            (Variant::Projection(a), Variant::Projection(b)) => a == b,
            (Variant::Color(a), Variant::Color(b)) => a == b,
            (Variant::Rid(a), Variant::Rid(b)) => a == b,
            (Variant::Object(a), Variant::Object(b)) => a == b,
            (Variant::Dictionary(a), Variant::Dictionary(b)) => {
                // Dictionary equality is order-insensitive in Godot.
                Arc::ptr_eq(&a.data, &b.data)
                    || (a.size() == b.size()
                        && a.entries().iter().all(|(k, v)| b.get(k).as_ref() == Some(v)))
            }
            (Variant::Array(a), Variant::Array(b)) => Arc::ptr_eq(&a.data, &b.data) || a.to_vec() == b.to_vec(),
            (Variant::PackedByteArray(a), Variant::PackedByteArray(b)) => a == b,
            (Variant::PackedInt32Array(a), Variant::PackedInt32Array(b)) => a == b,
            (Variant::PackedInt64Array(a), Variant::PackedInt64Array(b)) => a == b,
            (Variant::PackedFloat32Array(a), Variant::PackedFloat32Array(b)) => a == b,
            (Variant::PackedFloat64Array(a), Variant::PackedFloat64Array(b)) => a == b,
            (Variant::PackedStringArray(a), Variant::PackedStringArray(b)) => a == b,
            (Variant::PackedVector2Array(a), Variant::PackedVector2Array(b)) => a == b,
            (Variant::PackedVector3Array(a), Variant::PackedVector3Array(b)) => a == b,
            (Variant::PackedColorArray(a), Variant::PackedColorArray(b)) => a == b,
            (Variant::PackedVector4Array(a), Variant::PackedVector4Array(b)) => a == b,
            (Variant::Signal(a), Variant::Signal(b)) => a == b,
            (Variant::Callable(a), Variant::Callable(b)) => same_callable(a, b),
            _ => false,
        }
    }
}

impl Hash for Variant {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.type_() as u8).hash(state);
        match self {
            Variant::Nil => {}
            Variant::Bool(b) => b.hash(state),
            Variant::Int(i) => i.hash(state),
            Variant::Float(f) => f.to_bits().hash(state),
            Variant::String(s) => s.as_str().hash(state),
            Variant::StringName(s) => s.hash(state),
            Variant::NodePath(p) => p.hash(state),
            Variant::Vector2(v) => {
                v.x.to_bits().hash(state);
                v.y.to_bits().hash(state);
            }
            Variant::Vector2i(v) => {
                v.x.hash(state);
                v.y.hash(state);
            }
            Variant::Vector3(v) => {
                v.x.to_bits().hash(state);
                v.y.to_bits().hash(state);
                v.z.to_bits().hash(state);
            }
            Variant::Vector3i(v) => {
                v.x.hash(state);
                v.y.hash(state);
                v.z.hash(state);
            }
            Variant::Vector4(v) => {
                v.x.to_bits().hash(state);
                v.y.to_bits().hash(state);
                v.z.to_bits().hash(state);
                v.w.to_bits().hash(state);
            }
            Variant::Vector4i(v) => {
                v.x.hash(state);
                v.y.hash(state);
                v.z.hash(state);
                v.w.hash(state);
            }
            Variant::Color(c) => {
                c.r.to_bits().hash(state);
                c.g.to_bits().hash(state);
                c.b.to_bits().hash(state);
                c.a.to_bits().hash(state);
            }
            Variant::Rid(r) => r.get_id().hash(state),
            Variant::Object(id) => id.hash(state),
            Variant::Dictionary(d) => {
                for (k, v) in d.entries() {
                    k.hash(state);
                    v.hash(state);
                }
            }
            Variant::Array(a) => {
                for v in a.to_vec() {
                    v.hash(state);
                }
            }
            Variant::PackedByteArray(a) => a.0.hash(state),
            Variant::PackedInt32Array(a) => a.0.hash(state),
            Variant::PackedInt64Array(a) => a.0.hash(state),
            Variant::PackedFloat32Array(a) => a.0.iter().for_each(|f| f.to_bits().hash(state)),
            Variant::PackedFloat64Array(a) => a.0.iter().for_each(|f| f.to_bits().hash(state)),
            Variant::PackedStringArray(a) => a.0.iter().for_each(|s| s.as_str().hash(state)),
            Variant::PackedVector2Array(a) => a.0.iter().for_each(|v| {
                v.x.to_bits().hash(state);
                v.y.to_bits().hash(state);
            }),
            Variant::PackedVector3Array(a) => a.0.iter().for_each(|v| {
                v.x.to_bits().hash(state);
                v.y.to_bits().hash(state);
                v.z.to_bits().hash(state);
            }),
            Variant::PackedColorArray(a) => a.0.iter().for_each(|c| {
                c.r.to_bits().hash(state);
                c.g.to_bits().hash(state);
                c.b.to_bits().hash(state);
                c.a.to_bits().hash(state);
            }),
            Variant::PackedVector4Array(a) => a.0.iter().for_each(|v| {
                v.x.to_bits().hash(state);
                v.y.to_bits().hash(state);
                v.z.to_bits().hash(state);
                v.w.to_bits().hash(state);
            }),
            Variant::Signal(s) => {
                s.object.hash(state);
                s.name.hash(state);
            }
            Variant::Callable(c) => {
                c.get_object_id().hash(state);
                c.get_method().hash(state);
            }
            _ => {
                // Complex math values hash through their string form; upstream
                // hashes the raw bytes, which is equivalent for equality use.
                self.stringify(false).hash(state);
            }
        }
    }
}

impl Eq for Variant {}

/// `Variant::Operator`, in upstream order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VariantOperator {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Negate,
    Positive,
    Module,
    Power,
    ShiftLeft,
    ShiftRight,
    BitAnd,
    BitOr,
    BitXor,
    BitNegate,
    And,
    Or,
    Xor,
    Not,
    In,
}

impl VariantOperator {
    pub fn symbol(self) -> &'static str {
        match self {
            VariantOperator::Equal => "==",
            VariantOperator::NotEqual => "!=",
            VariantOperator::Less => "<",
            VariantOperator::LessEqual => "<=",
            VariantOperator::Greater => ">",
            VariantOperator::GreaterEqual => ">=",
            VariantOperator::Add => "+",
            VariantOperator::Subtract => "-",
            VariantOperator::Multiply => "*",
            VariantOperator::Divide => "/",
            VariantOperator::Negate => "unary -",
            VariantOperator::Positive => "unary +",
            VariantOperator::Module => "%",
            VariantOperator::Power => "**",
            VariantOperator::ShiftLeft => "<<",
            VariantOperator::ShiftRight => ">>",
            VariantOperator::BitAnd => "&",
            VariantOperator::BitOr => "|",
            VariantOperator::BitXor => "^",
            VariantOperator::BitNegate => "~",
            VariantOperator::And => "and",
            VariantOperator::Or => "or",
            VariantOperator::Xor => "xor",
            VariantOperator::Not => "not",
            VariantOperator::In => "in",
        }
    }
}

/// `String % value`: Godot's `sprintf`-style formatting.
///
/// Supports `%s`, `%d`/`%i`, `%f`, `%x`, `%X`, `%o`, `%c`, `%v` and `%%` with an
/// optional width and precision (`%05d`, `%.2f`). An array right-hand side
/// supplies one value per specifier.
fn format_percent(template: &str, value: &Variant) -> Result<GString, String> {
    let values: Vec<Variant> = match value {
        Variant::Array(array) => array.to_vec(),
        other => vec![other.clone()],
    };
    let mut next = 0usize;
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '%' {
            out.push(character);
            continue;
        }
        if chars.peek() == Some(&'%') {
            chars.next();
            out.push('%');
            continue;
        }
        let mut spec = String::new();
        while let Some(&character) = chars.peek() {
            if character.is_ascii_alphabetic() {
                break;
            }
            spec.push(character);
            chars.next();
        }
        let Some(kind) = chars.next() else {
            return Err("Incomplete format specifier.".to_string());
        };
        let zero_pad = spec.starts_with('0');
        let spec = spec.trim_start_matches('0');
        let (width, precision) = match spec.split_once('.') {
            Some((width, precision)) => (width.parse().ok(), precision.parse().ok()),
            None => (spec.parse().ok(), None),
        };
        let value = values.get(next).cloned().unwrap_or(Variant::Nil);
        next += 1;
        let payload = match kind {
            's' => value.stringify(false),
            'v' => value.stringify(true),
            'd' | 'i' => format!("{}", value.as_int()),
            'f' => match precision {
                Some(precision) => format!("{:.precision$}", value.as_float()),
                None => format!("{:.6}", value.as_float()),
            },
            'x' => format!("{:x}", value.as_int()),
            'X' => format!("{:X}", value.as_int()),
            'o' => format!("{:o}", value.as_int()),
            'c' => char::from_u32(value.as_int() as u32)
                .unwrap_or('\u{fffd}')
                .to_string(),
            other => return Err(format!("Invalid format specifier '%{other}'.")),
        };
        match width {
            Some(width) if payload.chars().count() < width => {
                let padding = width - payload.chars().count();
                if zero_pad {
                    out.extend(std::iter::repeat_n('0', padding));
                } else {
                    out.extend(std::iter::repeat_n(' ', padding));
                }
                out.push_str(&payload);
            }
            _ => out.push_str(&payload),
        }
    }
    Ok(GString::from_utf8(&out))
}

/// Evaluates `a <op> b` with Godot's promotion rules.
pub fn evaluate(op: VariantOperator, a: &Variant, b: &Variant) -> Result<Variant, String> {
    use Variant as V;
    match op {
        VariantOperator::Equal => return Ok(V::Bool(a == b)),
        VariantOperator::NotEqual => return Ok(V::Bool(a != b)),
        VariantOperator::And => return Ok(V::Bool(a.as_bool() && b.as_bool())),
        VariantOperator::Or => return Ok(V::Bool(a.as_bool() || b.as_bool())),
        VariantOperator::Xor => return Ok(V::Bool(a.as_bool() != b.as_bool())),
        VariantOperator::In => {
            let found = match b {
                V::Dictionary(d) => d.has(a),
                V::Array(arr) => arr.has(a),
                V::String(s) => s.contains(&a.as_string().to_string()),
                V::StringName(s) => s.contains(&a.as_string().to_string()),
                V::PackedByteArray(arr) => matches!(a, V::Int(i) if arr.has(*i as u8)),
                V::PackedInt32Array(arr) => matches!(a, V::Int(i) if arr.has(*i as i32)),
                V::PackedInt64Array(arr) => matches!(a, V::Int(i) if arr.has(*i)),
                V::PackedStringArray(arr) => arr.has(a.as_string()),
                _ => return Err(format!("Invalid operands 'in': {} and {}", a.type_name(), b.type_name())),
            };
            return Ok(V::Bool(found));
        }
        _ => {}
    }

    if op == VariantOperator::Less
        || op == VariantOperator::LessEqual
        || op == VariantOperator::Greater
        || op == VariantOperator::GreaterEqual
    {
        let ord = compare(a, b)?;
        let result = match op {
            VariantOperator::Less => ord == std::cmp::Ordering::Less,
            VariantOperator::LessEqual => ord != std::cmp::Ordering::Greater,
            VariantOperator::Greater => ord == std::cmp::Ordering::Greater,
            _ => ord != std::cmp::Ordering::Less,
        };
        return Ok(V::Bool(result));
    }

    match op {
        VariantOperator::Negate => return Ok(match a {
            V::Int(i) => V::Int(-i),
            V::Float(f) => V::Float(-f),
            V::Vector2(v) => V::Vector2(-*v),
            V::Vector2i(v) => V::Vector2i(-*v),
            V::Vector3(v) => V::Vector3(-*v),
            V::Vector3i(v) => V::Vector3i(-*v),
            V::Vector4(v) => V::Vector4(-*v),
            V::Vector4i(v) => V::Vector4i(-*v),
            V::Color(c) => V::Color(Color::new(-c.r, -c.g, -c.b, -c.a)),
            _ => return Err(format!("Invalid operand for unary '-': {}", a.type_name())),
        }),
        VariantOperator::Positive => return Ok(a.clone()),
        VariantOperator::Not => return Ok(V::Bool(!a.as_bool())),
        VariantOperator::BitNegate => return Ok(match a {
            V::Int(i) => V::Int(!i),
            _ => return Err(format!("Invalid operand for unary '~': {}", a.type_name())),
        }),
        VariantOperator::BitAnd | VariantOperator::BitOr | VariantOperator::BitXor => {
            let (x, y) = (a.as_int(), b.as_int());
            return Ok(V::Int(match op {
                VariantOperator::BitAnd => x & y,
                VariantOperator::BitOr => x | y,
                _ => x ^ y,
            }))
        }
        VariantOperator::ShiftLeft => return Ok(V::Int(a.as_int() << (b.as_int() & 63))),
        VariantOperator::ShiftRight => return Ok(V::Int(a.as_int() >> (b.as_int() & 63))),
        VariantOperator::Power => {
            if let (V::Int(x), V::Int(y)) = (a, b) {
                if *y >= 0 {
                    return Ok(V::Int(x.wrapping_pow(*y as u32)));
                }
            }
            return Ok(V::Float(a.as_float().powf(b.as_float())));
        }
        VariantOperator::Module => {
            if let V::String(template) = a {
                return Ok(V::String(format_percent(template.as_str(), b)?));
            }
            if let (V::Int(x), V::Int(y)) = (a, b) {
                if *y == 0 {
                    return Err("Division by zero".to_string());
                }
                return Ok(V::Int(x.rem_euclid(*y)));
            }
            let y = b.as_float();
            if y == 0.0 {
                return Err("Division by zero".to_string());
            }
            return Ok(V::Float(a.as_float().rem_euclid(y)));
        }
        _ => {}
    }

    // Arithmetic.
    if let (V::String(x), _) = (a, b) {
        if op == VariantOperator::Add {
            let mut s = x.clone();
            let rhs = b.as_string();
            s += rhs.as_str();
            return Ok(V::String(s));
        }
    }
    if let (V::Array(x), V::Array(y)) = (a, b) {
        if op == VariantOperator::Add {
            let mut out = x.to_vec();
            out.extend(y.to_vec());
            return Ok(V::Array(Array::from_vec(out)));
        }
    }

    if let (V::Int(x), V::Int(y)) = (a, b) {
        return match op {
            VariantOperator::Add => Ok(V::Int(x.wrapping_add(*y))),
            VariantOperator::Subtract => Ok(V::Int(x.wrapping_sub(*y))),
            VariantOperator::Multiply => Ok(V::Int(x.wrapping_mul(*y))),
            VariantOperator::Divide => {
                if *y == 0 {
                    Err("Division by zero".to_string())
                } else {
                    Ok(V::Int(x.div_euclid(*y)))
                }
            }
            _ => Err(format!("Invalid operands for '{}'", op.symbol())),
        };
    }

    let numeric = |v: &Variant| -> Option<f64> {
        match v {
            V::Bool(b) => Some(*b as i64 as f64),
            V::Int(i) => Some(*i as f64),
            V::Float(f) => Some(*f),
            _ => None,
        }
    };

    if let (Some(x), Some(y)) = (numeric(a), numeric(b)) {
        return match op {
            VariantOperator::Add => Ok(V::Float(x + y)),
            VariantOperator::Subtract => Ok(V::Float(x - y)),
            VariantOperator::Multiply => Ok(V::Float(x * y)),
            VariantOperator::Divide => {
                if y == 0.0 {
                    Err("Division by zero".to_string())
                } else {
                    Ok(V::Float(x / y))
                }
            }
            _ => Err(format!("Invalid operands for '{}'", op.symbol())),
        };
    }

    // Vector/scalar and vector/vector arithmetic.
    macro_rules! vec_ops {
        ($variant:ident, $ty:ty) => {
            if let V::$variant(x) = a {
                let scalar_or_vec = match b {
                    V::$variant(y) => Some(*y),
                    V::Int(i) => Some(<$ty>::splat(*i as _)),
                    V::Float(f) => Some(<$ty>::splat(*f as _)),
                    V::Bool(bb) => Some(<$ty>::splat(*bb as i64 as _)),
                    _ => None,
                };
                if let Some(y) = scalar_or_vec {
                    return match op {
                        VariantOperator::Add => Ok(V::$variant(*x + y)),
                        VariantOperator::Subtract => Ok(V::$variant(*x - y)),
                        VariantOperator::Multiply => Ok(V::$variant(*x * y)),
                        VariantOperator::Divide => Ok(V::$variant(*x / y)),
                        _ => Err(format!("Invalid operands for '{}'", op.symbol())),
                    };
                }
            }
        };
    }
    vec_ops!(Vector2, Vector2);
    vec_ops!(Vector2i, Vector2i);
    vec_ops!(Vector3, Vector3);
    vec_ops!(Vector3i, Vector3i);
    vec_ops!(Vector4, Vector4);
    vec_ops!(Vector4i, Vector4i);

    if let (V::Color(x), V::Color(y)) = (a, b) {
        return match op {
            VariantOperator::Add => Ok(V::Color(Color::new(x.r + y.r, x.g + y.g, x.b + y.b, x.a + y.a))),
            VariantOperator::Subtract => Ok(V::Color(Color::new(x.r - y.r, x.g - y.g, x.b - y.b, x.a - y.a))),
            VariantOperator::Multiply => Ok(V::Color(Color::new(x.r * y.r, x.g * y.g, x.b * y.b, x.a * y.a))),
            _ => Err(format!("Invalid operands for '{}'", op.symbol())),
        };
    }

    Err(format!(
        "Invalid operands for '{}': {} and {}",
        op.symbol(),
        a.type_name(),
        b.type_name()
    ))
}

fn compare(a: &Variant, b: &Variant) -> Result<std::cmp::Ordering, String> {
    use Variant as V;
    match (a, b) {
        (V::Int(x), V::Int(y)) => Ok(x.cmp(y)),
        (V::Float(x), V::Float(y)) => x.partial_cmp(y).ok_or_else(|| "Cannot compare NaN".to_string()),
        (V::Int(x), V::Float(y)) => (*x as f64).partial_cmp(y).ok_or_else(|| "Cannot compare NaN".to_string()),
        (V::Float(x), V::Int(y)) => x.partial_cmp(&(*y as f64)).ok_or_else(|| "Cannot compare NaN".to_string()),
        (V::String(x), V::String(y)) => Ok(x.as_str().cmp(y.as_str())),
        (V::StringName(x), V::StringName(y)) => Ok(x.cmp(y)),
        (V::Bool(x), V::Bool(y)) => Ok(x.cmp(y)),
        _ => Err(format!(
            "Cannot compare values of type {} and {}",
            a.type_name(),
            b.type_name()
        )),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn percent_formatting_matches_godot() {
        use super::{evaluate, Array, GString, Variant, VariantOperator};
        let template = Variant::String(GString::from_utf8("hp %d/%d %s %.1f%%"));
        let args = Variant::Array(Array::from_vec(vec![
            Variant::Int(3),
            Variant::Int(10),
            Variant::String(GString::from_utf8("ok")),
            Variant::Float(12.34),
        ]));
        match evaluate(VariantOperator::Module, &template, &args) {
            Ok(Variant::String(text)) => assert_eq!(text.as_str(), "hp 3/10 ok 12.3%"),
            other => panic!("unexpected {other:?}"),
        }
    }

    use super::*;

    #[test]
    fn type_names_match_upstream_order() {
        assert_eq!(VariantType::Nil as u8, 0);
        assert_eq!(VariantType::Bool as u8, 1);
        assert_eq!(VariantType::String as u8, 4);
        assert_eq!(VariantType::Vector2 as u8, 5);
        assert_eq!(VariantType::Color as u8, 20);
        assert_eq!(VariantType::Array as u8, 28);
        assert_eq!(VariantType::PackedByteArray as u8, 29);
        assert_eq!(Variant::Nil.type_name(), "Nil");
        assert_eq!(Variant::Float(1.0).type_name(), "float");
    }

    #[test]
    fn truthiness() {
        assert!(!Variant::Nil.as_bool());
        assert!(Variant::Int(2).as_bool());
        assert!(!Variant::String(GString::from_utf8("")).as_bool());
        assert!(Variant::Array(Array::from_vec(vec![Variant::Int(1)])).as_bool());
    }

    #[test]
    fn stringification() {
        assert_eq!(Variant::Nil.stringify(false), "<null>");
        assert_eq!(Variant::Bool(true).stringify(false), "true");
        assert_eq!(Variant::Int(-4).stringify(false), "-4");
        assert_eq!(Variant::Float(1.0).stringify(false), "1.0");
        assert_eq!(Variant::Float(2.5).stringify(false), "2.5");
        assert_eq!(
            Variant::String(GString::from_utf8("hi")).stringify(true),
            "\"hi\""
        );
        let arr = Variant::Array(Array::from_vec(vec![
            Variant::Int(1),
            Variant::String(GString::from_utf8("x")),
        ]));
        assert_eq!(arr.stringify(false), "[1, \"x\"]");
        let dict = Dictionary::new();
        dict.insert(Variant::String(GString::from_utf8("a")), Variant::Int(1));
        assert_eq!(Variant::Dictionary(dict).stringify(false), "{\"a\": 1}");
    }

    #[test]
    fn integer_arithmetic_wraps_like_cpp() {
        assert_eq!(evaluate(VariantOperator::Add, &Variant::Int(2), &Variant::Int(3)).unwrap(), Variant::Int(5));
        assert_eq!(
            evaluate(VariantOperator::Multiply, &Variant::Int(i64::MAX), &Variant::Int(2)).unwrap(),
            Variant::Int(i64::MAX.wrapping_mul(2))
        );
        assert!(evaluate(VariantOperator::Divide, &Variant::Int(1), &Variant::Int(0)).is_err());
        assert_eq!(evaluate(VariantOperator::Module, &Variant::Int(-7), &Variant::Int(3)).unwrap(), Variant::Int(2));
    }

    #[test]
    fn numeric_promotion() {
        assert_eq!(
            evaluate(VariantOperator::Add, &Variant::Int(2), &Variant::Float(0.5)).unwrap(),
            Variant::Float(2.5)
        );
        assert_eq!(
            evaluate(VariantOperator::Divide, &Variant::Int(1), &Variant::Int(2)).unwrap(),
            Variant::Int(0)
        );
        assert_eq!(Variant::Int(2), Variant::Float(2.0));
    }

    #[test]
    fn vector_arithmetic() {
        let v = Variant::Vector2(Vector2::new(1.0, 2.0));
        assert_eq!(
            evaluate(VariantOperator::Add, &v, &Variant::Float(1.0)).unwrap(),
            Variant::Vector2(Vector2::new(2.0, 3.0))
        );
        assert_eq!(
            evaluate(VariantOperator::Multiply, &v, &v).unwrap(),
            Variant::Vector2(Vector2::new(1.0, 4.0))
        );
        assert_eq!(
            evaluate(VariantOperator::Negate, &v, &Variant::Nil).unwrap(),
            Variant::Vector2(Vector2::new(-1.0, -2.0))
        );
    }

    #[test]
    fn string_concat_and_containment() {
        let a = Variant::String(GString::from_utf8("foo"));
        let b = Variant::Int(1);
        assert_eq!(evaluate(VariantOperator::Add, &a, &b).unwrap(), Variant::String(GString::from_utf8("foo1")));
        assert_eq!(
            evaluate(VariantOperator::In, &Variant::String(GString::from_utf8("oo")), &a).unwrap(),
            Variant::Bool(true)
        );
        let arr = Variant::Array(Array::from_vec(vec![Variant::Int(1), Variant::Int(2)]));
        assert_eq!(evaluate(VariantOperator::In, &Variant::Int(2), &arr).unwrap(), Variant::Bool(true));
    }

    #[test]
    fn comparisons() {
        assert_eq!(
            evaluate(VariantOperator::Less, &Variant::Int(1), &Variant::Float(2.0)).unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            evaluate(VariantOperator::GreaterEqual, &Variant::String(GString::from_utf8("b")), &Variant::String(GString::from_utf8("a"))).unwrap(),
            Variant::Bool(true)
        );
    }

    #[test]
    fn array_and_dictionary_are_reference_types() {
        let a = Array::new();
        let b = a.clone();
        a.push_back(Variant::Int(1));
        assert_eq!(b.size(), 1);
        let d = Dictionary::new();
        let e = d.clone();
        d.insert(Variant::Int(1), Variant::Int(2));
        assert_eq!(e.get(&Variant::Int(1)), Some(Variant::Int(2)));
        // Insertion order is preserved.
        let keys = e.keys();
        assert_eq!(keys[0], Variant::Int(1));
    }

    #[test]
    fn dictionary_operations() {
        let d = Dictionary::new();
        d.insert(Variant::String(GString::from_utf8("x")), Variant::Int(1));
        d.insert(Variant::String(GString::from_utf8("y")), Variant::Int(2));
        assert!(d.has(&Variant::String(GString::from_utf8("x"))));
        assert_eq!(d.size(), 2);
        assert!(d.erase(&Variant::String(GString::from_utf8("x"))));
        assert_eq!(d.keys(), vec![Variant::String(GString::from_utf8("y"))]);
    }

    #[test]
    fn signals_connect_emit_disconnect() {
        let sig = Signal::new(7, "pressed");
        let calls = Arc::new(Mutex::new(0));
        let calls2 = calls.clone();
        let cb = Callable::custom(move |args: &[Variant]| {
            *calls2.lock().unwrap() += args[0].as_int();
            Variant::Nil
        });
        sig.connect(cb.clone());
        assert!(sig.is_connected(&cb));
        sig.emit(&[Variant::Int(3)]);
        assert_eq!(*calls.lock().unwrap(), 3);
        assert!(sig.disconnect(&cb));
        sig.emit(&[Variant::Int(3)]);
        assert_eq!(*calls.lock().unwrap(), 3);
    }

    #[test]
    fn packed_arrays_are_values() {
        let mut a = PackedInt32Array::new();
        a.push_back(1);
        let mut b = a.clone();
        b.push_back(2);
        assert_eq!(a.size(), 1);
        assert_eq!(b.size(), 2);
    }
}
