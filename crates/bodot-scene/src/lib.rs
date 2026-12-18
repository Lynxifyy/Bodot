//! Bodot `scene` layer: nodes, packed scenes, the scene tree and terrain streaming.

pub mod camera_2d;
pub mod canvas_item;
pub mod canvas_renderer;
pub mod containers;
pub mod control;
pub mod node;
pub mod node_3d;
pub mod packed_scene;
pub mod scene_state;
pub mod scene_tree;
pub mod sprite_2d;
pub mod terrain;

pub use node_3d::Node3DState;
pub use node::{
    init_node_classes, make_node, remove_child_handle, set_in_tree, set_scene_owner, Node2DState,
    NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE, NOTIFICATION_PHYSICS_PROCESS,
    NOTIFICATION_PROCESS, NOTIFICATION_READY,
};
pub use packed_scene::{
    build_from_document, init_scene_classes, instantiate_text, load_scene, pack_tree,
    pack_tree_to_text, save_scene, PackedSceneState,
};
pub use scene_tree::{
    change_scene, create_scene_tree, exit_code, init_scene_tree_classes, should_quit, tick,
    SceneTreeState, ViewportState, PROCESS_MODE_ALWAYS, PROCESS_MODE_DISABLED,
    PROCESS_MODE_INHERIT, PROCESS_MODE_PAUSABLE, PROCESS_MODE_WHEN_PAUSED,
};
/// Serializes tests that touch the process-global project directory.
#[cfg(test)]
pub(crate) fn test_serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub use terrain::{ChunkCoord, ChunkState, TerrainChunk, TerrainConfig, TerrainStats, TerrainStreamer};
