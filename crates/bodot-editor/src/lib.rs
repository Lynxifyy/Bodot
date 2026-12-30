//! Bodot editor layer: project management, scene sessions, multi-selection,
//! undo/redo, the inspector model, the scene-tree dock, editor layout and the
//! `EditorInterface` surface, with shaped editor text, 2D/3D camera helpers and
//! gizmo hit testing built on typed state rather than a widget framework.
//!
//! Upstream reference: `editor/project_manager/`, `editor/editor_data.*`,
//! `editor/editor_undo_redo_manager.*`, `editor/docks/scene_tree_dock.*`,
//! `editor/inspector/editor_inspector.*` and `editor/editor_interface.*`.
//! The shell renders through the shared A3 canvas command buffer. The script
//! editor and isolated playback are typed models; the plugin UI remains absent.

pub mod box_select;
pub mod editor_interface;
pub mod editor_renderer;
pub mod editor_selection;
pub mod editor_text;
pub mod gizmo;
pub mod input_router;
pub mod inspector;
pub mod layout;
pub mod layout_config;
pub mod pivot_drag;
pub mod play_session;
pub mod project_manager;
pub mod scene_session;
pub mod scene_tree_dock;
pub mod script_editor;
pub mod selection_bounds;
pub mod selection_history;
pub mod transform_drag;
pub mod undo_redo;
pub mod viewport_2d;
pub mod viewport_3d;
pub mod viewport_render;
pub mod viewports;

pub use box_select::BoxSelect;
pub use editor_interface::{init_editor_classes, EditorInterface};
pub use editor_renderer::{EditorFrame, EditorRenderer, TouchTarget};
pub use editor_selection::EditorSelection;
pub use editor_text::{TextGlyph, TextRun};
pub use gizmo::{
    hit_gizmo_2d, hit_gizmo_3d, hit_translate_gizmo, Gizmo3D, GizmoAxis, GizmoHit, PivotMode,
    PlaneAxis, PointerKind, TransformMode, TransformSnap, TransformSpace,
};
pub use input_router::{
    DragOwner, InputRouter, PointerButton, PointerEvent, PointerPhase, RoutedInput,
    MOUSE_POINTER_ID,
};
pub use inspector::{
    FloatRange, InspectorEdit, InspectorEditOutcome, InspectorEvent, InspectorModel, InspectorRow,
    InspectorSection, IntRange,
};
pub use layout::{
    DockId, DockLimits, DockResize, DockSide, DockSpec, EditorLayout, LayoutPreset, MainScreen,
};
pub use layout_config::{load_layout, save_layout, EDITOR_LAYOUT_CONFIG};
pub use pivot_drag::PivotDrag;
pub use play_session::PlaySession;
pub use project_manager::{ProjectEntry, ProjectManager, ProjectMetadata};
pub use scene_session::{OpenScene, SceneId, SceneSession};
pub use scene_tree_dock::{SceneTreeDock, SceneTreeRow};
pub use script_editor::{
    ScriptDiagnostic, ScriptDiagnosticSeverity, ScriptEditor, ScriptTab,
};
pub use selection_bounds::{
    bounds_2d, bounds_3d, center_2d, center_3d, node_at_2d, node_rects_2d, nodes_in_rect_2d,
};
pub use selection_history::EditorSelectionHistory;
pub use transform_drag::{TransformDrag, TransformDragOptions};
pub use undo_redo::{EditorCommand, EditorUndoRedoManager, HistoryId};
pub use viewport_2d::Viewport2D;
pub use viewport_3d::OrbitCamera;
pub use viewports::EditorViewports;

/// Editor operations report a human-readable failure; the UI turns it into a
/// dialog or status line instead of aborting the process.
pub type EditorResult<T> = std::result::Result<T, String>;

/// Serializes tests that touch the process-global resource cache or project
/// directory.
#[cfg(test)]
pub(crate) fn test_serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
