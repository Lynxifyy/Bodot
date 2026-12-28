//! Headless rendering server (`servers/rendering/rendering_server_default.cpp`).
//!
//! A3 covers the CPU side of the renderer: the canvas and 3D scene graphs,
//! viewport/camera binding, culling and a recorded command buffer. A5 adds the
//! real Vulkan device in `bodot-drivers`; `gpu_submit` translates canvas
//! commands into GPU vertices, and `device_class` exposes the device to
//! `ClassDB`. Textured canvas items, 3D mesh storage and draw lists are still
//! pending. The device consumes [`RenderCommand`] without re-walking the scene.

pub mod camera;
pub mod canvas;
pub mod class;
pub mod collect;
pub mod command;
mod device_class;
pub mod gpu_storage;
pub mod gpu_submit;
mod mesh_arrays;
mod rd_classes;
pub mod scene;

pub use camera::{
    camera_contains, camera_create, camera_free, camera_get, camera_set_cull_mask,
    camera_set_environment, camera_set_frustum, camera_set_orthogonal, camera_set_perspective,
    camera_set_transform, CameraInfo,
};
pub use class::{init_rendering_classes, RenderingServerState};
pub use collect::{command_buffer, command_count, draw, force_draw, frame_number, free_rid, has};
pub use command::{CanvasDraw, CanvasItemDraw, RenderCommand, SceneInstanceDraw};
pub use device_class::{init_rendering_device_class, RenderingDeviceState};
pub use gpu_storage::{
    mesh_add_surface, mesh_surface_info, mesh_upload, render_viewport, texture_2d_create,
    texture_2d_free, texture_2d_get, texture_2d_is_valid, texture_2d_update, GpuStorageError,
};
pub use rd_classes::init_rd_classes;
pub use scene::{
    instance_count, instance_create, instance_free, instance_get, instance_set_aabb,
    instance_set_custom_aabb, instance_set_layers, instance_set_scenario, instance_set_transform,
    instance_set_visible, mesh_create, mesh_get_surface_count, scenario_create, viewport_create,
    viewport_get, InstanceInfo,
};

use bodot_core::math::Vector2;
use std::sync::{OnceLock, RwLock};

static VIEWPORT_SIZE: RwLock<(i32, i32)> = RwLock::new((1152, 648));

/// Tests share the global render tables; serializing them keeps RID counts and
/// command buffers deterministic.
#[cfg(test)]
pub(crate) fn test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Drops every scene RID and recorded command. Tests that touch the shared
/// render tables call this under [`test_lock`] so one test cannot observe
/// another's leftovers.
#[cfg(test)]
pub(crate) fn reset_for_tests() {
    canvas::reset_for_tests();
    scene::reset_for_tests();
    camera::reset_for_tests();
    collect::reset_for_tests();
    set_viewport_size(1152, 648);
}

pub fn viewport_size() -> Vector2 {
    let (width, height) = *VIEWPORT_SIZE.read().unwrap_or_else(|e| e.into_inner());
    Vector2::new(width as f32, height as f32)
}

pub fn set_viewport_size(width: i32, height: i32) {
    *VIEWPORT_SIZE.write().unwrap_or_else(|e| e.into_inner()) = (width.max(1), height.max(1));
}

pub fn viewport_aspect() -> f32 {
    let size = viewport_size();
    size.x / size.y
}

/// Ensures the renderer class is registered before other systems query it.
pub fn init_rendering() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(init_rendering_classes);
}

#[cfg(test)]
mod tests;
