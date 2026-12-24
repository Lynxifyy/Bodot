//! `Image`, mirroring `core/io/image.cpp`: format table, pixel access, fill, resize,
//! convert and flip for the uncompressed formats.
//!
//! Compressed layouts (BC/ETC/ASTC) keep their bytes verbatim; pixel access on them
//! fails exactly like upstream (`Can't get pixel from compressed format`).

use crate::error::{Error, Result};
use crate::math::Color;
use crate::object::{
    class_db, method, register_class, ClassInfo, Object, ObjectHandle, PropertyDef, PropertyInfo,
    PropertyUsage,
};
use crate::variant::{PackedByteArray, Variant, VariantType};

/// `Image::Format`, in upstream order (the numbers are part of the resource format).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ImageFormat {
    L8 = 0,
    La8 = 1,
    R8 = 2,
    Rg8 = 3,
    Rgb8 = 4,
    Rgba8 = 5,
    Rgba4444 = 6,
    Rgb565 = 7,
    Rf = 8,
    Rgf = 9,
    Rgbf = 10,
    Rgbaf = 11,
    Rh = 12,
    Rgh = 13,
    Rgbh = 14,
    Rgbah = 15,
    Rgbe9995 = 16,
    Dxt1 = 17,
    Dxt3 = 18,
    Dxt5 = 19,
    RgtcR = 20,
    RgtcRg = 21,
    BptcRgba = 22,
    BptcRgbf = 23,
    BptcRgbfu = 24,
    Etc = 25,
    Etc2R11 = 26,
    Etc2R11s = 27,
    Etc2Rg11 = 28,
    Etc2Rg11s = 29,
    Etc2Rgb8 = 30,
    Etc2Rgba8 = 31,
    Etc2Rgb8a1 = 32,
    Etc2RaAsRg = 33,
    Dxt5RaAsRg = 34,
    Astc4x4 = 35,
    Astc4x4Hdr = 36,
    Astc8x8 = 37,
    Astc8x8Hdr = 38,
    R16 = 39,
    Rg16 = 40,
    Rgb16 = 41,
    Rgba16 = 42,
    R16i = 43,
    Rg16i = 44,
    Rgb16i = 45,
    Rgba16i = 46,
    Astc6x6 = 47,
    Astc6x6Hdr = 48,
    Max = 49,
}

impl ImageFormat {
    pub fn from_int(value: i64) -> Option<Self> {
        if !(0..Self::Max as i64).contains(&value) {
            return None;
        }
        // The enum is contiguous, so the discriminant cast is sound for 0..Max.
        Some(unsafe { std::mem::transmute::<i32, ImageFormat>(value as i32) })
    }

    pub fn is_compressed(self) -> bool {
        matches!(
            self,
            Self::Dxt1
                | Self::Dxt3
                | Self::Dxt5
                | Self::RgtcR
                | Self::RgtcRg
                | Self::BptcRgba
                | Self::BptcRgbf
                | Self::BptcRgbfu
                | Self::Etc
                | Self::Etc2R11
                | Self::Etc2R11s
                | Self::Etc2Rg11
                | Self::Etc2Rg11s
                | Self::Etc2Rgb8
                | Self::Etc2Rgba8
                | Self::Etc2Rgb8a1
                | Self::Etc2RaAsRg
                | Self::Dxt5RaAsRg
                | Self::Astc4x4
                | Self::Astc4x4Hdr
                | Self::Astc8x8
                | Self::Astc8x8Hdr
                | Self::Astc6x6
                | Self::Astc6x6Hdr
        )
    }

    /// Bytes per pixel for uncompressed formats (`Image::get_format_pixel_size`).
    pub fn pixel_size(self) -> usize {
        if self.is_compressed() {
            return 0;
        }
        self.channels() * self.channel_bytes()
    }

    /// Channels stored per pixel (`Image::get_format_pixel_size` / channels).
    pub fn channels(self) -> usize {
        use ImageFormat::*;
        match self {
            L8 | R8 | Rf | Rh | R16 | R16i | RgtcR | Etc2R11 | Etc2R11s => 1,
            La8 | Rg8 | Rgf | Rgh | Rg16 | Rg16i | RgtcRg | Etc2Rg11 | Etc2Rg11s => 2,
            Rgb8 | Rgbf | Rgbh | Rgb16 | Rgb16i | Rgb565 | Etc2Rgb8 => 3,
            Rgba8 | Rgba4444 | Rgbaf | Rgbah | Rgba16 | Rgba16i | Rgbe9995 => 4,
            _ => 4,
        }
    }

    fn channel_bytes(self) -> usize {
        use ImageFormat::*;
        match self {
            Rf | Rgf | Rgbf | Rgbaf => 4,
            Rh | Rgh | Rgbh | Rgbah => 2,
            R16 | Rg16 | Rgb16 | Rgba16 | R16i | Rg16i | Rgb16i | Rgba16i => 2,
            _ => 1,
        }
    }

    pub fn name(self) -> &'static str {
        use ImageFormat::*;
        match self {
            L8 => "L8",
            La8 => "LA8",
            R8 => "R8",
            Rg8 => "RG8",
            Rgb8 => "RGB8",
            Rgba8 => "RGBA8",
            Rgba4444 => "RGBA4444",
            Rgb565 => "RGB565",
            Rf => "RF",
            Rgf => "RGF",
            Rgbf => "RGBF",
            Rgbaf => "RGBAF",
            Rh => "RH",
            Rgh => "RGH",
            Rgbh => "RGBH",
            Rgbah => "RGBAH",
            Rgbe9995 => "RGBE9995",
            Dxt1 => "DXT1",
            Dxt3 => "DXT3",
            Dxt5 => "DXT5",
            RgtcR => "RGTC_R",
            RgtcRg => "RGTC_RG",
            BptcRgba => "BPTC_RGBA",
            BptcRgbf => "BPTC_RGBF",
            BptcRgbfu => "BPTC_RGBFU",
            Etc => "ETC",
            Etc2R11 => "ETC2_R11",
            Etc2R11s => "ETC2_R11S",
            Etc2Rg11 => "ETC2_RG11",
            Etc2Rg11s => "ETC2_RG11S",
            Etc2Rgb8 => "ETC2_RGB8",
            Etc2Rgba8 => "ETC2_RGBA8",
            Etc2Rgb8a1 => "ETC2_RGB8A1",
            Etc2RaAsRg => "ETC2_RA_AS_RG",
            Dxt5RaAsRg => "DXT5_RA_AS_RG",
            Astc4x4 => "ASTC_4x4",
            Astc4x4Hdr => "ASTC_4x4_HDR",
            Astc8x8 => "ASTC_8x8",
            Astc8x8Hdr => "ASTC_8x8_HDR",
            R16 => "R16",
            Rg16 => "RG16",
            Rgb16 => "RGB16",
            Rgba16 => "RGBA16",
            R16i => "R16I",
            Rg16i => "RG16I",
            Rgb16i => "RGB16I",
            Rgba16i => "RGBA16I",
            Astc6x6 => "ASTC_6x6",
            Astc6x6Hdr => "ASTC_6x6_HDR",
            Max => "MAX",
        }
    }
}

/// `Image` state: dimensions, format and the raw pixel bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageState {
    pub width: i32,
    pub height: i32,
    pub mipmaps: bool,
    pub format: i32,
    pub data: Vec<u8>,
}

impl ImageState {
    fn format(&self) -> ImageFormat {
        ImageFormat::from_int(self.format as i64).unwrap_or(ImageFormat::L8)
    }

    fn expected_size(&self) -> usize {
        if self.format().is_compressed() {
            return self.data.len();
        }
        let pixel = self.format().pixel_size();
        let mut size = self.width.max(0) as usize * self.height.max(0) as usize * pixel;
        if self.mipmaps {
            let (mut w, mut h) = (self.width.max(1) as usize, self.height.max(1) as usize);
            while w > 1 || h > 1 {
                w = (w / 2).max(1);
                h = (h / 2).max(1);
                size += w * h * pixel;
            }
        }
        size
    }

    fn pixel_offset(&self, x: i32, y: i32) -> usize {
        (y as usize * self.width as usize + x as usize) * self.format().pixel_size()
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0 || self.data.is_empty()
    }
}

pub fn image_state(handle: &ObjectHandle) -> Option<ImageState> {
    handle
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state::<ImageState>()
        .cloned()
}

/// Converts an IEEE half to `f32` (no external crate; `Image` stores RH/RGH/... as half).
fn half_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exponent = ((bits >> 10) & 0x1f) as u32;
    let mantissa = (bits & 0x3ff) as u32;
    let value = if exponent == 0 {
        if mantissa == 0 {
            0.0
        } else {
            (mantissa as f32) * 2f32.powi(-24)
        }
    } else if exponent == 0x1f {
        if mantissa == 0 {
            f32::INFINITY
        } else {
            f32::NAN
        }
    } else {
        (1.0 + mantissa as f32 / 1024.0) * 2f32.powi(exponent as i32 - 15)
    };
    if sign == 1 {
        -value
    } else {
        value
    }
}

fn f32_to_half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    if exponent <= 0 {
        if exponent < -10 {
            return sign;
        }
        let mantissa = (mantissa | 0x80_0000) >> (1 - exponent) as u32;
        return sign | (mantissa >> 13) as u16;
    }
    if exponent >= 0x1f {
        return sign | 0x7c00 | if mantissa != 0 { 0x200 } else { 0 };
    }
    sign | ((exponent as u16) << 10) | ((mantissa >> 13) as u16)
}

fn read_channel(data: &[u8], offset: usize, format: ImageFormat) -> f32 {
    match format.channel_bytes() {
        4 => f32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]),
        2 => {
            let bits = u16::from_le_bytes([data[offset], data[offset + 1]]);
            match format {
                ImageFormat::Rh | ImageFormat::Rgh | ImageFormat::Rgbh | ImageFormat::Rgbah => {
                    half_to_f32(bits)
                }
                _ => bits as f32 / 65535.0,
            }
        }
        _ => data[offset] as f32 / 255.0,
    }
}

fn write_channel(data: &mut [u8], offset: usize, format: ImageFormat, value: f32) {
    match format.channel_bytes() {
        4 => data[offset..offset + 4].copy_from_slice(&value.to_le_bytes()),
        2 => {
            let bits = match format {
                ImageFormat::Rh | ImageFormat::Rgh | ImageFormat::Rgbh | ImageFormat::Rgbah => {
                    f32_to_half(value)
                }
                _ => (value.clamp(0.0, 1.0) * 65535.0).round() as u16,
            };
            data[offset..offset + 2].copy_from_slice(&bits.to_le_bytes());
        }
        _ => data[offset] = (value.clamp(0.0, 1.0) * 255.0).round() as u8,
    }
}

impl ImageState {
    pub fn get_pixel(&self, x: i32, y: i32) -> Result<Color> {
        if self.format().is_compressed() {
            return Err(Error::Unavailable);
        }
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return Err(Error::InvalidParameter);
        }
        let format = self.format();
        let offset = self.pixel_offset(x, y);
        let channels = format.channels();
        let stride = format.channel_bytes();
        let mut values = [0.0f32; 4];
        for (channel, value) in values.iter_mut().enumerate().take(channels) {
            *value = read_channel(&self.data, offset + channel * stride, format);
        }
        Ok(match format {
            ImageFormat::L8 | ImageFormat::R8 | ImageFormat::Rf | ImageFormat::Rh
            | ImageFormat::R16 | ImageFormat::R16i => {
                Color::new(values[0], values[0], values[0], 1.0)
            }
            ImageFormat::La8 => Color::new(values[0], values[0], values[0], values[1]),
            ImageFormat::Rg8 | ImageFormat::Rgf | ImageFormat::Rgh | ImageFormat::Rg16
            | ImageFormat::Rg16i => Color::new(values[0], values[1], 0.0, 1.0),
            ImageFormat::Rgb8
            | ImageFormat::Rgbf
            | ImageFormat::Rgbh
            | ImageFormat::Rgb16
            | ImageFormat::Rgb16i
            | ImageFormat::Rgb565 => Color::new(values[0], values[1], values[2], 1.0),
            _ => Color::new(values[0], values[1], values[2], values[3]),
        })
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) -> Result<()> {
        if self.format().is_compressed() {
            return Err(Error::Unavailable);
        }
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return Err(Error::InvalidParameter);
        }
        let format = self.format();
        let offset = self.pixel_offset(x, y);
        let stride = format.channel_bytes();
        let channels = format.channels();
        let values = match format {
            ImageFormat::L8 | ImageFormat::R8 | ImageFormat::Rf | ImageFormat::Rh
            | ImageFormat::R16 | ImageFormat::R16i => [color.r, 0.0, 0.0, 0.0],
            ImageFormat::La8 => [color.r, color.a, 0.0, 0.0],
            ImageFormat::Rg8 | ImageFormat::Rgf | ImageFormat::Rgh | ImageFormat::Rg16
            | ImageFormat::Rg16i => [color.r, color.g, 0.0, 0.0],
            _ => [color.r, color.g, color.b, color.a],
        };
        for (channel, value) in values.iter().enumerate().take(channels) {
            write_channel(&mut self.data, offset + channel * stride, format, *value);
        }
        Ok(())
    }

    pub fn fill(&mut self, color: Color) {
        for y in 0..self.height {
            for x in 0..self.width {
                let _ = self.set_pixel(x, y, color);
            }
        }
    }

    /// Nearest-neighbour resize; upstream's default interpolation is bilinear, which is
    /// tracked in ROADMAP.md.
    pub fn resize(&mut self, width: i32, height: i32) {
        if width <= 0 || height <= 0 || self.format().is_compressed() {
            return;
        }
        let source = self.clone();
        self.width = width;
        self.height = height;
        self.data = vec![0u8; self.expected_size()];
        for y in 0..height {
            for x in 0..width {
                let sx = (x as f32 / width as f32 * source.width as f32) as i32;
                let sy = (y as f32 / height as f32 * source.height as f32) as i32;
                if let Ok(color) = source.get_pixel(sx.min(source.width - 1), sy.min(source.height - 1)) {
                    let _ = self.set_pixel(x, y, color);
                }
            }
        }
    }

    /// `Image::convert`: re-encodes the bytes in a different uncompressed format.
    pub fn convert(&mut self, format: ImageFormat) {
        if format == self.format() || self.format().is_compressed() || format.is_compressed() {
            self.format = format as i32;
            return;
        }
        let source = self.clone();
        self.format = format as i32;
        self.data = vec![0u8; self.expected_size()];
        for y in 0..self.height {
            for x in 0..self.width {
                if let Ok(color) = source.get_pixel(x, y) {
                    let _ = self.set_pixel(x, y, color);
                }
            }
        }
    }

    pub fn flip_x(&mut self) {
        if self.format().is_compressed() {
            return;
        }
        let source = self.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                if let Ok(color) = source.get_pixel(self.width - 1 - x, y) {
                    let _ = self.set_pixel(x, y, color);
                }
            }
        }
    }

    pub fn flip_y(&mut self) {
        if self.format().is_compressed() {
            return;
        }
        let source = self.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                if let Ok(color) = source.get_pixel(x, self.height - 1 - y) {
                    let _ = self.set_pixel(x, y, color);
                }
            }
        }
    }
}

pub fn init_image_class() {
    crate::io::resource_loader::init_resource_classes();
    register_image_class();
}

/// Registers `Image` assuming `Resource` exists (no `OnceLock` of its own, so the
/// resource-loader initializer can call it while its own `OnceLock` is held).
pub fn register_image_class() {
    if class_db().class_exists("Image") {
        return;
    }
    register_class(
        ClassInfo::new("Image", Some("Resource"))
            .constructor(|| Box::new(ImageState::default()))
            .property(PropertyDef {
                info: PropertyInfo::new("data", VariantType::PackedByteArray),
                getter: Some(get_data),
                setter: Some(set_data),
                default: None,
            })
            .method(method(
                "create",
                &[
                    ("width", VariantType::Int),
                    ("height", VariantType::Int),
                    ("use_mipmaps", VariantType::Bool),
                    ("format", VariantType::Int),
                ],
                VariantType::Nil,
                m_create,
            ))
            .method(method(
                "create_empty",
                &[
                    ("width", VariantType::Int),
                    ("height", VariantType::Int),
                    ("use_mipmaps", VariantType::Bool),
                    ("format", VariantType::Int),
                ],
                VariantType::Nil,
                m_create,
            ))
            .method(method(
                "create_from_data",
                &[
                    ("width", VariantType::Int),
                    ("height", VariantType::Int),
                    ("use_mipmaps", VariantType::Bool),
                    ("format", VariantType::Int),
                    ("data", VariantType::PackedByteArray),
                ],
                VariantType::Nil,
                m_create_from_data,
            ))
            .method(method("get_width", &[], VariantType::Int, m_get_width))
            .method(method("get_height", &[], VariantType::Int, m_get_height))
            .method(method("get_size", &[], VariantType::Vector2i, m_get_size))
            .method(method("get_format", &[], VariantType::Int, m_get_format))
            .method(method("has_mipmaps", &[], VariantType::Bool, m_has_mipmaps))
            .method(method("is_empty", &[], VariantType::Bool, m_is_empty))
            .method(method("get_data", &[], VariantType::PackedByteArray, m_get_data))
            .method(method(
                "set_data",
                &[
                    ("width", VariantType::Int),
                    ("height", VariantType::Int),
                    ("use_mipmaps", VariantType::Bool),
                    ("format", VariantType::Int),
                    ("data", VariantType::PackedByteArray),
                ],
                VariantType::Nil,
                m_set_data,
            ))
            .method(method(
                "get_pixel",
                &[("x", VariantType::Int), ("y", VariantType::Int)],
                VariantType::Color,
                m_get_pixel,
            ))
            .method(method(
                "set_pixel",
                &[
                    ("x", VariantType::Int),
                    ("y", VariantType::Int),
                    ("color", VariantType::Color),
                ],
                VariantType::Nil,
                m_set_pixel,
            ))
            .method(method(
                "get_pixelv",
                &[("point", VariantType::Vector2i)],
                VariantType::Color,
                m_get_pixelv,
            ))
            .method(method(
                "set_pixelv",
                &[
                    ("point", VariantType::Vector2i),
                    ("color", VariantType::Color),
                ],
                VariantType::Nil,
                m_set_pixelv,
            ))
            .method(method("fill", &[("color", VariantType::Color)], VariantType::Nil, m_fill))
            .method(method(
                "resize",
                &[
                    ("width", VariantType::Int),
                    ("height", VariantType::Int),
                ],
                VariantType::Nil,
                m_resize,
            ))
            .method(method("convert", &[("format", VariantType::Int)], VariantType::Nil, m_convert))
            .method(method("save_png", &[("path", VariantType::String)], VariantType::Int, m_save_png))
            .method(method(
                "load_png_from_buffer",
                &[("buffer", VariantType::PackedByteArray)],
                VariantType::Int,
                m_load_png_from_buffer,
            ))
            .method(method("load", &[("path", VariantType::String)], VariantType::Int, m_load))
            .method(method("flip_x", &[], VariantType::Nil, m_flip_x))
            .method(method("flip_y", &[], VariantType::Nil, m_flip_y))
            .method(method(
                "get_pixel_size",
                &[("format", VariantType::Int)],
                VariantType::Vector2i,
                m_get_pixel_size,
            ))
            .method(method("get_formatted_image", &[], VariantType::Nil, m_noop))
            .signal(crate::object::signal("changed", &[])),
    )
    .unwrap();
    class_db().set_property_usage("Image", "data", PropertyUsage::STORAGE);
}

fn image_mut(object: &mut Object) -> std::result::Result<&mut ImageState, String> {
    object
        .state_mut::<ImageState>()
        .ok_or_else(|| "not an Image".to_string())
}

fn image_ref(object: &Object) -> std::result::Result<&ImageState, String> {
    object
        .state::<ImageState>()
        .ok_or_else(|| "not an Image".to_string())
}

fn create(
    state: &mut ImageState,
    width: i64,
    height: i64,
    mipmaps: bool,
    format: i64,
) -> std::result::Result<(), String> {
    if width <= 0 || height <= 0 {
        return Err("Image size must be positive".to_string());
    }
    let Some(format) = ImageFormat::from_int(format) else {
        return Err("Invalid image format".to_string());
    };
    state.width = width as i32;
    state.height = height as i32;
    state.mipmaps = mipmaps;
    state.format = format as i32;
    if format.is_compressed() {
        state.data.clear();
        return Ok(());
    }
    let size = state.expected_size();
    state.data = vec![0u8; size];
    Ok(())
}

fn get_data(object: &Object) -> Variant {
    Variant::PackedByteArray(PackedByteArray(
        object.state::<ImageState>().map(|s| s.data.clone()).unwrap_or_default(),
    ))
}

fn set_data(object: &mut Object, value: Variant) {
    if let (Some(state), Variant::PackedByteArray(data)) = (object.state_mut::<ImageState>(), value) {
        state.data = data.0;
    }
}

fn m_create(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = image_mut(object)?;
    create(
        state,
        args.first().map(|v| v.as_int()).unwrap_or(0),
        args.get(1).map(|v| v.as_int()).unwrap_or(0),
        args.get(2).map(|v| v.as_bool()).unwrap_or(false),
        args.get(3).map(|v| v.as_int()).unwrap_or(0),
    )?;
    Ok(Variant::Nil)
}

fn m_create_from_data(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = image_mut(object)?;
    create(
        state,
        args.first().map(|v| v.as_int()).unwrap_or(0),
        args.get(1).map(|v| v.as_int()).unwrap_or(0),
        args.get(2).map(|v| v.as_bool()).unwrap_or(false),
        args.get(3).map(|v| v.as_int()).unwrap_or(0),
    )?;
    if let Some(Variant::PackedByteArray(data)) = args.get(4) {
        let expected = state.expected_size();
        if data.0.len() < expected {
            return Err("Image data is smaller than the expected size".to_string());
        }
        state.data = data.0[..expected].to_vec();
    }
    Ok(Variant::Nil)
}

fn m_get_width(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(image_ref(object)?.width as i64))
}

fn m_get_height(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(image_ref(object)?.height as i64))
}

fn m_get_size(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    let state = image_ref(object)?;
    Ok(Variant::Vector2i(crate::math::Vector2i::new(state.width, state.height)))
}

fn m_get_format(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Int(image_ref(object)?.format as i64))
}

fn m_has_mipmaps(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(image_ref(object)?.mipmaps))
}

fn m_is_empty(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Bool(image_ref(object)?.is_empty()))
}

fn m_get_data(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(get_data(object))
}

fn m_set_data(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    m_create_from_data(object, args)
}

fn m_get_pixel(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let x = args.first().map(|v| v.as_int() as i32).unwrap_or(0);
    let y = args.get(1).map(|v| v.as_int() as i32).unwrap_or(0);
    let color = image_ref(object)?
        .get_pixel(x, y)
        .map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Color(color))
}

fn m_set_pixel(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let x = args.first().map(|v| v.as_int() as i32).unwrap_or(0);
    let y = args.get(1).map(|v| v.as_int() as i32).unwrap_or(0);
    let Some(Variant::Color(color)) = args.get(2) else {
        return Err("set_pixel expects a Color".to_string());
    };
    image_mut(object)?
        .set_pixel(x, y, *color)
        .map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Nil)
}

fn m_get_pixelv(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(Variant::Vector2i(point)) = args.first() else {
        return Err("get_pixelv expects a Vector2i".to_string());
    };
    let color = image_ref(object)?
        .get_pixel(point.x, point.y)
        .map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Color(color))
}

fn m_set_pixelv(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let (Some(Variant::Vector2i(point)), Some(Variant::Color(color))) = (args.first(), args.get(1))
    else {
        return Err("set_pixelv expects (Vector2i, Color)".to_string());
    };
    image_mut(object)?
        .set_pixel(point.x, point.y, *color)
        .map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Nil)
}

fn m_fill(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(Variant::Color(color)) = args.first() else {
        return Err("fill expects a Color".to_string());
    };
    image_mut(object)?.fill(*color);
    Ok(Variant::Nil)
}

fn m_resize(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let width = args.first().map(|v| v.as_int() as i32).unwrap_or(0);
    let height = args.get(1).map(|v| v.as_int() as i32).unwrap_or(0);
    image_mut(object)?.resize(width, height);
    Ok(Variant::Nil)
}

fn m_convert(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let format = args.first().map(|v| v.as_int()).unwrap_or(0);
    let Some(format) = ImageFormat::from_int(format) else {
        return Err("Invalid image format".to_string());
    };
    image_mut(object)?.convert(format);
    Ok(Variant::Nil)
}

fn m_save_png(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(path) = args.first().map(|v| v.as_string().to_string()) else {
        return Err("save_png expects a path".to_string());
    };
    let state = image_ref(object)?.clone();
    let png = crate::io::png::encode_png(&state).map_err(|e| format!("{e:?}"))?;
    crate::io::fs::FileAccess::write_file(&path, &png).map_err(|e| format!("{e:?}"))?;
    Ok(Variant::Int(Error::Ok as i64))
}

fn m_load_png_from_buffer(
    object: &mut Object,
    args: &[Variant],
) -> std::result::Result<Variant, String> {
    let Some(Variant::PackedByteArray(buffer)) = args.first() else {
        return Ok(Variant::Int(Error::InvalidParameter as i64));
    };
    match crate::io::png::decode_png(&buffer.0) {
        Ok(image) => {
            *image_mut(object)? = image;
            Ok(Variant::Int(Error::Ok as i64))
        }
        Err(error) => Ok(Variant::Int(error as i64)),
    }
}

fn m_load(object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let Some(path) = args.first().map(|value| value.as_string().to_string()) else {
        return Ok(Variant::Int(Error::InvalidParameter as i64));
    };
    if !path.to_ascii_lowercase().ends_with(".png") {
        return Ok(Variant::Int(Error::FileUnrecognized as i64));
    }
    let mut file = match crate::io::fs::FileAccess::open(&path, crate::io::fs::Mode::Read) {
        Ok(file) => file,
        Err(error) => return Ok(Variant::Int(error as i64)),
    };
    let length = file.get_length() as usize;
    let bytes = file.get_buffer(length);
    match crate::io::png::decode_png(&bytes) {
        Ok(image) => {
            *image_mut(object)? = image;
            Ok(Variant::Int(Error::Ok as i64))
        }
        Err(error) => Ok(Variant::Int(error as i64)),
    }
}

fn m_flip_x(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    image_mut(object)?.flip_x();
    Ok(Variant::Nil)
}

fn m_flip_y(object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    image_mut(object)?.flip_y();
    Ok(Variant::Nil)
}

fn m_get_pixel_size(_object: &mut Object, args: &[Variant]) -> std::result::Result<Variant, String> {
    let format = args.first().map(|v| v.as_int()).unwrap_or(0);
    let Some(format) = ImageFormat::from_int(format) else {
        return Err("Invalid image format".to_string());
    };
    let channels = format.channels() as i32;
    let bytes = format.channel_bytes() as i32;
    Ok(Variant::Vector2i(crate::math::Vector2i::new(channels, bytes)))
}

fn m_noop(_object: &mut Object, _args: &[Variant]) -> std::result::Result<Variant, String> {
    Ok(Variant::Nil)
}

/// Creates an `Image` with the given size/format, bypassing ClassDB dispatch.
pub fn make_image(width: i32, height: i32, format: ImageFormat) -> ObjectHandle {
    init_image_class();
    let handle = class_db().instantiate("Image").expect("Image is registered");
    {
        let mut object = handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(state) = object.state_mut::<ImageState>() {
            let _ = create(state, width as i64, height as i64, false, format as i64);
        }
    }
    handle
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object_of(handle: &ObjectHandle) -> std::sync::MutexGuard<'_, Object> {
        handle.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn formats_match_upstream_discriminants() {
        assert_eq!(ImageFormat::L8 as i32, 0);
        assert_eq!(ImageFormat::Rgba8 as i32, 5);
        assert_eq!(ImageFormat::Dxt1 as i32, 17);
        assert_eq!(ImageFormat::Astc4x4 as i32, 35);
        assert_eq!(ImageFormat::Astc6x6Hdr as i32, 48);
        assert_eq!(ImageFormat::Max as i32, 49);
        assert!(ImageFormat::Dxt5.is_compressed());
        assert!(!ImageFormat::Rgba8.is_compressed());
        assert_eq!(ImageFormat::Rgba8.pixel_size(), 4);
        assert_eq!(ImageFormat::Rgb8.pixel_size(), 3);
    }

    #[test]
    fn rgba8_pixels_round_trip() {
        let image = make_image(4, 2, ImageFormat::Rgba8);
        let mut object = object_of(&image);
        object
            .call(
                "set_pixel",
                &[
                    Variant::Int(3),
                    Variant::Int(1),
                    Variant::Color(Color::new(0.25, 0.5, 0.75, 1.0)),
                ],
            )
            .unwrap();
        let Variant::Color(color) = object
            .call("get_pixel", &[Variant::Int(3), Variant::Int(1)])
            .unwrap()
        else {
            panic!("get_pixel did not return a Color");
        };
        assert!((color.r - 0.25).abs() < 0.01);
        assert!((color.g - 0.5).abs() < 0.01);
        assert!((color.b - 0.75).abs() < 0.01);
        assert_eq!(object.call("get_width", &[]).unwrap(), Variant::Int(4));
        assert_eq!(object.call("get_height", &[]).unwrap(), Variant::Int(2));
        assert_eq!(
            object.call("get_size", &[]).unwrap(),
            Variant::Vector2i(crate::math::Vector2i::new(4, 2))
        );
    }

    #[test]
    fn fill_and_convert_and_resize() {
        let image = make_image(2, 2, ImageFormat::Rgb8);
        {
            let mut object = object_of(&image);
            object
                .call("fill", &[Variant::Color(Color::new(0.0, 1.0, 0.0, 1.0))])
                .unwrap();
            object
                .call("convert", &[Variant::Int(ImageFormat::Rgba8 as i64)])
                .unwrap();
            assert_eq!(
                object.call("get_format", &[]).unwrap(),
                Variant::Int(ImageFormat::Rgba8 as i64)
            );
            let Variant::Color(color) = object
                .call("get_pixel", &[Variant::Int(0), Variant::Int(0)])
                .unwrap()
            else {
                panic!("no color");
            };
            assert!((color.g - 1.0).abs() < 0.01);
            assert!((color.a - 1.0).abs() < 0.01);
            object
                .call("resize", &[Variant::Int(4), Variant::Int(4)])
                .unwrap();
            assert_eq!(object.call("get_width", &[]).unwrap(), Variant::Int(4));
            assert_eq!(
                object.call("get_data", &[]).unwrap(),
                Variant::PackedByteArray(PackedByteArray([0, 255, 0, 255].repeat(16)))
            );
        }
    }

    #[test]
    fn half_floats_round_trip() {
        for value in [0.0f32, 1.0, -1.0, 0.5, 65504.0, 0.000061035156] {
            let bits = f32_to_half(value);
            let back = half_to_f32(bits);
            assert!((back - value).abs() <= value.abs() * 0.001 + 1e-7, "{value} -> {back}");
        }
    }

    #[test]
    fn compressed_formats_reject_pixel_access() {
        let image = make_image(4, 4, ImageFormat::Dxt1);
        let mut object = object_of(&image);
        assert!(object
            .call("get_pixel", &[Variant::Int(0), Variant::Int(0)])
            .is_err());
    }
}
