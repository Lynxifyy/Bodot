//! Unified editor pointer routing.
//!
//! Upstream routes input through `Viewport`/`Control` gui input and the active
//! `ViewPanner` drag. Bodot has no widget tree, so the shell needs one explicit
//! priority order. A drag locks its pointer ID until release or cancel:
//!
//! 1. active drag lock
//! 2. transform toolbar and compact Android touch-bar buttons
//! 3. dock splitters
//! 4. 2D/3D transform-gizmo handles (axis and plane translate/scale, rotate)
//! 5. 2D/3D camera pan, orbit and zoom
//!
//! The lock is the important part: a splitter drag can never become a camera
//! orbit because a later move event is routed by the recorded owner, not by a
//! fresh hit test.

use bodot_core::math::{Rect2, Vector2, Vector3};
use bodot_servers::display::{GestureEvent, MobileInputEvent, TouchEvent, TouchPhase};

use crate::box_select::BoxSelect;
use crate::editor_renderer::{EditorFrame, TouchTarget};
use crate::gizmo::{
    hit_gizmo_2d, hit_gizmo_3d, hit_pivot_handle_2d, hit_pivot_handle_3d, hit_translate_gizmo,
    GizmoAxis, PivotMode, PivotPoint, PlaneAxis, PointerKind, TransformSpace,
};
use crate::inspector::InspectorModel;
use crate::layout::{DockId, DockResize, EditorLayout, MainScreen};
use crate::pivot_drag::PivotDrag;
use crate::scene_session::SceneSession;
use crate::selection_bounds;
use crate::transform_drag::{TransformDrag, TransformDragOptions};
use crate::viewports::EditorViewports;

pub const MOUSE_POINTER_ID: u64 = u64::MAX;
const GIZMO_AXIS_LENGTH: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    pub phase: PointerPhase,
    pub id: u64,
    pub position: Vector2,
    pub kind: PointerKind,
    pub button: PointerButton,
    /// Fine adjustment (Shift in the desktop shell) uses one tenth of the
    /// configured snap step.
    pub fine: bool,
    /// Shift: additive selection.
    pub additive: bool,
    /// Ctrl: toggle the hit items.
    pub toggle: bool,
}

impl PointerEvent {
    pub fn mouse(phase: PointerPhase, position: Vector2) -> Self {
        Self {
            phase,
            id: MOUSE_POINTER_ID,
            position,
            kind: PointerKind::Mouse,
            button: PointerButton::Primary,
            fine: false,
            additive: false,
            toggle: false,
        }
    }

    pub fn touch(phase: PointerPhase, id: u64, position: Vector2) -> Self {
        Self {
            phase,
            id,
            position,
            kind: PointerKind::Touch,
            button: PointerButton::Primary,
            fine: false,
            additive: false,
            toggle: false,
        }
    }

    pub fn with_fine(mut self, fine: bool) -> Self {
        self.fine = fine;
        self
    }

    pub fn with_button(mut self, button: PointerButton) -> Self {
        self.button = button;
        self
    }

    pub fn with_additive(mut self, additive: bool) -> Self {
        self.additive = additive;
        self
    }

    pub fn with_toggle(mut self, toggle: bool) -> Self {
        self.toggle = toggle;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DragOwner {
    Toolbar {
        target: String,
    },
    TouchBar {
        target: String,
    },
    DockSplitter {
        dock: DockId,
    },
    Gizmo {
        axis: GizmoAxis,
        plane: Option<PlaneAxis>,
        view_plane: bool,
    },
    Pivot,
    BoxSelect,
    Camera {
        screen: MainScreen,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum RoutedInput {
    Ignored,
    PressedToolbar {
        pointer: u64,
        target: String,
    },
    PressedTouchBar {
        pointer: u64,
        target: String,
    },
    SplitterStarted {
        pointer: u64,
        dock: DockId,
    },
    SplitterMoved {
        pointer: u64,
        dock: DockId,
        changed: bool,
    },
    GizmoStarted {
        pointer: u64,
        axis: GizmoAxis,
        plane: Option<PlaneAxis>,
        view_plane: bool,
    },
    GizmoMoved {
        pointer: u64,
        axis: GizmoAxis,
        plane: Option<PlaneAxis>,
        view_plane: bool,
        delta: Vector2,
    },
    PivotStarted {
        pointer: u64,
    },
    PivotMoved {
        pointer: u64,
    },
    BoxSelectStarted {
        pointer: u64,
        rect: Rect2,
    },
    BoxSelectMoved {
        pointer: u64,
        rect: Rect2,
    },
    BoxSelectReleased {
        pointer: u64,
        selected: Vec<u64>,
    },
    SelectedNode {
        pointer: u64,
        id: u64,
    },
    CameraStarted {
        pointer: u64,
        screen: MainScreen,
    },
    CameraMoved {
        pointer: u64,
        screen: MainScreen,
        delta: Vector2,
    },
    GestureApplied {
        screen: MainScreen,
        gesture: GestureEvent,
    },
    Released {
        pointer: u64,
        owner: DragOwner,
    },
    Cancelled {
        pointer: u64,
        owner: DragOwner,
    },
}

#[derive(Clone, Debug)]
struct ActiveDrag {
    pointer: u64,
    kind: PointerKind,
    owner: DragOwner,
    last: Vector2,
    splitter: Option<DockResize>,
}

#[derive(Default)]
pub struct InputRouter {
    active: Option<ActiveDrag>,
    transform_drag: Option<TransformDrag>,
    pivot_drag: Option<PivotDrag>,
    box_select: Option<BoxSelect>,
}

impl InputRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_owner(&self) -> Option<&DragOwner> {
        self.active.as_ref().map(|active| &active.owner)
    }

    pub fn is_locked(&self, pointer: u64) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.pointer == pointer)
    }

    pub fn route_pointer(
        &mut self,
        layout: &mut EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        event: PointerEvent,
    ) -> RoutedInput {
        match event.phase {
            PointerPhase::Down => self.pointer_down(layout, frame, viewports, event),
            PointerPhase::Move => self.pointer_move(layout, viewports, event),
            PointerPhase::Up => self.pointer_up(event),
            PointerPhase::Cancel => self.pointer_cancel(event),
        }
    }

    /// Routes a pointer through the scene-backed editor. Unlike
    /// `route_pointer`, gizmo drags preview the selected nodes live, cancel
    /// without history, and commit one grouped undo action on release.
    pub fn route_pointer_with_scene(
        &mut self,
        layout: &mut EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        session: &mut SceneSession,
        inspector: Option<&mut InspectorModel>,
        event: PointerEvent,
    ) -> RoutedInput {
        match event.phase {
            PointerPhase::Down => {
                if self.active.is_some() {
                    return RoutedInput::Ignored;
                }
                viewports.sync_from_session(session);
                if toolbar_target(frame, event.position).is_some()
                    || touch_bar_target(frame, event.position).is_some()
                    || layout.hit_splitter(to_point(event.position)).is_some()
                {
                    return self.route_pointer(layout, frame, viewports, event);
                }
                if let Some(routed) = self.begin_pivot_drag(layout, frame, viewports, event) {
                    return routed;
                }
                if let Some(routed) =
                    self.begin_transform_drag(layout, frame, viewports, session, event)
                {
                    return routed;
                }
                if let Some(routed) =
                    self.begin_box_select(layout, frame, viewports, session, event)
                {
                    return routed;
                }
                self.route_pointer(layout, frame, viewports, event)
            }
            PointerPhase::Move => {
                if self.pivot_drag.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    let local = event.position - frame.viewport_rect.position;
                    if let Some(active) = self.active.as_mut() {
                        active.last = event.position;
                    }
                    if let Some(drag) = self.pivot_drag.as_ref() {
                        drag.preview(local, viewports);
                    }
                    return RoutedInput::PivotMoved { pointer: event.id };
                }
                if self.transform_drag.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    let local = event.position - frame.viewport_rect.position;
                    let delta = self
                        .active
                        .as_ref()
                        .map(|active| event.position - active.last)
                        .unwrap_or(Vector2::ZERO);
                    if let Some(active) = self.active.as_mut() {
                        active.last = event.position;
                    }
                    let Some(drag) = self.transform_drag.as_mut() else {
                        return RoutedInput::Ignored;
                    };
                    if drag.preview(local, event.fine || viewports.fine).is_err() {
                        return RoutedInput::Ignored;
                    }
                    let axis = drag.axis();
                    let plane = drag.plane();
                    let view_plane = drag.view_plane();
                    if let Some(inspector) = inspector {
                        let _ = inspector.refresh();
                    }
                    return RoutedInput::GizmoMoved {
                        pointer: event.id,
                        axis,
                        plane,
                        view_plane,
                        delta,
                    };
                }
                if self.box_select.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    let local = event.position - frame.viewport_rect.position;
                    let Some(box_select) = self.box_select.as_mut() else {
                        return RoutedInput::Ignored;
                    };
                    box_select.update(local);
                    let rect = box_select.screen_rect();
                    viewports.marquee_2d = Some(rect);
                    return RoutedInput::BoxSelectMoved {
                        pointer: event.id,
                        rect,
                    };
                }
                self.route_pointer(layout, frame, viewports, event)
            }
            PointerPhase::Up => {
                if self.pivot_drag.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    self.pivot_drag = None;
                    self.active = None;
                    return RoutedInput::Released {
                        pointer: event.id,
                        owner: DragOwner::Pivot,
                    };
                }
                if self.transform_drag.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    let axis = self
                        .transform_drag
                        .as_ref()
                        .map(TransformDrag::axis)
                        .unwrap_or(GizmoAxis::X);
                    let plane = self.transform_drag.as_ref().and_then(TransformDrag::plane);
                    let view_plane = self
                        .transform_drag
                        .as_ref()
                        .is_some_and(TransformDrag::view_plane);
                    let drag = self.transform_drag.take().expect("drag checked");
                    self.active = None;
                    let committed = drag.commit(session).unwrap_or(false);
                    if committed {
                        viewports.sync_from_session(session);
                        if let Some(inspector) = inspector {
                            let _ = inspector.refresh();
                        }
                    }
                    return RoutedInput::Released {
                        pointer: event.id,
                        owner: DragOwner::Gizmo {
                            axis,
                            plane,
                            view_plane,
                        },
                    };
                }
                if self.box_select.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    let mut box_select = self.box_select.take().expect("box selection checked");
                    box_select.update(event.position - frame.viewport_rect.position);
                    self.active = None;
                    viewports.marquee_2d = None;
                    apply_box_selection(session, viewports, box_select);
                    if let Some(inspector) = inspector {
                        let _ = inspector.refresh();
                    }
                    return RoutedInput::BoxSelectReleased {
                        pointer: event.id,
                        selected: session.top_selected_ids(),
                    };
                }
                self.route_pointer(layout, frame, viewports, event)
            }
            PointerPhase::Cancel => {
                if self.pivot_drag.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    if let Some(drag) = self.pivot_drag.take() {
                        drag.cancel(viewports);
                    }
                    self.active = None;
                    return RoutedInput::Cancelled {
                        pointer: event.id,
                        owner: DragOwner::Pivot,
                    };
                }
                if self.transform_drag.is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    let axis = self
                        .transform_drag
                        .as_ref()
                        .map(TransformDrag::axis)
                        .unwrap_or(GizmoAxis::X);
                    let plane = self.transform_drag.as_ref().and_then(TransformDrag::plane);
                    let view_plane = self
                        .transform_drag
                        .as_ref()
                        .is_some_and(TransformDrag::view_plane);
                    let drag = self.transform_drag.take().expect("drag checked");
                    drag.cancel();
                    self.active = None;
                    viewports.sync_from_session(session);
                    if let Some(inspector) = inspector {
                        let _ = inspector.refresh();
                    }
                    return RoutedInput::Cancelled {
                        pointer: event.id,
                        owner: DragOwner::Gizmo {
                            axis,
                            plane,
                            view_plane,
                        },
                    };
                }
                if self.box_select.take().is_some() {
                    if !self.event_is_locked(event) {
                        return RoutedInput::Ignored;
                    }
                    self.active = None;
                    viewports.marquee_2d = None;
                    return RoutedInput::Cancelled {
                        pointer: event.id,
                        owner: DragOwner::BoxSelect,
                    };
                }
                self.route_pointer(layout, frame, viewports, event)
            }
        }
    }

    fn event_is_locked(&self, event: PointerEvent) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.pointer == event.id && active.kind == event.kind)
    }

    fn begin_pivot_drag(
        &mut self,
        layout: &EditorLayout,
        frame: &EditorFrame,
        viewports: &EditorViewports,
        event: PointerEvent,
    ) -> Option<RoutedInput> {
        if viewports.pivot_mode != PivotMode::Custom
            || !frame.viewport_rect.has_point(event.position)
        {
            return None;
        }
        let local = event.position - frame.viewport_rect.position;
        let drag = match layout.main_screen {
            MainScreen::View3D
                if hit_pivot_handle_3d(
                    viewports.camera_3d,
                    frame.viewport_rect.size,
                    viewports.gizmo_origin,
                    local,
                    event.kind,
                ) =>
            {
                PivotDrag::begin_3d(
                    local,
                    viewports.gizmo_origin,
                    viewports.camera_3d,
                    frame.viewport_rect.size,
                )?
            }
            MainScreen::View2D
                if hit_pivot_handle_2d(
                    viewports.view_2d,
                    viewports.gizmo_origin_2d,
                    local,
                    event.kind,
                ) =>
            {
                PivotDrag::begin_2d(local, viewports.gizmo_origin_2d, viewports.view_2d)
            }
            _ => return None,
        };
        self.active = Some(ActiveDrag {
            pointer: event.id,
            kind: event.kind,
            owner: DragOwner::Pivot,
            last: event.position,
            splitter: None,
        });
        self.pivot_drag = Some(drag);
        Some(RoutedInput::PivotStarted { pointer: event.id })
    }

    fn begin_box_select(
        &mut self,
        layout: &EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        session: &mut SceneSession,
        event: PointerEvent,
    ) -> Option<RoutedInput> {
        if layout.main_screen != MainScreen::View2D
            || event.button != PointerButton::Primary
            || !frame.viewport_rect.has_point(event.position)
        {
            return None;
        }
        let local = event.position - frame.viewport_rect.position;
        let world = viewports.view_2d.screen_to_world(local);
        if let Some(id) = selection_bounds::node_at_2d(session, world) {
            if event.toggle {
                if session.is_selected(id) {
                    session.select_remove(id);
                } else {
                    session.select_add(id);
                }
            } else if event.additive {
                session.select_add(id);
            } else {
                session.select_only(id);
            }
            viewports.sync_from_session(session);
            return Some(RoutedInput::SelectedNode {
                pointer: event.id,
                id,
            });
        }
        let box_select = BoxSelect::new(event.id, local, event.additive, event.toggle);
        viewports.marquee_2d = Some(box_select.screen_rect());
        self.active = Some(ActiveDrag {
            pointer: event.id,
            kind: event.kind,
            owner: DragOwner::BoxSelect,
            last: event.position,
            splitter: None,
        });
        self.box_select = Some(box_select);
        Some(RoutedInput::BoxSelectStarted {
            pointer: event.id,
            rect: box_select.screen_rect(),
        })
    }

    fn begin_transform_drag(
        &mut self,
        layout: &EditorLayout,
        frame: &EditorFrame,
        viewports: &EditorViewports,
        session: &SceneSession,
        event: PointerEvent,
    ) -> Option<RoutedInput> {
        if !frame.viewport_rect.has_point(event.position) {
            return None;
        }
        let local = event.position - frame.viewport_rect.position;
        let (axis, plane, view_plane, drag) = match layout.main_screen {
            MainScreen::View3D => {
                let axes = if viewports.transform_space == TransformSpace::Local {
                    [
                        viewports.gizmo_basis.get_column(0).normalized(),
                        viewports.gizmo_basis.get_column(1).normalized(),
                        viewports.gizmo_basis.get_column(2).normalized(),
                    ]
                } else {
                    [Vector3::RIGHT, Vector3::UP, Vector3::new(0.0, 0.0, 1.0)]
                };
                let hit = hit_gizmo_3d(
                    crate::gizmo::Gizmo3D {
                        camera: viewports.camera_3d,
                        viewport_size: frame.viewport_rect.size,
                        origin: viewports.gizmo_origin,
                        mode: viewports.transform_mode,
                        axes,
                        axis_length: GIZMO_AXIS_LENGTH,
                        kind: event.kind,
                    },
                    local,
                )?;
                let pivot_point = (viewports.pivot_mode == PivotMode::Custom)
                    .then_some(PivotPoint::Point3D(viewports.gizmo_origin));
                let drag = TransformDrag::begin_configured(
                    session,
                    frame.viewport_rect.size,
                    viewports.view_2d,
                    viewports.camera_3d,
                    TransformDragOptions {
                        axis: hit.axis,
                        plane: hit.plane,
                        view_plane: hit.view_plane,
                        mode: viewports.transform_mode,
                        space: viewports.transform_space,
                        snap: viewports.snap,
                        pivot: viewports.pivot_mode,
                        pivot_point,
                        fine: event.fine || viewports.fine,
                    },
                    local,
                )
                .ok()?;
                (hit.axis, hit.plane, hit.view_plane, drag)
            }
            MainScreen::View2D => {
                let axes = if viewports.transform_space == TransformSpace::Local {
                    let rotation = viewports.gizmo_rotation_2d;
                    [
                        Vector2::RIGHT.rotated(rotation),
                        Vector2::new(0.0, 1.0).rotated(rotation),
                    ]
                } else {
                    [Vector2::RIGHT, Vector2::new(0.0, 1.0)]
                };
                let hit = hit_gizmo_2d(
                    viewports.view_2d,
                    viewports.gizmo_origin_2d,
                    viewports.transform_mode,
                    axes,
                    local,
                    event.kind,
                )?;
                let pivot_point = (viewports.pivot_mode == PivotMode::Custom)
                    .then_some(PivotPoint::Point2D(viewports.gizmo_origin_2d));
                let drag = TransformDrag::begin_configured(
                    session,
                    frame.viewport_rect.size,
                    viewports.view_2d,
                    viewports.camera_3d,
                    TransformDragOptions {
                        axis: hit.axis,
                        plane: hit.plane,
                        view_plane: false,
                        mode: viewports.transform_mode,
                        space: viewports.transform_space,
                        snap: viewports.snap,
                        pivot: viewports.pivot_mode,
                        pivot_point,
                        fine: event.fine || viewports.fine,
                    },
                    local,
                )
                .ok()?;
                (hit.axis, hit.plane, false, drag)
            }
            MainScreen::Script | MainScreen::AssetLib => return None,
        };
        self.active = Some(ActiveDrag {
            pointer: event.id,
            kind: event.kind,
            owner: DragOwner::Gizmo {
                axis,
                plane,
                view_plane,
            },
            last: event.position,
            splitter: None,
        });
        self.transform_drag = Some(drag);
        Some(RoutedInput::GizmoStarted {
            pointer: event.id,
            axis,
            plane,
            view_plane,
        })
    }

    pub fn route_mobile(
        &mut self,
        layout: &mut EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        event: MobileInputEvent,
    ) -> RoutedInput {
        match event {
            MobileInputEvent::Touch(touch) => self.route_touch(layout, frame, viewports, touch),
            MobileInputEvent::Gesture(gesture) => {
                self.route_gesture(layout, frame, viewports, gesture)
            }
        }
    }

    /// Mobile input with a live scene. Touches go through the same box-select
    /// and transform path as the desktop pointer; gestures still drive the
    /// camera and cancel a marquee that a second finger interrupted.
    pub fn route_mobile_with_scene(
        &mut self,
        layout: &mut EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        session: &mut SceneSession,
        inspector: Option<&mut InspectorModel>,
        event: MobileInputEvent,
    ) -> RoutedInput {
        match event {
            MobileInputEvent::Touch(touch) => {
                let phase = match touch.phase {
                    TouchPhase::Down => PointerPhase::Down,
                    TouchPhase::Move => PointerPhase::Move,
                    TouchPhase::Up => PointerPhase::Up,
                    TouchPhase::Cancel => PointerPhase::Cancel,
                };
                self.route_pointer_with_scene(
                    layout,
                    frame,
                    viewports,
                    session,
                    inspector,
                    PointerEvent::touch(phase, touch.point.id, touch.point.position),
                )
            }
            MobileInputEvent::Gesture(gesture) => {
                self.route_gesture(layout, frame, viewports, gesture)
            }
        }
    }

    /// Cancels the active drag, e.g. when the activity pauses or the surface is
    /// lost. The caller gets the owner so it can restore a preview if needed.
    pub fn cancel_all(&mut self) -> Option<DragOwner> {
        if let Some(drag) = self.transform_drag.take() {
            drag.cancel();
        }
        self.pivot_drag = None;
        self.box_select = None;
        self.active.take().map(|active| active.owner)
    }

    fn pointer_down(
        &mut self,
        layout: &mut EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        event: PointerEvent,
    ) -> RoutedInput {
        if self.active.is_some() {
            return RoutedInput::Ignored;
        }

        if let Some(target) = toolbar_target(frame, event.position) {
            viewports.apply_toolbar_action(&target.id);
            self.active = Some(ActiveDrag {
                pointer: event.id,
                kind: event.kind,
                owner: DragOwner::Toolbar {
                    target: target.id.clone(),
                },
                last: event.position,
                splitter: None,
            });
            return RoutedInput::PressedToolbar {
                pointer: event.id,
                target: target.id.clone(),
            };
        }

        if let Some(target) = touch_bar_target(frame, event.position) {
            self.active = Some(ActiveDrag {
                pointer: event.id,
                kind: event.kind,
                owner: DragOwner::TouchBar {
                    target: target.id.clone(),
                },
                last: event.position,
                splitter: None,
            });
            return RoutedInput::PressedTouchBar {
                pointer: event.id,
                target: target.id.clone(),
            };
        }

        if let Some(dock) = layout.hit_splitter(to_point(event.position)) {
            let Some(splitter) = layout.begin_dock_resize(dock, to_point(event.position)) else {
                return RoutedInput::Ignored;
            };
            self.active = Some(ActiveDrag {
                pointer: event.id,
                kind: event.kind,
                owner: DragOwner::DockSplitter { dock },
                last: event.position,
                splitter: Some(splitter),
            });
            return RoutedInput::SplitterStarted {
                pointer: event.id,
                dock,
            };
        }

        if !frame.viewport_rect.has_point(event.position) {
            return RoutedInput::Ignored;
        }
        let local = event.position - frame.viewport_rect.position;

        if layout.main_screen == MainScreen::View3D {
            if let Some(hit) = hit_translate_gizmo(
                viewports.camera_3d,
                frame.viewport_rect.size,
                viewports.gizmo_origin,
                GIZMO_AXIS_LENGTH,
                local,
                event.kind,
            ) {
                self.active = Some(ActiveDrag {
                    pointer: event.id,
                    kind: event.kind,
                    owner: DragOwner::Gizmo {
                        axis: hit.axis,
                        plane: hit.plane,
                        view_plane: hit.view_plane,
                    },
                    last: event.position,
                    splitter: None,
                });
                return RoutedInput::GizmoStarted {
                    pointer: event.id,
                    axis: hit.axis,
                    plane: hit.plane,
                    view_plane: hit.view_plane,
                };
            }
        }

        if matches!(layout.main_screen, MainScreen::View2D | MainScreen::View3D) {
            self.active = Some(ActiveDrag {
                pointer: event.id,
                kind: event.kind,
                owner: DragOwner::Camera {
                    screen: layout.main_screen,
                },
                last: event.position,
                splitter: None,
            });
            return RoutedInput::CameraStarted {
                pointer: event.id,
                screen: layout.main_screen,
            };
        }

        RoutedInput::Ignored
    }

    fn pointer_move(
        &mut self,
        layout: &mut EditorLayout,
        viewports: &mut EditorViewports,
        event: PointerEvent,
    ) -> RoutedInput {
        let Some(active) = self.active.as_mut() else {
            return RoutedInput::Ignored;
        };
        if active.pointer != event.id || active.kind != event.kind {
            return RoutedInput::Ignored;
        }
        let delta = event.position - active.last;
        active.last = event.position;
        let owner = active.owner.clone();
        let splitter = active.splitter;
        match owner {
            DragOwner::Toolbar { .. }
            | DragOwner::TouchBar { .. }
            | DragOwner::Pivot
            | DragOwner::BoxSelect => RoutedInput::Ignored,
            DragOwner::DockSplitter { dock } => {
                let Some(splitter) = splitter else {
                    return RoutedInput::Ignored;
                };
                let changed = splitter.apply(layout, to_point(event.position));
                RoutedInput::SplitterMoved {
                    pointer: event.id,
                    dock,
                    changed,
                }
            }
            DragOwner::Gizmo {
                axis,
                plane,
                view_plane,
            } => RoutedInput::GizmoMoved {
                pointer: event.id,
                axis,
                plane,
                view_plane,
                delta,
            },
            DragOwner::Camera { screen } => {
                apply_camera_drag(viewports, screen, delta);
                RoutedInput::CameraMoved {
                    pointer: event.id,
                    screen,
                    delta,
                }
            }
        }
    }

    fn pointer_up(&mut self, event: PointerEvent) -> RoutedInput {
        let Some(active) = self.active.as_ref() else {
            return RoutedInput::Ignored;
        };
        if active.pointer != event.id || active.kind != event.kind {
            return RoutedInput::Ignored;
        }
        let active = self.active.take().expect("active drag checked");
        RoutedInput::Released {
            pointer: event.id,
            owner: active.owner,
        }
    }

    fn pointer_cancel(&mut self, event: PointerEvent) -> RoutedInput {
        let Some(active) = self.active.as_ref() else {
            return RoutedInput::Ignored;
        };
        if active.pointer != event.id || active.kind != event.kind {
            return RoutedInput::Ignored;
        }
        let active = self.active.take().expect("active drag checked");
        RoutedInput::Cancelled {
            pointer: event.id,
            owner: active.owner,
        }
    }

    fn route_touch(
        &mut self,
        layout: &mut EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        touch: TouchEvent,
    ) -> RoutedInput {
        let phase = match touch.phase {
            TouchPhase::Down => PointerPhase::Down,
            TouchPhase::Move => PointerPhase::Move,
            TouchPhase::Up => PointerPhase::Up,
            TouchPhase::Cancel => PointerPhase::Cancel,
        };
        self.route_pointer(
            layout,
            frame,
            viewports,
            PointerEvent::touch(phase, touch.point.id, touch.point.position),
        )
    }

    fn route_gesture(
        &mut self,
        layout: &EditorLayout,
        frame: &EditorFrame,
        viewports: &mut EditorViewports,
        gesture: GestureEvent,
    ) -> RoutedInput {
        let owner = self.active.as_ref().map(|active| active.owner.clone());
        match owner {
            Some(DragOwner::Camera { screen }) => {
                apply_gesture(viewports, screen, frame.viewport_rect, gesture);
                RoutedInput::GestureApplied { screen, gesture }
            }
            Some(DragOwner::BoxSelect) => {
                // A second finger turns the gesture into a pan or pinch. Drop
                // the marquee without changing the selection.
                self.box_select = None;
                self.active = None;
                viewports.marquee_2d = None;
                let screen = layout.main_screen;
                if matches!(screen, MainScreen::View2D | MainScreen::View3D) {
                    apply_gesture(viewports, screen, frame.viewport_rect, gesture);
                }
                RoutedInput::GestureApplied { screen, gesture }
            }
            Some(_) => RoutedInput::Ignored,
            None => {
                if touch_bar_target(frame, gesture_position(gesture)).is_some() {
                    return RoutedInput::Ignored;
                }
                if !frame.viewport_rect.has_point(gesture_position(gesture)) {
                    return RoutedInput::Ignored;
                }
                let screen = layout.main_screen;
                if !matches!(screen, MainScreen::View2D | MainScreen::View3D) {
                    return RoutedInput::Ignored;
                }
                apply_gesture(viewports, screen, frame.viewport_rect, gesture);
                RoutedInput::GestureApplied { screen, gesture }
            }
        }
    }
}

fn apply_box_selection(
    session: &mut SceneSession,
    viewports: &mut EditorViewports,
    box_select: BoxSelect,
) {
    let hits =
        selection_bounds::nodes_in_rect_2d(session, box_select.world_rect(viewports.view_2d));
    if box_select.toggle {
        for id in hits {
            if session.is_selected(id) {
                session.select_remove(id);
            } else {
                session.select_add(id);
            }
        }
    } else if box_select.additive {
        for id in hits {
            session.select_add(id);
        }
    } else {
        session.set_selection(hits);
    }
    viewports.sync_from_session(session);
}

fn toolbar_target(frame: &EditorFrame, position: Vector2) -> Option<&TouchTarget> {
    frame
        .hit_targets
        .iter()
        .find(|target| target.id.starts_with("toolbar:") && target.rect.has_point(position))
}

fn touch_bar_target(frame: &EditorFrame, position: Vector2) -> Option<&TouchTarget> {
    frame
        .hit_targets
        .iter()
        .find(|target| target.id.starts_with("touch-bar:") && target.rect.has_point(position))
}

fn to_point(position: Vector2) -> bodot_core::math::Vector2i {
    bodot_core::math::Vector2i::new(position.x.floor() as i32, position.y.floor() as i32)
}

fn apply_camera_drag(viewports: &mut EditorViewports, screen: MainScreen, delta: Vector2) {
    match screen {
        MainScreen::View2D => viewports.view_2d.pan_by_screen(delta),
        MainScreen::View3D => viewports.camera_3d.orbit(delta),
        MainScreen::Script | MainScreen::AssetLib => {}
    }
}

fn apply_gesture(
    viewports: &mut EditorViewports,
    screen: MainScreen,
    rect: Rect2,
    gesture: GestureEvent,
) {
    let local = |position: Vector2| position - rect.position;
    match screen {
        MainScreen::View2D => match gesture {
            GestureEvent::Pan { delta, .. } => viewports.view_2d.pan_by_screen(delta),
            GestureEvent::Pinch { center, scale } => {
                viewports.view_2d.zoom_at(scale, local(center));
            }
            GestureEvent::Tap { .. }
            | GestureEvent::DoubleTap { .. }
            | GestureEvent::LongPress { .. }
            | GestureEvent::Rotate { .. } => {}
        },
        MainScreen::View3D => match gesture {
            GestureEvent::Pan { delta, .. } => viewports.camera_3d.orbit(delta),
            GestureEvent::Pinch { scale, .. } => viewports.camera_3d.zoom(scale),
            GestureEvent::Rotate { radians, .. } => viewports.camera_3d.yaw += radians,
            GestureEvent::Tap { .. }
            | GestureEvent::DoubleTap { .. }
            | GestureEvent::LongPress { .. } => {}
        },
        MainScreen::Script | MainScreen::AssetLib => {}
    }
}

fn gesture_position(gesture: GestureEvent) -> Vector2 {
    match gesture {
        GestureEvent::Tap { position }
        | GestureEvent::DoubleTap { position }
        | GestureEvent::LongPress { position }
        | GestureEvent::Pan { position, .. } => position,
        GestureEvent::Pinch { center, .. } | GestureEvent::Rotate { center, .. } => center,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::Vector3;
    use bodot_platform::android::{DisplayCutout, DisplayMetrics, EdgeInsets, WindowInsets};

    use bodot_core::object::ObjectHandle;
    use bodot_core::variant::Variant;
    use bodot_servers::display::{TouchEvent, TouchPhase, TouchPoint};

    use crate::inspector::InspectorModel;
    use crate::scene_session::SceneSession;
    use crate::scene_tree_dock::SceneTreeDock;
    use crate::viewport_2d::Viewport2D;

    fn id(handle: &ObjectHandle) -> u64 {
        handle.lock().unwrap().get_instance_id().get_id()
    }

    fn scene_frame(
        layout: &EditorLayout,
        positions: &[Vector2],
    ) -> (EditorFrame, SceneSession, Vec<u64>) {
        bodot_scene::init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node2D", "Root").unwrap();
        let root = session.active_root().unwrap();
        let mut ids = Vec::new();
        for (index, position) in positions.iter().enumerate() {
            let node = session
                .add_child(id(&root), "Node2D", &format!("N{index}"))
                .unwrap();
            node.lock()
                .unwrap()
                .set("position", Variant::Vector2(*position));
            ids.push(id(&node));
        }
        let mut dock = SceneTreeDock::new();
        dock.rebuild(&session);
        let inspector = InspectorModel::inspect(&root).unwrap();
        let mut renderer = crate::editor_renderer::EditorRenderer::new();
        let frame = renderer.render(layout, &dock, Some(&inspector));
        (frame, session, ids)
    }

    fn frame(layout: &EditorLayout) -> EditorFrame {
        bodot_scene::init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node2D", "Root").unwrap();
        let mut dock = SceneTreeDock::new();
        dock.rebuild(&session);
        let root = session.active_root().unwrap();
        let inspector = InspectorModel::inspect(&root).unwrap();
        let mut renderer = crate::editor_renderer::EditorRenderer::new();
        renderer.render(layout, &dock, Some(&inspector))
    }

    #[test]
    fn splitter_drag_owns_the_pointer_and_never_orbits() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let frame = frame(&layout);
        let splitter = layout.splitter_rect(DockId::SceneTree).unwrap();
        let start = Vector2::new(splitter.position.x as f32 + 2.0, 100.0);
        let mut router = InputRouter::new();
        let mut viewports = EditorViewports::default();
        let yaw = viewports.camera_3d.yaw;
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::mouse(PointerPhase::Down, start),
            ),
            RoutedInput::SplitterStarted { .. }
        ));
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::mouse(PointerPhase::Move, start + Vector2::new(40.0, 0.0)),
            ),
            RoutedInput::SplitterMoved { changed: true, .. }
        ));
        assert_eq!(viewports.camera_3d.yaw, yaw);
        assert!(router.is_locked(MOUSE_POINTER_ID));
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::mouse(PointerPhase::Up, start + Vector2::new(40.0, 0.0)),
            ),
            RoutedInput::Released { .. }
        ));
        assert!(router.active_owner().is_none());
    }

    #[test]
    fn gizmo_drag_owns_its_pointer_id() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        layout.set_main_screen(MainScreen::View3D);
        let frame = frame(&layout);
        let mut router = InputRouter::new();
        let mut viewports = EditorViewports::default();
        viewports.set_viewport_size(frame.viewport_rect.size);
        let end = viewports
            .camera_3d
            .project(
                Vector3::new(GIZMO_AXIS_LENGTH, 0.0, 0.0),
                frame.viewport_rect.size,
            )
            .expect("x axis end");
        let start = frame.viewport_rect.position + end;
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::touch(PointerPhase::Down, 7, start),
            ),
            RoutedInput::GizmoStarted {
                axis: GizmoAxis::X,
                ..
            }
        ));
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::touch(PointerPhase::Down, 8, start + Vector2::new(80.0, 80.0)),
            ),
            RoutedInput::Ignored
        ));
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::touch(PointerPhase::Move, 8, start + Vector2::new(80.0, 80.0)),
            ),
            RoutedInput::Ignored
        ));
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::touch(PointerPhase::Move, 7, start + Vector2::new(10.0, 0.0)),
            ),
            RoutedInput::GizmoMoved {
                axis: GizmoAxis::X,
                ..
            }
        ));
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::touch(PointerPhase::Up, 7, start + Vector2::new(10.0, 0.0)),
            ),
            RoutedInput::Released { pointer: 7, .. }
        ));
    }

    #[test]
    fn cancel_releases_the_lock_cleanly() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let frame = frame(&layout);
        let splitter = layout.splitter_rect(DockId::SceneTree).unwrap();
        let start = Vector2::new(splitter.position.x as f32 + 2.0, 100.0);
        let mut router = InputRouter::new();
        let mut viewports = EditorViewports::default();
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::mouse(PointerPhase::Down, start),
            ),
            RoutedInput::SplitterStarted { .. }
        ));
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::mouse(PointerPhase::Cancel, start),
            ),
            RoutedInput::Cancelled { .. }
        ));
        assert!(router.active_owner().is_none());
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::mouse(PointerPhase::Move, start + Vector2::new(20.0, 0.0)),
            ),
            RoutedInput::Ignored
        ));
    }

    #[test]
    fn android_touch_bar_wins_over_the_camera() {
        let _guard = crate::test_serial();
        let metrics = DisplayMetrics::new(1080, 2400, 420);
        let insets = WindowInsets::new(
            EdgeInsets::new(0, 120, 0, 80),
            DisplayCutout::new(EdgeInsets::new(0, 120, 0, 0), Vec::new()),
        );
        let mut layout = EditorLayout::compact_android(metrics, insets, 1.0);
        let frame = frame(&layout);
        let button = frame
            .hit_targets
            .iter()
            .find(|target| target.id == "touch-bar:2D")
            .expect("2D touch button");
        assert!(button.respects(layout.min_touch_target));
        let mut router = InputRouter::new();
        let mut viewports = EditorViewports::default();
        assert!(matches!(
            router.route_pointer(
                &mut layout,
                &frame,
                &mut viewports,
                PointerEvent::touch(
                    PointerPhase::Down,
                    3,
                    button.rect.position + button.rect.size * 0.5,
                ),
            ),
            RoutedInput::PressedTouchBar { .. }
        ));
        let before = viewports.view_2d.view_offset;
        assert!(matches!(
            router.route_mobile(
                &mut layout,
                &frame,
                &mut viewports,
                MobileInputEvent::Gesture(GestureEvent::Pan {
                    position: button.rect.position + button.rect.size * 0.5,
                    delta: Vector2::new(50.0, 0.0),
                }),
            ),
            RoutedInput::Ignored
        ));
        assert_eq!(viewports.view_2d.view_offset, before);
    }
    #[test]
    fn box_selection_selects_intersecting_2d_nodes() {
        let _guard = crate::test_serial();
        let layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let (frame, mut session, ids) = scene_frame(
            &layout,
            &[
                Vector2::new(50.0, 50.0),
                Vector2::new(150.0, 50.0),
                Vector2::new(400.0, 400.0),
            ],
        );
        let mut viewports = EditorViewports {
            view_2d: Viewport2D::centered(frame.viewport_rect.size),
            ..Default::default()
        };
        viewports.sync_from_session(&session);
        let mut router = InputRouter::new();
        let start = frame.viewport_rect.position
            + viewports.view_2d.world_to_screen(Vector2::new(20.0, 20.0));
        let end = frame.viewport_rect.position
            + viewports.view_2d.world_to_screen(Vector2::new(200.0, 80.0));
        assert!(matches!(
            router.route_pointer_with_scene(
                &mut layout.clone(),
                &frame,
                &mut viewports,
                &mut session,
                None,
                PointerEvent::mouse(PointerPhase::Down, start),
            ),
            RoutedInput::BoxSelectStarted { .. }
        ));
        assert!(matches!(
            router.route_pointer_with_scene(
                &mut layout.clone(),
                &frame,
                &mut viewports,
                &mut session,
                None,
                PointerEvent::mouse(PointerPhase::Move, end),
            ),
            RoutedInput::BoxSelectMoved { .. }
        ));
        assert!(viewports.marquee_2d.is_some());
        let routed = router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Up, end),
        );
        let RoutedInput::BoxSelectReleased { selected, .. } = routed else {
            panic!("expected box selection release");
        };
        assert_eq!(selected, vec![ids[0], ids[1]]);
        assert!(viewports.marquee_2d.is_none());
    }

    #[test]
    fn box_selection_is_additive_toggleable_and_cancellable() {
        let _guard = crate::test_serial();
        let layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let (frame, mut session, ids) = scene_frame(
            &layout,
            &[Vector2::new(50.0, 50.0), Vector2::new(150.0, 50.0)],
        );
        let mut viewports = EditorViewports {
            view_2d: Viewport2D::centered(frame.viewport_rect.size),
            ..Default::default()
        };
        session.select_only(ids[0]);
        viewports.sync_from_session(&session);
        let mut router = InputRouter::new();
        let start = frame.viewport_rect.position
            + viewports.view_2d.world_to_screen(Vector2::new(120.0, 20.0));
        let end = frame.viewport_rect.position
            + viewports.view_2d.world_to_screen(Vector2::new(200.0, 80.0));
        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Down, start).with_additive(true),
        );
        let routed = router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Up, end).with_additive(true),
        );
        eprintln!(
            "additive routed={routed:?} selected={:?}",
            session.selected_ids()
        );
        assert_eq!(session.selected_ids(), vec![ids[0], ids[1]]);

        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Down, start).with_toggle(true),
        );
        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Up, end).with_toggle(true),
        );
        assert_eq!(session.selected_ids(), vec![ids[0]]);

        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Down, start),
        );
        assert!(matches!(
            router.route_pointer_with_scene(
                &mut layout.clone(),
                &frame,
                &mut viewports,
                &mut session,
                None,
                PointerEvent::mouse(PointerPhase::Cancel, end),
            ),
            RoutedInput::Cancelled { .. }
        ));
        assert_eq!(session.selected_ids(), vec![ids[0]]);
        assert!(viewports.marquee_2d.is_none());
    }

    #[test]
    fn two_finger_gesture_cancels_the_marquee() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let (frame, mut session, ids) = scene_frame(&layout, &[Vector2::new(50.0, 50.0)]);
        let mut viewports = EditorViewports {
            view_2d: Viewport2D::centered(frame.viewport_rect.size),
            ..Default::default()
        };
        session.select_only(ids[0]);
        viewports.sync_from_session(&session);
        let mut router = InputRouter::new();
        let start = frame.viewport_rect.position + frame.viewport_rect.size * 0.7;
        router.route_pointer_with_scene(
            &mut layout,
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Down, start),
        );
        assert!(router.box_select.is_some());
        assert!(matches!(
            router.route_mobile(
                &mut layout,
                &frame,
                &mut viewports,
                MobileInputEvent::Gesture(GestureEvent::Pinch {
                    center: start,
                    scale: 1.5,
                }),
            ),
            RoutedInput::GestureApplied { .. }
        ));
        assert!(router.box_select.is_none());
        assert!(viewports.marquee_2d.is_none());
        assert_eq!(session.selected_ids(), vec![ids[0]]);
    }
    #[test]
    fn custom_pivot_handle_drags_and_cancels_without_scene_history() {
        let _guard = crate::test_serial();
        let layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let (frame, mut session, ids) = scene_frame(&layout, &[Vector2::new(50.0, 50.0)]);
        let mut viewports = EditorViewports {
            view_2d: Viewport2D::centered(frame.viewport_rect.size),
            ..Default::default()
        };
        session.select_only(ids[0]);
        viewports.sync_from_session(&session);
        viewports.pivot_mode = PivotMode::Custom;
        viewports.pivot_override_2d = Some(Vector2::new(50.0, 50.0));
        viewports.sync_from_session(&session);
        let history = session.active_history().unwrap();
        let actions = session.undo_manager_mut().action_count(history);
        let start = frame.viewport_rect.position
            + viewports.view_2d.world_to_screen(Vector2::new(50.0, 50.0));
        let moved = start + Vector2::new(30.0, 20.0);
        let mut router = InputRouter::new();
        assert!(matches!(
            router.route_pointer_with_scene(
                &mut layout.clone(),
                &frame,
                &mut viewports,
                &mut session,
                None,
                PointerEvent::mouse(PointerPhase::Down, start),
            ),
            RoutedInput::PivotStarted { .. }
        ));
        assert!(matches!(
            router.route_pointer_with_scene(
                &mut layout.clone(),
                &frame,
                &mut viewports,
                &mut session,
                None,
                PointerEvent::mouse(PointerPhase::Move, moved),
            ),
            RoutedInput::PivotMoved { .. }
        ));
        let expected = Vector2::new(80.0, 70.0);
        assert!((viewports.gizmo_origin_2d - expected).length() < 1e-4);
        assert_eq!(viewports.pivot_override_2d, Some(expected));
        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Up, moved),
        );
        assert_eq!(session.undo_manager_mut().action_count(history), actions);

        let before = viewports.pivot_override_2d;
        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Down, start + Vector2::new(30.0, 20.0)),
        );
        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Move, start + Vector2::new(60.0, 40.0)),
        );
        router.route_pointer_with_scene(
            &mut layout.clone(),
            &frame,
            &mut viewports,
            &mut session,
            None,
            PointerEvent::mouse(PointerPhase::Cancel, start + Vector2::new(60.0, 40.0)),
        );
        assert_eq!(viewports.pivot_override_2d, before);
        assert_eq!(session.undo_manager_mut().action_count(history), actions);
    }
    #[test]
    fn touch_marquee_uses_the_scene_selection_path() {
        let _guard = crate::test_serial();
        let mut layout =
            EditorLayout::desktop(bodot_core::math::Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let (frame, mut session, ids) = scene_frame(&layout, &[Vector2::new(50.0, 50.0)]);
        let mut viewports = EditorViewports {
            view_2d: Viewport2D::centered(frame.viewport_rect.size),
            ..Default::default()
        };
        viewports.sync_from_session(&session);
        let mut router = InputRouter::new();
        let start = frame.viewport_rect.position
            + viewports.view_2d.world_to_screen(Vector2::new(20.0, 20.0));
        let end = frame.viewport_rect.position
            + viewports
                .view_2d
                .world_to_screen(Vector2::new(100.0, 100.0));
        let touch = |phase, position| {
            MobileInputEvent::Touch(TouchEvent {
                phase,
                point: TouchPoint {
                    id: 7,
                    position,
                    pressure: 1.0,
                    tilt: Vector2::ZERO,
                    orientation: 0.0,
                    stylus: false,
                },
            })
        };
        assert!(matches!(
            router.route_mobile_with_scene(
                &mut layout,
                &frame,
                &mut viewports,
                &mut session,
                None,
                touch(TouchPhase::Down, start),
            ),
            RoutedInput::BoxSelectStarted { .. }
        ));
        assert!(matches!(
            router.route_mobile_with_scene(
                &mut layout,
                &frame,
                &mut viewports,
                &mut session,
                None,
                touch(TouchPhase::Move, end),
            ),
            RoutedInput::BoxSelectMoved { .. }
        ));
        assert!(matches!(
            router.route_mobile_with_scene(
                &mut layout,
                &frame,
                &mut viewports,
                &mut session,
                None,
                touch(TouchPhase::Up, end),
            ),
            RoutedInput::BoxSelectReleased { .. }
        ));
        assert_eq!(session.selected_ids(), vec![ids[0]]);
    }
}
