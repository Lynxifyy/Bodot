//! Bodot `scene` layer: nodes, packed scenes, the scene tree and terrain streaming.

pub mod audio;
pub mod audio_server;
pub mod button;
pub mod camera_2d;
pub mod camera_3d;
pub mod canvas_item;
pub mod canvas_renderer;
pub mod containers;
pub mod control;
pub mod curve;
pub mod curve_2d;
pub mod curve_3d;
pub mod environment;
pub mod gi_probes;
pub mod gradient;
pub mod gradient_texture;
pub mod grid_map;
pub mod gui_text;
pub mod label;
pub mod light_3d;
pub mod line_edit;
pub mod link_button;
pub mod mesh_3d;
pub mod mesh_library;
pub mod misc_classes;
pub mod multimesh;
pub mod particles_3d;
pub mod primitive_mesh;
pub mod props;
pub mod range;
pub mod ray_cast_3d;
pub mod rich_text_label;
pub mod shape_cast_3d;
pub mod slider;
pub mod soft_body_3d;
pub mod sprite_3d;
pub mod surface_tool;
pub mod text_edit;
pub mod visual_instance_3d;
/// Reads an optional float argument; `Nil` (a padded default) means absent.
pub(crate) fn arg_f(args: &[bodot_core::variant::Variant], index: usize, default: f64) -> f64 {
    match args.get(index) {
        Some(bodot_core::variant::Variant::Nil) | None => default,
        Some(value) => value.as_float(),
    }
}

/// Reads an optional bool argument; `Nil` means absent.
pub(crate) fn arg_b(args: &[bodot_core::variant::Variant], index: usize, default: bool) -> bool {
    match args.get(index) {
        Some(bodot_core::variant::Variant::Nil) | None => default,
        Some(value) => value.as_bool(),
    }
}

/// Reads an optional int argument; `Nil` means absent.
pub(crate) fn arg_i(args: &[bodot_core::variant::Variant], index: usize, default: i64) -> i64 {
    match args.get(index) {
        Some(bodot_core::variant::Variant::Nil) | None => default,
        Some(value) => value.as_int(),
    }
}

pub mod animation;
pub mod animation_player;
pub mod bag_classes;
pub mod global_scope_class;
pub mod joints_3d;
pub mod math_classes;
pub mod navigation;
pub mod navigation_server;
pub mod node;
pub mod node_3d;
pub mod node_path_class;
pub mod packed_scene;
pub mod physics_2d_nodes;
pub mod physics_3d_motion;
pub mod physics_3d_nodes;
mod project_settings_props;
pub mod scene_state;
pub mod scene_tree;
pub mod shape_2d;
pub mod shape_3d;
pub mod singletons;
pub mod sprite_2d;
pub mod string_class;
pub mod string_name_class;
pub mod terrain;
pub mod tween;

pub use node::{
    init_node_classes, make_node, remove_child_handle, set_in_tree, set_scene_owner, Node2DState,
    NOTIFICATION_ENTER_TREE, NOTIFICATION_EXIT_TREE, NOTIFICATION_PHYSICS_PROCESS,
    NOTIFICATION_PROCESS, NOTIFICATION_READY,
};
pub use node_3d::Node3DState;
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

pub use animation::init_animation_classes;
pub use animation_player::init_animation_player_classes;
pub use audio::init_audio_classes;
pub use audio_server::init_audio_server_classes;
pub use bag_classes::init_bag_classes;
pub use camera_3d::init_camera_3d_classes;
pub use curve::init_curve_classes;
pub use environment::init_environment_classes;
pub use gi_probes::init_gi_classes;
pub use grid_map::init_grid_map_class;
pub use joints_3d::init_joint_3d_classes;
pub use light_3d::init_light_3d_classes;
pub use mesh_3d::init_mesh_3d_classes;
pub use mesh_library::init_mesh_library_class;
pub use misc_classes::init_misc_classes;
pub use multimesh::init_multimesh_classes;
pub use navigation::init_navigation_classes;
pub use navigation_server::init_navigation_server_classes;
pub use particles_3d::init_particles_3d_classes;
pub use physics_2d_nodes::init_physics_2d_node_classes;
pub use physics_3d_motion::init_physics_3d_motion_classes;
pub use physics_3d_nodes::init_physics_3d_node_classes;
pub use primitive_mesh::init_primitive_mesh_classes;
pub use ray_cast_3d::init_ray_cast_classes;
pub use shape_2d::init_shape_2d_classes;
pub use shape_3d::init_shape_3d_classes;
pub use shape_cast_3d::init_shape_cast_class;
pub use soft_body_3d::init_soft_body_3d_classes;
pub use sprite_3d::init_sprite_3d_classes;
pub use surface_tool::init_surface_tool_classes;
pub use terrain::{
    ChunkCoord, ChunkState, TerrainChunk, TerrainConfig, TerrainStats, TerrainStreamer,
};
pub use tween::init_tween_classes;
pub use visual_instance_3d::init_visual_instance_3d_classes;
