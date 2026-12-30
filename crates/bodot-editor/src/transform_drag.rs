//! Interactive viewport transforms.
//!
//! Upstream reference: `editor/scene/3d/node_3d_editor_viewport.cpp`
//! (`begin_transform`, `update_transform`, `_compute_transform`,
//! `commit_transform`) and `editor/scene/canvas_item_editor_plugin.cpp`
//! (`_compute_edit`, drag commit and cancel). The drag owns the exact local
//! transforms captured at press time. Preview writes only live node state; the
//! history receives one grouped property action on release.

use crate::gizmo::{
    GizmoAxis, PivotMode, PivotPoint, PlaneAxis, TransformMode, TransformSnap, TransformSpace,
    GIZMO_2D_SCREEN_LENGTH,
};
use crate::scene_session::SceneSession;
use crate::undo_redo::{EditorCommand, PropertyEdit};
use crate::viewport_2d::Viewport2D;
use crate::viewport_3d::OrbitCamera;
use crate::EditorResult;
use bodot_core::math::{Basis, Plane as MathPlane, Transform2D, Transform3D, Vector2, Vector3};
use bodot_core::object::{ObjectDb, ObjectHandle, ObjectId};
use bodot_core::variant::Variant;

const GIZMO_AXIS_LENGTH: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TransformKind {
    Node2D,
    Node3D,
}

struct TransformEntry {
    handle: ObjectHandle,
    before_local: Variant,
    before_global: Variant,
}

/// The configurable part of a transform drag. Keeping this separate from the
/// pointer position avoids a constructor with fourteen positional arguments.
#[derive(Clone, Copy, Debug)]
pub struct TransformDragOptions {
    pub axis: GizmoAxis,
    pub plane: Option<PlaneAxis>,
    pub view_plane: bool,
    pub mode: TransformMode,
    pub space: TransformSpace,
    pub snap: TransformSnap,
    pub pivot: PivotMode,
    pub pivot_point: Option<PivotPoint>,
    pub fine: bool,
}

/// A live transform drag. The router owns one while the pointer is down and
/// asks it to preview, cancel or commit.
pub struct TransformDrag {
    pub mode: TransformMode,
    pub space: TransformSpace,
    pub pivot: PivotMode,
    axis: GizmoAxis,
    plane: Option<PlaneAxis>,
    view_plane: bool,
    kind: TransformKind,
    fine: bool,
    snap: TransformSnap,
    start_pointer: Vector2,
    screen_center: Vector2,
    center_3d: Vector3,
    center_2d: Vector2,
    axis_local_3d: Vector3,
    axis_global_3d: Vector3,
    axis_local_2d: Vector2,
    axis_global_2d: Vector2,
    gizmo_basis: Basis,
    gizmo_basis_inverse: Basis,
    gizmo_rotation_2d: f32,
    plane_normal_global: Vector3,
    plane_start: Vector3,
    plane_start_distance: f32,
    view_normal: Vector3,
    view_start: Vector3,
    view_start_distance: f32,
    camera: OrbitCamera,
    viewport_size: Vector2,
    screen_axis: Vector2,
    screen_length: f32,
    zoom_2d: f32,
    entries: Vec<TransformEntry>,
}

impl TransformDrag {
    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        session: &SceneSession,
        viewport_size: Vector2,
        view_2d: Viewport2D,
        camera: OrbitCamera,
        axis: GizmoAxis,
        mode: TransformMode,
        space: TransformSpace,
        snap: TransformSnap,
        fine: bool,
        pointer: Vector2,
    ) -> EditorResult<Self> {
        Self::begin_with(
            session,
            viewport_size,
            view_2d,
            camera,
            axis,
            None,
            mode,
            space,
            snap,
            PivotMode::Center,
            fine,
            pointer,
        )
    }

    /// Full constructor for plane handles and multi-selection pivots.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_with(
        session: &SceneSession,
        viewport_size: Vector2,
        view_2d: Viewport2D,
        camera: OrbitCamera,
        axis: GizmoAxis,
        plane: Option<PlaneAxis>,
        mode: TransformMode,
        space: TransformSpace,
        snap: TransformSnap,
        pivot: PivotMode,
        fine: bool,
        pointer: Vector2,
    ) -> EditorResult<Self> {
        Self::begin_configured(
            session,
            viewport_size,
            view_2d,
            camera,
            TransformDragOptions {
                axis,
                plane,
                view_plane: false,
                mode,
                space,
                snap,
                pivot,
                pivot_point: None,
                fine,
            },
            pointer,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_configured(
        session: &SceneSession,
        viewport_size: Vector2,
        view_2d: Viewport2D,
        camera: OrbitCamera,
        options: TransformDragOptions,
        pointer: Vector2,
    ) -> EditorResult<Self> {
        let TransformDragOptions {
            axis,
            plane,
            view_plane,
            mode,
            space,
            snap,
            pivot,
            pivot_point,
            fine,
        } = options;
        if view_plane && plane.is_some() {
            return Err("view-plane drag cannot also use a plane handle".to_string());
        }
        let mut entries = Vec::new();
        let mut kind = None;
        for id in session.top_selected_ids() {
            let handle = ObjectDb::get(ObjectId::from_raw(id))
                .ok_or_else(|| format!("node {id} is no longer alive"))?;
            let object = handle.lock().unwrap_or_else(|e| e.into_inner());
            let node_kind = if object.is_class("Node3D") {
                TransformKind::Node3D
            } else if object.is_class("Node2D") {
                TransformKind::Node2D
            } else {
                continue;
            };
            if kind.is_some_and(|kind| kind != node_kind) {
                continue;
            }
            kind = Some(node_kind);
            entries.push(TransformEntry {
                before_local: object.get("transform"),
                before_global: object.get("global_transform"),
                handle: handle.clone(),
            });
        }
        let kind = kind.ok_or_else(|| "no transformable node is selected".to_string())?;

        let (mut center_3d, mut center_2d) = match kind {
            TransformKind::Node3D => {
                let mut sum = Vector3::ZERO;
                for entry in &entries {
                    sum += transform3d(&entry.before_global)?.origin;
                }
                (sum / entries.len() as f32, Vector2::ZERO)
            }
            TransformKind::Node2D => {
                let mut sum = Vector2::ZERO;
                for entry in &entries {
                    sum += transform2d(&entry.before_global)?.columns[2];
                }
                (Vector3::ZERO, sum / entries.len() as f32)
            }
        };
        match (kind, pivot_point) {
            (TransformKind::Node3D, Some(PivotPoint::Point3D(point))) => center_3d = point,
            (TransformKind::Node2D, Some(PivotPoint::Point2D(point))) => center_2d = point,
            (_, Some(_)) => return Err("pivot point does not match the selected node type".into()),
            (_, None) => {}
        }
        if view_plane && kind != TransformKind::Node3D {
            return Err("view-plane handles are 3D-only".to_string());
        }
        let screen_center = match kind {
            TransformKind::Node3D => camera
                .project(center_3d, viewport_size)
                .unwrap_or(Vector2::ZERO),
            TransformKind::Node2D => view_2d.world_to_screen(center_2d),
        };

        let gizmo_basis = match (kind, space) {
            (TransformKind::Node3D, TransformSpace::Local) => {
                let entry = entries
                    .last()
                    .ok_or_else(|| "no transformable node is selected".to_string())?;
                transform3d(&entry.before_global)?.basis.orthonormalized()
            }
            _ => Basis::IDENTITY,
        };
        let gizmo_basis_inverse = gizmo_basis.inverse();
        let gizmo_rotation_2d = match (kind, space) {
            (TransformKind::Node2D, TransformSpace::Local) => {
                let entry = entries
                    .last()
                    .ok_or_else(|| "no transformable node is selected".to_string())?;
                transform2d(&entry.before_global)?.get_rotation()
            }
            _ => 0.0,
        };

        let axis_local_3d = axis.vector();
        let axis_global_3d = match kind {
            TransformKind::Node3D => gizmo_basis.xform(axis_local_3d).normalized(),
            TransformKind::Node2D => Vector3::ZERO,
        };
        let axis_local_2d = axis.vector_2d();
        let axis_global_2d = match kind {
            TransformKind::Node2D => axis_local_2d.rotated(gizmo_rotation_2d),
            TransformKind::Node3D => Vector2::ZERO,
        };

        let (plane_normal_global, plane_start, plane_start_distance) = match plane {
            Some(plane_axis) => {
                if kind != TransformKind::Node3D {
                    return Err("plane handles are 3D-only".to_string());
                }
                let normal = gizmo_basis
                    .xform(plane_axis.normal_axis().vector())
                    .normalized();
                let (from, direction) = camera
                    .ray(pointer, viewport_size)
                    .ok_or_else(|| "no camera ray for plane drag".to_string())?;
                let start = MathPlane::new(normal, normal.dot(center_3d))
                    .intersects_ray(from, direction)
                    .ok_or_else(|| "camera ray is parallel to the drag plane".to_string())?;
                (normal, start, (start - center_3d).length())
            }
            None => (Vector3::ZERO, Vector3::ZERO, 0.0),
        };

        let view_normal = camera.transform().basis.get_column(2).normalized();
        let (view_start, view_start_distance) = if view_plane {
            let (from, direction) = camera
                .ray(pointer, viewport_size)
                .ok_or_else(|| "no camera ray for view-plane drag".to_string())?;
            let start = MathPlane::new(view_normal, view_normal.dot(center_3d))
                .intersects_ray(from, direction)
                .ok_or_else(|| "camera ray is parallel to the view plane".to_string())?;
            (start, pointer.distance_to(screen_center))
        } else {
            (Vector3::ZERO, 0.0)
        };

        let (screen_axis, screen_length) = match kind {
            TransformKind::Node3D if plane.is_some() => (Vector2::ZERO, 1.0),
            TransformKind::Node3D => {
                screen_axis_3d(camera, viewport_size, center_3d, axis_global_3d)
            }
            TransformKind::Node2D => (axis_global_2d.normalized(), GIZMO_2D_SCREEN_LENGTH),
        };

        Ok(Self {
            mode,
            space,
            pivot,
            axis,
            plane,
            view_plane,
            kind,
            fine,
            snap,
            start_pointer: pointer,
            screen_center,
            center_3d,
            center_2d,
            axis_local_3d,
            axis_global_3d,
            axis_local_2d,
            axis_global_2d,
            gizmo_basis,
            gizmo_basis_inverse,
            gizmo_rotation_2d,
            plane_normal_global,
            plane_start,
            plane_start_distance,
            view_normal,
            view_start,
            view_start_distance,
            camera,
            viewport_size,
            screen_axis,
            screen_length: screen_length.max(0.001),
            zoom_2d: view_2d.zoom.max(0.001),
            entries,
        })
    }

    pub fn axis(&self) -> GizmoAxis {
        self.axis
    }

    pub fn plane(&self) -> Option<PlaneAxis> {
        self.plane
    }

    pub fn view_plane(&self) -> bool {
        self.view_plane
    }

    /// Applies a preview for the current pointer position. Returns whether any
    /// node transform changed.
    pub fn preview(&mut self, pointer: Vector2, fine: bool) -> EditorResult<bool> {
        self.fine = fine;
        let mut changed = false;
        for entry in &self.entries {
            let next = self.next_transform(entry, pointer)?;
            let property = match self.space {
                TransformSpace::Local => "transform",
                TransformSpace::Global => "global_transform",
            };
            let object = entry.handle.lock().unwrap_or_else(|e| e.into_inner());
            if object.get(property) == next {
                continue;
            }
            changed = true;
            drop(object);
            entry
                .handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .set(property, next);
        }
        Ok(changed)
    }

    fn next_transform(&self, entry: &TransformEntry, pointer: Vector2) -> EditorResult<Variant> {
        match self.kind {
            TransformKind::Node3D => {
                let before_local = transform3d(&entry.before_local)?;
                let before_global = transform3d(&entry.before_global)?;
                let next = if self.view_plane {
                    self.next_view_transform(before_local, before_global, pointer)?
                } else if self.plane.is_some() {
                    self.next_plane_transform(before_local, before_global, pointer)?
                } else {
                    match self.mode {
                        TransformMode::Translate => {
                            let amount = self.snap.apply(
                                self.screen_amount(pointer),
                                TransformMode::Translate,
                                self.fine,
                            );
                            match self.space {
                                TransformSpace::Local => {
                                    before_local.translated_local(self.axis_local_3d * amount)
                                }
                                TransformSpace::Global => {
                                    before_global.translated(self.axis_global_3d * amount)
                                }
                            }
                        }
                        TransformMode::Rotate => {
                            let angle = self.snap.apply(
                                self.screen_angle(pointer),
                                TransformMode::Rotate,
                                self.fine,
                            );
                            match self.space {
                                TransformSpace::Local => match self.pivot {
                                    PivotMode::Individual => {
                                        before_local.rotated_local(self.axis_local_3d, angle)
                                    }
                                    PivotMode::Center | PivotMode::Custom => to_local_3d(
                                        before_global,
                                        before_local,
                                        rotate_global_3d(
                                            before_global,
                                            self.pivot_3d(before_global),
                                            self.axis_global_3d,
                                            angle,
                                        ),
                                    ),
                                },
                                TransformSpace::Global => rotate_global_3d(
                                    before_global,
                                    self.pivot_3d(before_global),
                                    self.axis_global_3d,
                                    angle,
                                ),
                            }
                        }
                        TransformMode::Scale => {
                            let factor = self.snap.apply(
                                1.0 + self.screen_amount(pointer),
                                TransformMode::Scale,
                                self.fine,
                            );
                            let scale = axis_scale_3d(self.axis, factor);
                            match self.space {
                                TransformSpace::Local => match self.pivot {
                                    PivotMode::Individual => Transform3D::new(
                                        before_local.basis.scaled_local(scale),
                                        before_local.origin,
                                    ),
                                    PivotMode::Center | PivotMode::Custom => {
                                        let matrix = self.gizmo_basis
                                            * Basis::from_scale(scale)
                                            * self.gizmo_basis_inverse;
                                        to_local_3d(
                                            before_global,
                                            before_local,
                                            scale_global_basis(
                                                before_global,
                                                self.pivot_3d(before_global),
                                                matrix,
                                            ),
                                        )
                                    }
                                },
                                TransformSpace::Global => scale_global_3d(
                                    before_global,
                                    self.pivot_3d(before_global),
                                    scale,
                                ),
                            }
                        }
                    }
                };
                Ok(Variant::Transform3D(next))
            }
            TransformKind::Node2D => {
                let before_local = transform2d(&entry.before_local)?;
                let before_global = transform2d(&entry.before_global)?;
                Ok(Variant::Transform2D(match self.mode {
                    TransformMode::Translate => {
                        let amount = self.snap.apply(
                            (pointer - self.start_pointer).dot(self.screen_axis) / self.zoom_2d,
                            TransformMode::Translate,
                            self.fine,
                        );
                        match self.space {
                            TransformSpace::Local => {
                                before_local.translated_local(self.axis_local_2d * amount)
                            }
                            TransformSpace::Global => {
                                before_global.translated(self.axis_global_2d * amount)
                            }
                        }
                    }
                    TransformMode::Rotate => {
                        let angle = self.snap.apply(
                            self.screen_angle(pointer),
                            TransformMode::Rotate,
                            self.fine,
                        );
                        match self.space {
                            TransformSpace::Local => match self.pivot {
                                PivotMode::Individual => before_local.rotated_local(angle),
                                PivotMode::Center | PivotMode::Custom => to_local_2d(
                                    before_global,
                                    before_local,
                                    rotate_global_2d(
                                        before_global,
                                        self.pivot_2d(before_global),
                                        angle,
                                    ),
                                ),
                            },
                            TransformSpace::Global => {
                                rotate_global_2d(before_global, self.pivot_2d(before_global), angle)
                            }
                        }
                    }
                    TransformMode::Scale => {
                        let factor = self.snap.apply(
                            1.0 + (pointer - self.start_pointer).dot(self.screen_axis)
                                / GIZMO_2D_SCREEN_LENGTH,
                            TransformMode::Scale,
                            self.fine,
                        );
                        let scale = axis_scale_2d(self.axis, factor);
                        match self.space {
                            TransformSpace::Local => match self.pivot {
                                PivotMode::Individual => before_local.scaled_local(scale),
                                PivotMode::Center | PivotMode::Custom => {
                                    let matrix = rotation_2d(self.gizmo_rotation_2d)
                                        * scale_transform_2d(scale)
                                        * rotation_2d(-self.gizmo_rotation_2d);
                                    to_local_2d(
                                        before_global,
                                        before_local,
                                        scale_global_2d_basis(
                                            before_global,
                                            self.pivot_2d(before_global),
                                            matrix,
                                        ),
                                    )
                                }
                            },
                            TransformSpace::Global => {
                                scale_global_2d(before_global, self.pivot_2d(before_global), scale)
                            }
                        }
                    }
                }))
            }
        }
    }

    fn next_view_transform(
        &self,
        before_local: Transform3D,
        before_global: Transform3D,
        pointer: Vector2,
    ) -> EditorResult<Transform3D> {
        Ok(match self.mode {
            TransformMode::Translate => {
                let (from, direction) = self
                    .camera
                    .ray(pointer, self.viewport_size)
                    .ok_or_else(|| "no camera ray for view-plane drag".to_string())?;
                let intersection =
                    MathPlane::new(self.view_normal, self.view_normal.dot(self.center_3d))
                        .intersects_ray(from, direction)
                        .ok_or_else(|| "camera ray is parallel to the view plane".to_string())?;
                let mut motion = intersection - self.view_start;
                if self.snap.enabled {
                    motion = motion.snappedf(self.snap.step(TransformMode::Translate, self.fine));
                }
                before_global.translated(motion)
            }
            TransformMode::Rotate => {
                let angle =
                    self.snap
                        .apply(self.screen_angle(pointer), TransformMode::Rotate, self.fine);
                let axis = self.view_normal;
                match self.space {
                    TransformSpace::Local => match self.pivot {
                        PivotMode::Individual => before_local.rotated_local(
                            self.gizmo_basis_inverse.xform(axis).normalized(),
                            angle,
                        ),
                        PivotMode::Center | PivotMode::Custom => to_local_3d(
                            before_global,
                            before_local,
                            rotate_global_3d(
                                before_global,
                                self.pivot_3d(before_global),
                                axis,
                                angle,
                            ),
                        ),
                    },
                    TransformSpace::Global => {
                        rotate_global_3d(before_global, self.pivot_3d(before_global), axis, angle)
                    }
                }
            }
            TransformMode::Scale => {
                let factor = if self.view_start_distance > 1e-4 {
                    pointer.distance_to(self.screen_center) / self.view_start_distance
                } else {
                    1.0
                };
                let factor = self.snap.apply(factor, TransformMode::Scale, self.fine);
                let scale = Vector3::ONE * factor;
                match self.space {
                    TransformSpace::Local => match self.pivot {
                        PivotMode::Individual => Transform3D::new(
                            before_local.basis.scaled_local(scale),
                            before_local.origin,
                        ),
                        PivotMode::Center | PivotMode::Custom => {
                            let matrix = self.gizmo_basis
                                * Basis::from_scale(scale)
                                * self.gizmo_basis_inverse;
                            to_local_3d(
                                before_global,
                                before_local,
                                scale_global_basis(
                                    before_global,
                                    self.pivot_3d(before_global),
                                    matrix,
                                ),
                            )
                        }
                    },
                    TransformSpace::Global => {
                        scale_global_3d(before_global, self.pivot_3d(before_global), scale)
                    }
                }
            }
        })
    }

    fn next_plane_transform(
        &self,
        before_local: Transform3D,
        before_global: Transform3D,
        pointer: Vector2,
    ) -> EditorResult<Transform3D> {
        let motion = self.plane_motion(pointer)?;
        Ok(match self.mode {
            TransformMode::Translate => {
                let motion = self.snap_plane_motion(motion);
                match self.space {
                    TransformSpace::Local => {
                        before_local.translated_local(self.gizmo_basis_inverse.xform(motion))
                    }
                    TransformSpace::Global => before_global.translated(motion),
                }
            }
            TransformMode::Scale => {
                if self.plane_start_distance <= 1e-4 {
                    return Ok(before_global);
                }
                let mut motion = motion / self.plane_start_distance;
                if self.snap.enabled {
                    motion = motion.snappedf(self.snap.step(TransformMode::Scale, self.fine));
                }
                let scale = match self.space {
                    TransformSpace::Local => self.gizmo_basis_inverse.xform(motion) + Vector3::ONE,
                    TransformSpace::Global => motion + Vector3::ONE,
                };
                match self.space {
                    TransformSpace::Local => match self.pivot {
                        PivotMode::Individual => Transform3D::new(
                            before_local.basis.scaled_local(scale),
                            before_local.origin,
                        ),
                        PivotMode::Center | PivotMode::Custom => {
                            let matrix = self.gizmo_basis
                                * Basis::from_scale(scale)
                                * self.gizmo_basis_inverse;
                            to_local_3d(
                                before_global,
                                before_local,
                                scale_global_basis(
                                    before_global,
                                    self.pivot_3d(before_global),
                                    matrix,
                                ),
                            )
                        }
                    },
                    TransformSpace::Global => {
                        scale_global_3d(before_global, self.pivot_3d(before_global), scale)
                    }
                }
            }
            TransformMode::Rotate => {
                return Err("plane handles do not rotate".to_string());
            }
        })
    }

    fn plane_motion(&self, pointer: Vector2) -> EditorResult<Vector3> {
        let (from, direction) = self
            .camera
            .ray(pointer, self.viewport_size)
            .ok_or_else(|| "no camera ray for plane drag".to_string())?;
        let intersection = MathPlane::new(
            self.plane_normal_global,
            self.plane_normal_global.dot(self.center_3d),
        )
        .intersects_ray(from, direction)
        .ok_or_else(|| "camera ray is parallel to the drag plane".to_string())?;
        Ok(intersection - self.plane_start)
    }

    fn snap_plane_motion(&self, motion: Vector3) -> Vector3 {
        if !self.snap.enabled {
            return motion;
        }
        motion.snappedf(self.snap.step(TransformMode::Translate, self.fine))
    }

    fn pivot_3d(&self, before_global: Transform3D) -> Vector3 {
        match self.pivot {
            PivotMode::Center | PivotMode::Custom => self.center_3d,
            PivotMode::Individual => before_global.origin,
        }
    }

    fn pivot_2d(&self, before_global: Transform2D) -> Vector2 {
        match self.pivot {
            PivotMode::Center | PivotMode::Custom => self.center_2d,
            PivotMode::Individual => before_global.columns[2],
        }
    }

    /// Restores the exact pre-drag local transforms without touching history.
    pub fn cancel(&self) {
        for entry in &self.entries {
            entry
                .handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .set("transform", entry.before_local.clone());
        }
    }

    /// Commits the live preview as one undoable action. The local transform is
    /// authoritative even when the preview used global space.
    pub fn commit(self, session: &mut SceneSession) -> EditorResult<bool> {
        let mut commands: Vec<Box<dyn EditorCommand>> = Vec::new();
        for entry in &self.entries {
            let after = entry
                .handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get("transform");
            if after != entry.before_local {
                commands.push(Box::new(PropertyEdit::with_values(
                    &entry.handle,
                    "transform",
                    entry.before_local.clone(),
                    after,
                )));
            }
        }
        if commands.is_empty() {
            return Ok(false);
        }
        if let Err(error) = session.commit_transform(self.mode.action_name(), commands) {
            self.cancel();
            return Err(error);
        }
        Ok(true)
    }

    fn screen_amount(&self, pointer: Vector2) -> f32 {
        (pointer - self.start_pointer).dot(self.screen_axis) / self.screen_length
            * GIZMO_AXIS_LENGTH
    }

    fn screen_angle(&self, pointer: Vector2) -> f32 {
        let start = self.start_pointer - self.screen_center;
        let current = pointer - self.screen_center;
        start.angle_to(current)
    }
}

fn screen_axis_3d(
    camera: OrbitCamera,
    viewport_size: Vector2,
    center: Vector3,
    axis: Vector3,
) -> (Vector2, f32) {
    let start = camera
        .project(center, viewport_size)
        .unwrap_or(Vector2::ZERO);
    let end = camera
        .project(center + axis * GIZMO_AXIS_LENGTH, viewport_size)
        .unwrap_or(start + Vector2::new(1.0, 0.0));
    let delta = end - start;
    let length = delta.length();
    if length <= f32::EPSILON {
        (Vector2::new(1.0, 0.0), 1.0)
    } else {
        (delta / length, length)
    }
}

fn transform3d(value: &Variant) -> EditorResult<Transform3D> {
    match value {
        Variant::Transform3D(transform) => Ok(*transform),
        _ => Err("node has no 3D transform".to_string()),
    }
}

fn transform2d(value: &Variant) -> EditorResult<Transform2D> {
    match value {
        Variant::Transform2D(transform) => Ok(*transform),
        _ => Err("node has no 2D transform".to_string()),
    }
}

fn axis_scale_3d(axis: GizmoAxis, factor: f32) -> Vector3 {
    match axis {
        GizmoAxis::X => Vector3::new(factor, 1.0, 1.0),
        GizmoAxis::Y => Vector3::new(1.0, factor, 1.0),
        GizmoAxis::Z => Vector3::new(1.0, 1.0, factor),
    }
}

fn axis_scale_2d(axis: GizmoAxis, factor: f32) -> Vector2 {
    match axis {
        GizmoAxis::X => Vector2::new(factor, 1.0),
        GizmoAxis::Y => Vector2::new(1.0, factor),
        GizmoAxis::Z => Vector2::ONE,
    }
}

fn scale_global_basis(original: Transform3D, center: Vector3, matrix: Basis) -> Transform3D {
    Transform3D::new(
        matrix * original.basis,
        center + matrix.xform(original.origin - center),
    )
}

fn to_local_3d(
    before_global: Transform3D,
    before_local: Transform3D,
    after_global: Transform3D,
) -> Transform3D {
    let parent = before_global * before_local.affine_inverse();
    parent.affine_inverse() * after_global
}

fn scale_global_2d_basis(
    original: Transform2D,
    center: Vector2,
    matrix: Transform2D,
) -> Transform2D {
    let mut result = original;
    result.columns[0] = matrix.basis_xform(original.columns[0]);
    result.columns[1] = matrix.basis_xform(original.columns[1]);
    result.columns[2] = center + matrix.basis_xform(original.columns[2] - center);
    result
}

fn to_local_2d(
    before_global: Transform2D,
    before_local: Transform2D,
    after_global: Transform2D,
) -> Transform2D {
    let parent = before_global * before_local.affine_inverse();
    parent.affine_inverse() * after_global
}

fn rotation_2d(angle: f32) -> Transform2D {
    Transform2D::new(angle, Vector2::ZERO)
}

fn scale_transform_2d(scale: Vector2) -> Transform2D {
    let mut transform = Transform2D::IDENTITY;
    transform.columns[0] = Vector2::new(scale.x, 0.0);
    transform.columns[1] = Vector2::new(0.0, scale.y);
    transform
}

fn rotate_global_3d(
    original: Transform3D,
    center: Vector3,
    axis: Vector3,
    angle: f32,
) -> Transform3D {
    let rotation = Basis::from_axis_angle(axis, angle);
    Transform3D::new(
        rotation * original.basis,
        rotation.xform(original.origin - center) + center,
    )
}

fn scale_global_3d(original: Transform3D, center: Vector3, scale: Vector3) -> Transform3D {
    Transform3D::new(
        Basis::from_scale(scale) * original.basis,
        center + (original.origin - center) * scale,
    )
}

fn rotate_global_2d(original: Transform2D, center: Vector2, angle: f32) -> Transform2D {
    let mut result = original;
    result.columns[0] = result.columns[0].rotated(angle);
    result.columns[1] = result.columns[1].rotated(angle);
    result.columns[2] = center + (original.columns[2] - center).rotated(angle);
    result
}

fn scale_global_2d(original: Transform2D, center: Vector2, scale: Vector2) -> Transform2D {
    let mut result = original;
    result.columns[0] = Vector2::new(result.columns[0].x * scale.x, result.columns[0].y * scale.y);
    result.columns[1] = Vector2::new(result.columns[1].x * scale.x, result.columns[1].y * scale.y);
    result.columns[2] = center
        + Vector2::new(
            (original.columns[2].x - center.x) * scale.x,
            (original.columns[2].y - center.y) * scale.y,
        );
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_renderer::EditorRenderer;
    use crate::gizmo::{TransformMode, TransformSpace};
    use crate::inspector::InspectorModel;
    use crate::layout::{EditorLayout, MainScreen};
    use crate::scene_tree_dock::SceneTreeDock;
    use crate::undo_redo::PropertyEdit;
    use crate::viewports::EditorViewports;
    use bodot_core::math::EulerOrder;
    use bodot_core::object::ObjectDb;
    use bodot_scene::init_scene_classes;

    fn id(handle: &ObjectHandle) -> u64 {
        handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id()
    }

    fn scene_with(class: &str, name: &str) -> (SceneSession, ObjectHandle, u64) {
        init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node", "Root").unwrap();
        let root = session.active_root().unwrap();
        let node = session.add_child(id(&root), class, name).unwrap();
        let node_id = id(&node);
        session.select_only(node_id);
        (session, node, node_id)
    }

    fn get3(id: u64) -> Transform3D {
        match ObjectDb::get(ObjectId::from_raw(id))
            .unwrap()
            .lock()
            .unwrap()
            .get("transform")
        {
            Variant::Transform3D(transform) => transform,
            other => panic!("not a 3D transform: {other:?}"),
        }
    }

    fn get2(id: u64) -> Transform2D {
        match ObjectDb::get(ObjectId::from_raw(id))
            .unwrap()
            .lock()
            .unwrap()
            .get("transform")
        {
            Variant::Transform2D(transform) => transform,
            other => panic!("not a 2D transform: {other:?}"),
        }
    }

    fn set3(id: u64, transform: Transform3D) {
        ObjectDb::get(ObjectId::from_raw(id))
            .unwrap()
            .lock()
            .unwrap()
            .set("transform", Variant::Transform3D(transform));
    }

    fn set2(id: u64, transform: Transform2D) {
        ObjectDb::get(ObjectId::from_raw(id))
            .unwrap()
            .lock()
            .unwrap()
            .set("transform", Variant::Transform2D(transform));
    }

    fn drag3(
        session: &SceneSession,
        mode: TransformMode,
        space: TransformSpace,
        snap: TransformSnap,
        start: Vector2,
        camera: OrbitCamera,
    ) -> TransformDrag {
        TransformDrag::begin(
            session,
            Vector2::new(800.0, 600.0),
            Viewport2D::centered(Vector2::new(800.0, 600.0)),
            camera,
            GizmoAxis::X,
            mode,
            space,
            snap,
            false,
            start,
        )
        .unwrap()
    }

    fn frame(layout: &EditorLayout) -> crate::EditorFrame {
        init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node2D", "Root").unwrap();
        let mut dock = SceneTreeDock::new();
        dock.rebuild(&session);
        let root = session.active_root().unwrap();
        let inspector = InspectorModel::inspect(&root).unwrap();
        EditorRenderer::new().render(layout, &dock, Some(&inspector))
    }

    #[test]
    fn translate_3d_global_and_local_are_exact() {
        let _guard = crate::test_serial();
        for space in [TransformSpace::Global, TransformSpace::Local] {
            let (mut session, _node, node_id) = scene_with("Node3D", "Marker");
            set3(
                node_id,
                Transform3D::new(
                    Basis::from_euler(Vector3::new(0.0, 0.5, 0.0), EulerOrder::YXZ),
                    Vector3::new(2.0, 3.0, 4.0),
                ),
            );
            let before = get3(node_id);
            let camera = OrbitCamera::new(before.origin, 8.0);
            let viewport = Vector2::new(800.0, 600.0);
            let start = camera.project(before.origin, viewport).unwrap();
            let local_axis = before.basis.get_column(0).normalized();
            let end = camera
                .project(
                    before.origin
                        + match space {
                            TransformSpace::Global => Vector3::RIGHT,
                            TransformSpace::Local => local_axis,
                        } * GIZMO_AXIS_LENGTH,
                    viewport,
                )
                .unwrap();
            let mut drag = drag3(
                &session,
                TransformMode::Translate,
                space,
                TransformSnap::default(),
                start,
                camera,
            );
            drag.preview(end, false).unwrap();
            assert!(drag.commit(&mut session).unwrap());
            let after = get3(node_id);
            let expected = match space {
                TransformSpace::Global => {
                    before.translated(Vector3::new(GIZMO_AXIS_LENGTH, 0.0, 0.0))
                }
                TransformSpace::Local => {
                    before.translated_local(Vector3::new(GIZMO_AXIS_LENGTH, 0.0, 0.0))
                }
            };
            assert!(
                (after.origin - expected.origin).length() < 1e-4,
                "space={space:?} after={after:?} expected={expected:?}"
            );
            assert!((after.basis.get_column(0) - expected.basis.get_column(0)).length() < 1e-4);
        }
    }

    #[test]
    fn rotate_and_scale_3d_are_exact_in_both_spaces() {
        let _guard = crate::test_serial();
        for space in [TransformSpace::Global, TransformSpace::Local] {
            let (mut session, _node, node_id) = scene_with("Node3D", "Marker");
            let before = Transform3D::new(
                Basis::from_euler(Vector3::new(0.3, 0.4, 0.2), EulerOrder::YXZ),
                Vector3::new(1.0, 2.0, 3.0),
            );
            set3(node_id, before);
            let camera = OrbitCamera::new(before.origin, 8.0);
            let viewport = Vector2::new(800.0, 600.0);
            let center = camera.project(before.origin, viewport).unwrap();
            let ring_axis = match space {
                TransformSpace::Global => Vector3::UP,
                TransformSpace::Local => before.basis.get_column(1).normalized(),
            };
            let ring = camera
                .project(before.origin + ring_axis * GIZMO_AXIS_LENGTH, viewport)
                .unwrap();
            let turned = center + (ring - center).rotated(std::f32::consts::FRAC_PI_2);
            let mut rotate = drag3(
                &session,
                TransformMode::Rotate,
                space,
                TransformSnap::default(),
                ring,
                camera,
            );
            rotate.preview(turned, false).unwrap();
            rotate.commit(&mut session).unwrap();
            let rotated = get3(node_id);
            let angle = std::f32::consts::FRAC_PI_2;
            let expected = match space {
                TransformSpace::Global => Transform3D::new(
                    Basis::from_axis_angle(Vector3::RIGHT, angle) * before.basis,
                    Basis::from_axis_angle(Vector3::RIGHT, angle)
                        .xform(before.origin - before.origin)
                        + before.origin,
                ),
                TransformSpace::Local => before.rotated_local(Vector3::RIGHT, angle),
            };
            assert!(
                (rotated.basis.get_column(1) - expected.basis.get_column(1)).length() < 1e-4,
                "space={space:?} rotated={rotated:?} expected={expected:?}"
            );

            set3(node_id, before);
            let local_axis = before.basis.get_column(0).normalized();
            let end = camera
                .project(
                    before.origin
                        + match space {
                            TransformSpace::Global => Vector3::RIGHT,
                            TransformSpace::Local => local_axis,
                        } * GIZMO_AXIS_LENGTH,
                    viewport,
                )
                .unwrap();
            let mut scale = drag3(
                &session,
                TransformMode::Scale,
                space,
                TransformSnap::default(),
                center,
                camera,
            );
            scale.preview(end, false).unwrap();
            scale.commit(&mut session).unwrap();
            let scaled = get3(node_id);
            let factor = 1.0 + GIZMO_AXIS_LENGTH;
            let expected = match space {
                TransformSpace::Global => Transform3D::new(
                    Basis::from_scale(Vector3::new(factor, 1.0, 1.0)) * before.basis,
                    before.origin,
                ),
                TransformSpace::Local => Transform3D::new(
                    before.basis.scaled_local(Vector3::new(factor, 1.0, 1.0)),
                    before.origin,
                ),
            };
            assert!(
                (scaled.basis.get_column(0) - expected.basis.get_column(0)).length() < 1e-4,
                "space={space:?} scaled={scaled:?} expected={expected:?}"
            );
        }
    }

    #[test]
    fn snap_matches_exact_multiples_and_cancel_leaves_no_history() {
        let _guard = crate::test_serial();
        let (mut session, _node, node_id) = scene_with("Node3D", "Marker");
        set3(node_id, Transform3D::IDENTITY);
        let before = get3(node_id);
        let camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        let viewport = Vector2::new(800.0, 600.0);
        let start = camera.project(Vector3::ZERO, viewport).unwrap();
        let end = camera
            .project(Vector3::new(1.6, 0.0, 0.0), viewport)
            .unwrap();
        let snap = TransformSnap {
            enabled: true,
            translate: 1.0,
            rotate_degrees: 15.0,
            scale: 0.1,
        };
        let mut drag = drag3(
            &session,
            TransformMode::Translate,
            TransformSpace::Global,
            snap,
            start,
            camera,
        );
        drag.preview(end, false).unwrap();
        assert!((get3(node_id).origin.x - 2.0).abs() < 1e-4);
        drag.cancel();
        assert_eq!(get3(node_id), before);
        let history = session.active_history().unwrap();
        let actions = session.undo_manager_mut().action_count(history);
        drag.cancel();
        assert_eq!(session.undo_manager_mut().action_count(history), actions);
    }

    #[test]
    fn translate_2d_global_and_local_are_exact() {
        let _guard = crate::test_serial();
        for space in [TransformSpace::Global, TransformSpace::Local] {
            let (mut session, _node, node_id) = scene_with("Node2D", "Marker");
            set2(
                node_id,
                Transform2D::new(std::f32::consts::FRAC_PI_2, Vector2::ZERO),
            );
            let before = get2(node_id);
            let view = Viewport2D::centered(Vector2::new(800.0, 600.0));
            let start = view.world_to_screen(Vector2::ZERO);
            let mut drag = TransformDrag::begin(
                &session,
                Vector2::new(800.0, 600.0),
                view,
                OrbitCamera::default(),
                GizmoAxis::X,
                TransformMode::Translate,
                space,
                TransformSnap::default(),
                false,
                start,
            )
            .unwrap();
            let local_axis = before.columns[0].normalized();
            drag.preview(
                start
                    + match space {
                        TransformSpace::Global => Vector2::RIGHT,
                        TransformSpace::Local => local_axis,
                    } * 64.0,
                false,
            )
            .unwrap();
            drag.commit(&mut session).unwrap();
            let after = get2(node_id);
            let expected = match space {
                TransformSpace::Global => before.translated(Vector2::new(64.0, 0.0)),
                TransformSpace::Local => before.translated_local(Vector2::new(64.0, 0.0)),
            };
            assert!(
                (after.columns[2] - expected.columns[2]).length() < 1e-4,
                "space={space:?} after={after:?} expected={expected:?}"
            );
        }
    }

    #[test]
    fn rotate_and_scale_2d_are_exact() {
        let _guard = crate::test_serial();
        let (mut session, _node, node_id) = scene_with("Node2D", "Marker");
        set2(node_id, Transform2D::IDENTITY);
        let view = Viewport2D::centered(Vector2::new(800.0, 600.0));
        let start = view.world_to_screen(Vector2::ZERO) + Vector2::new(64.0, 0.0);
        let turned = view.world_to_screen(Vector2::ZERO) + Vector2::new(0.0, 64.0);
        let mut rotate = TransformDrag::begin(
            &session,
            Vector2::new(800.0, 600.0),
            view,
            OrbitCamera::default(),
            GizmoAxis::Z,
            TransformMode::Rotate,
            TransformSpace::Global,
            TransformSnap::default(),
            false,
            start,
        )
        .unwrap();
        rotate.preview(turned, false).unwrap();
        rotate.commit(&mut session).unwrap();
        let rotated = get2(node_id);
        assert!((rotated.get_rotation() - std::f32::consts::FRAC_PI_2).abs() < 1e-4);

        set2(node_id, Transform2D::IDENTITY);
        let scale_start = view.world_to_screen(Vector2::ZERO);
        let mut scale = TransformDrag::begin(
            &session,
            Vector2::new(800.0, 600.0),
            view,
            OrbitCamera::default(),
            GizmoAxis::X,
            TransformMode::Scale,
            TransformSpace::Global,
            TransformSnap::default(),
            false,
            scale_start,
        )
        .unwrap();
        scale
            .preview(scale_start + Vector2::new(64.0, 0.0), false)
            .unwrap();
        scale.commit(&mut session).unwrap();
        assert!((get2(node_id).get_scale().x - 2.0).abs() < 1e-4);
    }

    #[test]
    fn router_commit_undo_redo_keeps_inspector_and_gizmo_in_sync() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        layout.set_main_screen(MainScreen::View3D);
        let frame = frame(&layout);
        let (mut session, _node, node_id) = scene_with("Node3D", "Marker");
        set3(node_id, Transform3D::IDENTITY);
        let mut inspector =
            InspectorModel::inspect(&ObjectDb::get(ObjectId::from_raw(node_id)).unwrap()).unwrap();
        let mut viewports = EditorViewports::default();
        viewports.set_viewport_size(frame.viewport_rect.size);
        viewports.sync_from_session(&session);
        let start = frame.viewport_rect.position
            + viewports
                .camera_3d
                .project(
                    Vector3::new(GIZMO_AXIS_LENGTH, 0.0, 0.0),
                    frame.viewport_rect.size,
                )
                .unwrap();
        let mut router = crate::input_router::InputRouter::new();
        assert!(matches!(
            router.route_pointer_with_scene(
                &mut layout,
                &frame,
                &mut viewports,
                &mut session,
                Some(&mut inspector),
                crate::input_router::PointerEvent::mouse(
                    crate::input_router::PointerPhase::Down,
                    start,
                ),
            ),
            crate::input_router::RoutedInput::GizmoStarted { .. }
        ));
        let axis_unit = viewports
            .camera_3d
            .project(Vector3::new(1.0, 0.0, 0.0), frame.viewport_rect.size)
            .unwrap()
            - viewports
                .camera_3d
                .project(Vector3::ZERO, frame.viewport_rect.size)
                .unwrap();
        let moved = start + axis_unit;
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            Some(&mut inspector),
            crate::input_router::PointerEvent::mouse(
                crate::input_router::PointerPhase::Move,
                moved,
            ),
        );
        assert_eq!(
            inspector.value("position"),
            Some(Variant::Vector3(Vector3::new(1.0, 0.0, 0.0)))
        );
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            Some(&mut inspector),
            crate::input_router::PointerEvent::mouse(crate::input_router::PointerPhase::Up, moved),
        );
        assert!(session.is_dirty());
        let history = session.active_history().unwrap();
        assert_eq!(session.undo_manager_mut().action_count(history), 2);
        assert_eq!(
            session.undo_manager_mut().undo_name(history).as_deref(),
            Some("Translate")
        );
        assert_eq!(
            inspector.value("position"),
            Some(Variant::Vector3(Vector3::new(1.0, 0.0, 0.0)))
        );
        assert_eq!(viewports.gizmo_origin, Vector3::new(1.0, 0.0, 0.0));

        assert!(session.undo_and_refresh(&mut inspector).unwrap());
        viewports.sync_from_session(&session);
        assert_eq!(get3(node_id).origin, Vector3::ZERO);
        assert_eq!(
            inspector.value("position"),
            Some(Variant::Vector3(Vector3::ZERO))
        );
        assert_eq!(viewports.gizmo_origin, Vector3::ZERO);

        assert!(session.redo_and_refresh(&mut inspector).unwrap());
        viewports.sync_from_session(&session);
        assert_eq!(get3(node_id).origin, Vector3::new(1.0, 0.0, 0.0));
        assert_eq!(
            inspector.value("position"),
            Some(Variant::Vector3(Vector3::new(1.0, 0.0, 0.0)))
        );
        assert_eq!(viewports.gizmo_origin, Vector3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn plane_translate_keeps_the_normal_axis_constant() {
        let _guard = crate::test_serial();
        for space in [TransformSpace::Global, TransformSpace::Local] {
            for plane in PlaneAxis::ALL {
                let (mut session, _node, node_id) = scene_with("Node3D", "Marker");
                let before = Transform3D::new(
                    Basis::from_euler(Vector3::new(0.2, 0.6, 0.1), EulerOrder::YXZ),
                    Vector3::new(2.0, 3.0, 4.0),
                );
                set3(node_id, before);
                let mut camera = OrbitCamera::new(before.origin, 8.0);
                camera.yaw = 0.4;
                camera.pitch = 0.5;
                let viewport = Vector2::new(800.0, 600.0);
                let basis = match space {
                    TransformSpace::Global => Basis::IDENTITY,
                    TransformSpace::Local => before.basis.orthonormalized(),
                };
                let [u_axis, v_axis] = plane.axes();
                let u = basis.xform(u_axis.vector()).normalized();
                let v = basis.xform(v_axis.vector()).normalized();
                let plane_center = before.origin + (u + v) * (GIZMO_AXIS_LENGTH * 0.35);
                let start = camera.project(plane_center, viewport).unwrap();
                let end = camera
                    .project(plane_center + u * 0.5 + v * 0.35, viewport)
                    .unwrap();
                let mut drag = TransformDrag::begin_with(
                    &session,
                    viewport,
                    Viewport2D::centered(viewport),
                    camera,
                    plane.normal_axis(),
                    Some(plane),
                    TransformMode::Translate,
                    space,
                    TransformSnap::default(),
                    PivotMode::Center,
                    false,
                    start,
                )
                .unwrap();
                drag.preview(end, false).unwrap();
                assert!(drag.commit(&mut session).unwrap());
                let after = get3(node_id);
                let normal = basis.xform(plane.normal_axis().vector()).normalized();
                assert!(
                    (after.origin - before.origin).dot(normal).abs() < 1e-4,
                    "space={space:?} plane={plane:?} moved along normal: {after:?}"
                );
                let expected = match space {
                    TransformSpace::Global => before.translated(u * 0.5 + v * 0.35),
                    TransformSpace::Local => {
                        before.translated_local(u_axis.vector() * 0.5 + v_axis.vector() * 0.35)
                    }
                };
                assert_transform3_close(after, expected);
            }
        }
    }

    #[test]
    fn router_plane_drag_keeps_the_normal_axis_constant() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        layout.set_main_screen(MainScreen::View3D);
        let frame = frame(&layout);
        let (mut session, _node, node_id) = scene_with("Node3D", "Marker");
        set3(node_id, Transform3D::IDENTITY);
        let mut viewports = EditorViewports::default();
        viewports.camera_3d.yaw = 0.4;
        viewports.camera_3d.pitch = 0.5;
        viewports.set_viewport_size(frame.viewport_rect.size);
        viewports.sync_from_session(&session);
        let plane_axes = crate::gizmo::camera_facing_axes(
            viewports.camera_3d,
            Vector3::ZERO,
            [Vector3::RIGHT, Vector3::UP, Vector3::new(0.0, 0.0, 1.0)],
        );
        let u = plane_axes[0];
        let v = plane_axes[1];
        let plane_center = (u + v) * (GIZMO_AXIS_LENGTH * 0.35);
        let start = frame.viewport_rect.position
            + viewports
                .camera_3d
                .project(plane_center, frame.viewport_rect.size)
                .unwrap();
        let end = frame.viewport_rect.position
            + viewports
                .camera_3d
                .project(plane_center + u * 0.5, frame.viewport_rect.size)
                .unwrap();
        let mut router = crate::input_router::InputRouter::new();
        let down = router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            None,
            crate::input_router::PointerEvent::mouse(
                crate::input_router::PointerPhase::Down,
                start,
            ),
        );
        assert!(matches!(
            down,
            crate::input_router::RoutedInput::GizmoStarted {
                plane: Some(PlaneAxis::PlaneXY),
                ..
            }
        ));
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            None,
            crate::input_router::PointerEvent::mouse(crate::input_router::PointerPhase::Move, end),
        );
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            None,
            crate::input_router::PointerEvent::mouse(crate::input_router::PointerPhase::Up, end),
        );
        let after = get3(node_id);
        assert!((after.origin.z).abs() < 1e-4);
        assert!((after.origin.x - 0.5).abs() < 1e-4);
    }

    #[test]
    fn center_and_individual_pivots_rotate_and_scale_multi_selection() {
        let _guard = crate::test_serial();
        let (mut session, first, second) = two_nodes_3d();
        let before_first = Transform3D::new(Basis::IDENTITY, Vector3::new(-1.0, 0.0, 0.0));
        let before_second = Transform3D::new(Basis::IDENTITY, Vector3::new(1.0, 0.0, 0.0));
        let camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        let viewport = Vector2::new(800.0, 600.0);
        let center = camera.project(Vector3::ZERO, viewport).unwrap();
        let start = center + Vector2::new(64.0, 0.0);
        let turned = center + Vector2::new(0.0, 64.0);
        let angle = (start - center).angle_to(turned - center);

        for pivot in [PivotMode::Center, PivotMode::Individual] {
            set3(first, before_first);
            set3(second, before_second);
            let mut drag = TransformDrag::begin_with(
                &session,
                viewport,
                Viewport2D::centered(viewport),
                camera,
                GizmoAxis::Y,
                None,
                TransformMode::Rotate,
                TransformSpace::Global,
                TransformSnap::default(),
                pivot,
                false,
                start,
            )
            .unwrap();
            drag.preview(turned, false).unwrap();
            drag.commit(&mut session).unwrap();
            let expected_first = rotate_global_3d(
                before_first,
                pivot_center(pivot, before_first, Vector3::ZERO),
                Vector3::UP,
                angle,
            );
            let expected_second = rotate_global_3d(
                before_second,
                pivot_center(pivot, before_second, Vector3::ZERO),
                Vector3::UP,
                angle,
            );
            assert_transform3_close(get3(first), expected_first);
            assert_transform3_close(get3(second), expected_second);
        }

        let (axis, length) = screen_axis_3d(camera, viewport, Vector3::ZERO, Vector3::RIGHT);
        let scale_start = center;
        let scale_end = center + axis * length;
        for pivot in [PivotMode::Center, PivotMode::Individual] {
            set3(first, before_first);
            set3(second, before_second);
            let mut drag = TransformDrag::begin_with(
                &session,
                viewport,
                Viewport2D::centered(viewport),
                camera,
                GizmoAxis::X,
                None,
                TransformMode::Scale,
                TransformSpace::Global,
                TransformSnap::default(),
                pivot,
                false,
                scale_start,
            )
            .unwrap();
            drag.preview(scale_end, false).unwrap();
            drag.commit(&mut session).unwrap();
            let factor = 1.0 + GIZMO_AXIS_LENGTH;
            let expected_first = scale_global_3d(
                before_first,
                pivot_center(pivot, before_first, Vector3::ZERO),
                Vector3::new(factor, 1.0, 1.0),
            );
            let expected_second = scale_global_3d(
                before_second,
                pivot_center(pivot, before_second, Vector3::ZERO),
                Vector3::new(factor, 1.0, 1.0),
            );
            assert_transform3_close(get3(first), expected_first);
            assert_transform3_close(get3(second), expected_second);
        }
    }

    #[test]
    fn plane_scale_changes_only_the_two_plane_axes() {
        let _guard = crate::test_serial();
        for space in [TransformSpace::Global, TransformSpace::Local] {
            for plane in PlaneAxis::ALL {
                let (mut session, _node, node_id) = scene_with("Node3D", "Marker");
                let before = Transform3D::new(
                    Basis::from_euler(Vector3::new(0.2, 0.6, 0.1), EulerOrder::YXZ),
                    Vector3::new(2.0, 3.0, 4.0),
                );
                set3(node_id, before);
                let mut camera = OrbitCamera::new(before.origin, 8.0);
                camera.yaw = 0.4;
                camera.pitch = 0.5;
                let viewport = Vector2::new(800.0, 600.0);
                let basis = match space {
                    TransformSpace::Global => Basis::IDENTITY,
                    TransformSpace::Local => before.basis.orthonormalized(),
                };
                let [u_axis, v_axis] = plane.axes();
                let u = basis.xform(u_axis.vector()).normalized();
                let v = basis.xform(v_axis.vector()).normalized();
                let start_world = before.origin + (u + v) * (GIZMO_AXIS_LENGTH * 0.35);
                let end_world =
                    start_world + (u + v) * (GIZMO_AXIS_LENGTH * 0.35 * std::f32::consts::SQRT_2);
                let start = camera.project(start_world, viewport).unwrap();
                let end = camera.project(end_world, viewport).unwrap();
                let mut drag = TransformDrag::begin_with(
                    &session,
                    viewport,
                    Viewport2D::centered(viewport),
                    camera,
                    plane.normal_axis(),
                    Some(plane),
                    TransformMode::Scale,
                    space,
                    TransformSnap::default(),
                    PivotMode::Center,
                    false,
                    start,
                )
                .unwrap();
                drag.preview(end, false).unwrap();
                drag.commit(&mut session).unwrap();
                let after = get3(node_id);
                let expected = match space {
                    TransformSpace::Global => {
                        scale_global_3d(before, before.origin, plane_uniform_scale(plane))
                    }
                    TransformSpace::Local => Transform3D::new(
                        before.basis.scaled_local(plane_uniform_scale(plane)),
                        before.origin,
                    ),
                };
                assert_transform3_close(after, expected);
                let normal = basis.xform(plane.normal_axis().vector()).normalized();
                assert!((after.origin - before.origin).dot(normal).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn center_and_individual_pivots_work_on_node_2d() {
        let _guard = crate::test_serial();
        let (mut session, first, second) = two_nodes_2d();
        let before_first = Transform2D::new(0.0, Vector2::new(-1.0, 0.0));
        let before_second = Transform2D::new(0.0, Vector2::new(1.0, 0.0));
        let view = Viewport2D::centered(Vector2::new(800.0, 600.0));
        let center = view.world_to_screen(Vector2::ZERO);
        let start = center + Vector2::new(64.0, 0.0);
        let turned = center + Vector2::new(0.0, 64.0);
        let angle = (start - center).angle_to(turned - center);

        for pivot in [PivotMode::Center, PivotMode::Individual] {
            set2(first, before_first);
            set2(second, before_second);
            let mut drag = TransformDrag::begin_with(
                &session,
                Vector2::new(800.0, 600.0),
                view,
                OrbitCamera::default(),
                GizmoAxis::Z,
                None,
                TransformMode::Rotate,
                TransformSpace::Global,
                TransformSnap::default(),
                pivot,
                false,
                start,
            )
            .unwrap();
            drag.preview(turned, false).unwrap();
            drag.commit(&mut session).unwrap();
            let expected_first =
                rotate_global_2d(before_first, pivot_center_2d(pivot, before_first), angle);
            let expected_second =
                rotate_global_2d(before_second, pivot_center_2d(pivot, before_second), angle);
            assert_transform2d_close(get2(first), expected_first);
            assert_transform2d_close(get2(second), expected_second);
        }

        for pivot in [PivotMode::Center, PivotMode::Individual] {
            set2(first, before_first);
            set2(second, before_second);
            let mut drag = TransformDrag::begin_with(
                &session,
                Vector2::new(800.0, 600.0),
                view,
                OrbitCamera::default(),
                GizmoAxis::X,
                None,
                TransformMode::Scale,
                TransformSpace::Global,
                TransformSnap::default(),
                pivot,
                false,
                center,
            )
            .unwrap();
            drag.preview(center + Vector2::new(64.0, 0.0), false)
                .unwrap();
            drag.commit(&mut session).unwrap();
            let expected_first = scale_global_2d(
                before_first,
                pivot_center_2d(pivot, before_first),
                Vector2::new(2.0, 1.0),
            );
            let expected_second = scale_global_2d(
                before_second,
                pivot_center_2d(pivot, before_second),
                Vector2::new(2.0, 1.0),
            );
            assert_transform2d_close(get2(first), expected_first);
            assert_transform2d_close(get2(second), expected_second);
        }
    }

    #[test]
    fn multi_selection_bounds_3d_follow_undo_and_redo() {
        let _guard = crate::test_serial();
        let (mut session, first, second) = two_nodes_3d();
        set3(
            first,
            Transform3D::new(Basis::IDENTITY, Vector3::new(-1.0, 0.0, 0.0)),
        );
        set3(
            second,
            Transform3D::new(Basis::IDENTITY, Vector3::new(1.0, 0.0, 0.0)),
        );
        let mut viewports = EditorViewports::default();
        viewports.sync_from_session(&session);
        assert_eq!(viewports.selection_count, 2);
        let bounds = viewports.selection_bounds_3d.unwrap();
        assert_eq!(bounds.position, Vector3::new(-1.0, 0.0, 0.0));
        assert_eq!(bounds.size, Vector3::new(2.0, 0.0, 0.0));

        let before = get3(second);
        let after = Transform3D::new(Basis::IDENTITY, Vector3::new(3.0, 0.0, 0.0));
        let handle = ObjectDb::get(ObjectId::from_raw(second)).unwrap();
        session
            .commit_transform(
                "Move",
                vec![Box::new(PropertyEdit::with_values(
                    &handle,
                    "transform",
                    Variant::Transform3D(before),
                    Variant::Transform3D(after),
                ))],
            )
            .unwrap();
        viewports.sync_from_session(&session);
        assert_eq!(
            viewports.selection_bounds_3d.unwrap().size,
            Vector3::new(4.0, 0.0, 0.0)
        );
        assert!(session.undo().unwrap());
        viewports.sync_from_session(&session);
        assert_eq!(
            viewports.selection_bounds_3d.unwrap().size,
            Vector3::new(2.0, 0.0, 0.0)
        );
        assert!(session.redo().unwrap());
        viewports.sync_from_session(&session);
        assert_eq!(
            viewports.selection_bounds_3d.unwrap().size,
            Vector3::new(4.0, 0.0, 0.0)
        );
    }

    #[test]
    fn multi_selection_bounds_follow_undo_and_redo() {
        let _guard = crate::test_serial();
        let (mut session, first, second) = two_nodes_2d();
        set2(first, Transform2D::new(0.0, Vector2::new(0.0, 0.0)));
        set2(second, Transform2D::new(0.0, Vector2::new(10.0, 5.0)));
        let mut viewports = EditorViewports::default();
        viewports.sync_from_session(&session);
        assert_eq!(viewports.selection_count, 2);
        let bounds = viewports.selection_bounds_2d.unwrap();
        assert_eq!(bounds.position, Vector2::new(0.0, 0.0));
        assert_eq!(bounds.size, Vector2::new(10.0, 5.0));

        let before = get2(second);
        let after = Transform2D::new(0.0, Vector2::new(20.0, 5.0));
        let handle = ObjectDb::get(ObjectId::from_raw(second)).unwrap();
        session
            .commit_transform(
                "Move",
                vec![Box::new(PropertyEdit::with_values(
                    &handle,
                    "transform",
                    Variant::Transform2D(before),
                    Variant::Transform2D(after),
                ))],
            )
            .unwrap();
        viewports.sync_from_session(&session);
        assert_eq!(
            viewports.selection_bounds_2d.unwrap().size,
            Vector2::new(20.0, 5.0)
        );

        assert!(session.undo().unwrap());
        viewports.sync_from_session(&session);
        assert_eq!(
            viewports.selection_bounds_2d.unwrap().size,
            Vector2::new(10.0, 5.0)
        );

        assert!(session.redo().unwrap());
        viewports.sync_from_session(&session);
        assert_eq!(
            viewports.selection_bounds_2d.unwrap().size,
            Vector2::new(20.0, 5.0)
        );
    }

    #[test]
    fn toolbar_toggles_desktop_and_compact_layouts() {
        let _guard = crate::test_serial();
        let desktop =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let metrics = bodot_platform::android::DisplayMetrics::new(1080, 2400, 420);
        let insets = bodot_platform::android::WindowInsets::new(
            bodot_platform::android::EdgeInsets::new(0, 120, 0, 80),
            bodot_platform::android::DisplayCutout::new(
                bodot_platform::android::EdgeInsets::new(0, 120, 0, 0),
                Vec::new(),
            ),
        );
        let compact = EditorLayout::compact_android(metrics, insets, 1.0);

        for (mut layout, compact_layout) in [(desktop, false), (compact, true)] {
            layout.set_main_screen(MainScreen::View3D);
            let frame = frame(&layout);
            let mut viewports = EditorViewports::default();
            viewports.set_viewport_size(frame.viewport_rect.size);
            let mut router = crate::input_router::InputRouter::new();
            let targets: Vec<_> = frame
                .hit_targets
                .iter()
                .filter(|target| target.id.starts_with("toolbar:"))
                .cloned()
                .collect();
            assert_eq!(targets.len(), 7);
            for target in &targets {
                if compact_layout {
                    assert!(target.minimum);
                    assert!(target.respects(layout.min_touch_target));
                }
                let center = target.rect.position + target.rect.size * 0.5;
                assert!(matches!(
                    router.route_pointer(
                        &mut layout,
                        &frame,
                        &mut viewports,
                        crate::input_router::PointerEvent::mouse(
                            crate::input_router::PointerPhase::Down,
                            center,
                        ),
                    ),
                    crate::input_router::RoutedInput::PressedToolbar { .. }
                ));
                router.route_pointer(
                    &mut layout,
                    &frame,
                    &mut viewports,
                    crate::input_router::PointerEvent::mouse(
                        crate::input_router::PointerPhase::Up,
                        center,
                    ),
                );
            }
            assert_eq!(viewports.transform_mode, TransformMode::Scale);
            assert_eq!(viewports.transform_space, TransformSpace::Local);
            assert!(viewports.snap.enabled);
            assert!(viewports.fine);
            assert_eq!(viewports.pivot_mode, PivotMode::Individual);
        }
    }

    fn pivot_center(pivot: PivotMode, transform: Transform3D, center: Vector3) -> Vector3 {
        match pivot {
            PivotMode::Center | PivotMode::Custom => center,
            PivotMode::Individual => transform.origin,
        }
    }

    fn plane_uniform_scale(plane: PlaneAxis) -> Vector3 {
        match plane {
            PlaneAxis::PlaneYZ => Vector3::new(1.0, 2.0, 2.0),
            PlaneAxis::PlaneXZ => Vector3::new(2.0, 1.0, 2.0),
            PlaneAxis::PlaneXY => Vector3::new(2.0, 2.0, 1.0),
        }
    }

    fn pivot_center_2d(pivot: PivotMode, transform: Transform2D) -> Vector2 {
        match pivot {
            PivotMode::Center | PivotMode::Custom => Vector2::ZERO,
            PivotMode::Individual => transform.columns[2],
        }
    }

    fn assert_transform2d_close(actual: Transform2D, expected: Transform2D) {
        for axis in 0..3 {
            assert!(
                (actual.columns[axis] - expected.columns[axis]).length() < 1e-4,
                "column {axis} {actual:?} != {expected:?}"
            );
        }
    }

    fn assert_transform3_close(actual: Transform3D, expected: Transform3D) {
        assert!(
            (actual.origin - expected.origin).length() < 1e-4,
            "origin {actual:?} != {expected:?}"
        );
        for axis in 0..3 {
            assert!(
                (actual.basis.get_column(axis) - expected.basis.get_column(axis)).length() < 1e-4,
                "basis {actual:?} != {expected:?}"
            );
        }
    }

    fn two_nodes_3d() -> (SceneSession, u64, u64) {
        init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node", "Root").unwrap();
        let root = id(&session.active_root().unwrap());
        let first = session.add_child(root, "Node3D", "First").unwrap();
        let second = session.add_child(root, "Node3D", "Second").unwrap();
        let first_id = id(&first);
        let second_id = id(&second);
        session.select_only(first_id);
        session.select_add(second_id);
        (session, first_id, second_id)
    }

    fn two_nodes_2d() -> (SceneSession, u64, u64) {
        init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node", "Root").unwrap();
        let root = id(&session.active_root().unwrap());
        let first = session.add_child(root, "Node2D", "First").unwrap();
        let second = session.add_child(root, "Node2D", "Second").unwrap();
        let first_id = id(&first);
        let second_id = id(&second);
        session.select_only(first_id);
        session.select_add(second_id);
        (session, first_id, second_id)
    }

    #[test]
    fn router_2d_translate_commit_and_cancel_are_exact() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        layout.set_main_screen(MainScreen::View2D);
        let frame = frame(&layout);
        let (mut session, _node, node_id) = scene_with("Node2D", "Marker");
        set2(node_id, Transform2D::IDENTITY);
        let mut inspector =
            InspectorModel::inspect(&ObjectDb::get(ObjectId::from_raw(node_id)).unwrap()).unwrap();
        let mut viewports = EditorViewports::default();
        viewports.set_viewport_size(frame.viewport_rect.size);
        viewports.sync_from_session(&session);
        let origin =
            frame.viewport_rect.position + viewports.view_2d.world_to_screen(Vector2::ZERO);
        let start = origin + Vector2::new(64.0, 0.0);
        let mut router = crate::input_router::InputRouter::new();
        assert!(matches!(
            router.route_pointer_with_scene(
                &mut layout,
                &frame,
                &mut viewports,
                &mut session,
                Some(&mut inspector),
                crate::input_router::PointerEvent::mouse(
                    crate::input_router::PointerPhase::Down,
                    start,
                ),
            ),
            crate::input_router::RoutedInput::GizmoStarted { .. }
        ));
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            Some(&mut inspector),
            crate::input_router::PointerEvent::mouse(
                crate::input_router::PointerPhase::Move,
                start + Vector2::new(64.0, 0.0),
            ),
        );
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            Some(&mut inspector),
            crate::input_router::PointerEvent::mouse(
                crate::input_router::PointerPhase::Up,
                start + Vector2::new(64.0, 0.0),
            ),
        );
        assert!((get2(node_id).columns[2] - Vector2::new(64.0, 0.0)).length() < 1e-4);
        assert_eq!(viewports.gizmo_origin_2d, Vector2::new(64.0, 0.0));

        let history = session.active_history().unwrap();
        let actions = session.undo_manager_mut().action_count(history);
        let before = get2(node_id);
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            Some(&mut inspector),
            crate::input_router::PointerEvent::mouse(
                crate::input_router::PointerPhase::Down,
                start + Vector2::new(64.0, 0.0),
            ),
        );
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            Some(&mut inspector),
            crate::input_router::PointerEvent::mouse(
                crate::input_router::PointerPhase::Move,
                start + Vector2::new(128.0, 0.0),
            ),
        );
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            Some(&mut inspector),
            crate::input_router::PointerEvent::mouse(
                crate::input_router::PointerPhase::Cancel,
                start + Vector2::new(128.0, 0.0),
            ),
        );
        assert_eq!(get2(node_id), before);
        assert_eq!(session.undo_manager_mut().action_count(history), actions);
        assert_eq!(viewports.gizmo_origin_2d, Vector2::new(64.0, 0.0));
    }
    #[test]
    fn view_plane_translate_keeps_camera_depth_and_cancel_restores() {
        let _guard = crate::test_serial();
        let (session, _node, node_id) = scene_with("Node3D", "Marker");
        set3(node_id, Transform3D::IDENTITY);
        let before = get3(node_id);
        let camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        let viewport = Vector2::new(800.0, 600.0);
        let start = camera.project(Vector3::ZERO, viewport).unwrap();
        let end = start + Vector2::new(90.0, 35.0);
        let mut drag = TransformDrag::begin_configured(
            &session,
            viewport,
            Viewport2D::centered(viewport),
            camera,
            TransformDragOptions {
                axis: GizmoAxis::Z,
                plane: None,
                view_plane: true,
                mode: TransformMode::Translate,
                space: TransformSpace::Global,
                snap: TransformSnap::default(),
                pivot: PivotMode::Center,
                pivot_point: None,
                fine: false,
            },
            start,
        )
        .unwrap();
        drag.preview(end, false).unwrap();
        let after = get3(node_id);
        let normal = camera.transform().basis.get_column(2).normalized();
        assert!((after.origin - before.origin).length() > 0.1);
        assert!((after.origin - before.origin).dot(normal).abs() < 1e-4);
        drag.cancel();
        assert_eq!(get3(node_id), before);
    }

    #[test]
    fn custom_pivot_rotates_2d_selection_around_editor_point() {
        let _guard = crate::test_serial();
        let (session, _node, node_id) = scene_with("Node2D", "Marker");
        set2(node_id, Transform2D::new(0.0, Vector2::new(1.0, 0.0)));
        let before = get2(node_id);
        let viewport = Vector2::new(800.0, 600.0);
        let view = Viewport2D::centered(viewport);
        let pivot = Vector2::new(0.0, 2.0);
        let center = view.world_to_screen(pivot);
        for space in [TransformSpace::Global, TransformSpace::Local] {
            let mut drag = TransformDrag::begin_configured(
                &session,
                viewport,
                view,
                OrbitCamera::default(),
                TransformDragOptions {
                    axis: GizmoAxis::Z,
                    plane: None,
                    view_plane: false,
                    mode: TransformMode::Rotate,
                    space,
                    snap: TransformSnap::default(),
                    pivot: PivotMode::Custom,
                    pivot_point: Some(PivotPoint::Point2D(pivot)),
                    fine: false,
                },
                center + Vector2::new(100.0, 0.0),
            )
            .unwrap();
            drag.preview(center + Vector2::new(0.0, 100.0), false)
                .unwrap();
            let after = get2(node_id);
            let before_radius = (before.columns[2] - pivot).length();
            let after_radius = (after.columns[2] - pivot).length();
            assert!((before_radius - after_radius).abs() < 1e-4);
            assert!(((before.columns[2] - pivot).dot(after.columns[2] - pivot)).abs() < 1e-3);
            drag.cancel();
            assert_eq!(get2(node_id), before);
        }
    }
    #[test]
    fn custom_pivot_rotates_3d_selection_in_both_spaces() {
        let _guard = crate::test_serial();
        let (session, _node, node_id) = scene_with("Node3D", "Marker");
        set3(
            node_id,
            Transform3D::new(Basis::IDENTITY, Vector3::new(1.0, 0.0, 0.0)),
        );
        let before = get3(node_id);
        let viewport = Vector2::new(800.0, 600.0);
        let camera = OrbitCamera::new(Vector3::ZERO, 8.0);
        let pivot = Vector3::new(0.0, 0.0, 2.0);
        let center = camera.project(pivot, viewport).unwrap();
        for space in [TransformSpace::Global, TransformSpace::Local] {
            let mut drag = TransformDrag::begin_configured(
                &session,
                viewport,
                Viewport2D::centered(viewport),
                camera,
                TransformDragOptions {
                    axis: GizmoAxis::Z,
                    plane: None,
                    view_plane: false,
                    mode: TransformMode::Rotate,
                    space,
                    snap: TransformSnap::default(),
                    pivot: PivotMode::Custom,
                    pivot_point: Some(PivotPoint::Point3D(pivot)),
                    fine: false,
                },
                center + Vector2::new(100.0, 0.0),
            )
            .unwrap();
            drag.preview(center + Vector2::new(0.0, 100.0), false)
                .unwrap();
            let after = get3(node_id);
            let before_relative = before.origin - pivot;
            let after_relative = after.origin - pivot;
            assert!((before_relative.length() - after_relative.length()).abs() < 1e-4);
            assert!((before_relative.z - after_relative.z).abs() < 1e-4);
            assert!(
                (before_relative.x * after_relative.x + before_relative.y * after_relative.y).abs()
                    < 1e-3
            );
            drag.cancel();
            assert_eq!(get3(node_id), before);
        }
    }
}
