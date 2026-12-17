//! Bodot `scene` layer: nodes, packed scenes and terrain streaming.

pub mod node;
pub mod packed_scene;
pub mod terrain;

pub use node::{
    init_node_classes, make_node, set_scene_owner, Node2DState, NOTIFICATION_ENTER_TREE,
    NOTIFICATION_EXIT_TREE, NOTIFICATION_PHYSICS_PROCESS, NOTIFICATION_PROCESS,
    NOTIFICATION_READY,
};
pub use packed_scene::{
    build_from_document, init_scene_classes, instantiate_text, load_scene, pack_tree,
    pack_tree_to_text, save_scene, PackedSceneState,
};
pub use terrain::{ChunkCoord, ChunkState, TerrainChunk, TerrainConfig, TerrainStats, TerrainStreamer};
