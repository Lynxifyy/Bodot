//! `NodePath`, mirroring `core/string/node_path.*`.

use crate::string::GString;
use std::fmt;

/// A node path such as `Player/Sprite2D:position.x` (`core/string/node_path.h`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct NodePath {
    names: Vec<GString>,
    subnames: Vec<GString>,
    absolute: bool,
}

impl NodePath {
    /// Builds a path from decoded name/subname lists (`NodePath(names, subnames, absolute)`).
    pub fn from_parts(names: Vec<String>, subnames: Vec<String>, absolute: bool) -> Self {
        Self {
            names: names.into_iter().map(|n| GString::from_utf8(&n)).collect(),
            subnames: subnames.into_iter().map(|n| GString::from_utf8(&n)).collect(),
            absolute,
        }
    }

    pub fn new(path: &str) -> Self {
        let mut absolute = false;
        let mut rest = path;
        if let Some(stripped) = rest.strip_prefix('/') {
            absolute = true;
            rest = stripped;
        }
        let (names_part, subnames_part) = match rest.split_once(':') {
            Some((n, s)) => (n, Some(s)),
            None => (rest, None),
        };
        let names = if names_part.is_empty() {
            Vec::new()
        } else {
            names_part
                .split('/')
                .map(|n| GString::from_utf8(&unescape(n)))
                .collect()
        };
        let subnames = match subnames_part {
            Some(s) if !s.is_empty() => s
                .split('.')
                .map(|n| GString::from_utf8(&unescape(n)))
                .collect(),
            _ => Vec::new(),
        };
        Self {
            names,
            subnames,
            absolute,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.subnames.is_empty()
    }

    pub fn is_absolute(&self) -> bool {
        self.absolute
    }

    pub fn get_name_count(&self) -> usize {
        self.names.len()
    }

    pub fn get_name(&self, idx: usize) -> GString {
        self.names.get(idx).cloned().unwrap_or_default()
    }

    pub fn get_subname_count(&self) -> usize {
        self.subnames.len()
    }

    pub fn get_subname(&self, idx: usize) -> GString {
        self.subnames.get(idx).cloned().unwrap_or_default()
    }

    pub fn get_concatenated_names(&self) -> GString {
        GString::from_utf8(&self.names.iter().map(|n| n.as_str()).collect::<Vec<_>>().join("/"))
    }

    pub fn get_concatenated_subnames(&self) -> GString {
        GString::from_utf8(&self.subnames.iter().map(|n| n.as_str()).collect::<Vec<_>>().join("."))
    }

    /// `NodePath::slice(begin, end)` with exclusive `end` (`-1` means the end).
    pub fn slice(&self, begin: i64, end: i64) -> Self {
        let total = self.names.len() + self.subnames.len();
        let b = clamp_index(begin, total);
        let e = if end < 0 { total } else { clamp_index(end, total) };
        if b >= e {
            return Self::default();
        }
        let names_end = self.names.len().min(e);
        let names = if b < names_end {
            self.names[b..names_end].to_vec()
        } else {
            Vec::new()
        };
        let subs = if e > self.names.len() {
            let sb = b.saturating_sub(self.names.len());
            let se = e - self.names.len();
            self.subnames[sb..se].to_vec()
        } else {
            Vec::new()
        };
        Self {
            names,
            subnames: subs,
            absolute: self.absolute && begin == 0,
        }
    }

    pub fn get_as_property_path(&self) -> Self {
        if self.is_empty() || !self.subnames.is_empty() {
            return self.clone();
        }
        let mut subs = vec![GString::from_utf8(&format!(":{}", self.names[0]))];
        subs.extend(self.names[1..].iter().cloned());
        Self {
            names: Vec::new(),
            subnames: subs,
            absolute: false,
        }
    }

    /// 32-bit hash matching `NodePath::hash()`'s use as a dictionary key.
    pub fn hash_value(&self) -> u32 {
        fn hash_one(hash: &mut u32, s: &str) {
            for b in s.bytes() {
                *hash = hash.wrapping_mul(31).wrapping_add(b as u32);
            }
            *hash = hash.wrapping_mul(31).wrapping_add(b'/' as u32);
        }
        let mut hash: u32 = 0;
        if self.absolute {
            hash_one(&mut hash, "/");
        }
        for n in &self.names {
            hash_one(&mut hash, n.as_str());
        }
        if !self.subnames.is_empty() {
            hash = hash.wrapping_mul(31).wrapping_add(b':' as u32);
            for s in &self.subnames {
                hash_one(&mut hash, s.as_str());
            }
        }
        hash
    }
}

fn clamp_index(i: i64, len: usize) -> usize {
    if i < 0 {
        len
    } else {
        (i as usize).min(len)
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl fmt::Display for NodePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.absolute {
            f.write_str("/")?;
        }
        let names = self.names.iter().map(|n| n.as_str()).collect::<Vec<_>>().join("/");
        f.write_str(&names)?;
        let subs = self.subnames.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(".");
        if !subs.is_empty() {
            write!(f, ":{subs}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_names_and_subnames() {
        let p = NodePath::new("Player/Sprite2D:position.x");
        assert_eq!(p.get_name_count(), 2);
        assert_eq!(p.get_name(0), GString::from_utf8("Player"));
        assert_eq!(p.get_name(1), GString::from_utf8("Sprite2D"));
        assert_eq!(p.get_subname_count(), 2);
        assert_eq!(p.get_subname(0), GString::from_utf8("position"));
        assert_eq!(p.get_concatenated_names(), GString::from_utf8("Player/Sprite2D"));
        assert_eq!(p.get_concatenated_subnames(), GString::from_utf8("position.x"));
        assert!(!p.is_absolute());
        assert_eq!(p.to_string(), "Player/Sprite2D:position.x");
    }

    #[test]
    fn absolute_and_empty_paths() {
        let p = NodePath::new("/root/Main");
        assert!(p.is_absolute());
        assert_eq!(p.get_name_count(), 2);
        assert!(NodePath::new("").is_empty());
        assert!(NodePath::new("").is_empty());
    }

    #[test]
    fn slice_matches_upstream_shape() {
        let p = NodePath::new("A/B/C:pos.x");
        let s = p.slice(1, 3);
        assert_eq!(s.get_name_count(), 2);
        assert_eq!(s.get_name(0), GString::from_utf8("B"));
        assert_eq!(s.get_subname_count(), 0);
        let tail = p.slice(2, -1);
        assert_eq!(tail.get_name_count(), 1);
        assert_eq!(tail.get_subname_count(), 2);
    }

    #[test]
    fn property_path_and_hash() {
        let p = NodePath::new("A/B");
        assert_eq!(p.get_as_property_path().to_string(), "::A.B");
        assert_ne!(p.hash_value(), NodePath::new("A/C").hash_value());
    }
}
