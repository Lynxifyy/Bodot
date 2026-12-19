//! `Control`, mirroring the anchor/offset layout core of `scene/gui/control.cpp`.

use std::sync::OnceLock;

use bodot_core::math::{Rect2, Transform2D, Vector2};
use bodot_core::object::{
    class_db, method, method_with_defaults, register_class, ClassInfo, GetterFn, Object, PropertyDef,
    PropertyInfo, PropertyUsage, SetterFn,
};
use bodot_core::variant::{Variant, VariantType};

use crate::node::{handle_of, NOTIFICATION_ENTER_TREE};

pub const NOTIFICATION_RESIZED: i32 = 40;

pub const SIDE_LEFT: usize = 0;
pub const SIDE_TOP: usize = 1;
pub const SIDE_RIGHT: usize = 2;
pub const SIDE_BOTTOM: usize = 3;

pub const GROW_DIRECTION_BEGIN: i64 = 0;
pub const GROW_DIRECTION_END: i64 = 1;
pub const GROW_DIRECTION_BOTH: i64 = 2;

pub const PRESET_MODE_MINSIZE: i64 = 0;
pub const PRESET_MODE_KEEP_WIDTH: i64 = 1;
pub const PRESET_MODE_KEEP_HEIGHT: i64 = 2;
pub const PRESET_MODE_KEEP_SIZE: i64 = 3;

#[derive(Clone, Copy)]
pub struct ControlState {
    pub anchor: [f32; 4],
    pub offset: [f32; 4],
    pub pos_cache: Vector2,
    pub size_cache: Vector2,
    pub custom_minimum_size: Vector2,
    pub grow_horizontal: i64,
    pub grow_vertical: i64,
    pub pivot_offset: Vector2,
    pub rotation: f32,
    pub scale: Vector2,
    pub layout_direction: i64,
    pub mouse_filter: i64,
    pub focus_mode: i64,
    pub has_focus: bool,
    pub parent_rect_cache: Vector2,
    pub size_flags_horizontal: i64,
    pub size_flags_vertical: i64,
    pub stretch_ratio: f32,
}

impl Default for ControlState {
    fn default() -> Self {
        Self {
            anchor: [0.0; 4],
            offset: [0.0; 4],
            pos_cache: Vector2::ZERO,
            size_cache: Vector2::ZERO,
            custom_minimum_size: Vector2::ZERO,
            grow_horizontal: GROW_DIRECTION_END,
            grow_vertical: GROW_DIRECTION_END,
            pivot_offset: Vector2::ZERO,
            rotation: 0.0,
            scale: Vector2::ONE,
            layout_direction: 0,
            mouse_filter: 0,
            focus_mode: 0,
            has_focus: false,
            parent_rect_cache: Vector2::ZERO,
            size_flags_horizontal: 1,
            size_flags_vertical: 1,
            stretch_ratio: 1.0,
        }
    }
}

pub fn init_control_class() {
    crate::node::init_node_classes();
    register_control_class();
}

/// Registers `Control` assuming `CanvasItem` is registered.
pub(crate) fn register_control_class() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if class_db().class_exists("Control") {
            return;
        }
        let mut builder = ClassInfo::new("Control", Some("CanvasItem"))
            .constructor(|| Box::new(ControlState::default()))
            .notification_handler(control_notification);

        let properties: Vec<(&str, VariantType, GetterFn, SetterFn)> = vec![
            ("anchor_left", VariantType::Float, get_anchor_left, set_anchor_left),
            ("anchor_top", VariantType::Float, get_anchor_top, set_anchor_top),
            ("anchor_right", VariantType::Float, get_anchor_right, set_anchor_right),
            ("anchor_bottom", VariantType::Float, get_anchor_bottom, set_anchor_bottom),
            ("offset_left", VariantType::Float, get_offset_left, set_offset_left),
            ("offset_top", VariantType::Float, get_offset_top, set_offset_top),
            ("offset_right", VariantType::Float, get_offset_right, set_offset_right),
            ("offset_bottom", VariantType::Float, get_offset_bottom, set_offset_bottom),
            ("position", VariantType::Vector2, get_position_prop, set_position_prop),
            ("size", VariantType::Vector2, get_size_prop, set_size_prop),
            (
                "custom_minimum_size",
                VariantType::Vector2,
                get_min_size_prop,
                set_min_size_prop,
            ),
            ("pivot_offset", VariantType::Vector2, get_pivot, set_pivot),
            ("rotation", VariantType::Float, get_rotation, set_rotation),
            ("scale", VariantType::Vector2, get_scale, set_scale),
            ("grow_horizontal", VariantType::Int, get_grow_h, set_grow_h),
            ("grow_vertical", VariantType::Int, get_grow_v, set_grow_v),
            ("layout_direction", VariantType::Int, get_layout_direction, set_layout_direction),
            ("mouse_filter", VariantType::Int, get_mouse_filter, set_mouse_filter),
            ("focus_mode", VariantType::Int, get_focus_mode, set_focus_mode),
            (
                "size_flags_horizontal",
                VariantType::Int,
                get_flags_h,
                set_flags_h,
            ),
            ("size_flags_vertical", VariantType::Int, get_flags_v, set_flags_v),
            ("stretch_ratio", VariantType::Float, get_stretch_ratio, set_stretch_ratio),
        ];
        for (name, ty, getter, setter) in properties {
            builder = builder.property(PropertyDef {
                info: PropertyInfo::new(name, ty),
                getter: Some(getter),
                setter: Some(setter),
                default: None,
            });
        }
        for (name, args, ret, call) in methods() {
            builder = builder.method(method(name, args, ret, call));
        }
        builder = builder
            .method(method_with_defaults(
                "set_anchor",
                &[
                    ("side", VariantType::Int),
                    ("anchor", VariantType::Float),
                    ("keep_offset", VariantType::Bool),
                    ("push_opposite_anchor", VariantType::Bool),
                ],
                &[Variant::Bool(false), Variant::Bool(true)],
                VariantType::Nil,
                m_set_anchor,
            ))
            .method(method_with_defaults(
                "set_anchor_and_offset",
                &[
                    ("side", VariantType::Int),
                    ("anchor", VariantType::Float),
                    ("offset", VariantType::Float),
                    ("push_opposite_anchor", VariantType::Bool),
                ],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_set_anchor_and_offset,
            ))
            .method(method_with_defaults(
                "set_position",
                &[("position", VariantType::Vector2), ("keep_offsets", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_set_position,
            ))
            .method(method_with_defaults(
                "set_size",
                &[("size", VariantType::Vector2), ("keep_offsets", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_set_size,
            ))
            .method(method_with_defaults(
                "set_anchors_preset",
                &[("preset", VariantType::Int), ("keep_offsets", VariantType::Bool)],
                &[Variant::Bool(false)],
                VariantType::Nil,
                m_set_anchors_preset,
            ))
            .method(method_with_defaults(
                "set_offsets_preset",
                &[
                    ("preset", VariantType::Int),
                    ("resize_mode", VariantType::Int),
                    ("margin", VariantType::Int),
                ],
                &[Variant::Int(PRESET_MODE_MINSIZE), Variant::Int(0)],
                VariantType::Nil,
                m_set_offsets_preset,
            ));
        register_class(builder).unwrap();
        for name in ["position", "size"] {
            class_db().set_property_usage("Control", name, PropertyUsage::NONE);
        }
    });
}

type Method = (
    &'static str,
    &'static [(&'static str, VariantType)],
    VariantType,
    fn(&mut Object, &[Variant]) -> std::result::Result<Variant, String>,
);

fn methods() -> Vec<Method> {
    vec![
        (
            "get_anchor",
            &[("side", VariantType::Int)],
            VariantType::Float,
            m_get_anchor,
        ),
        (
            "set_begin",
            &[("position", VariantType::Vector2)],
            VariantType::Nil,
            m_set_begin,
        ),
        (
            "set_end",
            &[("position", VariantType::Vector2)],
            VariantType::Nil,
            m_set_end,
        ),
        ("get_position", &[], VariantType::Vector2, m_get_position),
        ("get_size", &[], VariantType::Vector2, m_get_size),
        ("get_combined_minimum_size", &[], VariantType::Vector2, m_get_min_size),
        (
            "get_parent_anchorable_rect",
            &[],
            VariantType::Rect2,
            m_get_parent_anchorable_rect,
        ),
        ("get_rect", &[], VariantType::Rect2, m_get_rect),
        ("get_global_rect", &[], VariantType::Rect2, m_get_global_rect),
        ("get_transform", &[], VariantType::Transform2D, m_get_transform),
        (
            "get_global_transform",
            &[],
            VariantType::Transform2D,
            m_get_global_transform,
        ),
        (
            "get_global_position",
            &[],
            VariantType::Vector2,
            m_get_global_position,
        ),
        ("grab_focus", &[], VariantType::Nil, m_grab_focus),
        ("release_focus", &[], VariantType::Nil, m_release_focus),
        ("has_focus", &[], VariantType::Bool, m_has_focus),
        ("is_focus_owner", &[], VariantType::Bool, m_is_focus_owner),
    ]
}

pub(crate) fn state(object: &Object) -> Option<&ControlState> {
    object.state::<ControlState>()
}

fn state_mut(object: &mut Object) -> Option<&mut ControlState> {
    object.state_mut::<ControlState>()
}

/// Rect the anchors are relative to: the parent `Control`, else the viewport.
pub(crate) fn parent_anchorable_rect(object: &Object) -> Rect2 {
    if let Some(parent_id) = object.node().and_then(|n| n.parent) {
        if let Some(parent) = handle_of(parent_id) {
            // `try_lock`: a parent that is currently adding this child holds its own
            // lock, and the last known size beats a deadlock.
            if let Ok(parent_obj) = parent.try_lock() {
                if let Some(parent_state) = parent_obj.state::<ControlState>() {
                    return Rect2::new(Vector2::ZERO, parent_state.size_cache);
                }
            }
            return Rect2::new(
                Vector2::ZERO,
                state(object)
                    .map(|s| s.parent_rect_cache)
                    .unwrap_or(Vector2::ZERO),
            );
        }
    }
    // Without a `Viewport`/`Window` class there is no visible rect to fall back to.
    Rect2::new(Vector2::ZERO, Vector2::ZERO)
}

pub(crate) fn minimum_size(object: &Object) -> Vector2 {
    state(object)
        .map(|s| s.custom_minimum_size)
        .unwrap_or(Vector2::ZERO)
}

/// Recomputes `pos_cache`/`size_cache` from anchors, offsets and the minimum size.
pub(crate) fn size_changed(object: &mut Object) {
    let parent = parent_anchorable_rect(object);
    let Some(mut current) = state(object).copied() else {
        return;
    };
    let mut edge = [0.0f32; 4];
    for (i, slot) in edge.iter_mut().enumerate() {
        let area = if i % 2 == 0 { parent.size.x } else { parent.size.y };
        *slot = current.offset[i] + current.anchor[i] * area;
    }
    let mut pos = Vector2::new(edge[0], edge[1]);
    let mut size = Vector2::new(edge[2] - pos.x, edge[3] - pos.y);
    let min = minimum_size(object);

    if min.x > size.x {
        if current.grow_horizontal == GROW_DIRECTION_BEGIN {
            pos.x += size.x - min.x;
        } else if current.grow_horizontal == GROW_DIRECTION_BOTH {
            pos.x += 0.5 * (size.x - min.x);
        }
        size.x = min.x;
    }
    if is_layout_rtl(object) {
        pos.x = parent.size.x + 2.0 * parent.position.x - pos.x - size.x;
    }
    if min.y > size.y {
        if current.grow_vertical == GROW_DIRECTION_BEGIN {
            pos.y += size.y - min.y;
        } else if current.grow_vertical == GROW_DIRECTION_BOTH {
            pos.y += 0.5 * (size.y - min.y);
        }
        size.y = min.y;
    }

    let pos_changed = pos != current.pos_cache;
    let size_changed = size != current.size_cache;
    current.pos_cache = pos;
    current.size_cache = size;
    current.parent_rect_cache = parent.size;
    if let Some(state) = state_mut(object) {
        *state = current;
    }
    if object.node().map(|n| n.in_tree).unwrap_or(false) {
        if size_changed {
            object.notification(NOTIFICATION_RESIZED);
        }
        if pos_changed || size_changed {
            object
                .emit_signal("item_rect_changed", &[Variant::Bool(size_changed)])
                .ok();
        }
    }
}

fn is_layout_rtl(object: &Object) -> bool {
    state(object).map(|s| s.layout_direction == 3).unwrap_or(false)
}

/// `Control::_compute_layout_rect`: writes anchors (keep offsets) or offsets.
fn compute_layout_rect(object: &mut Object, rect: Rect2, keep_offsets: bool) {
    let parent = parent_anchorable_rect(object);
    let Some(mut current) = state(object).copied() else {
        return;
    };
    if keep_offsets && (parent.size.x == 0.0 || parent.size.y == 0.0) {
        return;
    }
    let mut x = rect.position.x;
    let mut y = rect.position.y;
    let left_grow = match current.grow_horizontal {
        GROW_DIRECTION_BEGIN => 1.0,
        GROW_DIRECTION_END => 0.0,
        _ => 0.5,
    };
    let top_grow = match current.grow_vertical {
        GROW_DIRECTION_BEGIN => 1.0,
        GROW_DIRECTION_END => 0.0,
        _ => 0.5,
    };
    let size_diff = rect.size - current.size_cache;
    let rtl = is_layout_rtl(object);
    x -= size_diff.x * if rtl { 1.0 - left_grow } else { left_grow };
    y -= size_diff.y * top_grow;
    if rtl {
        x = parent.size.x + parent.position.x * 2.0 - x - rect.size.x;
    }
    if keep_offsets {
        current.anchor[0] = (x - current.offset[0]) / parent.size.x;
        current.anchor[1] = (y - current.offset[1]) / parent.size.y;
        current.anchor[2] = (x + rect.size.x - current.offset[2]) / parent.size.x;
        current.anchor[3] = (y + rect.size.y - current.offset[3]) / parent.size.y;
    } else {
        current.offset[0] = x - current.anchor[0] * parent.size.x;
        current.offset[1] = y - current.anchor[1] * parent.size.y;
        current.offset[2] = x + rect.size.x - current.anchor[2] * parent.size.x;
        current.offset[3] = y + rect.size.y - current.anchor[3] * parent.size.y;
    }
    if let Some(state) = state_mut(object) {
        *state = current;
    }
}

fn float_arg(args: &[Variant], index: usize) -> f32 {
    args.get(index).map(|v| v.as_float() as f32).unwrap_or(0.0)
}

fn int_arg(args: &[Variant], index: usize) -> i64 {
    args.get(index).map(|v| v.as_int()).unwrap_or(0)
}

fn vec2_arg(args: &[Variant], index: usize) -> Option<Vector2> {
    match args.get(index) {
        Some(Variant::Vector2(v)) => Some(*v),
        _ => None,
    }
}

fn control_notification(object: &mut Object, what: i32) {
    if what == NOTIFICATION_ENTER_TREE {
        size_changed(object);
    }
}

macro_rules! float_prop {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            Variant::Float(state(object).map(|s| s.$field as f64).unwrap_or(0.0))
        }

        fn $set(object: &mut Object, value: Variant) {
            if let Some(state) = state_mut(object) {
                state.$field = value.as_float() as f32;
            }
        }
    };
}

macro_rules! int_prop {
    ($get:ident, $set:ident, $field:ident) => {
        fn $get(object: &Object) -> Variant {
            Variant::Int(state(object).map(|s| s.$field).unwrap_or(0))
        }

        fn $set(object: &mut Object, value: Variant) {
            if let Some(state) = state_mut(object) {
                state.$field = value.as_int();
            }
        }
    };
}

macro_rules! anchor_prop {
    ($get:ident, $set:ident, $index:expr) => {
        fn $get(object: &Object) -> Variant {
            Variant::Float(state(object).map(|s| s.anchor[$index] as f64).unwrap_or(0.0))
        }

        fn $set(object: &mut Object, value: Variant) {
            set_anchor(object, $index as i64, value.as_float() as f32, false, true);
        }
    };
}

macro_rules! offset_prop {
    ($get:ident, $set:ident, $index:expr) => {
        fn $get(object: &Object) -> Variant {
            Variant::Float(state(object).map(|s| s.offset[$index] as f64).unwrap_or(0.0))
        }

        fn $set(object: &mut Object, value: Variant) {
            if let Some(state) = state_mut(object) {
                state.offset[$index] = value.as_float() as f32;
            }
            size_changed(object);
        }
    };
}

anchor_prop!(get_anchor_left, set_anchor_left, 0);
anchor_prop!(get_anchor_top, set_anchor_top, 1);
anchor_prop!(get_anchor_right, set_anchor_right, 2);
anchor_prop!(get_anchor_bottom, set_anchor_bottom, 3);
offset_prop!(get_offset_left, set_offset_left, 0);
offset_prop!(get_offset_top, set_offset_top, 1);
offset_prop!(get_offset_right, set_offset_right, 2);
offset_prop!(get_offset_bottom, set_offset_bottom, 3);
float_prop!(get_rotation, set_rotation, rotation);
int_prop!(get_grow_h, set_grow_h, grow_horizontal);
int_prop!(get_grow_v, set_grow_v, grow_vertical);
int_prop!(get_layout_direction, set_layout_direction, layout_direction);
int_prop!(get_mouse_filter, set_mouse_filter, mouse_filter);
int_prop!(get_focus_mode, set_focus_mode, focus_mode);
int_prop!(get_flags_h, set_flags_h, size_flags_horizontal);
int_prop!(get_flags_v, set_flags_v, size_flags_vertical);
float_prop!(get_stretch_ratio, set_stretch_ratio, stretch_ratio);

fn get_position_prop(object: &Object) -> Variant {
    Variant::Vector2(state(object).map(|s| s.pos_cache).unwrap_or(Vector2::ZERO))
}

fn set_position_prop(object: &mut Object, value: Variant) {
    if let Variant::Vector2(position) = value {
        let size = state(object).map(|s| s.size_cache).unwrap_or(Vector2::ZERO);
        compute_layout_rect(object, Rect2::new(position, size), false);
        size_changed(object);
    }
}

fn get_size_prop(object: &Object) -> Variant {
    Variant::Vector2(state(object).map(|s| s.size_cache).unwrap_or(Vector2::ZERO))
}

fn set_size_prop(object: &mut Object, value: Variant) {
    if let Variant::Vector2(size) = value {
        let min = minimum_size(object);
        let new_size = Vector2::new(size.x.max(min.x), size.y.max(min.y));
        let position = state(object).map(|s| s.pos_cache).unwrap_or(Vector2::ZERO);
        compute_layout_rect(object, Rect2::new(position, new_size), false);
        size_changed(object);
    }
}

fn get_min_size_prop(object: &Object) -> Variant {
    Variant::Vector2(minimum_size(object))
}

fn set_min_size_prop(object: &mut Object, value: Variant) {
    if let Variant::Vector2(min) = value {
        if let Some(state) = state_mut(object) {
            state.custom_minimum_size = Vector2::new(min.x.max(0.0), min.y.max(0.0));
        }
        size_changed(object);
    }
}

fn get_pivot(object: &Object) -> Variant {
    Variant::Vector2(state(object).map(|s| s.pivot_offset).unwrap_or(Vector2::ZERO))
}

fn set_pivot(object: &mut Object, value: Variant) {
    if let Variant::Vector2(pivot) = value {
        if let Some(state) = state_mut(object) {
            state.pivot_offset = pivot;
        }
    }
}

fn get_scale(object: &Object) -> Variant {
    Variant::Vector2(state(object).map(|s| s.scale).unwrap_or(Vector2::ONE))
}

fn set_scale(object: &mut Object, value: Variant) {
    if let Variant::Vector2(scale) = value {
        if let Some(state) = state_mut(object) {
            state.scale = scale;
        }
    }
}

/// `Control::_update_canvas_item_transform`: position plus pivot, rotated and scaled.
pub(crate) fn local_transform_of(object: &Object) -> Transform2D {
    let Some(state) = state(object) else {
        return Transform2D::IDENTITY;
    };
    let pivot = state.pivot_offset;
    let (sin, cos) = (state.rotation.sin(), state.rotation.cos());
    let x_axis = Vector2::new(cos * state.scale.x, sin * state.scale.x);
    let y_axis = Vector2::new(-sin * state.scale.y, cos * state.scale.y);
    let pivoted = Vector2::new(
        x_axis.x * pivot.x + y_axis.x * pivot.y,
        x_axis.y * pivot.x + y_axis.y * pivot.y,
    );
    Transform2D {
        columns: [
            x_axis,
            y_axis,
            state.pos_cache + pivot - pivoted,
        ],
    }
}

pub(crate) fn global_transform_of(object: &Object) -> Transform2D {
    let mut chain = Vec::new();
    let mut cursor = object.node().and_then(|n| n.parent);
    while let Some(id) = cursor {
        let Some(parent) = handle_of(id) else { break };
        let parent_obj = parent.lock().unwrap_or_else(|e| e.into_inner());
        match parent_obj.state::<ControlState>() {
            Some(_) => chain.push(local_transform_of(&parent_obj)),
            None => break,
        }
        cursor = parent_obj.node().and_then(|n| n.parent);
    }
    let mut result = Transform2D::IDENTITY;
    for transform in chain.into_iter().rev() {
        result *= transform;
    }
    result * local_transform_of(object)
}

fn m_set_anchor(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_anchor(
        object,
        int_arg(args, 0),
        float_arg(args, 1),
        args.get(2).map(|v| v.as_bool()).unwrap_or(false),
        args.get(3).map(|v| v.as_bool()).unwrap_or(true),
    );
    Ok(Variant::Nil)
}

fn m_set_anchor_and_offset(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let side = int_arg(args, 0);
    let anchor = float_arg(args, 1);
    let offset = float_arg(args, 2);
    let push = args.get(3).map(|v| v.as_bool()).unwrap_or(false);
    set_anchor(object, side, anchor, false, push);
    if let Some(state) = state_mut(object) {
        if (0..4).contains(&side) {
            state.offset[side as usize] = offset;
        }
    }
    size_changed(object);
    Ok(Variant::Nil)
}

fn m_get_anchor(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let side = int_arg(args, 0);
    let value = state(object)
        .and_then(|s| (0..4).contains(&side).then(|| s.anchor[side as usize]))
        .unwrap_or(0.0);
    Ok(Variant::Float(value as f64))
}

fn m_set_begin(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(position) = vec2_arg(args, 0) {
        let parent = parent_anchorable_rect(object);
        if let Some(state) = state_mut(object) {
            state.offset[SIDE_LEFT] = position.x - state.anchor[SIDE_LEFT] * parent.size.x;
            state.offset[SIDE_TOP] = position.y - state.anchor[SIDE_TOP] * parent.size.y;
        }
        size_changed(object);
    }
    Ok(Variant::Nil)
}

fn m_set_end(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(position) = vec2_arg(args, 0) {
        let parent = parent_anchorable_rect(object);
        if let Some(state) = state_mut(object) {
            state.offset[SIDE_RIGHT] = position.x - state.anchor[SIDE_RIGHT] * parent.size.x;
            state.offset[SIDE_BOTTOM] = position.y - state.anchor[SIDE_BOTTOM] * parent.size.y;
        }
        size_changed(object);
    }
    Ok(Variant::Nil)
}

fn m_get_min_size(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(minimum_size(object)))
}

fn m_get_position(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(get_position_prop(object))
}

fn m_get_size(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(get_size_prop(object))
}

fn m_get_parent_anchorable_rect(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Rect2(parent_anchorable_rect(object)))
}

fn m_get_rect(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = state(object).copied().unwrap_or_default();
    Ok(Variant::Rect2(Rect2::new(state.pos_cache, state.size_cache)))
}

fn m_get_global_rect(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    let state = state(object).copied().unwrap_or_default();
    let origin = global_transform_of(object).columns[2];
    Ok(Variant::Rect2(Rect2::new(origin, state.size_cache)))
}

fn m_get_transform(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Transform2D(local_transform_of(object)))
}

fn m_get_global_transform(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Transform2D(global_transform_of(object)))
}

fn m_get_global_position(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(global_transform_of(object).columns[2]))
}

fn m_grab_focus(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let changed = match state_mut(object) {
        Some(state) => {
            let changed = !state.has_focus;
            state.has_focus = true;
            changed
        }
        None => false,
    };
    if changed {
        object.emit_signal("focus_entered", &[]).ok();
    }
    Ok(Variant::Nil)
}

fn m_release_focus(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let changed = match state_mut(object) {
        Some(state) => {
            let changed = state.has_focus;
            state.has_focus = false;
            changed
        }
        None => false,
    };
    if changed {
        object.emit_signal("focus_exited", &[]).ok();
    }
    Ok(Variant::Nil)
}

fn m_has_focus(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(
        state(object).map(|s| s.has_focus).unwrap_or(false),
    ))
}

fn m_is_focus_owner(
    object: &mut Object,
    _args: &[Variant],
) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(
        state(object).map(|s| s.has_focus).unwrap_or(false),
    ))
}

fn m_set_position(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(position) = vec2_arg(args, 0) else {
        return Ok(Variant::Nil);
    };
    let keep_offsets = args.get(1).map(|v| v.as_bool()).unwrap_or(false);
    let size = state(object).map(|s| s.size_cache).unwrap_or(Vector2::ZERO);
    compute_layout_rect(object, Rect2::new(position, size), keep_offsets);
    size_changed(object);
    Ok(Variant::Nil)
}

fn m_set_size(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(size) = vec2_arg(args, 0) else {
        return Ok(Variant::Nil);
    };
    let keep_offsets = args.get(1).map(|v| v.as_bool()).unwrap_or(false);
    let min = minimum_size(object);
    let new_size = Vector2::new(size.x.max(min.x), size.y.max(min.y));
    let position = state(object).map(|s| s.pos_cache).unwrap_or(Vector2::ZERO);
    compute_layout_rect(object, Rect2::new(position, new_size), keep_offsets);
    size_changed(object);
    Ok(Variant::Nil)
}

/// `Control::set_anchor`.
pub(crate) fn set_anchor(
    object: &mut Object,
    side: i64,
    anchor: f32,
    keep_offset: bool,
    push_opposite: bool,
) {
    if !(0..4).contains(&side) {
        return;
    }
    let side = side as usize;
    let parent = parent_anchorable_rect(object);
    let parent_range = if side == SIDE_LEFT || side == SIDE_RIGHT {
        parent.size.x
    } else {
        parent.size.y
    };
    let Some(mut current) = state(object).copied() else {
        return;
    };
    let opposite = (side + 2) % 4;
    let previous_pos = current.offset[side] + current.anchor[side] * parent_range;
    let previous_opposite_pos = current.offset[opposite] + current.anchor[opposite] * parent_range;

    current.anchor[side] = anchor;
    let crosses = match side {
        SIDE_LEFT | SIDE_TOP => current.anchor[side] > current.anchor[opposite],
        _ => current.anchor[side] < current.anchor[opposite],
    };
    if crosses {
        if push_opposite {
            current.anchor[opposite] = current.anchor[side];
        } else {
            current.anchor[side] = current.anchor[opposite];
        }
    }
    if !keep_offset {
        current.offset[side] = previous_pos - current.anchor[side] * parent_range;
        if push_opposite {
            current.offset[opposite] = previous_opposite_pos - current.anchor[opposite] * parent_range;
        }
    }
    if let Some(state) = state_mut(object) {
        *state = current;
    }
    size_changed(object);
}

fn m_set_anchors_preset(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let preset = int_arg(args, 0);
    let keep_offsets = args.get(1).map(|v| v.as_bool()).unwrap_or(false);
    if !(0..16).contains(&preset) {
        return Err(format!("set_anchors_preset: invalid preset {preset}"));
    }
    // Upstream drives four independent switches; these tables encode them verbatim.
    let left = if matches!(preset, 0 | 2 | 4 | 9 | 10 | 12 | 14 | 15) {
        0.0
    } else if matches!(preset, 5 | 7 | 8 | 13) {
        0.5
    } else {
        1.0
    };
    let top = if matches!(preset, 0 | 1 | 5 | 9 | 10 | 11 | 13 | 15) {
        0.0
    } else if matches!(preset, 4 | 6 | 8 | 14) {
        0.5
    } else {
        1.0
    };
    let right = if matches!(preset, 0 | 2 | 4 | 9) {
        0.0
    } else if matches!(preset, 5 | 7 | 8 | 13) {
        0.5
    } else {
        1.0
    };
    let bottom = if matches!(preset, 0 | 1 | 5 | 10) {
        0.0
    } else if matches!(preset, 4 | 6 | 8 | 14) {
        0.5
    } else {
        1.0
    };
    for (side, anchor) in [
        (SIDE_LEFT, left),
        (SIDE_TOP, top),
        (SIDE_RIGHT, right),
        (SIDE_BOTTOM, bottom),
    ] {
        set_anchor(object, side as i64, anchor, keep_offsets, true);
    }
    Ok(Variant::Nil)
}

fn m_set_offsets_preset(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let preset = int_arg(args, 0);
    let resize_mode = int_arg(args, 1);
    let margin = int_arg(args, 2) as f32;
    if !(0..16).contains(&preset) {
        return Err(format!("set_offsets_preset: invalid preset {preset}"));
    }
    if !(0..4).contains(&resize_mode) {
        return Err(format!("set_offsets_preset: invalid resize mode {resize_mode}"));
    }
    let min = minimum_size(object);
    let Some(mut current) = state(object).copied() else {
        return Ok(Variant::Nil);
    };
    let mut new_size = current.size_cache;
    if resize_mode == PRESET_MODE_MINSIZE || resize_mode == PRESET_MODE_KEEP_HEIGHT {
        new_size.x = min.x;
    }
    if resize_mode == PRESET_MODE_MINSIZE || resize_mode == PRESET_MODE_KEEP_WIDTH {
        new_size.y = min.y;
    }
    let parent = parent_anchorable_rect(object);
    let x = parent.size.x;
    let y = parent.size.y;

    let left = if matches!(preset, 0 | 2 | 4 | 9 | 10 | 12 | 14 | 15) {
        x * (0.0 - current.anchor[0]) + margin
    } else if matches!(preset, 5 | 7 | 8 | 13) {
        x * (0.5 - current.anchor[0]) - new_size.x / 2.0
    } else {
        x * (1.0 - current.anchor[0]) - new_size.x - margin
    };
    let top = if matches!(preset, 0 | 1 | 5 | 9 | 10 | 11 | 13 | 15) {
        y * (0.0 - current.anchor[1]) + margin
    } else if matches!(preset, 4 | 6 | 8 | 14) {
        y * (0.5 - current.anchor[1]) - new_size.y / 2.0
    } else {
        y * (1.0 - current.anchor[1]) - new_size.y - margin
    };
    let right = if matches!(preset, 0 | 2 | 4 | 9) {
        x * (0.0 - current.anchor[2]) + new_size.x + margin
    } else if matches!(preset, 5 | 7 | 8 | 13) {
        x * (0.5 - current.anchor[2]) + new_size.x / 2.0
    } else {
        x * (1.0 - current.anchor[2]) - margin
    };
    let bottom = if matches!(preset, 0 | 1 | 5 | 10) {
        y * (0.0 - current.anchor[3]) + new_size.y + margin
    } else if matches!(preset, 4 | 6 | 8 | 14) {
        y * (0.5 - current.anchor[3]) + new_size.y / 2.0
    } else {
        y * (1.0 - current.anchor[3]) - margin
    };
    current.offset = [left, top, right, bottom];
    if let Some(state) = state_mut(object) {
        *state = current;
    }
    size_changed(object);
    Ok(Variant::Nil)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{attach_child, make_node};
    use bodot_core::object::ObjectHandle;

    fn v2(x: f32, y: f32) -> Variant {
        Variant::Vector2(Vector2::new(x, y))
    }

    fn vec2(v: Variant) -> Vector2 {
        match v {
            Variant::Vector2(v) => v,
            other => panic!("expected Vector2, got {other:?}"),
        }
    }

    fn rect(v: Variant) -> Rect2 {
        match v {
            Variant::Rect2(r) => r,
            other => panic!("expected Rect2, got {other:?}"),
        }
    }

    fn approx(a: Vector2, b: Vector2) -> bool {
        (a - b).length() < 0.001
    }

    fn parent_with_child(parent_size: Vector2) -> (ObjectHandle, ObjectHandle) {
        init_control_class();
        let parent = make_node("Control", "Parent").unwrap();
        let child = make_node("Control", "Child").unwrap();
        {
            let mut parent_obj = parent.lock().unwrap();
            parent_obj.set("size", Variant::Vector2(parent_size));
            attach_child(&mut parent_obj, &child).unwrap();
        }
        (parent, child)
    }

    #[test]
    fn position_and_size_drive_offsets() {
        init_control_class();
        let node = make_node("Control", "Box").unwrap();
        let mut obj = node.lock().unwrap();
        obj.set("position", v2(10.0, 20.0));
        obj.set("size", v2(30.0, 40.0));
        assert!(approx(vec2(obj.call("get_position", &[]).unwrap()), Vector2::new(10.0, 20.0)));
        assert!(approx(vec2(obj.call("get_size", &[]).unwrap()), Vector2::new(30.0, 40.0)));
        let r = rect(obj.call("get_rect", &[]).unwrap());
        assert!(approx(r.position, Vector2::new(10.0, 20.0)));
        assert!(approx(r.size, Vector2::new(30.0, 40.0)));
        assert_eq!(obj.get("offset_left"), Variant::Float(10.0));
        assert_eq!(obj.get("offset_top"), Variant::Float(20.0));
        assert_eq!(obj.get("offset_right"), Variant::Float(40.0));
        assert_eq!(obj.get("offset_bottom"), Variant::Float(60.0));
    }

    #[test]
    fn minimum_size_clamps_and_grow_direction_applies() {
        init_control_class();
        let node = make_node("Control", "Box").unwrap();
        let mut obj = node.lock().unwrap();
        obj.set("position", v2(50.0, 50.0));
        obj.set("custom_minimum_size", v2(100.0, 30.0));
        obj.set("size", v2(10.0, 10.0));
        let size = vec2(obj.call("get_size", &[]).unwrap());
        assert!(approx(size, Vector2::new(100.0, 30.0)), "got {size:?}");
        let position = vec2(obj.call("get_position", &[]).unwrap());
        assert!(approx(position, Vector2::new(50.0, 50.0)), "got {position:?}");
        // Grow direction only matters when the anchors/offsets yield a rect below the
        // minimum: `set_size` clamps to the minimum before writing offsets.
        obj.set("grow_horizontal", Variant::Int(GROW_DIRECTION_BEGIN));
        obj.set("offset_right", Variant::Float(60.0));
        let position = vec2(obj.call("get_position", &[]).unwrap());
        assert!(approx(position, Vector2::new(-40.0, 50.0)), "got {position:?}");
        let size = vec2(obj.call("get_size", &[]).unwrap());
        assert!(approx(size, Vector2::new(100.0, 30.0)), "got {size:?}");
    }

    #[test]
    fn full_rect_preset_fills_parent() {
        let (parent, child) = parent_with_child(Vector2::new(200.0, 100.0));
        {
            let mut child_obj = child.lock().unwrap();
            child_obj
                .call("set_anchors_preset", &[Variant::Int(15)])
                .unwrap();
            child_obj
                .call(
                    "set_offsets_preset",
                    &[Variant::Int(15), Variant::Int(PRESET_MODE_MINSIZE), Variant::Int(0)],
                )
                .unwrap();
            let r = rect(child_obj.call("get_rect", &[]).unwrap());
            assert!(approx(r.position, Vector2::ZERO), "got {r:?}");
            assert!(approx(r.size, Vector2::new(200.0, 100.0)), "got {r:?}");
        }
        {
            let mut parent_obj = parent.lock().unwrap();
            parent_obj.set("size", v2(400.0, 300.0));
        }
        let mut child_obj = child.lock().unwrap();
        size_changed(&mut child_obj);
        let r = rect(child_obj.call("get_rect", &[]).unwrap());
        assert!(approx(r.size, Vector2::new(400.0, 300.0)), "got {r:?}");
    }

    #[test]
    fn anchors_keep_offset_roundtrip() {
        let (_parent, child) = parent_with_child(Vector2::new(100.0, 100.0));
        let mut obj = child.lock().unwrap();
        obj.set("position", v2(10.0, 10.0));
        obj.set("size", v2(20.0, 20.0));
        obj.call(
            "set_anchor",
            &[Variant::Int(SIDE_LEFT as i64), Variant::Float(0.5), Variant::Bool(true)],
        )
        .unwrap();
        // keep_offset=true keeps the offsets, so the node moves with the new anchor.
        let anchor = obj.call("get_anchor", &[Variant::Int(SIDE_LEFT as i64)]).unwrap();
        assert!((anchor.as_float() - 0.5).abs() < 0.001, "got {anchor:?}");
        let position = vec2(obj.call("get_position", &[]).unwrap());
        assert!(approx(position, Vector2::new(60.0, 10.0)), "got {position:?}");
    }

    #[test]
    fn nested_global_transform_and_focus() {
        let (parent, child) = parent_with_child(Vector2::new(100.0, 100.0));
        {
            let mut parent_obj = parent.lock().unwrap();
            parent_obj.set("position", v2(10.0, 20.0));
        }
        let mut obj = child.lock().unwrap();
        obj.set("position", v2(5.0, 5.0));
        obj.set("size", v2(10.0, 10.0));
        let global = vec2(obj.call("get_global_position", &[]).unwrap());
        assert!(approx(global, Vector2::new(15.0, 25.0)), "got {global:?}");
        let global_rect = rect(obj.call("get_global_rect", &[]).unwrap());
        assert!(approx(global_rect.position, Vector2::new(15.0, 25.0)), "got {global_rect:?}");
        assert!(!obj.call("has_focus", &[]).unwrap().as_bool());
        obj.call("grab_focus", &[]).unwrap();
        assert!(obj.call("has_focus", &[]).unwrap().as_bool());
        obj.call("release_focus", &[]).unwrap();
        assert!(!obj.call("has_focus", &[]).unwrap().as_bool());
    }
}
