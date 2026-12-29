//! Bodot editor layer: project management, scene sessions, undo/redo, the
//! inspector model, editor layout and the `EditorInterface` surface.
//!
//! Upstream reference: `editor/project_manager/`, `editor/editor_data.*`,
//! `editor/editor_undo_redo_manager.*`, `editor/docks/scene_tree_dock.*`,
//! `editor/inspector/editor_inspector.*` and `editor/editor_interface.*`.
//! Visual widgets, gizmos and the script editor are not rendered here yet;
//! their state models are deliberately absent rather than fake no-ops.

pub mod editor_interface;
pub mod inspector;
pub mod layout;
pub mod project_manager;
pub mod scene_session;
pub mod undo_redo;

pub use editor_interface::{init_editor_classes, EditorInterface};
pub use inspector::{InspectorModel, InspectorRow, InspectorSection};
pub use layout::{DockSide, DockSpec, EditorLayout, LayoutPreset, MainScreen};
pub use project_manager::{ProjectEntry, ProjectManager, ProjectMetadata};
pub use scene_session::{OpenScene, SceneId, SceneSession};
pub use undo_redo::{EditorCommand, EditorUndoRedoManager, HistoryId};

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
