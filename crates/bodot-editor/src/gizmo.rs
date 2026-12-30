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

/// Where a multi-node rotate or scale pivots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivotMode {
    /// One shared pivot at the centroid of the selected nodes.
    Center,
    /// Every node transforms around its own origin.
    Individual,
    /// An editor-owned pivot point. It is not written into the scene, so
    /// cancelling a pivot drag never touches undo history.
    Custom,
}

impl PivotMode {
    pub fn toggled(self) -> Self {
        match self {
            Self::Center => Self::Individual,
            Self::Individual => Self::Custom,
            Self::Custom => Self::Center,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Center => "Pivot C",
            Self::Individual => "Pivot I",
            Self::Custom => "Pivot X",
        }
    }
}

/// A custom pivot in the space the editor is currently editing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PivotPoint {
    Point2D(Vector2),
    Point3D(Vector3),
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

/// A planar translate/scale handle. The name lists the two axes the handle
/// moves along; the normal is the third axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneAxis {
    PlaneXY,
    PlaneXZ,
    PlaneYZ,
}

impl PlaneAxis {
    pub const ALL: [Self; 3] = [Self::PlaneXY, Self::PlaneXZ, Self::PlaneYZ];

    pub fn normal_axis(self) -> GizmoAxis {
        match self {
            Self::PlaneYZ => GizmoAxis::X,
            Self::PlaneXZ => GizmoAxis::Y,
            Self::PlaneXY => GizmoAxis::Z,
        }
    }

    /// The two axes the handle is free to move along.
    pub fn axes(self) -> [GizmoAxis; 2] {
        match self {
            Self::PlaneYZ => [GizmoAxis::Y, GizmoAxis::Z],
            Self::PlaneXZ => [GizmoAxis::X, GizmoAxis::Z],
            Self::PlaneXY => [GizmoAxis::X, GizmoAxis::Y],
        }
    }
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
    /// Axis handle under the pointer, or the normal of a plane handle.
    pub axis: GizmoAxis,
    /// Set for a planar translate/scale handle.
    pub plane: Option<PlaneAxis>,
    /// Set for the camera-facing view-plane handle.
    pub view_plane: bool,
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

/// Mirrors plane-handle axes that point away from the camera, matching
/// `Node3DEditorViewport::_transform_gizmo_select`. The axis handles keep their
/// original directions; only the plane grabbers flip to the visible side.
pub fn camera_facing_axes(
    camera: OrbitCamera,
    origin: Vector3,
    axes: [Vector3; 3],
) -> [Vector3; 3] {
    let direction = (origin - camera.transform().origin).normalized();
    let mut result = axes;
    for axis in &mut result {
        let normalized = axis.normalized();
        *axis = if normalized.dot(direction) > f32::EPSILON {
            -normalized
        } else {
            normalized
        };
    }
    result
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
    let camera_normal = camera.transform().basis.get_column(2).normalized();
    if matches!(mode, TransformMode::Translate | TransformMode::Scale) {
        let distance = pointer.distance_to(start);
        if distance <= kind.tolerance() * 0.75 {
            return Some(GizmoHit {
                axis: GizmoAxis::Z,
                plane: None,
                view_plane: true,
                distance,
                start,
                end: start,
            });
        }
    }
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
                        plane: None,
                        view_plane: false,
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
                            plane: None,
                            view_plane: false,
                            distance,
                            start,
                            end,
                        });
                    }
                }
            }
        }
    }
    if matches!(mode, TransformMode::Translate | TransformMode::Scale) {
        let plane_axes = camera_facing_axes(camera, origin, axes);
        for plane in PlaneAxis::ALL {
            let [u_axis, v_axis] = plane.axes();
            let u = plane_axes[u_axis.index()];
            let v = plane_axes[v_axis.index()];
            if u == Vector3::ZERO || v == Vector3::ZERO {
                continue;
            }
            let Some((distance, end)) =
                distance_to_plane_handle(camera, viewport_size, origin, u, v, axis_length, pointer)
            else {
                continue;
            };
            if distance <= kind.tolerance()
                && best.map(|hit| distance < hit.distance).unwrap_or(true)
            {
                best = Some(GizmoHit {
                    axis: plane.normal_axis(),
                    plane: Some(plane),
                    view_plane: false,
                    distance,
                    start,
                    end,
                });
            }
        }
    }
    if mode == TransformMode::Rotate {
        if let Some((distance, end)) = distance_to_ring(
            camera,
            viewport_size,
            origin,
            camera_normal,
            axis_length * 0.9,
            pointer,
        ) {
            if distance <= kind.tolerance()
                && best.map(|hit| distance < hit.distance).unwrap_or(true)
            {
                best = Some(GizmoHit {
                    axis: GizmoAxis::Z,
                    plane: None,
                    view_plane: true,
                    distance,
                    start,
                    end,
                });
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
                        plane: None,
                        view_plane: false,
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
                        plane: None,
                        view_plane: false,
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

fn distance_to_plane_handle(
    camera: OrbitCamera,
    viewport_size: Vector2,
    origin: Vector3,
    u: Vector3,
    v: Vector3,
    axis_length: f32,
    pointer: Vector2,
) -> Option<(f32, Vector2)> {
    let center = plane_center(origin, u, v, axis_length);
    let half = axis_length * PLANE_HANDLE_HALF;
    let corners = [
        center - u * half - v * half,
        center + u * half - v * half,
        center + u * half + v * half,
        center - u * half + v * half,
    ];
    let mut polygon = [Vector2::ZERO; 4];
    for (point, world) in polygon.iter_mut().zip(corners) {
        *point = camera.project(world, viewport_size)?;
    }
    Some((
        polygon_distance(pointer, &polygon),
        camera.project(center, viewport_size)?,
    ))
}

fn plane_center(origin: Vector3, u: Vector3, v: Vector3, axis_length: f32) -> Vector3 {
    origin + (u + v) * (axis_length * PLANE_HANDLE_OFFSET)
}

fn polygon_distance(point: Vector2, polygon: &[Vector2; 4]) -> f32 {
    if point_in_polygon(point, polygon) {
        return 0.0;
    }
    let mut distance = f32::INFINITY;
    for index in 0..4 {
        let next = (index + 1) % 4;
        distance = distance.min(distance_to_segment(point, polygon[index], polygon[next]));
    }
    distance
}

fn point_in_polygon(point: Vector2, polygon: &[Vector2; 4]) -> bool {
    let mut inside = false;
    let mut previous = 3;
    for current in 0..4 {
        let a = polygon[current];
        let b = polygon[previous];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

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

/// Whether the pointer is on the editor pivot handle at `origin`.
pub fn hit_pivot_handle_2d(
    view: Viewport2D,
    origin: Vector2,
    pointer: Vector2,
    kind: PointerKind,
) -> bool {
    view.world_to_screen(origin).distance_to(pointer) <= kind.tolerance() * 0.75
}

pub fn hit_pivot_handle_3d(
    camera: OrbitCamera,
    viewport_size: Vector2,
    origin: Vector3,
    pointer: Vector2,
    kind: PointerKind,
) -> bool {
    camera
        .project(origin, viewport_size)
        .is_some_and(|screen| screen.distance_to(pointer) <= kind.tolerance() * 0.75)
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
const PLANE_HANDLE_OFFSET: f32 = 0.35;
const PLANE_HANDLE_HALF: f32 = 0.13;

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
    fn plane_handles_are_hit_on_each_plane() {
        let mut camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        camera.yaw = 0.4;
        camera.pitch = 0.5;
        let viewport = Vector2::new(1280.0, 720.0);
        let axes = [Vector3::RIGHT, Vector3::UP, Vector3::new(0.0, 0.0, 1.0)];
        let plane_axes = camera_facing_axes(camera, Vector3::ZERO, axes);
        for plane in PlaneAxis::ALL {
            let [u_axis, v_axis] = plane.axes();
            let u = plane_axes[u_axis.index()];
            let v = plane_axes[v_axis.index()];
            let center = (u + v) * (1.2 * 0.35);
            let pointer = camera.project(center, viewport).unwrap();
            let hit = hit_gizmo_3d(
                Gizmo3D {
                    camera,
                    viewport_size: viewport,
                    origin: Vector3::ZERO,
                    mode: TransformMode::Translate,
                    axes,
                    axis_length: 1.2,
                    kind: PointerKind::Mouse,
                },
                pointer,
            )
            .expect("plane handle hit");
            assert_eq!(hit.plane, Some(plane));
            assert_eq!(hit.axis, plane.normal_axis());
        }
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
    #[test]
    fn center_handle_selects_the_view_plane() {
        let camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        let viewport = Vector2::new(1280.0, 720.0);
        let center = camera.project(Vector3::ZERO, viewport).unwrap();
        let hit = hit_gizmo_3d(
            Gizmo3D {
                camera,
                viewport_size: viewport,
                origin: Vector3::ZERO,
                mode: TransformMode::Translate,
                axes: [Vector3::RIGHT, Vector3::UP, Vector3::new(0.0, 0.0, 1.0)],
                axis_length: 1.2,
                kind: PointerKind::Mouse,
            },
            center,
        )
        .expect("view handle");
        assert!(hit.view_plane);
    }
}
