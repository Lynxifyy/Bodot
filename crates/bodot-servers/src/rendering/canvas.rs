//! 2D canvas scene graph (`servers/rendering/renderer_canvas_cull.cpp`).
//!
//! A canvas owns root items; items own child items and an ordered list of draw
//! commands. Transform, modulation, visibility and Z inheritance follow
//! `RendererCanvasCull::_cull_canvas_item`: a parent's transform and modulate
//! apply to its children, `self_modulate` only to the item's own commands, and
//! `z_as_relative` adds the parent's absolute Z. Canvas layers and sublayers are
//! viewport attachments, matching `Viewport::canvas_map` rather than the item.

use std::sync::OnceLock;

use bodot_core::math::{Color, Rect2, Transform2D, Vector2};
use bodot_core::rid::{Rid, RidAllocator};

use super::command::CanvasItemDraw;

pub const Z_MIN: i32 = -4096;
pub const Z_MAX: i32 = 4096;
pub const DEFAULT_VISIBILITY_LAYER: u32 = u32::MAX;

pub const WHITE: Color = Color::new(1.0, 1.0, 1.0, 1.0);

/// A recorded canvas draw plus the transform in effect when it was issued.
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasCommand {
    pub transform: Transform2D,
    pub draw: CanvasItemDraw,
}

#[derive(Clone, Debug, Default)]
pub struct CanvasInfo {
    pub items: Vec<Rid>,
}

#[derive(Clone, Debug)]
pub struct CanvasItemInfo {
    /// A canvas RID, a parent item RID, or `Rid::none()`.
    pub parent: Rid,
    pub children: Vec<Rid>,
    pub transform: Transform2D,
    /// Transform installed by `canvas_item_add_set_transform`.
    pub draw_transform: Transform2D,
    pub visible: bool,
    pub modulate: Color,
    pub self_modulate: Color,
    pub z_index: i32,
    pub z_as_relative: bool,
    pub draw_index: i32,
    pub visibility_layer: u32,
    pub commands: Vec<CanvasCommand>,
}

impl Default for CanvasItemInfo {
    fn default() -> Self {
        Self {
            parent: Rid::none(),
            children: Vec::new(),
            transform: Transform2D::IDENTITY,
            draw_transform: Transform2D::IDENTITY,
            visible: true,
            modulate: WHITE,
            self_modulate: WHITE,
            z_index: 0,
            z_as_relative: true,
            draw_index: 0,
            visibility_layer: DEFAULT_VISIBILITY_LAYER,
            commands: Vec::new(),
        }
    }
}

fn canvases() -> &'static RidAllocator<CanvasInfo> {
    static CANVASES: OnceLock<RidAllocator<CanvasInfo>> = OnceLock::new();
    CANVASES.get_or_init(RidAllocator::new)
}

fn items() -> &'static RidAllocator<CanvasItemInfo> {
    static ITEMS: OnceLock<RidAllocator<CanvasItemInfo>> = OnceLock::new();
    ITEMS.get_or_init(RidAllocator::new)
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    canvases().clear();
    items().clear();
}

pub fn canvas_create() -> Rid {
    canvases().allocate(CanvasInfo::default())
}

pub fn canvas_get(rid: Rid) -> Option<CanvasInfo> {
    canvases().get(rid)
}

pub fn canvas_contains(rid: Rid) -> bool {
    canvases().contains(rid)
}

/// Frees a canvas. Root items and viewport attachments are detached, as
/// `RendererCanvasCull::free` does; the items themselves stay alive.
pub fn canvas_free(rid: Rid) -> bool {
    let Some(canvas) = canvases().free(rid) else {
        return false;
    };
    for item in canvas.items {
        items().with_mut(item, |state| state.parent = Rid::none());
    }
    super::scene::detach_canvas_from_viewports(rid);
    true
}

pub fn canvas_item_create() -> Rid {
    items().allocate(CanvasItemInfo::default())
}

pub fn canvas_item_get(rid: Rid) -> Option<CanvasItemInfo> {
    items().get(rid)
}

pub fn canvas_item_contains(rid: Rid) -> bool {
    items().contains(rid)
}

fn detach_from_parent(parent: Rid, item: Rid) {
    if !parent.is_valid() {
        return;
    }
    if canvases()
        .with_mut(parent, |canvas| {
            let before = canvas.items.len();
            canvas.items.retain(|candidate| *candidate != item);
            canvas.items.len() != before
        })
        .is_some()
    {
        return;
    }
    items().with_mut(parent, |state| {
        state.children.retain(|candidate| *candidate != item);
    });
}

fn reaches(start: Rid, needle: Rid) -> bool {
    let mut cursor = start;
    let mut guard = 0;
    while cursor.is_valid() && guard < items().len() {
        if cursor == needle {
            return true;
        }
        let Some(parent) = items().with(cursor, |state| state.parent) else {
            return false;
        };
        cursor = parent;
        guard += 1;
    }
    false
}

/// Frees an item and detaches its children. Children survive with no parent,
/// matching `RendererCanvasCull::free`.
pub fn canvas_item_free(rid: Rid) -> bool {
    let Some(item) = items().free(rid) else {
        return false;
    };
    detach_from_parent(item.parent, rid);
    for child in item.children {
        items().with_mut(child, |state| state.parent = Rid::none());
    }
    true
}

/// Reparents an item under a canvas or another item. Cycles are rejected.
pub fn canvas_item_set_parent(item: Rid, parent: Rid) -> bool {
    let Some(old_parent) = items().with(item, |state| state.parent) else {
        return false;
    };
    if old_parent == parent {
        return true;
    }
    if parent.is_valid() {
        if parent == item {
            return false;
        }
        if items().contains(parent) {
            if reaches(parent, item) {
                return false;
            }
        } else if !canvases().contains(parent) {
            return false;
        }
    }
    detach_from_parent(old_parent, item);
    items().with_mut(item, |state| state.parent = parent);
    if canvases()
        .with_mut(parent, |canvas| {
            if !canvas.items.contains(&item) {
                canvas.items.push(item);
            }
        })
        .is_some()
    {
        return true;
    }
    items().with_mut(parent, |state| {
        if !state.children.contains(&item) {
            state.children.push(item);
        }
    });
    true
}

pub fn canvas_item_set_transform(item: Rid, transform: Transform2D) {
    items().with_mut(item, |state| state.transform = transform);
}

pub fn canvas_item_set_visible(item: Rid, visible: bool) {
    items().with_mut(item, |state| state.visible = visible);
}

pub fn canvas_item_set_modulate(item: Rid, color: Color) {
    items().with_mut(item, |state| state.modulate = color);
}

pub fn canvas_item_set_self_modulate(item: Rid, color: Color) {
    items().with_mut(item, |state| state.self_modulate = color);
}

pub fn canvas_item_set_z_index(item: Rid, z_index: i32) {
    items().with_mut(item, |state| state.z_index = z_index.clamp(Z_MIN, Z_MAX));
}

pub fn canvas_item_set_z_as_relative_to_parent(item: Rid, enabled: bool) {
    items().with_mut(item, |state| state.z_as_relative = enabled);
}

pub fn canvas_item_set_draw_index(item: Rid, index: i32) {
    items().with_mut(item, |state| state.draw_index = index);
}

pub fn canvas_item_set_visibility_layer(item: Rid, layer: u32) {
    items().with_mut(item, |state| state.visibility_layer = layer);
}

pub fn canvas_item_clear(item: Rid) {
    items().with_mut(item, |state| {
        state.commands.clear();
        state.draw_transform = Transform2D::IDENTITY;
    });
}

pub fn canvas_item_add_set_transform(item: Rid, transform: Transform2D) {
    items().with_mut(item, |state| state.draw_transform = transform);
}

fn push(item: Rid, draw: CanvasItemDraw) {
    items().with_mut(item, |state| {
        state.commands.push(CanvasCommand {
            transform: state.draw_transform,
            draw,
        });
    });
}

pub fn canvas_item_add_rect(item: Rid, rect: Rect2, color: Color, antialiased: bool) {
    push(
        item,
        CanvasItemDraw::Rect {
            rect,
            color,
            antialiased,
        },
    );
}

pub fn canvas_item_add_line(
    item: Rid,
    from: Vector2,
    to: Vector2,
    color: Color,
    width: f32,
    antialiased: bool,
) {
    push(
        item,
        CanvasItemDraw::Line {
            from,
            to,
            color,
            width,
            antialiased,
        },
    );
}

pub fn canvas_item_add_texture_rect(
    item: Rid,
    rect: Rect2,
    texture: Rid,
    tile: bool,
    modulate: Color,
    transpose: bool,
) {
    push(
        item,
        CanvasItemDraw::TextureRect {
            rect,
            texture,
            tile,
            modulate,
            transpose,
        },
    );
}

pub fn canvas_item_add_texture_rect_region(
    item: Rid,
    rect: Rect2,
    texture: Rid,
    source: Rect2,
    modulate: Color,
    transpose: bool,
    clip_uv: bool,
) {
    push(
        item,
        CanvasItemDraw::TextureRectRegion {
            rect,
            texture,
            source,
            modulate,
            transpose,
            clip_uv,
        },
    );
}

pub fn canvas_item_add_mesh(
    item: Rid,
    mesh: Rid,
    transform: Transform2D,
    modulate: Color,
    texture: Rid,
) {
    push(
        item,
        CanvasItemDraw::Mesh {
            mesh,
            transform,
            modulate,
            texture,
        },
    );
}

pub fn canvas_item_add_polygon(
    item: Rid,
    points: Vec<Vector2>,
    colors: Vec<Color>,
    uvs: Vec<Vector2>,
    texture: Rid,
) {
    push(
        item,
        CanvasItemDraw::Polygon {
            points,
            colors,
            uvs,
            texture,
        },
    );
}

pub fn canvas_count() -> usize {
    canvases().len()
}

pub fn canvas_item_count() -> usize {
    items().len()
}
