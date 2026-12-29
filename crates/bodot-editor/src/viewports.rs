//! Camera state shared by the editor viewport renderer and input router.
//!
//! Upstream keeps this state in `CanvasItemEditor` (`view_offset`, `zoom`) and
//! `Node3DEditorViewport` (`View3DController::Cursor`). Keeping it in one typed
//! value lets the renderer and router agree on sizes and projections without
//! each owning a stale copy.

use bodot_core::math::{Vector2, Vector3};

use crate::viewport_2d::Viewport2D;
use crate::viewport_3d::OrbitCamera;

#[derive(Clone, Debug, PartialEq)]
pub struct EditorViewports {
    pub view_2d: Viewport2D,
    pub camera_3d: OrbitCamera,
    pub gizmo_origin: Vector3,
}

impl Default for EditorViewports {
    fn default() -> Self {
        Self {
            view_2d: Viewport2D::centered(Vector2::new(1280.0, 720.0)),
            camera_3d: OrbitCamera::default(),
            gizmo_origin: Vector3::ZERO,
        }
    }
}

impl EditorViewports {
    pub fn set_viewport_size(&mut self, size: Vector2) {
        let old = self.view_2d.viewport_size;
        if old.x > 0.0 && old.y > 0.0 && size.x > 0.0 && size.y > 0.0 {
            let center = self.view_2d.screen_to_world(old * 0.5);
            self.view_2d.viewport_size = size;
            self.view_2d.view_offset = center - size * 0.5 / self.view_2d.zoom;
        } else {
            self.view_2d.viewport_size = size;
        }
    }

    pub fn viewport_size(&self) -> Vector2 {
        self.view_2d.viewport_size
    }

    /// Puts the 2D and 3D cameras back on their default framing.
    pub fn reset(&mut self, size: Vector2) {
        *self = Self::default();
        self.set_viewport_size(size);
    }
}
