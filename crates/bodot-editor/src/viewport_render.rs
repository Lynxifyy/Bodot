//! Editor viewport overlays: 2D grid/origin and 3D ground grid/gizmo.
//!
//! Upstream reference: `editor/scene/canvas_item_editor_plugin.cpp`
//! (`_draw_grid`, `_draw_axis`) and `editor/scene/3d/node_3d_editor_plugin.cpp`
//! (`Node3DEditor::_init_grid` and the transform gizmo). Godot draws the 3D
//! grid as a shader mesh and composites the SubViewport into the editor. Bodot
//! has no SubViewport texture compositor yet, so the same scene is projected
//! into viewport-local canvas lines. The colors, primary-line cadence and gizmo
//! axis proportions come from the upstream theme and editor settings.

use bodot_core::math::{Aabb, Color, Projection, Rect2, Vector2, Vector3, Vector4};
use bodot_core::rid::Rid;
use bodot_servers::rendering::canvas;

use crate::editor_renderer::{draw_line, draw_rect};
use crate::gizmo::{
    camera_facing_axes, PlaneAxis, TransformMode, TransformSpace, GIZMO_2D_SCREEN_LENGTH,
};
use crate::layout::{EditorLayout, MainScreen};
use crate::viewport_2d::Viewport2D;
use crate::viewport_3d::{OrbitCamera, MAX_DISTANCE};
use crate::viewports::EditorViewports;

const VIEWPORT_BG: Color = Color::new(0.055, 0.065, 0.08, 1.0);
const GRID_2D: Color = Color::new(1.0, 1.0, 1.0, 0.07);
const GRID_2D_PRIMARY: Color = Color::new(1.0, 1.0, 1.0, 0.175);
const GRID_3D: Color = Color::new(0.38, 0.38, 0.38, 0.5);
const GRID_3D_PRIMARY: Color = Color::new(0.56, 0.56, 0.56, 0.5);
const AXIS_X: Color = Color::new(0.96, 0.20, 0.32, 1.0);
const AXIS_Y: Color = Color::new(0.53, 0.84, 0.01, 1.0);
const AXIS_Z: Color = Color::new(0.16, 0.55, 0.96, 1.0);
const BORDER: Color = Color::new(0.24, 0.26, 0.31, 1.0);
const SELECTION_BOUNDS: Color = Color::new(0.36, 0.62, 0.88, 0.8);
const PLANE_HANDLE_ALPHA: f32 = 0.55;
const VIEW_HANDLE: Color = Color::new(0.92, 0.92, 0.92, 0.95);
const PIVOT_HANDLE: Color = Color::new(1.0, 0.78, 0.22, 1.0);
const MARQUEE_FILL: Color = Color::new(0.36, 0.62, 0.88, 0.16);
const MARQUEE_LINE: Color = Color::new(0.55, 0.78, 1.0, 0.95);

const GRID_2D_STEP: f32 = 8.0;
const PRIMARY_GRID_STEPS: i32 = 8;
const GRID_3D_HALF_LINES: i32 = 20;
const GIZMO_AXIS_LENGTH: f32 = 1.2;

pub fn draw_viewport(item: Rid, rect: Rect2, layout: &EditorLayout, viewports: &EditorViewports) {
    if rect.size.x <= 0.0 || rect.size.y <= 0.0 {
        return;
    }
    draw_rect(item, rect, VIEWPORT_BG);
    match layout.main_screen {
        MainScreen::View2D => draw_2d(item, rect, viewports),
        MainScreen::View3D => draw_3d(item, rect, viewports, layout.scale),
        MainScreen::Script | MainScreen::AssetLib => {}
    }
    draw_line(
        item,
        rect.position,
        Vector2::new(rect.position.x + rect.size.x, rect.position.y),
        BORDER,
    );
    draw_line(
        item,
        Vector2::new(rect.position.x, rect.position.y + rect.size.y),
        Vector2::new(rect.position.x + rect.size.x, rect.position.y + rect.size.y),
        BORDER,
    );
}

fn draw_2d(item: Rid, rect: Rect2, viewports: &EditorViewports) {
    let view = viewports.view_2d;
    let visible = view.visible_rect();
    let first_x = (visible.position.x / GRID_2D_STEP).floor() as i32;
    let last_x = ((visible.position.x + visible.size.x) / GRID_2D_STEP).ceil() as i32;
    for cell in first_x..=last_x {
        let world = cell as f32 * GRID_2D_STEP;
        let x = rect.position.x + view.world_to_screen(Vector2::new(world, 0.0)).x;
        if x < rect.position.x || x > rect.position.x + rect.size.x {
            continue;
        }
        let color = if cell % PRIMARY_GRID_STEPS == 0 {
            GRID_2D_PRIMARY
        } else {
            GRID_2D
        };
        draw_line(
            item,
            Vector2::new(x, rect.position.y),
            Vector2::new(x, rect.position.y + rect.size.y),
            color,
        );
    }

    let first_y = (visible.position.y / GRID_2D_STEP).floor() as i32;
    let last_y = ((visible.position.y + visible.size.y) / GRID_2D_STEP).ceil() as i32;
    for cell in first_y..=last_y {
        let world = cell as f32 * GRID_2D_STEP;
        let y = rect.position.y + view.world_to_screen(Vector2::new(0.0, world)).y;
        if y < rect.position.y || y > rect.position.y + rect.size.y {
            continue;
        }
        let color = if cell % PRIMARY_GRID_STEPS == 0 {
            GRID_2D_PRIMARY
        } else {
            GRID_2D
        };
        draw_line(
            item,
            Vector2::new(rect.position.x, y),
            Vector2::new(rect.position.x + rect.size.x, y),
            color,
        );
    }

    let origin = rect.position + view.world_to_screen(viewports.gizmo_origin_2d);
    let rotation = viewports.gizmo_rotation_2d;
    let axes = if viewports.transform_space == TransformSpace::Local {
        [
            Vector2::RIGHT.rotated(rotation),
            Vector2::new(0.0, 1.0).rotated(rotation),
        ]
    } else {
        [Vector2::RIGHT, Vector2::new(0.0, 1.0)]
    };
    match viewports.transform_mode {
        TransformMode::Translate | TransformMode::Scale => {
            for (axis, color) in axes.into_iter().zip([AXIS_X, AXIS_Y]) {
                let end = origin + axis * GIZMO_2D_SCREEN_LENGTH;
                draw_segment(item, rect, origin, end, color, 3.0);
                if viewports.transform_mode == TransformMode::Scale {
                    let handle = Rect2::from_xywh(end.x - 4.0, end.y - 4.0, 8.0, 8.0);
                    draw_rect(item, handle.intersection(rect), color);
                }
            }
        }
        TransformMode::Rotate => draw_screen_ring(item, rect, origin, AXIS_Z),
    }
    if viewports.pivot_mode == crate::gizmo::PivotMode::Custom {
        draw_pivot_marker(item, rect, origin);
    }
    if let Some(marquee) = viewports.marquee_2d {
        draw_marquee(item, rect, marquee);
    }
    if viewports.selection_count > 1 {
        if let Some(bounds) = viewports.selection_bounds_2d {
            draw_2d_bounds(item, rect, view, bounds);
        }
    }
}

fn draw_3d(item: Rid, rect: Rect2, viewports: &EditorViewports, scale: f32) {
    let camera = viewports.camera_3d;
    let size = rect.size;
    let step = grid_step(camera.distance);
    let extent = step * GRID_3D_HALF_LINES as f32;
    let center_x = (camera.target.x / step).round() * step;
    let center_z = (camera.target.z / step).round() * step;

    for i in -GRID_3D_HALF_LINES..=GRID_3D_HALF_LINES {
        let offset = i as f32 * step;
        let color = if i % PRIMARY_GRID_STEPS == 0 {
            GRID_3D_PRIMARY
        } else {
            GRID_3D
        };
        let x = center_x + offset;
        if let Some((a, b)) = project_segment(
            camera,
            Vector3::new(x, 0.0, center_z - extent),
            Vector3::new(x, 0.0, center_z + extent),
            size,
        ) {
            draw_segment(item, rect, rect.position + a, rect.position + b, color, 1.0);
        }
        let z = center_z + offset;
        if let Some((a, b)) = project_segment(
            camera,
            Vector3::new(center_x - extent, 0.0, z),
            Vector3::new(center_x + extent, 0.0, z),
            size,
        ) {
            draw_segment(item, rect, rect.position + a, rect.position + b, color, 1.0);
        }
    }

    let origin = viewports.gizmo_origin;
    let Some(screen_origin) = camera.project(origin, size) else {
        return;
    };
    let start = rect.position + screen_origin;
    let axes = if viewports.transform_space == TransformSpace::Local {
        [
            viewports.gizmo_basis.get_column(0).normalized(),
            viewports.gizmo_basis.get_column(1).normalized(),
            viewports.gizmo_basis.get_column(2).normalized(),
        ]
    } else {
        [Vector3::RIGHT, Vector3::UP, Vector3::new(0.0, 0.0, 1.0)]
    };
    match viewports.transform_mode {
        TransformMode::Translate | TransformMode::Scale => {
            for (axis, color) in axes.into_iter().zip([AXIS_X, AXIS_Y, AXIS_Z]) {
                let world_end = origin + axis * GIZMO_AXIS_LENGTH;
                let Some((_, screen_end)) = project_segment(camera, origin, world_end, size) else {
                    continue;
                };
                let end = rect.position + screen_end;
                draw_segment(item, rect, start, end, color, 3.0 * scale);
                let size = if viewports.transform_mode == TransformMode::Scale {
                    7.0 * scale
                } else {
                    4.0 * scale
                };
                let handle = Rect2::from_xywh(end.x - size, end.y - size, size * 2.0, size * 2.0);
                draw_rect(item, handle.intersection(rect), color);
            }
            let plane_axes = camera_facing_axes(camera, origin, axes);
            for plane in PlaneAxis::ALL {
                let [u_axis, v_axis] = plane.axes();
                let u = plane_axes[u_axis.index()];
                let v = plane_axes[v_axis.index()];
                draw_plane_handle(item, rect, camera, origin, u, v, plane);
            }
            draw_view_plane_handle(item, rect, start, scale);
        }
        TransformMode::Rotate => {
            for (axis, color) in axes.into_iter().zip([AXIS_X, AXIS_Y, AXIS_Z]) {
                draw_world_ring(item, rect, camera, origin, axis, color, scale);
            }
            let normal = camera.transform().basis.get_column(2).normalized();
            draw_world_ring_radius(
                item,
                rect,
                camera,
                origin,
                normal,
                VIEW_HANDLE,
                scale,
                GIZMO_AXIS_LENGTH * 0.9,
            );
        }
    }
    if viewports.pivot_mode == crate::gizmo::PivotMode::Custom {
        draw_pivot_marker(item, rect, start);
    }
    if viewports.selection_count > 1 {
        if let Some(bounds) = viewports.selection_bounds_3d {
            draw_3d_bounds(item, rect, camera, bounds, scale);
        }
    }
}

fn plane_color(plane: PlaneAxis) -> Color {
    match plane {
        PlaneAxis::PlaneYZ => AXIS_X,
        PlaneAxis::PlaneXZ => AXIS_Y,
        PlaneAxis::PlaneXY => AXIS_Z,
    }
}

fn draw_plane_handle(
    item: Rid,
    rect: Rect2,
    camera: OrbitCamera,
    origin: Vector3,
    u: Vector3,
    v: Vector3,
    plane: PlaneAxis,
) {
    let center = origin + (u + v) * (GIZMO_AXIS_LENGTH * 0.35);
    let half = GIZMO_AXIS_LENGTH * 0.13;
    let corners = [
        center - u * half - v * half,
        center + u * half - v * half,
        center + u * half + v * half,
        center - u * half + v * half,
    ];
    let mut projected = [Vector2::ZERO; 4];
    for (screen, world) in projected.iter_mut().zip(corners) {
        let Some(point) = camera.project(world, rect.size) else {
            return;
        };
        *screen = rect.position + point;
    }
    let color = plane_color(plane);
    let color = Color::new(color.r, color.g, color.b, PLANE_HANDLE_ALPHA);
    for index in 0..4 {
        let next = (index + 1) % 4;
        draw_line(item, projected[index], projected[next], color);
    }
}

fn draw_view_plane_handle(item: Rid, rect: Rect2, center: Vector2, scale: f32) {
    let half = 6.0 * scale;
    let handle = Rect2::from_xywh(center.x - half, center.y - half, half * 2.0, half * 2.0);
    draw_rect(item, handle.intersection(rect), VIEW_HANDLE);
}

fn draw_pivot_marker(item: Rid, rect: Rect2, center: Vector2) {
    let radius = 7.0;
    let points = [
        center + Vector2::new(0.0, -radius),
        center + Vector2::new(radius, 0.0),
        center + Vector2::new(0.0, radius),
        center + Vector2::new(-radius, 0.0),
    ];
    for index in 0..4 {
        draw_segment(
            item,
            rect,
            points[index],
            points[(index + 1) % 4],
            PIVOT_HANDLE,
            2.0,
        );
    }
}

fn draw_marquee(item: Rid, rect: Rect2, marquee: Rect2) {
    let screen = Rect2::new(rect.position + marquee.position, marquee.size).intersection(rect);
    if !screen.has_area() {
        return;
    }
    draw_rect(item, screen, MARQUEE_FILL);
    let corners = [
        screen.position,
        screen.position + Vector2::new(screen.size.x, 0.0),
        screen.position + screen.size,
        screen.position + Vector2::new(0.0, screen.size.y),
    ];
    for index in 0..4 {
        draw_line(item, corners[index], corners[(index + 1) % 4], MARQUEE_LINE);
    }
}

fn draw_2d_bounds(item: Rid, rect: Rect2, view: Viewport2D, bounds: Rect2) {
    let corners = [
        bounds.position,
        bounds.position + Vector2::new(bounds.size.x, 0.0),
        bounds.position + bounds.size,
        bounds.position + Vector2::new(0.0, bounds.size.y),
    ];
    let screen = corners.map(|point| rect.position + view.world_to_screen(point));
    for index in 0..4 {
        let next = (index + 1) % 4;
        draw_line(item, screen[index], screen[next], SELECTION_BOUNDS);
    }
}

fn draw_3d_bounds(item: Rid, rect: Rect2, camera: OrbitCamera, bounds: Aabb, scale: f32) {
    let bounds = if bounds.size.length_squared() < 1e-8 {
        Aabb::new(
            bounds.position - Vector3::ONE * (0.05 * scale),
            Vector3::ONE * (0.1 * scale),
        )
    } else {
        bounds
    };
    let edges = [
        (0, 1),
        (1, 3),
        (3, 2),
        (2, 0),
        (4, 5),
        (5, 7),
        (7, 6),
        (6, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (a, b) in edges {
        if let Some((from, to)) = project_segment(
            camera,
            bounds.get_endpoint(a),
            bounds.get_endpoint(b),
            rect.size,
        ) {
            draw_segment(
                item,
                rect,
                rect.position + from,
                rect.position + to,
                SELECTION_BOUNDS,
                1.0 * scale,
            );
        }
    }
}

fn draw_screen_ring(item: Rid, rect: Rect2, center: Vector2, color: Color) {
    const SEGMENTS: usize = 48;
    let mut previous = None;
    for step in 0..=SEGMENTS {
        let angle = step as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let point = center + Vector2::from_angle(angle) * GIZMO_2D_SCREEN_LENGTH;
        if let Some(from) = previous {
            draw_segment(item, rect, from, point, color, 2.0);
        }
        previous = Some(point);
    }
}

fn draw_world_ring(
    item: Rid,
    rect: Rect2,
    camera: OrbitCamera,
    origin: Vector3,
    axis: Vector3,
    color: Color,
    scale: f32,
) {
    draw_world_ring_radius(
        item,
        rect,
        camera,
        origin,
        axis,
        color,
        scale,
        GIZMO_AXIS_LENGTH,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_world_ring_radius(
    item: Rid,
    rect: Rect2,
    camera: OrbitCamera,
    origin: Vector3,
    axis: Vector3,
    color: Color,
    scale: f32,
    radius: f32,
) {
    const SEGMENTS: usize = 48;
    let helper = if axis.y.abs() < 0.9 {
        Vector3::UP
    } else {
        Vector3::RIGHT
    };
    let u = axis.cross(helper).normalized();
    let v = axis.cross(u).normalized();
    let mut previous = None;
    for step in 0..=SEGMENTS {
        let angle = step as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let world = origin + (u * angle.cos() + v * angle.sin()) * radius;
        let point = project_segment(camera, origin, world, rect.size).map(|(_, point)| point);
        if let (Some(from), Some(to)) = (previous, point) {
            draw_segment(
                item,
                rect,
                rect.position + from,
                rect.position + to,
                color,
                2.0 * scale,
            );
        }
        previous = point;
    }
}

/// Projects a world-space segment after clipping it against the camera's near
/// plane. Ground lines that run behind the eye otherwise lose an endpoint and
/// disappear, leaving only the lines parallel to the horizon.
fn project_segment(
    camera: OrbitCamera,
    from: Vector3,
    to: Vector3,
    viewport_size: Vector2,
) -> Option<(Vector2, Vector2)> {
    const NEAR: f32 = 0.05;
    let view = camera.transform().affine_inverse();
    let mut a = view.xform(from);
    let mut b = view.xform(to);
    let forward_a = -a.z;
    let forward_b = -b.z;
    if forward_a < NEAR && forward_b < NEAR {
        return None;
    }
    if forward_a < NEAR {
        let t = (NEAR - forward_a) / (forward_b - forward_a);
        a += (b - a) * t;
    }
    if forward_b < NEAR {
        let t = (NEAR - forward_b) / (forward_a - forward_b);
        b += (a - b) * t;
    }
    Some((
        project_camera(camera, a, viewport_size)?,
        project_camera(camera, b, viewport_size)?,
    ))
}

fn project_camera(camera: OrbitCamera, point: Vector3, viewport_size: Vector2) -> Option<Vector2> {
    if viewport_size.x <= 0.0 || viewport_size.y <= 0.0 {
        return None;
    }
    let projection = Projection::create_perspective(
        camera.fov_degrees,
        viewport_size.x / viewport_size.y,
        0.05,
        MAX_DISTANCE,
        false,
    );
    let clip = projection.xform(Vector4::new(point.x, point.y, point.z, 1.0));
    if clip.w <= 0.0 {
        return None;
    }
    Some(Vector2::new(
        (clip.x / clip.w * 0.5 + 0.5) * viewport_size.x,
        (0.5 - clip.y / clip.w * 0.5) * viewport_size.y,
    ))
}

fn grid_step(distance: f32) -> f32 {
    let distance = distance.abs().max(0.1);
    if distance < 5.0 {
        1.0
    } else if distance < 50.0 {
        5.0
    } else {
        10.0
    }
}

fn draw_segment(item: Rid, rect: Rect2, from: Vector2, to: Vector2, color: Color, width: f32) {
    if let Some((from, to)) = clip_segment(rect, from, to) {
        canvas::canvas_item_add_line(item, from, to, color, width.max(1.0), false);
    }
}

/// Liang-Barsky clipping so every emitted grid/gizmo endpoint lies inside the
/// editor viewport rect. Without this, projected ground lines cross the docks.
fn clip_segment(rect: Rect2, mut from: Vector2, mut to: Vector2) -> Option<(Vector2, Vector2)> {
    let delta = to - from;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    let right = rect.position.x + rect.size.x;
    let bottom = rect.position.y + rect.size.y;
    for (p, q) in [
        (-delta.x, from.x - rect.position.x),
        (delta.x, right - from.x),
        (-delta.y, from.y - rect.position.y),
        (delta.y, bottom - from.y),
    ] {
        if p.abs() <= f32::EPSILON {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t1 {
                return None;
            }
            if r > t0 {
                t0 = r;
            }
        } else {
            if r < t0 {
                return None;
            }
            if r < t1 {
                t1 = r;
            }
        }
    }
    if t0 > t1 {
        return None;
    }
    from += delta * t0;
    to = from + delta * (t1 - t0);
    Some((from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_segments_to_the_viewport_rect() {
        let rect = Rect2::from_xywh(10.0, 20.0, 100.0, 50.0);
        let (from, to) = clip_segment(rect, Vector2::new(-100.0, 45.0), Vector2::new(200.0, 45.0))
            .expect("horizontal line crosses the rect");
        assert!((from - Vector2::new(10.0, 45.0)).length() < 1e-4);
        assert!((to - Vector2::new(110.0, 45.0)).length() < 1e-4);
        assert!(clip_segment(rect, Vector2::new(-10.0, -10.0), Vector2::new(-5.0, -5.0)).is_none());
    }

    #[test]
    fn grid_step_follows_camera_distance() {
        assert_eq!(grid_step(1.0), 1.0);
        assert_eq!(grid_step(8.0), 5.0);
        assert_eq!(grid_step(500.0), 10.0);
    }
}
