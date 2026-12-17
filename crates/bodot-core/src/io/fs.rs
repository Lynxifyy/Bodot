//! `FileAccess` and `DirAccess`, mirroring `core/io/file_access.*` and
//! `core/io/dir_access.*`.
//!
//! `res://` resolves to the project directory, `user://` to the per-user data
//! directory. Both are configured through [`set_project_dir`] /
//! [`set_user_data_dir`], which `bodot-main` calls during startup.

use crate::error::{Error, Result};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static PROJECT_DIR: OnceLock<Mutex<PathBuf>> = OnceLock::new();
static USER_DIR: OnceLock<Mutex<PathBuf>> = OnceLock::new();

fn project_dir_cell() -> &'static Mutex<PathBuf> {
    PROJECT_DIR.get_or_init(|| Mutex::new(PathBuf::from(".")))
}

fn user_dir_cell() -> &'static Mutex<PathBuf> {
    USER_DIR.get_or_init(|| Mutex::new(PathBuf::from(".")))
}

pub fn set_project_dir(path: impl AsRef<Path>) {
    *project_dir_cell().lock().unwrap_or_else(|e| e.into_inner()) = path.as_ref().to_path_buf();
}

pub fn project_dir() -> PathBuf {
    project_dir_cell().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn set_user_data_dir(path: impl AsRef<Path>) {
    *user_dir_cell().lock().unwrap_or_else(|e| e.into_inner()) = path.as_ref().to_path_buf();
}

pub fn user_data_dir() -> PathBuf {
    user_dir_cell().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `ProjectSettings::globalize_path`: maps `res://` and `user://` to real paths.
pub fn globalize_path(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("res://") {
        project_dir().join(rest)
    } else if let Some(rest) = path.strip_prefix("user://") {
        user_data_dir().join(rest)
    } else {
        PathBuf::from(path)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Read,
    Write,
    ReadWrite,
    WriteRead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Endian {
    Little,
    Big,
}

/// A file handle with Godot's binary/text API (`FileAccess`).
pub struct FileAccess {
    file: fs::File,
    mode: Mode,
    path: String,
    endian: Endian,
    length: u64,
}

impl FileAccess {
    /// Writes `bytes` to `path` (creating/truncating it).
    pub fn write_file(path: &str, bytes: &[u8]) -> Result<()> {
        let mut file = FileAccess::open(path, Mode::Write)?;
        file.store_buffer(bytes);
        Ok(())
    }
    pub fn open(path: &str, mode: Mode) -> Result<Self> {
        let real = globalize_path(path);
        let mut opts = fs::OpenOptions::new();
        match mode {
            Mode::Read => {
                opts.read(true);
            }
            Mode::Write => {
                opts.write(true).create(true).truncate(true);
            }
            Mode::ReadWrite => {
                opts.read(true).write(true).create(true);
            }
            Mode::WriteRead => {
                opts.read(true).write(true).create(true).truncate(true);
            }
        }
        let file = opts.open(&real).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Error::FileNotFound,
            std::io::ErrorKind::PermissionDenied => Error::FileNoPermission,
            _ => Error::FileCantOpen,
        })?;
        let length = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Self {
            file,
            mode,
            path: path.to_string(),
            endian: Endian::Little,
            length,
        })
    }

    /// Opens a file for reading; `None` when it cannot be opened.
    pub fn open_read(path: &str) -> Option<Self> {
        Self::open(path, Mode::Read).ok()
    }

    pub fn get_path(&self) -> &str {
        &self.path
    }

    pub fn get_length(&self) -> u64 {
        self.length
    }

    pub fn set_big_endian(&mut self, big: bool) {
        self.endian = if big { Endian::Big } else { Endian::Little };
    }

    pub fn get_position(&mut self) -> u64 {
        self.file.stream_position().unwrap_or(0)
    }

    pub fn seek(&mut self, pos: u64) {
        let _ = self.file.seek(SeekFrom::Start(pos));
    }

    pub fn seek_end(&mut self, offset: i64) {
        let _ = self.file.seek(SeekFrom::End(offset));
    }

    pub fn eof_reached(&mut self) -> bool {
        self.get_position() >= self.length
    }

    pub fn close(&mut self) {
        let _ = self.file.flush();
    }

    pub fn flush(&mut self) {
        let _ = self.file.flush();
    }

    fn read_exact_or_short(&mut self, buf: &mut [u8]) -> usize {
        let mut read = 0;
        while read < buf.len() {
            match self.file.read(&mut buf[read..]) {
                Ok(0) => break,
                Ok(n) => read += n,
                Err(_) => break,
            }
        }
        read
    }

    pub fn get_buffer(&mut self, len: usize) -> Vec<u8> {
        let mut buf = vec![0u8; len];
        let n = self.read_exact_or_short(&mut buf);
        buf.truncate(n);
        buf
    }

    pub fn store_buffer(&mut self, buf: &[u8]) {
        let _ = self.file.write_all(buf);
        self.length = self.length.max(self.get_position());
    }

    pub fn get_8(&mut self) -> u8 {
        let mut b = [0u8; 1];
        self.read_exact_or_short(&mut b);
        b[0]
    }

    pub fn get_16(&mut self) -> u16 {
        let b = self.get_array::<2>();
        match self.endian {
            Endian::Little => u16::from_le_bytes(b),
            Endian::Big => u16::from_be_bytes(b),
        }
    }

    pub fn get_32(&mut self) -> u32 {
        let b = self.get_array::<4>();
        match self.endian {
            Endian::Little => u32::from_le_bytes(b),
            Endian::Big => u32::from_be_bytes(b),
        }
    }

    pub fn get_64(&mut self) -> u64 {
        let b = self.get_array::<8>();
        match self.endian {
            Endian::Little => u64::from_le_bytes(b),
            Endian::Big => u64::from_be_bytes(b),
        }
    }

    pub fn get_float(&mut self) -> f32 {
        f32::from_bits(self.get_32())
    }

    pub fn get_double(&mut self) -> f64 {
        f64::from_bits(self.get_64())
    }

    fn get_array<const N: usize>(&mut self) -> [u8; N] {
        let mut b = [0u8; N];
        self.read_exact_or_short(&mut b);
        b
    }

    pub fn store_8(&mut self, v: u8) {
        self.store_buffer(&[v]);
    }

    pub fn store_16(&mut self, v: u16) {
        let b = match self.endian {
            Endian::Little => v.to_le_bytes(),
            Endian::Big => v.to_be_bytes(),
        };
        self.store_buffer(&b);
    }

    pub fn store_32(&mut self, v: u32) {
        let b = match self.endian {
            Endian::Little => v.to_le_bytes(),
            Endian::Big => v.to_be_bytes(),
        };
        self.store_buffer(&b);
    }

    pub fn store_64(&mut self, v: u64) {
        let b = match self.endian {
            Endian::Little => v.to_le_bytes(),
            Endian::Big => v.to_be_bytes(),
        };
        self.store_buffer(&b);
    }

    pub fn store_float(&mut self, v: f32) {
        self.store_32(v.to_bits());
    }

    pub fn store_double(&mut self, v: f64) {
        self.store_64(v.to_bits());
    }

    /// Reads up to `len` bytes from the current position.
    pub fn get_partial_data(&mut self, len: usize) -> Vec<u8> {
        self.get_buffer(len)
    }

    pub fn get_line(&mut self) -> String {
        let mut bytes = Vec::new();
        loop {
            let b = self.get_8();
            if b == b'\n' || self.eof_reached() {
                if b != b'\n' && b != 0 {
                    bytes.push(b);
                }
                break;
            }
            bytes.push(b);
        }
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn get_as_text(&mut self) -> String {
        self.seek(0);
        let mut s = String::new();
        let _ = self.file.read_to_string(&mut s);
        s
    }

    pub fn store_line(&mut self, line: &str) {
        self.store_string(line);
        self.store_8(b'\n');
    }

    pub fn store_string(&mut self, s: &str) {
        self.store_buffer(s.as_bytes());
    }

    /// `FileAccess::store_var`: a 32-bit byte length followed by the encoded
    /// variant.
    pub fn store_var(&mut self, value: &crate::variant::Variant, full_objects: bool) -> Result<()> {
        let bytes = crate::io::marshalls::encode_variant(value, full_objects)?;
        self.store_32(bytes.len() as u32);
        self.store_buffer(&bytes);
        Ok(())
    }

    /// `FileAccess::get_var`.
    pub fn get_var(&mut self, allow_objects: bool) -> Result<crate::variant::Variant> {
        let len = self.get_32() as usize;
        let bytes = self.get_buffer(len);
        if bytes.len() != len {
            return Err(Error::FileCorrupt);
        }
        Ok(crate::io::marshalls::decode_variant(&bytes, allow_objects)?.0)
    }

    /// Reads a whole file, or `None` if it cannot be opened.
    pub fn get_file_as_bytes(path: &str) -> Option<Vec<u8>> {
        fs::read(globalize_path(path)).ok()
    }

    pub fn get_file_as_string(path: &str) -> Option<String> {
        fs::read_to_string(globalize_path(path)).ok()
    }

    pub fn file_exists(path: &str) -> bool {
        globalize_path(path).is_file()
    }

    pub fn get_md5(path: &str) -> String {
        match Self::get_file_as_bytes(path) {
            Some(bytes) => crate::crypto::md5_hex(&bytes),
            None => String::new(),
        }
    }

    pub fn get_sha256(path: &str) -> String {
        match Self::get_file_as_bytes(path) {
            Some(bytes) => crate::crypto::sha256_hex(&bytes),
            None => String::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        let _ = self.mode;
        true
    }
}

impl Drop for FileAccess {
    fn drop(&mut self) {
        let _ = self.file.flush();
    }
}

/// A directory cursor (`DirAccess`).
pub struct DirAccess {
    cwd: PathBuf,
    entries: Vec<(String, bool)>,
    index: usize,
}

impl DirAccess {

    pub fn open(path: &str) -> Result<Self> {
        let cwd = globalize_path(path);
        if !cwd.is_dir() {
            return Err(Error::FileNotFound);
        }
        Ok(Self {
            cwd,
            entries: Vec::new(),
            index: 0,
        })
    }

    pub fn get_current_dir(&self) -> String {
        self.cwd.to_string_lossy().into_owned()
    }

    pub fn change_dir(&mut self, path: &str) -> Result<()> {
        let target = if path.starts_with("res://") || path.starts_with("user://") || Path::new(path).is_absolute() {
            globalize_path(path)
        } else {
            self.cwd.join(path)
        };
        let canonical = target.canonicalize().map_err(|_| Error::FileNotFound)?;
        if !canonical.is_dir() {
            return Err(Error::FileNotFound);
        }
        self.cwd = canonical;
        self.list_dir_begin();
        Ok(())
    }

    pub fn list_dir_begin(&mut self) {
        self.entries.clear();
        self.index = 0;
        if let Ok(read) = fs::read_dir(&self.cwd) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                self.entries.push((name, is_dir));
            }
        }
        self.entries.sort_by(|a, b| a.0.cmp(&b.0));
    }

    pub fn get_next(&mut self) -> Option<String> {
        if self.index < self.entries.len() {
            let name = self.entries[self.index].0.clone();
            self.index += 1;
            Some(name)
        } else {
            None
        }
    }

    pub fn current_is_dir(&self) -> bool {
        self.index > 0 && self.index <= self.entries.len() && self.entries[self.index - 1].1
    }

    pub fn list_dir_end(&mut self) {
        self.entries.clear();
        self.index = 0;
    }

    pub fn get_files(&mut self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, is_dir)| !is_dir)
            .map(|(n, _)| n.clone())
            .collect()
    }

    pub fn get_directories(&mut self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, is_dir)| *is_dir)
            .map(|(n, _)| n.clone())
            .collect()
    }

    pub fn get_files_at(path: &str) -> Vec<String> {
        match Self::open(path) {
            Ok(mut d) => {
                d.list_dir_begin();
                d.get_files()
            }
            Err(_) => Vec::new(),
        }
    }

    pub fn get_directories_at(path: &str) -> Vec<String> {
        match Self::open(path) {
            Ok(mut d) => {
                d.list_dir_begin();
                d.get_directories()
            }
            Err(_) => Vec::new(),
        }
    }

    pub fn make_dir(path: &str) -> Result<()> {
        fs::create_dir(globalize_path(path)).map_err(|_| Error::CantCreate)
    }

    pub fn make_dir_recursive(path: &str) -> Result<()> {
        fs::create_dir_all(globalize_path(path)).map_err(|_| Error::CantCreate)
    }

    pub fn dir_exists(path: &str) -> bool {
        globalize_path(path).is_dir()
    }

    pub fn file_exists(path: &str) -> bool {
        globalize_path(path).is_file()
    }

    pub fn remove(path: &str) -> Result<()> {
        let real = globalize_path(path);
        let result = if real.is_dir() {
            fs::remove_dir_all(&real)
        } else {
            fs::remove_file(&real)
        };
        result.map_err(|_| Error::CantOpen)
    }

    pub fn rename(from: &str, to: &str) -> Result<()> {
        fs::rename(globalize_path(from), globalize_path(to)).map_err(|_| Error::CantCreate)
    }

    pub fn copy(from: &str, to: &str) -> Result<()> {
        fs::copy(globalize_path(from), globalize_path(to))
            .map(|_| ())
            .map_err(|_| Error::CantCreate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bodot-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        set_project_dir(&dir);
        set_user_data_dir(dir.join("user"));
        dir
    }

    #[test]
    fn binary_roundtrip_little_and_big_endian() {
        let _guard = crate::io::test_serial();
        let _dir = temp_project("file-binary");
        let mut f = FileAccess::open("res://data.bin", Mode::Write).unwrap();
        f.store_8(0x12);
        f.store_16(0x3456);
        f.store_32(0x789A_BCDE);
        f.store_64(0x0102_0304_0506_0708);
        f.store_float(1.5);
        f.store_double(-2.25);
        f.close();

        let mut f = FileAccess::open("res://data.bin", Mode::Read).unwrap();
        assert_eq!(f.get_8(), 0x12);
        assert_eq!(f.get_16(), 0x3456);
        assert_eq!(f.get_32(), 0x789A_BCDE);
        assert_eq!(f.get_64(), 0x0102_0304_0506_0708);
        assert_eq!(f.get_float(), 1.5);
        assert_eq!(f.get_double(), -2.25);
        assert!(f.eof_reached());

        let mut f = FileAccess::open("res://data.bin", Mode::Read).unwrap();
        f.set_big_endian(true);
        // The first two bytes are 0x12 0x56 (the 8-bit value followed by the
        // low byte of the 16-bit value), so big-endian reads 0x1256.
        assert_eq!(f.get_16(), 0x1256);
    }

    #[test]
    fn text_lines_roundtrip() {
        let _guard = crate::io::test_serial();
        let _dir = temp_project("file-text");
        let mut f = FileAccess::open("res://text.txt", Mode::Write).unwrap();
        f.store_line("first");
        f.store_line("second");
        f.store_string("no newline");
        f.close();

        let mut f = FileAccess::open("res://text.txt", Mode::Read).unwrap();
        assert_eq!(f.get_line(), "first");
        assert_eq!(f.get_line(), "second");
        assert_eq!(f.get_line(), "no newline");
        let text = f.get_as_text();
        assert_eq!(text, "first\nsecond\nno newline");
    }

    #[test]
    fn missing_files_report_upstream_errors() {
        let _guard = crate::io::test_serial();
        let _dir = temp_project("file-missing");
        assert!(matches!(FileAccess::open("res://nope.txt", Mode::Read), Err(Error::FileNotFound)));
        assert_eq!(FileAccess::get_file_as_bytes("res://nope.txt"), None);
        assert!(!FileAccess::file_exists("res://nope.txt"));
    }

    #[test]
    fn directory_listing_and_operations() {
        let _guard = crate::io::test_serial();
        let dir = temp_project("dir");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.txt"), b"a").unwrap();
        fs::write(dir.join("b.txt"), b"b").unwrap();

        let mut d = DirAccess::open("res://").unwrap();
        d.list_dir_begin();
        assert_eq!(d.get_directories(), vec!["sub"]);
        assert_eq!(d.get_files(), vec!["a.txt", "b.txt"]);
        assert_eq!(DirAccess::get_files_at("res://"), vec!["a.txt", "b.txt"]);

        DirAccess::make_dir("res://new").unwrap();
        assert!(DirAccess::dir_exists("res://new"));
        DirAccess::copy("res://a.txt", "res://c.txt").unwrap();
        assert!(FileAccess::file_exists("res://c.txt"));
        DirAccess::rename("res://c.txt", "res://d.txt").unwrap();
        assert!(!FileAccess::file_exists("res://c.txt"));
        DirAccess::remove("res://d.txt").unwrap();
        assert!(!FileAccess::file_exists("res://d.txt"));
    }

    #[test]
    fn user_paths_resolve_separately() {
        let _guard = crate::io::test_serial();
        let dir = temp_project("user-paths");
        fs::create_dir_all(dir.join("user")).unwrap();
        let mut f = FileAccess::open("user://save.dat", Mode::Write).unwrap();
        f.store_string("save");
        f.close();
        assert!(dir.join("user/save.dat").is_file());
        assert_eq!(FileAccess::get_file_as_string("user://save.dat").as_deref(), Some("save"));
    }
}
