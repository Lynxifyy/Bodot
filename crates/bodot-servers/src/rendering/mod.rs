//! Rendering server state (`servers/rendering_server.cpp`).
//!
//! Only the pieces the scene layer needs today: the camera table and the
//! viewport size the projection matrices are built from. The Vulkan backend
//! consumes the same table later.

pub mod camera;

pub use camera::{
    camera_create, camera_free, camera_get, camera_set_cull_mask, camera_set_environment,
    camera_set_frustum, camera_set_orthogonal, camera_set_perspective, camera_set_transform,
    CameraInfo,
};

use bodot_core::math::{Aabb, Vector2};
use bodot_core::rid::{Rid, RidAllocator};
use std::sync::{OnceLock, RwLock};

static VIEWPORT_SIZE: RwLock<(i32, i32)> = RwLock::new((1152, 648));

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

/// Render instance owned by a `VisualInstance3D`.
#[derive(Clone, Debug, Default)]
pub struct InstanceInfo {
    pub aabb: Option<Aabb>,
    pub layers: u32,
}

fn instances() -> &'static RidAllocator<InstanceInfo> {
    static INSTANCES: OnceLock<RidAllocator<InstanceInfo>> = OnceLock::new();
    INSTANCES.get_or_init(RidAllocator::new)
}

pub fn instance_create() -> Rid {
    instances().allocate(InstanceInfo::default())
}

pub fn instance_free(rid: Rid) {
    instances().free(rid);
}

pub fn instance_set_aabb(rid: Rid, aabb: Aabb) {
    instances().with_mut(rid, |instance| instance.aabb = Some(aabb));
}

pub fn instance_set_layers(rid: Rid, layers: u32) {
    instances().with_mut(rid, |instance| instance.layers = layers);
}

pub fn instance_get(rid: Rid) -> Option<InstanceInfo> {
    instances().get(rid)
}

pub fn instance_count() -> usize {
    instances().len()
}
