//! Deflate (RFC 1951) and zlib (RFC 1950) decompression: stored, fixed-Huffman and
//! dynamic-Huffman blocks. Used by the PNG decoder.

use crate::error::{Error, Result};

pub(crate) fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buffer: u32,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            buffer: 0,
            count: 0,
        }
    }

    fn bits(&mut self, need: u32) -> Result<u32> {
        while self.count < need {
            let byte = *self.data.get(self.pos).ok_or(Error::FileCorrupt)?;
            self.pos += 1;
            self.buffer |= (byte as u32) << self.count;
            self.count += 8;
        }
        let value = if need == 0 {
            0
        } else {
            self.buffer & ((1u32 << need) - 1)
        };
        self.buffer >>= need;
        self.count -= need;
        Ok(value)
    }

    fn align(&mut self) {
        self.buffer = 0;
        self.count = 0;
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn build(lengths: &[u8]) -> Result<Self> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len as usize >= counts.len() {
                return Err(Error::FileCorrupt);
            }
            counts[len as usize] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        let mut total = 0u16;
        for len in 1..16 {
            offsets[len] = total;
            total += counts[len];
        }
        let mut symbols = vec![0u16; total as usize];
        for (symbol, &len) in lengths.iter().enumerate() {
            if len != 0 {
                symbols[offsets[len as usize] as usize] = symbol as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..16 {
            code |= bits.bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - first < count {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(Error::FileCorrupt)
    }
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn fixed_tables() -> Result<(Huffman, Huffman)> {
    let mut literals = [0u8; 288];
    for (index, slot) in literals.iter_mut().enumerate() {
        *slot = match index {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    Ok((Huffman::build(&literals)?, Huffman::build(&[5u8; 30])?))
}

fn dynamic_tables(bits: &mut Bits) -> Result<(Huffman, Huffman)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let literal_count = bits.bits(5)? as usize + 257;
    let distance_count = bits.bits(5)? as usize + 1;
    let code_count = bits.bits(4)? as usize + 4;
    let mut code_lengths = [0u8; 19];
    for &slot in ORDER.iter().take(code_count) {
        code_lengths[slot] = bits.bits(3)? as u8;
    }
    let code_table = Huffman::build(&code_lengths)?;
    let mut lengths = vec![0u8; literal_count + distance_count];
    let mut index = 0;
    while index < lengths.len() {
        let symbol = code_table.decode(bits)?;
        match symbol {
            0..=15 => {
                lengths[index] = symbol as u8;
                index += 1;
            }
            16 => {
                let previous = *lengths
                    .get(index.checked_sub(1).ok_or(Error::FileCorrupt)?)
                    .ok_or(Error::FileCorrupt)?;
                let repeat = bits.bits(2)? as usize + 3;
                for _ in 0..repeat {
                    if index >= lengths.len() {
                        return Err(Error::FileCorrupt);
                    }
                    lengths[index] = previous;
                    index += 1;
                }
            }
            17 | 18 => {
                let repeat = if symbol == 17 {
                    bits.bits(3)? as usize + 3
                } else {
                    bits.bits(7)? as usize + 11
                };
                index += repeat;
                if index > lengths.len() {
                    return Err(Error::FileCorrupt);
                }
            }
            _ => return Err(Error::FileCorrupt),
        }
    }
    Ok((
        Huffman::build(&lengths[..literal_count])?,
        Huffman::build(&lengths[literal_count..])?,
    ))
}

fn inflate_codes(bits: &mut Bits, literals: &Huffman, distances: &Huffman, out: &mut Vec<u8>) -> Result<()> {
    loop {
        let symbol = literals.decode(bits)?;
        if symbol < 256 {
            out.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(());
        }
        let index = (symbol - 257) as usize;
        if index >= LENGTH_BASE.len() {
            return Err(Error::FileCorrupt);
        }
        let length = LENGTH_BASE[index] as usize + bits.bits(LENGTH_EXTRA[index] as u32)? as usize;
        let distance_index = distances.decode(bits)? as usize;
        if distance_index >= DIST_BASE.len() {
            return Err(Error::FileCorrupt);
        }
        let distance =
            DIST_BASE[distance_index] as usize + bits.bits(DIST_EXTRA[distance_index] as u32)? as usize;
        if distance == 0 || distance > out.len() {
            return Err(Error::FileCorrupt);
        }
        let start = out.len() - distance;
        for offset in 0..length {
            let byte = out[start + offset];
            out.push(byte);
        }
    }
}

/// Decompresses a raw deflate stream.
pub fn inflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut bits = Bits::new(data);
    let mut out = Vec::new();
    loop {
        let last = bits.bits(1)? == 1;
        let kind = bits.bits(2)?;
        match kind {
            0 => {
                bits.align();
                let length = bits.bits(16)? as usize;
                let complement = bits.bits(16)? as usize;
                if length != (!complement & 0xffff) {
                    return Err(Error::FileCorrupt);
                }
                for _ in 0..length {
                    out.push(bits.bits(8)? as u8);
                }
            }
            1 => {
                let (literals, distances) = fixed_tables()?;
                inflate_codes(&mut bits, &literals, &distances, &mut out)?;
            }
            2 => {
                let (literals, distances) = dynamic_tables(&mut bits)?;
                inflate_codes(&mut bits, &literals, &distances, &mut out)?;
            }
            _ => return Err(Error::FileCorrupt),
        }
        if last {
            break;
        }
    }
    Ok(out)
}

/// Decompresses a zlib stream and verifies its Adler-32 trailer.
pub fn inflate_zlib(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 6 {
        return Err(Error::FileCorrupt);
    }
    let (cmf, flg) = (data[0], data[1]);
    if cmf & 0x0f != 8 || (((cmf as u16) << 8) | flg as u16) % 31 != 0 || flg & 0x20 != 0 {
        return Err(Error::FileCorrupt);
    }
    let body = &data[2..data.len() - 4];
    let out = inflate(body)?;
    let trailer = &data[data.len() - 4..];
    let expected = u32::from_be_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    if adler32(&out) != expected {
        return Err(Error::FileCorrupt);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_block_roundtrip() {
        let payload = b"bodot inflate";
        let mut zlib = vec![0x78, 0x01, 0x01];
        zlib.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(payload.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(payload);
        zlib.extend_from_slice(&adler32(payload).to_be_bytes());
        assert_eq!(inflate_zlib(&zlib).unwrap(), payload);
    }

    #[test]
    fn dynamic_huffman_stream() {
        // zlib.compress(b"the quick brown fox jumps over the lazy dog " * 20, 9)
        const STREAM: [u8; 60] = [
            120, 218, 43, 201, 72, 85, 40, 44, 205, 76, 206, 86, 72, 42, 202, 47, 207, 83, 72, 203,
            175, 80, 200, 42, 205, 45, 40, 86, 200, 47, 75, 45, 82, 40, 1, 74, 231, 36, 86, 85, 42,
            164, 228, 167, 131, 57, 163, 106, 71, 213, 142, 170, 37, 95, 45, 0, 170, 106, 66, 4,
        ];
        let expected: String = "the quick brown fox jumps over the lazy dog ".repeat(20);
        assert_eq!(inflate_zlib(&STREAM).unwrap(), expected.as_bytes());
    }

    #[test]
    fn fixed_huffman_stream() {
        // zlib.compress(b"abcabcabcabcabcabcabcabcabcabc", 9)
        const STREAM: [u8; 13] = [120, 218, 75, 76, 74, 78, 196, 141, 0, 178, 12, 11, 125];
        assert_eq!(
            inflate_zlib(&STREAM).unwrap(),
            b"abcabcabcabcabcabcabcabcabcabc".to_vec()
        );
    }

    #[test]
    fn rejects_bad_checksum() {
        let mut zlib = vec![0x78, 0x01, 0x01, 0x01, 0x00, 0xfe, 0xff, b'a'];
        zlib.extend_from_slice(&[0, 0, 0, 0]);
        assert_eq!(inflate_zlib(&zlib), Err(Error::FileCorrupt));
    }
}
