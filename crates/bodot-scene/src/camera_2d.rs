//! `Camera2D` and `CanvasLayer`, mirroring `scene/2d/camera_2d.cpp` and
//! `scene/main/canvas_layer.cpp`.
//!
//! `get_camera_transform` follows upstream step for step: drag margins, position and
//! rotation smoothing, the two limit passes (smoothed inside the camera position pass,
//! unsmoothed afterwards), then `scale_basis` -> `set_rotation` -> `set_origin` and the
//! affine inverse that becomes the viewport's canvas transform.

use crate::canvas_item::init_canvas_item_class;
use crate::node::global_transform_of;
use bodot_core::math::{Rect2, Transform2D, Vector2};
use bodot_core::object::{
    class_db, method, property, register_class, ClassInfo, Object, ObjectHandle, PropertyDef,
    PropertyInfo, PropertyUsage,
};
use bodot_core::variant::{Variant, VariantType};

pub const ANCHOR_MODE_DRAG_CENTER: i64 = 0;
pub const ANCHOR_MODE_FIXED_TOP_LEFT: i64 = 1;

const SIDE_LEFT: usize = 0;
const SIDE_TOP: usize = 1;
const SIDE_RIGHT: usize = 2;
const SIDE_BOTTOM: usize = 3;

/// `Camera2D` state (`scene/2d/camera_2d.h`).
#[derive(Clone, Debug)]
pub struct Camera2DState {
    pub offset: Vector2,
    pub anchor_mode: i64,
    pub ignore_rotation: bool,
    pub enabled: bool,
    pub zoom: Vector2,
    pub process_callback: i64,
    pub limit: [f32; 4],
    pub limit_enabled: bool,
    pub limit_smoothed: bool,
    pub position_smoothing_enabled: bool,
    pub position_smoothing_speed: f32,
    pub rotation_smoothing_enabled: bool,
    pub rotation_smoothing_speed: f32,
    pub drag_horizontal_enabled: bool,
    pub drag_vertical_enabled: bool,
    pub drag_margin: [f32; 4],
    pub drag_horizontal_offset: f32,
    pub drag_vertical_offset: f32,
    /// Last camera position used for drag clamping (upstream `camera_pos`).
    pub camera_pos: Vector2,
    pub smoothed_camera_pos: Vector2,
    pub camera_angle: f32,
    pub camera_screen_center: Vector2,
    pub first: bool,
    /// Viewport size the camera projects into. Set by the viewport/window; defaults to
    /// the project viewport size.
    pub screen_size: Vector2,
    pub current: bool,
    pub custom_viewport: u64,
    pub drag_horizontal_offset_changed: bool,
    pub drag_vertical_offset_changed: bool,
}

impl Default for Camera2DState {
    fn default() -> Self {
        Self {
            offset: Vector2::ZERO,
            anchor_mode: ANCHOR_MODE_DRAG_CENTER,
            ignore_rotation: false,
            enabled: true,
            zoom: Vector2::ONE,
            process_callback: 1,
            limit: [-10_000_000.0, -10_000_000.0, 10_000_000.0, 10_000_000.0],
            limit_enabled: false,
            limit_smoothed: false,
            position_smoothing_enabled: false,
            position_smoothing_speed: 5.0,
            rotation_smoothing_enabled: false,
            rotation_smoothing_speed: 5.0,
            drag_horizontal_enabled: false,
            drag_vertical_enabled: false,
            drag_margin: [0.2, 0.2, 0.2, 0.2],
            drag_horizontal_offset: 0.0,
            drag_vertical_offset: 0.0,
            camera_pos: Vector2::ZERO,
            smoothed_camera_pos: Vector2::ZERO,
            camera_angle: 0.0,
            camera_screen_center: Vector2::ZERO,
            first: true,
            screen_size: Vector2::new(1152.0, 648.0),
            current: false,
            custom_viewport: 0,
            drag_horizontal_offset_changed: false,
            drag_vertical_offset_changed: false,
        }
    }
}

impl Camera2DState {
    fn zoom_scale(&self) -> Vector2 {
        Vector2::new(1.0 / self.zoom.x, 1.0 / self.zoom.y)
    }

    /// `Camera2D::get_camera_transform`. `delta` feeds the smoothing terms; pass the
    /// process delta of the active callback.
    pub fn get_camera_transform(&mut self, global: Transform2D, delta: f32) -> Transform2D {
        let screen_size = self.screen_size;
        let zoom_scale = self.zoom_scale();
        let new_camera_pos = global.columns[2];
        let mut camera_pos = self.camera_pos;
        let ret_camera_pos;

        if !self.first {
            if self.anchor_mode == ANCHOR_MODE_DRAG_CENTER {
                if self.drag_horizontal_enabled && !self.drag_horizontal_offset_changed {
                    camera_pos.x = camera_pos
                        .x
                        .min(new_camera_pos.x + screen_size.x * 0.5 * zoom_scale.x * self.drag_margin[SIDE_LEFT]);
                    camera_pos.x = camera_pos
                        .x
                        .max(new_camera_pos.x - screen_size.x * 0.5 * zoom_scale.x * self.drag_margin[SIDE_RIGHT]);
                } else {
                    camera_pos.x = if self.drag_horizontal_offset < 0.0 {
                        new_camera_pos.x
                            + screen_size.x * 0.5 * self.drag_margin[SIDE_RIGHT] * self.drag_horizontal_offset
                    } else {
                        new_camera_pos.x
                            + screen_size.x * 0.5 * self.drag_margin[SIDE_LEFT] * self.drag_horizontal_offset
                    };
                    self.drag_horizontal_offset_changed = false;
                }

                if self.drag_vertical_enabled && !self.drag_vertical_offset_changed {
                    camera_pos.y = camera_pos
                        .y
                        .min(new_camera_pos.y + screen_size.y * 0.5 * zoom_scale.y * self.drag_margin[SIDE_TOP]);
                    camera_pos.y = camera_pos
                        .y
                        .max(new_camera_pos.y - screen_size.y * 0.5 * zoom_scale.y * self.drag_margin[SIDE_BOTTOM]);
                } else {
                    camera_pos.y = if self.drag_vertical_offset < 0.0 {
                        new_camera_pos.y
                            + screen_size.y * 0.5 * self.drag_margin[SIDE_BOTTOM] * self.drag_vertical_offset
                    } else {
                        new_camera_pos.y
                            + screen_size.y * 0.5 * self.drag_margin[SIDE_TOP] * self.drag_vertical_offset
                    };
                    self.drag_vertical_offset_changed = false;
                }
            } else if self.anchor_mode == ANCHOR_MODE_FIXED_TOP_LEFT {
                camera_pos = new_camera_pos;
            }

            let screen_offset = if self.anchor_mode == ANCHOR_MODE_DRAG_CENTER {
                screen_size * 0.5 * zoom_scale
            } else {
                Vector2::ZERO
            };
            let mut screen_rect = Rect2::new(camera_pos - screen_offset, screen_size * zoom_scale);

            if self.limit_enabled && self.limit_smoothed {
                let limit = self.limit;
                if limit[SIDE_LEFT] > limit[SIDE_RIGHT] - screen_rect.size.x {
                    camera_pos.x -= screen_rect.position.x
                        + (screen_rect.size.x - limit[SIDE_RIGHT] - limit[SIDE_LEFT]) / 2.0;
                } else if screen_rect.position.x < limit[SIDE_LEFT] {
                    camera_pos.x -= screen_rect.position.x - limit[SIDE_LEFT];
                } else if screen_rect.position.x + screen_rect.size.x > limit[SIDE_RIGHT] {
                    camera_pos.x -= screen_rect.position.x + screen_rect.size.x - limit[SIDE_RIGHT];
                }
                if limit[SIDE_TOP] > limit[SIDE_BOTTOM] - screen_rect.size.y {
                    camera_pos.y -= screen_rect.position.y
                        + (screen_rect.size.y - limit[SIDE_BOTTOM] - limit[SIDE_TOP]) / 2.0;
                } else if screen_rect.position.y < limit[SIDE_TOP] {
                    camera_pos.y -= screen_rect.position.y - limit[SIDE_TOP];
                } else if screen_rect.position.y + screen_rect.size.y > limit[SIDE_BOTTOM] {
                    camera_pos.y -= screen_rect.position.y + screen_rect.size.y - limit[SIDE_BOTTOM];
                }
                screen_rect.position = camera_pos - screen_offset;
            }

            if self.position_smoothing_enabled {
                let c = self.position_smoothing_speed * delta;
                self.smoothed_camera_pos = ((camera_pos - self.smoothed_camera_pos) * c) + self.smoothed_camera_pos;
                ret_camera_pos = self.smoothed_camera_pos;
            } else {
                self.smoothed_camera_pos = camera_pos;
                ret_camera_pos = camera_pos;
            }
            self.camera_pos = camera_pos;
        } else {
            self.smoothed_camera_pos = new_camera_pos;
            self.camera_pos = new_camera_pos;
            ret_camera_pos = new_camera_pos;
            self.first = false;
        }

        let mut screen_offset = if self.anchor_mode == ANCHOR_MODE_DRAG_CENTER {
            screen_size * 0.5 * zoom_scale
        } else {
            Vector2::ZERO
        };

        if !self.ignore_rotation {
            let global_rotation = global.get_rotation();
            if self.rotation_smoothing_enabled {
                let step = self.rotation_smoothing_speed * delta;
                self.camera_angle = lerp_angle(self.camera_angle, global_rotation, step);
            } else {
                self.camera_angle = global_rotation;
            }
            screen_offset = screen_offset.rotated(self.camera_angle);
        }

        let mut screen_rect = Rect2::new(ret_camera_pos - screen_offset, screen_size * zoom_scale);

        if self.limit_enabled && (!self.position_smoothing_enabled || !self.limit_smoothed) {
            let limit = self.limit;
            let bottom_right_corner =
                screen_rect.position + 2.0 * (ret_camera_pos - screen_rect.position);
            if limit[SIDE_LEFT] > limit[SIDE_RIGHT] - (bottom_right_corner.x - screen_rect.position.x) {
                screen_rect.position.x =
                    (limit[SIDE_LEFT] + limit[SIDE_RIGHT] - (bottom_right_corner.x - screen_rect.position.x)) / 2.0;
            } else if screen_rect.position.x < limit[SIDE_LEFT] {
                screen_rect.position.x = limit[SIDE_LEFT];
            } else if bottom_right_corner.x > limit[SIDE_RIGHT] {
                screen_rect.position.x =
                    limit[SIDE_RIGHT] - (bottom_right_corner.x - screen_rect.position.x);
            }

            if limit[SIDE_TOP] > limit[SIDE_BOTTOM] - (bottom_right_corner.y - screen_rect.position.y) {
                screen_rect.position.y =
                    (limit[SIDE_TOP] + limit[SIDE_BOTTOM] - (bottom_right_corner.y - screen_rect.position.y)) / 2.0;
            } else if screen_rect.position.y < limit[SIDE_TOP] {
                screen_rect.position.y = limit[SIDE_TOP];
            } else if bottom_right_corner.y > limit[SIDE_BOTTOM] {
                screen_rect.position.y =
                    limit[SIDE_BOTTOM] - (bottom_right_corner.y - screen_rect.position.y);
            }
        }

        if self.offset != Vector2::ZERO {
            screen_rect.position += self.offset;
        }

        // scale_basis(zoom) -> set_rotation(angle) -> set_origin(rect.position).
        let angle = if self.ignore_rotation { 0.0 } else { self.camera_angle };
        let mut xform = Transform2D::new(angle, Vector2::ZERO).scaled_local(zoom_scale);
        xform.columns[2] = screen_rect.position;

        self.camera_screen_center = xform * (screen_size * 0.5);
        xform.affine_inverse()
    }

    /// `Camera2D::align`: snaps the smoothed position to the drag offsets.
    pub fn align(&mut self, global: Transform2D) {
        let current = global.columns[2];
        let screen_size = self.screen_size;
        if self.anchor_mode == ANCHOR_MODE_DRAG_CENTER {
            self.camera_pos.x = if self.drag_horizontal_offset < 0.0 {
                current.x + screen_size.x * 0.5 * self.drag_margin[SIDE_RIGHT] * self.drag_horizontal_offset
            } else {
                current.x + screen_size.x * 0.5 * self.drag_margin[SIDE_LEFT] * self.drag_horizontal_offset
            };
            self.camera_pos.y = if self.drag_vertical_offset < 0.0 {
                current.y + screen_size.y * 0.5 * self.drag_margin[SIDE_TOP] * self.drag_vertical_offset
            } else {
                current.y + screen_size.y * 0.5 * self.drag_margin[SIDE_BOTTOM] * self.drag_vertical_offset
            };
        } else if self.anchor_mode == ANCHOR_MODE_FIXED_TOP_LEFT {
            self.camera_pos = current;
        }
        self.smoothed_camera_pos = self.camera_pos;
        self.first = true;
        self.drag_horizontal_offset_changed = false;
        self.drag_vertical_offset_changed = false;
    }
}

fn lerp_angle(from: f32, to: f32, weight: f32) -> f32 {
    let difference = (to - from).rem_euclid(std::f32::consts::TAU);
    let distance = if difference > std::f32::consts::PI {
        difference - std::f32::consts::TAU
    } else {
        difference
    };
    from + distance * weight
}

/// `CanvasLayer` state (`scene/main/canvas_layer.h`).
#[derive(Clone, Debug)]
pub struct CanvasLayerState {
    pub layer: i64,
    pub visible: bool,
    pub offset: Vector2,
    pub rotation: f32,
    pub scale: Vector2,
    pub transform: Transform2D,
    pub follow_viewport_enabled: bool,
    pub follow_viewport_scale: f32,
    pub custom_viewport: u64,
}

impl Default for CanvasLayerState {
    fn default() -> Self {
        Self {
            layer: 1,
            visible: true,
            offset: Vector2::ZERO,
            rotation: 0.0,
            scale: Vector2::ONE,
            transform: Transform2D::IDENTITY,
            follow_viewport_enabled: false,
            follow_viewport_scale: 1.0,
            custom_viewport: 0,
        }
    }
}

impl CanvasLayerState {
    /// `CanvasLayer::get_final_transform`: rotation/scale about the origin, then offset.
    pub fn final_transform(&self) -> Transform2D {
        let mut xform = Transform2D::new(self.rotation, self.offset).scaled_local(self.scale);
        xform = xform * self.transform;
        xform
    }
}

pub fn init_camera_classes() {
    init_canvas_item_class();
    crate::node::init_node_classes();
    if class_db().class_exists("Camera2D") {
        return;
    }
    register_class(
        ClassInfo::new("Camera2D", Some("Node2D"))
            .constructor(|| Box::new(Camera2DState::default()))
            .property(PropertyDef {
                info: PropertyInfo::new("offset", VariantType::Vector2),
                getter: Some(get_offset),
                setter: Some(set_offset),
                default: Some(Variant::Vector2(Vector2::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("anchor_mode", VariantType::Int),
                getter: Some(get_anchor_mode),
                setter: Some(set_anchor_mode),
                default: Some(Variant::Int(ANCHOR_MODE_DRAG_CENTER)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("ignore_rotation", VariantType::Bool),
                getter: Some(get_ignore_rotation),
                setter: Some(set_ignore_rotation),
                default: Some(Variant::Bool(true)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("enabled", VariantType::Bool),
                getter: Some(get_enabled),
                setter: Some(set_enabled),
                default: Some(Variant::Bool(true)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("zoom", VariantType::Vector2),
                getter: Some(get_zoom),
                setter: Some(set_zoom),
                default: Some(Variant::Vector2(Vector2::ONE)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("process_callback", VariantType::Int),
                getter: Some(get_process_callback),
                setter: Some(set_process_callback),
                default: Some(Variant::Int(1)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("limit_left", VariantType::Int),
                getter: Some(get_limit_left),
                setter: Some(set_limit_left),
                default: Some(Variant::Int(-10_000_000)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("limit_top", VariantType::Int),
                getter: Some(get_limit_top),
                setter: Some(set_limit_top),
                default: Some(Variant::Int(-10_000_000)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("limit_right", VariantType::Int),
                getter: Some(get_limit_right),
                setter: Some(set_limit_right),
                default: Some(Variant::Int(10_000_000)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("limit_bottom", VariantType::Int),
                getter: Some(get_limit_bottom),
                setter: Some(set_limit_bottom),
                default: Some(Variant::Int(10_000_000)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("limit_smoothed", VariantType::Bool),
                getter: Some(get_limit_smoothed),
                setter: Some(set_limit_smoothed),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("position_smoothing_enabled", VariantType::Bool),
                getter: Some(get_position_smoothing_enabled),
                setter: Some(set_position_smoothing_enabled),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("position_smoothing_speed", VariantType::Float),
                getter: Some(get_position_smoothing_speed),
                setter: Some(set_position_smoothing_speed),
                default: Some(Variant::Float(5.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("rotation_smoothing_enabled", VariantType::Bool),
                getter: Some(get_rotation_smoothing_enabled),
                setter: Some(set_rotation_smoothing_enabled),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("rotation_smoothing_speed", VariantType::Float),
                getter: Some(get_rotation_smoothing_speed),
                setter: Some(set_rotation_smoothing_speed),
                default: Some(Variant::Float(5.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_horizontal_enabled", VariantType::Bool),
                getter: Some(get_drag_horizontal_enabled),
                setter: Some(set_drag_horizontal_enabled),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_vertical_enabled", VariantType::Bool),
                getter: Some(get_drag_vertical_enabled),
                setter: Some(set_drag_vertical_enabled),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_left_margin", VariantType::Float),
                getter: Some(get_drag_left_margin),
                setter: Some(set_drag_left_margin),
                default: Some(Variant::Float(0.2)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_top_margin", VariantType::Float),
                getter: Some(get_drag_top_margin),
                setter: Some(set_drag_top_margin),
                default: Some(Variant::Float(0.2)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_right_margin", VariantType::Float),
                getter: Some(get_drag_right_margin),
                setter: Some(set_drag_right_margin),
                default: Some(Variant::Float(0.2)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_bottom_margin", VariantType::Float),
                getter: Some(get_drag_bottom_margin),
                setter: Some(set_drag_bottom_margin),
                default: Some(Variant::Float(0.2)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_horizontal_offset", VariantType::Float),
                getter: Some(get_drag_horizontal_offset),
                setter: Some(set_drag_horizontal_offset),
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("drag_vertical_offset", VariantType::Float),
                getter: Some(get_drag_vertical_offset),
                setter: Some(set_drag_vertical_offset),
                default: Some(Variant::Float(0.0)),
            })
            .method(method("align", &[], VariantType::Nil, m_align))
            .method(method("make_current", &[], VariantType::Nil, m_make_current))
            .method(method("is_current", &[], VariantType::Bool, m_is_current))
            .method(method("clear_current", &[], VariantType::Nil, m_clear_current))
            .method(method("set_enabled", &[("enabled", VariantType::Bool)], VariantType::Nil, m_set_enabled))
            .method(method("is_enabled", &[], VariantType::Bool, m_is_enabled))
            .method(method("set_zoom", &[("zoom", VariantType::Vector2)], VariantType::Nil, m_set_zoom))
            .method(method("get_zoom", &[], VariantType::Vector2, m_get_zoom))
            .method(method("set_offset", &[("offset", VariantType::Vector2)], VariantType::Nil, m_set_offset))
            .method(method("get_offset", &[], VariantType::Vector2, m_get_offset))
            .method(method(
                "set_anchor_mode",
                &[("anchor_mode", VariantType::Int)],
                VariantType::Nil,
                m_set_anchor_mode,
            ))
            .method(method("get_anchor_mode", &[], VariantType::Int, m_get_anchor_mode))
            .method(method(
                "set_ignore_rotation",
                &[("ignore", VariantType::Bool)],
                VariantType::Nil,
                m_set_ignore_rotation,
            ))
            .method(method("is_ignoring_rotation", &[], VariantType::Bool, m_is_ignoring_rotation))
            .method(method("get_screen_center_position", &[], VariantType::Vector2, m_get_screen_center_position))
            .method(method("get_target_position", &[], VariantType::Vector2, m_get_target_position))
            .method(method("get_camera_screen_center", &[], VariantType::Vector2, m_get_screen_center_position))
            .method(method("get_camera_position", &[], VariantType::Vector2, m_get_camera_position))
            .method(method("get_canvas_transform", &[], VariantType::Transform2D, m_get_canvas_transform))
            .method(method("reset_smoothing", &[], VariantType::Nil, m_reset_smoothing))
            .method(method("force_update_scroll", &[], VariantType::Nil, m_force_update_scroll))
            .method(method("set_limit", &[("margin", VariantType::Int), ("limit", VariantType::Int)], VariantType::Nil, m_set_limit))
            .method(method("get_limit", &[("margin", VariantType::Int)], VariantType::Int, m_get_limit))
            .method(method("set_limit_enabled", &[("limit_enabled", VariantType::Bool)], VariantType::Nil, m_set_limit_enabled))
            .method(method("is_limit_enabled", &[], VariantType::Bool, m_is_limit_enabled))
            .signal(bodot_core::object::signal("became_current", &[])),
    )
    .unwrap();

    register_class(
        ClassInfo::new("CanvasLayer", Some("Node"))
            .constructor(|| Box::new(CanvasLayerState::default()))
            .property(PropertyDef {
                info: PropertyInfo::new("layer", VariantType::Int),
                getter: Some(layer_get_layer),
                setter: Some(layer_set_layer),
                default: Some(Variant::Int(1)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("visible", VariantType::Bool),
                getter: Some(layer_get_visible),
                setter: Some(layer_set_visible),
                default: Some(Variant::Bool(true)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("offset", VariantType::Vector2),
                getter: Some(layer_get_offset),
                setter: Some(layer_set_offset),
                default: Some(Variant::Vector2(Vector2::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("rotation", VariantType::Float),
                getter: Some(layer_get_rotation),
                setter: Some(layer_set_rotation),
                default: Some(Variant::Float(0.0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("scale", VariantType::Vector2),
                getter: Some(layer_get_scale),
                setter: Some(layer_set_scale),
                default: Some(Variant::Vector2(Vector2::ONE)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("transform", VariantType::Transform2D),
                getter: Some(layer_get_transform),
                setter: Some(layer_set_transform),
                default: Some(Variant::Transform2D(Transform2D::IDENTITY)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("follow_viewport_enabled", VariantType::Bool),
                getter: Some(layer_get_follow),
                setter: Some(layer_set_follow),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("follow_viewport_scale", VariantType::Float),
                getter: Some(layer_get_follow_scale),
                setter: Some(layer_set_follow_scale),
                default: Some(Variant::Float(1.0)),
            })
            .method(method("set_layer", &[("layer", VariantType::Int)], VariantType::Nil, m_layer_set))
            .method(method("get_layer", &[], VariantType::Int, m_layer_get))
            .method(method("set_visible", &[("visible", VariantType::Bool)], VariantType::Nil, m_layer_visible))
            .method(method("is_visible", &[], VariantType::Bool, m_layer_is_visible))
            .method(method("show", &[], VariantType::Nil, m_layer_show))
            .method(method("hide", &[], VariantType::Nil, m_layer_hide))
            .method(method("set_offset", &[("offset", VariantType::Vector2)], VariantType::Nil, m_layer_offset))
            .method(method("get_offset", &[], VariantType::Vector2, m_layer_get_offset))
            .method(method("set_rotation", &[("radians", VariantType::Float)], VariantType::Nil, m_layer_rotation))
            .method(method("get_rotation", &[], VariantType::Float, m_layer_get_rotation))
            .method(method("set_scale", &[("scale", VariantType::Vector2)], VariantType::Nil, m_layer_scale))
            .method(method("get_scale", &[], VariantType::Vector2, m_layer_get_scale))
            .method(method("set_transform", &[("transform", VariantType::Transform2D)], VariantType::Nil, m_layer_transform))
            .method(method("get_transform", &[], VariantType::Transform2D, m_layer_get_transform))
            .method(method("get_final_transform", &[], VariantType::Transform2D, m_layer_final_transform))
            .signal(bodot_core::object::signal("visibility_changed", &[])),
    )
    .unwrap();
    class_db().set_property_usage("CanvasLayer", "transform", PropertyUsage::STORAGE);
}

fn camera(object: &Object) -> std::result::Result<&Camera2DState, String> {
    object
        .state::<Camera2DState>()
        .ok_or_else(|| "not a Camera2D".to_string())
}

fn camera_mut(object: &mut Object) -> std::result::Result<&mut Camera2DState, String> {
    object
        .state_mut::<Camera2DState>()
        .ok_or_else(|| "not a Camera2D".to_string())
}

fn float_arg(args: &[Variant], index: usize, default: f32) -> f32 {
    args.get(index).map(|v| v.as_float() as f32).unwrap_or(default)
}

fn int_arg(args: &[Variant], index: usize, default: i64) -> i64 {
    args.get(index).map(|v| v.as_int()).unwrap_or(default)
}

fn bool_arg(args: &[Variant], index: usize, default: bool) -> bool {
    args.get(index).map(|v| v.as_bool()).unwrap_or(default)
}

fn vector_arg(args: &[Variant], index: usize, default: Vector2) -> Vector2 {
    match args.get(index) {
        Some(Variant::Vector2(value)) => *value,
        _ => default,
    }
}

fn get_offset(object: &Object) -> Variant {
    Variant::Vector2(object.state::<Camera2DState>().map(|s| s.offset).unwrap_or(Vector2::ZERO))
}

fn set_offset(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector2(offset)) = (object.state_mut::<Camera2DState>(), value) {
        state.offset = offset;
    }
}

fn get_anchor_mode(object: &Object) -> Variant {
    Variant::Int(object.state::<Camera2DState>().map(|s| s.anchor_mode).unwrap_or(0))
}

fn set_anchor_mode(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.anchor_mode = value.as_int();
        state.first = true;
    }
}

fn get_ignore_rotation(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Camera2DState>()
            .map(|s| s.ignore_rotation)
            .unwrap_or(true),
    )
}

fn set_ignore_rotation(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.ignore_rotation = value.as_bool();
    }
}

fn get_enabled(object: &Object) -> Variant {
    Variant::Bool(object.state::<Camera2DState>().map(|s| s.enabled).unwrap_or(true))
}

fn set_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.enabled = value.as_bool();
    }
}

fn get_zoom(object: &Object) -> Variant {
    Variant::Vector2(object.state::<Camera2DState>().map(|s| s.zoom).unwrap_or(Vector2::ONE))
}

fn set_zoom(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector2(zoom)) = (object.state_mut::<Camera2DState>(), value) {
        state.zoom = Vector2::new(zoom.x.max(0.001), zoom.y.max(0.001));
    }
}

fn get_process_callback(object: &Object) -> Variant {
    Variant::Int(
        object
            .state::<Camera2DState>()
            .map(|s| s.process_callback)
            .unwrap_or(1),
    )
}

fn set_process_callback(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.process_callback = value.as_int();
    }
}

macro_rules! limit_accessors {
    ($($name:ident, $setter:ident, $index:expr, $field:ident);* $(;)?) => {
        $(
            fn $name(object: &Object) -> Variant {
                Variant::Int(
                    object
                        .state::<Camera2DState>()
                        .map(|s| s.limit[$index] as i64)
                        .unwrap_or(0),
                )
            }

            fn $setter(object: &mut Object, value: Variant) {
                if let Some(state) = object.state_mut::<Camera2DState>() {
                    state.limit[$index] = value.as_int() as f32;
                }
            }
        )*
    };
}

limit_accessors! {
    get_limit_left, set_limit_left, SIDE_LEFT, limit;
    get_limit_top, set_limit_top, SIDE_TOP, limit;
    get_limit_right, set_limit_right, SIDE_RIGHT, limit;
    get_limit_bottom, set_limit_bottom, SIDE_BOTTOM, limit;
}

macro_rules! drag_margin_accessors {
    ($($name:ident, $setter:ident, $index:expr);* $(;)?) => {
        $(
            fn $name(object: &Object) -> Variant {
                Variant::Float(
                    object
                        .state::<Camera2DState>()
                        .map(|s| s.drag_margin[$index])
                        .unwrap_or(0.2) as f64,
                )
            }

            fn $setter(object: &mut Object, value: Variant) {
                if let Some(state) = object.state_mut::<Camera2DState>() {
                    state.drag_margin[$index] = value.as_float() as f32;
                }
            }
        )*
    };
}

drag_margin_accessors! {
    get_drag_left_margin, set_drag_left_margin, SIDE_LEFT;
    get_drag_top_margin, set_drag_top_margin, SIDE_TOP;
    get_drag_right_margin, set_drag_right_margin, SIDE_RIGHT;
    get_drag_bottom_margin, set_drag_bottom_margin, SIDE_BOTTOM;
}

fn get_limit_smoothed(object: &Object) -> Variant {
    Variant::Bool(object.state::<Camera2DState>().map(|s| s.limit_smoothed).unwrap_or(false))
}

fn set_limit_smoothed(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.limit_smoothed = value.as_bool();
    }
}

fn get_position_smoothing_enabled(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Camera2DState>()
            .map(|s| s.position_smoothing_enabled)
            .unwrap_or(false),
    )
}

fn set_position_smoothing_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.position_smoothing_enabled = value.as_bool();
    }
}

fn get_position_smoothing_speed(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<Camera2DState>()
            .map(|s| s.position_smoothing_speed)
            .unwrap_or(5.0) as f64,
    )
}

fn set_position_smoothing_speed(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.position_smoothing_speed = value.as_float() as f32;
    }
}

fn get_rotation_smoothing_enabled(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Camera2DState>()
            .map(|s| s.rotation_smoothing_enabled)
            .unwrap_or(false),
    )
}

fn set_rotation_smoothing_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.rotation_smoothing_enabled = value.as_bool();
    }
}

fn get_rotation_smoothing_speed(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<Camera2DState>()
            .map(|s| s.rotation_smoothing_speed)
            .unwrap_or(5.0) as f64,
    )
}

fn set_rotation_smoothing_speed(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.rotation_smoothing_speed = value.as_float() as f32;
    }
}

fn get_drag_horizontal_enabled(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Camera2DState>()
            .map(|s| s.drag_horizontal_enabled)
            .unwrap_or(false),
    )
}

fn set_drag_horizontal_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.drag_horizontal_enabled = value.as_bool();
    }
}

fn get_drag_vertical_enabled(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Camera2DState>()
            .map(|s| s.drag_vertical_enabled)
            .unwrap_or(false),
    )
}

fn set_drag_vertical_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.drag_vertical_enabled = value.as_bool();
    }
}

fn get_drag_horizontal_offset(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<Camera2DState>()
            .map(|s| s.drag_horizontal_offset)
            .unwrap_or(0.0) as f64,
    )
}

fn set_drag_horizontal_offset(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.drag_horizontal_offset = value.as_float() as f32;
        state.drag_horizontal_offset_changed = true;
    }
}

fn get_drag_vertical_offset(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<Camera2DState>()
            .map(|s| s.drag_vertical_offset)
            .unwrap_or(0.0) as f64,
    )
}

fn set_drag_vertical_offset(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.drag_vertical_offset = value.as_float() as f32;
        state.drag_vertical_offset_changed = true;
    }
}

fn m_align(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let global = global_transform_of(object);
    camera_mut(object)?.align(global);
    Ok(Variant::Nil)
}

fn m_make_current(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = camera_mut(object)?;
    if !state.enabled {
        return Err("Camera2D is not enabled".to_string());
    }
    if !state.current {
        state.current = true;
        object.emit_signal("became_current", &[]);
    }
    Ok(Variant::Nil)
}

fn m_is_current(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(camera(object)?.current))
}

fn m_clear_current(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    camera_mut(object)?.current = false;
    Ok(Variant::Nil)
}

fn m_set_enabled(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_enabled(object, Variant::Bool(bool_arg(args, 0, true)));
    Ok(Variant::Nil)
}

fn m_is_enabled(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(camera(object)?.enabled))
}

fn m_set_zoom(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_zoom(object, Variant::Vector2(vector_arg(args, 0, Vector2::ONE)));
    Ok(Variant::Nil)
}

fn m_get_zoom(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(camera(object)?.zoom))
}

fn m_set_offset(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_offset(object, Variant::Vector2(vector_arg(args, 0, Vector2::ZERO)));
    Ok(Variant::Nil)
}

fn m_get_offset(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(camera(object)?.offset))
}

fn m_set_anchor_mode(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_anchor_mode(object, Variant::Int(int_arg(args, 0, 0)));
    Ok(Variant::Nil)
}

fn m_get_anchor_mode(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(camera(object)?.anchor_mode))
}

fn m_set_ignore_rotation(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_ignore_rotation(object, Variant::Bool(bool_arg(args, 0, true)));
    Ok(Variant::Nil)
}

fn m_is_ignoring_rotation(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(camera(object)?.ignore_rotation))
}

fn m_get_screen_center_position(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(camera(object)?.camera_screen_center))
}

fn m_get_target_position(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let global = global_transform_of(object);
    Ok(Variant::Vector2(global.columns[2]))
}

fn m_get_camera_position(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = camera(object)?;
    if state.position_smoothing_enabled {
        Ok(Variant::Vector2(state.smoothed_camera_pos))
    } else {
        Ok(Variant::Vector2(state.camera_pos))
    }
}

fn m_get_canvas_transform(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let global = global_transform_of(object);
    // Upstream updates `camera_screen_center` as a side effect of this call, so the
    // real state must be the one transformed, not a copy.
    let canvas = camera_mut(object)?.get_camera_transform(global, 1.0 / 60.0);
    Ok(Variant::Transform2D(canvas))
}

fn m_reset_smoothing(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let global = global_transform_of(object);
    camera_mut(object)?.align(global);
    Ok(Variant::Nil)
}

fn m_force_update_scroll(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let global = global_transform_of(object);
    camera_mut(object)?.get_camera_transform(global, 1.0 / 60.0);
    Ok(Variant::Nil)
}

fn m_set_limit(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let margin = int_arg(args, 0, 0);
    if !(0..4).contains(&margin) {
        return Err("Invalid margin".to_string());
    }
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.limit[margin as usize] = int_arg(args, 1, 0) as f32;
    }
    Ok(Variant::Nil)
}

fn m_get_limit(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let margin = int_arg(args, 0, 0);
    if !(0..4).contains(&margin) {
        return Err("Invalid margin".to_string());
    }
    Ok(Variant::Int(camera(object)?.limit[margin as usize] as i64))
}

fn m_set_limit_enabled(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(state) = object.state_mut::<Camera2DState>() {
        state.limit_enabled = bool_arg(args, 0, false);
    }
    Ok(Variant::Nil)
}

fn m_is_limit_enabled(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(camera(object)?.limit_enabled))
}

fn layer(object: &Object) -> std::result::Result<&CanvasLayerState, String> {
    object
        .state::<CanvasLayerState>()
        .ok_or_else(|| "not a CanvasLayer".to_string())
}

fn layer_mut(object: &mut Object) -> std::result::Result<&mut CanvasLayerState, String> {
    object
        .state_mut::<CanvasLayerState>()
        .ok_or_else(|| "not a CanvasLayer".to_string())
}

fn layer_get_layer(object: &Object) -> Variant {
    Variant::Int(object.state::<CanvasLayerState>().map(|s| s.layer).unwrap_or(1))
}

fn layer_set_layer(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasLayerState>() {
        state.layer = value.as_int();
    }
}

fn layer_get_visible(object: &Object) -> Variant {
    Variant::Bool(object.state::<CanvasLayerState>().map(|s| s.visible).unwrap_or(true))
}

fn layer_set_visible(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasLayerState>() {
        let visible = value.as_bool();
        if state.visible != visible {
            state.visible = visible;
            object.emit_signal("visibility_changed", &[]);
        }
    }
}

fn layer_get_offset(object: &Object) -> Variant {
    Variant::Vector2(object.state::<CanvasLayerState>().map(|s| s.offset).unwrap_or(Vector2::ZERO))
}

fn layer_set_offset(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector2(offset)) = (object.state_mut::<CanvasLayerState>(), value) {
        state.offset = offset;
    }
}

fn layer_get_rotation(object: &Object) -> Variant {
    Variant::Float(object.state::<CanvasLayerState>().map(|s| s.rotation).unwrap_or(0.0) as f64)
}

fn layer_set_rotation(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasLayerState>() {
        state.rotation = value.as_float() as f32;
    }
}

fn layer_get_scale(object: &Object) -> Variant {
    Variant::Vector2(object.state::<CanvasLayerState>().map(|s| s.scale).unwrap_or(Vector2::ONE))
}

fn layer_set_scale(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector2(scale)) = (object.state_mut::<CanvasLayerState>(), value) {
        state.scale = scale;
    }
}

fn layer_get_transform(object: &Object) -> Variant {
    Variant::Transform2D(
        object
            .state::<CanvasLayerState>()
            .map(|s| s.transform)
            .unwrap_or(Transform2D::IDENTITY),
    )
}

fn layer_set_transform(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Transform2D(transform)) = (object.state_mut::<CanvasLayerState>(), value) {
        state.transform = transform;
    }
}

fn layer_get_follow(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<CanvasLayerState>()
            .map(|s| s.follow_viewport_enabled)
            .unwrap_or(false),
    )
}

fn layer_set_follow(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasLayerState>() {
        state.follow_viewport_enabled = value.as_bool();
    }
}

fn layer_get_follow_scale(object: &Object) -> Variant {
    Variant::Float(
        object
            .state::<CanvasLayerState>()
            .map(|s| s.follow_viewport_scale)
            .unwrap_or(1.0) as f64,
    )
}

fn layer_set_follow_scale(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<CanvasLayerState>() {
        state.follow_viewport_scale = value.as_float() as f32;
    }
}

fn m_layer_set(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    layer_set_layer(object, Variant::Int(int_arg(args, 0, 1)));
    Ok(Variant::Nil)
}

fn m_layer_get(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(layer(object)?.layer))
}

fn m_layer_visible(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    layer_set_visible(object, Variant::Bool(bool_arg(args, 0, true)));
    Ok(Variant::Nil)
}

fn m_layer_is_visible(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(layer(object)?.visible))
}

fn m_layer_show(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    layer_set_visible(object, Variant::Bool(true));
    Ok(Variant::Nil)
}

fn m_layer_hide(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    layer_set_visible(object, Variant::Bool(false));
    Ok(Variant::Nil)
}

fn m_layer_offset(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    layer_set_offset(object, Variant::Vector2(vector_arg(args, 0, Vector2::ZERO)));
    Ok(Variant::Nil)
}

fn m_layer_get_offset(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(layer(object)?.offset))
}

fn m_layer_rotation(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    layer_set_rotation(object, Variant::Float(float_arg(args, 0, 0.0) as f64));
    Ok(Variant::Nil)
}

fn m_layer_get_rotation(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Float(layer(object)?.rotation as f64))
}

fn m_layer_scale(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    layer_set_scale(object, Variant::Vector2(vector_arg(args, 0, Vector2::ONE)));
    Ok(Variant::Nil)
}

fn m_layer_get_scale(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(layer(object)?.scale))
}

fn m_layer_transform(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    if let Some(Variant::Transform2D(transform)) = args.first() {
        layer_set_transform(object, Variant::Transform2D(*transform));
    }
    Ok(Variant::Nil)
}

fn m_layer_get_transform(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Transform2D(layer(object)?.transform))
}

fn m_layer_final_transform(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Transform2D(layer(object)?.final_transform()))
}

/// Builds a `Camera2D` with the given viewport size, ready to project.
pub fn make_camera(position: Vector2, screen_size: Vector2) -> ObjectHandle {
    init_camera_classes();
    let handle = class_db().instantiate("Camera2D").expect("Camera2D registered");
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        object.set("position", Variant::Vector2(position));
        if let Some(state) = object.state_mut::<Camera2DState>() {
            state.screen_size = screen_size;
        }
    }
    handle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_camera_maps_its_position_to_the_screen_center() {
        let camera = make_camera(Vector2::new(100.0, 200.0), Vector2::new(320.0, 180.0));
        let mut object = camera.lock().unwrap();
        let Variant::Transform2D(canvas) = object.call("get_canvas_transform", &[]).unwrap() else {
            panic!("no transform");
        };
        // The canvas transform is the inverse of the camera transform: the world point
        // under the camera lands on the middle of the screen.
        assert_eq!(canvas * Vector2::new(100.0, 200.0), Vector2::new(160.0, 90.0));
        assert_eq!(
            object.call("get_camera_screen_center", &[]).unwrap(),
            Variant::Vector2(Vector2::new(100.0, 200.0))
        );
    }

    #[test]
    fn zoom_scales_the_projection() {
        let camera = make_camera(Vector2::ZERO, Vector2::new(320.0, 180.0));
        let mut object = camera.lock().unwrap();
        object.set("zoom", Variant::Vector2(Vector2::new(2.0, 2.0)));
        let Variant::Transform2D(canvas) = object.call("get_canvas_transform", &[]).unwrap() else {
            panic!("no transform");
        };
        // Zoom 2 means one world unit covers two screen pixels.
        assert_eq!(canvas * Vector2::ZERO, Vector2::new(160.0, 90.0));
        assert_eq!(canvas.basis_xform(Vector2::new(1.0, 0.0)), Vector2::new(2.0, 0.0));
    }

    #[test]
    fn limits_clamp_the_visible_rect() {
        let camera = make_camera(Vector2::new(1000.0, 1000.0), Vector2::new(320.0, 180.0));
        let mut object = camera.lock().unwrap();
        object.call("set_limit_enabled", &[Variant::Bool(true)]).unwrap();
        object.call("set_limit", &[Variant::Int(0), Variant::Int(0)]).unwrap();
        object.call("set_limit", &[Variant::Int(1), Variant::Int(0)]).unwrap();
        object.call("set_limit", &[Variant::Int(2), Variant::Int(400)]).unwrap();
        object.call("set_limit", &[Variant::Int(3), Variant::Int(400)]).unwrap();
        let Variant::Transform2D(canvas) = object.call("get_canvas_transform", &[]).unwrap() else {
            panic!("no transform");
        };
        // Clamped to the right/bottom edge: the visible rect ends at (400, 400).
        assert_eq!(canvas * Vector2::new(400.0, 400.0), Vector2::new(320.0, 180.0));
        assert_eq!(canvas * Vector2::ZERO, Vector2::new(-80.0, -220.0));
    }

    #[test]
    fn anchor_mode_top_left_puts_the_camera_at_the_corner() {
        let camera = make_camera(Vector2::new(50.0, 60.0), Vector2::new(320.0, 180.0));
        let mut object = camera.lock().unwrap();
        object.set("anchor_mode", Variant::Int(ANCHOR_MODE_FIXED_TOP_LEFT));
        let Variant::Transform2D(canvas) = object.call("get_canvas_transform", &[]).unwrap() else {
            panic!("no transform");
        };
        assert_eq!(canvas * Vector2::ZERO, Vector2::new(-50.0, -60.0));
    }

    #[test]
    fn canvas_layer_final_transform_combines_rotation_scale_offset() {
        init_camera_classes();
        let layer = class_db().instantiate("CanvasLayer").unwrap();
        let mut object = layer.lock().unwrap();
        object.set("offset", Variant::Vector2(Vector2::new(10.0, 20.0)));
        object.set("scale", Variant::Vector2(Vector2::new(2.0, 3.0)));
        let Variant::Transform2D(xform) = object.call("get_final_transform", &[]).unwrap() else {
            panic!("no transform");
        };
        assert_eq!(xform * Vector2::new(1.0, 1.0), Vector2::new(12.0, 23.0));
    }
}
