//! Headless draw traversal and the recorded command buffer.
//!
//! `draw` mirrors the per-viewport work of `RenderingServerDefault::draw`:
//! 3D instances are culled against the viewport camera first, then canvas
//! layers are flattened in layer/sublayer/Z order. The resulting buffer is
//! deterministic so it can be compared byte-for-byte in tests and consumed by
//! the Vulkan backend without another scene traversal.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

use bodot_core::math::{Aabb, Color, Projection, Transform2D, Transform3D, Vector4};
use bodot_core::rid::Rid;

use super::camera;
use super::canvas::{self, WHITE};
use super::command::{CanvasDraw, CanvasItemDraw, RenderCommand, SceneInstanceDraw};
use super::scene::{self, CanvasAttachment, InstanceInfo, ViewportInfo};

fn buffer() -> &'static RwLock<Vec<RenderCommand>> {
    static BUFFER: OnceLock<RwLock<Vec<RenderCommand>>> = OnceLock::new();
    BUFFER.get_or_init(|| RwLock::new(Vec::new()))
}

static FRAME: AtomicU64 = AtomicU64::new(0);

pub fn frame_number() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    buffer().write().unwrap_or_else(|e| e.into_inner()).clear();
    FRAME.store(0, Ordering::Relaxed);
}

/// Rebuilds the recorded command buffer for every active viewport.
pub fn draw() {
    let mut commands = Vec::new();
    let mut viewports = scene::viewport_ids();
    viewports.sort();
    for viewport_id in viewports {
        let Some(viewport) = scene::viewport_get(viewport_id) else {
            continue;
        };
        if !viewport.active {
            continue;
        }
        collect_scene(viewport_id, &viewport, &mut commands);
        collect_canvases(viewport_id, &viewport, &mut commands);
    }
    *buffer().write().unwrap_or_else(|e| e.into_inner()) = commands;
    FRAME.fetch_add(1, Ordering::Relaxed);
}

/// `RenderingServer::force_draw`. Swapping buffers and advancing the frame step
/// are presentation concerns; the headless recorder always rebuilds the frame.
pub fn force_draw(_swap_buffers: bool, _frame_step: f64) {
    draw();
}

pub fn command_buffer() -> Vec<RenderCommand> {
    buffer().read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn command_count() -> usize {
    buffer().read().unwrap_or_else(|e| e.into_inner()).len()
}

pub fn has(rid: Rid) -> bool {
    super::canvas::canvas_contains(rid)
        || super::canvas::canvas_item_contains(rid)
        || super::scene::viewport_contains(rid)
        || super::scene::scenario_contains(rid)
        || super::scene::instance_contains(rid)
        || super::scene::mesh_contains(rid)
        || camera::camera_contains(rid)
}

/// Frees any render RID. Dependencies are detached before the table entry is
/// removed, so no other record keeps a pointer to a freed object.
pub fn free_rid(rid: Rid) -> bool {
    if super::canvas::canvas_item_free(rid) {
        return true;
    }
    if super::canvas::canvas_free(rid) {
        return true;
    }
    if super::scene::viewport_free(rid) {
        return true;
    }
    if super::scene::scenario_free(rid) {
        return true;
    }
    if super::scene::instance_free(rid) {
        return true;
    }
    if super::scene::free_camera(rid) {
        return true;
    }
    super::scene::mesh_free(rid)
}

fn collect_canvases(viewport_id: Rid, viewport: &ViewportInfo, out: &mut Vec<RenderCommand>) {
    let mut attached: Vec<(Rid, CanvasAttachment)> = viewport
        .canvases
        .iter()
        .map(|(rid, attachment)| (*rid, attachment.clone()))
        .collect();
    attached.sort_by_key(|(rid, attachment)| (attachment.layer, attachment.sublayer, *rid));
    for (canvas_id, attachment) in attached {
        let Some(canvas) = canvas::canvas_get(canvas_id) else {
            continue;
        };
        let mut collector = CanvasCollector {
            viewport: viewport_id,
            canvas: canvas_id,
            layer: attachment.layer,
            sublayer: attachment.sublayer,
            base_transform: viewport.global_canvas_transform * attachment.transform,
            cull_mask: viewport.canvas_cull_mask,
            pending: Vec::new(),
            sequence: 0,
        };
        for root in canvas.items {
            collector.walk(root, Transform2D::IDENTITY, 0, WHITE);
        }
        collector
            .pending
            .sort_by_key(|entry| (entry.z_index, entry.draw_index, entry.sequence));
        out.extend(
            collector
                .pending
                .into_iter()
                .map(|entry| RenderCommand::Canvas(entry.draw)),
        );
    }
}

struct PendingCanvas {
    z_index: i32,
    draw_index: i32,
    sequence: usize,
    draw: CanvasDraw,
}

struct CanvasCollector {
    viewport: Rid,
    canvas: Rid,
    layer: i32,
    sublayer: i32,
    base_transform: Transform2D,
    cull_mask: u32,
    pending: Vec<PendingCanvas>,
    sequence: usize,
}

impl CanvasCollector {
    fn walk(
        &mut self,
        item_id: Rid,
        parent_transform: Transform2D,
        parent_z: i32,
        parent_modulate: Color,
    ) {
        let Some(item) = canvas::canvas_item_get(item_id) else {
            return;
        };
        if !item.visible || item.visibility_layer & self.cull_mask == 0 {
            return;
        }
        let modulate = mul_color(item.modulate, parent_modulate);
        if modulate.a < 0.007 {
            return;
        }
        let z_index = if item.z_as_relative {
            (parent_z + item.z_index).clamp(canvas::Z_MIN, canvas::Z_MAX)
        } else {
            item.z_index.clamp(canvas::Z_MIN, canvas::Z_MAX)
        };
        let transform = parent_transform * item.transform;
        let self_modulate = mul_color(item.self_modulate, modulate);
        let item_transform = self.base_transform * transform;
        let sequence = self.sequence;
        self.sequence += 1;

        for command in &item.commands {
            let draw = command.draw.clone();
            self.pending.push(PendingCanvas {
                z_index,
                draw_index: item.draw_index,
                sequence,
                draw: CanvasDraw {
                    viewport: self.viewport,
                    canvas: self.canvas,
                    item: item_id,
                    canvas_layer: self.layer,
                    canvas_sublayer: self.sublayer,
                    z_index,
                    draw_index: item.draw_index,
                    transform: item_transform * command.transform,
                    modulate: self_modulate,
                    draw: modulate_draw(draw, self_modulate),
                },
            });
        }

        for child in &item.children {
            self.walk(*child, transform, z_index, modulate);
        }
    }
}

fn mul_color(a: Color, b: Color) -> Color {
    Color::new(a.r * b.r, a.g * b.g, a.b * b.b, a.a * b.a)
}

fn modulate_draw(draw: CanvasItemDraw, modulate: Color) -> CanvasItemDraw {
    match draw {
        CanvasItemDraw::Rect {
            rect,
            color,
            antialiased,
        } => CanvasItemDraw::Rect {
            rect,
            color: mul_color(color, modulate),
            antialiased,
        },
        CanvasItemDraw::Line {
            from,
            to,
            color,
            width,
            antialiased,
        } => CanvasItemDraw::Line {
            from,
            to,
            color: mul_color(color, modulate),
            width,
            antialiased,
        },
        CanvasItemDraw::TextureRect {
            rect,
            texture,
            tile,
            modulate: command_modulate,
            transpose,
        } => CanvasItemDraw::TextureRect {
            rect,
            texture,
            tile,
            modulate: mul_color(command_modulate, modulate),
            transpose,
        },
        CanvasItemDraw::TextureRectRegion {
            rect,
            texture,
            source,
            modulate: command_modulate,
            transpose,
            clip_uv,
        } => CanvasItemDraw::TextureRectRegion {
            rect,
            texture,
            source,
            modulate: mul_color(command_modulate, modulate),
            transpose,
            clip_uv,
        },
        CanvasItemDraw::Mesh {
            mesh,
            transform,
            modulate: command_modulate,
            texture,
        } => CanvasItemDraw::Mesh {
            mesh,
            transform,
            modulate: mul_color(command_modulate, modulate),
            texture,
        },
        CanvasItemDraw::Polygon {
            points,
            colors,
            uvs,
            texture,
        } => CanvasItemDraw::Polygon {
            points,
            colors: colors
                .into_iter()
                .map(|color| mul_color(color, modulate))
                .collect(),
            uvs,
            texture,
        },
    }
}

fn collect_scene(viewport_id: Rid, viewport: &ViewportInfo, out: &mut Vec<RenderCommand>) {
    if !viewport.scenario.is_valid() || !viewport.camera.is_valid() {
        return;
    }
    let Some(scenario) = scene::scenario_get(viewport.scenario) else {
        return;
    };
    let Some(camera) = camera::camera_get(viewport.camera) else {
        return;
    };
    let view = camera.transform;
    let camera_world = view.affine_inverse();
    let view_projection = mul_projection(camera.projection, view.as_projection());
    let mut visible = Vec::new();
    for instance_id in scenario.instances {
        let Some(instance) = scene::instance_get(instance_id) else {
            continue;
        };
        if !is_visible(&instance, viewport.camera, &view_projection) {
            continue;
        }
        let distance = camera_world
            .origin
            .distance_squared_to(instance.transform.origin);
        visible.push((distance, instance_id, instance));
    }
    visible.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.get_id().cmp(&b.1.get_id()))
    });
    for (distance, instance_id, instance) in visible {
        out.push(RenderCommand::SceneInstance(SceneInstanceDraw {
            viewport: viewport_id,
            scenario: viewport.scenario,
            instance: instance_id,
            base: instance.base,
            transform: instance.transform,
            aabb: instance.cull_aabb(),
            layer_mask: instance.layers,
            distance,
        }));
    }
}

fn is_visible(instance: &InstanceInfo, camera_id: Rid, view_projection: &Projection) -> bool {
    let Some(camera) = camera::camera_get(camera_id) else {
        return false;
    };
    if !instance.visible
        || !instance.scenario.is_valid()
        || !instance.base.is_valid()
        || !scene::mesh_contains(instance.base)
        || instance.layers & camera.cull_mask == 0
    {
        return false;
    }
    let Some(aabb) = instance.cull_aabb() else {
        return true;
    };
    !aabb_outside_frustum(aabb, instance.transform, view_projection)
}

fn mul_projection(a: Projection, b: Projection) -> Projection {
    Projection {
        columns: [
            a.xform(b.columns[0]),
            a.xform(b.columns[1]),
            a.xform(b.columns[2]),
            a.xform(b.columns[3]),
        ],
    }
}

/// Returns `true` only when all eight AABB corners lie outside one frustum
/// plane. That is the conservative rejection `RendererSceneCull` performs using
/// its `Frustum` planes.
fn aabb_outside_frustum(aabb: Aabb, transform: Transform3D, view_projection: &Projection) -> bool {
    let min = aabb.position;
    let max = aabb.position + aabb.size;
    let mut all_left = true;
    let mut all_right = true;
    let mut all_bottom = true;
    let mut all_top = true;
    let mut all_near = true;
    let mut all_far = true;
    for i in 0..8 {
        let corner = bodot_core::math::Vector3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        );
        let world = transform * corner;
        let clip = view_projection.xform(Vector4::new(world.x, world.y, world.z, 1.0));
        all_left &= clip.x < -clip.w;
        all_right &= clip.x > clip.w;
        all_bottom &= clip.y < -clip.w;
        all_top &= clip.y > clip.w;
        all_near &= clip.z < -clip.w;
        all_far &= clip.z > clip.w;
    }
    all_left || all_right || all_bottom || all_top || all_near || all_far
}
