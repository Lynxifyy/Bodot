//! Dragging the editor-owned custom pivot.
//!
//! Upstream reference: `scene/debugger/canvas_item_manipulator.cpp`
//! (`_gui_input_pivot`, `DRAG_PIVOT`) and
//! `editor/scene/3d/node_3d_editor_viewport.cpp` (`TRANSFORM_VIEW`). Bodot keeps
//! this pivot in `EditorViewports` rather than in a node property, so the drag
//! never dirties a scene or creates an undo entry. The 3D handle moves parallel
//! to the camera plane, matching the view-plane transform.

use bodot_core::math::{Plane, Vector2, Vector3};

use crate::viewport_2d::Viewport2D;
use crate::viewport_3d::OrbitCamera;
use crate::viewports::EditorViewports;

#[derive(Clone, Copy, Debug)]
pub enum PivotDrag {
    View2D {
        start_pointer: Vector2,
        start: Vector2,
        view: Viewport2D,
    },
    View3D {
        start_pointer: Vector2,
        start: Vector3,
        camera: OrbitCamera,
        viewport_size: Vector2,
        normal: Vector3,
    },
}

impl PivotDrag {
    pub fn begin_2d(pointer: Vector2, pivot: Vector2, view: Viewport2D) -> Self {
        Self::View2D {
            start_pointer: pointer,
            start: pivot,
            view,
        }
    }

    pub fn begin_3d(
        pointer: Vector2,
        pivot: Vector3,
        camera: OrbitCamera,
        viewport_size: Vector2,
    ) -> Option<Self> {
        let normal = camera.transform().basis.get_column(2).normalized();
        let (from, direction) = camera.ray(pointer, viewport_size)?;
        Plane::new(normal, normal.dot(pivot)).intersects_ray(from, direction)?;
        Some(Self::View3D {
            start_pointer: pointer,
            start: pivot,
            camera,
            viewport_size,
            normal,
        })
    }

    /// Moves the editor pivot and the gizmo origin together.
    pub fn preview(&self, pointer: Vector2, viewports: &mut EditorViewports) -> bool {
        match *self {
            Self::View2D {
                start_pointer,
                start,
                view,
            } => {
                let next = start + (pointer - start_pointer) / view.zoom;
                if viewports.pivot_override_2d == Some(next) {
                    return false;
                }
                viewports.pivot_override_2d = Some(next);
                viewports.gizmo_origin_2d = next;
                true
            }
            Self::View3D {
                start,
                camera,
                viewport_size,
                normal,
                ..
            } => {
                let Some((from, direction)) = camera.ray(pointer, viewport_size) else {
                    return false;
                };
                let Some(next) =
                    Plane::new(normal, normal.dot(start)).intersects_ray(from, direction)
                else {
                    return false;
                };
                if viewports.pivot_override_3d == Some(next) {
                    return false;
                }
                viewports.pivot_override_3d = Some(next);
                viewports.gizmo_origin = next;
                true
            }
        }
    }

    /// Restores the pivot that was active when the drag started.
    pub fn cancel(&self, viewports: &mut EditorViewports) {
        match *self {
            Self::View2D { start, .. } => {
                viewports.pivot_override_2d = Some(start);
                viewports.gizmo_origin_2d = start;
            }
            Self::View3D { start, .. } => {
                viewports.pivot_override_3d = Some(start);
                viewports.gizmo_origin = start;
            }
        }
    }
}
