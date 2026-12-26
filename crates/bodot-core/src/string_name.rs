//! `StringName`, mirroring `core/string/string_name.*`.
//!
//! Upstream interns every name once and compares by pointer. Bodot interns into
//! a process-wide table and compares by dense id, which gives the same
//! semantics (O(1) equality, stable ordering per run) without raw pointers.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{OnceLock, RwLock};

#[derive(Default)]
struct Interner {
    map: HashMap<&'static str, u32>,
    names: Vec<&'static str>,
}

fn interner() -> &'static RwLock<Interner> {
    static INTERNER: OnceLock<RwLock<Interner>> = OnceLock::new();
    INTERNER.get_or_init(|| RwLock::new(Interner::default()))
}

/// `StringName()` state for the reflected class.
#[derive(Default)]
pub struct StringNameState(pub StringName);

/// An interned string name (`core/string/string_name.h`).
#[derive(Clone, Copy)]
pub struct StringName {
    id: u32,
}

impl StringName {
    pub fn new(name: &str) -> Self {
        let mut guard = interner().write().unwrap_or_else(|e| e.into_inner());
        if let Some(id) = guard.map.get(name) {
            return Self { id: *id };
        }
        // Leak-free interning: the string lives for the process lifetime.
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        let id = guard.names.len() as u32;
        guard.names.push(leaked);
        guard.map.insert(leaked, id);
        Self { id }
    }

    pub fn as_str(&self) -> &'static str {
        let guard = interner().read().unwrap_or_else(|e| e.into_inner());
        guard.names[self.id as usize]
    }

    pub fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }

    pub fn length(&self) -> usize {
        self.as_str().chars().count()
    }

    pub fn begins_with(&self, what: &str) -> bool {
        self.as_str().starts_with(what)
    }

    pub fn ends_with(&self, what: &str) -> bool {
        self.as_str().ends_with(what)
    }

    pub fn contains(&self, what: &str) -> bool {
        self.as_str().contains(what)
    }

    pub fn find(&self, what: &str, from: i64) -> i64 {
        crate::string::GString::from_utf8(self.as_str()).find(what, from)
    }

    /// Number of interned names; useful for memory telemetry.
    pub fn interned_count() -> usize {
        let guard = interner().read().unwrap_or_else(|e| e.into_inner());
        guard.names.len()
    }
}

impl Default for StringName {
    fn default() -> Self {
        Self::new("")
    }
}

impl PartialEq for StringName {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for StringName {}

impl Hash for StringName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl PartialOrd for StringName {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for StringName {
    /// Ordered by string contents so sorting is deterministic across runs
    /// (upstream orders by pointer; documented in PARITY_LOG.md).
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl From<&str> for StringName {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<&crate::string::GString> for StringName {
    fn from(s: &crate::string::GString) -> Self {
        Self::new(s.as_str())
    }
}

impl fmt::Display for StringName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for StringName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StringName({:?})", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interning_is_identity_based() {
        let a = StringName::new("position");
        let b = StringName::new("position");
        let c = StringName::new("rotation");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.as_str(), "position");
        assert_eq!(a.length(), 8);
    }

    #[test]
    fn handles_empty_names() {
        let empty = StringName::new("");
        assert!(empty.is_empty());
        assert_eq!(empty.length(), 0);
    }

    #[test]
    fn search_delegates_to_string() {
        let n = StringName::new("res://player.tscn");
        assert!(n.begins_with("res://"));
        assert!(n.ends_with(".tscn"));
        assert!(n.contains("player"));
        assert_eq!(n.find("player", 0), 6);
    }

    #[test]
    fn ordering_is_lexicographic() {
        let mut names = [StringName::new("z"), StringName::new("a"), StringName::new("m")];
        names.sort();
        assert_eq!(names[0].as_str(), "a");
        assert_eq!(names[2].as_str(), "z");
    }
}
