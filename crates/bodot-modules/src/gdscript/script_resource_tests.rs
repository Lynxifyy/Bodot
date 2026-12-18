//! `Script`/`GDScript` resource tests and the `Object.script` property.

use bodot_core::object::{ObjectDb, ObjectId};
use bodot_core::variant::Variant;
use bodot_scene::make_node;

use crate::gdscript::script_resource::{
    gdscript_state, init_gdscript_classes, is_gdscript, new_gdscript,
};

fn object_id(handle: &bodot_core::object::ObjectHandle) -> u64 {
    handle.lock().unwrap().get_instance_id().get_id()
}

#[test]
fn gdscript_resource_exposes_source_and_base_type() {
    init_gdscript_classes();
    let script = new_gdscript(
        "extends Node2D\n\nfunc ping() -> void:\n\tpass\n",
        "res://a.gd",
    )
    .expect("create");

    assert!(is_gdscript(&script));
    assert_eq!(
        script.lock().unwrap().call("get_source_code", &[]).unwrap(),
        Variant::String("extends Node2D\n\nfunc ping() -> void:\n\tpass\n".into())
    );
    assert_eq!(
        script
            .lock()
            .unwrap()
            .call("get_instance_base_type", &[])
            .unwrap(),
        Variant::String("Node2D".into())
    );
    assert_eq!(
        script.lock().unwrap().call("can_instantiate", &[]).unwrap(),
        Variant::Bool(true)
    );
    assert_eq!(
        script.lock().unwrap().call("reload", &[]).unwrap(),
        Variant::Int(0)
    );

    script
        .lock()
        .unwrap()
        .call("set_source_code", &[Variant::String("func (\n".into())])
        .expect("set_source_code");
    assert_eq!(
        script.lock().unwrap().call("can_instantiate", &[]).unwrap(),
        Variant::Bool(false)
    );
    assert_eq!(
        gdscript_state(&script).map(|state| state.path),
        Some("res://a.gd".to_string())
    );
}

#[test]
fn object_script_property_round_trips() {
    init_gdscript_classes();
    let node = make_node("Node", "Root").expect("node");
    let script = new_gdscript("extends Node\n", "res://b.gd").expect("script");
    let script_id = object_id(&script);

    node.lock()
        .unwrap()
        .set("script", Variant::Object(script_id));
    assert!(node.lock().unwrap().get_script().is_some());
    assert_eq!(
        node.lock().unwrap().get("script"),
        Variant::Object(script_id)
    );
    assert!(ObjectDb::get(ObjectId::from_raw(script_id)).is_some());

    node.lock().unwrap().set("script", Variant::Nil);
    assert!(node.lock().unwrap().get_script().is_none());
    assert_eq!(node.lock().unwrap().get("script"), Variant::Nil);
}

#[test]
fn source_code_property_matches_the_accessors() {
    init_gdscript_classes();
    let script = new_gdscript("extends Node\n", "res://c.gd").expect("script");
    {
        let mut object = script.lock().unwrap();
        object.set("source_code", Variant::String("extends Node2D\n".into()));
        assert_eq!(
            object.get("source_code"),
            Variant::String("extends Node2D\n".into())
        );
        assert_eq!(object.get("path"), Variant::String("res://c.gd".into()));
    }
    assert_eq!(
        gdscript_state(&script).map(|state| state.source),
        Some("extends Node2D\n".to_string())
    );
}
