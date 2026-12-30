//! 2D box-selection marquee.
//!
//! Upstream reference: `editor/scene/canvas_item_editor_plugin.cpp`
//! (`_gui_input_select`, `DRAG_BOX_SELECTION`, `find_canvas_items_in_rect`) and
//! `scene/debugger/canvas_item_manipulator.cpp`. The rectangle is kept in
//! viewport pixels while dragging and converted to world space only on release,
//! so zooming or panning during the drag cannot accumulate rounding errors.

use bodot_core::math::{Rect2, Vector2};

use crate::viewport_2d::Viewport2D;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxSelect {
    pub pointer: u64,
    pub start: Vector2,
    pub current: Vector2,
    /// Shift: add the hit items to the existing selection.
    pub additive: bool,
    /// Ctrl: toggle each hit item.
    pub toggle: bool,
}

impl BoxSelect {
    pub fn new(pointer: u64, start: Vector2, additive: bool, toggle: bool) -> Self {
        Self {
            pointer,
            start,
            current: start,
            additive,
            toggle,
        }
    }

    pub fn update(&mut self, current: Vector2) {
        self.current = current;
    }

    /// Viewport-local rectangle with a non-negative size.
    pub fn screen_rect(self) -> Rect2 {
        let min = self.start.min(self.current);
        let max = self.start.max(self.current);
        Rect2::new(min, max - min)
    }

    /// The same rectangle in world space.
    pub fn world_rect(self, view: Viewport2D) -> Rect2 {
        let rect = self.screen_rect();
        let from = view.screen_to_world(rect.position);
        let to = view.screen_to_world(rect.position + rect.size);
        Rect2::new(from, to - from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_is_normalised_for_every_drag_direction() {
        let mut box_select = BoxSelect::new(1, Vector2::new(20.0, 30.0), false, false);
        box_select.update(Vector2::new(5.0, 10.0));
        assert_eq!(
            box_select.screen_rect(),
            Rect2::new(Vector2::new(5.0, 10.0), Vector2::new(15.0, 20.0))
        );
    }

    #[test]
    fn world_rect_follows_the_2d_view() {
        let mut view = Viewport2D::new(Vector2::new(800.0, 600.0));
        view.zoom = 2.0;
        view.view_offset = Vector2::new(-100.0, -50.0);
        let mut box_select = BoxSelect::new(1, Vector2::new(10.0, 20.0), false, false);
        box_select.update(Vector2::new(50.0, 60.0));
        let world = box_select.world_rect(view);
        assert_eq!(world.position, Vector2::new(-95.0, -40.0));
        assert_eq!(world.size, Vector2::new(20.0, 20.0));
    }
}
