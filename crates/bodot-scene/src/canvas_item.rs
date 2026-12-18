//! `CanvasItem`, mirroring `scene/main/canvas_item.cpp`.
//!
//! This is the state and command recording half: visibility propagation, the
//! modulate/z-index property set, and the `draw_*` API. Recorded commands are kept in
//! item-local space (transformed by the active `draw_set_transform`) so a renderer can
//! replay them without re-entering the scene tree.

use bodot_core::math::{Color, Rect2, Transform2D, Vector2};
use bodot_core::object::{
    class_db, method, property, register_class, ClassInfo, Object, ObjectHandle, PropertyDef,
    PropertyInfo, PropertyUsage,
};
use bodot_core::variant::{Variant, VariantType};
use std::sync::OnceLock;

/// One recorded draw command, in the item's local space.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    Rect {
        rect: Rect2,
        color: Color,
        filled: bool,
        width: f32,
        antialiased: bool,
    },
    Line {
        from: Vector2,
        to: Vector2,
        color: Color,
        width: f32,
        antialiased: bool,
    },
    Polyline {
        points: Vec<Vector2>,
        color: Color,
        width: f32,
        antialiased: bool,
    },
    Circle {
        position: Vector2,
        radius: f32,
        color: Color,
        filled: bool,
        width: f32,
        antialiased: bool,
    },
    Arc {
        center: Vector2,
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        point_count: i32,
        color: Color,
        width: f32,
        antialiased: bool,
    },
    Texture {
        texture: u64,
        position: Vector2,
        modulate: Color,
    },
    TextureRect {
        texture: u64,
        rect: Rect2,
        tile: bool,
        modulate: Color,
        transpose: bool,
    },
    TextureRectRegion {
        texture: u64,
        rect: Rect2,
        src_rect: Rect2,
        modulate: Color,
        transpose: bool,
        clip_uv: bool,
    },
}

/// `CanvasItem` state (`scene/main/canvas_item.h` fields plus the command list).
#[derive(Clone, Debug)]
pub struct CanvasItemState {
    pub visible: bool,
    pub modulate: Color,
    pub self_modulate: Color,
    pub z_index: i32,
    pub z_as_relative: bool,
    pub show_behind_parent: bool,
    pub top_level: bool,
    pub y_sort_enabled: bool,
    pub clip_children: i32,
    pub light_mask: i32,
    pub visibility_layer: u32,
    pub texture_filter: i32,
    pub texture_repeat: i32,
    pub use_parent_material: bool,
    pub material: u64,
    pub draw_commands: Vec<DrawCommand>,
    /// `queue_redraw()` was called and the item has not been redrawn yet.
    pub pending_redraw: bool,
    /// Transform pushed by `draw_set_transform`.
    pub draw_transform: Transform2D,
}

impl Default for CanvasItemState {
    fn default() -> Self {
        Self {
            visible: true,
            modulate: Color::new(1.0, 1.0, 1.0, 1.0),
            self_modulate: Color::new(1.0, 1.0, 1.0, 1.0),
            z_index: 0,
            z_as_relative: true,
            show_behind_parent: false,
            top_level: false,
            y_sort_enabled: false,
            clip_children: 0,
            light_mask: 1,
            visibility_layer: 1,
            texture_filter: 0,
            texture_repeat: 0,
            use_parent_material: false,
            material: 0,
            draw_commands: Vec::new(),
            pending_redraw: false,
            draw_transform: Transform2D::IDENTITY,
        }
    }
}

impl CanvasItemState {
    /// Applies the active draw transform, as `CanvasItem::draw_*` does before recording.
    fn transformed(&self, point: Vector2) -> Vector2 {
        self.draw_transform * point
    }
}

pub fn canvas_item_state(object: &Object) -> Option<&CanvasItemState> {
    object.state::<CanvasItemState>()
}

pub fn canvas_item_state_mut(object: &mut Object) -> Option<&mut CanvasItemState> {
    object.state_mut::<CanvasItemState>()
}

/// The recorded draw commands of an item, for renderers and tests.
pub fn draw_commands(handle: &ObjectHandle) -> Vec<DrawCommand> {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<CanvasItemState>()
        .map(|state| state.draw_commands.clone())
        .unwrap_or_default()
}

fn handle_of(id: u64) -> Option<ObjectHandle> {
    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
}

/// `CanvasItem::is_visible_in_tree`: every ancestor must be visible and the node must be
/// inside the tree.
pub fn is_visible_in_tree(handle: &ObjectHandle) -> bool {
    let mut current = handle.clone();
    loop {
        let (visible, in_tree, parent) = {
            let object = current.lock().unwrap_or_else(|e| e.into_inner());
            let Some(state) = object.state::<CanvasItemState>() else {
                return false;
            };
            let node = object.node();
            (
                state.visible,
                node.map(|n| n.in_tree).unwrap_or(true),
                node.and_then(|n| n.parent),
            )
        };
        if !visible || !in_tree {
            return false;
        }
        match parent.and_then(handle_of) {
            Some(parent) => current = parent,
            None => return true,
        }
    }
}

pub fn init_canvas_item_class() {
    crate::node::ensure_node_class();
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("CanvasItem") {
            return;
        }
        register_class(
            ClassInfo::new("CanvasItem", Some("Node"))
                .constructor(|| Box::new(CanvasItemState::default()))
                .property(PropertyDef {
                    info: PropertyInfo::new("visible", VariantType::Bool),
                    getter: Some(get_visible),
                    setter: Some(set_visible),
                    default: Some(Variant::Bool(true)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("modulate", VariantType::Color),
                    getter: Some(get_modulate),
                    setter: Some(set_modulate),
                    default: Some(Variant::Color(Color::new(1.0, 1.0, 1.0, 1.0))),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("self_modulate", VariantType::Color),
                    getter: Some(get_self_modulate),
                    setter: Some(set_self_modulate),
                    default: Some(Variant::Color(Color::new(1.0, 1.0, 1.0, 1.0))),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("z_index", VariantType::Int),
                    getter: Some(get_z_index),
                    setter: Some(set_z_index),
                    default: Some(Variant::Int(0)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("z_as_relative", VariantType::Bool),
                    getter: Some(get_z_as_relative),
                    setter: Some(set_z_as_relative),
                    default: Some(Variant::Bool(true)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("show_behind_parent", VariantType::Bool),
                    getter: Some(get_show_behind_parent),
                    setter: Some(set_show_behind_parent),
                    default: Some(Variant::Bool(false)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("top_level", VariantType::Bool),
                    getter: Some(get_top_level),
                    setter: Some(set_top_level),
                    default: Some(Variant::Bool(false)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("y_sort_enabled", VariantType::Bool),
                    getter: Some(get_y_sort_enabled),
                    setter: Some(set_y_sort_enabled),
                    default: Some(Variant::Bool(false)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("clip_children", VariantType::Int),
                    getter: Some(get_clip_children),
                    setter: Some(set_clip_children),
                    default: Some(Variant::Int(0)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("light_mask", VariantType::Int),
                    getter: Some(get_light_mask),
                    setter: Some(set_light_mask),
                    default: Some(Variant::Int(1)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("visibility_layer", VariantType::Int),
                    getter: Some(get_visibility_layer),
                    setter: Some(set_visibility_layer),
                    default: Some(Variant::Int(1)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("texture_filter", VariantType::Int),
                    getter: Some(get_texture_filter),
                    setter: Some(set_texture_filter),
                    default: Some(Variant::Int(0)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("texture_repeat", VariantType::Int),
                    getter: Some(get_texture_repeat),
                    setter: Some(set_texture_repeat),
                    default: Some(Variant::Int(0)),
                })
                .property(PropertyDef {
                    info: PropertyInfo::new("use_parent_material", VariantType::Bool),
                    getter: Some(get_use_parent_material),
                    setter: Some(set_use_parent_material),
                    default: Some(Variant::Bool(false)),
                })
                .property(property("material", VariantType::Object, get_material, set_material))
                .method(method("show", &[], VariantType::Nil, m_show))
                .method(method("hide", &[], VariantType::Nil, m_hide))
                .method(method(
                    "set_visible",
                    &[("visible", VariantType::Bool)],
                    VariantType::Nil,
                    m_set_visible,
                ))
                .method(method("is_visible", &[], VariantType::Bool, m_is_visible))
                .method(method(
                    "is_visible_in_tree",
                    &[],
                    VariantType::Bool,
                    m_is_visible_in_tree,
                ))
                .method(method("queue_redraw", &[], VariantType::Nil, m_queue_redraw))
                .method(method(
                    "get_canvas_item",
                    &[],
                    VariantType::Int,
                    m_get_canvas_item,
                ))
                .method(method("draw_rect", &[
                    ("rect", VariantType::Rect2),
                    ("color", VariantType::Color),
                    ("filled", VariantType::Bool),
                    ("width", VariantType::Float),
                    ("antialiased", VariantType::Bool),
                ], VariantType::Nil, m_draw_rect))
                .method(method("draw_line", &[
                    ("from", VariantType::Vector2),
                    ("to", VariantType::Vector2),
                    ("color", VariantType::Color),
                    ("width", VariantType::Float),
                    ("antialiased", VariantType::Bool),
                ], VariantType::Nil, m_draw_line))
                .method(method("draw_polyline", &[
                    ("points", VariantType::PackedVector2Array),
                    ("color", VariantType::Color),
                    ("width", VariantType::Float),
                    ("antialiased", VariantType::Bool),
                ], VariantType::Nil, m_draw_polyline))
                .method(method("draw_circle", &[
                    ("position", VariantType::Vector2),
                    ("radius", VariantType::Float),
                    ("color", VariantType::Color),
                    ("filled", VariantType::Bool),
                    ("width", VariantType::Float),
                    ("antialiased", VariantType::Bool),
                ], VariantType::Nil, m_draw_circle))
                .method(method("draw_arc", &[
                    ("center", VariantType::Vector2),
                    ("radius", VariantType::Float),
                    ("start_angle", VariantType::Float),
                    ("end_angle", VariantType::Float),
                    ("point_count", VariantType::Int),
                    ("color", VariantType::Color),
                    ("width", VariantType::Float),
                    ("antialiased", VariantType::Bool),
                ], VariantType::Nil, m_draw_arc))
                .method(method("draw_texture", &[
                    ("texture", VariantType::Object),
                    ("position", VariantType::Vector2),
                    ("modulate", VariantType::Color),
                ], VariantType::Nil, m_draw_texture))
                .method(method("draw_texture_rect", &[
                    ("texture", VariantType::Object),
                    ("rect", VariantType::Rect2),
                    ("tile", VariantType::Bool),
                    ("modulate", VariantType::Color),
                    ("transpose", VariantType::Bool),
                ], VariantType::Nil, m_draw_texture_rect))
                .method(method("draw_texture_rect_region", &[
                    ("texture", VariantType::Object),
                    ("rect", VariantType::Rect2),
                    ("src_rect", VariantType::Rect2),
                    ("modulate", VariantType::Color),
                    ("transpose", VariantType::Bool),
                    ("clip_uv", VariantType::Bool),
                ], VariantType::Nil, m_draw_texture_rect_region))
                .method(method("draw_set_transform", &[
                    ("position", VariantType::Vector2),
                    ("rotation", VariantType::Float),
                    ("scale", VariantType::Vector2),
                ], VariantType::Nil, m_draw_set_transform))
                .method(method("draw_set_transform_matrix", &[
                    ("xform", VariantType::Transform2D),
                ], VariantType::Nil, m_draw_set_transform_matrix))
                .method(method("draw_reset_transform", &[], VariantType::Nil, m_draw_reset_transform))
                .method(method("get_modulate", &[], VariantType::Color, m_get_modulate))
                .method(method("set_modulate", &[("modulate", VariantType::Color)], VariantType::Nil, m_set_modulate))
                .method(method("get_self_modulate", &[], VariantType::Color, m_get_self_modulate))
                .method(method("set_self_modulate", &[("modulate", VariantType::Color)], VariantType::Nil, m_set_self_modulate))
                .method(method("get_z_index", &[], VariantType::Int, m_get_z_index))
                .method(method("set_z_index", &[("z_index", VariantType::Int)], VariantType::Nil, m_set_z_index))
                .method(method("set_notify_transform", &[("enable", VariantType::Bool)], VariantType::Nil, m_noop))
                .signal(bodot_core::object::signal("draw", &[]))
                .signal(bodot_core::object::signal("visibility_changed", &[]))
                .signal(bodot_core::object::signal("hidden", &[]))
                .signal(bodot_core::object::signal("item_rect_changed", &[])),
        )
        .unwrap();
        // `material` is a storage property but object-valued; keep it serializable.
        class_db().set_property_usage(
            "CanvasItem",
            "material",
            PropertyUsage::STORAGE,
        );
    });
}

fn state<'a>(object: &'a Object) -> Result<&'a CanvasItemState, String> {
    object
        .state::<CanvasItemState>()
        .ok_or_else(|| "not a CanvasItem".to_string())
}

fn state_mut<'a>(object: &'a mut Object) -> Result<&'a mut CanvasItemState, String> {
    object
        .state_mut::<CanvasItemState>()
        .ok_or_else(|| "not a CanvasItem".to_string())
}

fn bool_arg(args: &[Variant], index: usize, default: bool) -> bool {
    args.get(index).map(|v| v.as_bool()).unwrap_or(default)
}

fn float_arg(args: &[Variant], index: usize, default: f32) -> f32 {
    args.get(index).map(|v| v.as_float() as f32).unwrap_or(default)
}

fn int_arg(args: &[Variant], index: usize, default: i64) -> i64 {
    args.get(index).map(|v| v.as_int()).unwrap_or(default)
}

fn vector_arg(args: &[Variant], index: usize, default: Vector2) -> Vector2 {
    match args.get(index) {
        Some(Variant::Vector2(v)) => *v,
        _ => default,
    }
}

fn rect_arg(args: &[Variant], index: usize) -> Rect2 {
    match args.get(index) {
        Some(Variant::Rect2(r)) => *r,
        _ => Rect2::new(Vector2::ZERO, Vector2::ZERO),
    }
}

fn color_arg(args: &[Variant], index: usize, default: Color) -> Color {
    match args.get(index) {
        Some(Variant::Color(c)) => *c,
        _ => default,
    }
}

fn object_id_arg(args: &[Variant], index: usize) -> u64 {
    match args.get(index) {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    }
}

fn points_arg(args: &[Variant], index: usize) -> Vec<Vector2> {
    match args.get(index) {
        Some(Variant::PackedVector2Array(points)) => points.0.clone(),
        _ => Vec::new(),
    }
}

fn get_visible(object: &Object) -> Variant {
    Variant::Bool(object.state::<CanvasItemState>().map(|s| s.visible).unwrap_or(false))
}

fn set_visible(object: &mut Object, value: Variant) {
    let visible = value.as_bool();
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        if state.visible != visible {
            state.visible = visible;
            object.emit_signal("visibility_changed", &[]);
            if !visible {
                object.emit_signal("hidden", &[]);
            }
        }
    }
}

fn get_modulate(object: &Object) -> Variant {
    Variant::Color(
        object
            .state::<CanvasItemState>()
            .map(|s| s.modulate)
            .unwrap_or(Color::new(1.0, 1.0, 1.0, 1.0)),
    )
}

fn set_modulate(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Color(color)) = (object.state_mut::<CanvasItemState>(), value) {
        state.modulate = color;
    }
}

fn get_self_modulate(object: &Object) -> Variant {
    Variant::Color(
        object
            .state::<CanvasItemState>()
            .map(|s| s.self_modulate)
            .unwrap_or(Color::new(1.0, 1.0, 1.0, 1.0)),
    )
}

fn set_self_modulate(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Color(color)) = (object.state_mut::<CanvasItemState>(), value) {
        state.self_modulate = color;
    }
}

fn get_z_index(object: &Object) -> Variant {
    Variant::Int(object.state::<CanvasItemState>().map(|s| s.z_index as i64).unwrap_or(0))
}

fn set_z_index(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.z_index = value.as_int() as i32;
    }
}

fn get_z_as_relative(object: &Object) -> Variant {
    Variant::Bool(object.state::<CanvasItemState>().map(|s| s.z_as_relative).unwrap_or(true))
}

fn set_z_as_relative(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.z_as_relative = value.as_bool();
    }
}

fn get_show_behind_parent(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<CanvasItemState>()
            .map(|s| s.show_behind_parent)
            .unwrap_or(false),
    )
}

fn set_show_behind_parent(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.show_behind_parent = value.as_bool();
    }
}

fn get_top_level(object: &Object) -> Variant {
    Variant::Bool(object.state::<CanvasItemState>().map(|s| s.top_level).unwrap_or(false))
}

fn set_top_level(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.top_level = value.as_bool();
    }
}

fn get_y_sort_enabled(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<CanvasItemState>()
            .map(|s| s.y_sort_enabled)
            .unwrap_or(false),
    )
}

fn set_y_sort_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.y_sort_enabled = value.as_bool();
    }
}

fn get_clip_children(object: &Object) -> Variant {
    Variant::Int(object.state::<CanvasItemState>().map(|s| s.clip_children as i64).unwrap_or(0))
}

fn set_clip_children(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.clip_children = value.as_int() as i32;
    }
}

fn get_light_mask(object: &Object) -> Variant {
    Variant::Int(object.state::<CanvasItemState>().map(|s| s.light_mask as i64).unwrap_or(1))
}

fn set_light_mask(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.light_mask = value.as_int() as i32;
    }
}

fn get_visibility_layer(object: &Object) -> Variant {
    Variant::Int(
        object
            .state::<CanvasItemState>()
            .map(|s| s.visibility_layer as i64)
            .unwrap_or(1),
    )
}

fn set_visibility_layer(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.visibility_layer = value.as_int() as u32;
    }
}

fn get_texture_filter(object: &Object) -> Variant {
    Variant::Int(object.state::<CanvasItemState>().map(|s| s.texture_filter as i64).unwrap_or(0))
}

fn set_texture_filter(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.texture_filter = value.as_int() as i32;
    }
}

fn get_texture_repeat(object: &Object) -> Variant {
    Variant::Int(object.state::<CanvasItemState>().map(|s| s.texture_repeat as i64).unwrap_or(0))
}

fn set_texture_repeat(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.texture_repeat = value.as_int() as i32;
    }
}

fn get_use_parent_material(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<CanvasItemState>()
            .map(|s| s.use_parent_material)
            .unwrap_or(false),
    )
}

fn set_use_parent_material(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.use_parent_material = value.as_bool();
    }
}

fn get_material(object: &Object) -> Variant {
    match object.state::<CanvasItemState>().map(|s| s.material).unwrap_or(0) {
        0 => Variant::Nil,
        id => Variant::Object(id),
    }
}

fn set_material(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasItemState>() {
        state.material = object_id_arg(&[value], 0);
    }
}

fn m_show(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_visible(object, Variant::Bool(true));
    Ok(Variant::Nil)
}

fn m_hide(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    set_visible(object, Variant::Bool(false));
    Ok(Variant::Nil)
}

fn m_set_visible(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_visible(object, Variant::Bool(bool_arg(args, 0, true)));
    Ok(Variant::Nil)
}

fn m_is_visible(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(state(object)?.visible))
}

fn m_is_visible_in_tree(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    // Cheap path: walk the parent chain from this object without cloning a handle.
    let mut visible = state(object)?.visible;
    let mut parent = object.node().and_then(|n| n.parent);
    while visible {
        let Some(parent_id) = parent else {
            return Ok(Variant::Bool(true));
        };
        let Some(handle) = handle_of(parent_id) else {
            return Ok(Variant::Bool(true));
        };
        let parent_object = handle.lock().unwrap_or_else(|e| e.into_inner());
        match parent_object.state::<CanvasItemState>() {
            Some(parent_state) => {
                visible = parent_state.visible;
                parent = parent_object.node().and_then(|n| n.parent);
            }
            None => return Ok(Variant::Bool(visible)),
        }
    }
    Ok(Variant::Bool(visible))
}

fn m_queue_redraw(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    state.pending_redraw = true;
    state.draw_commands.clear();
    state.draw_transform = Transform2D::IDENTITY;
    Ok(Variant::Nil)
}

fn m_get_canvas_item(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(
        object
            .get_instance_id()
            .get_id() as i64,
    ))
}

fn m_draw_rect(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let rect = rect_arg(args, 0);
    let color = color_arg(args, 1, Color::new(1.0, 1.0, 1.0, 1.0));
    let filled = bool_arg(args, 2, true);
    let width = float_arg(args, 3, -1.0);
    let antialiased = bool_arg(args, 4, false);
    state.draw_commands.push(DrawCommand::Rect {
        rect,
        color,
        filled,
        width,
        antialiased,
    });
    Ok(Variant::Nil)
}

fn m_draw_line(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let from = state.transformed(vector_arg(args, 0, Vector2::ZERO));
    let to = state.transformed(vector_arg(args, 1, Vector2::ZERO));
    let color = color_arg(args, 2, Color::new(1.0, 1.0, 1.0, 1.0));
    let width = float_arg(args, 3, -1.0);
    let antialiased = bool_arg(args, 4, false);
    state.draw_commands.push(DrawCommand::Line {
        from,
        to,
        color,
        width,
        antialiased,
    });
    Ok(Variant::Nil)
}

fn m_draw_polyline(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let points: Vec<Vector2> = points_arg(args, 0)
        .into_iter()
        .map(|point| state.transformed(point))
        .collect();
    let color = color_arg(args, 1, Color::new(1.0, 1.0, 1.0, 1.0));
    let width = float_arg(args, 2, -1.0);
    let antialiased = bool_arg(args, 3, false);
    state.draw_commands.push(DrawCommand::Polyline {
        points,
        color,
        width,
        antialiased,
    });
    Ok(Variant::Nil)
}

fn m_draw_circle(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let position = state.transformed(vector_arg(args, 0, Vector2::ZERO));
    let radius = float_arg(args, 1, 0.0);
    let color = color_arg(args, 2, Color::new(1.0, 1.0, 1.0, 1.0));
    let filled = bool_arg(args, 3, true);
    let width = float_arg(args, 4, -1.0);
    let antialiased = bool_arg(args, 5, false);
    state.draw_commands.push(DrawCommand::Circle {
        position,
        radius,
        color,
        filled,
        width,
        antialiased,
    });
    Ok(Variant::Nil)
}

fn m_draw_arc(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let center = state.transformed(vector_arg(args, 0, Vector2::ZERO));
    let radius = float_arg(args, 1, 0.0);
    let start_angle = float_arg(args, 2, 0.0);
    let end_angle = float_arg(args, 3, 0.0);
    let point_count = int_arg(args, 4, 32) as i32;
    let color = color_arg(args, 5, Color::new(1.0, 1.0, 1.0, 1.0));
    let width = float_arg(args, 6, -1.0);
    let antialiased = bool_arg(args, 7, false);
    state.draw_commands.push(DrawCommand::Arc {
        center,
        radius,
        start_angle,
        end_angle,
        point_count,
        color,
        width,
        antialiased,
    });
    Ok(Variant::Nil)
}

fn m_draw_texture(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let texture = object_id_arg(args, 0);
    let position = state.transformed(vector_arg(args, 1, Vector2::ZERO));
    let modulate = color_arg(args, 2, Color::new(1.0, 1.0, 1.0, 1.0));
    state.draw_commands.push(DrawCommand::Texture {
        texture,
        position,
        modulate,
    });
    Ok(Variant::Nil)
}

fn m_draw_texture_rect(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let texture = object_id_arg(args, 0);
    let rect = rect_arg(args, 1);
    let tile = bool_arg(args, 2, false);
    let modulate = color_arg(args, 3, Color::new(1.0, 1.0, 1.0, 1.0));
    let transpose = bool_arg(args, 4, false);
    state.draw_commands.push(DrawCommand::TextureRect {
        texture,
        rect,
        tile,
        modulate,
        transpose,
    });
    Ok(Variant::Nil)
}

fn m_draw_texture_rect_region(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let texture = object_id_arg(args, 0);
    let rect = rect_arg(args, 1);
    let src_rect = rect_arg(args, 2);
    let modulate = color_arg(args, 3, Color::new(1.0, 1.0, 1.0, 1.0));
    let transpose = bool_arg(args, 4, false);
    let clip_uv = bool_arg(args, 5, true);
    state.draw_commands.push(DrawCommand::TextureRectRegion {
        texture,
        rect,
        src_rect,
        modulate,
        transpose,
        clip_uv,
    });
    Ok(Variant::Nil)
}

fn m_draw_set_transform(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    let position = vector_arg(args, 0, Vector2::ZERO);
    let rotation = float_arg(args, 1, 0.0);
    let scale = vector_arg(args, 2, Vector2::ONE);
    state.draw_transform = Transform2D::new(rotation, position).scaled_local(scale);
    Ok(Variant::Nil)
}

fn m_draw_set_transform_matrix(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let state = state_mut(object)?;
    if let Some(Variant::Transform2D(xform)) = args.first() {
        state.draw_transform = *xform;
    }
    Ok(Variant::Nil)
}

fn m_draw_reset_transform(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    state_mut(object)?.draw_transform = Transform2D::IDENTITY;
    Ok(Variant::Nil)
}

fn m_get_modulate(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Color(state(object)?.modulate))
}

fn m_set_modulate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_modulate(object, Variant::Color(color_arg(args, 0, Color::new(1.0, 1.0, 1.0, 1.0))));
    Ok(Variant::Nil)
}

fn m_get_self_modulate(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Color(state(object)?.self_modulate))
}

fn m_set_self_modulate(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_self_modulate(object, Variant::Color(color_arg(args, 0, Color::new(1.0, 1.0, 1.0, 1.0))));
    Ok(Variant::Nil)
}

fn m_get_z_index(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Int(state(object)?.z_index as i64))
}

fn m_set_z_index(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    set_z_index(object, Variant::Int(int_arg(args, 0, 0)));
    Ok(Variant::Nil)
}

fn m_noop(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Nil)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::make_node;

    fn setup() -> ObjectHandle {
        init_canvas_item_class();
        make_node("Node2D", "Item").expect("Node2D")
    }

    #[test]
    fn visibility_walks_the_parent_chain() {
        init_canvas_item_class();
        let root = make_node("Node2D", "Root").unwrap();
        let child = make_node("Node2D", "Child").unwrap();
        {
            let mut root_obj = root.lock().unwrap();
            root_obj.node_mut().unwrap().in_tree = true;
            crate::node::attach_child(&mut root_obj, &child).unwrap();
        }
        assert!(is_visible_in_tree(&child));
        root.lock().unwrap().call("hide", &[]).unwrap();
        assert!(!is_visible_in_tree(&child));
        assert_eq!(
            child
                .lock()
                .unwrap()
                .call("is_visible_in_tree", &[])
                .unwrap(),
            Variant::Bool(false)
        );
        root.lock().unwrap().call("show", &[]).unwrap();
        assert!(is_visible_in_tree(&child));
    }

    #[test]
    fn draw_commands_record_in_local_space() {
        let node = setup();
        let mut object = node.lock().unwrap();
        object
            .call(
                "draw_set_transform",
                &[
                    Variant::Vector2(Vector2::new(10.0, 20.0)),
                    Variant::Float(0.0),
                    Variant::Vector2(Vector2::ONE),
                ],
            )
            .unwrap();
        object
            .call(
                "draw_line",
                &[
                    Variant::Vector2(Vector2::ZERO),
                    Variant::Vector2(Vector2::new(1.0, 0.0)),
                    Variant::Color(Color::new(1.0, 0.0, 0.0, 1.0)),
                    Variant::Float(2.0),
                    Variant::Bool(false),
                ],
            )
            .unwrap();
        object.call("draw_reset_transform", &[]).unwrap();
        object
            .call(
                "draw_circle",
                &[
                    Variant::Vector2(Vector2::new(5.0, 5.0)),
                    Variant::Float(3.0),
                    Variant::Color(Color::new(0.0, 1.0, 0.0, 1.0)),
                    Variant::Bool(true),
                    Variant::Float(-1.0),
                    Variant::Bool(false),
                ],
            )
            .unwrap();
        let commands = object.state::<CanvasItemState>().unwrap().draw_commands.clone();
        assert_eq!(commands.len(), 2);
        match &commands[0] {
            DrawCommand::Line { from, to, .. } => {
                assert_eq!(*from, Vector2::new(10.0, 20.0));
                assert_eq!(*to, Vector2::new(11.0, 20.0));
            }
            other => panic!("unexpected command {other:?}"),
        }
        match &commands[1] {
            DrawCommand::Circle { position, .. } => {
                assert_eq!(*position, Vector2::new(5.0, 5.0));
            }
            other => panic!("unexpected command {other:?}"),
        }

        object.call("queue_redraw", &[]).unwrap();
        assert!(object.state::<CanvasItemState>().unwrap().draw_commands.is_empty());
        assert!(object.state::<CanvasItemState>().unwrap().pending_redraw);
    }

    #[test]
    fn modulate_and_z_index_properties_round_trip() {
        let node = setup();
        let mut object = node.lock().unwrap();
        object.set("modulate", Variant::Color(Color::new(0.5, 0.25, 1.0, 0.75)));
        object.set("z_index", Variant::Int(7));
        object.set("z_as_relative", Variant::Bool(false));
        assert_eq!(
            object.get("modulate"),
            Variant::Color(Color::new(0.5, 0.25, 1.0, 0.75))
        );
        assert_eq!(object.get("z_index"), Variant::Int(7));
        assert_eq!(object.get("z_as_relative"), Variant::Bool(false));
    }
}
