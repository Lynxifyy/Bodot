//! Recorded rendering commands.
//!
//! Upstream, `RenderingServerDefault` forwards every request to
//! `RendererCanvasCull` and `RendererSceneCull`, which build their own command
//! lists. Bodot records the same decisions in a deterministic, inspectable
//! buffer instead: the headless renderer consumes the buffer directly, and the
//! Vulkan backend added in A5 will translate it into command buffers.
//!
//! The recorded commands are final draws. Setters such as
//! `canvas_item_set_transform` change the scene graph and are reflected in the
//! transform carried by later commands; they are not recorded themselves.

use bodot_core::math::{Aabb, Color, Rect2, Transform2D, Transform3D, Vector2};
use bodot_core::rid::Rid;

/// A draw recorded on a `CanvasItem`.
#[derive(Clone, Debug, PartialEq)]
pub enum CanvasItemDraw {
    Rect {
        rect: Rect2,
        color: Color,
        antialiased: bool,
    },
    Line {
        from: Vector2,
        to: Vector2,
        color: Color,
        width: f32,
        antialiased: bool,
    },
    TextureRect {
        rect: Rect2,
        texture: Rid,
        tile: bool,
        modulate: Color,
        transpose: bool,
    },
    TextureRectRegion {
        rect: Rect2,
        texture: Rid,
        source: Rect2,
        modulate: Color,
        transpose: bool,
        clip_uv: bool,
    },
    Mesh {
        mesh: Rid,
        transform: Transform2D,
        modulate: Color,
        texture: Rid,
    },
    Polygon {
        points: Vec<Vector2>,
        colors: Vec<Color>,
        uvs: Vec<Vector2>,
        texture: Rid,
    },
}

/// One 2D draw after hierarchy, canvas and viewport transforms are resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasDraw {
    pub viewport: Rid,
    pub canvas: Rid,
    pub item: Rid,
    pub canvas_layer: i32,
    pub canvas_sublayer: i32,
    pub z_index: i32,
    pub draw_index: i32,
    /// Viewport global canvas transform, canvas transform and item hierarchy.
    pub transform: Transform2D,
    /// Item modulation after inheriting the parent's modulate and applying
    /// `self_modulate`. Command colors are already multiplied by this value.
    pub modulate: Color,
    pub draw: CanvasItemDraw,
}

/// A 3D visual instance submitted to a viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneInstanceDraw {
    pub viewport: Rid,
    pub scenario: Rid,
    pub instance: Rid,
    pub base: Rid,
    pub transform: Transform3D,
    pub aabb: Option<Aabb>,
    pub layer_mask: u32,
    pub distance: f32,
}

/// One decision made by `draw` or `force_draw`.
#[derive(Clone, Debug, PartialEq)]
pub enum RenderCommand {
    SceneInstance(SceneInstanceDraw),
    Canvas(CanvasDraw),
}
