//! Interactive viewport transforms.
//!
//! Upstream reference: `editor/scene/3d/node_3d_editor_viewport.cpp`
//! (`begin_transform`, `update_transform`, `_compute_transform`,
//! `commit_transform`) and `editor/scene/canvas_item_editor_plugin.cpp`
//! (`_compute_edit`, drag commit and cancel). The drag owns the exact local
//! transforms captured at press time. Preview writes only live node state; the
//! history receives one grouped property action on release.

use crate::gizmo::{
    GizmoAxis, TransformMode, TransformSnap, TransformSpace, GIZMO_2D_SCREEN_LENGTH,
};
use crate::scene_session::SceneSession;
use crate::undo_redo::{EditorCommand, PropertyEdit};
use crate::viewport_2d::Viewport2D;
use crate::viewport_3d::OrbitCamera;
use crate::EditorResult;
use bodot_core::math::{Basis, Transform2D, Transform3D, Vector2, Vector3};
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

/// A live transform drag. The router owns one while the pointer is down and
/// asks it to preview, cancel or commit.
pub struct TransformDrag {
    pub mode: TransformMode,
    pub space: TransformSpace,
    axis: GizmoAxis,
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

        let (center_3d, center_2d, screen_center) = match kind {
            TransformKind::Node3D => {
                let center = transform3d(&entries[0].before_global)?.origin;
                let screen = camera
                    .project(center, viewport_size)
                    .unwrap_or(Vector2::ZERO);
                (center, Vector2::ZERO, screen)
            }
            TransformKind::Node2D => {
                let center = transform2d(&entries[0].before_global)?.columns[2];
                (Vector3::ZERO, center, view_2d.world_to_screen(center))
            }
        };

        let axis_local_3d = axis.vector();
        let axis_global_3d = match (kind, space) {
            (TransformKind::Node3D, TransformSpace::Global) => axis_local_3d,
            (TransformKind::Node3D, TransformSpace::Local) => {
                let object = entries[0].handle.lock().unwrap_or_else(|e| e.into_inner());
                match object.get("global_transform") {
                    Variant::Transform3D(transform) => {
                        transform.basis.xform(axis_local_3d).normalized()
                    }
                    _ => axis_local_3d,
                }
            }
            _ => Vector3::ZERO,
        };
        let axis_local_2d = axis.vector_2d();
        let axis_global_2d = match (kind, space) {
            (TransformKind::Node2D, TransformSpace::Global) => axis_local_2d,
            (TransformKind::Node2D, TransformSpace::Local) => {
                let object = entries[0].handle.lock().unwrap_or_else(|e| e.into_inner());
                match object.get("global_transform") {
                    Variant::Transform2D(transform) => {
                        axis_local_2d.rotated(transform.get_rotation())
                    }
                    _ => axis_local_2d,
                }
            }
            _ => Vector2::ZERO,
        };

        let (screen_axis, screen_length) = match kind {
            TransformKind::Node3D => {
                screen_axis_3d(camera, viewport_size, center_3d, axis_global_3d)
            }
            TransformKind::Node2D => (axis_global_2d.normalized(), GIZMO_2D_SCREEN_LENGTH),
        };

        Ok(Self {
            mode,
            space,
            axis,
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
            screen_axis,
            screen_length: screen_length.max(0.001),
            zoom_2d: view_2d.zoom.max(0.001),
            entries,
        })
    }

    /// Applies a preview for the current pointer position. Returns whether any
    /// node transform changed.
    pub fn axis(&self) -> GizmoAxis {
        self.axis
    }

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
                Ok(Variant::Transform3D(match self.mode {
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
                            TransformSpace::Local => {
                                before_local.rotated_local(self.axis_local_3d, angle)
                            }
                            TransformSpace::Global => rotate_global_3d(
                                before_global,
                                self.center_3d,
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
                            TransformSpace::Local => Transform3D::new(
                                before_local.basis.scaled_local(scale),
                                before_local.origin,
                            ),
                            TransformSpace::Global => {
                                scale_global_3d(before_global, self.center_3d, scale)
                            }
                        }
                    }
                }))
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
                            TransformSpace::Local => before_local.rotated_local(angle),
                            TransformSpace::Global => {
                                rotate_global_2d(before_global, self.center_2d, angle)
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
                            TransformSpace::Local => before_local.scaled_local(scale),
                            TransformSpace::Global => {
                                scale_global_2d(before_global, self.center_2d, scale)
                            }
                        }
                    }
                }))
            }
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
}
