//! `GradientTexture1D` and `GradientTexture2D`
//! (`scene/resources/gradient_texture.cpp`).
//!
//! The textures rebuild their backing `Image` on demand. Sampling follows
//! upstream exactly: linear fills project onto the fill segment, radial uses
//! the distance from `fill_from`, square takes the larger axis, and conic
//! wraps the signed angle.

use std::f32::consts::TAU;

use crate::gradient::GradientState;
use crate::sprite_2d::init_texture_classes;
use bodot_core::io::image::{init_image_class, ImageFormat, ImageState};
use bodot_core::math::{Color, Vector2};
use bodot_core::object::{
    class_db, method, property, register_class, signal, ClassInfo, Object, ObjectHandle,
};
use bodot_core::variant::{Variant, VariantType};

const MAX_TEXTURE_SIZE: i32 = 16384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Linear = 0,
    Radial = 1,
    Square = 2,
    Conic = 3,
}

impl Fill {
    fn from_int(value: i64) -> Self {
        match value {
            1 => Self::Radial,
            2 => Self::Square,
            3 => Self::Conic,
            _ => Self::Linear,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    None = 0,
    Repeat = 1,
    Mirror = 2,
}

impl Repeat {
    fn from_int(value: i64) -> Self {
        match value {
            1 => Self::Repeat,
            2 => Self::Mirror,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GradientTexture1DState {
    pub gradient: u64,
    pub width: i32,
    pub use_hdr: bool,
    pub image: u64,
}

impl Default for GradientTexture1DState {
    fn default() -> Self {
        Self {
            gradient: 0,
            width: 256,
            use_hdr: false,
            image: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GradientTexture2DState {
    pub gradient: u64,
    pub width: i32,
    pub height: i32,
    pub use_hdr: bool,
    pub fill: Fill,
    pub fill_from: Vector2,
    pub fill_to: Vector2,
    pub repeat: Repeat,
    pub image: u64,
}

impl Default for GradientTexture2DState {
    fn default() -> Self {
        Self {
            gradient: 0,
            width: 64,
            height: 64,
            use_hdr: false,
            fill: Fill::Linear,
            fill_from: Vector2::ZERO,
            fill_to: Vector2::new(1.0, 0.0),
            repeat: Repeat::None,
            image: 0,
        }
    }
}

fn handle_of(id: u64) -> Option<ObjectHandle> {
    bodot_core::object::ObjectDb::get(bodot_core::object::ObjectId::from_raw(id))
}

fn object_id(value: Option<&Variant>) -> u64 {
    match value {
        Some(Variant::Object(id)) => *id,
        _ => 0,
    }
}

fn emit_changed(object: &mut Object) {
    let _ = object.emit_signal("changed", &[]);
}

fn gradient_sample(gradient: u64, offset: f32) -> Option<Color> {
    let handle = handle_of(gradient)?;
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    object
        .state::<GradientState>()
        .map(|state| state.sample(offset))
}

fn gradient_point_count(gradient: u64) -> usize {
    let Some(handle) = handle_of(gradient) else {
        return 0;
    };
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    object
        .state::<GradientState>()
        .map(|state| state.points.len())
        .unwrap_or(0)
}

fn solid_gradient_color(gradient: u64) -> Color {
    let Some(handle) = handle_of(gradient) else {
        return Color::BLACK;
    };
    let object = handle.lock().unwrap_or_else(|e| e.into_inner());
    object
        .state::<GradientState>()
        .and_then(|state| state.points.first().map(|point| point.color))
        .unwrap_or(Color::BLACK)
}

fn color_to_rgba8(color: Color, out: &mut [u8]) {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    out[0] = channel(color.r);
    out[1] = channel(color.g);
    out[2] = channel(color.b);
    out[3] = channel(color.a);
}

fn make_image(width: i32, height: i32, use_hdr: bool, data: Vec<u8>) -> Option<u64> {
    init_image_class();
    let handle = Object::new("Image")?;
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        let state = object.state_mut::<ImageState>()?;
        *state = ImageState {
            width,
            height,
            mipmaps: false,
            format: if use_hdr {
                ImageFormat::Rgbaf as i32
            } else {
                ImageFormat::Rgba8 as i32
            },
            data,
        };
    }
    let id = handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_instance_id()
        .get_id();
    Some(id)
}

fn build_1d_image(state: &GradientTexture1DState) -> Option<u64> {
    let width = state.width;
    if width <= 0 {
        return None;
    }
    if gradient_point_count(state.gradient) == 0 {
        return None;
    }
    let mut data = if state.use_hdr {
        vec![0u8; width as usize * 16]
    } else {
        vec![0u8; width as usize * 4]
    };
    for x in 0..width {
        let offset = if width > 1 {
            x as f32 / (width - 1) as f32
        } else {
            0.0
        };
        let color = gradient_sample(state.gradient, offset).unwrap_or(Color::BLACK);
        if state.use_hdr {
            let base = x as usize * 16;
            for (index, channel) in [color.r, color.g, color.b, color.a].iter().enumerate() {
                data[base + index * 4..base + index * 4 + 4]
                    .copy_from_slice(&channel.to_le_bytes());
            }
        } else {
            color_to_rgba8(color, &mut data[x as usize * 4..x as usize * 4 + 4]);
        }
    }
    make_image(width, 1, state.use_hdr, data)
}

fn gradient_offset_at(state: &GradientTexture2DState, x: i32, y: i32) -> f32 {
    if state.fill_to == state.fill_from {
        return 0.0;
    }
    let mut position = Vector2::ZERO;
    if state.width > 1 {
        position.x = x as f32 / (state.width - 1) as f32;
    }
    if state.height > 1 {
        position.y = y as f32 / (state.height - 1) as f32;
    }
    let direction = state.fill_to - state.fill_from;
    let offset = match state.fill {
        Fill::Linear => {
            let length = direction.length_squared();
            let closest = if length <= f32::EPSILON {
                state.fill_from
            } else {
                state.fill_from + direction * (position - state.fill_from).dot(direction) / length
            };
            let mut offset = (closest - state.fill_from).length() / direction.length();
            if (closest - state.fill_from).dot(direction) < 0.0 {
                offset = -offset;
            }
            offset
        }
        Fill::Radial => (position - state.fill_from).length() / direction.length(),
        Fill::Square => {
            let numerator = (position.x - state.fill_from.x)
                .abs()
                .max((position.y - state.fill_from.y).abs());
            let denominator = (state.fill_to.x - state.fill_from.x)
                .abs()
                .max((state.fill_to.y - state.fill_from.y).abs());
            if denominator <= f32::EPSILON {
                0.0
            } else {
                numerator / denominator
            }
        }
        Fill::Conic => {
            let angle = direction.angle_to(position - state.fill_from);
            angle.rem_euclid(TAU) / TAU
        }
    };
    match state.repeat {
        Repeat::None => offset.clamp(0.0, 1.0),
        Repeat::Repeat => offset.rem_euclid(1.0),
        Repeat::Mirror => {
            let wrapped = offset.abs() % 2.0;
            if wrapped > 1.0 {
                2.0 - wrapped
            } else {
                wrapped
            }
        }
    }
}

fn build_2d_image(state: &GradientTexture2DState) -> Option<u64> {
    if state.width <= 0 || state.height <= 0 {
        return None;
    }
    let count = gradient_point_count(state.gradient);
    if count == 0 {
        return None;
    }
    let pixels = state.width as usize * state.height as usize;
    let mut data = if state.use_hdr {
        vec![0u8; pixels * 16]
    } else {
        vec![0u8; pixels * 4]
    };
    let solid = if count == 1 {
        Some(solid_gradient_color(state.gradient))
    } else {
        None
    };
    for y in 0..state.height {
        for x in 0..state.width {
            let color = solid.unwrap_or_else(|| {
                let offset = gradient_offset_at(state, x, y);
                gradient_sample(state.gradient, offset).unwrap_or(Color::BLACK)
            });
            let pixel = y as usize * state.width as usize + x as usize;
            if state.use_hdr {
                let base = pixel * 16;
                for (index, channel) in [color.r, color.g, color.b, color.a].iter().enumerate() {
                    data[base + index * 4..base + index * 4 + 4]
                        .copy_from_slice(&channel.to_le_bytes());
                }
            } else {
                color_to_rgba8(color, &mut data[pixel * 4..pixel * 4 + 4]);
            }
        }
    }
    make_image(state.width, state.height, state.use_hdr, data)
}

fn local_to_scene_get(object: &Object) -> Variant {
    Variant::Bool(object.resource().local_to_scene)
}

fn local_to_scene_set(object: &mut Object, value: Variant) {
    object.resource_mut().local_to_scene = value.as_bool();
}

fn state_1d(object: &Object) -> Option<&GradientTexture1DState> {
    object.state::<GradientTexture1DState>()
}

fn state_1d_mut(object: &mut Object) -> Option<&mut GradientTexture1DState> {
    object.state_mut::<GradientTexture1DState>()
}

fn state_2d(object: &Object) -> Option<&GradientTexture2DState> {
    object.state::<GradientTexture2DState>()
}

fn state_2d_mut(object: &mut Object) -> Option<&mut GradientTexture2DState> {
    object.state_mut::<GradientTexture2DState>()
}

fn m_1d_set_gradient(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let gradient = object_id(args.first());
    if let Some(state) = state_1d_mut(object) {
        state.gradient = gradient;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_1d_gradient(object: &Object) -> Variant {
    Variant::Object(state_1d(object).map(|state| state.gradient).unwrap_or(0))
}

fn m_1d_set_width(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let width = args.first().map(Variant::as_int).unwrap_or(256);
    if width <= 0 || width > MAX_TEXTURE_SIZE as i64 {
        return Err("Texture dimensions have to be within 1 to 16384".to_string());
    }
    if let Some(state) = state_1d_mut(object) {
        state.width = width as i32;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_1d_width(object: &Object) -> Variant {
    Variant::Int(state_1d(object).map(|state| state.width).unwrap_or(256) as i64)
}

fn m_1d_get_width(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_1d_width(object))
}

fn m_1d_set_use_hdr(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let enabled = args.first().map(Variant::as_bool).unwrap_or(false);
    if let Some(state) = state_1d_mut(object) {
        state.use_hdr = enabled;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_1d_use_hdr(object: &Object) -> Variant {
    Variant::Bool(state_1d(object).map(|state| state.use_hdr).unwrap_or(false))
}

fn m_1d_is_using_hdr(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_1d_use_hdr(object))
}

fn m_1d_get_image(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(state) = state_1d(object).cloned() else {
        return Ok(Variant::Nil);
    };
    let Some(image) = build_1d_image(&state) else {
        return Ok(Variant::Nil);
    };
    if let Some(state) = state_1d_mut(object) {
        state.image = image;
    }
    Ok(Variant::Object(image))
}

fn m_texture_get_rid(_object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Rid(bodot_core::rid::Rid::none()))
}

fn m_1d_has_alpha(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        state_1d(object)
            .map(|state| state.gradient != 0)
            .unwrap_or(false),
    ))
}

fn m_1d_get_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let width = state_1d(object).map(|state| state.width).unwrap_or(0);
    Ok(Variant::Vector2i(bodot_core::math::Vector2i::new(width, 1)))
}

fn m_2d_set_gradient(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let gradient = object_id(args.first());
    if let Some(state) = state_2d_mut(object) {
        state.gradient = gradient;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_2d_gradient(object: &Object) -> Variant {
    Variant::Object(state_2d(object).map(|state| state.gradient).unwrap_or(0))
}

fn m_2d_set_width(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let width = args.first().map(Variant::as_int).unwrap_or(64);
    if width <= 0 || width > MAX_TEXTURE_SIZE as i64 {
        return Err("Texture dimensions have to be within 1 to 16384".to_string());
    }
    if let Some(state) = state_2d_mut(object) {
        state.width = width as i32;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn m_2d_set_height(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let height = args.first().map(Variant::as_int).unwrap_or(64);
    if height <= 0 || height > MAX_TEXTURE_SIZE as i64 {
        return Err("Texture dimensions have to be within 1 to 16384".to_string());
    }
    if let Some(state) = state_2d_mut(object) {
        state.height = height as i32;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_2d_width(object: &Object) -> Variant {
    Variant::Int(state_2d(object).map(|state| state.width).unwrap_or(64) as i64)
}

fn g_2d_height(object: &Object) -> Variant {
    Variant::Int(state_2d(object).map(|state| state.height).unwrap_or(64) as i64)
}

fn m_2d_get_width(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_2d_width(object))
}

fn m_2d_get_height(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_2d_height(object))
}

fn m_2d_get_size(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let (width, height) = state_2d(object)
        .map(|state| (state.width, state.height))
        .unwrap_or((0, 0));
    Ok(Variant::Vector2i(bodot_core::math::Vector2i::new(
        width, height,
    )))
}

fn m_2d_set_use_hdr(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let enabled = args.first().map(Variant::as_bool).unwrap_or(false);
    if let Some(state) = state_2d_mut(object) {
        state.use_hdr = enabled;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_2d_use_hdr(object: &Object) -> Variant {
    Variant::Bool(state_2d(object).map(|state| state.use_hdr).unwrap_or(false))
}

fn m_2d_is_using_hdr(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_2d_use_hdr(object))
}

fn m_2d_set_fill(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let fill = Fill::from_int(args.first().map(Variant::as_int).unwrap_or(0));
    if let Some(state) = state_2d_mut(object) {
        state.fill = fill;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_2d_fill(object: &Object) -> Variant {
    Variant::Int(state_2d(object).map(|state| state.fill as i64).unwrap_or(0))
}

fn m_2d_get_fill(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_2d_fill(object))
}

fn m_2d_set_fill_from(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = match args.first() {
        Some(Variant::Vector2(value)) => *value,
        _ => Vector2::ZERO,
    };
    if let Some(state) = state_2d_mut(object) {
        state.fill_from = value;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_2d_fill_from(object: &Object) -> Variant {
    Variant::Vector2(
        state_2d(object)
            .map(|state| state.fill_from)
            .unwrap_or(Vector2::ZERO),
    )
}

fn m_2d_get_fill_from(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_2d_fill_from(object))
}

fn m_2d_set_fill_to(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let value = match args.first() {
        Some(Variant::Vector2(value)) => *value,
        _ => Vector2::ZERO,
    };
    if let Some(state) = state_2d_mut(object) {
        state.fill_to = value;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_2d_fill_to(object: &Object) -> Variant {
    Variant::Vector2(
        state_2d(object)
            .map(|state| state.fill_to)
            .unwrap_or(Vector2::ZERO),
    )
}

fn m_2d_get_fill_to(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_2d_fill_to(object))
}

fn m_2d_set_repeat(object: &mut Object, args: &[Variant]) -> Result<Variant, String> {
    let repeat = Repeat::from_int(args.first().map(Variant::as_int).unwrap_or(0));
    if let Some(state) = state_2d_mut(object) {
        state.repeat = repeat;
        state.image = 0;
    }
    emit_changed(object);
    Ok(Variant::Nil)
}

fn g_2d_repeat(object: &Object) -> Variant {
    Variant::Int(
        state_2d(object)
            .map(|state| state.repeat as i64)
            .unwrap_or(0),
    )
}

fn m_2d_get_repeat(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(g_2d_repeat(object))
}

fn m_2d_get_image(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    let Some(state) = state_2d(object).cloned() else {
        return Ok(Variant::Nil);
    };
    let Some(image) = build_2d_image(&state) else {
        return Ok(Variant::Nil);
    };
    if let Some(state) = state_2d_mut(object) {
        state.image = image;
    }
    Ok(Variant::Object(image))
}

fn m_2d_has_alpha(object: &mut Object, _args: &[Variant]) -> Result<Variant, String> {
    Ok(Variant::Bool(
        state_2d(object)
            .map(|state| state.gradient != 0)
            .unwrap_or(false),
    ))
}

/// Registers `GradientTexture1D` and `GradientTexture2D`.
pub fn init_gradient_texture_classes() {
    init_texture_classes();
    if !class_db().class_exists("GradientTexture1D") {
        register_class(
            ClassInfo::new("GradientTexture1D", Some("Texture2D"))
                .constructor(|| Box::new(GradientTexture1DState::default()))
                .signal(signal("changed", &[]))
                .method(method(
                    "set_gradient",
                    &[("gradient", VariantType::Object)],
                    VariantType::Nil,
                    m_1d_set_gradient,
                ))
                .method(method(
                    "get_gradient",
                    &[],
                    VariantType::Object,
                    |object, _| Ok(g_1d_gradient(object)),
                ))
                .method(method(
                    "set_width",
                    &[("width", VariantType::Int)],
                    VariantType::Nil,
                    m_1d_set_width,
                ))
                .method(method("get_width", &[], VariantType::Int, m_1d_get_width))
                .method(method(
                    "set_use_hdr",
                    &[("enabled", VariantType::Bool)],
                    VariantType::Nil,
                    m_1d_set_use_hdr,
                ))
                .method(method(
                    "is_using_hdr",
                    &[],
                    VariantType::Bool,
                    m_1d_is_using_hdr,
                ))
                .method(method(
                    "get_image",
                    &[],
                    VariantType::Object,
                    m_1d_get_image,
                ))
                .method(method("get_rid", &[], VariantType::Rid, m_texture_get_rid))
                .method(method("has_alpha", &[], VariantType::Bool, m_1d_has_alpha))
                .method(method(
                    "get_size",
                    &[],
                    VariantType::Vector2i,
                    m_1d_get_size,
                ))
                .property(property(
                    "gradient",
                    VariantType::Object,
                    g_1d_gradient,
                    |object, value| {
                        let _ = m_1d_set_gradient(object, &[value]);
                    },
                ))
                .property(property(
                    "width",
                    VariantType::Int,
                    g_1d_width,
                    |object, value| {
                        let _ = m_1d_set_width(object, &[value]);
                    },
                ))
                .property(property(
                    "use_hdr",
                    VariantType::Bool,
                    g_1d_use_hdr,
                    |object, value| {
                        let _ = m_1d_set_use_hdr(object, &[value]);
                    },
                ))
                .property(property(
                    "resource_local_to_scene",
                    VariantType::Bool,
                    local_to_scene_get,
                    local_to_scene_set,
                )),
        )
        .expect("GradientTexture1D");
    }

    if !class_db().class_exists("GradientTexture2D") {
        register_class(
            ClassInfo::new("GradientTexture2D", Some("Texture2D"))
                .constructor(|| Box::new(GradientTexture2DState::default()))
                .constant("FILL_LINEAR", 0)
                .constant("FILL_RADIAL", 1)
                .constant("FILL_SQUARE", 2)
                .constant("FILL_CONIC", 3)
                .constant("REPEAT_NONE", 0)
                .constant("REPEAT", 1)
                .constant("REPEAT_MIRROR", 2)
                .signal(signal("changed", &[]))
                .method(method(
                    "set_gradient",
                    &[("gradient", VariantType::Object)],
                    VariantType::Nil,
                    m_2d_set_gradient,
                ))
                .method(method(
                    "get_gradient",
                    &[],
                    VariantType::Object,
                    |object, _| Ok(g_2d_gradient(object)),
                ))
                .method(method(
                    "set_width",
                    &[("width", VariantType::Int)],
                    VariantType::Nil,
                    m_2d_set_width,
                ))
                .method(method(
                    "set_height",
                    &[("height", VariantType::Int)],
                    VariantType::Nil,
                    m_2d_set_height,
                ))
                .method(method("get_width", &[], VariantType::Int, m_2d_get_width))
                .method(method("get_height", &[], VariantType::Int, m_2d_get_height))
                .method(method(
                    "get_size",
                    &[],
                    VariantType::Vector2i,
                    m_2d_get_size,
                ))
                .method(method(
                    "set_use_hdr",
                    &[("enabled", VariantType::Bool)],
                    VariantType::Nil,
                    m_2d_set_use_hdr,
                ))
                .method(method(
                    "is_using_hdr",
                    &[],
                    VariantType::Bool,
                    m_2d_is_using_hdr,
                ))
                .method(method(
                    "set_fill",
                    &[("fill", VariantType::Int)],
                    VariantType::Nil,
                    m_2d_set_fill,
                ))
                .method(method("get_fill", &[], VariantType::Int, m_2d_get_fill))
                .method(method(
                    "set_fill_from",
                    &[("fill_from", VariantType::Vector2)],
                    VariantType::Nil,
                    m_2d_set_fill_from,
                ))
                .method(method(
                    "get_fill_from",
                    &[],
                    VariantType::Vector2,
                    m_2d_get_fill_from,
                ))
                .method(method(
                    "set_fill_to",
                    &[("fill_to", VariantType::Vector2)],
                    VariantType::Nil,
                    m_2d_set_fill_to,
                ))
                .method(method(
                    "get_fill_to",
                    &[],
                    VariantType::Vector2,
                    m_2d_get_fill_to,
                ))
                .method(method(
                    "set_repeat",
                    &[("repeat", VariantType::Int)],
                    VariantType::Nil,
                    m_2d_set_repeat,
                ))
                .method(method("get_repeat", &[], VariantType::Int, m_2d_get_repeat))
                .method(method(
                    "get_image",
                    &[],
                    VariantType::Object,
                    m_2d_get_image,
                ))
                .method(method("get_rid", &[], VariantType::Rid, m_texture_get_rid))
                .method(method("has_alpha", &[], VariantType::Bool, m_2d_has_alpha))
                .property(property(
                    "gradient",
                    VariantType::Object,
                    g_2d_gradient,
                    |object, value| {
                        let _ = m_2d_set_gradient(object, &[value]);
                    },
                ))
                .property(property(
                    "width",
                    VariantType::Int,
                    g_2d_width,
                    |object, value| {
                        let _ = m_2d_set_width(object, &[value]);
                    },
                ))
                .property(property(
                    "height",
                    VariantType::Int,
                    g_2d_height,
                    |object, value| {
                        let _ = m_2d_set_height(object, &[value]);
                    },
                ))
                .property(property(
                    "use_hdr",
                    VariantType::Bool,
                    g_2d_use_hdr,
                    |object, value| {
                        let _ = m_2d_set_use_hdr(object, &[value]);
                    },
                ))
                .property(property(
                    "fill",
                    VariantType::Int,
                    g_2d_fill,
                    |object, value| {
                        let _ = m_2d_set_fill(object, &[value]);
                    },
                ))
                .property(property(
                    "fill_from",
                    VariantType::Vector2,
                    g_2d_fill_from,
                    |object, value| {
                        let _ = m_2d_set_fill_from(object, &[value]);
                    },
                ))
                .property(property(
                    "fill_to",
                    VariantType::Vector2,
                    g_2d_fill_to,
                    |object, value| {
                        let _ = m_2d_set_fill_to(object, &[value]);
                    },
                ))
                .property(property(
                    "repeat",
                    VariantType::Int,
                    g_2d_repeat,
                    |object, value| {
                        let _ = m_2d_set_repeat(object, &[value]);
                    },
                ))
                .property(property(
                    "resource_local_to_scene",
                    VariantType::Bool,
                    local_to_scene_get,
                    local_to_scene_set,
                )),
        )
        .expect("GradientTexture2D");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::test_serial();
        crate::curve::init_curve_classes();
        guard
    }

    fn gradient_id() -> u64 {
        let gradient = Object::new("Gradient").unwrap();
        let object = gradient.lock().unwrap();
        object.get_instance_id().get_id()
    }

    fn image_pixel(texture: &mut Object, x: i32, y: i32) -> Color {
        let Variant::Object(id) = texture.call("get_image", &[]).unwrap() else {
            panic!("expected an image");
        };
        let handle = handle_of(id).expect("image handle");
        let object = handle.lock().unwrap();
        let state = object.state::<ImageState>().expect("image state");
        state.get_pixel(x, y).unwrap()
    }

    #[test]
    fn one_dimensional_texture_follows_the_gradient() {
        let _guard = setup();
        let gradient = gradient_id();
        let node = Object::new("GradientTexture1D").unwrap();
        let mut object = node.lock().unwrap();
        object.set("gradient", Variant::Object(gradient));
        object.set("width", Variant::Int(3));
        assert_eq!(object.get("width"), Variant::Int(3));
        assert_eq!(
            object.call("get_size", &[]).unwrap(),
            Variant::Vector2i(bodot_core::math::Vector2i::new(3, 1))
        );
        let left = image_pixel(&mut object, 0, 0);
        let middle = image_pixel(&mut object, 1, 0);
        let right = image_pixel(&mut object, 2, 0);
        assert!(left.is_equal_approx(Color::BLACK));
        assert!(
            (middle.r - 0.5).abs() < 0.01
                && (middle.g - 0.5).abs() < 0.01
                && (middle.b - 0.5).abs() < 0.01,
            "middle pixel {middle:?}"
        );
        assert!(right.is_equal_approx(Color::WHITE));
    }

    #[test]
    fn linear_fill_projects_onto_the_segment() {
        let _guard = setup();
        let gradient = gradient_id();
        let node = Object::new("GradientTexture2D").unwrap();
        let mut object = node.lock().unwrap();
        object.set("gradient", Variant::Object(gradient));
        object.set("width", Variant::Int(3));
        object.set("height", Variant::Int(2));
        assert_eq!(
            object.call("get_size", &[]).unwrap(),
            Variant::Vector2i(bodot_core::math::Vector2i::new(3, 2))
        );
        let left = image_pixel(&mut object, 0, 0);
        let right = image_pixel(&mut object, 2, 1);
        assert!(left.is_equal_approx(Color::BLACK));
        assert!(right.is_equal_approx(Color::WHITE));
        object.set("fill", Variant::Int(Fill::Radial as i64));
        assert_eq!(object.get("fill"), Variant::Int(1));
    }

    #[test]
    fn missing_gradient_yields_no_image() {
        let _guard = setup();
        let node = Object::new("GradientTexture1D").unwrap();
        let mut object = node.lock().unwrap();
        assert_eq!(object.call("get_image", &[]).unwrap(), Variant::Nil);
        assert_eq!(object.call("has_alpha", &[]).unwrap(), Variant::Bool(false));
    }
}
