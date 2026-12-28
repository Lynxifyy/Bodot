//! Camera table (`RenderingServer::camera_*`).
//!
//! `Camera3D` owns one RID per node. The stored transform is the renderer's
//! view transform (the inverse of the node's global transform), matching
//! upstream, so `Camera3D.get_camera_transform` and the future Vulkan pass read
//! the same value.

use bodot_core::math::{Projection, Transform3D, Vector2};
use bodot_core::rid::{Rid, RidAllocator};
use std::sync::OnceLock;

pub mod projection_type {
    pub const PERSPECTIVE: i64 = 0;
    pub const ORTHOGONAL: i64 = 1;
    pub const FRUSTUM: i64 = 2;
}

#[derive(Clone, Debug)]
pub struct CameraInfo {
    pub projection: Projection,
    pub transform: Transform3D,
    pub projection_type: i64,
    pub fov: f32,
    pub size: f32,
    pub frustum_offset: Vector2,
    pub near: f32,
    pub far: f32,
    pub aspect: f32,
    pub cull_mask: u32,
    pub environment: Rid,
    pub attributes: Rid,
    pub compositor: Rid,
    pub doppler_tracking: i64,
}

impl Default for CameraInfo {
    fn default() -> Self {
        Self {
            projection: Projection::IDENTITY,
            transform: Transform3D::IDENTITY,
            projection_type: projection_type::PERSPECTIVE,
            fov: 75.0,
            size: 1.0,
            frustum_offset: Vector2::ZERO,
            near: 0.05,
            far: 4000.0,
            aspect: 16.0 / 9.0,
            cull_mask: 0x000F_FFFF,
            environment: Rid::none(),
            attributes: Rid::none(),
            compositor: Rid::none(),
            doppler_tracking: 0,
        }
    }
}

fn cameras() -> &'static RidAllocator<CameraInfo> {
    static CAMERAS: OnceLock<RidAllocator<CameraInfo>> = OnceLock::new();
    CAMERAS.get_or_init(RidAllocator::new)
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    cameras().clear();
}

pub fn camera_create() -> Rid {
    cameras().allocate(CameraInfo::default())
}

pub fn camera_free(rid: Rid) {
    cameras().free(rid);
}

pub fn camera_get(rid: Rid) -> Option<CameraInfo> {
    cameras().get(rid)
}

pub fn camera_contains(rid: Rid) -> bool {
    cameras().contains(rid)
}

pub fn camera_set_transform(rid: Rid, transform: Transform3D) {
    cameras().with_mut(rid, |camera| camera.transform = transform);
}

pub fn camera_set_perspective(rid: Rid, fov: f32, aspect: f32, near: f32, far: f32) {
    cameras().with_mut(rid, |camera| {
        camera.projection_type = projection_type::PERSPECTIVE;
        camera.fov = fov;
        camera.aspect = aspect;
        camera.near = near;
        camera.far = far;
        camera.projection = Projection::create_perspective(fov, aspect, near, far, false);
    });
}

pub fn camera_set_orthogonal(rid: Rid, size: f32, aspect: f32, near: f32, far: f32) {
    cameras().with_mut(rid, |camera| {
        camera.projection_type = projection_type::ORTHOGONAL;
        camera.size = size;
        camera.aspect = aspect;
        camera.near = near;
        camera.far = far;
        camera.projection = Projection::create_orthogonal_aspect(size, aspect, near, far, false);
    });
}

pub fn camera_set_frustum(rid: Rid, size: f32, offset: Vector2, near: f32, far: f32) {
    cameras().with_mut(rid, |camera| {
        camera.projection_type = projection_type::FRUSTUM;
        camera.size = size;
        camera.frustum_offset = offset;
        camera.near = near;
        camera.far = far;
        camera.projection =
            Projection::create_frustum_aspect(size, camera.aspect, offset, near, far, false);
    });
}

pub fn camera_set_cull_mask(rid: Rid, mask: u32) {
    cameras().with_mut(rid, |camera| camera.cull_mask = mask);
}

pub fn camera_set_environment(rid: Rid, environment: Rid) {
    cameras().with_mut(rid, |camera| camera.environment = environment);
}

/// Cameras currently alive, for the render pass and for tests.
pub fn camera_count() -> usize {
    cameras().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cameras_round_trip_projection_and_transform() {
        let _guard = crate::rendering::test_lock();
        crate::rendering::reset_for_tests();
        let rid = camera_create();
        assert!(rid.is_valid());
        camera_set_perspective(rid, 60.0, 1.5, 0.1, 100.0);
        camera_set_transform(rid, Transform3D::IDENTITY);
        let camera = camera_get(rid).expect("camera must exist");
        assert_eq!(camera.projection_type, projection_type::PERSPECTIVE);
        assert!((camera.projection.get_z_near() - 0.1).abs() < 1e-4);
        assert!((camera.projection.get_z_far() - 100.0).abs() < 1e-3);
        camera_set_orthogonal(rid, 4.0, 1.0, 0.05, 50.0);
        let camera = camera_get(rid).unwrap();
        assert!(camera.projection.is_orthogonal());
        camera_free(rid);
        assert!(camera_get(rid).is_none());
    }
}
