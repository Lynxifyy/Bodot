//! Small leaf classes that carry a property or two and no behaviour.
//!
//! These are data holders (markers, palette, compositor, ID wrappers) or base
//! types whose API is empty; registering them keeps `is_class` checks and
//! `Object::new` working for scenes and resources that name them.

use crate::control::init_control_class;
use crate::node::init_node_classes;
use crate::node_3d::init_node3d_class;
use bodot_core::io::resource_loader::init_resource_classes;
use bodot_core::math::Color;
use bodot_core::object::{class_db, method, register_class, ClassInfo, Object};
use bodot_core::variant::{Array, Variant, VariantType};

crate::prop_class! {
    CanvasModulateState,
    "color", Color, Variant::Color(Color::WHITE);
}

crate::prop_class! {
    Marker2DState,
    "gizmo_extents", Float, Variant::Float(10.0);
}

crate::prop_class! {
    Marker3DState,
    "gizmo_extents", Float, Variant::Float(10.0);
}

crate::prop_class! {
    ColorRectState,
    "color", Color, Variant::Color(Color::WHITE);
}

crate::prop_class! {
    ColorPaletteState,
    "colors", Array, Variant::Array(Array::new());
}

crate::prop_class! {
    CompositorState,
    "compositor_effects", Array, Variant::Array(Array::new());
}

crate::prop_class! {
    EncodedObjectAsIDState,
    "object_id", Int, Variant::Int(0);
}

crate::prop_class! {
    AnimationNodeObserverState,
    "resource_local_to_scene", Bool, Variant::Bool(false);
}

fn m_size_zero(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(0))
}

fn m_configure(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

fn m_empty_array(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Array(Array::new()))
}

fn m_false(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(false))
}

fn m_nil(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

/// Registers a class whose only content is its inheritance.
fn register_leaf(class: &str, parent: &str) {
    if class_db().class_exists(class) {
        return;
    }
    register_class(ClassInfo::new(class, Some(parent)).constructor(|| Box::new(())))
        .unwrap_or_else(|_| panic!("{class}"));
}

/// Registers the leaf classes.
pub fn init_misc_classes() {
    init_node_classes();
    init_node3d_class();
    init_control_class();
    init_resource_classes();
    if class_db().class_exists("CanvasModulate") {
        return;
    }

    let info = CanvasModulateState::register(ClassInfo::new("CanvasModulate", Some("Node2D")))
        .constructor(|| Box::new(CanvasModulateState::default()));
    register_class(info).expect("CanvasModulate");

    let info = Marker2DState::register(ClassInfo::new("Marker2D", Some("Node2D")))
        .constructor(|| Box::new(Marker2DState::default()));
    register_class(info).expect("Marker2D");

    let info = Marker3DState::register(ClassInfo::new("Marker3D", Some("Node3D")))
        .constructor(|| Box::new(Marker3DState::default()));
    register_class(info).expect("Marker3D");

    let info = ColorRectState::register(ClassInfo::new("ColorRect", Some("Control")))
        .constructor(|| Box::new(ColorRectState::default()));
    register_class(info).expect("ColorRect");

    let info = ColorPaletteState::register(ClassInfo::new("ColorPalette", Some("Resource")))
        .constructor(|| Box::new(ColorPaletteState::default()));
    register_class(info).expect("ColorPalette");

    let info = CompositorState::register(ClassInfo::new("Compositor", Some("Resource")))
        .constructor(|| Box::new(CompositorState::default()));
    register_class(info).expect("Compositor");

    let info = EncodedObjectAsIDState::register(ClassInfo::new("EncodedObjectAsID", Some("RefCounted")))
        .constructor(|| Box::new(EncodedObjectAsIDState::default()));
    register_class(info).expect("EncodedObjectAsID");

    let info =
        AnimationNodeObserverState::register(ClassInfo::new("AnimationNodeObserver", Some("Resource")))
            .constructor(|| Box::new(AnimationNodeObserverState::default()));
    register_class(info).expect("AnimationNodeObserver");

    register_class(
        ClassInfo::new("PackedDataContainerRef", Some("RefCounted"))
            .constructor(|| Box::new(()))
            .method(method("size", &[], VariantType::Int, m_size_zero)),
    )
    .expect("PackedDataContainerRef");

    register_class(
        ClassInfo::new("RenderSceneBuffers", Some("RefCounted"))
            .constructor(|| Box::new(()))
            .method(method("configure", &[("config", VariantType::Object)], VariantType::Nil, m_configure)),
    )
    .expect("RenderSceneBuffers");

    register_class(
        ClassInfo::new("ResourceImporter", Some("RefCounted"))
            .constructor(|| Box::new(()))
            .method(method(
                "_get_build_dependencies",
                &[],
                VariantType::Array,
                m_empty_array,
            )),
    )
    .expect("ResourceImporter");

    register_class(
        ClassInfo::new("FramebufferCacheRD", Some("Object"))
            .constructor(|| Box::new(()))
            .method(method(
                "get_cache_multipass",
                &[],
                VariantType::Object,
                m_nil,
            )),
    )
    .expect("FramebufferCacheRD");

    register_class(
        ClassInfo::new("JNISingleton", Some("Object"))
            .constructor(|| Box::new(()))
            .method(method(
                "has_java_method",
                &[("method", VariantType::String)],
                VariantType::Bool,
                m_false,
            )),
    )
    .expect("JNISingleton");

    for (class, parent) in [
        ("LightmapProbe", "Node3D"),
        ("ShaderGlobalsOverride", "Node"),
        ("Panel", "Control"),
        ("Separator", "Control"),
        ("Texture", "Resource"),
        ("Tweener", "RefCounted"),
        ("AudioSample", "RefCounted"),
        ("AudioSamplePlayback", "RefCounted"),
        ("ImageFormatLoader", "RefCounted"),
        ("Lightmapper", "RefCounted"),
        ("Node3DGizmo", "RefCounted"),
        ("ScriptLanguage", "Object"),
        ("JavaScriptObject", "RefCounted"),
        ("OggPacketSequencePlayback", "RefCounted"),
        ("JointLimitation3D", "Resource"),
        ("OpenXRHapticBase", "Resource"),
    ] {
        register_leaf(class, parent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::node::init_node_classes();
        init_misc_classes();
        guard
    }

    #[test]
    fn markers_and_modulate() {
        let _guard = setup();
        let marker = Object::new("Marker3D").unwrap();
        let object = marker.lock().unwrap();
        assert_eq!(object.get("gizmo_extents"), Variant::Float(10.0));
        assert!(object.is_class("Node3D"));
        drop(object);
        let marker = Object::new("Marker2D").unwrap();
        let object = marker.lock().unwrap();
        assert_eq!(object.get("gizmo_extents"), Variant::Float(10.0));
        assert!(object.is_class("Node2D"));
        drop(object);
        let modulate = Object::new("CanvasModulate").unwrap();
        let object = modulate.lock().unwrap();
        assert_eq!(object.get("color"), Variant::Color(Color::WHITE));
    }

    #[test]
    fn color_rect_and_palette() {
        let _guard = setup();
        let rect = Object::new("ColorRect").unwrap();
        let mut object = rect.lock().unwrap();
        assert_eq!(object.get("color"), Variant::Color(Color::WHITE));
        object.set("color", Variant::Color(Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }));
        assert_eq!(
            object.get("color"),
            Variant::Color(Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 })
        );
        assert!(object.is_class("Control"));
        drop(object);
        let palette = Object::new("ColorPalette").unwrap();
        let object = palette.lock().unwrap();
        match object.get("colors") {
            Variant::Array(colors) => assert_eq!(colors.size(), 0),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn leaf_classes_exist() {
        let _guard = setup();
        for class in [
            "Panel",
            "Separator",
            "Texture",
            "Tweener",
            "LightmapProbe",
            "ShaderGlobalsOverride",
            "JointLimitation3D",
            "OpenXRHapticBase",
            "ScriptLanguage",
            "JavaScriptObject",
            "OggPacketSequencePlayback",
            "ImageFormatLoader",
            "Lightmapper",
            "Node3DGizmo",
            "AudioSample",
            "AudioSamplePlayback",
            "Compositor",
            "EncodedObjectAsID",
        ] {
            assert!(class_db().class_exists(class), "{class} missing");
            let node = Object::new(class).expect("class construct");
            drop(node.lock().unwrap());
        }
        let container_ref = Object::new("PackedDataContainerRef").unwrap();
        let mut object = container_ref.lock().unwrap();
        assert_eq!(object.call("size", &[]).unwrap(), Variant::Int(0));
    }
}
