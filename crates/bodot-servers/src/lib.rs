//! Bodot `servers` layer: the engine singletons behind the scene tree.
//!
//! `PhysicsServer2D` is the first server here; it owns spaces, bodies, areas and
//! shapes and is stepped by the scene tree (or directly by tests).

pub mod physics_2d;

/// Registers every server class with `ClassDB`. Idempotent.
pub fn init_server_classes() {
    physics_2d::init_physics_2d_classes();
}
