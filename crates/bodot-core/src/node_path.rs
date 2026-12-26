//! `NodePath`, mirroring `core/string/node_path.cpp`.
//!
//! Names and subnames are interned `StringName`s, as upstream. The parser
//! follows `NodePath::NodePath(const String &)`: a leading `/` makes the path
//! absolute, `/` separates node names, the first `:` starts the subname list,
//! and `:` separates subnames (so `pos.x` is one subname, not two).

use crate::string_name::StringName;
use std::fmt;
use std::hash::{Hash, Hasher};

/// `NodePath()` state for the reflected class.
#[derive(Default)]
pub struct NodePathState(pub NodePath);

/// A node path such as `Player/Sprite2D:position.x` (`core/string/node_path.h`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct NodePath {
    names: Vec<StringName>,
    subnames: Vec<StringName>,
    absolute: bool,
}

impl NodePath {
    /// Builds a path from decoded name/subname strings (`NodePath(names, subnames, absolute)`).
    pub fn from_parts(names: Vec<String>, subnames: Vec<String>, absolute: bool) -> Self {
        Self::from_name_lists(
            names.iter().map(|n| StringName::new(n)).collect(),
            subnames.iter().map(|n| StringName::new(n)).collect(),
            absolute,
        )
    }

    /// Builds a path from interned names (`NodePath(Vector<StringName>, Vector<StringName>, bool)`).
    pub fn from_name_lists(
        names: Vec<StringName>,
        subnames: Vec<StringName>,
        absolute: bool,
    ) -> Self {
        if names.is_empty() && subnames.is_empty() && !absolute {
            return Self::default();
        }
        Self {
            names,
            subnames,
            absolute,
        }
    }

    /// Parses a path. Invalid subname lists (`A::B`) yield the empty path, as
    /// upstream's constructor does after `ERR_FAIL_MSG`.
    pub fn new(path: &str) -> Self {
        if path.is_empty() {
            return Self::default();
        }
        let absolute = path.starts_with('/');
        let (name_part, sub_part) = match path.find(':') {
            Some(pos) => (&path[..pos], Some(&path[pos + 1..])),
            None => (path, None),
        };
        let subnames = match sub_part {
            Some(sub) => match parse_subnames(sub) {
                Some(subnames) => subnames,
                None => return Self::default(),
            },
            None => Vec::new(),
        };
        let names: Vec<StringName> = name_part
            .split('/')
            .filter(|name| !name.is_empty())
            .map(StringName::new)
            .collect();
        Self::from_name_lists(names, subnames, absolute)
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.subnames.is_empty() && !self.absolute
    }

    pub fn is_absolute(&self) -> bool {
        self.absolute
    }

    pub fn get_name_count(&self) -> usize {
        self.names.len()
    }

    pub fn get_names(&self) -> &[StringName] {
        &self.names
    }

    pub fn get_name(&self, idx: usize) -> StringName {
        self.names.get(idx).copied().unwrap_or_default()
    }

    pub fn get_subname_count(&self) -> usize {
        self.subnames.len()
    }

    pub fn get_subnames(&self) -> &[StringName] {
        &self.subnames
    }

    pub fn get_subname(&self, idx: usize) -> StringName {
        self.subnames.get(idx).copied().unwrap_or_default()
    }

    pub fn get_total_name_count(&self) -> usize {
        self.names.len() + self.subnames.len()
    }

    pub fn get_concatenated_names(&self) -> StringName {
        let mut joined = String::new();
        for (index, name) in self.names.iter().enumerate() {
            if index > 0 {
                joined.push('/');
            }
            joined.push_str(name.as_str());
        }
        StringName::new(&joined)
    }

    pub fn get_concatenated_subnames(&self) -> StringName {
        let mut joined = String::new();
        for (index, subname) in self.subnames.iter().enumerate() {
            if index > 0 {
                joined.push(':');
            }
            joined.push_str(subname.as_str());
        }
        StringName::new(&joined)
    }

    /// `NodePath::slice(begin, end)`; `end` is exclusive and both bounds are
    /// clamped to the total name count, as upstream.
    pub fn slice(&self, begin: i64, end: i64) -> Self {
        let name_count = self.names.len() as i64;
        let total = name_count + self.subnames.len() as i64;
        let begin = clamp_index(begin, total);
        let end = clamp_index(end, total);

        let names = if begin < name_count && begin < end {
            self.names[begin as usize..end.min(name_count) as usize].to_vec()
        } else {
            Vec::new()
        };
        let sub_begin = (begin - name_count).max(0);
        let sub_end = (end - name_count).max(0);
        let subnames = if sub_begin < sub_end {
            self.subnames[sub_begin as usize..sub_end as usize].to_vec()
        } else {
            Vec::new()
        };
        Self::from_name_lists(names, subnames, self.absolute && begin == 0)
    }

    /// `NodePath::get_as_property_path`: the node path becomes the first
    /// subname of a relative property path (`A/B:pos.x` -> `:A/B:pos.x`).
    pub fn get_as_property_path(&self) -> Self {
        if self.names.is_empty() {
            return self.clone();
        }
        let mut subnames = Vec::with_capacity(self.subnames.len() + 1);
        subnames.push(self.get_concatenated_names());
        subnames.extend(self.subnames.iter().copied());
        Self {
            names: Vec::new(),
            subnames,
            absolute: false,
        }
    }

    /// `NodePath::hash()`: the pair of concatenated lists, inverted when
    /// relative so that `A` and `/A` never collide.
    pub fn hash_value(&self) -> u32 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.get_concatenated_names().hash(&mut hasher);
        self.get_concatenated_subnames().hash(&mut hasher);
        let hash = hasher.finish() as u32;
        if self.absolute {
            hash
        } else {
            !hash
        }
    }
}

fn clamp_index(index: i64, total: i64) -> i64 {
    let clamped = index.clamp(-total, total);
    if clamped < 0 {
        clamped + total
    } else {
        clamped
    }
}

/// Splits the text after the first `:` into subnames. Empty subnames are
/// invalid except for a single trailing `:` (`A:B:` -> `["B"]`).
fn parse_subnames(text: &str) -> Option<Vec<StringName>> {
    let mut subnames = Vec::new();
    let mut start = 0;
    for (index, character) in text.char_indices() {
        if character != ':' {
            continue;
        }
        if index == start {
            return None;
        }
        subnames.push(StringName::new(&text[start..index]));
        start = index + 1;
    }
    if start < text.len() {
        subnames.push(StringName::new(&text[start..]));
    }
    Some(subnames)
}

impl fmt::Display for NodePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.absolute {
            f.write_str("/")?;
        }
        for (index, name) in self.names.iter().enumerate() {
            if index > 0 {
                f.write_str("/")?;
            }
            f.write_str(name.as_str())?;
        }
        if !self.subnames.is_empty() {
            f.write_str(":")?;
            for (index, subname) in self.subnames.iter().enumerate() {
                if index > 0 {
                    f.write_str(":")?;
                }
                f.write_str(subname.as_str())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_names_and_subnames() {
        let path = NodePath::new("Player/Sprite2D:position.x");
        assert_eq!(path.get_name_count(), 2);
        assert_eq!(path.get_name(0), StringName::new("Player"));
        assert_eq!(path.get_name(1), StringName::new("Sprite2D"));
        assert_eq!(path.get_subname_count(), 1);
        assert_eq!(path.get_subname(0), StringName::new("position.x"));
        assert_eq!(
            path.get_concatenated_names(),
            StringName::new("Player/Sprite2D")
        );
        assert_eq!(
            path.get_concatenated_subnames(),
            StringName::new("position.x")
        );
        assert!(!path.is_absolute());
        assert_eq!(path.to_string(), "Player/Sprite2D:position.x");
    }

    #[test]
    fn absolute_relative_and_empty_paths() {
        let absolute = NodePath::new("/root/Main");
        assert!(absolute.is_absolute());
        assert_eq!(absolute.get_name_count(), 2);
        assert_eq!(absolute.to_string(), "/root/Main");

        assert!(NodePath::new("").is_empty());
        assert!(!NodePath::new("/").is_empty());
        assert_eq!(NodePath::new("/").to_string(), "/");
        assert_eq!(NodePath::new("///").to_string(), "/");
        assert_eq!(NodePath::new("A//B/").to_string(), "A/B");
    }

    #[test]
    fn subnames_are_colon_separated() {
        let path = NodePath::new("A/B:pos:x");
        assert_eq!(path.get_subname_count(), 2);
        assert_eq!(path.get_subname(0), StringName::new("pos"));
        assert_eq!(path.get_subname(1), StringName::new("x"));
        assert_eq!(path.to_string(), "A/B:pos:x");

        // A trailing colon is tolerated; an empty middle subname is not.
        assert_eq!(NodePath::new("A:B:").to_string(), "A:B");
        assert!(NodePath::new("A::B").is_empty());
    }

    #[test]
    fn slice_matches_upstream_shape() {
        let path = NodePath::new("A/B/C:pos.x");
        let middle = path.slice(1, 3);
        assert_eq!(middle.get_name_count(), 2);
        assert_eq!(middle.get_name(0), StringName::new("B"));
        assert_eq!(middle.get_subname_count(), 0);

        // `-1` clamps to `total - 1`, so it excludes the last subname.
        let without_tail = path.slice(2, -1);
        assert_eq!(without_tail.get_name_count(), 1);
        assert_eq!(without_tail.get_subname_count(), 0);

        let tail = path.slice(2, 4);
        assert_eq!(tail.get_name_count(), 1);
        assert_eq!(tail.get_subname_count(), 1);
        assert_eq!(tail.get_subname(0), StringName::new("pos.x"));

        let full = NodePath::new("/A/B").slice(-2, 2);
        assert!(full.is_absolute());
        assert_eq!(full.to_string(), "/A/B");
    }

    #[test]
    fn property_path_and_hash() {
        let path = NodePath::new("A/B:pos.x");
        assert_eq!(path.get_as_property_path().to_string(), ":A/B:pos.x");
        assert_eq!(
            NodePath::new(":pos").get_as_property_path().to_string(),
            ":pos"
        );
        assert_ne!(path.hash_value(), NodePath::new("A/C").hash_value());
        assert_ne!(
            NodePath::new("A").hash_value(),
            NodePath::new("/A").hash_value()
        );
    }
}
