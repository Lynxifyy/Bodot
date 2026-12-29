//! 3D editor orbit camera.
//!
//! Upstream reference: `editor/scene/3d/node_3d_editor_plugin.cpp` and
//! `editor/scene/3d/node_3d_editor_viewport.cpp`. Godot keeps a target point,
//! yaw, pitch and distance; orbiting rotates around the target, panning moves
//! the target in the camera plane, and zoom changes the distance. The camera
//! looks down its local -Z axis, matching `Node3D`/`Camera3D`.

use bodot_core::math::{Projection, Transform3D, Vector2, Vector3, Vector4};
use bodot_servers::display::{GestureEvent, MobileInputEvent};

pub const MIN_DISTANCE: f32 = 0.1;
pub const MAX_DISTANCE: f32 = 10_000.0;
pub const MAX_PITCH: f32 = 1.553_343; // 89 degrees

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitCamera {
    pub target: Vector3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_degrees: f32,
    /// Radians of orbit per pixel of drag.
    pub orbit_sensitivity: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self::new(Vector3::ZERO, 8.0)
    }
}

impl OrbitCamera {
    pub fn new(target: Vector3, distance: f32) -> Self {
        Self {
            target,
            yaw: 0.0,
            // The editor starts above the target so the ground grid is visible.
            pitch: 0.35,
            distance: distance.clamp(MIN_DISTANCE, MAX_DISTANCE),
            fov_degrees: 70.0,
            orbit_sensitivity: 0.005,
        }
    }

    pub fn eye(self) -> Vector3 {
        let cos_pitch = self.pitch.cos();
        let direction = Vector3::new(
            cos_pitch * self.yaw.sin(),
            self.pitch.sin(),
            cos_pitch * self.yaw.cos(),
        );
        self.target + direction * self.distance
    }

    pub fn transform(self) -> Transform3D {
        Transform3D::IDENTITY
            .translated(self.eye())
            .looking_at(self.target, Vector3::UP, false)
    }

    pub fn orbit(&mut self, delta_pixels: Vector2) {
        self.yaw -= delta_pixels.x * self.orbit_sensitivity;
        self.pitch =
            (self.pitch + delta_pixels.y * self.orbit_sensitivity).clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Pans the target in the camera plane. The scale is chosen so one screen
    /// pixel moves the target by the same distance as at the target plane.
    pub fn pan(&mut self, delta_pixels: Vector2, viewport_height: f32) {
        if viewport_height <= 0.0 {
            return;
        }
        let view = self.transform();
        let right = view.basis.get_column(0);
        let up = view.basis.get_column(1);
        let units_per_pixel =
            2.0 * self.distance * (self.fov_degrees.to_radians() * 0.5).tan() / viewport_height;
        self.target -= right * (delta_pixels.x * units_per_pixel);
        self.target += up * (delta_pixels.y * units_per_pixel);
    }

    /// `factor > 1` moves closer, matching pinch and wheel zoom-in.
    pub fn zoom(&mut self, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        self.distance = (self.distance / factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    pub fn apply_mobile(&mut self, event: MobileInputEvent) -> bool {
        let MobileInputEvent::Gesture(gesture) = event else {
            return false;
        };
        match gesture {
            GestureEvent::Pan { delta, .. } => {
                self.orbit(delta);
                true
            }
            GestureEvent::Pinch { scale, .. } => {
                self.zoom(scale);
                true
            }
            GestureEvent::Rotate { radians, .. } => {
                self.yaw += radians;
                true
            }
            GestureEvent::Tap { .. }
            | GestureEvent::DoubleTap { .. }
            | GestureEvent::LongPress { .. } => false,
        }
    }

    /// Projects a world point to viewport pixels. Returns `None` when the point
    /// is behind the camera or outside the depth range.
    pub fn project(self, world: Vector3, viewport_size: Vector2) -> Option<Vector2> {
        if viewport_size.x <= 0.0 || viewport_size.y <= 0.0 {
            return None;
        }
        let view = self.transform().affine_inverse();
        let projection = Projection::create_perspective(
            self.fov_degrees,
            viewport_size.x / viewport_size.y,
            0.05,
            MAX_DISTANCE,
            false,
        );
        let camera_space = view.xform(world);
        let clip = projection.xform(Vector4::new(
            camera_space.x,
            camera_space.y,
            camera_space.z,
            1.0,
        ));
        if clip.w <= 0.0 {
            return None;
        }
        let ndc_x = clip.x / clip.w;
        let ndc_y = clip.y / clip.w;
        Some(Vector2::new(
            (ndc_x * 0.5 + 0.5) * viewport_size.x,
            (0.5 - ndc_y * 0.5) * viewport_size.y,
        ))
    }

    /// A world-space ray through a viewport pixel.
    pub fn ray(self, screen: Vector2, viewport_size: Vector2) -> Option<(Vector3, Vector3)> {
        if viewport_size.x <= 0.0 || viewport_size.y <= 0.0 {
            return None;
        }
        let ndc_x = screen.x / viewport_size.x * 2.0 - 1.0;
        let ndc_y = 1.0 - screen.y / viewport_size.y * 2.0;
        let view = self.transform();
        let right = view.basis.get_column(0);
        let up = view.basis.get_column(1);
        let forward = -view.basis.get_column(2);
        let half_height = (self.fov_degrees.to_radians() * 0.5).tan();
        let half_width = half_height * viewport_size.x / viewport_size.y;
        let direction =
            (forward + right * (ndc_x * half_width) + up * (ndc_y * half_height)).normalized();
        Some((view.origin, direction))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_and_zoom_stay_inside_limits() {
        let mut camera = OrbitCamera::new(Vector3::new(1.0, 2.0, 3.0), 10.0);
        camera.orbit(Vector2::new(100.0, 500.0));
        assert!(camera.yaw < 0.0);
        assert!(camera.pitch <= MAX_PITCH);
        camera.orbit(Vector2::new(0.0, -10000.0));
        assert!(camera.pitch >= -MAX_PITCH);
        camera.zoom(4.0);
        assert!((camera.distance - 2.5).abs() < 1e-5);
        camera.zoom(1e9);
        assert_eq!(camera.distance, MIN_DISTANCE);
        camera.zoom(1e-9);
        assert_eq!(camera.distance, MAX_DISTANCE);
    }

    #[test]
    fn projection_and_ray_agree_on_the_target() {
        let camera = OrbitCamera::new(Vector3::new(0.0, 1.0, 0.0), 8.0);
        let viewport = Vector2::new(1280.0, 720.0);
        let screen = camera
            .project(camera.target, viewport)
            .expect("target visible");
        assert!((screen.x - 640.0).abs() < 1e-3);
        assert!((screen.y - 360.0).abs() < 1e-3);
        let (origin, direction) = camera.ray(screen, viewport).expect("ray");
        let to_target = (camera.target - origin).normalized();
        assert!(direction.dot(to_target) > 0.999);
    }

    #[test]
    fn touch_pan_orbits_and_pinch_zooms() {
        let mut camera = OrbitCamera::new(Vector3::ZERO, 12.0);
        let before_yaw = camera.yaw;
        assert!(
            camera.apply_mobile(MobileInputEvent::Gesture(GestureEvent::Pan {
                position: Vector2::new(100.0, 100.0),
                delta: Vector2::new(40.0, 0.0),
            }),)
        );
        assert!(camera.yaw < before_yaw);
        assert!(
            camera.apply_mobile(MobileInputEvent::Gesture(GestureEvent::Pinch {
                center: Vector2::new(200.0, 200.0),
                scale: 2.0,
            }),)
        );
        assert!((camera.distance - 6.0).abs() < 1e-5);
    }
}
