//! Project discovery and `project.godot` metadata.
//!
//! Upstream reference: `editor/project_manager/project_manager.{h,cpp}`,
//! `editor/project_manager/project_list.{h,cpp}` and
//! `core/config/project_settings.cpp`. Discovery is deliberately filesystem
//! only: opening a project is the scene session's job, and scanning must never
//! change the process-global project directory.

use crate::EditorResult;
use bodot_core::io::config_file::ConfigFile;
use bodot_core::io::project::{ProjectSettings, PROJECT_GODOT};
use bodot_core::string::GString;
use bodot_core::variant::Variant;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectMetadata {
    pub name: String,
    pub icon: String,
    pub main_scene: String,
    pub renderer: String,
    pub features: Vec<String>,
    pub config_version: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectEntry {
    pub path: PathBuf,
    pub project_file: PathBuf,
    pub metadata: ProjectMetadata,
    pub starred: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidProject {
    pub path: PathBuf,
    pub reason: String,
}

/// A project list rooted at one directory. Entries are sorted by project name
/// and then path so the UI order is stable across scans.
pub struct ProjectManager {
    root: PathBuf,
    entries: Vec<ProjectEntry>,
    invalid: Vec<InvalidProject>,
    stars: BTreeSet<PathBuf>,
}

impl ProjectManager {
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
            entries: Vec::new(),
            invalid: Vec::new(),
            stars: BTreeSet::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn entries(&self) -> &[ProjectEntry] {
        &self.entries
    }

    pub fn invalid(&self) -> &[InvalidProject] {
        &self.invalid
    }

    pub fn project(&self, path: impl AsRef<Path>) -> Option<&ProjectEntry> {
        let path = path.as_ref();
        self.entries.iter().find(|entry| entry.path == path)
    }

    /// Scans the root and up to two directory levels below it. A directory
    /// containing `project.godot` is a project and is not descended into.
    pub fn scan(root: impl AsRef<Path>) -> EditorResult<Self> {
        let root = root.as_ref();
        if !root.is_dir() {
            return Err(format!(
                "project root is not a directory: {}",
                root.display()
            ));
        }
        let mut manager = Self::new(root);
        manager.rescan()?;
        Ok(manager)
    }

    pub fn rescan(&mut self) -> EditorResult<()> {
        if !self.root.is_dir() {
            return Err(format!(
                "project root is not a directory: {}",
                self.root.display()
            ));
        }
        let stars = self.stars.clone();
        let mut project_dirs = Vec::new();
        collect_project_dirs(&self.root, 0, &mut project_dirs);
        self.entries.clear();
        self.invalid.clear();
        for dir in project_dirs {
            match Self::read_project(&dir) {
                Ok(mut entry) => {
                    entry.starred = stars.contains(&dir);
                    self.entries.push(entry);
                }
                Err(reason) => self.invalid.push(InvalidProject { path: dir, reason }),
            }
        }
        self.entries.sort_by(|a, b| {
            a.metadata
                .name
                .to_lowercase()
                .cmp(&b.metadata.name.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        });
        self.invalid.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(())
    }

    /// Reads metadata without touching global project state.
    pub fn read_project(path: impl AsRef<Path>) -> EditorResult<ProjectEntry> {
        let path = path.as_ref();
        if !path.is_dir() {
            return Err(format!(
                "project path is not a directory: {}",
                path.display()
            ));
        }
        let project_file = path.join(PROJECT_GODOT);
        if !project_file.is_file() {
            return Err(format!("missing {}", project_file.display()));
        }
        let metadata = read_metadata(&project_file)?;
        Ok(ProjectEntry {
            path: path.to_path_buf(),
            project_file,
            metadata,
            starred: false,
        })
    }

    /// Creates a minimal, valid `project.godot`. The target directory may be
    /// absent or empty; an existing project is rejected instead of overwritten.
    pub fn create_project(&mut self, folder: &str, name: &str) -> EditorResult<ProjectEntry> {
        let folder = folder.trim();
        if folder.is_empty()
            || folder == "."
            || folder == ".."
            || folder.contains('/')
            || folder.contains('\\')
        {
            return Err(format!("invalid project folder name: {folder:?}"));
        }
        if !self.root.is_dir() {
            return Err(format!(
                "project parent is not a directory: {}",
                self.root.display()
            ));
        }
        let path = self.root.join(folder);
        if path.exists() {
            if !path.is_dir() {
                return Err(format!("project path is a file: {}", path.display()));
            }
            if path.join(PROJECT_GODOT).exists() {
                return Err(format!("project already exists: {}", path.display()));
            }
            if path
                .read_dir()
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?
                .next()
                .is_some()
            {
                return Err(format!(
                    "project directory is not empty: {}",
                    path.display()
                ));
            }
        } else {
            std::fs::create_dir_all(&path)
                .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
        }
        let project_name = if name.trim().is_empty() {
            folder
        } else {
            name.trim()
        };
        let mut settings = ProjectSettings::new();
        settings.set(
            "application/config/name",
            Variant::String(GString::from_utf8(project_name)),
        );
        settings.set(
            "application/config/icon",
            Variant::String(GString::from_utf8("res://icon.svg")),
        );
        settings
            .save(&path)
            .map_err(|e| format!("cannot write project.godot: {e:?}"))?;
        let mut entry = Self::read_project(&path)?;
        entry.starred = self.stars.contains(&path);
        self.entries.push(entry.clone());
        self.entries.sort_by(|a, b| {
            a.metadata
                .name
                .to_lowercase()
                .cmp(&b.metadata.name.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(entry)
    }

    /// Removes an entry from the list. Files on disk are untouched.
    pub fn remove_project(&mut self, path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        let before = self.entries.len();
        self.entries.retain(|entry| entry.path != path);
        self.stars.remove(path);
        self.entries.len() != before
    }

    pub fn set_starred(&mut self, path: impl AsRef<Path>, starred: bool) -> bool {
        let path = path.as_ref();
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.path == path) else {
            return false;
        };
        entry.starred = starred;
        if starred {
            self.stars.insert(path.to_path_buf());
        } else {
            self.stars.remove(path);
        }
        true
    }

    pub fn is_starred(&self, path: impl AsRef<Path>) -> bool {
        self.stars.contains(path.as_ref())
    }

    pub fn validate_path(path: impl AsRef<Path>) -> EditorResult<ProjectMetadata> {
        Self::read_project(path).map(|entry| entry.metadata)
    }
}

fn collect_project_dirs(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if dir.join(PROJECT_GODOT).is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    if depth >= 2 {
        return;
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = read_dir
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|entry| entry.path())
        .filter(|path| {
            !path
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with('.'))
                .unwrap_or(true)
        })
        .collect();
    children.sort();
    for child in children {
        collect_project_dirs(&child, depth + 1, out);
    }
}

fn read_metadata(project_file: &Path) -> EditorResult<ProjectMetadata> {
    let config = ConfigFile::load(&project_file.to_string_lossy())
        .map_err(|e| format!("cannot parse {}: {e:?}", project_file.display()))?;
    let string = |section: &str, key: &str, fallback: &str| {
        config
            .get_value(Some(section), key)
            .map(|value| value.as_string().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| fallback.to_string())
    };
    let features = match config.get_value(Some("application"), "config/features") {
        Some(Variant::PackedStringArray(values)) => values
            .as_slice()
            .iter()
            .map(|value| value.to_string())
            .collect(),
        _ => Vec::new(),
    };
    let config_version = config
        .get_value(None, "config_version")
        .map(|value| value.as_int())
        .unwrap_or(5);
    let fallback_name = project_file
        .parent()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("Project");
    Ok(ProjectMetadata {
        name: string("application", "config/name", fallback_name),
        icon: string("application", "config/icon", "res://icon.svg"),
        main_scene: string("application", "run/main_scene", ""),
        renderer: string("rendering", "renderer/rendering_method", "forward_plus"),
        features,
        config_version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bodot-editor-projects-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn create_discover_read_star_and_remove() {
        let root = temp_root("discover");
        let mut manager = ProjectManager::new(&root);
        let created = manager
            .create_project("MyGame", "My Game")
            .expect("creates project");
        assert_eq!(created.metadata.name, "My Game");
        assert_eq!(created.metadata.icon, "res://icon.svg");
        assert_eq!(created.metadata.renderer, "forward_plus");
        assert_eq!(created.metadata.config_version, 5);
        assert_eq!(created.metadata.features, vec!["4.8".to_string()]);

        let mut discovered = ProjectManager::scan(&root).unwrap();
        assert_eq!(discovered.entries().len(), 1);
        let entry = &discovered.entries()[0];
        assert_eq!(entry.metadata.name, "My Game");
        assert!(entry.project_file.is_file());
        let path = entry.path.clone();
        assert!(discovered.set_starred(&path, true));
        assert!(discovered.is_starred(&path));
        assert!(discovered.set_starred(&path, false));
        assert!(!discovered.is_starred(&path));
        assert!(discovered.remove_project(&path));
        assert!(discovered.entries().is_empty());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn invalid_paths_are_rejected_cleanly() {
        let root = temp_root("invalid");
        let missing = root.join("missing");
        assert!(ProjectManager::scan(&missing).is_err());
        assert!(ProjectManager::read_project(&missing).is_err());
        let file = root.join("not-a-dir");
        std::fs::write(&file, b"x").unwrap();
        assert!(ProjectManager::read_project(&file).is_err());
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(ProjectManager::read_project(&empty).is_err());
        let mut manager = ProjectManager::new(&root);
        assert!(manager.create_project("../escape", "Bad").is_err());
        assert!(manager.create_project("", "Bad").is_err());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn scan_reports_broken_project_files() {
        let root = temp_root("broken");
        let broken = root.join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join(PROJECT_GODOT), b"not = [valid").unwrap();
        let manager = ProjectManager::scan(&root).unwrap();
        assert!(manager.entries().is_empty());
        assert_eq!(manager.invalid().len(), 1);
        std::fs::remove_dir_all(&root).ok();
    }
}
