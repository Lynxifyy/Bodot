//! Minimal PNG encoder (`Image::save_png`): RGBA8 output with a zlib stream made of
//! stored (uncompressed) deflate blocks, so no compression dependency is needed.
//!
//! The decoder handles 8-bit non-interlaced greyscale, RGB, greyscale+alpha and RGBA
//! images and converts them to RGBA8.

use crate::error::{Error, Result};
use crate::io::image::{ImageFormat, ImageState};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc = table[((crc ^ *byte as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

use crate::io::inflate::adler32;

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

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    let pa = (p - a as i32).abs();
    let pb = (p - b as i32).abs();
    let pc = (p - c as i32).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn unfilter(
    raw: &[u8],
    out: &mut [u8],
    width: usize,
    height: usize,
    channels: usize,
) -> Result<()> {
    let stride = width * channels;
    for y in 0..height {
        let base = y * (stride + 1);
        let filter = raw[base];
        if filter > 4 {
            return Err(Error::FileCorrupt);
        }
        let line = &raw[base + 1..base + 1 + stride];
        let (previous, current) = out.split_at_mut(y * stride);
        let above = if y == 0 {
            None
        } else {
            Some(&previous[(y - 1) * stride..])
        };
        for x in 0..stride {
            let left = if x >= channels {
                current[x - channels]
            } else {
                0
            };
            let up = above.map(|line| line[x]).unwrap_or(0);
            let corner = if x >= channels {
                above.map(|line| line[x - channels]).unwrap_or(0)
            } else {
                0
            };
            current[x] = match filter {
                0 => line[x],
                1 => line[x].wrapping_add(left),
                2 => line[x].wrapping_add(up),
                3 => line[x].wrapping_add(((left as u16 + up as u16) / 2) as u8),
                4 => line[x].wrapping_add(paeth(left, up, corner)),
                _ => unreachable!("filter byte validated above"),
            };
        }
    }
    Ok(())
}

/// Decodes a PNG file into an RGBA8 image.
///
/// Chunk CRCs and the IHDR/IEND structure are validated the way libpng rejects
/// corrupt files; unsupported pixel layouts return [`Error::Unavailable`].
pub fn decode_png(bytes: &[u8]) -> Result<ImageState> {
    if bytes.len() < 8 || bytes[..8] != SIGNATURE {
        return Err(Error::FileUnrecognized);
    }
    let mut pos = 8;
    let mut header: Option<(usize, usize, u8, u8, u8)> = None;
    let mut data = Vec::new();
    let mut saw_iend = false;
    while pos < bytes.len() {
        if pos + 12 > bytes.len() {
            return Err(Error::FileCorrupt);
        }
        let length =
            u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        let data_start = pos + 8;
        let data_end = data_start.checked_add(length).ok_or(Error::FileCorrupt)?;
        if data_end + 4 > bytes.len() {
            return Err(Error::FileCorrupt);
        }
        let kind = &bytes[pos + 4..data_start];
        let payload = &bytes[data_start..data_end];
        let stored_crc = u32::from_be_bytes([
            bytes[data_end],
            bytes[data_end + 1],
            bytes[data_end + 2],
            bytes[data_end + 3],
        ]);
        if crc32(&bytes[pos + 4..data_end]) != stored_crc {
            return Err(Error::FileCorrupt);
        }
        match kind {
            b"IHDR" => {
                if header.is_some() || payload.len() != 13 {
                    return Err(Error::FileCorrupt);
                }
                let width =
                    u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
                let height =
                    u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
                let depth = payload[8];
                let color = payload[9];
                let compression = payload[10];
                let filter = payload[11];
                let interlace = payload[12];
                if width == 0
                    || height == 0
                    || width > i32::MAX as usize
                    || height > i32::MAX as usize
                {
                    return Err(Error::FileCorrupt);
                }
                if compression != 0 || filter != 0 {
                    return Err(Error::Unavailable);
                }
                header = Some((width, height, depth, color, interlace));
            }
            b"IDAT" if header.is_some() => data.extend_from_slice(payload),
            b"IEND" => {
                if length != 0 || header.is_none() {
                    return Err(Error::FileCorrupt);
                }
                saw_iend = true;
                break;
            }
            _ => {}
        }
        pos = data_end + 4;
    }
    let Some((width, height, depth, color, interlace)) = header else {
        return Err(Error::FileCorrupt);
    };
    if !saw_iend || data.is_empty() {
        return Err(Error::FileCorrupt);
    }
    if depth != 8 || interlace != 0 {
        return Err(Error::Unavailable);
    }
    let channels = match color {
        0 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(Error::Unavailable),
    };
    let raw = crate::io::inflate::inflate_zlib(&data)?;
    let stride = width * channels;
    if raw.len() != height * (stride + 1) {
        return Err(Error::FileCorrupt);
    }
    let mut pixels = vec![0u8; height * stride];
    unfilter(&raw, &mut pixels, width, height, channels)?;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for pixel in pixels.chunks_exact(channels) {
        match channels {
            1 => rgba.extend_from_slice(&[pixel[0], pixel[0], pixel[0], 255]),
            2 => rgba.extend_from_slice(&[pixel[0], pixel[0], pixel[0], pixel[1]]),
            3 => rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]),
            _ => rgba.extend_from_slice(pixel),
        }
    }
    Ok(ImageState {
        width: width as i32,
        height: height as i32,
        mipmaps: false,
        format: ImageFormat::Rgba8 as i32,
        data: rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::image::make_image;
    use crate::math::Color;
    use crate::variant::Variant;

    fn gradient(width: i32, height: i32) -> ImageState {
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                data.push((x % 256) as u8);
                data.push((y % 256) as u8);
                data.push(((x + y) % 256) as u8);
                data.push(((x * 7 + y * 13) % 256) as u8);
            }
        }
        ImageState {
            width,
            height,
            mipmaps: false,
            format: ImageFormat::Rgba8 as i32,
            data,
        }
    }

    #[test]
    fn png_roundtrip_is_byte_identical() {
        for (width, height) in [(1, 1), (16, 9), (1024, 1024)] {
            let image = gradient(width, height);
            let encoded = encode_png(&image).unwrap();
            let decoded = decode_png(&encoded).unwrap();
            assert_eq!(decoded.width, width);
            assert_eq!(decoded.height, height);
            assert_eq!(decoded.data, image.data, "{width}x{height} differs");
        }
    }

    #[test]
    fn decode_rejects_foreign_bytes() {
        assert_eq!(
            decode_png(b"not a png").unwrap_err(),
            Error::FileUnrecognized
        );
        assert_eq!(decode_png(&[]).unwrap_err(), Error::FileUnrecognized);
    }

    #[test]
    fn decode_rejects_corrupt_headers() {
        let png = encode_png(&gradient(4, 4)).unwrap();

        let mut bad_signature = png.clone();
        bad_signature[1] = b'X';
        assert_eq!(
            decode_png(&bad_signature).unwrap_err(),
            Error::FileUnrecognized
        );

        assert_eq!(decode_png(&png[..20]).unwrap_err(), Error::FileCorrupt);

        let mut bad_crc = png.clone();
        bad_crc[32] ^= 0xff; // last byte of the IHDR CRC
        assert_eq!(decode_png(&bad_crc).unwrap_err(), Error::FileCorrupt);

        let mut no_iend = png;
        no_iend.truncate(no_iend.len() - 12);
        assert_eq!(decode_png(&no_iend).unwrap_err(), Error::FileCorrupt);
    }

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
