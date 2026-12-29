//! Translate-gizmo hit testing.
//!
//! Upstream reference: `editor/scene/3d/node_3d_editor_plugin.cpp`
//! (`select_gizmo_highlight_axis`, `_update_transform_gizmo_view`) and
//! `editor/scene/3d/node_3d_editor_gizmos.cpp`. A translate gizmo draws one
//! segment per world axis from the selected object's origin. The editor picks
//! the segment nearest to the pointer, with a larger tolerance for touch.

use crate::viewport_3d::OrbitCamera;
use bodot_core::math::{Vector2, Vector3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoAxis {
    X,
    Y,
    Z,
}

impl GizmoAxis {
    pub fn vector(self) -> Vector3 {
        match self {
            Self::X => Vector3::new(1.0, 0.0, 0.0),
            Self::Y => Vector3::new(0.0, 1.0, 0.0),
            Self::Z => Vector3::new(0.0, 0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoHit {
    pub axis: GizmoAxis,
    /// Distance from the pointer to the projected axis segment.
    pub distance: f32,
    pub start: Vector2,
    pub end: Vector2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Mouse,
    Touch,
}

impl PointerKind {
    fn tolerance(self) -> f32 {
        match self {
            Self::Mouse => 8.0,
            Self::Touch => 24.0,
        }
    }
}

/// Picks the nearest translate-gizmo axis under `pointer`.
pub fn hit_translate_gizmo(
    camera: OrbitCamera,
    viewport_size: Vector2,
    origin: Vector3,
    axis_length: f32,
    pointer: Vector2,
    kind: PointerKind,
) -> Option<GizmoHit> {
    if axis_length <= 0.0 {
        return None;
    }
    let start = camera.project(origin, viewport_size)?;
    let mut best: Option<GizmoHit> = None;
    for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
        let world_end = origin + axis.vector() * axis_length;
        let Some(end) = camera.project(world_end, viewport_size) else {
            continue;
        };
        let distance = distance_to_segment(pointer, start, end);
        if distance > kind.tolerance() {
            continue;
        }
        if best.map(|hit| distance < hit.distance).unwrap_or(true) {
            best = Some(GizmoHit {
                axis,
                distance,
                start,
                end,
            });
        }
    }
    best
}

fn distance_to_segment(point: Vector2, start: Vector2, end: Vector2) -> f32 {
    let segment = end - start;
    let length_squared = segment.length_squared();
    if length_squared <= f32::EPSILON {
        return (point - start).length();
    }
    let t = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    (point - (start + segment * t)).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_axis_nearest_to_the_pointer() {
        let mut camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        camera.yaw = 0.7;
        camera.pitch = -0.3;
        let viewport = Vector2::new(1280.0, 720.0);
        for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
            let end = camera
                .project(axis.vector() * 1.2, viewport)
                .expect("axis end visible");
            let hit = hit_translate_gizmo(
                camera,
                viewport,
                Vector3::ZERO,
                1.2,
                end,
                PointerKind::Mouse,
            )
            .expect("axis hit");
            assert_eq!(hit.axis, axis);
            assert!(hit.distance < 1e-3);
        }
        let miss = hit_translate_gizmo(
            camera,
            viewport,
            Vector3::ZERO,
            1.2,
            Vector2::new(5.0, 5.0),
            PointerKind::Mouse,
        );
        assert!(miss.is_none());
    }

    #[test]
    fn touch_uses_a_larger_tolerance() {
        let camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        let viewport = Vector2::new(1280.0, 720.0);
        let end = camera
            .project(Vector3::new(1.2, 0.0, 0.0), viewport)
            .expect("axis end visible");
        let pointer = end + Vector2::new(0.0, 14.0);
        assert!(hit_translate_gizmo(
            camera,
            viewport,
            Vector3::ZERO,
            1.2,
            pointer,
            PointerKind::Mouse,
        )
        .is_none());
        assert_eq!(
            hit_translate_gizmo(
                camera,
                viewport,
                Vector3::ZERO,
                1.2,
                pointer,
                PointerKind::Touch,
            )
            .expect("touch hit")
            .axis,
            GizmoAxis::X
        );
    }
}
