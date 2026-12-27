//! A3 draw commands translated into a real Vulkan frame.
//!
//! `collect::draw` records final canvas draws without touching a GPU. This
//! module consumes that buffer for one viewport and records the equivalent
//! triangles on `RenderingDevice`: rectangles, lines and polygons are
//! tessellated in command order, then submitted into an offscreen RGBA8
//! texture. Commands that need data A3 does not record yet (textured canvas
//! items and 3D mesh surfaces) are counted and skipped rather than drawn with
//! placeholder geometry.
//!
//! Upstream path: `servers/rendering/renderer_canvas_cull.cpp` builds canvas
//! batches and `servers/rendering/renderer_rd/renderer_canvas_render_rd.cpp`
//! turns them into RD draw lists.

use std::fmt;

use bodot_core::math::{Color, Vector2};
use bodot_core::rid::Rid;
use bodot_drivers::{
    BufferMemory, BufferUsage, ClearColor, CullMode, DataFormat, DeviceError, PipelineDescriptor,
    Primitive, RenderingDevice, ShaderStageCode, TextureId, TextureUsage, VertexAttribute,
    VertexFormat,
};

use super::collect;
use super::command::{CanvasDraw, CanvasItemDraw, RenderCommand};
use super::scene;

const CANVAS_VERTEX: &[u8] = include_bytes!("../../shaders/canvas2d.vert.spv");
const CANVAS_FRAGMENT: &[u8] = include_bytes!("../../shaders/canvas2d.frag.spv");

/// One rendered vertex: screen-normalized position and RGBA colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct CanvasVertex {
    position: [f32; 2],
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

/// Executes the A3 command buffer for `viewport` into a new offscreen texture.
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
    let commands = collect::command_buffer();
    let mut builder = VertexBuilder::new(viewport, width, height);
    for command in &commands {
        match command {
            RenderCommand::Canvas(draw) if draw.viewport == viewport => builder.canvas(draw),
            RenderCommand::Canvas(_) => {}
            RenderCommand::SceneInstance(_) => builder.stats.skipped_commands += 1,
        }
    }

    let texture = device.create_texture(bodot_drivers::TextureFormat::rgba8(
        width,
        height,
        TextureUsage::COLOR_ATTACHMENT | TextureUsage::CAN_COPY_FROM,
    ))?;
    if builder.vertices.is_empty() {
        // Still clear the target so callers get the requested background.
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
                offset: 8,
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

struct VertexBuilder {
    viewport: Rid,
    width: f32,
    height: f32,
    vertices: Vec<CanvasVertex>,
    stats: SubmitStats,
}

impl VertexBuilder {
    fn new(viewport: Rid, width: u32, height: u32) -> Self {
        Self {
            viewport,
            width: width as f32,
            height: height as f32,
            vertices: Vec::new(),
            stats: SubmitStats::default(),
        }
    }

    fn canvas(&mut self, draw: &CanvasDraw) {
        debug_assert_eq!(draw.viewport, self.viewport);
        match &draw.draw {
            CanvasItemDraw::Rect { rect, color, .. } => {
                let rect = rect.abs();
                let origin = rect.position;
                let end = rect.position + rect.size;
                let points = [
                    origin,
                    Vector2::new(end.x, origin.y),
                    end,
                    Vector2::new(origin.x, end.y),
                ];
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
                self.push_polygon_screen(&points, *color);
            }
            CanvasItemDraw::Polygon { points, colors, .. } => {
                if points.len() < 3 {
                    return;
                }
                let transformed: Vec<Vector2> = points
                    .iter()
                    .map(|point| draw.transform.xform(*point))
                    .collect();
                let fallback = Color::new(1.0, 1.0, 1.0, 1.0);
                for index in 1..transformed.len() - 1 {
                    let triangle = [
                        (transformed[0], colors.first().copied().unwrap_or(fallback)),
                        (
                            transformed[index],
                            colors.get(index).copied().unwrap_or(fallback),
                        ),
                        (
                            transformed[index + 1],
                            colors.get(index + 1).copied().unwrap_or(fallback),
                        ),
                    ];
                    self.triangle_screen(&triangle);
                }
            }
            CanvasItemDraw::TextureRect { .. }
            | CanvasItemDraw::TextureRectRegion { .. }
            | CanvasItemDraw::Mesh { .. } => self.stats.skipped_commands += 1,
        }
    }

    fn quad(&mut self, draw: &CanvasDraw, points: &[Vector2; 4], color: Color) {
        let transformed: Vec<Vector2> = points
            .iter()
            .map(|point| draw.transform.xform(*point))
            .collect();
        self.push_polygon_screen(&transformed, color);
    }

    fn push_polygon_screen(&mut self, points: &[Vector2], color: Color) {
        if points.len() < 3 {
            return;
        }
        for index in 1..points.len() - 1 {
            let triangle = [
                (points[0], color),
                (points[index], color),
                (points[index + 1], color),
            ];
            self.triangle_screen(&triangle);
        }
    }

    fn triangle_screen(&mut self, triangle: &[(Vector2, Color); 3]) {
        for (point, color) in triangle {
            self.vertices.push(CanvasVertex {
                position: self.ndc(*point),
                color: [color.r, color.g, color.b, color.a],
            });
        }
        self.stats.triangles += 1;
    }

    fn ndc(&self, point: Vector2) -> [f32; 2] {
        [
            point.x / self.width * 2.0 - 1.0,
            1.0 - point.y / self.height * 2.0,
        ]
    }
}

fn encode_vertices(vertices: &[CanvasVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(std::mem::size_of_val(vertices));
    for vertex in vertices {
        for value in vertex.position {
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
    use bodot_core::math::{Rect2, Transform2D};

    #[test]
    fn ndc_conversion_flips_the_canvas_y_axis() {
        let builder = VertexBuilder::new(Rid::none(), 64, 32);
        assert_eq!(builder.ndc(Vector2::ZERO), [-1.0, 1.0]);
        assert_eq!(builder.ndc(Vector2::new(64.0, 32.0)), [1.0, -1.0]);
        assert_eq!(builder.ndc(Vector2::new(32.0, 16.0)), [0.0, 0.0]);
    }

    #[test]
    fn rect_with_identity_transform_becomes_two_triangles() {
        let mut builder = VertexBuilder::new(Rid::none(), 64, 64);
        let draw = CanvasDraw {
            viewport: Rid::none(),
            canvas: Rid::none(),
            item: Rid::none(),
            canvas_layer: 0,
            canvas_sublayer: 0,
            z_index: 0,
            draw_index: 0,
            transform: Transform2D::IDENTITY,
            modulate: Color::WHITE,
            draw: CanvasItemDraw::Rect {
                rect: Rect2::from_xywh(0.0, 0.0, 32.0, 32.0),
                color: Color::RED,
                antialiased: false,
            },
        };
        builder.canvas(&draw);
        assert_eq!(builder.stats.triangles, 2);
        assert_eq!(builder.vertices.len(), 6);
        assert_eq!(builder.stats.skipped_commands, 0);
    }

    #[test]
    fn textured_commands_are_counted_not_faked() {
        let mut builder = VertexBuilder::new(Rid::none(), 64, 64);
        let draw = CanvasDraw {
            viewport: Rid::none(),
            canvas: Rid::none(),
            item: Rid::none(),
            canvas_layer: 0,
            canvas_sublayer: 0,
            z_index: 0,
            draw_index: 0,
            transform: Transform2D::IDENTITY,
            modulate: Color::WHITE,
            draw: CanvasItemDraw::TextureRect {
                rect: Rect2::from_xywh(0.0, 0.0, 32.0, 32.0),
                texture: Rid::none(),
                tile: false,
                modulate: Color::WHITE,
                transpose: false,
            },
        };
        builder.canvas(&draw);
        assert_eq!(builder.stats.triangles, 0);
        assert_eq!(builder.stats.skipped_commands, 1);
    }
}

#[cfg(test)]
mod gpu_tests {
    use super::*;
    use bodot_core::math::Rect2;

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

    #[test]
    fn unknown_viewport_is_reported() {
        let _guard = crate::rendering::test_lock();
        let Some(mut device) = open_device() else {
            return;
        };
        let error = submit_viewport(
            &mut device,
            Rid::from(0xFFFF_FFFF_0000_0001),
            ClearColor::new(0.0, 0.0, 0.0, 1.0),
        )
        .unwrap_err();
        assert!(matches!(error, GpuSubmitError::UnknownViewport(_)));
    }

    #[test]
    fn empty_viewport_is_reported() {
        let _guard = crate::rendering::test_lock();
        let Some(mut device) = open_device() else {
            return;
        };
        crate::rendering::init_rendering();
        let viewport = scene::viewport_create();
        let error = submit_viewport(&mut device, viewport, ClearColor::new(0.0, 0.0, 0.0, 1.0))
            .unwrap_err();
        assert!(matches!(error, GpuSubmitError::EmptyViewport(_)));
        scene::viewport_free(viewport);
    }
}
