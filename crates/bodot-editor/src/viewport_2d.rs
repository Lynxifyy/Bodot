//! 2D editor viewport pan and zoom.
//!
//! Upstream reference: `editor/scene/canvas_item_editor_plugin.cpp`
//! (`_pan_callback`, `_zoom_callback`) and `scene/gui/view_panner.cpp`.
//! Godot stores `view_offset` and `zoom`; screen space is
//! `(world - view_offset) * zoom`. Zoom stays between 3.125% and 1600%, and a
//! scroll or pinch zooms around the pointer so the world point under it does
//! not move.

use bodot_core::math::{Rect2, Vector2};
use bodot_servers::display::{GestureEvent, MobileInputEvent};

pub const MIN_ZOOM: f32 = 1.0 / 32.0;
pub const MAX_ZOOM: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport2D {
    pub view_offset: Vector2,
    pub zoom: f32,
    pub viewport_size: Vector2,
}

impl Default for Viewport2D {
    fn default() -> Self {
        Self::new(Vector2::new(1280.0, 720.0))
    }
}

impl Viewport2D {
    pub fn new(viewport_size: Vector2) -> Self {
        Self {
            view_offset: Vector2::ZERO,
            zoom: 1.0,
            viewport_size,
        }
    }

    /// Places the world origin at the centre of the viewport. The editor uses
    /// this framing; `new` keeps the origin at the top-left for callers that
    /// already supply an offset.
    pub fn centered(viewport_size: Vector2) -> Self {
        Self {
            view_offset: -viewport_size * 0.5,
            zoom: 1.0,
            viewport_size,
        }
    }

    pub fn world_to_screen(self, world: Vector2) -> Vector2 {
        (world - self.view_offset) * self.zoom
    }

    pub fn screen_to_world(self, screen: Vector2) -> Vector2 {
        screen / self.zoom + self.view_offset
    }

    /// Pans by a screen-space drag delta. Middle-button drag and one-finger
    /// touch pan both use this; the world offset moves opposite the pointer.
    pub fn pan_by_screen(&mut self, delta: Vector2) {
        self.view_offset -= delta / self.zoom;
    }

    /// Zooms around `anchor` in screen pixels. `factor > 1` zooms in.
    pub fn zoom_at(&mut self, factor: f32, anchor: Vector2) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let world = self.screen_to_world(anchor);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.view_offset = world - anchor / self.zoom;
    }

    /// Wheel or trackpad scroll: one line is a 1.1x step, matching
    /// `ViewPanner::scroll_zoom_factor`.
    pub fn scroll_zoom(&mut self, lines: f32, anchor: Vector2) {
        let factor = 1.1f32.powf(lines);
        self.zoom_at(factor, anchor);
    }

    /// Fits `world` with a little margin and centres it in the viewport.
    pub fn focus_rect(&mut self, world: Rect2, margin: f32) {
        if world.size.x <= 0.0 || world.size.y <= 0.0 {
            return;
        }
        let available = self.viewport_size - Vector2::splat(margin * 2.0);
        let scale = (available.x / world.size.x).min(available.y / world.size.y);
        self.zoom = scale.clamp(MIN_ZOOM, MAX_ZOOM);
        let center = world.position + world.size * 0.5;
        self.view_offset = center - self.viewport_size * 0.5 / self.zoom;
    }

    pub fn visible_rect(self) -> Rect2 {
        Rect2::new(self.view_offset, self.viewport_size / self.zoom)
    }

    /// Applies Android pan and pinch gestures. Taps and rotations are handled
    /// by the tool layer, so they leave the camera untouched.
    pub fn apply_mobile(&mut self, event: MobileInputEvent) -> bool {
        let MobileInputEvent::Gesture(gesture) = event else {
            return false;
        };
        match gesture {
            GestureEvent::Pan { delta, .. } => {
                self.pan_by_screen(delta);
                true
            }
            GestureEvent::Pinch { center, scale } => {
                self.zoom_at(scale, center);
                true
            }
            GestureEvent::Tap { .. }
            | GestureEvent::DoubleTap { .. }
            | GestureEvent::LongPress { .. }
            | GestureEvent::Rotate { .. } => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_world_round_trip_and_pan() {
        let mut viewport = Viewport2D::new(Vector2::new(800.0, 600.0));
        viewport.zoom = 2.0;
        viewport.pan_by_screen(Vector2::new(20.0, -10.0));
        let world = Vector2::new(123.0, 45.0);
        let screen = viewport.world_to_screen(world);
        let back = viewport.screen_to_world(screen);
        assert!((back - world).length() < 1e-4);
        assert_eq!(viewport.view_offset, Vector2::new(-10.0, 5.0));
    }

    #[test]
    fn centered_places_world_origin_in_the_middle() {
        let viewport = Viewport2D::centered(Vector2::new(800.0, 600.0));
        assert_eq!(
            viewport.world_to_screen(Vector2::ZERO),
            Vector2::new(400.0, 300.0)
        );
        assert_eq!(
            viewport.screen_to_world(Vector2::new(400.0, 300.0)),
            Vector2::ZERO
        );
    }

    #[test]
    fn zoom_keeps_the_pointer_world_position_fixed() {
        let mut viewport = Viewport2D::new(Vector2::new(800.0, 600.0));
        viewport.zoom = 1.5;
        viewport.view_offset = Vector2::new(10.0, -20.0);
        let anchor = Vector2::new(640.0, 120.0);
        let before = viewport.screen_to_world(anchor);
        viewport.zoom_at(2.0, anchor);
        let after = viewport.screen_to_world(anchor);
        assert!((before - after).length() < 1e-4);
        assert!((viewport.zoom - 3.0).abs() < 1e-5);
    }

    #[test]
    fn zoom_clamps_and_touch_gestures_drive_the_camera() {
        let mut viewport = Viewport2D::new(Vector2::new(400.0, 300.0));
        viewport.zoom_at(1000.0, Vector2::ZERO);
        assert_eq!(viewport.zoom, MAX_ZOOM);
        viewport.zoom_at(0.00001, Vector2::ZERO);
        assert_eq!(viewport.zoom, MIN_ZOOM);

        viewport.zoom = 1.0;
        viewport.view_offset = Vector2::ZERO;
        assert!(
            viewport.apply_mobile(MobileInputEvent::Gesture(GestureEvent::Pan {
                position: Vector2::new(100.0, 100.0),
                delta: Vector2::new(-30.0, 15.0),
            }))
        );
        assert_eq!(viewport.view_offset, Vector2::new(30.0, -15.0));
        let anchor = Vector2::new(200.0, 150.0);
        let before = viewport.screen_to_world(anchor);
        assert!(
            viewport.apply_mobile(MobileInputEvent::Gesture(GestureEvent::Pinch {
                center: anchor,
                scale: 1.25,
            }))
        );
        assert!((viewport.screen_to_world(anchor) - before).length() < 1e-4);
    }
}
