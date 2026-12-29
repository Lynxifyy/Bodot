//! Editor layout and touch ergonomics.
//!
//! Upstream reference: `editor/editor_node.cpp` (main screen, dock and bottom
//! panel construction) and `editor/themes/editor_scale.cpp`. Desktop docks are
//! measured in scaled logical pixels; the compact Android preset uses the
//! platform's safe-area/IME viewport and enforces a 48 dp touch target.

use bodot_core::math::{Rect2i, Vector2i};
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

/// Extent bounds for one dock, derived from the viewport minimum and the
/// space already claimed by sibling docks on the same side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockLimits {
    pub min_extent: i32,
    pub max_extent: i32,
}

/// An in-progress splitter drag. The layout owns the current extent; this
/// records where the drag began so pointer motion maps to split offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockResize {
    pub id: DockId,
    pub side: DockSide,
    start_pointer: Vector2i,
    start_extent: i32,
}

impl DockResize {
    /// Applies the pointer position to the layout. Returns true when the
    /// clamped extent changed.
    pub fn apply(self, layout: &mut EditorLayout, pointer: Vector2i) -> bool {
        let delta = match self.side {
            DockSide::Left => pointer.x - self.start_pointer.x,
            DockSide::Right => self.start_pointer.x - pointer.x,
            DockSide::Bottom => pointer.y - self.start_pointer.y,
        };
        layout.resize_dock(self.id, self.start_extent + delta)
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

    /// Minimum usable main viewport. Side and bottom docks may not squeeze the
    /// viewport below this; the compact preset keeps a larger share for touch.
    pub fn minimum_viewport_size(&self) -> Vector2i {
        let (width_fraction, height_fraction) = match self.preset {
            LayoutPreset::Desktop => (0.30, 0.30),
            LayoutPreset::CompactTouch => (0.35, 0.30),
        };
        let touch_floor = self.min_touch_target * 2;
        Vector2i::new(
            ((self.safe_area.size.x as f32 * width_fraction).round() as i32).max(touch_floor),
            ((self.safe_area.size.y as f32 * height_fraction).round() as i32).max(touch_floor),
        )
    }

    pub fn side_extent(&self, side: DockSide) -> i32 {
        self.docks
            .iter()
            .filter(|dock| dock.side == side && dock.visible && !dock.collapsed)
            .map(|dock| dock.extent)
            .sum()
    }

    pub fn dock_limits(&self, id: DockId) -> Option<DockLimits> {
        let dock = self.docks.iter().find(|dock| dock.id == id)?;
        let min_extent = match dock.side {
            DockSide::Left | DockSide::Right => (120.0 * self.scale).round() as i32,
            DockSide::Bottom => (100.0 * self.scale).round() as i32,
        }
        .max(self.min_touch_target);
        let siblings = self.side_extent(dock.side) - dock.extent;
        let opposing = match dock.side {
            DockSide::Left => self.side_extent(DockSide::Right),
            DockSide::Right => self.side_extent(DockSide::Left),
            DockSide::Bottom => 0,
        };
        let minimum = self.minimum_viewport_size();
        let available = match dock.side {
            DockSide::Left | DockSide::Right => {
                self.safe_area.size.x - siblings - opposing - minimum.x
            }
            DockSide::Bottom => self.safe_area.size.y - siblings - minimum.y,
        };
        Some(DockLimits {
            min_extent,
            max_extent: available.max(min_extent),
        })
    }

    /// Resizes a dock, clamping to [`DockLimits`]. Returns true when the extent
    /// changed.
    pub fn resize_dock(&mut self, id: DockId, extent: i32) -> bool {
        let Some(limits) = self.dock_limits(id) else {
            return false;
        };
        let extent = extent.clamp(limits.min_extent, limits.max_extent);
        let Some(dock) = self.docks.iter_mut().find(|dock| dock.id == id) else {
            return false;
        };
        if dock.extent == extent {
            return false;
        }
        dock.extent = extent;
        true
    }

    /// The dock's share of its side axis. This is the split ratio exposed to
    /// touch drag handles and persisted editor settings.
    pub fn dock_ratio(&self, id: DockId) -> Option<f32> {
        let dock = self.docks.iter().find(|dock| dock.id == id)?;
        let axis = match dock.side {
            DockSide::Left | DockSide::Right => self.safe_area.size.x,
            DockSide::Bottom => self.safe_area.size.y,
        };
        (axis > 0).then_some(dock.extent as f32 / axis as f32)
    }

    /// Sets a dock extent from a split ratio. Out-of-range ratios are clamped
    /// by [`Self::resize_dock`], never by silently growing the viewport past
    /// its minimum.
    pub fn set_dock_ratio(&mut self, id: DockId, ratio: f32) -> bool {
        let Some(dock) = self.docks.iter().find(|dock| dock.id == id) else {
            return false;
        };
        let axis = match dock.side {
            DockSide::Left | DockSide::Right => self.safe_area.size.x,
            DockSide::Bottom => self.safe_area.size.y,
        };
        self.resize_dock(id, (axis as f32 * ratio).round() as i32)
    }

    pub fn begin_dock_resize(&self, id: DockId, pointer: Vector2i) -> Option<DockResize> {
        let dock = self.docks.iter().find(|dock| dock.id == id)?;
        if !dock.visible || dock.collapsed {
            return None;
        }
        Some(DockResize {
            id,
            side: dock.side,
            start_pointer: pointer,
            start_extent: dock.extent,
        })
    }

    /// The splitter handle for a visible, expanded dock. It straddles the
    /// boundary so mouse and touch picks work on either side.
    pub fn splitter_rect(&self, id: DockId) -> Option<Rect2i> {
        let dock = self.docks.iter().find(|dock| dock.id == id)?;
        if !dock.visible || dock.collapsed {
            return None;
        }
        let mut accumulated = 0;
        for candidate in &self.docks {
            if candidate.side != dock.side || !candidate.visible || candidate.collapsed {
                continue;
            }
            accumulated += candidate.extent;
            if candidate.id == id {
                break;
            }
        }
        let thickness = (6.0 * self.scale).round() as i32;
        let half = thickness / 2;
        let rect = match dock.side {
            DockSide::Left => Rect2i::from_xywh(
                self.safe_area.position.x + accumulated - half,
                self.safe_area.position.y,
                thickness,
                self.safe_area.size.y,
            ),
            DockSide::Right => Rect2i::from_xywh(
                self.safe_area.position.x + self.safe_area.size.x - accumulated - half,
                self.safe_area.position.y,
                thickness,
                self.safe_area.size.y,
            ),
            DockSide::Bottom => Rect2i::from_xywh(
                self.safe_area.position.x,
                self.safe_area.position.y + self.safe_area.size.y - accumulated - half,
                self.safe_area.size.x,
                thickness,
            ),
        };
        Some(rect)
    }

    pub fn hit_splitter(&self, point: Vector2i) -> Option<DockId> {
        self.docks.iter().find_map(|dock| {
            let rect = self.splitter_rect(dock.id)?;
            let inside = point.x >= rect.position.x
                && point.y >= rect.position.y
                && point.x < rect.position.x + rect.size.x
                && point.y < rect.position.y + rect.size.y;
            inside.then_some(dock.id)
        })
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

    #[test]
    fn desktop_dock_resize_clamps_to_viewport_minimum() {
        let window = Rect2i::from_xywh(0, 0, 1280, 720);
        let mut layout = EditorLayout::desktop(window, 1.0);
        let minimum = layout.minimum_viewport_size();
        assert_eq!(minimum, Vector2i::new(384, 216));

        assert!(layout.resize_dock(DockId::SceneTree, 10));
        assert_eq!(layout.dock(DockId::SceneTree).unwrap().extent, 120);
        assert!(layout.resize_dock(DockId::SceneTree, 10_000));
        assert_eq!(layout.dock(DockId::SceneTree).unwrap().extent, 596);
        let viewport = layout.viewport_rect();
        assert!(viewport.size.x >= minimum.x);
        assert_eq!(viewport.size.x, minimum.x);

        assert!(layout.resize_dock(DockId::FileSystem, 10_000));
        assert_eq!(layout.dock(DockId::FileSystem).unwrap().extent, 504);
        assert_eq!(layout.viewport_rect().size.y, minimum.y);
    }

    #[test]
    fn compact_dock_resize_keeps_touch_viewport() {
        let metrics = DisplayMetrics::new(1080, 2400, 420);
        let insets = WindowInsets::new(
            EdgeInsets::new(0, 120, 0, 80),
            DisplayCutout::new(EdgeInsets::new(0, 120, 0, 0), Vec::new()),
        );
        let mut layout = EditorLayout::compact_android(metrics, insets, 1.0);
        let minimum = layout.minimum_viewport_size();
        assert!(layout.toggle_dock(DockId::SceneTree));
        assert!(layout.resize_dock(DockId::SceneTree, 10));
        let min_extent = layout.dock_limits(DockId::SceneTree).unwrap().min_extent;
        assert_eq!(layout.dock(DockId::SceneTree).unwrap().extent, min_extent);
        assert!(layout.resize_dock(DockId::SceneTree, 100_000));
        assert!(layout.viewport_rect().size.x >= minimum.x);
        assert!(layout.resize_dock(DockId::FileSystem, 100_000));
        assert!(layout.viewport_rect().size.y >= minimum.y);
    }

    #[test]
    fn split_ratio_and_splitter_drag_stay_within_limits() {
        let window = Rect2i::from_xywh(0, 0, 1280, 720);
        let mut layout = EditorLayout::desktop(window, 1.0);
        assert!((layout.dock_ratio(DockId::SceneTree).unwrap() - 280.0 / 1280.0).abs() < 1e-6);
        assert!(layout.set_dock_ratio(DockId::SceneTree, 0.9));
        assert_eq!(layout.dock(DockId::SceneTree).unwrap().extent, 596);
        assert!(layout.dock_ratio(DockId::SceneTree).unwrap() < 0.5);
        assert!(layout.set_dock_ratio(DockId::SceneTree, 0.0));
        assert_eq!(layout.dock(DockId::SceneTree).unwrap().extent, 120);

        let splitter = layout.splitter_rect(DockId::SceneTree).unwrap();
        let pointer = Vector2i::new(splitter.position.x + 2, 100);
        assert_eq!(layout.hit_splitter(pointer), Some(DockId::SceneTree));
        let drag = layout
            .begin_dock_resize(DockId::SceneTree, pointer)
            .unwrap();
        assert!(drag.apply(&mut layout, Vector2i::new(pointer.x + 50, 100)));
        assert_eq!(layout.dock(DockId::SceneTree).unwrap().extent, 170);
        assert!(drag.apply(&mut layout, Vector2i::new(pointer.x + 10_000, 100)));
        assert_eq!(layout.dock(DockId::SceneTree).unwrap().extent, 596);

        let right = layout.splitter_rect(DockId::Inspector).unwrap();
        assert_eq!(
            layout.hit_splitter(Vector2i::new(right.position.x + 1, 100)),
            Some(DockId::Inspector)
        );
        let bottom = layout.splitter_rect(DockId::FileSystem).unwrap();
        assert_eq!(
            layout.hit_splitter(Vector2i::new(100, bottom.position.y + 1)),
            Some(DockId::FileSystem)
        );
    }
}
