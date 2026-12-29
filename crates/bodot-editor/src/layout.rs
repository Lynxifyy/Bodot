//! Editor layout and touch ergonomics.
//!
//! Upstream reference: `editor/editor_node.cpp` (main screen, dock and bottom
//! panel construction) and `editor/themes/editor_scale.cpp`. Desktop docks are
//! measured in scaled logical pixels; the compact Android preset uses the
//! platform's safe-area/IME viewport and enforces a 48 dp touch target.

use bodot_core::math::Rect2i;
use bodot_platform::android::{DisplayMetrics, WindowInsets};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainScreen {
    View2D,
    View3D,
    Script,
    AssetLib,
}

impl MainScreen {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::View2D => "2D",
            Self::View3D => "3D",
            Self::Script => "Script",
            Self::AssetLib => "AssetLib",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "2D" => Some(Self::View2D),
            "3D" => Some(Self::View3D),
            "Script" => Some(Self::Script),
            "AssetLib" => Some(Self::AssetLib),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutPreset {
    Desktop,
    CompactTouch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockSide {
    Left,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockId {
    SceneTree,
    FileSystem,
    Inspector,
    Node,
    History,
    AssetLib,
    Debugger,
}

impl DockId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SceneTree => "scene_tree",
            Self::FileSystem => "file_system",
            Self::Inspector => "inspector",
            Self::Node => "node",
            Self::History => "history",
            Self::AssetLib => "asset_lib",
            Self::Debugger => "debugger",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockSpec {
    pub id: DockId,
    pub title: &'static str,
    pub side: DockSide,
    /// Width for side docks, height for the bottom panel, in scaled pixels.
    pub extent: i32,
    pub visible: bool,
    pub collapsed: bool,
    pub min_touch_target: i32,
}

/// The editor shell's geometry. `safe_area` is the window on desktop and the
/// platform usable rect (bars, cutout and IME removed) on Android.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorLayout {
    pub preset: LayoutPreset,
    pub main_screen: MainScreen,
    pub safe_area: Rect2i,
    pub scale: f32,
    pub min_touch_target: i32,
    docks: Vec<DockSpec>,
}

impl EditorLayout {
    pub fn desktop(window: Rect2i, scale: f32) -> Self {
        let scale = scale.max(0.5);
        let min_touch_target = (24.0 * scale).round() as i32;
        let dock = |id, title, side, extent, visible| DockSpec {
            id,
            title,
            side,
            extent: (extent as f32 * scale).round() as i32,
            visible,
            collapsed: false,
            min_touch_target,
        };
        Self {
            preset: LayoutPreset::Desktop,
            main_screen: MainScreen::View2D,
            safe_area: window,
            scale,
            min_touch_target,
            docks: vec![
                dock(DockId::SceneTree, "Scene", DockSide::Left, 280, true),
                dock(DockId::Node, "Node", DockSide::Left, 280, false),
                dock(DockId::Inspector, "Inspector", DockSide::Right, 300, true),
                dock(DockId::History, "History", DockSide::Right, 300, false),
                dock(
                    DockId::FileSystem,
                    "FileSystem",
                    DockSide::Bottom,
                    260,
                    true,
                ),
                dock(DockId::Debugger, "Debugger", DockSide::Bottom, 260, false),
            ],
        }
    }

    /// Compact Android preset: side docks start collapsed so the viewport wins
    /// on a phone, and every dock is at least 48 dp tall/wide.
    pub fn compact_android(metrics: DisplayMetrics, insets: WindowInsets, ui_scale: f32) -> Self {
        let viewport = metrics.viewport(insets);
        let scale = (viewport.scale as f32 * ui_scale).max(0.5);
        let min_touch_target = (48.0 * scale).round() as i32;
        let side_extent = ((viewport.safe_area.size.x as f32) * 0.72)
            .round()
            .clamp(220.0 * scale, 360.0 * scale)
            .min((viewport.safe_area.size.x / 2) as f32) as i32;
        let bottom_extent = ((viewport.safe_area.size.y as f32) * 0.28)
            .round()
            .clamp(140.0 * scale, 260.0 * scale) as i32;
        let dock = |id, title, side, extent, visible, collapsed| DockSpec {
            id,
            title,
            side,
            extent,
            visible,
            collapsed,
            min_touch_target,
        };
        Self {
            preset: LayoutPreset::CompactTouch,
            main_screen: MainScreen::View2D,
            safe_area: viewport.usable_rect,
            scale,
            min_touch_target,
            docks: vec![
                dock(
                    DockId::SceneTree,
                    "Scene",
                    DockSide::Left,
                    side_extent,
                    true,
                    true,
                ),
                dock(
                    DockId::Node,
                    "Node",
                    DockSide::Left,
                    side_extent,
                    false,
                    true,
                ),
                dock(
                    DockId::Inspector,
                    "Inspector",
                    DockSide::Right,
                    side_extent,
                    true,
                    true,
                ),
                dock(
                    DockId::History,
                    "History",
                    DockSide::Right,
                    side_extent,
                    false,
                    true,
                ),
                dock(
                    DockId::FileSystem,
                    "FileSystem",
                    DockSide::Bottom,
                    bottom_extent,
                    true,
                    false,
                ),
                dock(
                    DockId::Debugger,
                    "Debugger",
                    DockSide::Bottom,
                    bottom_extent,
                    false,
                    true,
                ),
            ],
        }
    }

    pub fn docks(&self) -> &[DockSpec] {
        &self.docks
    }

    pub fn dock(&self, id: DockId) -> Option<&DockSpec> {
        self.docks.iter().find(|dock| dock.id == id)
    }

    pub fn set_main_screen(&mut self, screen: MainScreen) {
        self.main_screen = screen;
    }

    pub fn set_dock_visible(&mut self, id: DockId, visible: bool) -> bool {
        let Some(dock) = self.docks.iter_mut().find(|dock| dock.id == id) else {
            return false;
        };
        dock.visible = visible;
        true
    }

    pub fn set_dock_collapsed(&mut self, id: DockId, collapsed: bool) -> bool {
        let Some(dock) = self.docks.iter_mut().find(|dock| dock.id == id) else {
            return false;
        };
        dock.collapsed = collapsed;
        true
    }

    /// Cycles a dock: hidden -> visible, collapsed -> expanded, expanded ->
    /// hidden. This is the behaviour a single touch target needs.
    pub fn toggle_dock(&mut self, id: DockId) -> bool {
        let Some(dock) = self.docks.iter_mut().find(|dock| dock.id == id) else {
            return false;
        };
        if !dock.visible {
            dock.visible = true;
            dock.collapsed = false;
        } else if dock.collapsed {
            dock.collapsed = false;
        } else {
            dock.visible = false;
        }
        true
    }

    /// The main viewport after visible, expanded docks take their space. Always
    /// contained by `safe_area`.
    pub fn viewport_rect(&self) -> Rect2i {
        let mut left = 0;
        let mut right = 0;
        let mut bottom = 0;
        for dock in &self.docks {
            if !dock.visible || dock.collapsed {
                continue;
            }
            match dock.side {
                DockSide::Left => left += dock.extent,
                DockSide::Right => right += dock.extent,
                DockSide::Bottom => bottom += dock.extent,
            }
        }
        let width = (self.safe_area.size.x - left - right).max(0);
        let height = (self.safe_area.size.y - bottom).max(0);
        Rect2i::from_xywh(
            self.safe_area.position.x + left.min(self.safe_area.size.x),
            self.safe_area.position.y,
            width,
            height,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_platform::android::{DisplayCutout, EdgeInsets};

    #[test]
    fn desktop_docks_leave_a_stable_viewport() {
        let window = Rect2i::from_xywh(0, 0, 1920, 1080);
        let layout = EditorLayout::desktop(window, 1.0);
        assert_eq!(layout.main_screen, MainScreen::View2D);
        assert_eq!(layout.min_touch_target, 24);
        let viewport = layout.viewport_rect();
        assert_eq!(viewport.position.x, 280);
        assert_eq!(viewport.size.x, 1920 - 280 - 300);
        assert_eq!(viewport.size.y, 1080 - 260);
        assert!(layout
            .docks()
            .iter()
            .all(|dock| dock.min_touch_target == layout.min_touch_target));
    }

    #[test]
    fn compact_android_respects_safe_area_and_touch_targets() {
        let metrics = DisplayMetrics::new(1080, 2400, 420);
        let insets = WindowInsets::new(
            EdgeInsets::new(0, 120, 0, 80),
            DisplayCutout::new(EdgeInsets::new(0, 120, 0, 0), Vec::new()),
        );
        let expected = metrics.viewport(insets.clone());
        let layout = EditorLayout::compact_android(metrics, insets, 1.0);
        assert_eq!(layout.preset, LayoutPreset::CompactTouch);
        assert_eq!(layout.safe_area, expected.usable_rect);
        let minimum = (48.0 * expected.scale as f32).round() as i32;
        assert!(layout.min_touch_target >= minimum);
        assert!(layout.dock(DockId::SceneTree).unwrap().collapsed);
        assert!(layout.dock(DockId::Inspector).unwrap().collapsed);
        assert!(layout.dock(DockId::FileSystem).unwrap().visible);
        let viewport = layout.viewport_rect();
        assert!(viewport.position.x >= layout.safe_area.position.x);
        assert!(viewport.position.y >= layout.safe_area.position.y);
        assert!(viewport.size.x <= layout.safe_area.size.x);
        assert!(viewport.size.y <= layout.safe_area.size.y);

        let mut layout = layout;
        assert!(layout.toggle_dock(DockId::SceneTree));
        assert!(layout.set_dock_collapsed(DockId::SceneTree, false));
        assert!(!layout.dock(DockId::SceneTree).unwrap().collapsed);
        let opened = layout.viewport_rect();
        assert!(opened.size.x < viewport.size.x);
        assert!(
            opened.position.x + opened.size.x
                <= layout.safe_area.position.x + layout.safe_area.size.x
        );
    }
}
