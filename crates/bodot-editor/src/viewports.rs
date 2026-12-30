//! Camera and gizmo state shared by the editor viewport renderer and input
//! router.
//!
//! Upstream keeps this state in `CanvasItemEditor` (`view_offset`, `zoom`),
//! `Node3DEditorViewport` (`View3DController::Cursor`) and `Node3DEditor`
//! (`tool_mode`, `local_coords`, snap settings). Keeping it in one typed value
//! lets the renderer, router and session agree on selection framing without
//! each owning a stale copy.

use bodot_core::math::{Aabb, Basis, Rect2, Vector2, Vector3};
use bodot_core::object::{ObjectDb, ObjectId};
use bodot_core::variant::Variant;

use crate::gizmo::{PivotMode, TransformMode, TransformSnap, TransformSpace};
use crate::scene_session::SceneSession;
use crate::selection_bounds;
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
    pub pivot_mode: PivotMode,
    /// Editor-owned pivot overrides. They are not scene properties, so moving
    /// them never dirties the scene or enters undo history.
    pub pivot_override_2d: Option<Vector2>,
    pub pivot_override_3d: Option<Vector3>,
    /// Active 2D marquee in viewport-local pixels.
    pub marquee_2d: Option<Rect2>,
    /// Toolbar fine-adjust toggle. Shift still overrides this per event.
    pub fine: bool,
    pub selection_count: usize,
    pub selection_bounds_2d: Option<Rect2>,
    pub selection_bounds_3d: Option<Aabb>,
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
            pivot_mode: PivotMode::Center,
            pivot_override_2d: None,
            pivot_override_3d: None,
            marquee_2d: None,
            fine: false,
            selection_count: 0,
            selection_bounds_2d: None,
            selection_bounds_3d: None,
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
        self.selection_count = session.top_selected_ids().len();
        self.selection_bounds_2d = selection_bounds::bounds_2d(session);
        self.selection_bounds_3d = selection_bounds::bounds_3d(session);
        let center_2d = selection_bounds::center_2d(session).unwrap_or(Vector2::ZERO);
        let center_3d = selection_bounds::center_3d(session).unwrap_or(Vector3::ZERO);
        if self.pivot_mode == PivotMode::Custom {
            self.pivot_override_2d.get_or_insert(center_2d);
            self.pivot_override_3d.get_or_insert(center_3d);
            self.gizmo_origin_2d = self.pivot_override_2d.unwrap_or(center_2d);
            self.gizmo_origin = self.pivot_override_3d.unwrap_or(center_3d);
        } else {
            self.gizmo_origin_2d = center_2d;
            self.gizmo_origin = center_3d;
        }
        self.gizmo_basis = Basis::IDENTITY;
        self.gizmo_rotation_2d = 0.0;
        let Some(id) = session.top_selected_ids().last().copied() else {
            return;
        };
        let Some(handle) = ObjectDb::get(ObjectId::from_raw(id)) else {
            return;
        };
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        match object.get("global_transform") {
            Variant::Transform3D(transform) => self.gizmo_basis = transform.basis,
            Variant::Transform2D(transform) => {
                self.gizmo_rotation_2d = transform.get_rotation();
            }
            _ => {}
        }
    }

    /// Applies a `toolbar:*` target from the editor frame. Returns whether the
    /// id named a known toolbar control.
    pub fn apply_toolbar_action(&mut self, target: &str) -> bool {
        match target.strip_prefix("toolbar:") {
            Some("translate") => self.transform_mode = TransformMode::Translate,
            Some("rotate") => self.transform_mode = TransformMode::Rotate,
            Some("scale") => self.transform_mode = TransformMode::Scale,
            Some("space") => {
                self.transform_space = match self.transform_space {
                    TransformSpace::Global => TransformSpace::Local,
                    TransformSpace::Local => TransformSpace::Global,
                }
            }
            Some("snap") => self.snap.enabled = !self.snap.enabled,
            Some("fine") => self.fine = !self.fine,
            Some("pivot") => {
                let next = self.pivot_mode.toggled();
                if next == PivotMode::Custom {
                    self.pivot_override_2d = Some(self.gizmo_origin_2d);
                    self.pivot_override_3d = Some(self.gizmo_origin);
                }
                self.pivot_mode = next;
            }
            _ => return false,
        }
        true
    }

    pub fn toolbar_label(&self, action: &str) -> &'static str {
        match action {
            "translate" => "Move",
            "rotate" => "Rotate",
            "scale" => "Scale",
            "space" => match self.transform_space {
                TransformSpace::Global => "Global",
                TransformSpace::Local => "Local",
            },
            "snap" => "Snap",
            "fine" => "Fine",
            "pivot" => self.pivot_mode.label(),
            _ => "",
        }
    }
}
