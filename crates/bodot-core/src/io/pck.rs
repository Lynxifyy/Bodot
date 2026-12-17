//! PCK packfile reader and writer, mirroring `core/io/pck_packer.cpp` and
//! `core/io/file_access_pack.cpp` (pack format v2).

use crate::crypto;
use crate::error::{Error, Result};
use crate::io::fs::FileAccess;
use std::collections::BTreeMap;

const PACK_HEADER_MAGIC: u32 = 0x4350_4447; // "GDPC"
const PACK_FORMAT_VERSION: u32 = 2;
const PACK_DIR_ENCRYPTED: u32 = 1 << 0;
const PACK_REL_FILEBASE: u32 = 1 << 1;

#[derive(Clone, Debug)]
pub struct PackedFile {
    pub path: String,
    pub offset: u64,
    pub size: u64,
    pub md5: [u8; 16],
    pub flags: u32,
}

/// Reads a `.pck` index and its file data.
pub struct PckReader {
    data: Vec<u8>,
    pub version: (u32, u32, u32),
    pub files: Vec<PackedFile>,
    file_base: u64,
}

impl PckReader {
    pub fn from_path(path: &str) -> Result<Self> {
        let data = FileAccess::get_file_as_bytes(path).ok_or(Error::FileNotFound)?;
        Self::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        if data.len() < 4 + 4 + 12 + 4 + 8 + 64 + 4 {
            return Err(Error::FileCorrupt);
        }
        let mut cur = Cursor::new(&data);
        if cur.u32() != PACK_HEADER_MAGIC {
            return Err(Error::FileUnrecognized);
        }
        let pack_version = cur.u32();
        if pack_version != 1 && pack_version != PACK_FORMAT_VERSION {
            return Err(Error::FileUnrecognized);
        }
        let ver_major = cur.u32();
        let ver_minor = cur.u32();
        let ver_patch = cur.u32();
        let flags = cur.u32();
        let file_base = cur.u64();
        let mut reserved = [0u32; 16];
        for slot in reserved.iter_mut() {
            *slot = cur.u32();
        }
        let file_count = cur.u32();
        let mut files = Vec::with_capacity(file_count as usize);
        for _ in 0..file_count {
            let path_len = cur.u32() as usize;
            let padded = (path_len + 3) & !3;
            let path_bytes = cur.bytes(padded)?;
            let path = String::from_utf8_lossy(&path_bytes[..path_len]).into_owned();
            let offset = cur.u64();
            let size = cur.u64();
            let mut md5 = [0u8; 16];
            md5.copy_from_slice(cur.bytes(16)?);
            let file_flags = cur.u32();
            files.push(PackedFile {
                path,
                offset,
                size,
                md5,
                flags: file_flags,
            });
        }
        if flags & PACK_DIR_ENCRYPTED != 0 {
            return Err(Error::Unauthorized);
        }
        let base = if flags & PACK_REL_FILEBASE != 0 { 0 } else { file_base };
        Ok(Self {
            data,
            version: (ver_major, ver_minor, ver_patch),
            files,
            file_base: base,
        })
    }

    pub fn has_file(&self, path: &str) -> bool {
        self.files.iter().any(|f| f.path == path)
    }

    pub fn get_file(&self, path: &str) -> Option<&PackedFile> {
        self.files.iter().find(|f| f.path == path)
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>> {
        let file = self.get_file(path).ok_or(Error::FileNotFound)?;
        let start = (self.file_base + file.offset) as usize;
        let end = start + file.size as usize;
        if end > self.data.len() {
            return Err(Error::FileCorrupt);
        }
        let bytes = self.data[start..end].to_vec();
        if crypto::md5(&bytes) != file.md5 {
            return Err(Error::FileCorrupt);
        }
        Ok(bytes)
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.pos + n > self.data.len() {
            return Err(Error::FileCorrupt);
        }
        let out = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    fn u32(&mut self) -> u32 {
        let b = self.bytes(4).unwrap_or(&[0, 0, 0, 0]);
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }

    fn u64(&mut self) -> u64 {
        let b = self.bytes(8).unwrap_or(&[0; 8]);
        u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
    }
}

/// Builds a `.pck` (`PCKPacker`).
pub struct PckPacker {
    file_base: u64,
    alignment: u64,
    files: BTreeMap<String, Vec<u8>>,
}

impl Default for PckPacker {
    fn default() -> Self {
        Self::new()
    }
}

impl PckPacker {
    pub fn new() -> Self {
        Self {
            file_base: 0,
            alignment: 32,
            files: BTreeMap::new(),
        }
    }

    pub fn set_file_base(&mut self, base: u64) {
        self.file_base = base;
    }

    pub fn set_alignment(&mut self, alignment: u64) {
        self.alignment = alignment.max(1);
    }

    pub fn add_file(&mut self, path: &str, source: &str) -> Result<()> {
        let data = FileAccess::get_file_as_bytes(source).ok_or(Error::FileNotFound)?;
        self.add_file_bytes(path, data);
        Ok(())
    }

    pub fn add_file_bytes(&mut self, path: &str, data: Vec<u8>) {
        self.files.insert(path.to_string(), data);
    }

    /// Serializes the pack into memory.
    pub fn flush_to_bytes(&self) -> Vec<u8> {
        // Compute the index size first so file offsets can be assigned.
        let mut index_size = 4 + 4 + 12 + 4 + 8 + 64 + 4;
        for path in self.files.keys() {
            index_size += 4 + ((path.len() + 3) & !3) + 8 + 8 + 16 + 4;
        }
        let mut offsets = BTreeMap::new();
        let mut cursor = align(index_size as u64 + self.file_base, self.alignment);
        for (path, data) in &self.files {
            offsets.insert(path.clone(), cursor - self.file_base);
            cursor = align(cursor + data.len() as u64, self.alignment);
        }
        let total = cursor as usize;

        let mut out = vec![0u8; total];
        let mut w = Writer::new(&mut out);
        w.u32(PACK_HEADER_MAGIC);
        w.u32(PACK_FORMAT_VERSION);
        w.u32(4);
        w.u32(3);
        w.u32(0);
        w.u32(0); // pack flags
        w.u64(self.file_base);
        for _ in 0..16 {
            w.u32(0);
        }
        w.u32(self.files.len() as u32);
        for (path, data) in &self.files {
            let bytes = path.as_bytes();
            w.u32(bytes.len() as u32);
            w.bytes(bytes);
            let pad = ((bytes.len() + 3) & !3) - bytes.len();
            w.zeros(pad);
            w.u64(offsets[path]);
            w.u64(data.len() as u64);
            w.bytes(&crypto::md5(data));
            w.u32(0);
        }
        for (path, data) in &self.files {
            let start = (self.file_base + offsets[path]) as usize;
            out[start..start + data.len()].copy_from_slice(data);
        }
        out
    }

    pub fn flush(&self, dest: &str) -> Result<()> {
        use crate::io::fs::Mode;
        let bytes = self.flush_to_bytes();
        let mut f = FileAccess::open(dest, Mode::Write)?;
        f.store_buffer(&bytes);
        f.close();
        Ok(())
    }
}

fn align(value: u64, alignment: u64) -> u64 {
    if alignment <= 1 {
        value
    } else {
        (value + alignment - 1) / alignment * alignment
    }
}

struct Writer<'a> {
    data: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    fn new(data: &'a mut [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    fn bytes(&mut self, b: &[u8]) {
        let end = self.pos + b.len();
        if end <= self.data.len() {
            self.data[self.pos..end].copy_from_slice(b);
        }
        self.pos = end;
    }

    fn zeros(&mut self, n: usize) {
        self.pos += n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bodot-pck-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::io::fs::set_project_dir(&dir);
        dir
    }

    #[test]
    fn pack_roundtrip() {
        let _guard = crate::io::test_serial();
        let _dir = temp_dir("roundtrip");
        std::fs::write(crate::io::fs::project_dir().join("a.txt"), b"alpha").unwrap();
        std::fs::write(crate::io::fs::project_dir().join("b.bin"), [0u8, 1, 2, 3, 4]).unwrap();

        let mut packer = PckPacker::new();
        packer.add_file("res://a.txt", "res://a.txt").unwrap();
        packer.add_file("res://b.bin", "res://b.bin").unwrap();
        packer.flush("res://game.pck").unwrap();

        let reader = PckReader::from_path("res://game.pck").unwrap();
        assert_eq!(reader.version, (4, 3, 0));
        assert_eq!(reader.file_count(), 2);
        assert!(reader.has_file("res://a.txt"));
        assert_eq!(reader.read_file("res://a.txt").unwrap(), b"alpha");
        assert_eq!(reader.read_file("res://b.bin").unwrap(), vec![0u8, 1, 2, 3, 4]);
        assert!(matches!(reader.read_file("res://missing"), Err(Error::FileNotFound)));
    }

    #[test]
    fn corrupt_data_is_detected() {
        let _guard = crate::io::test_serial();
        let _dir = temp_dir("corrupt");
        let mut packer = PckPacker::new();
        packer.add_file_bytes("res://x.bin", vec![9u8; 64]);
        let mut bytes = packer.flush_to_bytes();
        let len = bytes.len();
        bytes[len - 1] ^= 0xFF;
        let reader = PckReader::from_bytes(bytes).unwrap();
        assert!(matches!(reader.read_file("res://x.bin"), Err(Error::FileCorrupt)));
    }

    #[test]
    fn rejects_bad_magic() {
        assert!(matches!(PckReader::from_bytes(vec![0u8; 128]), Err(Error::FileUnrecognized)));
    }
}
