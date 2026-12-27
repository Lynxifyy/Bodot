//! Canvas commands translated into a real Vulkan frame.
//!
//! `collect::draw` records final canvas draws without touching a GPU. This
//! module consumes that buffer for one viewport and records the equivalent
//! triangles on `RenderingDevice`. Solid rects, lines and polygons share one
//! white texture; textured rects and polygons bind the RenderingServer texture
//! through a uniform set. Consecutive draws that use the same texture form one
//! batch, so switching textures costs one descriptor set per run rather than
//! one per draw.
//!
//! Upstream path: `servers/rendering/renderer_canvas_cull.cpp` builds canvas
//! batches and `servers/rendering/renderer_rd/renderer_canvas_render_rd.cpp`
//! turns them into RD draw lists.

use std::collections::HashMap;
use std::fmt;

use bodot_core::math::{Color, Rect2, Vector2};
use bodot_core::rid::Rid;
use bodot_drivers::{
    BufferMemory, BufferUsage, ClearColor, CullMode, DataFormat, DeviceError, PipelineDescriptor,
    Primitive, RenderingDevice, ShaderStageCode, TextureId, TextureUsage, UniformBinding,
    UniformValue, VertexAttribute, VertexFormat,
};

use super::collect;
use super::command::{CanvasDraw, CanvasItemDraw, RenderCommand};
use super::gpu_storage::{GpuStorage, GpuStorageError};
use super::scene;

const CANVAS_VERTEX: &[u8] = include_bytes!("../../shaders/canvas2d.vert.spv");
const CANVAS_FRAGMENT: &[u8] = include_bytes!("../../shaders/canvas2d.frag.spv");
const CANVAS_TEXTURED_VERTEX: &[u8] = include_bytes!("../../shaders/canvas2d_textured.vert.spv");
const CANVAS_TEXTURED_FRAGMENT: &[u8] = include_bytes!("../../shaders/canvas2d_textured.frag.spv");

/// One rendered vertex: screen-normalized position, texture coordinate and
/// RGBA colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct CanvasVertex {
    position: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

/// What a GPU submission actually drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SubmitStats {
    pub triangles: u32,
    pub skipped_commands: u32,
}

/// An offscreen frame ready for readback.
#[derive(Debug)]
pub struct SubmittedFrame {
    pub texture: TextureId,
    pub width: u32,
    pub height: u32,
    pub stats: SubmitStats,
}

/// A finished frame with its pixels already read back and its transient GPU
/// resources freed.
#[derive(Debug)]
pub struct RenderedFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub stats: SubmitStats,
}

#[derive(Debug)]
pub enum GpuSubmitError {
    Device(DeviceError),
    UnknownViewport(Rid),
    EmptyViewport(Rid),
}

impl fmt::Display for GpuSubmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(error) => write!(f, "{error}"),
            Self::UnknownViewport(rid) => write!(f, "unknown viewport RID {}", rid.get_id()),
            Self::EmptyViewport(rid) => write!(f, "viewport RID {} has no size", rid.get_id()),
        }
    }
}

impl std::error::Error for GpuSubmitError {}

impl From<DeviceError> for GpuSubmitError {
    fn from(error: DeviceError) -> Self {
        Self::Device(error)
    }
}

impl From<GpuSubmitError> for GpuStorageError {
    fn from(error: GpuSubmitError) -> Self {
        match error {
            GpuSubmitError::Device(error) => Self::Device(error),
            GpuSubmitError::UnknownViewport(rid) => Self::UnknownViewport(rid),
            GpuSubmitError::EmptyViewport(rid) => Self::EmptyViewport(rid),
        }
    }
}

/// Executes the A3 command buffer for `viewport` into a new offscreen texture.
/// Textured commands are counted and skipped because this entry point has no
/// RenderingServer texture table; [`render_viewport`] uses the resident one.
pub fn submit_viewport(
    device: &mut RenderingDevice,
    viewport: Rid,
    clear: ClearColor,
) -> Result<SubmittedFrame, GpuSubmitError> {
    let viewport_info =
        scene::viewport_get(viewport).ok_or(GpuSubmitError::UnknownViewport(viewport))?;
    let width = viewport_info.size.x.max(0) as u32;
    let height = viewport_info.size.y.max(0) as u32;
    if width == 0 || height == 0 {
        return Err(GpuSubmitError::EmptyViewport(viewport));
    }
    let mut builder = VertexBuilder::new(viewport, width, height);
    for command in &collect::command_buffer() {
        match command {
            RenderCommand::Canvas(draw) if draw.viewport == viewport => builder.canvas(draw),
            RenderCommand::Canvas(_) => {}
            RenderCommand::SceneInstance(_) => builder.stats.skipped_commands += 1,
        }
    }
    builder.finish();

    let texture = device.create_texture(bodot_drivers::TextureFormat::rgba8(
        width,
        height,
        TextureUsage::COLOR_ATTACHMENT | TextureUsage::CAN_COPY_FROM,
    ))?;
    if builder.vertices.is_empty() {
        device.begin_render_pass(texture, clear)?;
        device.end_render_pass()?;
        device.submit()?;
        return Ok(SubmittedFrame {
            texture,
            width,
            height,
            stats: builder.stats,
        });
    }

    let bytes = encode_vertices(&builder.vertices);
    let vertices = device.create_buffer_with_data(
        bytes.len() as u64,
        &bytes,
        BufferUsage::VERTEX,
        BufferMemory::Gpu,
    )?;
    let shader = device.create_shader(&[
        ShaderStageCode::vertex(CANVAS_VERTEX.to_vec()),
        ShaderStageCode::fragment(CANVAS_FRAGMENT.to_vec()),
    ])?;
    let pipeline = device.create_pipeline(&PipelineDescriptor {
        shader,
        color_format: DataFormat::Rgba8Unorm,
        vertex_stride: std::mem::size_of::<CanvasVertex>() as u32,
        vertex_attributes: vec![
            VertexAttribute {
                location: 0,
                offset: 0,
                format: VertexFormat::Float2,
            },
            VertexAttribute {
                location: 1,
                offset: 16,
                format: VertexFormat::Float4,
            },
        ],
        primitive: Primitive::Triangles,
        cull_mode: CullMode::Disabled,
        blend: true,
    })?;

    device.begin_render_pass(texture, clear)?;
    device.bind_pipeline(pipeline)?;
    device.bind_vertex_buffer(vertices)?;
    device.draw(builder.vertices.len() as u32)?;
    device.end_render_pass()?;
    device.submit()?;
    Ok(SubmittedFrame {
        texture,
        width,
        height,
        stats: builder.stats,
    })
}

/// Renders a viewport with the resident RenderingServer textures.
pub fn render_viewport(viewport: Rid, clear: ClearColor) -> Result<RenderedFrame, GpuStorageError> {
    super::gpu_storage::render_viewport(viewport, clear)
}

pub(super) fn submit_with_storage(
    storage: &mut GpuStorage,
    viewport: Rid,
    clear: ClearColor,
) -> Result<RenderedFrame, GpuStorageError> {
    let viewport_info =
        scene::viewport_get(viewport).ok_or(GpuStorageError::UnknownViewport(viewport))?;
    let width = viewport_info.size.x.max(0) as u32;
    let height = viewport_info.size.y.max(0) as u32;
    if width == 0 || height == 0 {
        return Err(GpuStorageError::EmptyViewport(viewport));
    }

    let mut builder =
        VertexBuilder::with_textures(viewport, width, height, storage.texture_sizes());
    for command in collect::command_buffer() {
        match &command {
            RenderCommand::Canvas(draw) if draw.viewport == viewport => builder.canvas(draw),
            RenderCommand::Canvas(_) => {}
            RenderCommand::SceneInstance(_) => builder.stats.skipped_commands += 1,
        }
    }
    builder.finish();

    let mut resolved = Vec::with_capacity(builder.batches.len());
    for batch in &builder.batches {
        let (texture, repeat) = match batch.texture {
            BatchTexture::Solid => (storage.white_texture(), false),
            BatchTexture::Texture { rid, repeat } => {
                let Some((texture, _, _)) = storage.texture(rid) else {
                    return Err(GpuStorageError::UnknownTexture(rid));
                };
                (texture, repeat)
            }
        };
        resolved.push((texture, storage.sampler(repeat), batch.start, batch.count));
    }

    let device = storage.device_mut();
    let target = device.create_texture(bodot_drivers::TextureFormat::rgba8(
        width,
        height,
        TextureUsage::COLOR_ATTACHMENT | TextureUsage::CAN_COPY_FROM,
    ))?;
    if builder.vertices.is_empty() {
        let result = clear_only(device, target, clear);
        device.free_texture(target);
        return result.map(|pixels| RenderedFrame {
            width,
            height,
            pixels,
            stats: builder.stats,
        });
    }

    let bytes = encode_vertices(&builder.vertices);
    let vertex_buffer = match device.create_buffer_with_data(
        bytes.len() as u64,
        &bytes,
        BufferUsage::VERTEX,
        BufferMemory::Gpu,
    ) {
        Ok(buffer) => buffer,
        Err(error) => {
            device.free_texture(target);
            return Err(error.into());
        }
    };
    let shader = match device.create_shader(&[
        ShaderStageCode::vertex(CANVAS_TEXTURED_VERTEX.to_vec()),
        ShaderStageCode::fragment(CANVAS_TEXTURED_FRAGMENT.to_vec()),
    ]) {
        Ok(shader) => shader,
        Err(error) => {
            device.free_buffer(vertex_buffer);
            device.free_texture(target);
            return Err(error.into());
        }
    };
    let pipeline = match device.create_pipeline(&PipelineDescriptor {
        shader,
        color_format: DataFormat::Rgba8Unorm,
        vertex_stride: std::mem::size_of::<CanvasVertex>() as u32,
        vertex_attributes: vec![
            VertexAttribute {
                location: 0,
                offset: 0,
                format: VertexFormat::Float2,
            },
            VertexAttribute {
                location: 1,
                offset: 8,
                format: VertexFormat::Float2,
            },
            VertexAttribute {
                location: 2,
                offset: 16,
                format: VertexFormat::Float4,
            },
        ],
        primitive: Primitive::Triangles,
        cull_mode: CullMode::Disabled,
        blend: true,
    }) {
        Ok(pipeline) => pipeline,
        Err(error) => {
            device.free_shader(shader);
            device.free_buffer(vertex_buffer);
            device.free_texture(target);
            return Err(error.into());
        }
    };

    let mut uniform_sets = Vec::with_capacity(resolved.len());
    let result = (|| -> Result<Vec<u8>, GpuStorageError> {
        device.begin_render_pass(target, clear)?;
        device.bind_pipeline(pipeline)?;
        device.bind_vertex_buffer(vertex_buffer)?;
        for (texture, sampler, start, count) in resolved {
            let uniform_set = device.create_uniform_set(
                shader,
                0,
                &[UniformBinding {
                    binding: 0,
                    values: vec![UniformValue::CombinedImageSampler { sampler, texture }],
                }],
            )?;
            device.bind_uniform_set(pipeline, uniform_set, 0)?;
            device.draw_range(start, count)?;
            uniform_sets.push(uniform_set);
        }
        device.end_render_pass()?;
        device.submit()?;
        Ok(device.texture_data(target, 0)?)
    })();

    for uniform_set in uniform_sets {
        device.free_uniform_set(uniform_set);
    }
    device.free_pipeline(pipeline);
    device.free_shader(shader);
    device.free_buffer(vertex_buffer);
    device.free_texture(target);

    result.map(|pixels| RenderedFrame {
        width,
        height,
        pixels,
        stats: builder.stats,
    })
}

fn clear_only(
    device: &mut RenderingDevice,
    target: TextureId,
    clear: ClearColor,
) -> Result<Vec<u8>, GpuStorageError> {
    device.begin_render_pass(target, clear)?;
    device.end_render_pass()?;
    device.submit()?;
    Ok(device.texture_data(target, 0)?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatchTexture {
    Solid,
    Texture { rid: Rid, repeat: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Batch {
    texture: BatchTexture,
    start: u32,
    count: u32,
}

struct VertexBuilder {
    viewport: Rid,
    width: f32,
    height: f32,
    vertices: Vec<CanvasVertex>,
    batches: Vec<Batch>,
    active: Option<(BatchTexture, u32)>,
    textures: HashMap<Rid, (u32, u32)>,
    stats: SubmitStats,
}

impl VertexBuilder {
    fn new(viewport: Rid, width: u32, height: u32) -> Self {
        Self::with_textures(viewport, width, height, HashMap::new())
    }

    fn with_textures(
        viewport: Rid,
        width: u32,
        height: u32,
        textures: HashMap<Rid, (u32, u32)>,
    ) -> Self {
        Self {
            viewport,
            width: width as f32,
            height: height as f32,
            vertices: Vec::new(),
            batches: Vec::new(),
            active: None,
            textures,
            stats: SubmitStats::default(),
        }
    }

    fn canvas(&mut self, draw: &CanvasDraw) {
        debug_assert_eq!(draw.viewport, self.viewport);
        match &draw.draw {
            CanvasItemDraw::Rect { rect, color, .. } => {
                let rect = rect.abs();
                let points = rect_points(rect);
                self.quad(draw, &points, *color);
            }
            CanvasItemDraw::Line {
                from,
                to,
                color,
                width,
                ..
            } => {
                let from = draw.transform.xform(*from);
                let to = draw.transform.xform(*to);
                let delta = to - from;
                let length = delta.length();
                if length <= f32::EPSILON {
                    return;
                }
                let normal = Vector2::new(-delta.y, delta.x) * (*width * 0.5 / length);
                let points = [from + normal, to + normal, to - normal, from - normal];
                self.push_polygon_screen(&points, &[(); 4].map(|_| *color));
            }
            CanvasItemDraw::TextureRect {
                rect,
                texture,
                tile,
                modulate,
                transpose,
            } => {
                let Some((texture_width, texture_height)) = self.textures.get(texture).copied()
                else {
                    self.stats.skipped_commands += 1;
                    return;
                };
                let rect = rect.abs();
                let scale = if *tile {
                    Vector2::new(
                        rect.size.x / texture_width as f32,
                        rect.size.y / texture_height as f32,
                    )
                } else {
                    Vector2::new(1.0, 1.0)
                };
                let points = rect_points(rect);
                self.textured_quad(
                    draw,
                    &points,
                    *texture,
                    *tile,
                    *modulate,
                    *transpose,
                    Vector2::ZERO,
                    scale,
                );
            }
            CanvasItemDraw::TextureRectRegion {
                rect,
                texture,
                source,
                modulate,
                transpose,
                clip_uv,
            } => {
                let Some((texture_width, texture_height)) = self.textures.get(texture).copied()
                else {
                    self.stats.skipped_commands += 1;
                    return;
                };
                let source = if *clip_uv {
                    source.intersection(Rect2::from_xywh(
                        0.0,
                        0.0,
                        texture_width as f32,
                        texture_height as f32,
                    ))
                } else {
                    *source
                };
                let uv_offset = Vector2::new(
                    source.position.x / texture_width as f32,
                    source.position.y / texture_height as f32,
                );
                let uv_scale = Vector2::new(
                    source.size.x / texture_width as f32,
                    source.size.y / texture_height as f32,
                );
                let points = rect_points(rect.abs());
                self.textured_quad(
                    draw, &points, *texture, false, *modulate, *transpose, uv_offset, uv_scale,
                );
            }
            CanvasItemDraw::Polygon {
                points,
                colors,
                uvs,
                texture,
            } => {
                if points.len() < 3 {
                    return;
                }
                let transformed: Vec<Vector2> = points
                    .iter()
                    .map(|point| draw.transform.xform(*point))
                    .collect();
                let fallback = Color::new(1.0, 1.0, 1.0, 1.0);
                let textured = self.textures.contains_key(texture);
                let kind = if textured {
                    BatchTexture::Texture {
                        rid: *texture,
                        repeat: false,
                    }
                } else {
                    BatchTexture::Solid
                };
                for index in 1..transformed.len() - 1 {
                    let corners = [0, index, index + 1];
                    let mut triangle = [(Vector2::ZERO, Vector2::ZERO, Color::WHITE); 3];
                    for (slot, corner) in corners.into_iter().enumerate() {
                        let uv = if textured {
                            uvs.get(corner).copied().unwrap_or(Vector2::ZERO)
                        } else {
                            Vector2::new(0.5, 0.5)
                        };
                        triangle[slot] = (
                            transformed[corner],
                            uv,
                            colors.get(corner).copied().unwrap_or(fallback),
                        );
                    }
                    self.triangle(kind, &triangle);
                }
            }
            CanvasItemDraw::Mesh { .. } => self.stats.skipped_commands += 1,
        }
    }

    fn quad(&mut self, draw: &CanvasDraw, points: &[Vector2; 4], color: Color) {
        let transformed = points.map(|point| draw.transform.xform(point));
        let uvs = [Vector2::new(0.5, 0.5); 4];
        let colors = [color; 4];
        self.triangles(BatchTexture::Solid, &transformed, &uvs, &colors);
    }

    #[allow(clippy::too_many_arguments)]
    fn textured_quad(
        &mut self,
        draw: &CanvasDraw,
        points: &[Vector2; 4],
        texture: Rid,
        repeat: bool,
        color: Color,
        transpose: bool,
        uv_offset: Vector2,
        uv_scale: Vector2,
    ) {
        let transformed = points.map(|point| draw.transform.xform(point));
        let mut uvs = [
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(1.0, 1.0),
            Vector2::new(0.0, 1.0),
        ];
        if transpose {
            uvs = [
                Vector2::new(0.0, 0.0),
                Vector2::new(0.0, 1.0),
                Vector2::new(1.0, 1.0),
                Vector2::new(1.0, 0.0),
            ];
        }
        for uv in &mut uvs {
            *uv = Vector2::new(uv.x * uv_scale.x, uv.y * uv_scale.y) + uv_offset;
        }
        self.triangles(
            BatchTexture::Texture {
                rid: texture,
                repeat,
            },
            &transformed,
            &uvs,
            &[color; 4],
        );
    }

    fn push_polygon_screen(&mut self, points: &[Vector2], colors: &[Color]) {
        if points.len() < 3 {
            return;
        }
        let uvs = vec![Vector2::new(0.5, 0.5); points.len()];
        for index in 1..points.len() - 1 {
            let corners = [0, index, index + 1];
            let triangle = corners.map(|corner| {
                (
                    points[corner],
                    uvs[corner],
                    colors.get(corner).copied().unwrap_or(Color::WHITE),
                )
            });
            self.triangle(BatchTexture::Solid, &triangle);
        }
    }

    fn triangles(
        &mut self,
        texture: BatchTexture,
        points: &[Vector2; 4],
        uvs: &[Vector2; 4],
        colors: &[Color; 4],
    ) {
        for corners in [[0, 1, 2], [0, 2, 3]] {
            let triangle = corners.map(|corner| (points[corner], uvs[corner], colors[corner]));
            self.triangle(texture, &triangle);
        }
    }

    fn triangle(&mut self, texture: BatchTexture, triangle: &[(Vector2, Vector2, Color); 3]) {
        self.start_batch(texture);
        for (point, uv, color) in triangle {
            self.vertices.push(CanvasVertex {
                position: self.ndc(*point),
                uv: [uv.x, uv.y],
                color: [color.r, color.g, color.b, color.a],
            });
        }
        self.stats.triangles += 1;
    }

    fn start_batch(&mut self, texture: BatchTexture) {
        if self.active.map(|(active, _)| active) == Some(texture) {
            return;
        }
        if let Some((active, start)) = self.active.take() {
            self.batches.push(Batch {
                texture: active,
                start,
                count: self.vertices.len() as u32 - start,
            });
        }
        self.active = Some((texture, self.vertices.len() as u32));
    }

    fn finish(&mut self) {
        if let Some((texture, start)) = self.active.take() {
            self.batches.push(Batch {
                texture,
                start,
                count: self.vertices.len() as u32 - start,
            });
        }
    }

    fn ndc(&self, point: Vector2) -> [f32; 2] {
        [
            point.x / self.width * 2.0 - 1.0,
            point.y / self.height * 2.0 - 1.0,
        ]
    }
}

fn rect_points(rect: Rect2) -> [Vector2; 4] {
    let origin = rect.position;
    let end = rect.position + rect.size;
    [
        origin,
        Vector2::new(end.x, origin.y),
        end,
        Vector2::new(origin.x, end.y),
    ]
}

fn encode_vertices(vertices: &[CanvasVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(std::mem::size_of_val(vertices));
    for vertex in vertices {
        for value in vertex.position {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in vertex.uv {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in vertex.color {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::math::Transform2D;

    #[test]
    fn ndc_conversion_flips_the_canvas_y_axis() {
        let builder = VertexBuilder::new(Rid::none(), 64, 32);
        assert_eq!(builder.ndc(Vector2::ZERO), [-1.0, -1.0]);
        assert_eq!(builder.ndc(Vector2::new(64.0, 32.0)), [1.0, 1.0]);
        assert_eq!(builder.ndc(Vector2::new(32.0, 16.0)), [0.0, 0.0]);
    }

    #[test]
    fn rect_with_identity_transform_becomes_one_batch() {
        let mut builder = VertexBuilder::new(Rid::none(), 64, 64);
        builder.canvas(&rect_draw(CanvasItemDraw::Rect {
            rect: Rect2::from_xywh(0.0, 0.0, 32.0, 32.0),
            color: Color::RED,
            antialiased: false,
        }));
        builder.finish();
        assert_eq!(builder.stats.triangles, 2);
        assert_eq!(builder.vertices.len(), 6);
        assert_eq!(builder.batches.len(), 1);
        assert_eq!(builder.stats.skipped_commands, 0);
    }

    #[test]
    fn textured_commands_without_a_texture_are_counted_not_faked() {
        let mut builder = VertexBuilder::new(Rid::none(), 64, 64);
        builder.canvas(&rect_draw(CanvasItemDraw::TextureRect {
            rect: Rect2::from_xywh(0.0, 0.0, 32.0, 32.0),
            texture: Rid::none(),
            tile: false,
            modulate: Color::WHITE,
            transpose: false,
        }));
        builder.finish();
        assert_eq!(builder.stats.triangles, 0);
        assert_eq!(builder.stats.skipped_commands, 1);
    }

    #[test]
    fn consecutive_texture_draws_share_a_batch() {
        let texture = Rid::from(9);
        let mut textures = HashMap::new();
        textures.insert(texture, (8, 8));
        let mut builder = VertexBuilder::with_textures(Rid::none(), 64, 64, textures);
        for _ in 0..2 {
            builder.canvas(&rect_draw(CanvasItemDraw::TextureRect {
                rect: Rect2::from_xywh(0.0, 0.0, 32.0, 32.0),
                texture,
                tile: false,
                modulate: Color::WHITE,
                transpose: false,
            }));
        }
        builder.finish();
        assert_eq!(builder.stats.triangles, 4);
        assert_eq!(builder.batches.len(), 1);
        assert_eq!(builder.batches[0].count, 12);
    }

    fn rect_draw(draw: CanvasItemDraw) -> CanvasDraw {
        CanvasDraw {
            viewport: Rid::none(),
            canvas: Rid::none(),
            item: Rid::none(),
            canvas_layer: 0,
            canvas_sublayer: 0,
            z_index: 0,
            draw_index: 0,
            transform: Transform2D::IDENTITY,
            modulate: Color::WHITE,
            draw,
        }
    }
}

#[cfg(test)]
mod gpu_tests {
    use super::*;

    #[test]
    fn canvas_commands_render_to_an_offscreen_texture() {
        let _guard = crate::rendering::test_lock();
        crate::rendering::init_rendering();
        let viewport = scene::viewport_create();
        let canvas = super::super::canvas::canvas_create();
        scene::viewport_set_size(viewport, 64, 64, 1);
        scene::viewport_set_active(viewport, true);
        scene::viewport_attach_canvas(viewport, canvas);
        let item = super::super::canvas::canvas_item_create();
        assert!(super::super::canvas::canvas_item_set_parent(item, canvas));
        super::super::canvas::canvas_item_add_rect(
            item,
            Rect2::from_xywh(0.0, 0.0, 32.0, 64.0),
            Color::RED,
            false,
        );
        super::super::canvas::canvas_item_add_rect(
            item,
            Rect2::from_xywh(32.0, 0.0, 32.0, 64.0),
            Color::BLUE,
            false,
        );
        collect::draw();

        let Some(mut device) = open_device() else {
            return;
        };
        let frame = submit_viewport(&mut device, viewport, ClearColor::new(0.0, 0.0, 0.0, 1.0))
            .expect("submit canvas frame");
        assert_eq!(frame.stats.triangles, 4);
        assert_eq!(frame.stats.skipped_commands, 0);
        let pixels = device
            .texture_data(frame.texture, 0)
            .expect("read GPU frame");
        let at = |x: u32, y: u32| {
            let offset = ((y * frame.width + x) * 4) as usize;
            [
                pixels[offset],
                pixels[offset + 1],
                pixels[offset + 2],
                pixels[offset + 3],
            ]
        };
        assert_eq!(at(8, 32), [255, 0, 0, 255]);
        assert_eq!(at(48, 32), [0, 0, 255, 255]);
        assert_eq!(at(63, 0), [0, 0, 255, 255]);

        super::super::canvas::canvas_item_free(item);
        super::super::canvas::canvas_free(canvas);
        scene::viewport_free(viewport);
        device.free_texture(frame.texture);
    }

    fn open_device() -> Option<RenderingDevice> {
        match RenderingDevice::new() {
            Ok(device) => Some(device),
            Err(error) => {
                eprintln!("skipping GPU test: {error}");
                None
            }
        }
    }
}
