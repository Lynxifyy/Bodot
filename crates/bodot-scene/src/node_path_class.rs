//! The `NodePath` builtin type as a `ClassDB`-visible class.
//!
//! Upstream: `core/string/node_path.cpp` and `doc/classes/NodePath.xml`.

use bodot_core::node_path::NodePathState;
use bodot_core::object::{class_db, named_method, register_class, ClassInfo, MethodFlags, Object};
use bodot_core::variant::{Variant, VariantType as T};

/// An optional-argument default from the class XML.
#[derive(Clone, Copy)]
enum D {
    Int(i64),
}

impl D {
    fn to_variant(self) -> Variant {
        match self {
            D::Int(value) => Variant::Int(value),
        }
    }
}

struct MethodSpec {
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
}

const fn spec(
    name: &'static str,
    args: &'static [(&'static str, T)],
    defaults: &'static [D],
    returns: T,
) -> MethodSpec {
    MethodSpec {
        name,
        args,
        defaults,
        returns,
    }
}

const METHODS: &[MethodSpec] = &[
    spec("get_as_property_path", &[], &[], T::NodePath),
    spec("get_concatenated_names", &[], &[], T::StringName),
    spec("get_concatenated_subnames", &[], &[], T::StringName),
    spec("get_name", &[("idx", T::Int)], &[], T::StringName),
    spec("get_name_count", &[], &[], T::Int),
    spec("get_subname", &[("idx", T::Int)], &[], T::StringName),
    spec("get_subname_count", &[], &[], T::Int),
    spec("hash", &[], &[], T::Int),
    spec("is_absolute", &[], &[], T::Bool),
    spec("is_empty", &[], &[], T::Bool),
    spec(
        "slice",
        &[("begin", T::Int), ("end", T::Int)],
        &[D::Int(2147483647)],
        T::NodePath,
    ),
];

fn dispatch(object: &mut Object, name: &str, args: &[Variant]) -> Result<Variant, String> {
    let state = object
        .state::<NodePathState>()
        .ok_or_else(|| "NodePath receiver has no state".to_string())?;
    bodot_core::node_path_methods::call(&state.0, name, args)
        .unwrap_or_else(|| Err(format!("NodePath has no method '{name}()'.")))
}

/// Registers the `NodePath` pseudo-class. Idempotent.
pub fn register_node_path_class() {
    bodot_core::object::init_object_classes();
    if class_db().class_exists("NodePath") {
        return;
    }
    let mut info = ClassInfo::new("NodePath", Some("Object"))
        .constructor(|| Box::new(NodePathState::default()));
    for method in METHODS {
        let defaults: Vec<Variant> = method.defaults.iter().map(|d| d.to_variant()).collect();
        info = info.method(named_method(
            method.name,
            method.args,
            &defaults,
            method.returns,
            MethodFlags(MethodFlags::NORMAL | MethodFlags::CONST),
            dispatch,
        ));
    }
    register_class(info).expect("register NodePath");
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::node_path::NodePath;
    use bodot_core::object::ObjectHandle;
    use bodot_core::string_name::StringName;

    fn setup() {
        register_node_path_class();
    }

    fn path_object(path: &str) -> ObjectHandle {
        let handle = Object::new("NodePath").expect("NodePath is instantiable");
        handle
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .state_mut::<NodePathState>()
            .expect("NodePath state")
            .0 = NodePath::new(path);
        handle
    }

    fn call_on(path: &str, method: &str, args: &[Variant]) -> Variant {
        path_object(path)
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .call(method, args)
            .expect("NodePath method call")
    }

    #[test]
    fn registers_the_xml_surface() {
        setup();
        assert_eq!(METHODS.len(), 11);
        let registered: std::collections::HashSet<String> = class_db()
            .get_method_list("NodePath")
            .iter()
            .map(|method| method.name.to_string())
            .collect();
        for spec in METHODS {
            assert!(
                registered.contains(spec.name),
                "{} is not registered",
                spec.name
            );
        }
    }

    #[test]
    fn dispatches_path_queries() {
        setup();
        assert_eq!(call_on("A/B:pos.x", "get_name_count", &[]), Variant::Int(2));
        assert_eq!(
            call_on("A/B:pos.x", "get_concatenated_names", &[]),
            Variant::StringName(StringName::new("A/B"))
        );
        assert_eq!(
            call_on("A/B:pos.x", "get_subname", &[Variant::Int(0)]),
            Variant::StringName(StringName::new("pos.x"))
        );
        assert_eq!(call_on("/A/B", "is_absolute", &[]), Variant::Bool(true));
        assert_eq!(
            call_on("A/B:pos", "get_as_property_path", &[]),
            Variant::NodePath(NodePath::new(":A/B:pos"))
        );
        assert_eq!(
            call_on("A/B:pos", "slice", &[Variant::Int(1)]),
            Variant::NodePath(NodePath::new("B:pos"))
        );
    }
}
