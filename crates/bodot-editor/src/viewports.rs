//! Camera and gizmo state shared by the editor viewport renderer and input
//! router.
//!
//! Upstream keeps this state in `CanvasItemEditor` (`view_offset`, `zoom`),
//! `Node3DEditorViewport` (`View3DController::Cursor`) and `Node3DEditor`
//! (`tool_mode`, `local_coords`, snap settings). Keeping it in one typed value
//! lets the renderer, router and session agree on selection framing without
//! each owning a stale copy.

use bodot_core::math::{Basis, Vector2, Vector3};
use bodot_core::object::{ObjectDb, ObjectId};
use bodot_core::variant::Variant;

use crate::gizmo::{TransformMode, TransformSnap, TransformSpace};
use crate::scene_session::SceneSession;
use crate::viewport_2d::Viewport2D;
use crate::viewport_3d::OrbitCamera;

#[derive(Clone, Debug, PartialEq)]
pub struct EditorViewports {
    pub view_2d: Viewport2D,
    pub camera_3d: OrbitCamera,
    pub gizmo_origin: Vector3,
    pub gizmo_origin_2d: Vector2,
    pub gizmo_basis: Basis,
    pub gizmo_rotation_2d: f32,
    pub transform_mode: TransformMode,
    pub transform_space: TransformSpace,
    pub snap: TransformSnap,
}

impl Default for EditorViewports {
    fn default() -> Self {
        Self {
            view_2d: Viewport2D::centered(Vector2::new(1280.0, 720.0)),
            camera_3d: OrbitCamera::default(),
            gizmo_origin: Vector3::ZERO,
            gizmo_origin_2d: Vector2::ZERO,
            gizmo_basis: Basis::IDENTITY,
            gizmo_rotation_2d: 0.0,
            transform_mode: TransformMode::Translate,
            transform_space: TransformSpace::Global,
            snap: TransformSnap::default(),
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

    /// Re-centres both gizmos on the selected node. Call after selection,
    /// commit, undo and redo so the handles never lag the scene.
    pub fn sync_from_session(&mut self, session: &SceneSession) {
        self.gizmo_origin = Vector3::ZERO;
        self.gizmo_origin_2d = Vector2::ZERO;
        self.gizmo_basis = Basis::IDENTITY;
        self.gizmo_rotation_2d = 0.0;
        let Some(id) = session.selected() else {
            return;
        };
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            return;
        };
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        match object.get("global_transform") {
            Variant::Transform3D(transform) => {
                self.gizmo_origin = transform.origin;
                self.gizmo_basis = transform.basis;
            }
            Variant::Transform2D(transform) => {
                self.gizmo_origin_2d = transform.columns[2];
                self.gizmo_rotation_2d = transform.get_rotation();
            }
            _ => {}
        }
    }
}
