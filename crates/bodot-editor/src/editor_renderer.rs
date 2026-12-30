//! Deterministic editor-shell rendering.
//!
//! Upstream reference: `editor/editor_node.cpp` and the `Control` drawing code
//! in `editor/docks/scene_tree_dock.cpp` and
//! `editor/inspector/editor_inspector.cpp`. Rather than build a widget tree,
//! this module turns the typed layout, scene-tree rows and inspector rows into
//! `RenderingServer` canvas commands. The A3 command buffer then feeds the
//! Vulkan offscreen path unchanged, so the editor needs no private GPU path.

use crate::editor_text::{self, TextRun};
use crate::inspector::InspectorModel;
use crate::layout::{DockId, DockSide, EditorLayout, LayoutPreset, MainScreen};
use crate::scene_tree_dock::SceneTreeDock;
use crate::script_editor::ScriptEditor;
use crate::viewport_render;
use crate::viewports::EditorViewports;
use bodot_core::math::{Color, Rect2, Vector2};
use bodot_core::rid::Rid;
use bodot_core::variant::{Variant, VariantType};
use bodot_drivers::ClearColor;
use bodot_servers::rendering::canvas::CanvasCommand;
use bodot_servers::rendering::gpu_storage::{self, GpuStorageError};
use bodot_servers::rendering::gpu_submit::RenderedFrame;
use bodot_servers::rendering::{canvas, collect, scene};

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
const SCRIPT_ERROR: Color = Color::new(0.48, 0.13, 0.15, 0.55);
const SCRIPT_WARNING: Color = Color::new(0.42, 0.34, 0.08, 0.55);
const SCRIPT_GUTTER: Color = Color::new(0.11, 0.12, 0.15, 1.0);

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
    pub viewport_rect: Rect2,
    pub commands: Vec<CanvasCommand>,
    /// Commands emitted only by the main 2D/3D viewport, in draw order.
    pub viewport_commands: Vec<CanvasCommand>,
    pub hit_targets: Vec<TouchTarget>,
    pub text_runs: Vec<TextRun>,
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
    viewports: EditorViewports,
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
            viewports: EditorViewports::default(),
        }
    }
    pub fn viewports(&self) -> &EditorViewports {
        &self.viewports
    }
    pub fn viewports_mut(&mut self) -> &mut EditorViewports {
        &mut self.viewports
    }

    /// Re-centres the gizmo on the session's selected node before a frame.
    pub fn sync_viewports(&mut self, session: &crate::scene_session::SceneSession) {
        self.viewports.sync_from_session(session);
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
        self.render_with_script(layout, scene_tree, inspector, None)
    }

    /// Renders the shell with an optional script editor for the Script main
    /// screen. Keeping the four-argument form on `render` preserves the frame
    /// goldens that only exercise the 2D and 3D viewports.
    pub fn render_with_script(
        &mut self,
        layout: &EditorLayout,
        scene_tree: &SceneTreeDock,
        inspector: Option<&InspectorModel>,
        script_editor: Option<&ScriptEditor>,
    ) -> EditorFrame {
        let safe = layout.safe_area;
        let width = safe.size.x.max(0) as f32;
        let height = safe.size.y.max(0) as f32;
        scene::viewport_set_size(self.viewport, safe.size.x, safe.size.y, 1);
        canvas::canvas_item_clear(self.root);
        canvas::canvas_item_set_transform(self.root, bodot_core::math::Transform2D::IDENTITY);

        draw_rect(self.root, rect(0.0, 0.0, width, height), BACKGROUND);

        let viewport_rect = Rect2::from(layout.viewport_rect());
        self.viewports.set_viewport_size(viewport_rect.size);
        let viewport_start = self.root_command_count();
        viewport_render::draw_viewport(self.root, viewport_rect, layout, &self.viewports);

        let mut hit_targets = Vec::new();
        let mut text_runs = Vec::new();
        if layout.main_screen == MainScreen::Script {
            match script_editor {
                Some(editor) => draw_script_editor(
                    self.root,
                    viewport_rect,
                    layout,
                    editor,
                    &mut hit_targets,
                    &mut text_runs,
                ),
                None => draw_placeholder(viewport_rect, layout.scale, &mut text_runs),
            }
        }
        let viewport_end = self.root_command_count();

        if matches!(layout.main_screen, MainScreen::View2D | MainScreen::View3D) {
            draw_transform_toolbar(
                self.root,
                viewport_rect,
                layout,
                &self.viewports,
                &mut hit_targets,
                &mut text_runs,
            );
        }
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
            draw_panel(self.root, panel, dock.title, layout.scale, &mut text_runs);
            if let Some(splitter) = layout.splitter_rect(dock.id) {
                hit_targets.push(TouchTarget {
                    id: format!("splitter:{}", dock.id.as_str()),
                    rect: rect(
                        splitter.position.x as f32,
                        splitter.position.y as f32,
                        splitter.size.x as f32,
                        splitter.size.y as f32,
                    ),
                    minimum: false,
                });
            }
            let body = rect(
                panel.position.x + 1.0,
                panel.position.y + header_height(layout.scale),
                (panel.size.x - 2.0).max(0.0),
                (panel.size.y - header_height(layout.scale) - 1.0).max(0.0),
            );
            match dock.id {
                DockId::SceneTree => {
                    draw_scene_tree(
                        self.root,
                        body,
                        layout,
                        scene_tree,
                        &mut hit_targets,
                        &mut text_runs,
                    );
                }
                DockId::Inspector => {
                    if let Some(inspector) = inspector {
                        draw_inspector(
                            self.root,
                            body,
                            layout,
                            inspector,
                            &mut hit_targets,
                            &mut text_runs,
                        );
                    }
                }
                _ => draw_placeholder(body, layout.scale, &mut text_runs),
            }
        }
        if compact {
            draw_touch_bar(
                self.root,
                layout,
                width,
                height,
                &mut hit_targets,
                &mut text_runs,
            );
        }
        if let Some(texture) = editor_text::atlas_texture() {
            for run in &text_runs {
                for glyph in &run.glyphs {
                    canvas::canvas_item_add_texture_rect_region(
                        self.root, glyph.rect, texture, glyph.uv, run.color, false, false,
                    );
                }
            }
        }

        let commands = canvas::canvas_item_get(self.root)
            .map(|item| item.commands)
            .unwrap_or_default();
        let viewport_commands = commands[viewport_start..viewport_end].to_vec();
        EditorFrame {
            viewport: self.viewport,
            canvas: self.canvas,
            viewport_rect,
            commands,
            viewport_commands,
            hit_targets,
            text_runs,
        }
    }

    fn root_command_count(&self) -> usize {
        canvas::canvas_item_get(self.root)
            .map(|item| item.commands.len())
            .unwrap_or(0)
    }

    /// Runs the recorded canvas buffer through the A3 Vulkan path with the
    /// resident RenderingServer textures. Pixels are read back and transient
    /// GPU resources are freed before this returns.
    pub fn render_offscreen(&self, clear: ClearColor) -> Result<RenderedFrame, GpuStorageError> {
        collect::draw();
        gpu_storage::render_viewport(self.viewport, clear)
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

pub(crate) fn draw_rect(item: Rid, rect: Rect2, color: Color) {
    canvas::canvas_item_add_rect(item, rect, color, false);
}

pub(crate) fn draw_line(item: Rid, from: Vector2, to: Vector2, color: Color) {
    canvas::canvas_item_add_line(item, from, to, color, 1.0, false);
}

fn header_height(scale: f32) -> f32 {
    (26.0 * scale).max(18.0)
}

fn draw_panel(item: Rid, panel: Rect2, title: &str, scale: f32, runs: &mut Vec<TextRun>) {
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
    let title_area = rect(
        panel.position.x + 8.0,
        panel.position.y,
        (panel.size.x - 16.0).max(0.0),
        header.size.y,
    );
    draw_text(
        runs,
        title,
        title_area,
        TextAlign::Left,
        (12.0 * scale).max(9.0),
        TEXT,
    );
}

#[derive(Clone, Copy)]
enum TextAlign {
    Left,
    Center,
}

fn draw_text(
    runs: &mut Vec<TextRun>,
    text: &str,
    area: Rect2,
    align: TextAlign,
    font_size: f32,
    color: Color,
) {
    if text.is_empty() {
        return;
    }
    let size = font_size.round().max(1.0) as i64;
    let mut run = editor_text::shape_text(text, Vector2::ZERO, size, color);
    let x = match align {
        TextAlign::Left => area.position.x,
        TextAlign::Center => area.position.x + (area.size.x - run.width) * 0.5,
    };
    let y = area.position.y + (area.size.y - run.height) * 0.5;
    run = run.translated(Vector2::new(x, y));
    runs.push(run);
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
    runs: &mut Vec<TextRun>,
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
            y,
            (body.size.x - (x + indent * 2.0)).max(0.0),
            row_height,
        );
        draw_text(
            runs,
            &row.name,
            label,
            TextAlign::Left,
            (12.0 * layout.scale).max(9.0),
            if row.selected { Color::WHITE } else { TEXT },
        );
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
    runs: &mut Vec<TextRun>,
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
        draw_text(
            runs,
            row.info.name.as_str(),
            rect(body.position.x + 6.0, y, label_width, row_height),
            TextAlign::Left,
            (11.0 * layout.scale).max(8.0),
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
                draw_text(
                    runs,
                    if checked { "true" } else { "false" },
                    rect(
                        value_rect.position.x + side + 4.0,
                        y,
                        (value_rect.size.x - side - 4.0).max(0.0),
                        row_height,
                    ),
                    TextAlign::Left,
                    (11.0 * layout.scale).max(8.0),
                    TEXT_DIM,
                );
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

fn draw_placeholder(body: Rect2, scale: f32, runs: &mut Vec<TextRun>) {
    draw_text(
        runs,
        "No content",
        rect(
            body.position.x + 8.0,
            body.position.y + 8.0,
            (body.size.x - 16.0).max(0.0),
            (22.0 * scale).max(14.0),
        ),
        TextAlign::Left,
        (11.0 * scale).max(8.0),
        TEXT_DIM,
    );
}

/// Draws the active script tab: path header, line-number gutter, diagnostic
/// highlights and the caret. The text is shaped by the same atlas as every
/// other editor label, so code lines remain selectable by `TextRun::text`.
fn draw_script_editor(
    item: Rid,
    body: Rect2,
    layout: &EditorLayout,
    editor: &ScriptEditor,
    hit_targets: &mut Vec<TouchTarget>,
    runs: &mut Vec<TextRun>,
) {
    let scale = layout.scale;
    let compact = layout.preset == LayoutPreset::CompactTouch;
    let header_height = (26.0 * scale).max(18.0);
    let header = rect(body.position.x, body.position.y, body.size.x, header_height);
    draw_rect(item, header, PANEL_ALT);

    let Some(tab) = editor.active_tab() else {
        draw_text(
            runs,
            "No script open",
            rect(
                header.position.x + 8.0,
                header.position.y,
                (header.size.x - 16.0).max(0.0),
                header.size.y,
            ),
            TextAlign::Left,
            (11.0 * scale).max(8.0),
            TEXT_DIM,
        );
        return;
    };

    let title = if tab.is_dirty() {
        format!("{} *", tab.path())
    } else {
        tab.path().to_string()
    };
    draw_text(
        runs,
        &title,
        rect(
            header.position.x + 8.0,
            header.position.y,
            (header.size.x - 16.0).max(0.0),
            header.size.y,
        ),
        TextAlign::Left,
        (11.0 * scale).max(8.0),
        TEXT,
    );

    let errors = tab
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.is_error())
        .count();
    let warnings = tab.diagnostics().len() - errors;
    let summary = format!("{errors} errors  {warnings} warnings");
    let summary_font = (10.0 * scale).max(8.0);
    let summary_run =
        editor_text::shape_text(&summary, Vector2::ZERO, summary_font as i64, TEXT_DIM);
    let summary_x = header.position.x + header.size.x - summary_run.width - 8.0;
    let summary_y = header.position.y + (header.size.y - summary_run.height) * 0.5;
    runs.push(summary_run.translated(Vector2::new(summary_x, summary_y)));

    let gutter_width = (48.0 * scale).max(28.0);
    let line_height = (16.0 * scale).max(12.0);
    let font_size = (12.0 * scale).max(9.0);
    let first_y = header.position.y + header_height + 4.0;
    let bottom = body.position.y + body.size.y;
    let line_count = tab.line_count();
    let visible = (((bottom - first_y) / line_height).floor().max(0.0) as usize).min(line_count);
    let mut y = first_y;
    for line in 0..visible {
        let row = rect(body.position.x, y, body.size.x, line_height);
        if tab
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.is_error() && diagnostic.line == line + 1)
        {
            draw_rect(item, row, SCRIPT_ERROR);
        } else if tab
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.line == line + 1)
        {
            draw_rect(item, row, SCRIPT_WARNING);
        }
        draw_rect(
            item,
            rect(body.position.x, y, gutter_width, line_height),
            SCRIPT_GUTTER,
        );
        draw_text(
            runs,
            &(line + 1).to_string(),
            rect(body.position.x + 2.0, y, gutter_width - 6.0, line_height),
            TextAlign::Left,
            font_size,
            TEXT_DIM,
        );
        draw_text(
            runs,
            tab.line(line),
            rect(
                body.position.x + gutter_width + 6.0,
                y,
                (body.size.x - gutter_width - 10.0).max(0.0),
                line_height,
            ),
            TextAlign::Left,
            font_size,
            TEXT,
        );
        hit_targets.push(TouchTarget {
            id: format!("script-line:{}", line + 1),
            rect: row,
            minimum: compact,
        });
        y += line_height;
    }

    let (caret_line, caret_column) = tab.caret();
    if caret_line < visible {
        let prefix: String = tab.line(caret_line).chars().take(caret_column).collect();
        let prefix_width =
            editor_text::shape_text(&prefix, Vector2::ZERO, font_size as i64, TEXT).width;
        let caret_y = first_y + caret_line as f32 * line_height;
        draw_rect(
            item,
            rect(
                body.position.x + gutter_width + 6.0 + prefix_width,
                caret_y,
                (1.5 * scale).max(1.0),
                line_height,
            ),
            ACCENT,
        );
    }

    let first_error = tab
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.is_error());
    if let Some(diagnostic) = first_error {
        let status = format!(
            "{}:{}: {}",
            diagnostic.line, diagnostic.column, diagnostic.message
        );
        draw_text(
            runs,
            &status,
            rect(
                body.position.x + 6.0,
                bottom - line_height,
                (body.size.x - 12.0).max(0.0),
                line_height,
            ),
            TextAlign::Left,
            (10.0 * scale).max(8.0),
            TEXT_DIM,
        );
    }
}

const TOOLBAR_ACTIONS: [&str; 7] = [
    "translate",
    "rotate",
    "scale",
    "space",
    "snap",
    "fine",
    "pivot",
];

fn draw_transform_toolbar(
    item: Rid,
    viewport: Rect2,
    layout: &EditorLayout,
    viewports: &EditorViewports,
    hit_targets: &mut Vec<TouchTarget>,
    runs: &mut Vec<TextRun>,
) {
    let scale = layout.scale;
    let compact = layout.preset == LayoutPreset::CompactTouch;
    let margin = 6.0 * scale;
    let available = (viewport.size.x - margin * 2.0).max(0.0);
    let min_width = if compact {
        layout.min_touch_target as f32
    } else {
        44.0 * scale
    };
    let max_width = if compact { 108.0 * scale } else { 78.0 * scale };
    let columns = TOOLBAR_ACTIONS
        .len()
        .min((available / min_width).floor().max(1.0) as usize);
    let button_width = (available / columns as f32)
        .min(max_width)
        .max(min_width.min(available));
    let button_height = if compact {
        layout.min_touch_target as f32
    } else {
        24.0 * scale
    };
    let origin = viewport.position + Vector2::new(margin, margin);

    for (index, action) in TOOLBAR_ACTIONS.iter().enumerate() {
        let column = index % columns;
        let row = index / columns;
        let button = Rect2::from_xywh(
            origin.x + column as f32 * button_width,
            origin.y + row as f32 * (button_height + 2.0 * scale),
            button_width,
            button_height,
        );
        let active = toolbar_active(viewports, action);
        draw_rect(item, button, if active { SELECTED } else { PANEL_ALT });
        draw_text(
            runs,
            viewports.toolbar_label(action),
            button,
            TextAlign::Center,
            (11.0 * scale).max(9.0),
            if active { TEXT } else { TEXT_DIM },
        );
        hit_targets.push(TouchTarget {
            id: format!("toolbar:{action}"),
            rect: button,
            minimum: compact,
        });
    }
}

fn toolbar_active(viewports: &EditorViewports, action: &str) -> bool {
    match action {
        "translate" => viewports.transform_mode == crate::gizmo::TransformMode::Translate,
        "rotate" => viewports.transform_mode == crate::gizmo::TransformMode::Rotate,
        "scale" => viewports.transform_mode == crate::gizmo::TransformMode::Scale,
        "space" => viewports.transform_space == crate::gizmo::TransformSpace::Local,
        "snap" => viewports.snap.enabled,
        "fine" => viewports.fine,
        "pivot" => viewports.pivot_mode != crate::gizmo::PivotMode::Center,
        _ => false,
    }
}

fn draw_touch_bar(
    item: Rid,
    layout: &EditorLayout,
    width: f32,
    height: f32,
    hit_targets: &mut Vec<TouchTarget>,
    runs: &mut Vec<TextRun>,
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
        draw_text(
            runs,
            label,
            button,
            TextAlign::Center,
            (12.0 * layout.scale).max(9.0),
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
    use bodot_servers::rendering::init_rendering;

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
        assert!(frame
            .hit_targets
            .iter()
            .any(|target| target.id == "splitter:scene_tree"));
        assert!(frame
            .text_runs
            .iter()
            .any(|run| run.text == "Scene" && run.glyph_count() > 0));
        assert!(frame
            .text_runs
            .iter()
            .any(|run| run.text == "Inspector" && run.width > 20.0));
        assert!(frame
            .text_runs
            .iter()
            .any(|run| run.text == "Root" && run.glyph_count() == 4));
        assert!(frame
            .text_runs
            .iter()
            .any(|run| run.text == "Player" && run.glyph_count() > 0));

        let again = renderer.render(&layout, &dock, Some(&inspector));
        assert_eq!(frame.commands, again.commands);
        assert_eq!(frame.hit_targets, again.hit_targets);
    }

    fn inside(rect: Rect2, point: Vector2) -> bool {
        point.x >= rect.position.x - 0.001
            && point.y >= rect.position.y - 0.001
            && point.x <= rect.position.x + rect.size.x + 0.001
            && point.y <= rect.position.y + rect.size.y + 0.001
    }

    fn viewport_lines_inside(frame: &EditorFrame) -> bool {
        frame
            .viewport_commands
            .iter()
            .all(|command| match &command.draw {
                bodot_servers::rendering::CanvasItemDraw::Line { from, to, .. } => {
                    inside(frame.viewport_rect, *from) && inside(frame.viewport_rect, *to)
                }
                bodot_servers::rendering::CanvasItemDraw::Rect { rect, .. } => {
                    inside(frame.viewport_rect, rect.position)
                        && inside(frame.viewport_rect, rect.position + rect.size)
                }
                _ => false,
            })
    }

    #[test]
    fn viewports_emit_2d_grid_and_3d_gizmo_inside_their_rect() {
        let _guard = crate::test_serial();
        let (session, dock) = scene_and_dock();
        let root = session.active_root().unwrap();
        let inspector = InspectorModel::inspect(&root).unwrap();
        let mut layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let mut renderer = EditorRenderer::new();

        let frame = renderer.render(&layout, &dock, Some(&inspector));
        assert!(frame.viewport_commands.len() > 40);
        assert!(viewport_lines_inside(&frame));

        layout.set_main_screen(crate::layout::MainScreen::View3D);
        let frame = renderer.render(&layout, &dock, Some(&inspector));
        assert!(frame.viewport_commands.len() > 20);
        assert!(viewport_lines_inside(&frame));
        let has_axis = frame
            .viewport_commands
            .iter()
            .any(|command| match &command.draw {
                bodot_servers::rendering::CanvasItemDraw::Line { color, .. } => {
                    (color.r > 0.9 && color.g < 0.3)
                        || (color.g > 0.8 && color.r < 0.6)
                        || (color.b > 0.9 && color.r < 0.3)
                }
                _ => false,
            });
        assert!(has_axis, "the 3D gizmo axes are not drawn");
    }

    #[test]
    fn offscreen_editor_frame_contains_rasterized_glyphs() {
        let _guard = crate::test_serial();
        init_rendering();
        let (session, dock) = scene_and_dock();
        let root = session.active_root().unwrap();
        let inspector = InspectorModel::inspect(&root).unwrap();
        let layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        let mut renderer = EditorRenderer::new();
        let frame = renderer.render(&layout, &dock, Some(&inspector));
        assert!(frame.text_runs.iter().any(|run| run.text == "Scene"));
        let rendered = match renderer.render_offscreen(ClearColor::new(0.0, 0.0, 0.0, 1.0)) {
            Ok(rendered) => rendered,
            Err(error) => {
                eprintln!("skipping GPU editor frame test: {error}");
                return;
            }
        };
        assert_eq!(rendered.width, 1280);
        assert_eq!(rendered.height, 720);
        assert_eq!(rendered.pixels.len(), 1280 * 720 * 4);
        let title_lit = (0..26).any(|y| {
            (8..120).any(|x| {
                let offset = (y * 1280 + x) * 4;
                rendered.pixels[offset] > 120
                    && rendered.pixels[offset + 1] > 120
                    && rendered.pixels[offset + 2] > 120
            })
        });
        assert!(title_lit, "the Scene title has no rasterized glyph pixels");
    }

    #[test]
    fn script_screen_draws_tabs_line_numbers_and_error_highlights() {
        let _guard = crate::test_serial();
        let (session, dock) = scene_and_dock();
        let root = session.active_root().unwrap();
        let inspector = InspectorModel::inspect(&root).unwrap();
        let mut script_editor = ScriptEditor::new();
        script_editor.open_source(
            "res://player.gd",
            "var speed := 1\nfunc _ready():\n\tprint(missing)\n",
        );
        let mut layout = EditorLayout::desktop(Rect2i::from_xywh(0, 0, 1280, 720), 1.0);
        layout.set_main_screen(MainScreen::Script);
        let mut renderer = EditorRenderer::new();
        let frame =
            renderer.render_with_script(&layout, &dock, Some(&inspector), Some(&script_editor));

        assert!(frame
            .text_runs
            .iter()
            .any(|run| run.text == "res://player.gd" && run.glyph_count() > 0));
        for line in ["1", "2", "3"] {
            assert!(
                frame.text_runs.iter().any(|run| run.text == line),
                "line-number gutter is missing {line}"
            );
        }
        assert!(frame
            .text_runs
            .iter()
            .any(|run| run.text.contains("print(missing)")));
        assert!(frame
            .hit_targets
            .iter()
            .any(|target| target.id == "script-line:3"));
        assert!(frame.commands.iter().any(|command| {
            matches!(
                &command.draw,
                bodot_servers::rendering::CanvasItemDraw::Rect { color, .. }
                    if *color == SCRIPT_ERROR
            )
        }));
        assert!(!frame
            .hit_targets
            .iter()
            .any(|target| target.id.starts_with("toolbar:")));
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
        for label in ["2D", "3D", "Script", "Asset", "Scene"] {
            assert!(
                frame
                    .text_runs
                    .iter()
                    .any(|run| run.text == label && run.glyph_count() > 0),
                "touch bar label {label} is not shaped"
            );
        }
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
