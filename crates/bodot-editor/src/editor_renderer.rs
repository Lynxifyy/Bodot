//! Deterministic editor-shell rendering.
//!
//! Upstream reference: `editor/editor_node.cpp` and the `Control` drawing code
//! in `editor/docks/scene_tree_dock.cpp` and
//! `editor/inspector/editor_inspector.cpp`. Rather than build a widget tree,
//! this module turns the typed layout, scene-tree rows and inspector rows into
//! `RenderingServer` canvas commands. The A3 command buffer then feeds the
//! Vulkan offscreen path unchanged, so the editor needs no private GPU path.

use crate::inspector::InspectorModel;
use crate::layout::{DockId, DockSide, EditorLayout, LayoutPreset};
use crate::scene_tree_dock::SceneTreeDock;
use bodot_core::math::{Color, Rect2, Vector2};
use bodot_core::rid::Rid;
use bodot_core::variant::{Variant, VariantType};
use bodot_drivers::{ClearColor, RenderingDevice};
use bodot_servers::rendering::canvas::CanvasCommand;
use bodot_servers::rendering::gpu_submit::{GpuSubmitError, SubmittedFrame};
use bodot_servers::rendering::{canvas, collect, gpu_submit, scene};

const BACKGROUND: Color = Color::new(0.09, 0.10, 0.12, 1.0);
const PANEL: Color = Color::new(0.14, 0.15, 0.18, 1.0);
const PANEL_ALT: Color = Color::new(0.17, 0.18, 0.21, 1.0);
const HEADER: Color = Color::new(0.21, 0.23, 0.27, 1.0);
const BORDER: Color = Color::new(0.28, 0.30, 0.35, 1.0);
const TEXT: Color = Color::new(0.76, 0.79, 0.84, 1.0);
const TEXT_DIM: Color = Color::new(0.48, 0.51, 0.58, 1.0);
const SELECTED: Color = Color::new(0.22, 0.38, 0.62, 1.0);
const CONTROL: Color = Color::new(0.23, 0.25, 0.30, 1.0);
const ACCENT: Color = Color::new(0.36, 0.62, 0.88, 1.0);

/// One interactive editor region. `minimum` is true for controls that must
/// honour the layout's touch target on Android.
#[derive(Clone, Debug, PartialEq)]
pub struct TouchTarget {
    pub id: String,
    pub rect: Rect2,
    pub minimum: bool,
}

impl TouchTarget {
    pub fn respects(&self, minimum: i32) -> bool {
        let minimum = minimum as f32;
        self.rect.size.x >= minimum && self.rect.size.y >= minimum
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorFrame {
    pub viewport: Rid,
    pub canvas: Rid,
    pub commands: Vec<CanvasCommand>,
    pub hit_targets: Vec<TouchTarget>,
}

impl EditorFrame {
    pub fn draw_count(&self) -> usize {
        self.commands.len()
    }

    /// Checks every target marked as a touch control against `minimum`.
    pub fn minimum_targets_valid(&self, minimum: i32) -> bool {
        self.hit_targets
            .iter()
            .filter(|target| target.minimum)
            .all(|target| target.respects(minimum))
    }
}

/// Owns the viewport, canvas and root item used by the editor shell.
pub struct EditorRenderer {
    viewport: Rid,
    canvas: Rid,
    root: Rid,
}

impl Default for EditorRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorRenderer {
    pub fn new() -> Self {
        let viewport = scene::viewport_create();
        scene::viewport_set_active(viewport, true);
        let canvas = canvas::canvas_create();
        scene::viewport_attach_canvas(viewport, canvas);
        let root = canvas::canvas_item_create();
        canvas::canvas_item_set_parent(root, canvas);
        Self {
            viewport,
            canvas,
            root,
        }
    }

    pub fn viewport(&self) -> Rid {
        self.viewport
    }

    pub fn canvas(&self) -> Rid {
        self.canvas
    }

    pub fn render(
        &mut self,
        layout: &EditorLayout,
        scene_tree: &SceneTreeDock,
        inspector: Option<&InspectorModel>,
    ) -> EditorFrame {
        let safe = layout.safe_area;
        let width = safe.size.x.max(0) as f32;
        let height = safe.size.y.max(0) as f32;
        scene::viewport_set_size(self.viewport, safe.size.x, safe.size.y, 1);
        canvas::canvas_item_clear(self.root);
        canvas::canvas_item_set_transform(self.root, bodot_core::math::Transform2D::IDENTITY);

        draw_rect(self.root, rect(0.0, 0.0, width, height), BACKGROUND);

        let mut hit_targets = Vec::new();
        let mut left = 0.0;
        let mut right = width;
        let mut bottom = height;
        let compact = layout.preset == LayoutPreset::CompactTouch;
        for dock in layout.docks() {
            if !dock.visible {
                continue;
            }
            if dock.collapsed {
                let tab = collapsed_tab(dock.side, left, right, bottom, width, layout);
                draw_rect(self.root, tab, PANEL_ALT);
                draw_rect(
                    self.root,
                    rect(tab.position.x, tab.position.y, tab.size.x, 2.0),
                    ACCENT,
                );
                hit_targets.push(TouchTarget {
                    id: format!("dock:{}", dock.id.as_str()),
                    rect: tab,
                    minimum: true,
                });
                continue;
            }
            let panel = match dock.side {
                DockSide::Left => {
                    let panel = rect(left, 0.0, dock.extent as f32, height);
                    left += dock.extent as f32;
                    panel
                }
                DockSide::Right => {
                    right -= dock.extent as f32;
                    rect(right, 0.0, dock.extent as f32, height)
                }
                DockSide::Bottom => {
                    bottom -= dock.extent as f32;
                    rect(0.0, bottom, width, dock.extent as f32)
                }
            };
            draw_panel(self.root, panel, dock.title, layout.scale);
            let body = rect(
                panel.position.x + 1.0,
                panel.position.y + header_height(layout.scale),
                (panel.size.x - 2.0).max(0.0),
                (panel.size.y - header_height(layout.scale) - 1.0).max(0.0),
            );
            match dock.id {
                DockId::SceneTree => {
                    draw_scene_tree(self.root, body, layout, scene_tree, &mut hit_targets);
                }
                DockId::Inspector => {
                    if let Some(inspector) = inspector {
                        draw_inspector(self.root, body, layout, inspector, &mut hit_targets);
                    }
                }
                _ => draw_placeholder(self.root, body, layout.scale),
            }
        }
        if compact {
            draw_touch_bar(self.root, layout, width, height, &mut hit_targets);
        }

        let commands = canvas::canvas_item_get(self.root)
            .map(|item| item.commands)
            .unwrap_or_default();
        EditorFrame {
            viewport: self.viewport,
            canvas: self.canvas,
            commands,
            hit_targets,
        }
    }

    /// Runs the recorded canvas buffer through the A3 Vulkan path. The frame
    /// is not presented; the caller owns the returned texture.
    pub fn render_offscreen(
        &self,
        device: &mut RenderingDevice,
        clear: ClearColor,
    ) -> Result<SubmittedFrame, GpuSubmitError> {
        collect::draw();
        gpu_submit::submit_viewport(device, self.viewport, clear)
    }
}

impl Drop for EditorRenderer {
    fn drop(&mut self) {
        canvas::canvas_item_free(self.root);
        canvas::canvas_free(self.canvas);
        scene::viewport_free(self.viewport);
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect2 {
    Rect2::new(Vector2::new(x, y), Vector2::new(w.max(0.0), h.max(0.0)))
}

fn draw_rect(item: Rid, rect: Rect2, color: Color) {
    canvas::canvas_item_add_rect(item, rect, color, false);
}

fn draw_line(item: Rid, from: Vector2, to: Vector2, color: Color) {
    canvas::canvas_item_add_line(item, from, to, color, 1.0, false);
}

fn header_height(scale: f32) -> f32 {
    (26.0 * scale).max(18.0)
}

fn draw_panel(item: Rid, panel: Rect2, title: &str, scale: f32) {
    draw_rect(item, panel, PANEL);
    let header = rect(
        panel.position.x,
        panel.position.y,
        panel.size.x,
        header_height(scale),
    );
    draw_rect(item, header, HEADER);
    draw_line(
        item,
        Vector2::new(panel.position.x, panel.position.y + header.size.y),
        Vector2::new(
            panel.position.x + panel.size.x,
            panel.position.y + header.size.y,
        ),
        BORDER,
    );
    let title_width = (title.len() as f32 * 6.0 * scale).min(panel.size.x - 16.0);
    draw_rect(
        item,
        rect(
            panel.position.x + 8.0,
            panel.position.y + (header.size.y - 4.0) * 0.5,
            title_width.max(0.0),
            4.0,
        ),
        TEXT,
    );
}

fn collapsed_tab(
    side: DockSide,
    left: f32,
    right: f32,
    bottom: f32,
    width: f32,
    layout: &EditorLayout,
) -> Rect2 {
    let size = layout.min_touch_target as f32;
    match side {
        DockSide::Left => rect(left, 0.0, size, size),
        DockSide::Right => rect((right - size).max(0.0), 0.0, size, size),
        DockSide::Bottom => rect(
            (width - size).max(0.0),
            (bottom - size).max(0.0),
            size,
            size,
        ),
    }
}

fn draw_scene_tree(
    item: Rid,
    body: Rect2,
    layout: &EditorLayout,
    dock: &SceneTreeDock,
    hit_targets: &mut Vec<TouchTarget>,
) {
    let compact = layout.preset == LayoutPreset::CompactTouch;
    let row_height = if compact {
        layout.min_touch_target as f32
    } else {
        (22.0 * layout.scale).max(14.0)
    };
    let indent = 10.0 * layout.scale;
    let mut y = body.position.y;
    for row in dock.rows() {
        if y + row_height > body.position.y + body.size.y {
            break;
        }
        let row_rect = rect(body.position.x, y, body.size.x, row_height);
        if row.selected {
            draw_rect(item, row_rect, SELECTED);
        }
        let x = body.position.x + 6.0 + row.depth as f32 * indent;
        if row.has_children {
            let marker = rect(x, y + (row_height - 8.0) * 0.5, 8.0, 8.0);
            draw_rect(item, marker, if row.expanded { TEXT } else { TEXT_DIM });
        }
        let icon = rect(x + indent, y + (row_height - 10.0) * 0.5, 10.0, 10.0);
        draw_rect(item, icon, ACCENT);
        let label = rect(
            x + indent * 2.0 + 2.0,
            y + (row_height - 4.0) * 0.5,
            (body.size.x - (x + indent * 2.0))
                .max(0.0)
                .min(150.0 * layout.scale),
            4.0,
        );
        draw_rect(item, label, if row.selected { Color::WHITE } else { TEXT });
        hit_targets.push(TouchTarget {
            id: format!("scene-row:{}", row.node),
            rect: row_rect,
            minimum: compact,
        });
        y += row_height;
    }
}

fn draw_inspector(
    item: Rid,
    body: Rect2,
    layout: &EditorLayout,
    inspector: &InspectorModel,
    hit_targets: &mut Vec<TouchTarget>,
) {
    let compact = layout.preset == LayoutPreset::CompactTouch;
    let row_height = if compact {
        layout.min_touch_target as f32
    } else {
        (22.0 * layout.scale).max(14.0)
    };
    let mut y = body.position.y;
    for (index, row) in inspector.rows().iter().enumerate() {
        if y + row_height > body.position.y + body.size.y {
            break;
        }
        if index % 2 == 1 {
            draw_rect(
                item,
                rect(body.position.x, y, body.size.x, row_height - 1.0),
                PANEL_ALT,
            );
        }
        let label_width = (body.size.x * 0.48).max(24.0);
        draw_rect(
            item,
            rect(
                body.position.x + 6.0,
                y + (row_height - 4.0) * 0.5,
                label_width,
                4.0,
            ),
            if row.read_only { TEXT_DIM } else { TEXT },
        );
        let value_x = body.position.x + label_width + 10.0;
        let value_width = (body.size.x - label_width - 16.0).max(20.0);
        let control_height = if compact {
            row_height
        } else {
            (16.0 * layout.scale).max(8.0).min(row_height - 2.0)
        };
        let value_rect = rect(
            value_x,
            y + (row_height - control_height).max(0.0) * 0.5,
            value_width,
            control_height,
        );
        match row.info.type_ {
            VariantType::Bool => {
                let side = value_rect.size.y.min(16.0 * layout.scale);
                let checked = row.value.as_bool();
                draw_rect(
                    item,
                    rect(value_rect.position.x, value_rect.position.y, side, side),
                    CONTROL,
                );
                if checked {
                    draw_rect(
                        item,
                        rect(
                            value_rect.position.x + side * 0.25,
                            value_rect.position.y + side * 0.25,
                            side * 0.5,
                            side * 0.5,
                        ),
                        ACCENT,
                    );
                }
            }
            VariantType::Int | VariantType::Float => {
                draw_rect(item, value_rect, CONTROL);
                draw_line(
                    item,
                    Vector2::new(
                        value_rect.position.x + value_rect.size.x - 14.0,
                        value_rect.position.y,
                    ),
                    Vector2::new(
                        value_rect.position.x + value_rect.size.x - 14.0,
                        value_rect.position.y + value_rect.size.y,
                    ),
                    BORDER,
                );
            }
            VariantType::Color => {
                let color = match &row.value {
                    Variant::Color(color) => *color,
                    _ => CONTROL,
                };
                draw_rect(item, value_rect, color);
            }
            VariantType::Vector2 => {
                let half = value_rect.size.x * 0.5 - 2.0;
                draw_rect(
                    item,
                    rect(
                        value_rect.position.x,
                        value_rect.position.y,
                        half,
                        value_rect.size.y,
                    ),
                    CONTROL,
                );
                draw_rect(
                    item,
                    rect(
                        value_rect.position.x + half + 4.0,
                        value_rect.position.y,
                        half,
                        value_rect.size.y,
                    ),
                    CONTROL,
                );
            }
            VariantType::Vector3 => {
                let third = value_rect.size.x / 3.0 - 2.0;
                for i in 0..3 {
                    draw_rect(
                        item,
                        rect(
                            value_rect.position.x + i as f32 * (third + 3.0),
                            value_rect.position.y,
                            third,
                            value_rect.size.y,
                        ),
                        CONTROL,
                    );
                }
            }
            _ => draw_rect(item, value_rect, CONTROL),
        }
        hit_targets.push(TouchTarget {
            id: format!("inspector:{}", row.info.name.as_str()),
            rect: value_rect,
            minimum: compact,
        });
        y += row_height;
    }
}

fn draw_placeholder(item: Rid, body: Rect2, scale: f32) {
    for i in 0..4 {
        let y = body.position.y + 10.0 + i as f32 * 16.0 * scale;
        draw_rect(
            item,
            rect(body.position.x + 8.0, y, (body.size.x - 16.0).max(0.0), 4.0),
            TEXT_DIM,
        );
    }
}

fn draw_touch_bar(
    item: Rid,
    layout: &EditorLayout,
    width: f32,
    height: f32,
    hit_targets: &mut Vec<TouchTarget>,
) {
    let bar_height = layout.min_touch_target as f32 + 4.0;
    let y = (height - bar_height).max(0.0);
    draw_rect(item, rect(0.0, y, width, bar_height), HEADER);
    let labels = ["2D", "3D", "Script", "Asset", "Scene"];
    let button_width = width / labels.len() as f32;
    for (index, label) in labels.iter().enumerate() {
        let x = index as f32 * button_width;
        let button = rect(
            x + 2.0,
            y + 2.0,
            (button_width - 4.0).max(0.0),
            (bar_height - 4.0).max(0.0),
        );
        draw_rect(item, button, PANEL_ALT);
        draw_rect(
            item,
            rect(
                button.position.x + 8.0,
                button.position.y + button.size.y * 0.5 - 2.0,
                (label.len() as f32 * 5.0).min(button.size.x - 16.0),
                4.0,
            ),
            TEXT,
        );
        hit_targets.push(TouchTarget {
            id: format!("touch-bar:{label}"),
            rect: button,
            minimum: true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::EditorLayout;
    use crate::scene_session::SceneSession;
    use bodot_core::math::Rect2i;
    use bodot_platform::android::{DisplayCutout, DisplayMetrics, EdgeInsets, WindowInsets};
    use bodot_scene::init_scene_classes;

    fn id(handle: &bodot_core::object::ObjectHandle) -> u64 {
        handle.lock().unwrap().get_instance_id().get_id()
    }

    fn scene_and_dock() -> (SceneSession, SceneTreeDock) {
        init_scene_classes();
        let mut session = SceneSession::new();
        session.create_scene(None, "Node2D", "Root").unwrap();
        let root = id(&session.active_root().unwrap());
        session.add_child(root, "Node2D", "Player").unwrap();
        session.add_child(root, "Node", "Camera").unwrap();
        let mut dock = SceneTreeDock::new();
        dock.rebuild(&session);
        (session, dock)
    }

    #[test]
    fn desktop_layout_emits_dock_tree_and_inspector_commands() {
        let _guard = crate::test_serial();
        let (session, dock) = scene_and_dock();
        let root = session.active_root().unwrap();
        let inspector = InspectorModel::inspect(&root).unwrap();
        let layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let mut renderer = EditorRenderer::new();
        let frame = renderer.render(&layout, &dock, Some(&inspector));
        assert!(!frame.commands.is_empty());
        assert!(frame.draw_count() > 10);
        assert!(frame
            .hit_targets
            .iter()
            .any(|target| target.id.starts_with("scene-row:")));
        assert!(frame
            .hit_targets
            .iter()
            .any(|target| target.id.starts_with("inspector:")));

        let again = renderer.render(&layout, &dock, Some(&inspector));
        assert_eq!(frame.commands, again.commands);
        assert_eq!(frame.hit_targets, again.hit_targets);
    }

    #[test]
    fn compact_touch_bar_respects_48dp_targets() {
        let _guard = crate::test_serial();
        let (session, dock) = scene_and_dock();
        let root = session.active_root().unwrap();
        let inspector = InspectorModel::inspect(&root).unwrap();
        let metrics = DisplayMetrics::new(1080, 2400, 420);
        let insets = WindowInsets::new(
            EdgeInsets::new(0, 120, 0, 80),
            DisplayCutout::new(EdgeInsets::new(0, 120, 0, 0), Vec::new()),
        );
        let layout = EditorLayout::compact_android(metrics, insets, 1.0);
        let mut renderer = EditorRenderer::new();
        let frame = renderer.render(&layout, &dock, Some(&inspector));
        assert!(!frame.commands.is_empty());
        assert!(frame.minimum_targets_valid(layout.min_touch_target));
        assert!(frame
            .hit_targets
            .iter()
            .any(|target| target.id == "touch-bar:2D"));
        for target in frame.hit_targets.iter().filter(|target| target.minimum) {
            assert!(
                target.respects(layout.min_touch_target),
                "{} is smaller than {}: {:?}",
                target.id,
                layout.min_touch_target,
                target.rect
            );
        }
    }
}
