//! `editor_layout.cfg` persistence.
//!
//! Upstream reference: `editor/editor_node.cpp` (`_save_editor_layout` and
//! `_load_editor_layout`) and `editor/docks/editor_dock_manager.cpp`. Godot
//! stores dock visibility, collapsed state and split offsets in the editor
//! settings directory. Bodot keeps the same information in `ConfigFile` and
//! re-applies it through [`EditorLayout`], so a stale or hostile file cannot
//! squeeze the viewport below its minimum.

use bodot_core::error::Result;
use bodot_core::io::config_file::ConfigFile;
use bodot_core::string::GString;
use bodot_core::variant::Variant;

use crate::layout::{DockId, EditorLayout, LayoutPreset, MainScreen};

pub const EDITOR_LAYOUT_CONFIG: &str = "editor_layout.cfg";

const EDITOR_SECTION: &str = "editor";
const ALL_DOCKS: [DockId; 6] = [
    DockId::SceneTree,
    DockId::Node,
    DockId::Inspector,
    DockId::History,
    DockId::FileSystem,
    DockId::Debugger,
];

pub fn save_layout(layout: &EditorLayout, path: &str) -> Result<()> {
    let mut config = ConfigFile::new();
    config.set_value(
        Some(EDITOR_SECTION.to_string()),
        "preset",
        Variant::Int(match layout.preset {
            LayoutPreset::Desktop => 0,
            LayoutPreset::CompactTouch => 1,
        }),
    );
    config.set_value(
        Some(EDITOR_SECTION.to_string()),
        "main_screen",
        Variant::String(GString::from_utf8(layout.main_screen.as_str())),
    );
    for id in ALL_DOCKS {
        let Some(dock) = layout.dock(id) else {
            continue;
        };
        let section = dock_section(id);
        config.set_value(
            Some(section.clone()),
            "visible",
            Variant::Bool(dock.visible),
        );
        config.set_value(
            Some(section.clone()),
            "collapsed",
            Variant::Bool(dock.collapsed),
        );
        config.set_value(
            Some(section.clone()),
            "extent",
            Variant::Int(dock.extent as i64),
        );
        config.set_value(
            Some(section),
            "ratio",
            Variant::Float(layout.dock_ratio(id).unwrap_or(0.0) as f64),
        );
    }
    config.save(path)
}

/// Loads a saved layout into an existing layout, keeping the current window
/// and safe-area geometry. Dock extents and ratios pass through the same
/// clamping used by interactive resizing.
pub fn load_layout(layout: &mut EditorLayout, path: &str) -> Result<()> {
    let config = ConfigFile::load(path)?;
    if let Some(preset) = config
        .get_value(Some(EDITOR_SECTION), "preset")
        .and_then(as_int)
    {
        layout.preset = if preset == 1 {
            LayoutPreset::CompactTouch
        } else {
            LayoutPreset::Desktop
        };
    }
    if let Some(screen) = config
        .get_value(Some(EDITOR_SECTION), "main_screen")
        .and_then(as_string)
        .and_then(|name| MainScreen::from_name(&name))
    {
        layout.main_screen = screen;
    }

    for id in ALL_DOCKS {
        let section = dock_section(id);
        if !config.has_section(&section) {
            continue;
        }
        if let Some(visible) = config
            .get_value(Some(&section), "visible")
            .and_then(as_bool)
        {
            layout.set_dock_visible(id, visible);
        }
        if let Some(collapsed) = config
            .get_value(Some(&section), "collapsed")
            .and_then(as_bool)
        {
            layout.set_dock_collapsed(id, collapsed);
        }
        if let Some(ratio) = config
            .get_value(Some(&section), "ratio")
            .and_then(as_float)
            .filter(|ratio| ratio.is_finite())
        {
            layout.set_dock_ratio(id, ratio as f32);
        } else if let Some(extent) = config.get_value(Some(&section), "extent").and_then(as_int) {
            layout.resize_dock(id, extent.clamp(i32::MIN as i64, i32::MAX as i64) as i32);
        }
    }
    Ok(())
}

fn dock_section(id: DockId) -> String {
    format!("dock:{}", id.as_str())
}

fn as_bool(value: Variant) -> Option<bool> {
    match value {
        Variant::Bool(value) => Some(value),
        _ => None,
    }
}

fn as_int(value: Variant) -> Option<i64> {
    match value {
        Variant::Int(value) => Some(value),
        Variant::Float(value) if value.is_finite() => Some(value as i64),
        _ => None,
    }
}

fn as_float(value: Variant) -> Option<f64> {
    match value {
        Variant::Float(value) => Some(value),
        Variant::Int(value) => Some(value as f64),
        _ => None,
    }
}

fn as_string(value: Variant) -> Option<String> {
    match value {
        Variant::String(value) => Some(value.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::Rect2i;

    fn temp_path(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!("bodot-layout-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(EDITOR_LAYOUT_CONFIG)
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn layout_round_trips_extents_visibility_and_screen() {
        let path = temp_path("round-trip");
        let mut layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        layout.resize_dock(DockId::SceneTree, 360);
        layout.set_dock_ratio(DockId::Inspector, 0.31);
        layout.set_dock_visible(DockId::Node, true);
        layout.set_dock_collapsed(DockId::Node, true);
        layout.set_main_screen(MainScreen::View3D);
        save_layout(&layout, &path).unwrap();

        let mut loaded = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        load_layout(&mut loaded, &path).unwrap();
        assert_eq!(loaded.main_screen, MainScreen::View3D);
        for id in ALL_DOCKS {
            let before = layout.dock(id).unwrap();
            let after = loaded.dock(id).unwrap();
            assert_eq!(after.visible, before.visible, "{}", id.as_str());
            assert_eq!(after.collapsed, before.collapsed, "{}", id.as_str());
            assert_eq!(after.extent, before.extent, "{}", id.as_str());
        }
        assert_eq!(loaded.viewport_rect(), layout.viewport_rect());
    }

    #[test]
    fn reload_clamps_out_of_bounds_values() {
        let path = temp_path("clamp");
        std::fs::write(
            &path,
            "[editor]\npreset=0\nmain_screen=\"2D\"\n\
             [dock:scene_tree]\nvisible=true\ncollapsed=false\nextent=999999\nratio=999.0\n\
             [dock:inspector]\nvisible=true\ncollapsed=false\nextent=999999\nratio=999.0\n\
             [dock:file_system]\nvisible=true\ncollapsed=false\nextent=999999\nratio=999.0\n",
        )
        .unwrap();
        let mut layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        load_layout(&mut layout, &path).unwrap();
        let minimum = layout.minimum_viewport_size();
        let viewport = layout.viewport_rect();
        assert!(viewport.size.x >= minimum.x);
        assert!(viewport.size.y >= minimum.y);
        for id in [DockId::SceneTree, DockId::Inspector, DockId::FileSystem] {
            let dock = layout.dock(id).unwrap();
            let limits = layout.dock_limits(id).unwrap();
            assert!(dock.extent >= limits.min_extent);
            assert!(dock.extent <= limits.max_extent);
        }
    }

    #[test]
    fn missing_or_invalid_fields_keep_the_current_layout() {
        let path = temp_path("invalid");
        std::fs::write(
            &path,
            "[dock:scene_tree]\nvisible=\"yes\"\nratio=\"wide\"\n",
        )
        .unwrap();
        let mut layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let before = layout.clone();
        load_layout(&mut layout, &path).unwrap();
        assert_eq!(layout, before);
    }
}
