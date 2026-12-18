//! Global `class_name` cache (`GDScriptLanguage::get_global_class_name`).
//!
//! The analyzer needs to know which names come from `class_name` declarations in
//! other scripts. Upstream keeps a cache built by the editor/language server; here
//! it is a directory scan so the CLI can use it without an editor.

use std::collections::BTreeSet;
use std::path::Path;

/// Names declared with `class_name` in a project.
#[derive(Clone, Debug, Default)]
pub struct ClassCache {
    names: BTreeSet<String>,
}

impl ClassCache {
    pub fn new(names: impl IntoIterator<Item = String>) -> Self {
        Self {
            names: names.into_iter().collect(),
        }
    }

    pub fn insert(&mut self, name: impl Into<String>) {
        self.names.insert(name.into());
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Scans `root` recursively for `*.gd` files and records their `class_name`.
    /// Hidden directories (`.godot`, `.git`, ...) are skipped.
    pub fn scan(root: &Path) -> Self {
        let mut cache = Self::default();
        cache.scan_dir(root, 0);
        cache
    }

    fn scan_dir(&mut self, dir: &Path, depth: usize) {
        if depth > 32 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let file_name = file_name.to_string_lossy();
            if file_name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                self.scan_dir(&path, depth + 1);
            } else if path.extension().is_some_and(|extension| extension == "gd") {
                let Ok(source) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let (script, _) = super::parser::parse(&source);
                if let Some(class_name) = script.class.name {
                    self.names.insert(class_name);
                }
            }
        }
    }
}
