//! Minimal PNG encoder (`Image::save_png`): RGBA8 output with a zlib stream made of
//! stored (uncompressed) deflate blocks, so no compression dependency is needed.
//!
//! Decoding PNG (needs an inflater) and the other `save_png_*` variants are tracked in
//! ROADMAP.md.

use crate::error::{Error, Result};
use crate::io::image::{ImageFormat, ImageState};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *entry = c;
    }
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc = table[((crc ^ *byte as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// zlib stream with stored deflate blocks (max 65535 bytes each).
fn zlib_store(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut chunks = data.chunks(65535).peekable();
    if data.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xff, 0xff]);
    }
    while let Some(block) = chunks.next() {
        let last = chunks.peek().is_none();
        out.push(if last { 1 } else { 0 });
        let len = block.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// Pixels as RGBA8, converting other uncompressed formats first.
fn rgba8_pixels(image: &ImageState) -> Vec<u8> {
    if image.format == ImageFormat::Rgba8 as i32 {
        return image.data.clone();
    }
    let mut converted = image.clone();
    converted.convert(ImageFormat::Rgba8);
    converted.data
}

/// Encodes an image as a PNG file. Compressed formats are rejected (they must be
/// transcoded first, as upstream's `save_png` does through `decompress`).
pub fn encode_png(image: &ImageState) -> Result<Vec<u8>> {
    if image.width <= 0 || image.height <= 0 {
        return Err(Error::InvalidParameter);
    }
    if ImageFormat::from_int(image.format as i64)
        .map(|format| format.is_compressed())
        .unwrap_or(false)
    {
        return Err(Error::Unavailable);
    }

    let pixels = rgba8_pixels(image);
    let stride = (image.width as usize) * 4;
    let mut raw = Vec::with_capacity((stride + 1) * image.height as usize);
    for row in 0..image.height as usize {
        raw.push(0); // filter type 0 (None)
        let start = row * stride;
        raw.extend_from_slice(&pixels[start..start + stride]);
    }

    let mut out = Vec::new();
    out.extend_from_slice(&SIGNATURE);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(image.width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(image.height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit, RGBA, deflate, no filter, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &zlib_store(&raw));
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::image::make_image;
    use crate::math::Color;
    use crate::variant::Variant;

    #[test]
    fn png_has_the_expected_structure() {
        let image = make_image(2, 1, ImageFormat::Rgba8);
        {
            let mut object = image.lock().unwrap();
            object
                .call(
                    "set_pixel",
                    &[
                        Variant::Int(0),
                        Variant::Int(0),
                        Variant::Color(Color::new(1.0, 0.0, 0.0, 1.0)),
                    ],
                )
                .unwrap();
        }
        let state = image
            .lock()
            .unwrap()
            .state::<ImageState>()
            .cloned()
            .unwrap();
        let png = encode_png(&state).unwrap();
        assert_eq!(&png[..8], &SIGNATURE);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes([png[16], png[17], png[18], png[19]]), 2);
        assert_eq!(u32::from_be_bytes([png[20], png[21], png[22], png[23]]), 1);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");

        // The IDAT payload must decode back to filter byte + RGBA rows.
        let idat_start = png.windows(4).position(|w| w == b"IDAT").unwrap() + 4;
        let idat_len = u32::from_be_bytes([
            png[idat_start - 8],
            png[idat_start - 7],
            png[idat_start - 6],
            png[idat_start - 5],
        ]) as usize;
        let idat = &png[idat_start..idat_start + idat_len];
        assert_eq!(&idat[..2], &[0x78, 0x01]);
        assert_eq!(idat[2], 1); // final stored block
        let raw = &idat[7..idat_len - 4];
        assert_eq!(raw, &[0, 255, 0, 0, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn compressed_formats_are_rejected() {
        let image = make_image(4, 4, ImageFormat::Dxt1);
        let state = image
            .lock()
            .unwrap()
            .state::<ImageState>()
            .cloned()
            .unwrap();
        assert_eq!(encode_png(&state), Err(Error::Unavailable));
    }

    #[test]
    fn crc_and_adler_match_known_vectors() {
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
}
