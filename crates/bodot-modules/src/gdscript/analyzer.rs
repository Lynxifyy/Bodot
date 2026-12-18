//! GDScript 2.0 analyzer, first pass (`modules/gdscript/gdscript_analyzer.cpp`).
//!
//! This pass builds class and function symbol tables, resolves identifiers,
//! infers expression types, and reports the semantic errors that do not need
//! full generic-type solving: unknown identifiers, use before declaration,
//! duplicate locals, assignment to constants, declared-type mismatches for
//! known expressions, return-type mismatches and argument-count errors for
//! user functions and native `ClassDB` methods.
//!
//! Upstream stores the inferred type on every `ExpressionNode`. Bodot's AST is
//! immutable, so [`Analysis`] keeps a side table keyed by node address; it is
//! valid while the [`Script`] it was computed from stays alive (moving the
//! `Script` value does not move its heap-allocated nodes).

use super::ast::*;
use super::class_cache::ClassCache;
use super::native_classes::is_native_class;
use bodot_core::object::class_db;
use bodot_core::variant::{Variant, VariantType};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const NARROWING_WARNING: &str =
    "Narrowing conversion (float is converted to int and loses precision).";
const INTEGER_DIVISION_WARNING: &str = "Integer division. Decimal part will be discarded.";
const REDUNDANT_AWAIT_WARNING: &str =
    "\"await\" keyword is unnecessary because the expression isn't a coroutine nor a signal.";
const MISSING_AWAIT_WARNING: &str =
    "\"await\" keyword might be desired because the expression is a coroutine.";
const INT_AS_ENUM_WARNING: &str =
    "Integer used when an enum value is expected. If this is intended, cast the integer to the enum type using the \"as\" keyword.";
const ASSERT_TRUE_WARNING: &str =
    "Assert statement is redundant because the expression is always true.";
const ASSERT_FALSE_WARNING: &str =
    "Assert statement will raise an error because the expression is always false.";

/// A GDScript static type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GDScriptType {
    /// `Variant`: no static type.
    Variant,
    Nil,
    Void,
    Bool,
    Int,
    Float,
    String,
    StringName,
    NodePath,
    Vector2,
    Vector2i,
    Vector3,
    Vector3i,
    Vector4,
    Vector4i,
    Rect2,
    Rect2i,
    Transform2D,
    Transform3D,
    Plane,
    Quaternion,
    Aabb,
    Basis,
    Projection,
    Color,
    Rid,
    Callable,
    Signal,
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
    Array(Option<Box<GDScriptType>>),
    Dictionary(Option<Box<GDScriptType>>, Option<Box<GDScriptType>>),
    /// A named class: native (`ClassDB`), script class or unknown name.
    Object(String),
    Enum(String),
    /// Type not known yet; never reported as an error to avoid cascades.
    Unknown,
}

impl Default for GDScriptType {
    fn default() -> Self {
        GDScriptType::Variant
    }
}

impl GDScriptType {
    pub fn array_of(element: GDScriptType) -> Self {
        GDScriptType::Array(Some(Box::new(element)))
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, GDScriptType::Unknown | GDScriptType::Variant)
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, GDScriptType::Int | GDScriptType::Float)
    }

    /// True when a value of `self` may be stored where `target` is expected.
    pub fn is_assignable_to(&self, target: &GDScriptType) -> bool {
        use GDScriptType::*;
        if self == target || self.is_unknown() || target.is_unknown() {
            return true;
        }
        match (self, target) {
            (Nil, Object(_) | Array(_) | Dictionary(_, _) | Callable | Signal | NodePath) => true,
            (Int, Float) => true,
            (Float, Int) => true,
            (Enum(_), Int) => true,
            (Int, Enum(_)) => true,
            (Array(Some(inner)), Array(Some(want))) => inner.is_assignable_to(want),
            (Array(_), Array(None)) => true,
            (Array(None), Array(Some(_))) => true,
            (Dictionary(_, _), Dictionary(None, None)) => true,
            (Dictionary(None, None), Dictionary(_, _)) => true,
            (Object(_), Object(want)) => match self {
                Object(have) => {
                    let db = class_db();
                    // Without metadata (native class not implemented yet, or a
                    // script class from another file) stay optimistic.
                    !db.class_exists(have)
                        || !db.class_exists(want)
                        || class_inherits(have, want)
                }
                _ => false,
            },
            _ => false,
        }
    }
}

impl std::fmt::Display for GDScriptType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use GDScriptType::*;
        match self {
            Variant => write!(f, "Variant"),
            Nil => write!(f, "null"),
            Void => write!(f, "void"),
            Bool => write!(f, "bool"),
            Int => write!(f, "int"),
            Float => write!(f, "float"),
            String => write!(f, "String"),
            StringName => write!(f, "StringName"),
            NodePath => write!(f, "NodePath"),
            Vector2 => write!(f, "Vector2"),
            Vector2i => write!(f, "Vector2i"),
            Vector3 => write!(f, "Vector3"),
            Vector3i => write!(f, "Vector3i"),
            Vector4 => write!(f, "Vector4"),
            Vector4i => write!(f, "Vector4i"),
            Rect2 => write!(f, "Rect2"),
            Rect2i => write!(f, "Rect2i"),
            Transform2D => write!(f, "Transform2D"),
            Transform3D => write!(f, "Transform3D"),
            Plane => write!(f, "Plane"),
            Quaternion => write!(f, "Quaternion"),
            Aabb => write!(f, "AABB"),
            Basis => write!(f, "Basis"),
            Projection => write!(f, "Projection"),
            Color => write!(f, "Color"),
            Rid => write!(f, "RID"),
            Callable => write!(f, "Callable"),
            Signal => write!(f, "Signal"),
            PackedByteArray => write!(f, "PackedByteArray"),
            PackedInt32Array => write!(f, "PackedInt32Array"),
            PackedInt64Array => write!(f, "PackedInt64Array"),
            PackedFloat32Array => write!(f, "PackedFloat32Array"),
            PackedFloat64Array => write!(f, "PackedFloat64Array"),
            PackedStringArray => write!(f, "PackedStringArray"),
            PackedVector2Array => write!(f, "PackedVector2Array"),
            PackedVector3Array => write!(f, "PackedVector3Array"),
            PackedColorArray => write!(f, "PackedColorArray"),
            PackedVector4Array => write!(f, "PackedVector4Array"),
            Array(None) => write!(f, "Array"),
            Array(Some(element)) => write!(f, "Array[{element}]"),
            Dictionary(None, None) => write!(f, "Dictionary"),
            Dictionary(Some(key), Some(value)) => write!(f, "Dictionary[{key}, {value}]"),
            Dictionary(Some(key), None) => write!(f, "Dictionary[{key}, Variant]"),
            Dictionary(None, Some(value)) => write!(f, "Dictionary[Variant, {value}]"),
            Object(name) => write!(f, "{name}"),
            Enum(name) => write!(f, "{name}"),
            Unknown => write!(f, "<unknown>"),
        }
    }
}

/// Maps a `Variant` runtime type to its GDScript type.
pub fn type_from_variant_type(type_: VariantType) -> GDScriptType {
    use GDScriptType::*;
    match type_ {
        VariantType::Nil => Nil,
        VariantType::Bool => Bool,
        VariantType::Int => Int,
        VariantType::Float => Float,
        VariantType::String => String,
        VariantType::Vector2 => Vector2,
        VariantType::Vector2i => Vector2i,
        VariantType::Rect2 => Rect2,
        VariantType::Rect2i => Rect2i,
        VariantType::Vector3 => Vector3,
        VariantType::Vector3i => Vector3i,
        VariantType::Transform2D => Transform2D,
        VariantType::Vector4 => Vector4,
        VariantType::Vector4i => Vector4i,
        VariantType::Plane => Plane,
        VariantType::Quaternion => Quaternion,
        VariantType::Aabb => Aabb,
        VariantType::Basis => Basis,
        VariantType::Transform3D => Transform3D,
        VariantType::Projection => Projection,
        VariantType::Color => Color,
        VariantType::StringName => StringName,
        VariantType::NodePath => NodePath,
        VariantType::Rid => Rid,
        VariantType::Object => Object("Object".to_string()),
        VariantType::Callable => Callable,
        VariantType::Signal => Signal,
        VariantType::Dictionary => Dictionary(None, None),
        VariantType::Array => Array(None),
        VariantType::PackedByteArray => PackedByteArray,
        VariantType::PackedInt32Array => PackedInt32Array,
        VariantType::PackedInt64Array => PackedInt64Array,
        VariantType::PackedFloat32Array => PackedFloat32Array,
        VariantType::PackedFloat64Array => PackedFloat64Array,
        VariantType::PackedStringArray => PackedStringArray,
        VariantType::PackedVector2Array => PackedVector2Array,
        VariantType::PackedVector3Array => PackedVector3Array,
        VariantType::PackedColorArray => PackedColorArray,
        VariantType::PackedVector4Array => PackedVector4Array,
    }
}

/// Type of a literal value.
pub fn type_from_variant(value: &Variant) -> GDScriptType {
    use GDScriptType as T;
    match value {
        Variant::Nil => T::Nil,
        Variant::Bool(_) => T::Bool,
        Variant::Int(_) => T::Int,
        Variant::Float(_) => T::Float,
        Variant::String(_) => T::String,
        Variant::StringName(_) => T::StringName,
        Variant::NodePath(_) => T::NodePath,
        Variant::Vector2(_) => T::Vector2,
        Variant::Vector2i(_) => T::Vector2i,
        Variant::Rect2(_) => T::Rect2,
        Variant::Rect2i(_) => T::Rect2i,
        Variant::Vector3(_) => T::Vector3,
        Variant::Vector3i(_) => T::Vector3i,
        Variant::Transform2D(_) => T::Transform2D,
        Variant::Vector4(_) => T::Vector4,
        Variant::Vector4i(_) => T::Vector4i,
        Variant::Plane(_) => T::Plane,
        Variant::Quaternion(_) => T::Quaternion,
        Variant::Aabb(_) => T::Aabb,
        Variant::Basis(_) => T::Basis,
        Variant::Transform3D(_) => T::Transform3D,
        Variant::Projection(_) => T::Projection,
        Variant::Color(_) => T::Color,
        Variant::Rid(_) => T::Rid,
        Variant::Object(_) => T::Object("Object".to_string()),
        Variant::Callable(_) => T::Callable,
        Variant::Signal(_) => T::Signal,
        Variant::Dictionary(_) => T::Dictionary(None, None),
        Variant::Array(_) => T::Array(None),
        Variant::PackedByteArray(_) => T::PackedByteArray,
        Variant::PackedInt32Array(_) => T::PackedInt32Array,
        Variant::PackedInt64Array(_) => T::PackedInt64Array,
        Variant::PackedFloat32Array(_) => T::PackedFloat32Array,
        Variant::PackedFloat64Array(_) => T::PackedFloat64Array,
        Variant::PackedStringArray(_) => T::PackedStringArray,
        Variant::PackedVector2Array(_) => T::PackedVector2Array,
        Variant::PackedVector3Array(_) => T::PackedVector3Array,
        Variant::PackedColorArray(_) => T::PackedColorArray,
        Variant::PackedVector4Array(_) => T::PackedVector4Array,
    }
}

/// Builtin type names, as written in annotations.
pub fn builtin_type(name: &str) -> Option<GDScriptType> {
    use GDScriptType::*;
    Some(match name {
        "Variant" => Variant,
        "void" => Void,
        "bool" => Bool,
        "int" => Int,
        "float" => Float,
        "String" => String,
        "StringName" => StringName,
        "NodePath" => NodePath,
        "Vector2" => Vector2,
        "Vector2i" => Vector2i,
        "Vector3" => Vector3,
        "Vector3i" => Vector3i,
        "Vector4" => Vector4,
        "Vector4i" => Vector4i,
        "Rect2" => Rect2,
        "Rect2i" => Rect2i,
        "Transform2D" => Transform2D,
        "Transform3D" => Transform3D,
        "Plane" => Plane,
        "Quaternion" => Quaternion,
        "AABB" => Aabb,
        "Basis" => Basis,
        "Projection" => Projection,
        "Color" => Color,
        "RID" => Rid,
        "Callable" => Callable,
        "Signal" => Signal,
        "PackedByteArray" => PackedByteArray,
        "PackedInt32Array" => PackedInt32Array,
        "PackedInt64Array" => PackedInt64Array,
        "PackedFloat32Array" => PackedFloat32Array,
        "PackedFloat64Array" => PackedFloat64Array,
        "PackedStringArray" => PackedStringArray,
        "PackedVector2Array" => PackedVector2Array,
        "PackedVector3Array" => PackedVector3Array,
        "PackedColorArray" => PackedColorArray,
        "PackedVector4Array" => PackedVector4Array,
        "Array" => Array(None),
        "Dictionary" => Dictionary(None, None),
        _ => return None,
    })
}

/// `true` when `child` is `ancestor` or inherits from it in `ClassDB`.
pub fn class_inherits(child: &str, ancestor: &str) -> bool {
    if child == ancestor {
        return true;
    }
    let db = class_db();
    let mut current = db.get_parent_class(child).map(|name| name.to_string());
    let mut guard = 0;
    while let Some(name) = current {
        if name == ancestor {
            return true;
        }
        guard += 1;
        if guard > 64 {
            break;
        }
        current = db.get_parent_class(&name).map(|name| name.to_string());
    }
    false
}

/// A global singleton exposed by the engine (`Input`, `Engine`, ...).
pub fn global_singleton(name: &str) -> Option<GDScriptType> {
    super::builtins::global_singleton(name)
}

/// Signature of a GDScript builtin (utility) function: min/max arguments and
/// return type. Unknown functions are not reported so that the partial builtin
/// surface does not produce false positives.
pub fn builtin_function(name: &str) -> Option<(usize, usize, GDScriptType)> {
    if let Some(entry) = super::builtins::global_function(name) {
        return Some(entry);
    }
    language_function(name)
}

/// Constructors and keywords that are not part of `@GlobalScope.xml`.
fn language_function(name: &str) -> Option<(usize, usize, GDScriptType)> {
    use GDScriptType::*;
    Some(match name {
        "int" => (0, 1, Int),
        "float" => (0, 1, Float),
        "bool" => (0, 1, Bool),
        "String" => (0, 1, String),
        "StringName" => (0, 1, StringName),
        "NodePath" => (0, 1, NodePath),
        "range" => (1, 3, Array(None)),
        _ => return None,
    })
}

/// What a symbol names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolKind {
    Variable,
    Constant,
    Parameter,
    Function,
    Signal,
    Enum,
    EnumValue,
    Class,
}

/// One parameter of a function or signal.
#[derive(Clone, Debug)]
pub struct ParameterInfo {
    pub name: String,
    pub type_: GDScriptType,
    pub has_default: bool,
}

/// The parts of a function needed to type-check calls.
#[derive(Clone, Debug, Default)]
pub struct FunctionSignature {
    pub parameters: Vec<ParameterInfo>,
    pub rest: bool,
    pub return_type: GDScriptType,
    pub is_coroutine: bool,
    pub has_return_type: bool,
}

impl FunctionSignature {
    pub fn from_function(function: &FunctionNode) -> Self {
        Self {
            parameters: function
                .parameters
                .iter()
                .map(|parameter| ParameterInfo {
                    name: parameter.name.clone(),
                    type_: parameter
                        .type_
                        .as_ref()
                        .map(type_from_node)
                        .unwrap_or(GDScriptType::Unknown),
                    has_default: parameter.default_value.is_some(),
                })
                .collect(),
            rest: function.rest_parameter.is_some(),
            return_type: function
                .return_type
                .as_ref()
                .map(type_from_node)
                .unwrap_or(GDScriptType::Unknown),
            is_coroutine: function.is_coroutine,
            has_return_type: function.return_type.is_some(),
        }
    }

    pub fn min_args(&self) -> usize {
        self.parameters
            .iter()
            .filter(|parameter| !parameter.has_default)
            .count()
    }

    pub fn max_args(&self) -> usize {
        if self.rest {
            usize::MAX
        } else {
            self.parameters.len()
        }
    }
}

/// A name visible in a scope.
#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub type_: GDScriptType,
    pub line: i32,
    pub is_static: bool,
    pub signature: Option<FunctionSignature>,
}

/// Result of the analyzer pass.
pub struct Analysis {
    pub errors: Vec<ParseError>,
    pub warnings: Vec<ParseError>,
    pub class_name: Option<String>,
    /// Class-level symbols (members, signals, enums, inner classes).
    pub members: BTreeMap<String, Symbol>,
    /// Inferred type per expression node, keyed by node address.
    pub types: HashMap<usize, GDScriptType>,
}

impl Analysis {
    /// The inferred type of `expr`, if it belongs to the analyzed script.
    pub fn type_of(&self, expr: &Expr) -> Option<&GDScriptType> {
        self.types.get(&expr_key(expr))
    }

    pub fn member(&self, name: &str) -> Option<&Symbol> {
        self.members.get(name)
    }
}

fn expr_key(expr: &Expr) -> usize {
    expr as *const Expr as usize
}

/// Resolves a type annotation.
pub fn type_from_node(node: &TypeNode) -> GDScriptType {
    if node.is_void {
        return GDScriptType::Void;
    }
    let Some(base) = node.chain.first() else {
        return GDScriptType::Unknown;
    };
    if let Some(builtin) = builtin_type(base) {
        return match builtin {
            GDScriptType::Array(_) => match node.container_types.as_slice() {
                [element] => GDScriptType::array_of(type_from_node(element)),
                _ => GDScriptType::Array(None),
            },
            GDScriptType::Dictionary(_, _) => match node.container_types.as_slice() {
                [key, value] => GDScriptType::Dictionary(
                    Some(Box::new(type_from_node(key))),
                    Some(Box::new(type_from_node(value))),
                ),
                _ => GDScriptType::Dictionary(None, None),
            },
            other => other,
        };
    }
    GDScriptType::Object(node.chain.join("."))
}

/// Analyzes `script` and returns the inferred types plus diagnostics.
pub fn analyze(script: &Script) -> Analysis {
    Analyzer::new(ClassCache::default()).run(script)
}

/// Like [`analyze`], resolving `class_name` declarations from `cache`.
pub fn analyze_with_class_cache(script: &Script, cache: &ClassCache) -> Analysis {
    Analyzer::new(cache.clone()).run(script)
}

/// One block scope, with the set of names looked up inside it.
struct Scope {
    symbols: BTreeMap<String, Symbol>,
    used: BTreeSet<String>,
}

struct Analyzer {
    errors: Vec<ParseError>,
    warnings: Vec<ParseError>,
    types: HashMap<usize, GDScriptType>,
    class_symbols: BTreeMap<String, Symbol>,
    nested: BTreeMap<String, BTreeMap<String, Symbol>>,
    scopes: Vec<Scope>,
    class_cache: ClassCache,
    used_signals: BTreeSet<String>,
    used_members: BTreeSet<String>,
    in_await: bool,
    current_function: String,
    class_name: String,
    current_line: i32,
    current_return: Option<GDScriptType>,
    is_static: bool,
    /// The script extends something, so unknown names may be inherited from a
    /// parent script the analyzer cannot see; the VM resolves them at runtime.
    has_parent: bool,
}

impl Analyzer {
    fn new(class_cache: ClassCache) -> Self {
        Self {
            errors: Vec::new(),
            warnings: Vec::new(),
            types: HashMap::new(),
            class_symbols: BTreeMap::new(),
            nested: BTreeMap::new(),
            scopes: Vec::new(),
            class_cache,
            used_signals: BTreeSet::new(),
            used_members: BTreeSet::new(),
            in_await: false,
            current_function: String::new(),
            class_name: String::new(),
            current_line: 1,
            current_return: None,
            is_static: false,
            has_parent: false,
        }
    }

    fn run(mut self, script: &Script) -> Analysis {
        self.class_name = script
            .class
            .name
            .clone()
            .unwrap_or_else(|| "<anonymous>".to_string());
        if script.class.members.is_empty()
            && script.class.name.is_none()
            && script.class.extends_path.is_none()
            && script.class.extends_chain.is_empty()
        {
            self.warn_at(1, "Empty script file.");
        }
        self.has_parent = script.class.extends_used;
        self.collect_nested(&script.class);
        self.class_symbols = self.collect_symbols(&script.class);
        self.analyze_body(&script.class);
        let unused_signals: Vec<(String, i32)> = self
            .class_symbols
            .iter()
            .filter(|(name, symbol)| {
                symbol.kind == SymbolKind::Signal
                    && !self.used_signals.contains(*name)
                    && !name.starts_with('_')
            })
            .map(|(name, symbol)| (name.clone(), symbol.line))
            .collect();
        for (name, line) in unused_signals {
            self.warn_at(
                line,
                format!(
                    "The signal \"{name}\" is declared but never explicitly used in the class."
                ),
            );
        }
        let unused_private: Vec<(String, i32)> = self
            .class_symbols
            .iter()
            .filter(|(name, symbol)| {
                symbol.kind == SymbolKind::Variable
                    && name.starts_with('_')
                    && !self.used_members.contains(*name)
            })
            .map(|(name, symbol)| (name.clone(), symbol.line))
            .collect();
        for (name, line) in unused_private {
            self.warn_at(
                line,
                format!("The class variable \"{name}\" is declared but never used in the class."),
            );
        }
        Analysis {
            errors: self.errors,
            warnings: self.warnings,
            class_name: script.class.name.clone(),
            members: self.class_symbols,
            types: self.types,
        }
    }

    fn collect_nested(&mut self, class: &ClassNode) {
        for member in &class.members {
            if let Member::Class(inner) = member {
                let name = inner.name.clone().unwrap_or_default();
                let symbols = self.collect_symbols(inner);
                self.nested.insert(name, symbols);
                self.collect_nested(inner);
            }
        }
    }

    fn collect_symbols(&self, class: &ClassNode) -> BTreeMap<String, Symbol> {
        let mut symbols = BTreeMap::new();
        for member in &class.members {
            if let Member::Enum(enum_node) = member {
                for value in &enum_node.values {
                    symbols.entry(value.name.clone()).or_insert(Symbol {
                        name: value.name.clone(),
                        kind: SymbolKind::EnumValue,
                        type_: GDScriptType::Int,
                        line: value.line,
                        is_static: true,
                        signature: None,
                    });
                }
            }
            if let Some(symbol) = symbol_for_member(member) {
                symbols.entry(symbol.name.clone()).or_insert(symbol);
            }
        }
        symbols
    }

    fn analyze_body(&mut self, class: &ClassNode) {
        for member in &class.members {
            match member {
                Member::Variable(variable) => {
                    self.current_line = variable.line;
                    if let Some(node) = &variable.type_ {
                        if matches!(self.type_of_node(node), GDScriptType::Enum(_))
                            && variable.initializer.is_none()
                        {
                            self.warn(enum_default_warning(&variable.name));
                        }
                        if matches!(
                            variable.initializer.as_ref().and_then(|expr| expr.as_literal()),
                            Some(Variant::Int(_))
                        ) && matches!(self.type_of_node(node), GDScriptType::Enum(_))
                        {
                            self.warn(INT_AS_ENUM_WARNING);
                        }
                    }
                    self.push_scope();
                    if let Some(initializer) = &variable.initializer {
                        let inferred = self.infer(initializer);
                        self.check_declaration(
                            variable.type_.as_ref(),
                            &inferred,
                            &variable.name,
                            "variable",
                        );
                    }
                    if let Some(setter) = &variable.setter {
                        self.analyze_function(setter);
                    }
                    if let Some(getter) = &variable.getter {
                        self.analyze_function(getter);
                    }
                    if variable.property == PropertyKind::SetGet {
                        self.check_property(variable);
                    }
                    self.pop_scope();
                }
                Member::Constant(constant) => {
                    self.current_line = constant.line;
                    if let Some(value) = &constant.value {
                        let inferred = self.infer(value);
                        self.check_declaration(
                            constant.type_.as_ref(),
                            &inferred,
                            &constant.name,
                            "constant",
                        );
                    }
                }
                Member::Function(function) => {
                    self.current_line = function.line;
                    self.analyze_function(function);
                }
                Member::Class(inner) => {
                    let saved_symbols = std::mem::take(&mut self.class_symbols);
                    let saved_name = std::mem::replace(
                        &mut self.class_name,
                        inner.name.clone().unwrap_or_default(),
                    );
                    self.class_symbols = self.nested.get(&self.class_name).cloned().unwrap_or_default();
                    self.analyze_body(inner);
                    self.class_symbols = saved_symbols;
                    self.class_name = saved_name;
                }
                Member::Enum(enum_node) => {
                    for value in &enum_node.values {
                        if let Some(expr) = &value.value {
                            self.current_line = value.line;
                            self.infer(expr);
                        }
                    }
                }
                Member::Signal(signal) => {
                    for parameter in &signal.parameters {
                        if let Some(default) = &parameter.default_value {
                            self.infer(default);
                        }
                    }
                }
                Member::EnumValue(_) => {}
            }
        }
    }

    fn analyze_function(&mut self, function: &FunctionNode) {
        let saved_return = self.current_return.clone();
        let saved_static = self.is_static;
        let saved_line = self.current_line;
        let saved_function = std::mem::replace(
            &mut self.current_function,
            function
                .name
                .clone()
                .unwrap_or_else(|| "<anonymous lambda>".to_string()),
        );

        self.current_line = function.line;
        self.current_return = Some(
            function
                .return_type
                .as_ref()
                .map(|node| self.type_of_node(node))
                .unwrap_or(GDScriptType::Unknown),
        );
        self.is_static = function.is_static;
        self.push_scope();

        for parameter in &function.parameters {
            let type_ = parameter
                .type_
                .as_ref()
                .map(|node| self.type_of_node(node))
                .unwrap_or(GDScriptType::Variant);
            if let Some(default) = &parameter.default_value {
                self.infer(default);
            }
            self.declare(Symbol {
                name: parameter.name.clone(),
                kind: SymbolKind::Parameter,
                type_,
                line: parameter.line,
                is_static: false,
                signature: None,
            });
        }
        if let Some(rest) = &function.rest_parameter {
            self.declare(Symbol {
                name: rest.name.clone(),
                kind: SymbolKind::Parameter,
                type_: GDScriptType::Array(None),
                line: rest.line,
                is_static: false,
                signature: None,
            });
        }

        if let Some(body) = &function.body {
            self.walk_suite(body);
        }

        self.pop_scope();
        self.current_return = saved_return;
        self.is_static = saved_static;
        self.current_line = saved_line;
        self.current_function = saved_function;
    }

    fn push_scope(&mut self) {
        self.scopes.push(Scope {
            symbols: BTreeMap::new(),
            used: BTreeSet::new(),
        });
    }

    fn pop_scope(&mut self) {
        let Some(scope) = self.scopes.pop() else {
            return;
        };
        for (name, symbol) in &scope.symbols {
            if scope.used.contains(name) || name.starts_with('_') {
                continue;
            }
            let message = match symbol.kind {
                SymbolKind::Parameter => format!(
                    "The parameter \"{name}\" is unused in this function. To indicate that this is intentional, prefix it with an underscore like \"_{name}\"."
                ),
                SymbolKind::Constant => format!(
                    "The local constant \"{name}\" is declared but never used in the block. To indicate that this is intentional, prefix it with an underscore like \"_{name}\"."
                ),
                SymbolKind::Variable => format!(
                    "The local variable \"{name}\" is declared but never used in the block. To indicate that this is intentional, prefix it with an underscore like \"_{name}\"."
                ),
                _ => continue,
            };
            self.warn_at(symbol.line, message);
        }
    }

    fn declare(&mut self, symbol: Symbol) {
        let Some(scope) = self.scopes.last() else {
            return;
        };
        if scope.symbols.contains_key(&symbol.name) {
            let name = symbol.name.clone();
            self.error(format!(
                "There is already a variable named \"{name}\" declared in this scope."
            ));
            return;
        }
        let name = symbol.name.clone();
        let line = symbol.line;
        if !name.starts_with('_') {
            if let Some(existing) = self
                .scopes
                .iter()
                .rev()
                .skip(1)
                .find_map(|scope| scope.symbols.get(&name))
            {
                self.warn_at(
                    line,
                    format!(
                        "The local variable \"{name}\" is shadowing an already-declared variable at line {}.",
                        existing.line
                    ),
                );
            } else if self.class_symbols.contains_key(&name) {
                self.warn_at(
                    line,
                    format!(
                        "The local variable \"{name}\" is shadowing an already-declared class member."
                    ),
                );
            } else if let Some(global_kind) = shadowed_global_kind(&name, &self.class_cache) {
                let context = match symbol.kind {
                    SymbolKind::Parameter => "parameter",
                    SymbolKind::Constant => "constant",
                    _ => "local variable",
                };
                self.warn_at(
                    line,
                    format!("The {context} \"{name}\" has the same name as a {global_kind}."),
                );
            }
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.symbols.insert(name, symbol);
        }
    }

    fn lookup(&mut self, name: &str) -> Option<Symbol> {
        for index in (0..self.scopes.len()).rev() {
            if self.scopes[index].symbols.contains_key(name) {
                self.scopes[index].used.insert(name.to_string());
                return self.scopes[index].symbols.get(name).cloned();
            }
        }
        if let Some(symbol) = self.class_symbols.get(name).cloned() {
            match symbol.kind {
                SymbolKind::Signal => {
                    self.used_signals.insert(name.to_string());
                }
                SymbolKind::Variable | SymbolKind::Constant => {
                    self.used_members.insert(name.to_string());
                }
                _ => {}
            }
            return Some(symbol);
        }
        if name == self.class_name {
            return Some(Symbol {
                name: name.to_string(),
                kind: SymbolKind::Class,
                type_: GDScriptType::Object(name.to_string()),
                line: 0,
                is_static: true,
                signature: None,
            });
        }
        if let Some(singleton) = global_singleton(name) {
            return Some(Symbol {
                name: name.to_string(),
                kind: SymbolKind::Variable,
                type_: singleton,
                line: 0,
                is_static: true,
                signature: None,
            });
        }
        if builtin_function(name).is_some() {
            return Some(Symbol {
                name: name.to_string(),
                kind: SymbolKind::Function,
                type_: GDScriptType::Callable,
                line: 0,
                is_static: true,
                signature: None,
            });
        }
        if let Some(type_) = global_constant(name) {
            return Some(Symbol {
                name: name.to_string(),
                kind: SymbolKind::Constant,
                type_,
                line: 0,
                is_static: true,
                signature: None,
            });
        }
        if let Some(type_) = builtin_type(name) {
            return Some(Symbol {
                name: name.to_string(),
                kind: SymbolKind::Class,
                type_,
                line: 0,
                is_static: true,
                signature: None,
            });
        }
        if self.class_cache.contains(name) || is_native_class(name) || class_db().class_exists(name) {
            return Some(Symbol {
                name: name.to_string(),
                kind: SymbolKind::Class,
                type_: GDScriptType::Object(name.to_string()),
                line: 0,
                is_static: true,
                signature: None,
            });
        }
        None
    }

    fn error(&mut self, message: impl Into<String>) {
        self.errors
            .push(ParseError::new(message, self.current_line, 1));
    }

    fn warn_at(&mut self, line: i32, message: impl Into<String>) {
        self.warnings.push(ParseError::new(message, line, 1));
    }

    fn warn(&mut self, message: impl Into<String>) {
        self.warnings
            .push(ParseError::new(message, self.current_line, 1));
    }

    /// Like `type_from_node`, but resolves enum names declared in this class.
    fn type_of_node(&self, node: &TypeNode) -> GDScriptType {
        let base = type_from_node(node);
        if let GDScriptType::Object(name) = &base {
            if self
                .class_symbols
                .get(name)
                .is_some_and(|symbol| symbol.kind == SymbolKind::Enum)
            {
                return GDScriptType::Enum(name.clone());
            }
        }
        base
    }

    fn check_declaration(
        &mut self,
        declared: Option<&TypeNode>,
        inferred: &GDScriptType,
        name: &str,
        kind: &str,
    ) {
        let Some(node) = declared else {
            return;
        };
        let want = self.type_of_node(node);
        if !inferred.is_assignable_to(&want) {
            self.error(format!(
                "Cannot assign a value of type \"{inferred}\" to {kind} \"{name}\" of type \"{want}\"."
            ));
        } else if want == GDScriptType::Int && *inferred == GDScriptType::Float {
            self.warn(NARROWING_WARNING);
        }
    }

    fn walk_suite(&mut self, suite: &Suite) {
        let mut terminated = false;
        for statement in &suite.statements {
            if terminated {
                let function = self.current_function.clone();
                self.warn_at(
                    self.current_line,
                    format!(
                        "Unreachable code (statement after return) in function \"{function}()\"."
                    ),
                );
            }
            self.walk_stmt(statement);
            if matches!(
                statement,
                Stmt::Return(_) | Stmt::Break | Stmt::Continue | Stmt::Breakpoint
            ) {
                terminated = true;
            }
        }
    }

    fn walk_stmt(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Pass | Stmt::Break | Stmt::Continue | Stmt::Breakpoint => {}
            Stmt::Var(variable) => {
                self.current_line = variable.line;
                let initializer_type = variable.initializer.as_ref().map(|expr| self.infer(expr));
                if let Some(inferred) = &initializer_type {
                    self.check_declaration(
                        variable.type_.as_ref(),
                        inferred,
                        &variable.name,
                        "variable",
                    );
                }
                let type_ = variable
                    .type_
                    .as_ref()
                    .map(|node| self.type_of_node(node))
                    .or(initializer_type)
                    .unwrap_or(GDScriptType::Variant);
                if matches!(type_, GDScriptType::Enum(_)) && variable.initializer.is_none() {
                    self.warn(enum_default_warning(&variable.name));
                }
                if let (Some(node), Some(expr)) = (&variable.type_, &variable.initializer) {
                    if matches!(self.type_of_node(node), GDScriptType::Enum(_))
                        && matches!(expr.as_literal(), Some(Variant::Int(_)))
                    {
                        self.warn(INT_AS_ENUM_WARNING);
                    }
                }
                self.declare(Symbol {
                    name: variable.name.clone(),
                    kind: SymbolKind::Variable,
                    type_,
                    line: variable.line,
                    is_static: false,
                    signature: None,
                });
                if let Some(setter) = &variable.setter {
                    self.analyze_function(setter);
                }
                if let Some(getter) = &variable.getter {
                    self.analyze_function(getter);
                }
            }
            Stmt::Const(constant) => {
                self.current_line = constant.line;
                let value_type = constant.value.as_ref().map(|expr| self.infer(expr));
                if let Some(inferred) = &value_type {
                    self.check_declaration(
                        constant.type_.as_ref(),
                        inferred,
                        &constant.name,
                        "constant",
                    );
                }
                let type_ = constant
                    .type_
                    .as_ref()
                    .map(|node| self.type_of_node(node))
                    .or(value_type)
                    .unwrap_or(GDScriptType::Unknown);
                self.declare(Symbol {
                    name: constant.name.clone(),
                    kind: SymbolKind::Constant,
                    type_,
                    line: constant.line,
                    is_static: false,
                    signature: None,
                });
            }
            Stmt::If {
                condition,
                true_block,
                false_block,
            } => {
                self.infer(condition);
                self.push_scope();
                self.walk_suite(true_block);
                self.pop_scope();
                if let Some(false_block) = false_block {
                    self.push_scope();
                    self.walk_suite(false_block);
                    self.pop_scope();
                }
            }
            Stmt::For {
                variable,
                datatype,
                iter,
                body,
            } => {
                let iter_type = self.infer(iter);
                let type_ = datatype
                    .as_ref()
                    .map(|node| self.type_of_node(node))
                    .unwrap_or_else(|| match &iter_type {
                        GDScriptType::Array(Some(element)) => (**element).clone(),
                        GDScriptType::String => GDScriptType::String,
                        _ => GDScriptType::Unknown,
                    });
                self.push_scope();
                let line = self.current_line;
                self.declare(Symbol {
                    name: variable.clone(),
                    kind: SymbolKind::Variable,
                    type_,
                    line,
                    is_static: false,
                    signature: None,
                });
                self.walk_suite(body);
                self.pop_scope();
            }
            Stmt::While { condition, body } => {
                self.infer(condition);
                self.push_scope();
                self.walk_suite(body);
                self.pop_scope();
            }
            Stmt::Match { test, branches } => {
                let test_type = self.infer(test);
                for branch in branches {
                    self.push_scope();
                    for pattern in &branch.patterns {
                        self.walk_pattern(pattern, &test_type);
                    }
                    if let Some(guard) = &branch.guard {
                        self.infer(guard);
                    }
                    self.walk_suite(&branch.body);
                    self.pop_scope();
                }
            }
            Stmt::Return(value) => {
                let value_type = value.as_ref().map(|expr| self.infer(expr));
                let return_type = self.current_return.clone().unwrap_or(GDScriptType::Unknown);
                if return_type == GDScriptType::Void {
                    if value_type.is_some() {
                        self.error("Cannot return a value from a void function.");
                    }
                } else if !return_type.is_unknown() {
                    match &value_type {
                        None => self.error(format!(
                            "Cannot return without a value because the function return type is \"{return_type}\"."
                        )),
                        Some(inferred) if !inferred.is_assignable_to(&return_type) => {
                            self.error(format!(
                                "Cannot return value of type \"{inferred}\" because the function return type is \"{return_type}\"."
                            ));
                        }
                        Some(inferred)
                            if return_type == GDScriptType::Int
                                && *inferred == GDScriptType::Float =>
                        {
                            self.warn(NARROWING_WARNING);
                        }
                        Some(_)
                            if matches!(return_type, GDScriptType::Enum(_))
                                && matches!(
                                    value.as_ref().and_then(|expr| expr.as_literal()),
                                    Some(Variant::Int(_))
                                ) =>
                        {
                            self.warn(INT_AS_ENUM_WARNING);
                        }
                        _ => {}
                    }
                }
            }
            Stmt::Assert { condition, message } => {
                match condition.as_literal() {
                    Some(Variant::Bool(true)) => self.warn(ASSERT_TRUE_WARNING),
                    Some(Variant::Bool(false)) => self.warn(ASSERT_FALSE_WARNING),
                    _ => {}
                }
                self.infer(condition);
                if let Some(message) = message {
                    self.infer(message);
                }
            }
            Stmt::Expr(expr) => {
                self.infer(expr);
                if !expr_has_side_effect(expr) {
                    self.warn("Standalone expression (the line has no effect).");
                }
            }
        }
    }

    fn walk_pattern(&mut self, pattern: &Pattern, test_type: &GDScriptType) {
        match pattern {
            Pattern::Literal(_) | Pattern::Wildcard | Pattern::Rest => {}
            Pattern::Expression(expr) => {
                self.infer(expr);
            }
            Pattern::Bind(name) => {
                let type_ = match test_type {
                    GDScriptType::Enum(_) => test_type.clone(),
                    _ => GDScriptType::Unknown,
                };
                self.declare(Symbol {
                    name: name.clone(),
                    kind: SymbolKind::Variable,
                    type_,
                    line: self.current_line,
                    is_static: false,
                    signature: None,
                });
            }
            Pattern::Array(items) => {
                for item in items {
                    self.walk_pattern(item, test_type);
                }
            }
            Pattern::Dictionary(items) => {
                for (key, value) in items {
                    if let Some(key) = key {
                        self.infer(key);
                    }
                    self.walk_pattern(value, test_type);
                }
            }
        }
    }
}

fn symbol_for_member(member: &Member) -> Option<Symbol> {
    let (name, kind, type_, is_static, signature, line) = match member {
        Member::Variable(variable) => {
            let type_ = variable
                .type_
                .as_ref()
                .map(type_from_node)
                .or_else(|| {
                    variable
                        .initializer
                        .as_ref()
                        .and_then(|expr| expr.as_literal())
                        .map(type_from_variant)
                })
                .unwrap_or(GDScriptType::Unknown);
            (
                variable.name.clone(),
                SymbolKind::Variable,
                type_,
                variable.is_static,
                None,
                variable.line,
            )
        }
        Member::Constant(constant) => {
            let type_ = constant
                .type_
                .as_ref()
                .map(type_from_node)
                .or_else(|| {
                    constant
                        .value
                        .as_ref()
                        .and_then(|expr| expr.as_literal())
                        .map(type_from_variant)
                })
                .unwrap_or(GDScriptType::Unknown);
            (
                constant.name.clone(),
                SymbolKind::Constant,
                type_,
                constant.is_static,
                None,
                constant.line,
            )
        }
        Member::Signal(signal) => (
            signal.name.clone(),
            SymbolKind::Signal,
            GDScriptType::Signal,
            false,
            Some(FunctionSignature {
                parameters: signal
                    .parameters
                    .iter()
                    .map(|parameter| ParameterInfo {
                        name: parameter.name.clone(),
                        type_: parameter
                            .type_
                            .as_ref()
                            .map(type_from_node)
                            .unwrap_or(GDScriptType::Unknown),
                        has_default: false,
                    })
                    .collect(),
                rest: false,
                return_type: GDScriptType::Void,
                is_coroutine: false,
                has_return_type: false,
            }),
            signal.line,
        ),
        Member::Enum(enum_node) => (
            enum_node.name.clone().unwrap_or_default(),
            SymbolKind::Enum,
            GDScriptType::Enum(enum_node.name.clone().unwrap_or_default()),
            false,
            None,
            enum_node.line,
        ),
        Member::EnumValue(value) => (
            value.name.clone(),
            SymbolKind::EnumValue,
            GDScriptType::Int,
            false,
            None,
            value.line,
        ),
        Member::Function(function) => (
            function.name.clone().unwrap_or_default(),
            SymbolKind::Function,
            GDScriptType::Callable,
            function.is_static,
            Some(FunctionSignature::from_function(function)),
            function.line,
        ),
        Member::Class(class) => (
            class.name.clone().unwrap_or_default(),
            SymbolKind::Class,
            GDScriptType::Object(class.name.clone().unwrap_or_default()),
            true,
            None,
            class.line,
        ),
    };
    if name.is_empty() {
        return None;
    }
    Some(Symbol {
        name,
        kind,
        type_,
        line,
        is_static,
        signature,
    })
}

impl Analyzer {
    fn infer(&mut self, expr: &Expr) -> GDScriptType {
        let type_ = self.infer_kind(expr);
        self.types.insert(expr_key(expr), type_.clone());
        type_
    }

    fn infer_kind(&mut self, expr: &Expr) -> GDScriptType {
        match expr {
            Expr::Literal(value) => type_from_variant(value),
            Expr::Identifier(name) => match self.lookup(name) {
                Some(symbol) => symbol.type_.clone(),
                None => {
                    if !self.has_parent {
                        self.error(format!(
                            "Identifier \"{name}\" not declared in the current scope."
                        ));
                    }
                    GDScriptType::Unknown
                }
            },
            Expr::Self_ => GDScriptType::Object(self.class_name.clone()),
            Expr::Array(elements) => {
                for element in elements {
                    self.infer(element);
                }
                GDScriptType::Array(None)
            }
            Expr::Dictionary { elements, .. } => {
                for (key, value) in elements {
                    self.infer(key);
                    self.infer(value);
                }
                GDScriptType::Dictionary(None, None)
            }
            Expr::Unary { op, operand } => {
                let operand_type = self.infer(operand);
                match op {
                    UnaryOp::Negative | UnaryOp::Positive => {
                        if operand_type.is_numeric() {
                            operand_type
                        } else {
                            GDScriptType::Variant
                        }
                    }
                    UnaryOp::Complement => {
                        if operand_type == GDScriptType::Int {
                            GDScriptType::Int
                        } else {
                            GDScriptType::Variant
                        }
                    }
                    UnaryOp::LogicNot => GDScriptType::Bool,
                }
            }
            Expr::Binary { op, left, right } => {
                let left_type = self.infer(left);
                let right_type = self.infer(right);
                if *op == BinaryOp::Div && is_integer_division(&left_type, &right_type) {
                    self.warn(INTEGER_DIVISION_WARNING);
                }
                binary_result(*op, &left_type, &right_type)
            }
            Expr::Ternary {
                true_expr,
                condition,
                false_expr,
            } => {
                self.infer(condition);
                let true_type = self.infer(true_expr);
                let false_type = self.infer(false_expr);
                if true_type == false_type {
                    true_type
                } else if true_type.is_assignable_to(&false_type) {
                    false_type
                } else if false_type.is_assignable_to(&true_type) {
                    true_type
                } else {
                    GDScriptType::Variant
                }
            }
            Expr::Assignment {
                op,
                assignee,
                value,
            } => {
                let value_type = self.infer(value);
                let target_type = self.infer(assignee);
                if let Expr::Identifier(name) = &**assignee {
                    if let Some(symbol) = self.lookup(name) {
                        match symbol.kind {
                            SymbolKind::Constant => {
                                self.error("Cannot assign a new value to a constant.");
                            }
                            _ if *op == AssignOp::None
                                && !value_type.is_assignable_to(&symbol.type_) =>
                            {
                                self.error(format!(
                                    "Cannot assign a value of type \"{value_type}\" to variable \"{name}\" of type \"{}\".",
                                    symbol.type_
                                ));
                            }
                            _ if *op == AssignOp::None
                                && symbol.type_ == GDScriptType::Int
                                && value_type == GDScriptType::Float =>
                            {
                                self.warn(NARROWING_WARNING);
                            }
                            _ if matches!(symbol.type_, GDScriptType::Enum(_))
                                && matches!(value.as_literal(), Some(Variant::Int(_))) =>
                            {
                                self.warn(INT_AS_ENUM_WARNING);
                            }
                            _ => {}
                        }
                    }
                }
                if target_type.is_unknown() {
                    value_type
                } else {
                    target_type
                }
            }
            Expr::Await(inner) => {
                let saved_await = self.in_await;
                self.in_await = true;
                let inner_type = self.infer(inner);
                self.in_await = saved_await;
                let is_coroutine = match &**inner {
                    Expr::Call {
                        callee, is_super, ..
                    } => callee
                        .as_ref()
                        .and_then(|callee| self.resolve_call_signature(callee, *is_super))
                        .is_some_and(|signature| signature.is_coroutine),
                    _ => false,
                };
                if !is_coroutine
                    && !inner_type.is_unknown()
                    && inner_type != GDScriptType::Signal
                {
                    self.warn(REDUNDANT_AWAIT_WARNING);
                }
                if inner_type == GDScriptType::Signal {
                    GDScriptType::Variant
                } else {
                    inner_type
                }
            }
            Expr::Call {
                callee,
                function_name,
                is_super,
                arguments,
            } => self.infer_call(callee, function_name, *is_super, arguments),
            Expr::Attribute { base, name } => self.infer_attribute(base, name),
            Expr::Subscript { base, index } => {
                self.infer(index);
                let base_type = self.infer(base);
                element_type(&base_type)
            }
            Expr::Cast {
                operand, cast_type, ..
            } => {
                let operand_type = self.infer(operand);
                let cast = self.type_of_node(cast_type);
                if operand_type == GDScriptType::Variant {
                    self.warn(format!("Casting \"Variant\" to \"{cast}\" is unsafe."));
                }
                cast
            }
            Expr::TypeTest { operand, .. } => {
                self.infer(operand);
                GDScriptType::Bool
            }
            Expr::GetNode { .. } => GDScriptType::Object("Node".to_string()),
            Expr::Preload { path } => {
                self.infer(path);
                GDScriptType::Object("Resource".to_string())
            }
            Expr::Lambda(function) => {
                self.analyze_function(function);
                GDScriptType::Callable
            }
        }
    }

    fn infer_call(
        &mut self,
        callee: &Option<Box<Expr>>,
        function_name: &str,
        is_super: bool,
        arguments: &[Expr],
    ) -> GDScriptType {
        let argument_types: Vec<GDScriptType> = arguments
            .iter()
            .map(|argument| self.infer(argument))
            .collect();
        let argument_count = argument_types.len();
        if is_super {
            return GDScriptType::Unknown;
        }
        let Some(callee) = callee else {
            return GDScriptType::Unknown;
        };
        match &**callee {
            Expr::Identifier(name) => {
                if matches!(
                    name.as_str(),
                    "emit_signal" | "connect" | "disconnect" | "is_connected"
                ) {
                    if let Some(Variant::String(signal)) =
                        arguments.first().and_then(|argument| argument.as_literal())
                    {
                        let signal = signal.as_str().to_string();
                        if self
                            .class_symbols
                            .get(&signal)
                            .is_some_and(|symbol| symbol.kind == SymbolKind::Signal)
                        {
                            self.used_signals.insert(signal);
                        }
                    }
                }
                match self.lookup(name) {
                    Some(symbol) => {
                        self.types.insert(expr_key(callee), symbol.type_.clone());
                        if let Some(signature) = &symbol.signature {
                            self.check_call_args(name, signature, &argument_types, arguments);
                            if signature.is_coroutine && !self.in_await {
                                self.warn(MISSING_AWAIT_WARNING);
                            }
                            return signature.return_type.clone();
                        }
                    }
                    None => {
                        // An unqualified call may target a method inherited
                        // from a native base class; without the full hierarchy
                        // assume it exists instead of reporting a typo.
                        self.types.insert(expr_key(callee), GDScriptType::Callable);
                    }
                }
                if let Some((min, max, return_type)) = builtin_function(name) {
                    self.check_arg_range(name, min, max, argument_count);
                    return builtin_result_type(name, &argument_types).unwrap_or(return_type);
                }
                if let Some(type_) = builtin_type(name) {
                    return type_;
                }
                if is_native_class(name) || class_db().class_exists(name) {
                    return GDScriptType::Object(name.clone());
                }
                GDScriptType::Unknown
            }
            Expr::Attribute { base, name } => {
                let base_type = self.infer(base);
                self.types.insert(expr_key(callee), GDScriptType::Callable);
                if let GDScriptType::Object(class) = &base_type {
                    if class == &self.class_name {
                        self.used_members.insert(name.clone());
                    }
                }
                if base_type == GDScriptType::Variant {
                    self.warn(format!(
                        "The method \"{name}()\" is not present on the inferred type \"Variant\" (but may be present on a subtype)."
                    ));
                    return GDScriptType::Variant;
                }
                if let Some(signature) = self.method_signature(&base_type, name) {
                    self.check_call_args(function_name, &signature, &argument_types, arguments);
                    if signature.is_coroutine && !self.in_await {
                        self.warn(MISSING_AWAIT_WARNING);
                    }
                    return signature.return_type.clone();
                }
                if let Some(type_) = container_method_result(&base_type, name) {
                    return type_;
                }
                GDScriptType::Unknown
            }
            other => {
                self.infer(other);
                GDScriptType::Unknown
            }
        }
    }

    fn infer_attribute(&mut self, base: &Expr, name: &str) -> GDScriptType {
        let base_type = self.infer(base);
        match &base_type {
            GDScriptType::Object(class) => {
                if name == "new" {
                    return base_type.clone();
                }
                if class == &self.class_name {
                    if let Some(symbol) = self.class_symbols.get(name).cloned() {
                        self.used_members.insert(name.to_string());
                        return symbol.type_.clone();
                    }
                }
                if let Some(symbols) = self.nested.get(class) {
                    if let Some(symbol) = symbols.get(name) {
                        return symbol.type_.clone();
                    }
                }
                if let Some(type_) = class_property_type(class, name) {
                    return type_;
                }
                GDScriptType::Unknown
            }
            GDScriptType::Enum(_) => GDScriptType::Int,
            GDScriptType::Variant => {
                self.warn(format!(
                    "The property \"{name}\" is not present on the inferred type \"Variant\" (but may be present on a subtype)."
                ));
                GDScriptType::Variant
            }
            other => builtin_constant(other, name).unwrap_or(GDScriptType::Unknown),
        }
    }

    fn method_signature(&self, base_type: &GDScriptType, name: &str) -> Option<FunctionSignature> {
        let GDScriptType::Object(class) = base_type else {
            return None;
        };
        if name == "new" {
            return Some(FunctionSignature {
                parameters: Vec::new(),
                rest: false,
                return_type: base_type.clone(),
                is_coroutine: false,
                has_return_type: true,
            });
        }
        if class == &self.class_name {
            if let Some(signature) = self
                .class_symbols
                .get(name)
                .and_then(|symbol| symbol.signature.clone())
            {
                return Some(signature);
            }
        }
        if let Some(signature) = self
            .nested
            .get(class)
            .and_then(|symbols| symbols.get(name))
            .and_then(|symbol| symbol.signature.clone())
        {
            return Some(signature);
        }
        class_method_signature(class, name)
    }

    fn resolve_call_signature(
        &self,
        callee: &Expr,
        is_super: bool,
    ) -> Option<FunctionSignature> {
        if is_super {
            return None;
        }
        match callee {
            Expr::Identifier(name) => {
                for scope in self.scopes.iter().rev() {
                    if let Some(signature) = scope
                        .symbols
                        .get(name)
                        .and_then(|symbol| symbol.signature.clone())
                    {
                        return Some(signature);
                    }
                }
                self.class_symbols
                    .get(name)
                    .and_then(|symbol| symbol.signature.clone())
            }
            Expr::Attribute { base, name } => {
                let base_type = self.types.get(&expr_key(base))?;
                self.method_signature(base_type, name)
            }
            _ => None,
        }
    }

    fn check_property(&mut self, variable: &VariableNode) {
        let var_type = variable
            .type_
            .as_ref()
            .map(|node| self.type_of_node(node))
            .unwrap_or(GDScriptType::Unknown);
        let mut getter_return = None;
        let mut setter_parameter = None;

        if let Some(getter_name) = &variable.getter_method {
            match self
                .class_symbols
                .get(getter_name)
                .and_then(|symbol| symbol.signature.clone())
            {
                None => self.error(format!("Getter \"{getter_name}\" not found.")),
                Some(signature) => {
                    if !signature.parameters.is_empty() || !signature.has_return_type {
                        self.error(format!(
                            "Function \"{getter_name}\" cannot be used as getter because of its signature."
                        ));
                    } else if !signature.return_type.is_assignable_to(&var_type) {
                        self.error(format!(
                            "Function with return type \"{}\" cannot be used as getter for a property of type \"{var_type}\".",
                            signature.return_type
                        ));
                    } else {
                        if var_type == GDScriptType::Int
                            && signature.return_type == GDScriptType::Float
                        {
                            self.warn(NARROWING_WARNING);
                        }
                        getter_return = Some(signature.return_type.clone());
                    }
                }
            }
        }

        if let Some(setter_name) = &variable.setter_method {
            match self
                .class_symbols
                .get(setter_name)
                .and_then(|symbol| symbol.signature.clone())
            {
                None => self.error(format!("Setter \"{setter_name}\" not found.")),
                Some(signature) => {
                    if signature.parameters.len() != 1 || signature.rest {
                        self.error(format!(
                            "Function \"{setter_name}\" cannot be used as setter because of its signature."
                        ));
                    } else {
                        let parameter_type = signature.parameters[0].type_.clone();
                        if !parameter_type.is_assignable_to(&var_type) {
                            self.error(format!(
                                "Function with argument type \"{parameter_type}\" cannot be used as setter for a property of type \"{var_type}\"."
                            ));
                        } else {
                            if var_type == GDScriptType::Float
                                && parameter_type == GDScriptType::Int
                            {
                                self.warn(NARROWING_WARNING);
                            }
                            setter_parameter = Some(parameter_type);
                        }
                    }
                }
            }
        }

        if var_type.is_unknown() {
            if let (Some(getter), Some(setter)) = (getter_return, setter_parameter) {
                if !getter.is_assignable_to(&setter) {
                    self.error(format!(
                        "Getter with type \"{getter}\" cannot be used along with setter of type \"{setter}\"."
                    ));
                }
            }
        }
    }

    fn check_call_args(
        &mut self,
        name: &str,
        signature: &FunctionSignature,
        argument_types: &[GDScriptType],
        arguments: &[Expr],
    ) {
        self.check_arg_range(
            name,
            signature.min_args(),
            signature.max_args(),
            argument_types.len(),
        );
        for (index, argument) in argument_types.iter().enumerate() {
            let Some(parameter) = signature.parameters.get(index) else {
                break;
            };
            if parameter.type_ == GDScriptType::Int && *argument == GDScriptType::Float {
                self.warn(NARROWING_WARNING);
            } else if *argument == GDScriptType::Variant && !parameter.type_.is_unknown() {
                self.warn(format!(
                    "The argument {} of the function \"{name}()\" requires the subtype \"{}\" but the supertype \"Variant\" was provided.",
                    index + 1,
                    parameter.type_
                ));
            }
            let parameter_is_enum = match &parameter.type_ {
                GDScriptType::Enum(_) => true,
                GDScriptType::Object(class) => self
                    .class_symbols
                    .get(class)
                    .is_some_and(|symbol| symbol.kind == SymbolKind::Enum),
                _ => false,
            };
            if parameter_is_enum
                && matches!(
                    arguments.get(index).and_then(|argument| argument.as_literal()),
                    Some(Variant::Int(_))
                )
            {
                self.warn(INT_AS_ENUM_WARNING);
            }
        }
    }

    fn check_arg_range(&mut self, name: &str, min: usize, max: usize, count: usize) {
        if count < min {
            self.error(format!(
                "Too few arguments for \"{name}()\" call: expected at least {min}, but got {count}."
            ));
        } else if count > max {
            self.error(format!(
                "Too many arguments for \"{name}()\" call: expected at most {max}, but got {count}."
            ));
        }
    }
}

/// `/` on integers truncates, which upstream warns about.
fn is_integer_division(left: &GDScriptType, right: &GDScriptType) -> bool {
    use GDScriptType::*;
    matches!(left, Int | Vector2i | Vector3i | Vector4i)
        && (matches!(right, Int) || right == left)
}

/// Return type of the polymorphic builtin functions (`abs`, `min`, `clamp`,
/// `lerp`, ...), which depends on their arguments.
fn builtin_result_type(name: &str, arguments: &[GDScriptType]) -> Option<GDScriptType> {
    use GDScriptType::*;
    let first = arguments.first()?;
    let promote = |left: &GDScriptType, right: &GDScriptType| {
        if left == right {
            left.clone()
        } else if left.is_numeric() && right.is_numeric() {
            Float
        } else {
            Variant
        }
    };
    Some(match name {
        "abs" | "sign" | "snapped" | "wrap" => first.clone(),
        "min" | "max" | "clamp" => arguments
            .iter()
            .skip(1)
            .fold(first.clone(), |result, argument| {
                promote(&result, argument)
            }),
        "lerp" => {
            let to = arguments.get(1).unwrap_or(first);
            promote(first, to)
        }
        "minf" | "maxf" | "clampf" | "snappedf" | "wrapf" | "lerpf" | "inverse_lerp"
        | "remap" => Float,
        "mini" | "maxi" | "clampi" | "snappedi" | "wrapi" => Int,
        _ => return None,
    })
}

fn enum_default_warning(name: &str) -> String {
    format!(
        "The variable \"{name}\" has an enum type and does not set an explicit default value. The default will be set to \"0\"."
    )
}

/// What a local declaration shadows, if it collides with a global name.
fn shadowed_global_kind(name: &str, cache: &ClassCache) -> Option<&'static str> {
    if builtin_function(name).is_some() {
        Some("built-in function")
    } else if is_native_class(name) || class_db().class_exists(name) {
        Some("native class")
    } else if cache.contains(name) {
        Some("global class")
    } else if builtin_type(name).is_some() {
        Some("built-in type")
    } else {
        None
    }
}

/// Return type of container methods that depend on the container's element type
/// (`Array[T].front()`, `Dictionary[K, V].keys()`, `PackedStringArray.join()`, ...).
fn container_method_result(base: &GDScriptType, name: &str) -> Option<GDScriptType> {
    use GDScriptType::*;
    let element_of = |items: &Option<Box<GDScriptType>>| {
        items
            .as_ref()
            .map(|inner| (**inner).clone())
            .unwrap_or(Unknown)
    };
    let value_of = |values: &Option<Box<GDScriptType>>| {
        values
            .as_ref()
            .map(|inner| (**inner).clone())
            .unwrap_or(Unknown)
    };
    match base {
        Array(items) => Some(match name {
            "front" | "back" | "pick_random" | "pop_back" | "pop_front" | "pop_at" | "max"
            | "min" | "get" => element_of(items),
            "duplicate" | "slice" | "filter" => Array(items.clone()),
            "map" => Array(None),
            "is_empty" | "has" | "any" | "all" => Bool,
            "size" | "count" | "find" | "rfind" | "bsearch" => Int,
            "append" | "push_back" | "push_front" | "clear" | "sort" | "reverse" | "resize"
            | "erase" | "insert" | "shuffle" | "remove_at" | "fill" | "assign" => Void,
            "reduce" => Unknown,
            _ => return None,
        }),
        Dictionary(keys, values) => Some(match name {
            "get" | "get_or_add" => value_of(values),
            "find_key" => keys
                .as_ref()
                .map(|inner| (**inner).clone())
                .unwrap_or(Unknown),
            "keys" => Array(keys.clone()),
            "values" => Array(values.clone()),
            "duplicate" => Dictionary(keys.clone(), values.clone()),
            "is_empty" | "has" | "has_all" => Bool,
            "size" => Int,
            "clear" | "erase" | "merge" => Void,
            _ => return None,
        }),
        String => Some(match name {
            "substr" | "to_upper" | "to_lower" | "strip_edges" | "lstrip" | "rstrip"
            | "replace" | "repeat" | "left" | "right" | "capitalize" | "to_camel_case"
            | "to_pascal_case" | "to_snake_case" | "trim_prefix" | "trim_suffix"
            | "pad_decimals" | "pad_zeros" | "uri_decode" | "uri_encode" | "xml_escape"
            | "xml_unescape" | "c_escape" | "c_unescape" | "json_escape"
            | "validate_filename" | "get_base_dir" | "get_basename" | "get_extension"
            | "get_file" | "path_join" | "simplify_path" | "get_slice" | "format"
            | "indent" | "dedent" => String,
            "split" => PackedStringArray,
            "split_floats" => PackedFloat64Array,
            "length" | "find" | "rfind" | "count" | "hash" | "hex_to_int" | "bin_to_int"
            | "to_int" | "unicode_at" => Int,
            "to_float" => Float,
            "begins_with" | "ends_with" | "contains" | "is_empty" | "is_valid_int"
            | "is_valid_float" | "is_valid_hex_number" | "is_valid_html_color"
            | "is_valid_identifier" | "is_valid_ip_address" | "is_valid_filename"
            | "is_absolute_path" | "is_relative_path" | "match" | "matchn" => Bool,
            _ => return None,
        }),
        PackedByteArray | PackedInt32Array | PackedInt64Array | PackedFloat32Array
        | PackedFloat64Array | PackedStringArray | PackedVector2Array | PackedVector3Array
        | PackedVector4Array | PackedColorArray => {
            let element = match base {
                PackedByteArray | PackedInt32Array | PackedInt64Array => Int,
                PackedFloat32Array | PackedFloat64Array => Float,
                PackedStringArray => String,
                PackedVector2Array => Vector2,
                PackedVector3Array => Vector3,
                PackedVector4Array => Vector4,
                _ => Color,
            };
            Some(match name {
                "get" | "front" | "back" | "pop_back" | "pop_front" | "pop_at" => element,
                "duplicate" | "slice" => base.clone(),
                "join" if *base == PackedStringArray => String,
                "get_string_from_utf8" | "get_string_from_ascii"
                    if *base == PackedByteArray =>
                {
                    String
                }
                "has" | "is_empty" => Bool,
                "size" | "find" | "rfind" | "bsearch" => Int,
                "append" | "push_back" | "clear" | "resize" | "fill" | "sort" | "reverse"
                | "insert" | "remove_at" => Void,
                _ => return None,
            })
        }
        _ => None,
    }
}

fn binary_result(op: BinaryOp, left: &GDScriptType, right: &GDScriptType) -> GDScriptType {
    use BinaryOp::*;
    use GDScriptType::*;
    match op {
        Equal | NotEqual | Less | LessEqual | Greater | GreaterEqual | LogicAnd | LogicOr | In => {
            Bool
        }
        Add => {
            if *left == String || *right == String {
                String
            } else if left == right && matches!(left, Int | Float | Vector2 | Vector2i | Vector3 | Vector3i | Vector4 | Vector4i | Color) {
                left.clone()
            } else if left.is_numeric() && right.is_numeric() {
                Float
            } else {
                Variant
            }
        }
        Sub | Mul | Mod | Pow => {
            if left.is_numeric() && right.is_numeric() {
                if op == Pow || *left == Float || *right == Float {
                    Float
                } else {
                    Int
                }
            } else if left == right
                && matches!(left, Vector2 | Vector2i | Vector3 | Vector3i | Vector4 | Vector4i)
            {
                left.clone()
            } else {
                Variant
            }
        }
        Div => {
            if left.is_numeric() && right.is_numeric() {
                if *left == Float || *right == Float {
                    Float
                } else {
                    Int
                }
            } else {
                Variant
            }
        }
        ShiftLeft | ShiftRight | BitAnd | BitOr | BitXor => {
            if *left == Int && *right == Int {
                Int
            } else {
                Variant
            }
        }
    }
}

fn element_type(container: &GDScriptType) -> GDScriptType {
    use GDScriptType::*;
    match container {
        Array(Some(element)) => (**element).clone(),
        Dictionary(_, Some(value)) => (**value).clone(),
        String => String,
        PackedByteArray | PackedInt32Array | PackedInt64Array => Int,
        PackedFloat32Array | PackedFloat64Array => Float,
        PackedStringArray => String,
        PackedVector2Array => Vector2,
        PackedVector3Array => Vector3,
        PackedColorArray => Color,
        PackedVector4Array => Vector4,
        _ => Variant,
    }
}

fn class_method_signature(class: &str, method: &str) -> Option<FunctionSignature> {
    let db = class_db();
    let mut current = Some(class.to_string());
    let mut guard = 0;
    while let Some(name) = current {
        let info = db.get_class(&name)?;
        if let Some(method_info) = info.methods.iter().find(|m| m.name.as_str() == method) {
            let default_count = method_info.defaults.len();
            let argument_count = method_info.args.len();
            let parameters = method_info
                .args
                .iter()
                .enumerate()
                .map(|(index, argument)| ParameterInfo {
                    name: argument.name.as_str().to_string(),
                    type_: type_from_variant_type(argument.type_),
                    has_default: index + default_count >= argument_count,
                })
                .collect();
            return Some(FunctionSignature {
                parameters,
                rest: method_info
                    .flags
                    .has(bodot_core::object::MethodFlags::VARARG),
                return_type: type_from_variant_type(method_info.return_info.type_),
                is_coroutine: false,
                has_return_type: method_info.return_info.type_ != VariantType::Nil,
            });
        }
        guard += 1;
        if guard > 64 {
            break;
        }
        current = info.parent.map(|parent| parent.to_string());
    }
    None
}

fn class_property_type(class: &str, property: &str) -> Option<GDScriptType> {
    let db = class_db();
    let mut current = Some(class.to_string());
    let mut guard = 0;
    while let Some(name) = current {
        let info = db.get_class(&name)?;
        if let Some(property_info) = info
            .properties
            .iter()
            .find(|p| p.info.name.as_str() == property)
        {
            return Some(type_from_variant_type(property_info.info.type_));
        }
        guard += 1;
        if guard > 64 {
            break;
        }
        current = info.parent.map(|parent| parent.to_string());
    }
    None
}


/// True when evaluating `expr` may have an effect (and so a standalone
/// expression statement is meaningful).
fn expr_has_side_effect(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Call { .. } | Expr::Assignment { .. } | Expr::Await(_)
    )
}

/// Constants of builtin math types (`Vector2.ZERO`, `Color.WHITE`, ...).
/// The list is a subset of the upstream tables; unknown members stay `Unknown`.
pub fn builtin_constant(type_: &GDScriptType, name: &str) -> Option<GDScriptType> {
    use GDScriptType::*;
    let known = match type_ {
        Vector2 => matches!(
            name,
            "ZERO" | "ONE" | "INF" | "LEFT" | "RIGHT" | "UP" | "DOWN"
        ),
        Vector2i => matches!(name, "ZERO" | "ONE" | "LEFT" | "RIGHT" | "UP" | "DOWN"),
        Vector3 => matches!(
            name,
            "ZERO" | "ONE" | "INF" | "LEFT" | "RIGHT" | "UP" | "DOWN" | "FORWARD" | "BACK"
        ),
        Vector3i => matches!(
            name,
            "ZERO" | "ONE" | "LEFT" | "RIGHT" | "UP" | "DOWN" | "FORWARD" | "BACK"
        ),
        Vector4 => matches!(name, "ZERO" | "ONE" | "INF"),
        Vector4i => matches!(name, "ZERO" | "ONE"),
        Color => matches!(
            name,
            "TRANSPARENT"
                | "BLACK"
                | "WHITE"
                | "RED"
                | "GREEN"
                | "BLUE"
                | "YELLOW"
                | "CYAN"
                | "MAGENTA"
                | "GRAY"
                | "ORANGE"
                | "PURPLE"
                | "PINK"
                | "BROWN"
                | "GOLD"
                | "SILVER"
                | "NAVY"
                | "TEAL"
                | "OLIVE"
                | "MAROON"
                | "LIME"
                | "AQUA"
                | "FUCHSIA"
                | "VIOLET"
                | "INDIGO"
                | "TOMATO"
                | "SALMON"
                | "SKY_BLUE"
                | "STEEL_BLUE"
                | "ROYAL_BLUE"
                | "CRIMSON"
                | "CORAL"
                | "BEIGE"
                | "IVORY"
                | "KHAKI"
                | "LAVENDER"
                | "PLUM"
                | "ORCHID"
                | "TURQUOISE"
        ),
        Basis => matches!(name, "IDENTITY" | "FLIP_X" | "FLIP_Y" | "FLIP_Z"),
        Quaternion => matches!(name, "IDENTITY"),
        Transform2D => matches!(name, "IDENTITY" | "FLIP_X" | "FLIP_Y"),
        Transform3D => matches!(name, "IDENTITY" | "FLIP_X" | "FLIP_Y" | "FLIP_Z"),
        Plane => matches!(name, "PLANE_YZ" | "PLANE_XZ" | "PLANE_XY"),
        Projection => matches!(name, "IDENTITY" | "ZERO"),
        _ => false,
    };
    known.then(|| type_.clone())
}

/// `@GlobalScope` constants (`TYPE_INT`, `KEY_ESCAPE`, ...).
pub fn global_constant(name: &str) -> Option<GDScriptType> {
    super::builtins::global_constant(name)
}

#[cfg(test)]
#[path = "analyzer_tests.rs"]
mod tests;
