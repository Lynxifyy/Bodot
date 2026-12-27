//! Bodot `servers` layer: the engine singletons behind the scene tree.
//!
//! `PhysicsServer2D` is the first server here; it owns spaces, bodies, areas and
//! shapes and is stepped by the scene tree (or directly by tests).

pub mod display;
pub mod physics_2d;
pub mod physics_3d;
pub mod rendering;
pub mod text;

/// Registers every server class with `ClassDB`. Idempotent.
pub fn init_server_classes() {
    display::init_display_classes();
    physics_2d::init_physics_2d_classes();
    physics_3d::init_physics_3d_classes();
    text::init_text_server_classes();
    rendering::init_rendering();
}
