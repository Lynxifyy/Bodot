//! Transform gizmo geometry and hit testing.
//!
//! Upstream reference: `editor/scene/3d/node_3d_editor_plugin.cpp`
//! (`select_gizmo_highlight_axis`, `_update_transform_gizmo_view`),
//! `editor/scene/3d/node_3d_editor_viewport.cpp` and
//! `editor/scene/canvas_item_editor_plugin.cpp`. The editor exposes one handle
//! per axis: line handles for translate/scale and rings for rotate. Local space
//! replaces the world axes with the selected node's basis; the hit test is the
//! same either way.

use crate::viewport_2d::Viewport2D;
use crate::viewport_3d::OrbitCamera;
use bodot_core::math::{snapped, Vector2, Vector3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformMode {
    Translate,
    Rotate,
    Scale,
}

impl TransformMode {
    pub fn action_name(self) -> &'static str {
        match self {
            Self::Translate => "Translate",
            Self::Rotate => "Rotate",
            Self::Scale => "Scale",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformSpace {
    Global,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformSnap {
    pub enabled: bool,
    pub translate: f32,
    pub rotate_degrees: f32,
    pub scale: f32,
}

impl Default for TransformSnap {
    fn default() -> Self {
        Self {
            enabled: false,
            translate: 1.0,
            rotate_degrees: 15.0,
            scale: 0.1,
        }
    }
}

impl TransformSnap {
    pub fn step(self, mode: TransformMode, fine: bool) -> f32 {
        let step = match mode {
            TransformMode::Translate => self.translate,
            TransformMode::Rotate => self.rotate_degrees.to_radians(),
            TransformMode::Scale => self.scale,
        };
        if fine {
            step * 0.1
        } else {
            step
        }
    }

    pub fn apply(self, value: f32, mode: TransformMode, fine: bool) -> f32 {
        if !self.enabled || value == 0.0 {
            return value;
        }
        snapped(value, self.step(mode, fine).max(f32::EPSILON))
    }
}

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

    pub fn vector_2d(self) -> Vector2 {
        match self {
            Self::X => Vector2::new(1.0, 0.0),
            Self::Y => Vector2::new(0.0, 1.0),
            Self::Z => Vector2::ZERO,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoHit {
    pub axis: GizmoAxis,
    /// Distance from the pointer to the projected handle.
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
    hit_gizmo_3d(
        Gizmo3D {
            camera,
            viewport_size,
            origin,
            mode: TransformMode::Translate,
            axes: [Vector3::RIGHT, Vector3::UP, Vector3::new(0.0, 0.0, 1.0)],
            axis_length,
            kind,
        },
        pointer,
    )
}

/// Hit tests a 3D gizmo. `axes` are world-space directions, so a local-space
/// gizmo passes the selected node's basis columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gizmo3D {
    pub camera: OrbitCamera,
    pub viewport_size: Vector2,
    pub origin: Vector3,
    pub mode: TransformMode,
    pub axes: [Vector3; 3],
    pub axis_length: f32,
    pub kind: PointerKind,
}

pub fn hit_gizmo_3d(gizmo: Gizmo3D, pointer: Vector2) -> Option<GizmoHit> {
    let Gizmo3D {
        camera,
        viewport_size,
        origin,
        mode,
        axes,
        axis_length,
        kind,
    } = gizmo;
    if axis_length <= 0.0 {
        return None;
    }
    let start = camera.project(origin, viewport_size)?;
    let mut best: Option<GizmoHit> = None;
    for (axis, direction) in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z]
        .into_iter()
        .zip(axes)
    {
        let direction = direction.normalized();
        if direction == Vector3::ZERO {
            continue;
        }
        match mode {
            TransformMode::Translate | TransformMode::Scale => {
                let Some(end) = camera.project(origin + direction * axis_length, viewport_size)
                else {
                    continue;
                };
                let distance = distance_to_segment(pointer, start, end);
                if distance <= kind.tolerance()
                    && best.map(|hit| distance < hit.distance).unwrap_or(true)
                {
                    best = Some(GizmoHit {
                        axis,
                        distance,
                        start,
                        end,
                    });
                }
            }
            TransformMode::Rotate => {
                if let Some((distance, end)) = distance_to_ring(
                    camera,
                    viewport_size,
                    origin,
                    direction,
                    axis_length,
                    pointer,
                ) {
                    if distance <= kind.tolerance()
                        && best.map(|hit| distance < hit.distance).unwrap_or(true)
                    {
                        best = Some(GizmoHit {
                            axis,
                            distance,
                            start,
                            end,
                        });
                    }
                }
            }
        }
    }
    best
}

/// Hit tests a 2D gizmo. `axes` are world-space directions; local space passes
/// the node's rotated X/Y axes.
pub fn hit_gizmo_2d(
    view: Viewport2D,
    origin: Vector2,
    mode: TransformMode,
    axes: [Vector2; 2],
    pointer: Vector2,
    kind: PointerKind,
) -> Option<GizmoHit> {
    let start = view.world_to_screen(origin);
    let mut best: Option<GizmoHit> = None;
    for (axis, direction) in [GizmoAxis::X, GizmoAxis::Y].into_iter().zip(axes) {
        let direction = direction.normalized();
        if direction == Vector2::ZERO {
            continue;
        }
        match mode {
            TransformMode::Translate | TransformMode::Scale => {
                let end = start + direction * GIZMO_2D_SCREEN_LENGTH;
                let distance = distance_to_segment(pointer, start, end);
                if distance <= kind.tolerance()
                    && best.map(|hit| distance < hit.distance).unwrap_or(true)
                {
                    best = Some(GizmoHit {
                        axis,
                        distance,
                        start,
                        end,
                    });
                }
            }
            TransformMode::Rotate => {
                let Some((distance, end)) =
                    distance_to_screen_ring(start, GIZMO_2D_SCREEN_LENGTH, pointer)
                else {
                    continue;
                };
                if distance <= kind.tolerance()
                    && best.map(|hit| distance < hit.distance).unwrap_or(true)
                {
                    best = Some(GizmoHit {
                        axis,
                        distance,
                        start,
                        end,
                    });
                }
            }
        }
    }
    best
}

pub const GIZMO_2D_SCREEN_LENGTH: f32 = 64.0;

fn distance_to_ring(
    camera: OrbitCamera,
    viewport_size: Vector2,
    origin: Vector3,
    axis: Vector3,
    radius: f32,
    pointer: Vector2,
) -> Option<(f32, Vector2)> {
    let (u, v) = perpendicular_basis(axis);
    let mut previous: Option<Vector2> = None;
    let mut best: Option<(f32, Vector2)> = None;
    for step in 0..=ROTATE_RING_SEGMENTS {
        let angle = step as f32 / ROTATE_RING_SEGMENTS as f32 * std::f32::consts::TAU;
        let world = origin + (u * angle.cos() + v * angle.sin()) * radius;
        let Some(screen) = camera.project(world, viewport_size) else {
            previous = None;
            continue;
        };
        if let Some(from) = previous {
            let distance = distance_to_segment(pointer, from, screen);
            if best.map(|(best, _)| distance < best).unwrap_or(true) {
                best = Some((distance, screen));
            }
        }
        previous = Some(screen);
    }
    best
}

fn distance_to_screen_ring(
    center: Vector2,
    radius: f32,
    pointer: Vector2,
) -> Option<(f32, Vector2)> {
    let offset = pointer - center;
    if offset.length_squared() <= f32::EPSILON {
        return None;
    }
    let direction = offset.normalized();
    let end = center + direction * radius;
    Some(((pointer - end).length(), end))
}

fn perpendicular_basis(axis: Vector3) -> (Vector3, Vector3) {
    let helper = if axis.y.abs() < 0.9 {
        Vector3::UP
    } else {
        Vector3::RIGHT
    };
    let u = axis.cross(helper).normalized();
    let v = axis.cross(u).normalized();
    (u, v)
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

const ROTATE_RING_SEGMENTS: usize = 48;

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

    #[test]
    fn rotate_rings_are_hit_on_each_axis() {
        let camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        let viewport = Vector2::new(1280.0, 720.0);
        let ring = camera
            .project(Vector3::new(0.0, 1.0, 0.0), viewport)
            .expect("ring point");
        let hit = hit_gizmo_3d(
            Gizmo3D {
                camera,
                viewport_size: viewport,
                origin: Vector3::ZERO,
                mode: TransformMode::Rotate,
                axes: [Vector3::RIGHT, Vector3::UP, Vector3::new(0.0, 0.0, 1.0)],
                axis_length: 1.2,
                kind: PointerKind::Mouse,
            },
            ring,
        )
        .expect("ring hit");
        assert!(matches!(hit.axis, GizmoAxis::X | GizmoAxis::Z));
    }

    #[test]
    fn snap_steps_and_fine_override() {
        let snap = TransformSnap {
            enabled: true,
            translate: 1.0,
            rotate_degrees: 15.0,
            scale: 0.1,
        };
        assert!((snap.apply(2.6, TransformMode::Translate, false) - 3.0).abs() < 1e-6);
        assert!((snap.apply(2.6, TransformMode::Translate, true) - 2.6).abs() < 1e-6);
        assert!((snap.apply(0.37, TransformMode::Rotate, false) - 0.261_799_4).abs() < 1e-5);
        assert!((snap.apply(0.26, TransformMode::Scale, false) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn local_axes_move_the_2d_handle() {
        let view = Viewport2D::centered(Vector2::new(800.0, 600.0));
        let origin = Vector2::new(10.0, 20.0);
        let start = view.world_to_screen(origin);
        let local_y = Vector2::new(0.0, 1.0);
        let hit = hit_gizmo_2d(
            view,
            origin,
            TransformMode::Translate,
            [Vector2::new(1.0, 0.0), local_y],
            start + local_y * 32.0,
            PointerKind::Mouse,
        )
        .expect("local Y hit");
        assert_eq!(hit.axis, GizmoAxis::Y);
    }
}
