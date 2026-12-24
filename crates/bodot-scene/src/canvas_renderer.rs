//! CPU canvas rasteriser: replays `CanvasItem` draw lists and `Sprite2D` state into an
//! RGBA8 framebuffer.
//!
//! This is Bodot's headless render path. It is not a stand-in for the GPU
//! `RenderingServer` (tracked in ROADMAP.md): it exists so a scene can be drawn,
//! inspected and compared against upstream output in tests and in `--headless` runs,
//! with the same draw order, canvas transform and alpha blending the renderer uses.

use crate::canvas_item::{CanvasItemState, DrawCommand};
use crate::node::global_transform_of;
use crate::sprite_2d::Sprite2DState;
use bodot_core::io::image::ImageState;
use bodot_core::math::{Color, Rect2, Transform2D, Vector2};
use bodot_core::object::{ObjectHandle, ObjectId};

/// Straight-alpha RGBA8 framebuffer.
#[derive(Clone, Debug)]
pub struct CanvasRenderer {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl CanvasRenderer {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
            pixels: vec![0; (width.max(1) * height.max(1) * 4) as usize],
        }
    }

    pub fn clear(&mut self, color: Color) {
        let pixel = color_to_bytes(color);
        for chunk in self.pixels.chunks_exact_mut(4) {
            chunk.copy_from_slice(&pixel);
        }
    }

    /// Reads a pixel as straight-alpha RGBA.
    pub fn get_pixel(&self, x: i32, y: i32) -> Color {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        let offset = ((y * self.width + x) * 4) as usize;
        Color::new(
            self.pixels[offset] as f32 / 255.0,
            self.pixels[offset + 1] as f32 / 255.0,
            self.pixels[offset + 2] as f32 / 255.0,
            self.pixels[offset + 3] as f32 / 255.0,
        )
    }

    /// Converts the framebuffer into an `Image` state (RGBA8), ready to save.
    pub fn to_image(&self) -> ImageState {
        ImageState {
            width: self.width,
            height: self.height,
            mipmaps: false,
            format: bodot_core::io::image::ImageFormat::Rgba8 as i32,
            data: self.pixels.clone(),
        }
    }

    /// Source-over blend of one pixel.
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || color.a <= 0.0 {
            return;
        }
        let offset = ((y * self.width + x) * 4) as usize;
        let src_a = color.a.clamp(0.0, 1.0);
        let dst_a = self.pixels[offset + 3] as f32 / 255.0;
        let out_a = src_a + dst_a * (1.0 - src_a);
        let channel = |src: f32, dst: u8| -> u8 {
            if out_a <= 0.0 {
                return 0;
            }
            let value = (src * src_a + (dst as f32 / 255.0) * dst_a * (1.0 - src_a)) / out_a;
            (value.clamp(0.0, 1.0) * 255.0).round() as u8
        };
        self.pixels[offset] = channel(color.r, self.pixels[offset]);
        self.pixels[offset + 1] = channel(color.g, self.pixels[offset + 1]);
        self.pixels[offset + 2] = channel(color.b, self.pixels[offset + 2]);
        self.pixels[offset + 3] = (out_a * 255.0).round() as u8;
    }

    pub fn fill_rect(&mut self, rect: Rect2, color: Color) {
        let (x0, y0, x1, y1) = rect_bounds(rect, self.width, self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                self.blend_pixel(x, y, color);
            }
        }
    }

    pub fn stroke_rect(&mut self, rect: Rect2, color: Color, width: f32) {
        let width = width.max(1.0);
        let size = rect.size;
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        self.fill_rect(Rect2::new(rect.position, Vector2::new(size.x, width)), color);
        self.fill_rect(
            Rect2::new(rect.position + Vector2::new(0.0, size.y - width), Vector2::new(size.x, width)),
            color,
        );
        self.fill_rect(Rect2::new(rect.position, Vector2::new(width, size.y)), color);
        self.fill_rect(
            Rect2::new(rect.position + Vector2::new(size.x - width, 0.0), Vector2::new(width, size.y)),
            color,
        );
    }

    pub fn draw_line(&mut self, from: Vector2, to: Vector2, color: Color, width: f32) {
        // DDA with a square brush, which matches `draw_line`'s output for width 1 and
        // gives the same footprint as upstream's thick-line quad for larger widths.
        let width = width.max(1.0);
        let delta = to - from;
        let steps = delta.x.abs().max(delta.y.abs()).ceil().max(1.0);
        let half = (width * 0.5).floor() as i32;
        for step in 0..=steps as i32 {
            let t = step as f32 / steps;
            let point = from + delta * t;
            let px = point.x.round() as i32;
            let py = point.y.round() as i32;
            for oy in -half..=half {
                for ox in -half..=half {
                    self.blend_pixel(px + ox, py + oy, color);
                }
            }
        }
    }

    pub fn draw_polyline(&mut self, points: &[Vector2], color: Color, width: f32) {
        for pair in points.windows(2) {
            self.draw_line(pair[0], pair[1], color, width);
        }
    }

    pub fn fill_circle(&mut self, center: Vector2, radius: f32, color: Color) {
        if radius <= 0.0 {
            return;
        }
        let (x0, y0, x1, y1) = rect_bounds(
            Rect2::new(
                center - Vector2::splat(radius),
                Vector2::splat(radius * 2.0),
            ),
            self.width,
            self.height,
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - center.x;
                let dy = y as f32 + 0.5 - center.y;
                if dx * dx + dy * dy <= radius * radius {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    pub fn stroke_circle(&mut self, center: Vector2, radius: f32, color: Color, width: f32) {
        let width = width.max(1.0);
        let inner = (radius - width).max(0.0);
        let (x0, y0, x1, y1) = rect_bounds(
            Rect2::new(
                center - Vector2::splat(radius),
                Vector2::splat(radius * 2.0),
            ),
            self.width,
            self.height,
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - center.x;
                let dy = y as f32 + 0.5 - center.y;
                let distance = (dx * dx + dy * dy).sqrt();
                if distance <= radius && distance >= inner {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    /// `draw_texture_rect_region` with nearest sampling. `flip_h`/`flip_v` mirror the
    /// source rect, which is how `Sprite2D` flips.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_region(
        &mut self,
        image: &ImageState,
        dest: Rect2,
        src: Rect2,
        modulate: Color,
        flip_h: bool,
        flip_v: bool,
    ) {
        if dest.size.x <= 0.0 || dest.size.y <= 0.0 || src.size.x <= 0.0 || src.size.y <= 0.0 {
            return;
        }
        let (x0, y0, x1, y1) = rect_bounds(dest, self.width, self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                let u = (x as f32 + 0.5 - dest.position.x) / dest.size.x;
                let v = (y as f32 + 0.5 - dest.position.y) / dest.size.y;
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let u = if flip_h { 1.0 - u } else { u };
                let v = if flip_v { 1.0 - v } else { v };
                let sx = src.position.x + (u * src.size.x).floor();
                let sy = src.position.y + (v * src.size.y).floor();
                let Ok(texel) = image.get_pixel(sx as i32, sy as i32) else {
                    continue;
                };
                let color = Color::new(
                    texel.r * modulate.r,
                    texel.g * modulate.g,
                    texel.b * modulate.b,
                    texel.a * modulate.a,
                );
                self.blend_pixel(x, y, color);
            }
        }
    }
}

fn color_to_bytes(color: Color) -> [u8; 4] {
    [
        (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn rect_bounds(rect: Rect2, width: i32, height: i32) -> (i32, i32, i32, i32) {
    let x0 = rect.position.x.floor() as i32;
    let y0 = rect.position.y.floor() as i32;
    let x1 = (rect.position.x + rect.size.x).ceil() as i32;
    let y1 = (rect.position.y + rect.size.y).ceil() as i32;
    (x0.max(0), y0.max(0), x1.min(width), y1.min(height))
}

/// Everything the renderer needs from one node, extracted under a single lock.
struct ItemSnapshot {
    visible: bool,
    modulate: Color,
    commands: Vec<DrawCommand>,
    sprite: Option<Sprite2DState>,
    children: Vec<ObjectHandle>,
}

fn snapshot(handle: &ObjectHandle) -> Option<ItemSnapshot> {
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    let children = object
        .node()
        .map(|node| {
            node.children
                .iter()
                .filter_map(|id| bodot_core::object::ObjectDb::get(ObjectId::from_raw(*id)))
                .collect()
        })
        .unwrap_or_default();
    let canvas = object.state::<CanvasItemState>();
    Some(ItemSnapshot {
        visible: canvas.map(|c| c.visible).unwrap_or(true),
        modulate: canvas.map(|c| c.modulate).unwrap_or(Color::WHITE),
        commands: canvas.map(|c| c.draw_commands.clone()).unwrap_or_default(),
        sprite: object.state::<Sprite2DState>().cloned(),
        children,
    })
}

/// Draws the whole subtree under `root` (the root itself included) into a new
/// framebuffer of `size`, using `canvas_transform` (world -> screen).
/// The primitives `render_tree` draws through, so the same traversal can either
/// rasterize or record a command list.
pub trait CanvasSink {
    fn fill_rect(&mut self, rect: Rect2, color: Color);
    fn stroke_rect(&mut self, rect: Rect2, color: Color, width: f32);
    fn draw_line(&mut self, from: Vector2, to: Vector2, color: Color, width: f32);
    fn draw_polyline(&mut self, points: &[Vector2], color: Color, width: f32);
    fn fill_circle(&mut self, center: Vector2, radius: f32, color: Color);
    fn stroke_circle(&mut self, center: Vector2, radius: f32, color: Color, width: f32);
    fn blit_region(
        &mut self,
        image: &ImageState,
        dest: Rect2,
        src: Rect2,
        modulate: Color,
        flip_h: bool,
        flip_v: bool,
    );
}

impl CanvasSink for CanvasRenderer {
    fn fill_rect(&mut self, rect: Rect2, color: Color) {
        CanvasRenderer::fill_rect(self, rect, color);
    }
    fn stroke_rect(&mut self, rect: Rect2, color: Color, width: f32) {
        CanvasRenderer::stroke_rect(self, rect, color, width);
    }
    fn draw_line(&mut self, from: Vector2, to: Vector2, color: Color, width: f32) {
        CanvasRenderer::draw_line(self, from, to, color, width);
    }
    fn draw_polyline(&mut self, points: &[Vector2], color: Color, width: f32) {
        CanvasRenderer::draw_polyline(self, points, color, width);
    }
    fn fill_circle(&mut self, center: Vector2, radius: f32, color: Color) {
        CanvasRenderer::fill_circle(self, center, radius, color);
    }
    fn stroke_circle(&mut self, center: Vector2, radius: f32, color: Color, width: f32) {
        CanvasRenderer::stroke_circle(self, center, radius, color, width);
    }
    fn blit_region(
        &mut self,
        image: &ImageState,
        dest: Rect2,
        src: Rect2,
        modulate: Color,
        flip_h: bool,
        flip_v: bool,
    ) {
        CanvasRenderer::blit_region(self, image, dest, src, modulate, flip_h, flip_v);
    }
}

/// One primitive with all transforms and modulation already applied.
#[derive(Clone, Debug)]
pub enum RecordedCommand {
    FillRect { rect: Rect2, color: Color },
    StrokeRect { rect: Rect2, color: Color, width: f32 },
    Line { from: Vector2, to: Vector2, color: Color, width: f32 },
    Polyline { points: Vec<Vector2>, color: Color, width: f32 },
    FillCircle { center: Vector2, radius: f32, color: Color },
    StrokeCircle { center: Vector2, radius: f32, color: Color, width: f32 },
    Blit { image: ImageState, dest: Rect2, src: Rect2, modulate: Color, flip_h: bool, flip_v: bool },
}

/// A recorded command buffer, the input a GPU backend would consume.
#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub commands: Vec<RecordedCommand>,
}

impl DrawList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Rasterizes the recorded commands with the software renderer.
    pub fn replay(&self, renderer: &mut CanvasRenderer) {
        for command in &self.commands {
            match command {
                RecordedCommand::FillRect { rect, color } => renderer.fill_rect(*rect, *color),
                RecordedCommand::StrokeRect { rect, color, width } => {
                    renderer.stroke_rect(*rect, *color, *width)
                }
                RecordedCommand::Line { from, to, color, width } => {
                    renderer.draw_line(*from, *to, *color, *width)
                }
                RecordedCommand::Polyline { points, color, width } => {
                    renderer.draw_polyline(points, *color, *width)
                }
                RecordedCommand::FillCircle { center, radius, color } => {
                    renderer.fill_circle(*center, *radius, *color)
                }
                RecordedCommand::StrokeCircle { center, radius, color, width } => {
                    renderer.stroke_circle(*center, *radius, *color, *width)
                }
                RecordedCommand::Blit { image, dest, src, modulate, flip_h, flip_v } => {
                    renderer.blit_region(image, *dest, *src, *modulate, *flip_h, *flip_v)
                }
            }
        }
    }
}

impl CanvasSink for DrawList {
    fn fill_rect(&mut self, rect: Rect2, color: Color) {
        self.commands.push(RecordedCommand::FillRect { rect, color });
    }
    fn stroke_rect(&mut self, rect: Rect2, color: Color, width: f32) {
        self.commands.push(RecordedCommand::StrokeRect { rect, color, width });
    }
    fn draw_line(&mut self, from: Vector2, to: Vector2, color: Color, width: f32) {
        self.commands.push(RecordedCommand::Line { from, to, color, width });
    }
    fn draw_polyline(&mut self, points: &[Vector2], color: Color, width: f32) {
        self.commands.push(RecordedCommand::Polyline { points: points.to_vec(), color, width });
    }
    fn fill_circle(&mut self, center: Vector2, radius: f32, color: Color) {
        self.commands.push(RecordedCommand::FillCircle { center, radius, color });
    }
    fn stroke_circle(&mut self, center: Vector2, radius: f32, color: Color, width: f32) {
        self.commands.push(RecordedCommand::StrokeCircle { center, radius, color, width });
    }
    fn blit_region(
        &mut self,
        image: &ImageState,
        dest: Rect2,
        src: Rect2,
        modulate: Color,
        flip_h: bool,
        flip_v: bool,
    ) {
        self.commands.push(RecordedCommand::Blit {
            image: image.clone(),
            dest,
            src,
            modulate,
            flip_h,
            flip_v,
        });
    }
}

pub fn render_tree(root: &ObjectHandle, canvas_transform: Transform2D, size: (i32, i32)) -> CanvasRenderer {
    let mut renderer = CanvasRenderer::new(size.0, size.1);
    draw_node(root, canvas_transform, &mut renderer);
    renderer
}

/// Records the same primitives `render_tree` rasterizes, without drawing them.
pub fn record_tree(root: &ObjectHandle, canvas_transform: Transform2D) -> DrawList {
    let mut list = DrawList::new();
    draw_node(root, canvas_transform, &mut list);
    list
}

fn draw_node(handle: &ObjectHandle, parent_transform: Transform2D, renderer: &mut dyn CanvasSink) {
    let Some(item) = snapshot(handle) else {
        return;
    };
    if !item.visible {
        return;
    }
    let local = {
        let object = handle.lock().unwrap_or_else(|e| e.into_inner());
        global_transform_of(&object)
    };
    let transform = parent_transform * local;

    for command in &item.commands {
        draw_command(command, transform, item.modulate, renderer);
    }
    if let Some(sprite) = &item.sprite {
        draw_sprite(sprite, transform, item.modulate, renderer);
    }
    for child in item.children {
        draw_node(&child, transform, renderer);
    }
}

fn draw_command(command: &DrawCommand, transform: Transform2D, modulate: Color, renderer: &mut dyn CanvasSink) {
    let modulate_color = |color: Color| {
        Color::new(
            color.r * modulate.r,
            color.g * modulate.g,
            color.b * modulate.b,
            color.a * modulate.a,
        )
    };
    match command {
        DrawCommand::Rect { rect, color, filled, width, .. } => {
            let rect = transform_rect(*rect, transform);
            if *filled {
                renderer.fill_rect(rect, modulate_color(*color));
            } else {
                renderer.stroke_rect(rect, modulate_color(*color), *width);
            }
        }
        DrawCommand::Line { from, to, color, width, .. } => {
            renderer.draw_line(
                transform * *from,
                transform * *to,
                modulate_color(*color),
                *width,
            );
        }
        DrawCommand::Polyline { points, color, width, .. } => {
            let points: Vec<Vector2> = points.iter().map(|p| transform * *p).collect();
            renderer.draw_polyline(&points, modulate_color(*color), *width);
        }
        DrawCommand::Circle { position, radius, color, filled, width, .. } => {
            let center = transform * *position;
            let scale = transform.basis_xform(Vector2::new(1.0, 0.0)).length();
            if *filled {
                renderer.fill_circle(center, radius * scale, modulate_color(*color));
            } else {
                renderer.stroke_circle(center, radius * scale, modulate_color(*color), *width);
            }
        }
        DrawCommand::Arc { center, radius, start_angle, end_angle, point_count, color, width, .. } => {
            let count = (*point_count).max(2) as usize;
            let mut points = Vec::with_capacity(count);
            for step in 0..count {
                let t = step as f32 / (count - 1) as f32;
                let angle = start_angle + (end_angle - start_angle) * t;
                let point = *center + Vector2::new(angle.cos(), angle.sin()) * *radius;
                points.push(transform * point);
            }
            renderer.draw_polyline(&points, modulate_color(*color), *width);
        }
        DrawCommand::Texture { texture, position, modulate: color } => {
            let Some(image) = texture_image(*texture) else { return };
            let size = Vector2::new(image.width as f32, image.height as f32);
            let dest = transform_rect(Rect2::new(*position, size), transform);
            let src = Rect2::new(Vector2::ZERO, size);
            renderer.blit_region(&image, dest, src, modulate_color(*color), false, false);
        }
        DrawCommand::TextureRect { texture, rect, modulate: color, .. } => {
            let Some(image) = texture_image(*texture) else { return };
            let dest = transform_rect(*rect, transform);
            let src = Rect2::new(
                Vector2::ZERO,
                Vector2::new(image.width as f32, image.height as f32),
            );
            renderer.blit_region(&image, dest, src, modulate_color(*color), false, false);
        }
        DrawCommand::TextureRectRegion { texture, rect, src_rect, modulate: color, .. } => {
            let Some(image) = texture_image(*texture) else { return };
            let dest = transform_rect(*rect, transform);
            renderer.blit_region(&image, dest, *src_rect, modulate_color(*color), false, false);
        }
    }
}

fn draw_sprite(sprite: &Sprite2DState, transform: Transform2D, modulate: Color, renderer: &mut dyn CanvasSink) {
    if sprite.texture == 0 {
        return;
    }
    let Some(image) = texture_image(sprite.texture) else { return };
    let dest = transform_rect(sprite.get_rect(), transform);
    let src = sprite.frame_region();
    renderer.blit_region(&image, dest, src, modulate, sprite.flip_h, sprite.flip_v);
}

fn texture_image(texture: u64) -> Option<ImageState> {
    let handle = bodot_core::object::ObjectDb::get(ObjectId::from_raw(texture))?;
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    let texture = object.state::<crate::sprite_2d::ImageTextureState>()?;
    let image = bodot_core::object::ObjectDb::get(ObjectId::from_raw(texture.image))?;
    drop(object);
    let image = image.lock().unwrap_or_else(|e| e.into_inner());
    image.state::<ImageState>().cloned()
}

/// Transforms a rect's corners and returns its axis-aligned bounds.
pub fn transform_rect(rect: Rect2, transform: Transform2D) -> Rect2 {
    let corners = [
        transform * rect.position,
        transform * (rect.position + Vector2::new(rect.size.x, 0.0)),
        transform * (rect.position + Vector2::new(0.0, rect.size.y)),
        transform * (rect.position + rect.size),
    ];
    let mut min = corners[0];
    let mut max = corners[0];
    for corner in &corners[1..] {
        min = Vector2::new(min.x.min(corner.x), min.y.min(corner.y));
        max = Vector2::new(max.x.max(corner.x), max.y.max(corner.y));
    }
    Rect2::new(min, max - min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::io::image::{make_image, ImageFormat};
    use bodot_core::object::{class_db, ObjectHandle};
    use bodot_core::variant::Variant;

    fn node2d() -> ObjectHandle {
        crate::node::init_node_classes();
        class_db().instantiate("Node2D").unwrap()
    }

    fn sprite_with_image() -> (ObjectHandle, ObjectHandle) {
        let image = make_image(2, 2, ImageFormat::Rgba8);
        {
            let mut object = image.lock().unwrap();
            object
                .call("fill", &[Variant::Color(Color::new(1.0, 0.0, 0.0, 1.0))])
                .unwrap();
        }
        let texture = crate::sprite_2d::make_image_texture(&image);
        let sprite = crate::sprite_2d::make_sprite(&texture).unwrap();
        (sprite, image)
    }

    #[test]
    fn thousand_nodes_record_a_draw_list() {
        let root = node2d();
        for index in 0..1000 {
            let child = node2d();
            {
                let mut object = child.lock().unwrap();
                object
                    .call(
                        "draw_rect",
                        &[
                            Variant::Rect2(Rect2::new(
                                Vector2::new(
                                    (index % 40) as f32 * 4.0,
                                    (index / 40) as f32 * 4.0,
                                ),
                                Vector2::new(2.0, 2.0),
                            )),
                            Variant::Color(Color::new(0.0, 0.5, 0.0, 1.0)),
                            Variant::Bool(true),
                            Variant::Float(1.0),
                            Variant::Bool(false),
                        ],
                    )
                    .unwrap();
            }
            crate::node::attach_child(&mut root.lock().unwrap(), &child).unwrap();
        }
        let canvas = Transform2D::IDENTITY;
        let list = record_tree(&root, canvas);
        assert_eq!(list.len(), 1000, "one filled rect per node");
        match &list.commands[0] {
            RecordedCommand::FillRect { rect, .. } => {
                assert_eq!(rect.position, Vector2::ZERO);
                assert_eq!(rect.size, Vector2::new(2.0, 2.0));
            }
            other => panic!("expected a filled rect, got {other:?}"),
        }
        let mut replayed = CanvasRenderer::new(160, 200);
        list.replay(&mut replayed);
        let direct = render_tree(&root, canvas, (160, 200));
        assert_eq!(
            replayed.to_image().data,
            direct.to_image().data,
            "replaying the recorded list must match direct rendering"
        );
    }

    #[test]
    fn rects_are_drawn_through_the_canvas_transform() {
        let root = node2d();
        {
            let mut object = root.lock().unwrap();
            object
                .call(
                    "draw_rect",
                    &[
                        Variant::Rect2(Rect2::new(Vector2::new(0.0, 0.0), Vector2::new(4.0, 4.0))),
                        Variant::Color(Color::new(0.0, 1.0, 0.0, 1.0)),
                        Variant::Bool(true),
                        Variant::Float(1.0),
                        Variant::Bool(false),
                    ],
                )
                .unwrap();
        }
        let canvas = Transform2D::new(0.0, Vector2::new(2.0, 3.0));
        let renderer = render_tree(&root, canvas, (8, 8));
        assert_eq!(renderer.get_pixel(2, 3).g, 1.0);
        assert_eq!(renderer.get_pixel(1, 2).a, 0.0);
        assert_eq!(renderer.get_pixel(5, 6).g, 1.0);
        assert_eq!(renderer.get_pixel(6, 7).a, 0.0);
    }

    #[test]
    fn sprites_blit_their_frame_at_the_node_transform() {
        let (sprite, _image) = sprite_with_image();
        {
            let mut object = sprite.lock().unwrap();
            object.set("position", Variant::Vector2(Vector2::new(10.0, 10.0)));
        }
        let renderer = render_tree(&sprite, Transform2D::IDENTITY, (16, 16));
        // Centered 2x2 sprite at (10,10) covers [9,11).
        assert_eq!(renderer.get_pixel(9, 9).r, 1.0);
        assert_eq!(renderer.get_pixel(10, 10).r, 1.0);
        assert_eq!(renderer.get_pixel(8, 8).a, 0.0);
        assert_eq!(renderer.get_pixel(11, 11).a, 0.0);
    }

    #[test]
    fn hidden_items_and_their_children_are_skipped() {
        let root = node2d();
        let child = node2d();
        {
            let mut root_object = root.lock().unwrap();
            crate::node::attach_child(&mut root_object, &child).unwrap();
            root_object.set("visible", Variant::Bool(false));
        }
        {
            let mut child_object = child.lock().unwrap();
            child_object
                .call(
                    "draw_rect",
                    &[
                        Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::new(4.0, 4.0))),
                        Variant::Color(Color::new(1.0, 1.0, 1.0, 1.0)),
                        Variant::Bool(true),
                        Variant::Float(1.0),
                        Variant::Bool(false),
                    ],
                )
                .unwrap();
        }
        let renderer = render_tree(&root, Transform2D::IDENTITY, (8, 8));
        assert_eq!(renderer.get_pixel(1, 1).a, 0.0);
    }

    #[test]
    fn modulate_multiplies_every_draw_command() {
        let root = node2d();
        {
            let mut object = root.lock().unwrap();
            object.set("modulate", Variant::Color(Color::new(1.0, 0.5, 1.0, 1.0)));
            object
                .call(
                    "draw_rect",
                    &[
                        Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::new(2.0, 2.0))),
                        Variant::Color(Color::new(0.0, 1.0, 0.0, 1.0)),
                        Variant::Bool(true),
                        Variant::Float(1.0),
                        Variant::Bool(false),
                    ],
                )
                .unwrap();
        }
        let renderer = render_tree(&root, Transform2D::IDENTITY, (4, 4));
        let pixel = renderer.get_pixel(0, 0);
        assert!((pixel.g - 0.5).abs() < 0.01);
        assert_eq!(pixel.a, 1.0);
    }

    #[test]
    fn framebuffer_converts_to_an_rgba8_image() {
        let root = node2d();
        {
            let mut object = root.lock().unwrap();
            object
                .call(
                    "draw_rect",
                    &[
                        Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::new(2.0, 2.0))),
                        Variant::Color(Color::new(0.0, 0.0, 1.0, 1.0)),
                        Variant::Bool(true),
                        Variant::Float(1.0),
                        Variant::Bool(false),
                    ],
                )
                .unwrap();
        }
        let image = render_tree(&root, Transform2D::IDENTITY, (2, 2)).to_image();
        assert_eq!(image.width, 2);
        assert_eq!(image.format, ImageFormat::Rgba8 as i32);
        assert_eq!(&image.data[..4], &[0, 0, 255, 255]);
    }
}
