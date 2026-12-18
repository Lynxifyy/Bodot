//! `Texture2D`, `ImageTexture` and `Sprite2D`, mirroring `scene/resources/texture.cpp`,
//! `scene/resources/image_texture.cpp` and `scene/2d/sprite_2d.cpp`.

use crate::canvas_item::{init_canvas_item_class, CanvasItemState};
use bodot_core::error::{Error, Result};
use bodot_core::io::image::{image_state, ImageFormat, ImageState};
use bodot_core::math::{Rect2, Vector2, Vector2i};
use bodot_core::object::{
    class_db, method, property, register_class, ClassInfo, Object, ObjectHandle, PropertyDef,
    PropertyInfo, PropertyUsage,
};
use bodot_core::variant::{Variant, VariantType};

fn handle_of(id: u64) -> Option<ObjectHandle> {
    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
}

fn object_id(value: Option<&Variant>) -> u64 {
    match value {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    }
}

/// Size of the `Image` referenced by an `ImageTexture`, or `None`.
fn texture_size(texture: u64) -> Option<Vector2i> {
    let handle = handle_of(texture)?;
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    let image = object.state::<ImageTextureState>()?;
    Some(Vector2i::new(image.width, image.height))
}

/// `ImageTexture` state: the backing image id plus cached size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageTextureState {
    pub image: u64,
    pub width: i32,
    pub height: i32,
    pub w3d: i32,
}

/// `Sprite2D` state (`scene/2d/sprite_2d.h`).
#[derive(Clone, Debug)]
pub struct Sprite2DState {
    pub texture: u64,
    pub centered: bool,
    pub offset: Vector2,
    pub flip_h: bool,
    pub flip_v: bool,
    pub hframes: i32,
    pub vframes: i32,
    pub frame: i32,
    pub region_enabled: bool,
    pub region_rect: Rect2,
    pub region_filter_clip_enabled: bool,
}

impl Default for Sprite2DState {
    fn default() -> Self {
        Self {
            texture: 0,
            centered: true,
            offset: Vector2::ZERO,
            flip_h: false,
            flip_v: false,
            hframes: 1,
            vframes: 1,
            frame: 0,
            region_enabled: false,
            region_rect: Rect2::new(Vector2::ZERO, Vector2::ZERO),
            region_filter_clip_enabled: false,
        }
    }
}

impl Sprite2DState {
    /// `Sprite2D::_get_rect_offset`.
    pub fn rect_offset(&self, size: Vector2) -> Vector2 {
        let mut offset = self.offset;
        if self.centered {
            offset -= size / 2.0;
        }
        offset
    }

    /// `Sprite2D::get_rect`: the frame rect in the sprite's local space.
    pub fn get_rect(&self) -> Rect2 {
        if self.texture == 0 {
            return Rect2::new(Vector2::ZERO, Vector2::ONE);
        }
        let size = if self.region_enabled {
            self.region_rect.size
        } else {
            match texture_size(self.texture) {
                Some(size) => Vector2::new(size.x as f32, size.y as f32),
                None => return Rect2::new(Vector2::ZERO, Vector2::ONE),
            }
        };
        let frame = Vector2::new(
            size.x / self.hframes.max(1) as f32,
            size.y / self.vframes.max(1) as f32,
        );
        let offset = self.rect_offset(frame);
        let frame = if frame == Vector2::ZERO { Vector2::ONE } else { frame };
        Rect2::new(offset, frame)
    }

    /// Source rect of the current frame inside the texture.
    pub fn frame_region(&self) -> Rect2 {
        let size = if self.region_enabled {
            self.region_rect
        } else if self.texture != 0 {
            match texture_size(self.texture) {
                Some(size) => Rect2::new(
                    Vector2::ZERO,
                    Vector2::new(size.x as f32, size.y as f32),
                ),
                None => Rect2::new(Vector2::ZERO, Vector2::ZERO),
            }
        } else {
            Rect2::new(Vector2::ZERO, Vector2::ZERO)
        };
        let frame_size = Vector2::new(
            size.size.x / self.hframes.max(1) as f32,
            size.size.y / self.vframes.max(1) as f32,
        );
        let column = (self.frame % self.hframes.max(1)) as f32;
        let row = (self.frame / self.hframes.max(1)) as f32;
        Rect2::new(
            size.position + Vector2::new(column * frame_size.x, row * frame_size.y),
            frame_size,
        )
    }
}

pub fn init_texture_classes() {
    bodot_core::io::resource_loader::init_resource_classes();
    init_canvas_item_class();
    crate::node::init_node_classes();
    if class_db().class_exists("Sprite2D") {
        return;
    }
    register_class(
        ClassInfo::new("Texture2D", Some("Resource"))
            .method(method("get_width", &[], VariantType::Int, m_texture_get_width))
            .method(method("get_height", &[], VariantType::Int, m_texture_get_height))
            .method(method("get_size", &[], VariantType::Vector2i, m_texture_get_size))
            .method(method("has_alpha", &[], VariantType::Bool, m_texture_has_alpha))
            .method(method("get_image", &[], VariantType::Object, m_texture_get_image))
            .method(method("get_rid", &[], VariantType::Rid, m_get_rid)),
    )
    .unwrap();

    register_class(
        ClassInfo::new("ImageTexture", Some("Texture2D"))
            .constructor(|| Box::new(ImageTextureState::default()))
            .method(method(
                "create_from_image",
                &[("image", VariantType::Object)],
                VariantType::Nil,
                m_create_from_image,
            ))
            .method(method(
                "set_image",
                &[("image", VariantType::Object)],
                VariantType::Nil,
                m_create_from_image,
            ))
            .method(method(
                "update",
                &[("image", VariantType::Object)],
                VariantType::Nil,
                m_create_from_image,
            ))
            .method(method("get_image", &[], VariantType::Object, m_image_texture_get_image))
            .method(method("get_width", &[], VariantType::Int, m_texture_get_width))
            .method(method("get_height", &[], VariantType::Int, m_texture_get_height))
            .method(method("get_size", &[], VariantType::Vector2i, m_texture_get_size))
            .method(method("has_alpha", &[], VariantType::Bool, m_image_texture_has_alpha)),
    )
    .unwrap();

    register_class(
        ClassInfo::new("Sprite2D", Some("Node2D"))
            .constructor(|| Box::new(Sprite2DState::default()))
            .property(property("texture", VariantType::Object, get_texture, set_texture))
            .property(PropertyDef {
                info: PropertyInfo::new("centered", VariantType::Bool),
                getter: Some(get_centered),
                setter: Some(set_centered),
                default: Some(Variant::Bool(true)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("offset", VariantType::Vector2),
                getter: Some(get_offset),
                setter: Some(set_offset),
                default: Some(Variant::Vector2(Vector2::ZERO)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("flip_h", VariantType::Bool),
                getter: Some(get_flip_h),
                setter: Some(set_flip_h),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("flip_v", VariantType::Bool),
                getter: Some(get_flip_v),
                setter: Some(set_flip_v),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("hframes", VariantType::Int),
                getter: Some(get_hframes),
                setter: Some(set_hframes),
                default: Some(Variant::Int(1)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("vframes", VariantType::Int),
                getter: Some(get_vframes),
                setter: Some(set_vframes),
                default: Some(Variant::Int(1)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("frame", VariantType::Int),
                getter: Some(get_frame),
                setter: Some(set_frame),
                default: Some(Variant::Int(0)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("region_enabled", VariantType::Bool),
                getter: Some(get_region_enabled),
                setter: Some(set_region_enabled),
                default: Some(Variant::Bool(false)),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("region_rect", VariantType::Rect2),
                getter: Some(get_region_rect),
                setter: Some(set_region_rect),
                default: Some(Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::ZERO))),
            })
            .property(PropertyDef {
                info: PropertyInfo::new("region_filter_clip_enabled", VariantType::Bool),
                getter: Some(get_region_filter_clip),
                setter: Some(set_region_filter_clip),
                default: Some(Variant::Bool(false)),
            })
            .method(method("set_texture", &[("texture", VariantType::Object)], VariantType::Nil, m_set_texture))
            .method(method("get_texture", &[], VariantType::Object, m_get_texture))
            .method(method("set_centered", &[("centered", VariantType::Bool)], VariantType::Nil, m_set_centered))
            .method(method("is_centered", &[], VariantType::Bool, m_is_centered))
            .method(method("set_offset", &[("offset", VariantType::Vector2)], VariantType::Nil, m_set_offset))
            .method(method("get_offset", &[], VariantType::Vector2, m_get_offset))
            .method(method("set_flip_h", &[("flip_h", VariantType::Bool)], VariantType::Nil, m_set_flip_h))
            .method(method("is_flipped_h", &[], VariantType::Bool, m_is_flipped_h))
            .method(method("set_flip_v", &[("flip_v", VariantType::Bool)], VariantType::Nil, m_set_flip_v))
            .method(method("is_flipped_v", &[], VariantType::Bool, m_is_flipped_v))
            .method(method("set_hframes", &[("hframes", VariantType::Int)], VariantType::Nil, m_set_hframes))
            .method(method("get_hframes", &[], VariantType::Int, m_get_hframes))
            .method(method("set_vframes", &[("vframes", VariantType::Int)], VariantType::Nil, m_set_vframes))
            .method(method("get_vframes", &[], VariantType::Int, m_get_vframes))
            .method(method("set_frame", &[("frame", VariantType::Int)], VariantType::Nil, m_set_frame))
            .method(method("get_frame", &[], VariantType::Int, m_get_frame))
            .method(method(
                "set_frame_coords",
                &[("coords", VariantType::Vector2i)],
                VariantType::Nil,
                m_set_frame_coords,
            ))
            .method(method("get_frame_coords", &[], VariantType::Vector2i, m_get_frame_coords))
            .method(method(
                "set_region_enabled",
                &[("enabled", VariantType::Bool)],
                VariantType::Nil,
                m_set_region_enabled,
            ))
            .method(method("is_region_enabled", &[], VariantType::Bool, m_is_region_enabled))
            .method(method(
                "set_region_rect",
                &[("rect", VariantType::Rect2)],
                VariantType::Nil,
                m_set_region_rect,
            ))
            .method(method("get_region_rect", &[], VariantType::Rect2, m_get_region_rect))
            .method(method("get_rect", &[], VariantType::Rect2, m_get_rect))
            .method(method(
                "is_pixel_opaque",
                &[("pos", VariantType::Vector2)],
                VariantType::Bool,
                m_is_pixel_opaque,
            ))
            .signal(bodot_core::object::signal("texture_changed", &[]))
            .signal(bodot_core::object::signal("frame_changed", &[]))
            .signal(bodot_core::object::signal("animation_changed", &[])),
    )
    .unwrap();
    class_db().set_property_usage("Sprite2D", "texture", PropertyUsage::STORAGE);
}

/// `Sprite2D` state of an object, for renderers and tests.
pub fn sprite_state(handle: &ObjectHandle) -> Option<Sprite2DState> {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<Sprite2DState>()
        .cloned()
}

fn sprite(object: &Object) -> std::result::Result<&Sprite2DState, String> {
    object
        .state::<Sprite2DState>()
        .ok_or_else(|| "not a Sprite2D".to_string())
}

fn sprite_mut(object: &mut Object) -> std::result::Result<&mut Sprite2DState, String> {
    object
        .state_mut::<Sprite2DState>()
        .ok_or_else(|| "not a Sprite2D".to_string())
}

fn texture_state(object: &Object) -> std::result::Result<&ImageTextureState, String> {
    object
        .state::<ImageTextureState>()
        .ok_or_else(|| "not an ImageTexture".to_string())
}

fn m_get_rid(_object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Rid(bodot_core::rid::Rid::none()))
}

fn m_texture_get_width(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(texture_state(object)?.width as i64))
}

fn m_texture_get_height(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(texture_state(object)?.height as i64))
}

fn m_texture_get_size(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = texture_state(object)?;
    Ok(Variant::Vector2i(Vector2i::new(state.width, state.height)))
}

fn m_texture_has_alpha(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = texture_state(object)?;
    let Some(image) = handle_of(state.image) else {
        return Ok(Variant::Bool(false));
    };
    let image = image.lock().unwrap_or_else(|e| e.into_inner());
    Ok(Variant::Bool(
        image
            .state::<ImageState>()
            .map(|s| s.format == ImageFormat::Rgba8 as i32)
            .unwrap_or(false),
    ))
}

fn m_texture_get_image(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = texture_state(object)?;
    Ok(Variant::Object(state.image))
}

fn m_create_from_image(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let image_id = object_id(args.first());
    if image_id == 0 {
        return Err("ImageTexture needs an Image".to_string());
    }
    let Some(image) = handle_of(image_id) else {
        return Err("Image is not alive".to_string());
    };
    let (width, height) = {
        let image = image.lock().unwrap_or_else(|e| e.into_inner());
        let state = image
            .state::<ImageState>()
            .ok_or_else(|| "object is not an Image".to_string())?;
        (state.width, state.height)
    };
    let state = object
        .state_mut::<ImageTextureState>()
        .ok_or_else(|| "not an ImageTexture".to_string())?;
    state.image = image_id;
    state.width = width;
    state.height = height;
    Ok(Variant::Nil)
}

fn m_image_texture_get_image(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Object(texture_state(object)?.image))
}

fn m_image_texture_has_alpha(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    m_texture_has_alpha(object, _args)
}

fn get_texture(object: &Object) -> Variant {
    match object.state::<Sprite2DState>().map(|s| s.texture).unwrap_or(0) {
        0 => Variant::Nil,
        id => Variant::Object(id),
    }
}

fn set_texture(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        let texture = object_id(Some(&value));
        if state.texture != texture {
            state.texture = texture;
            object.emit_signal("texture_changed", &[]);
        }
    }
}

fn get_centered(object: &Object) -> Variant {
    Variant::Bool(object.state::<Sprite2DState>().map(|s| s.centered).unwrap_or(true))
}

fn set_centered(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        state.centered = value.as_bool();
    }
}

fn get_offset(object: &Object) -> Variant {
    Variant::Vector2(object.state::<Sprite2DState>().map(|s| s.offset).unwrap_or(Vector2::ZERO))
}

fn set_offset(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Vector2(offset)) = (object.state_mut::<Sprite2DState>(), value) {
        state.offset = offset;
    }
}

fn get_flip_h(object: &Object) -> Variant {
    Variant::Bool(object.state::<Sprite2DState>().map(|s| s.flip_h).unwrap_or(false))
}

fn set_flip_h(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        state.flip_h = value.as_bool();
    }
}

fn get_flip_v(object: &Object) -> Variant {
    Variant::Bool(object.state::<Sprite2DState>().map(|s| s.flip_v).unwrap_or(false))
}

fn set_flip_v(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        state.flip_v = value.as_bool();
    }
}

fn get_hframes(object: &Object) -> Variant {
    Variant::Int(object.state::<Sprite2DState>().map(|s| s.hframes as i64).unwrap_or(1))
}

fn set_hframes(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        let frames = value.as_int().clamp(1, i32::MAX as i64) as i32;
        state.hframes = frames;
        state.frame = state.frame.min(frames * state.vframes - 1).max(0);
    }
}

fn get_vframes(object: &Object) -> Variant {
    Variant::Int(object.state::<Sprite2DState>().map(|s| s.vframes as i64).unwrap_or(1))
}

fn set_vframes(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        let frames = value.as_int().clamp(1, i32::MAX as i64) as i32;
        state.vframes = frames;
        state.frame = state.frame.min(state.hframes * frames - 1).max(0);
    }
}

fn get_frame(object: &Object) -> Variant {
    Variant::Int(object.state::<Sprite2DState>().map(|s| s.frame as i64).unwrap_or(0))
}

fn set_frame(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        let frame = value.as_int().clamp(0, (state.hframes * state.vframes - 1) as i64) as i32;
        if state.frame != frame {
            state.frame = frame;
            object.emit_signal("frame_changed", &[]);
        }
    }
}

fn get_region_enabled(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Sprite2DState>()
            .map(|s| s.region_enabled)
            .unwrap_or(false),
    )
}

fn set_region_enabled(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        state.region_enabled = value.as_bool();
    }
}

fn get_region_rect(object: &Object) -> Variant {
    Variant::Rect2(
        object
            .state::<Sprite2DState>()
            .map(|s| s.region_rect)
            .unwrap_or(Rect2::new(Vector2::ZERO, Vector2::ZERO)),
    )
}

fn set_region_rect(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::Rect2(rect)) = (object.state_mut::<Sprite2DState>(), value) {
        state.region_rect = rect;
    }
}

fn get_region_filter_clip(object: &Object) -> Variant {
    Variant::Bool(
        object
            .state::<Sprite2DState>()
            .map(|s| s.region_filter_clip_enabled)
            .unwrap_or(false),
    )
}

fn set_region_filter_clip(object: &mut Object, value: Variant) {
    if let Some(state) = object.state_mut::<Sprite2DState>() {
        state.region_filter_clip_enabled = value.as_bool();
    }
}

fn m_set_texture(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_texture(object, args.first().cloned().unwrap_or(Variant::Nil));
    Ok(Variant::Nil)
}

fn m_get_texture(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(get_texture(object))
}

fn m_set_centered(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_centered(object, args.first().cloned().unwrap_or(Variant::Bool(true)));
    Ok(Variant::Nil)
}

fn m_is_centered(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(sprite(object)?.centered))
}

fn m_set_offset(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_offset(object, args.first().cloned().unwrap_or(Variant::Vector2(Vector2::ZERO)));
    Ok(Variant::Nil)
}

fn m_get_offset(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Vector2(sprite(object)?.offset))
}

fn m_set_flip_h(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_flip_h(object, args.first().cloned().unwrap_or(Variant::Bool(false)));
    Ok(Variant::Nil)
}

fn m_is_flipped_h(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(sprite(object)?.flip_h))
}

fn m_set_flip_v(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_flip_v(object, args.first().cloned().unwrap_or(Variant::Bool(false)));
    Ok(Variant::Nil)
}

fn m_is_flipped_v(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(sprite(object)?.flip_v))
}

fn m_set_hframes(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_hframes(object, args.first().cloned().unwrap_or(Variant::Int(1)));
    Ok(Variant::Nil)
}

fn m_get_hframes(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(sprite(object)?.hframes as i64))
}

fn m_set_vframes(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_vframes(object, args.first().cloned().unwrap_or(Variant::Int(1)));
    Ok(Variant::Nil)
}

fn m_get_vframes(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(sprite(object)?.vframes as i64))
}

fn m_set_frame(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_frame(object, args.first().cloned().unwrap_or(Variant::Int(0)));
    Ok(Variant::Nil)
}

fn m_get_frame(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(sprite(object)?.frame as i64))
}

fn m_set_frame_coords(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(Variant::Vector2i(coords)) = args.first() else {
        return Err("set_frame_coords expects a Vector2i".to_string());
    };
    let state = sprite_mut(object)?;
    let frame = coords.y * state.hframes + coords.x;
    let frame = frame.clamp(0, state.hframes * state.vframes - 1);
    if state.frame != frame {
        state.frame = frame;
        object.emit_signal("frame_changed", &[]);
    }
    Ok(Variant::Nil)
}

fn m_get_frame_coords(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = sprite(object)?;
    let hframes = state.hframes.max(1);
    Ok(Variant::Vector2i(Vector2i::new(
        state.frame % hframes,
        state.frame / hframes,
    )))
}

fn m_set_region_enabled(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_region_enabled(object, args.first().cloned().unwrap_or(Variant::Bool(false)));
    Ok(Variant::Nil)
}

fn m_is_region_enabled(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(sprite(object)?.region_enabled))
}

fn m_set_region_rect(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    set_region_rect(object, args.first().cloned().unwrap_or(Variant::Rect2(Rect2::new(Vector2::ZERO, Vector2::ZERO))));
    Ok(Variant::Nil)
}

fn m_get_region_rect(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Rect2(sprite(object)?.region_rect))
}

fn m_get_rect(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Rect2(sprite(object)?.get_rect()))
}

/// `Sprite2D::is_pixel_opaque`: samples the backing image for the clicked point.
fn m_is_pixel_opaque(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(Variant::Vector2(point)) = args.first() else {
        return Err("is_pixel_opaque expects a Vector2".to_string());
    };
    let state = sprite(object)?.clone();
    if state.texture == 0 {
        return Ok(Variant::Bool(false));
    }
    let Some(texture) = handle_of(state.texture) else {
        return Ok(Variant::Bool(false));
    };
    let image_id = {
        let texture = texture.lock().unwrap_or_else(|e| e.into_inner());
        match texture.state::<ImageTextureState>() {
            Some(texture_state) => texture_state.image,
            None => return Ok(Variant::Bool(false)),
        }
    };
    let Some(image) = handle_of(image_id) else {
        return Ok(Variant::Bool(false));
    };
    let image = image.lock().unwrap_or_else(|e| e.into_inner());
    let Some(image_state) = image.state::<ImageState>() else {
        return Ok(Variant::Bool(false));
    };

    let mut local = *point;
    if state.flip_h {
        local.x = -local.x;
    }
    if state.flip_v {
        local.y = -local.y;
    }
    let rect = state.get_rect();
    if !rect.has_point(local) {
        return Ok(Variant::Bool(false));
    }
    let frame = state.frame_region();
    let scale = Vector2::new(
        frame.size.x / rect.size.x,
        frame.size.y / rect.size.y,
    );
    let pixel = Vector2::new(
        frame.position.x + (local.x - rect.position.x) * scale.x,
        frame.position.y + (local.y - rect.position.y) * scale.y,
    );
    let color = image_state
        .get_pixel(pixel.x as i32, pixel.y as i32)
        .map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Bool(color.a > 0.0))
}

/// Builds an `ImageTexture` from an `Image` handle (test/import helper).
pub fn make_image_texture(image: &ObjectHandle) -> ObjectHandle {
    init_texture_classes();
    let handle = class_db()
        .instantiate("ImageTexture")
        .expect("ImageTexture is registered");
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let id = image
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        let _ = m_create_from_image(&mut object, &[Variant::Object(id)]);
    }
    handle
}

/// Creates a `Sprite2D` with a texture assigned.
pub fn make_sprite(texture: &ObjectHandle) -> Result<ObjectHandle> {
    init_texture_classes();
    let sprite = class_db().instantiate("Sprite2D").ok_or(Error::InvalidData)?;
    {
        let mut object = sprite.lock().unwrap_or_else(|e| e.into_inner());
        let id = texture
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_instance_id()
            .get_id();
        set_texture(&mut object, Variant::Object(id));
    }
    Ok(sprite)
}

/// Ensures a `Sprite2D` also carries `CanvasItemState` (it is in the class chain, but
/// constructing through `make_sprite` documents the dependency).
pub fn has_canvas_item(handle: &ObjectHandle) -> bool {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<CanvasItemState>()
        .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bodot_core::io::image::{make_image, ImageFormat};
    use bodot_core::math::Color;

    fn image(width: i32, height: i32) -> ObjectHandle {
        let image = make_image(width, height, ImageFormat::Rgba8);
        image
    }

    #[test]
    fn image_texture_reports_the_image_size() {
        let texture = make_image_texture(&image(16, 8));
        let mut object = texture.lock().unwrap();
        assert_eq!(object.call("get_width", &[]).unwrap(), Variant::Int(16));
        assert_eq!(object.call("get_height", &[]).unwrap(), Variant::Int(8));
        assert_eq!(
            object.call("get_size", &[]).unwrap(),
            Variant::Vector2i(Vector2i::new(16, 8))
        );
    }

    #[test]
    fn sprite_rect_is_centered_and_frame_split() {
        let texture = make_image_texture(&image(16, 8));
        let sprite = make_sprite(&texture).unwrap();
        let mut object = sprite.lock().unwrap();
        let rect = match object.call("get_rect", &[]).unwrap() {
            Variant::Rect2(rect) => rect,
            other => panic!("get_rect returned {other:?}"),
        };
        assert_eq!(rect.position, Vector2::new(-8.0, -4.0));
        assert_eq!(rect.size, Vector2::new(16.0, 8.0));

        object.set("hframes", Variant::Int(4));
        object.set("vframes", Variant::Int(2));
        let rect = match object.call("get_rect", &[]).unwrap() {
            Variant::Rect2(rect) => rect,
            other => panic!("get_rect returned {other:?}"),
        };
        assert_eq!(rect.size, Vector2::new(4.0, 4.0));
        assert_eq!(rect.position, Vector2::new(-2.0, -2.0));

        object.set("frame", Variant::Int(5));
        assert_eq!(
            object.call("get_frame_coords", &[]).unwrap(),
            Variant::Vector2i(Vector2i::new(1, 1))
        );
        let region = match object.call("get_frame_coords", &[]).unwrap() {
            Variant::Vector2i(coords) => coords,
            other => panic!("frame coords {other:?}"),
        };
        assert_eq!(region, Vector2i::new(1, 1));
        // Frame 5 of a 4x2 sheet starts at (1 * 4, 1 * 4).
        let region = object
            .state::<Sprite2DState>()
            .unwrap()
            .frame_region();
        assert_eq!(region.position, Vector2::new(4.0, 4.0));

        object.set("frame", Variant::Int(99));
        assert_eq!(object.get("frame"), Variant::Int(7));
    }

    #[test]
    fn sprite_pixel_opacity_samples_the_image() {
        let image = image(4, 4);
        {
            let mut image_object = image.lock().unwrap();
            image_object
                .call("fill", &[Variant::Color(Color::new(0.0, 0.0, 0.0, 0.0))])
                .unwrap();
            image_object
                .call(
                    "set_pixel",
                    &[
                        Variant::Int(0),
                        Variant::Int(0),
                        Variant::Color(Color::new(1.0, 1.0, 1.0, 1.0)),
                    ],
                )
                .unwrap();
        }
        let texture = make_image_texture(&image);
        let sprite = make_sprite(&texture).unwrap();
        let mut object = sprite.lock().unwrap();
        // Centered 4x4 sprite: local (-2,-2) is the top-left texel.
        assert_eq!(
            object
                .call("is_pixel_opaque", &[Variant::Vector2(Vector2::new(-2.0, -2.0))])
                .unwrap(),
            Variant::Bool(true)
        );
        assert_eq!(
            object
                .call("is_pixel_opaque", &[Variant::Vector2(Vector2::new(1.0, 1.0))])
                .unwrap(),
            Variant::Bool(false)
        );
        assert_eq!(
            object
                .call("is_pixel_opaque", &[Variant::Vector2(Vector2::new(50.0, 50.0))])
                .unwrap(),
            Variant::Bool(false)
        );
    }

    #[test]
    fn sprite_carries_canvas_item_state() {
        let texture = make_image_texture(&image(2, 2));
        let sprite = make_sprite(&texture).unwrap();
        assert!(has_canvas_item(&sprite));
    }
}
