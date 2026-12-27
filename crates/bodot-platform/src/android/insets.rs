//! Window insets, display cutouts and usable viewport math.
//!
//! Android reports status/navigation bars, display cutouts and the IME as
//! independent insets. The usable viewport is the window minus the safe inset
//! (bars plus cutout) and, while the keyboard is visible, minus the IME band.
//! This module keeps that calculation in one place so `Control` layout never
//! has to guess whether a notch or keyboard hides a button.

use bodot_core::math::{Rect2i, Vector2, Vector2i};
use bodot_servers::display::ScreenOrientation;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeInsets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl EdgeInsets {
    pub const ZERO: Self = Self {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn uniform(value: i32) -> Self {
        Self::new(value, value, value, value)
    }

    pub const fn vertical(value: i32) -> Self {
        Self::new(0, value, 0, value)
    }

    pub const fn horizontal(value: i32) -> Self {
        Self::new(value, 0, value, 0)
    }

    /// Clamps each side independently; Android can briefly report negative
    /// insets during a configuration change.
    pub fn clamped(self) -> Self {
        Self {
            left: self.left.max(0),
            top: self.top.max(0),
            right: self.right.max(0),
            bottom: self.bottom.max(0),
        }
    }

    /// Overlapping system bars and cutouts use the larger edge, not their sum.
    pub fn max(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn is_zero(self) -> bool {
        self == Self::ZERO
    }

    pub fn inset_rect(self, window: Rect2i) -> Rect2i {
        let insets = self.clamped();
        let left = insets.left.min(window.size.x.max(0));
        let right = insets.right.min((window.size.x - left).max(0));
        let top = insets.top.min(window.size.y.max(0));
        let bottom = insets.bottom.min((window.size.y - top).max(0));
        Rect2i::from_xywh(
            window.position.x + left,
            window.position.y + top,
            (window.size.x - left - right).max(0),
            (window.size.y - top - bottom).max(0),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayRotation {
    #[default]
    Rotation0,
    Rotation90,
    Rotation180,
    Rotation270,
}

impl DisplayRotation {
    pub const fn from_android_rotation(rotation: i32) -> Self {
        match rotation {
            1 => Self::Rotation90,
            2 => Self::Rotation180,
            3 => Self::Rotation270,
            _ => Self::Rotation0,
        }
    }

    pub const fn as_android_rotation(self) -> i32 {
        match self {
            Self::Rotation0 => 0,
            Self::Rotation90 => 1,
            Self::Rotation180 => 2,
            Self::Rotation270 => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayMetrics {
    /// Current window size in physical pixels, already rotated by Android.
    pub width: i32,
    pub height: i32,
    /// `DisplayMetrics.densityDpi`; 160 dpi is 1.0 density.
    pub density_dpi: i32,
    pub rotation: DisplayRotation,
    pub refresh_rate: f64,
}

impl Default for DisplayMetrics {
    fn default() -> Self {
        Self {
            width: 1080,
            height: 2400,
            density_dpi: 420,
            rotation: DisplayRotation::Rotation0,
            refresh_rate: 60.0,
        }
    }
}

impl DisplayMetrics {
    pub const fn new(width: i32, height: i32, density_dpi: i32) -> Self {
        Self {
            width,
            height,
            density_dpi,
            rotation: DisplayRotation::Rotation0,
            refresh_rate: 60.0,
        }
    }

    pub fn density_scale(self) -> f64 {
        (self.density_dpi.max(1) as f64) / 160.0
    }

    pub fn logical_size(self) -> Vector2 {
        let scale = self.density_scale();
        Vector2::new(
            self.width as f32 / scale as f32,
            self.height as f32 / scale as f32,
        )
    }

    pub fn is_landscape(self) -> bool {
        self.width >= self.height
    }

    pub fn orientation(self) -> ScreenOrientation {
        match (self.is_landscape(), self.rotation) {
            (true, DisplayRotation::Rotation270) => ScreenOrientation::ReverseLandscape,
            (true, _) => ScreenOrientation::Landscape,
            (false, DisplayRotation::Rotation180) => ScreenOrientation::ReversePortrait,
            (false, _) => ScreenOrientation::Portrait,
        }
    }

    pub fn window_rect(self) -> Rect2i {
        Rect2i::from_xywh(0, 0, self.width.max(0), self.height.max(0))
    }

    pub fn viewport(self, insets: WindowInsets) -> ViewportLayout {
        ViewportLayout::new(self, insets)
    }
}

/// Cutout bounds and the safe insets they impose.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayCutout {
    pub safe_insets: EdgeInsets,
    pub bounds: Vec<Rect2i>,
}

impl DisplayCutout {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn new(safe_insets: EdgeInsets, bounds: Vec<Rect2i>) -> Self {
        Self {
            safe_insets,
            bounds,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowInsets {
    /// Status bar and navigation bar. Cutout overlap is resolved with `max`.
    pub system_bars: EdgeInsets,
    pub cutout: DisplayCutout,
    /// IME insets; Android normally reports the keyboard height in `bottom`.
    pub ime: EdgeInsets,
    pub ime_visible: bool,
}

impl WindowInsets {
    pub fn new(system_bars: EdgeInsets, cutout: DisplayCutout) -> Self {
        Self {
            system_bars,
            cutout,
            ime: EdgeInsets::ZERO,
            ime_visible: false,
        }
    }

    pub fn with_ime(mut self, ime: EdgeInsets) -> Self {
        self.ime = ime;
        self.ime_visible = !ime.is_zero();
        self
    }

    pub fn safe_insets(&self) -> EdgeInsets {
        self.system_bars.max(self.cutout.safe_insets).clamped()
    }
}

/// Pixel geometry derived from one metrics/insets snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewportLayout {
    pub window: Rect2i,
    pub safe_area: Rect2i,
    pub usable_rect: Rect2i,
    pub cutout_rects: Vec<Rect2i>,
    pub ime_rect: Option<Rect2i>,
    pub scale: f64,
    pub logical_size: Vector2,
}

impl ViewportLayout {
    pub fn new(metrics: DisplayMetrics, insets: WindowInsets) -> Self {
        let window = metrics.window_rect();
        let safe_area = insets.safe_insets().inset_rect(window);

        let ime_height = if insets.ime_visible {
            insets.ime.bottom.clamp(0, window.size.y)
        } else {
            0
        };
        let usable_bottom = (window.size.y - ime_height).min(rect_end(safe_area).y);
        let usable_height = (usable_bottom - safe_area.position.y).max(0);
        let usable_rect = Rect2i::from_xywh(
            safe_area.position.x,
            safe_area.position.y,
            safe_area.size.x,
            usable_height,
        );
        let ime_rect = (ime_height > 0)
            .then(|| Rect2i::from_xywh(0, window.size.y - ime_height, window.size.x, ime_height));
        let cutout_rects = insets
            .cutout
            .bounds
            .iter()
            .filter_map(|rect| clip_rect(*rect, window))
            .collect();

        Self {
            window,
            safe_area,
            usable_rect,
            cutout_rects,
            ime_rect,
            scale: metrics.density_scale(),
            logical_size: metrics.logical_size(),
        }
    }

    pub fn usable_size(&self) -> Vector2i {
        self.usable_rect.size
    }

    /// Converts a physical-pixel rect into density-independent units for UI
    /// layout. The result is rounded outward so controls never gain a gap.
    pub fn logical_rect(&self, rect: Rect2i) -> Rect2i {
        let position = self.logical_point(rect.position);
        let end = self.logical_point(rect_end(rect));
        Rect2i::new(position, end - position)
    }

    pub fn logical_point(&self, point: Vector2i) -> Vector2i {
        let scale = self.scale.max(0.000_1);
        Vector2i::new(
            (point.x as f64 / scale).floor() as i32,
            (point.y as f64 / scale).floor() as i32,
        )
    }
}

fn rect_end(rect: Rect2i) -> Vector2i {
    rect.position + rect.size
}

fn clip_rect(rect: Rect2i, bounds: Rect2i) -> Option<Rect2i> {
    let left = rect.position.x.max(bounds.position.x);
    let top = rect.position.y.max(bounds.position.y);
    let right = rect_end(rect).x.min(rect_end(bounds).x);
    let bottom = rect_end(rect).y.min(rect_end(bounds).y);
    (right > left && bottom > top).then(|| Rect2i::from_xywh(left, top, right - left, bottom - top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_cutout_and_keyboard_produce_exact_usable_rect() {
        let metrics = DisplayMetrics::new(1080, 2400, 420);
        let insets = WindowInsets::new(
            EdgeInsets::new(0, 63, 0, 84),
            DisplayCutout::new(
                EdgeInsets::new(0, 120, 0, 0),
                vec![Rect2i::from_xywh(390, 0, 300, 120)],
            ),
        )
        .with_ime(EdgeInsets::new(0, 0, 0, 900));

        let viewport = metrics.viewport(insets);
        assert_eq!(viewport.window, Rect2i::from_xywh(0, 0, 1080, 2400));
        assert_eq!(viewport.safe_area, Rect2i::from_xywh(0, 120, 1080, 2196));
        assert_eq!(viewport.usable_rect, Rect2i::from_xywh(0, 120, 1080, 1380));
        assert_eq!(viewport.usable_size(), Vector2i::new(1080, 1380));
        assert_eq!(
            viewport.ime_rect,
            Some(Rect2i::from_xywh(0, 1500, 1080, 900))
        );
        assert_eq!(
            viewport.cutout_rects,
            vec![Rect2i::from_xywh(390, 0, 300, 120)]
        );
    }

    #[test]
    fn landscape_left_cutout_and_keyboard_clip_the_same_way() {
        let metrics = DisplayMetrics::new(2400, 1080, 560);
        let insets = WindowInsets::new(
            EdgeInsets::new(0, 0, 0, 48),
            DisplayCutout::new(
                EdgeInsets::new(140, 0, 0, 0),
                vec![Rect2i::from_xywh(0, 300, 140, 200)],
            ),
        )
        .with_ime(EdgeInsets::new(0, 0, 0, 600));

        let viewport = metrics.viewport(insets);
        assert_eq!(viewport.safe_area, Rect2i::from_xywh(140, 0, 2260, 1032));
        assert_eq!(viewport.usable_rect, Rect2i::from_xywh(140, 0, 2260, 480));
        assert_eq!(
            viewport.ime_rect,
            Some(Rect2i::from_xywh(0, 480, 2400, 600))
        );
        assert!(metrics.is_landscape());
        assert_eq!(metrics.orientation(), ScreenOrientation::Landscape);
    }

    #[test]
    fn hidden_keyboard_leaves_the_safe_area_usable() {
        let metrics = DisplayMetrics::new(1080, 2400, 420);
        let insets = WindowInsets::new(EdgeInsets::vertical(80), DisplayCutout::none());
        let viewport = metrics.viewport(insets);
        assert_eq!(viewport.safe_area, Rect2i::from_xywh(0, 80, 1080, 2240));
        assert_eq!(viewport.usable_rect, viewport.safe_area);
        assert_eq!(viewport.ime_rect, None);
    }

    #[test]
    fn invalid_insets_are_clamped_and_never_produce_negative_sizes() {
        let metrics = DisplayMetrics::new(400, 800, 160);
        let insets = WindowInsets::new(EdgeInsets::new(-10, 900, 900, -20), DisplayCutout::none());
        let viewport = metrics.viewport(insets);
        assert_eq!(viewport.safe_area, Rect2i::from_xywh(0, 800, 0, 0));
        assert_eq!(viewport.usable_rect, Rect2i::from_xywh(0, 800, 0, 0));
        assert!(viewport.usable_rect.size.x >= 0);
        assert!(viewport.usable_rect.size.y >= 0);
    }

    #[test]
    fn density_and_logical_size_match_android_dp() {
        let metrics = DisplayMetrics::new(1080, 2400, 420);
        assert!((metrics.density_scale() - 2.625).abs() < f64::EPSILON);
        let logical = metrics.logical_size();
        assert!((logical.x - 411.428_57).abs() < 0.01);
        assert!((logical.y - 914.285_7).abs() < 0.01);

        let viewport = metrics.viewport(WindowInsets::default());
        assert_eq!(
            viewport.logical_point(Vector2i::new(420, 840)),
            Vector2i::new(160, 320)
        );
    }

    #[test]
    fn cutout_bounds_are_clipped_to_the_window() {
        let metrics = DisplayMetrics::new(400, 800, 160);
        let insets = WindowInsets::new(
            EdgeInsets::ZERO,
            DisplayCutout::new(
                EdgeInsets::new(0, 60, 0, 0),
                vec![
                    Rect2i::from_xywh(-10, 0, 100, 100),
                    Rect2i::from_xywh(380, 0, 100, 100),
                ],
            ),
        );
        let viewport = metrics.viewport(insets);
        assert_eq!(
            viewport.cutout_rects,
            vec![
                Rect2i::from_xywh(0, 0, 90, 100),
                Rect2i::from_xywh(380, 0, 20, 100)
            ]
        );
    }

    #[test]
    fn reverse_orientations_follow_android_rotation() {
        let mut metrics = DisplayMetrics::new(2400, 1080, 560);
        metrics.rotation = DisplayRotation::Rotation270;
        assert_eq!(metrics.orientation(), ScreenOrientation::ReverseLandscape);
        let mut metrics = DisplayMetrics::new(1080, 2400, 420);
        metrics.rotation = DisplayRotation::Rotation180;
        assert_eq!(metrics.orientation(), ScreenOrientation::ReversePortrait);
    }

    #[test]
    fn rotation_values_match_android_surface_constants() {
        for (android, rust) in [
            (0, DisplayRotation::Rotation0),
            (1, DisplayRotation::Rotation90),
            (2, DisplayRotation::Rotation180),
            (3, DisplayRotation::Rotation270),
        ] {
            assert_eq!(DisplayRotation::from_android_rotation(android), rust);
            assert_eq!(rust.as_android_rotation(), android);
        }
    }
}
