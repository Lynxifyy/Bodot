//! Engine singleton registry.
//!
//! Upstream, `@GlobalScope` exposes 42 engine singletons as global identifiers
//! (`core/config/engine.cpp` + `main/main.cpp` register them with
//! `Engine::register_singleton`). Bodot builds the same identifiers, but a
//! singleton is only reachable once its class has a real implementation. The
//! unbuilt ones are listed in `PARITY_LOG.md` and `parity_manifest.json`
//! instead of being backed by an empty stub object.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use bodot_core::object::{class_db, Object, ObjectHandle};
use bodot_core::variant::Variant;

/// The `@GlobalScope` singleton properties, in `doc/classes/@GlobalScope.xml` order.
pub const SINGLETONS: &[&str] = &[
    "AccessibilityServer",
    "AudioServer",
    "CameraServer",
    "ClassDB",
    "DisplayServer",
    "EditorInterface",
    "Engine",
    "EngineDebugger",
    "GDExtensionManager",
    "GDScriptLanguageProtocol",
    "Geometry2D",
    "Geometry3D",
    "IP",
    "Input",
    "InputMap",
    "JavaClassWrapper",
    "JavaScriptBridge",
    "Marshalls",
    "NativeMenu",
    "NavigationMeshGenerator",
    "NavigationServer2D",
    "NavigationServer2DManager",
    "NavigationServer3D",
    "NavigationServer3DManager",
    "OS",
    "Performance",
    "PhysicsServer2D",
    "PhysicsServer2DManager",
    "PhysicsServer3D",
    "PhysicsServer3DManager",
    "ProjectSettings",
    "RenderingServer",
    "ResourceLoader",
    "ResourceSaver",
    "ResourceUID",
    "TextServerManager",
    "TextureStreaming",
    "ThemeDB",
    "Time",
    "TranslationServer",
    "WorkerThreadPool",
    "XRServer",
];

/// Singletons backed by a real class implementation in Bodot.
pub const IMPLEMENTED: &[&str] = &[
    "AudioServer",
    "ClassDB",
    "Engine",
    "Geometry2D",
    "Geometry3D",
    "InputMap",
    "Marshalls",
    "NavigationServer3D",
    "OS",
    "Performance",
    "PhysicsServer2D",
    "PhysicsServer3D",
    "ProjectSettings",
    "RenderingServer",
    "ResourceLoader",
    "ResourceSaver",
    "ResourceUID",
    "Time",
    "TranslationServer",
    "WorkerThreadPool",
];

fn registry() -> &'static Mutex<HashMap<&'static str, ObjectHandle>> {
    static REGISTRY: OnceLock<Mutex<HashMap<&'static str, ObjectHandle>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_registry() -> std::sync::MutexGuard<'static, HashMap<&'static str, ObjectHandle>> {
    registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn canonical_name(name: &str) -> Option<&'static str> {
    SINGLETONS.iter().copied().find(|known| *known == name)
}

pub fn is_known(name: &str) -> bool {
    canonical_name(name).is_some()
}

pub fn is_implemented(name: &str) -> bool {
    IMPLEMENTED.contains(&name)
}

/// Returns the singleton object, creating it on first use. `Err` names the
/// reason instead of returning a placeholder object.
pub fn get(name: &str) -> Result<Variant, String> {
    let name = canonical_name(name).ok_or_else(|| format!("Unknown engine singleton '{name}'."))?;
    if !is_implemented(name) {
        return Err(format!(
            "Engine singleton '{name}' is not implemented in Bodot yet."
        ));
    }

    let mut registry = lock_registry();
    if let Some(handle) = registry.get(name) {
        return Ok(Variant::Object(instance_id(handle)));
    }
    if !class_db().class_exists(name) {
        return Err(format!(
            "Engine singleton '{name}' has no registered class in Bodot."
        ));
    }
    let handle = Object::new(name)
        .ok_or_else(|| format!("Could not instantiate engine singleton '{name}'."))?;
    let id = instance_id(&handle);
    registry.insert(name, handle);
    Ok(Variant::Object(id))
}

fn instance_id(handle: &ObjectHandle) -> u64 {
    handle
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get_instance_id()
        .get_id()
}

/// Drops the cached objects. Tests use this; the engine keeps singletons for
/// the whole process, as upstream does.
pub fn reset() {
    lock_registry().clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        let guard = LOCK.lock().unwrap_or_else(|error| error.into_inner());
        crate::init_bag_classes();
        reset();
        guard
    }

    #[test]
    fn engine_singleton_is_stable() {
        let _guard = setup();
        let first = get("Engine").expect("Engine is implemented");
        let second = get("Engine").expect("Engine is implemented");
        assert_eq!(first, second);
        match first {
            Variant::Object(id) => assert!(id != 0),
            other => panic!("expected an object, got {other:?}"),
        }
    }

    #[test]
    fn rendering_server_singleton_is_real() {
        let _guard = setup();
        let server = get("RenderingServer").expect("RenderingServer is implemented");
        match server {
            Variant::Object(id) => assert!(id != 0),
            other => panic!("expected an object, got {other:?}"),
        }
        assert_eq!(get("RenderingServer").unwrap(), server);
    }

    #[test]
    fn lists_cover_the_global_scope_surface() {
        assert_eq!(SINGLETONS.len(), 42);
        for name in IMPLEMENTED {
            assert!(is_known(name), "{name} is not a @GlobalScope singleton");
        }
        assert_eq!(
            SINGLETONS
                .iter()
                .filter(|name| !IMPLEMENTED.contains(name))
                .count(),
            22
        );
    }

    #[test]
    fn unbuilt_singletons_report_their_state() {
        let _guard = setup();
        for name in ["Input", "DisplayServer", "XRServer"] {
            let error = get(name).expect_err("not implemented");
            assert!(error.contains("not implemented"), "{name}: {error}");
        }
        assert!(get("NotASingleton").is_err());
    }
}
