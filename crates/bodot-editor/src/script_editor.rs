//! Editor script tabs and GDScript validation.
//!
//! Upstream reference: `editor/script/script_editor_plugin.cpp`
//! (`DocumentEditorContainer::save_current_script`, `get_open_scripts`) and
//! `editor/script/script_text_editor.cpp` (`_validate_script`, `_goto_line`).
//! Each tab owns a `TextEditState` from `bodot-scene`, so the editor uses the
//! same line buffer, caret model and edit primitives as a runtime `TextEdit`
//! instead of maintaining a second text implementation. Diagnostics come from
//! the real GDScript parser and analyzer; nothing is executed while validating.

use crate::EditorResult;
use bodot_core::io::fs::FileAccess;
use bodot_modules::gdscript::{analyze, parse, ParseError};
use bodot_scene::text_edit::TextEditState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptDiagnosticSeverity {
    Error,
    Warning,
}

impl ScriptDiagnosticSeverity {
    pub fn is_error(self) -> bool {
        matches!(self, Self::Error)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// A parser or analyzer message. Lines and columns are one-based, matching the
/// GDScript tokenizer and the editor's line-number gutter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptDiagnostic {
    pub line: usize,
    pub column: usize,
    pub severity: ScriptDiagnosticSeverity,
    pub message: String,
}

impl ScriptDiagnostic {
    fn from_error(error: &ParseError, severity: ScriptDiagnosticSeverity) -> Self {
        Self {
            line: error.line.max(1) as usize,
            column: error.column.max(1) as usize,
            severity,
            message: error.message.clone(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity.is_error()
    }
}

/// One open script. The text buffer and caret are per-tab, as upstream's
/// `ScriptTextEditor` keeps a separate `CodeEdit` per open script.
pub struct ScriptTab {
    path: String,
    text: TextEditState,
    dirty: bool,
    diagnostics: Vec<ScriptDiagnostic>,
}

impl ScriptTab {
    fn new(path: &str, source: &str) -> Self {
        let mut text = TextEditState::default();
        text.replace_text(source);
        Self {
            path: path.to_string(),
            text,
            dirty: false,
            diagnostics: validate_source(source),
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn state(&self) -> &TextEditState {
        &self.text
    }

    pub fn text(&self) -> String {
        self.text.text()
    }

    pub fn line_count(&self) -> usize {
        self.text.lines.len()
    }

    pub fn line(&self, line: usize) -> &str {
        self.text.line_text(line)
    }

    pub fn caret(&self) -> (usize, usize) {
        self.text.caret_position()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn diagnostics(&self) -> &[ScriptDiagnostic] {
        &self.diagnostics
    }

    pub fn error_lines(&self) -> Vec<usize> {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .map(|diagnostic| diagnostic.line)
            .collect()
    }

    fn validate(&mut self) {
        self.diagnostics = validate_source(&self.text.text());
    }
}

/// The editor's open-script set. Tabs are ordered by open time; the active tab
/// is the one whose path is exposed as the current script.
pub struct ScriptEditor {
    tabs: Vec<ScriptTab>,
    active: Option<usize>,
}

impl Default for ScriptEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptEditor {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active: None,
        }
    }

    pub fn tabs(&self) -> &[ScriptTab] {
        &self.tabs
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active
    }

    pub fn active_tab(&self) -> Option<&ScriptTab> {
        self.active.and_then(|index| self.tabs.get(index))
    }

    pub fn active_path(&self) -> Option<&str> {
        self.active_tab().map(ScriptTab::path)
    }

    pub fn paths(&self) -> Vec<&str> {
        self.tabs.iter().map(ScriptTab::path).collect()
    }

    /// Opens a script from disk, or selects its existing tab. The source is
    /// read as UTF-8; binary or missing files are reported instead of being
    /// replaced by an empty buffer.
    pub fn open(&mut self, path: &str) -> EditorResult<usize> {
        if let Some(index) = self.tabs.iter().position(|tab| tab.path == path) {
            self.active = Some(index);
            return Ok(index);
        }
        let source = FileAccess::get_file_as_string(path)
            .ok_or_else(|| format!("cannot open script {path}: file not found or unreadable"))?;
        Ok(self.open_source(path, &source))
    }

    /// Opens source that is already in memory. Used by tests and by the script
    /// creation dialog before the first save.
    pub fn open_source(&mut self, path: &str, source: &str) -> usize {
        if let Some(index) = self.tabs.iter().position(|tab| tab.path == path) {
            self.active = Some(index);
            return index;
        }
        self.tabs.push(ScriptTab::new(path, source));
        let index = self.tabs.len() - 1;
        self.active = Some(index);
        index
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.active = Some(index);
            true
        } else {
            false
        }
    }

    pub fn select_path(&mut self, path: &str) -> bool {
        match self.tabs.iter().position(|tab| tab.path == path) {
            Some(index) => {
                self.active = Some(index);
                true
            }
            None => false,
        }
    }

    /// Closes a tab and keeps the neighbour active. Closing the last tab leaves
    /// the editor empty rather than pointing at a freed slot.
    pub fn close(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        self.tabs.remove(index);
        self.active = match self.active {
            Some(active) if active > index => Some(active - 1),
            Some(active) if active == index => {
                if self.tabs.is_empty() {
                    None
                } else {
                    Some(index.min(self.tabs.len() - 1))
                }
            }
            other => other,
        };
        true
    }

    pub fn close_active(&mut self) -> bool {
        self.active.map(|index| self.close(index)).unwrap_or(false)
    }

    pub fn active_text(&self) -> Option<String> {
        self.active_tab().map(ScriptTab::text)
    }

    pub fn active_caret(&self) -> Option<(usize, usize)> {
        self.active_tab().map(ScriptTab::caret)
    }

    pub fn active_diagnostics(&self) -> &[ScriptDiagnostic] {
        self.active_tab().map(ScriptTab::diagnostics).unwrap_or(&[])
    }

    pub fn is_dirty(&self) -> bool {
        self.active_tab().map(ScriptTab::is_dirty).unwrap_or(false)
    }

    pub fn set_active_caret(&mut self, line: usize, column: usize) -> EditorResult<()> {
        let tab = self
            .active_tab_mut()
            .ok_or_else(|| "no script is open".to_string())?;
        tab.text.set_caret(line, column);
        Ok(())
    }

    pub fn insert_at(&mut self, line: usize, column: usize, text: &str) -> EditorResult<()> {
        let tab = self
            .active_tab_mut()
            .ok_or_else(|| "no script is open".to_string())?;
        tab.text.insert_text_at(line, column, text);
        tab.dirty = true;
        tab.validate();
        Ok(())
    }

    pub fn insert_at_caret(&mut self, text: &str) -> EditorResult<()> {
        let (line, column) = self
            .active_caret()
            .ok_or_else(|| "no script is open".to_string())?;
        self.insert_at(line, column, text)
    }

    pub fn replace_active_text(&mut self, text: &str) -> EditorResult<()> {
        let tab = self
            .active_tab_mut()
            .ok_or_else(|| "no script is open".to_string())?;
        tab.text.replace_text(text);
        tab.dirty = true;
        tab.validate();
        Ok(())
    }

    pub fn validate_active(&mut self) -> EditorResult<()> {
        let tab = self
            .active_tab_mut()
            .ok_or_else(|| "no script is open".to_string())?;
        tab.validate();
        Ok(())
    }

    /// Writes the active buffer verbatim. Saving marks the tab clean only after
    /// the file write succeeds, so a failed save keeps the unsaved marker.
    pub fn save_active(&mut self) -> EditorResult<()> {
        let tab = self
            .active_tab_mut()
            .ok_or_else(|| "no script is open".to_string())?;
        FileAccess::write_file(&tab.path, tab.text.text().as_bytes())
            .map_err(|error| format!("cannot save script {}: {error:?}", tab.path))?;
        tab.dirty = false;
        Ok(())
    }

    /// Reloads the active script from disk. The tab keeps its path and cursor
    /// position when the file still has enough lines and columns.
    pub fn reload_active(&mut self) -> EditorResult<()> {
        let tab = self
            .active_tab_mut()
            .ok_or_else(|| "no script is open".to_string())?;
        let source = FileAccess::get_file_as_string(&tab.path).ok_or_else(|| {
            format!(
                "cannot reload script {}: file not found or unreadable",
                tab.path
            )
        })?;
        let (line, column) = tab.text.caret_position();
        tab.text.replace_text(&source);
        tab.text.set_caret(line, column);
        tab.dirty = false;
        tab.validate();
        Ok(())
    }

    fn active_tab_mut(&mut self) -> Option<&mut ScriptTab> {
        self.active.and_then(|index| self.tabs.get_mut(index))
    }
}

fn validate_source(source: &str) -> Vec<ScriptDiagnostic> {
    let (script, errors) = parse(source);
    if !errors.is_empty() {
        return sorted_diagnostics(
            errors
                .iter()
                .map(|error| ScriptDiagnostic::from_error(error, ScriptDiagnosticSeverity::Error)),
        );
    }
    let analysis = analyze(&script);
    sorted_diagnostics(
        analysis
            .errors
            .iter()
            .map(|error| ScriptDiagnostic::from_error(error, ScriptDiagnosticSeverity::Error))
            .chain(analysis.warnings.iter().map(|warning| {
                ScriptDiagnostic::from_error(warning, ScriptDiagnosticSeverity::Warning)
            }))
            .map(|diagnostic| refine_identifier_position(diagnostic, source)),
    )
}

/// Analyzer errors carry a line but not an expression span. For the common
/// "Identifier \"x\" not declared" case, recover the identifier's exact column
/// from the source so the gutter and error bar point at the token instead of
/// column 1. Parser errors already have exact spans and are not touched.
fn refine_identifier_position(mut diagnostic: ScriptDiagnostic, source: &str) -> ScriptDiagnostic {
    let Some(name) = diagnostic
        .message
        .strip_prefix("Identifier \"")
        .and_then(|rest| rest.split('"').next())
    else {
        return diagnostic;
    };
    for (line_index, line) in source.lines().enumerate() {
        let mut search_from = 0;
        while let Some(offset) = line[search_from..].find(name) {
            let start = search_from + offset;
            let end = start + name.len();
            let before = line[..start].chars().next_back();
            let after = line[end..].chars().next();
            let boundary = |character: Option<char>| {
                character
                    .map(|character| !(character.is_alphanumeric() || character == '_'))
                    .unwrap_or(true)
            };
            if boundary(before) && boundary(after) {
                diagnostic.line = line_index + 1;
                diagnostic.column = line[..start].chars().count() + 1;
                return diagnostic;
            }
            search_from = end;
        }
    }
    diagnostic
}

fn sorted_diagnostics(
    diagnostics: impl IntoIterator<Item = ScriptDiagnostic>,
) -> Vec<ScriptDiagnostic> {
    let mut diagnostics: Vec<_> = diagnostics.into_iter().collect();
    diagnostics.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.column));
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("bodot-script-editor-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn open_edit_validate_save_and_reload_round_trips_exactly() {
        let dir = temp_dir("round-trip");
        let path = dir.join("player.gd");
        let original = "func _ready():\n\tprint(missing)\n";
        std::fs::write(&path, original).unwrap();
        let path_text = path.to_string_lossy().to_string();

        let mut editor = ScriptEditor::new();
        assert_eq!(editor.open(&path_text).unwrap(), 0);
        assert_eq!(editor.active_text().unwrap(), original);
        assert!(!editor.is_dirty());

        let diagnostics = editor.active_diagnostics();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, ScriptDiagnosticSeverity::Error);
        assert_eq!(diagnostics[0].line, 2);
        assert_eq!(diagnostics[0].column, 8);
        assert!(diagnostics[0].message.contains("\"missing\""));

        editor.set_active_caret(1, 0).unwrap();
        editor.insert_at_caret("var speed := 10\n").unwrap();
        assert!(editor.is_dirty());
        assert_eq!(
            editor.active_text().unwrap(),
            "func _ready():\nvar speed := 10\n\tprint(missing)\n"
        );

        editor.save_active().unwrap();
        assert!(!editor.is_dirty());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            editor.active_text().unwrap()
        );

        editor.insert_at(0, 0, "# temporary\n").unwrap();
        assert!(editor.is_dirty());
        editor.reload_active().unwrap();
        assert!(!editor.is_dirty());
        assert_eq!(
            editor.active_text().unwrap(),
            std::fs::read_to_string(&path).unwrap()
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tabs_keep_independent_text_and_caret_state() {
        let dir = temp_dir("tabs");
        let first = dir.join("first.gd");
        let second = dir.join("second.gd");
        std::fs::write(&first, "extends Node\n").unwrap();
        std::fs::write(&second, "extends Node2D\n").unwrap();

        let mut editor = ScriptEditor::new();
        editor.open(&first.to_string_lossy()).unwrap();
        editor.set_active_caret(0, 4).unwrap();
        editor.open(&second.to_string_lossy()).unwrap();
        assert_eq!(editor.active_caret(), Some((0, 0)));
        assert_eq!(editor.tab_count(), 2);

        assert!(editor.select_path(&first.to_string_lossy()));
        assert_eq!(editor.active_caret(), Some((0, 4)));
        assert_eq!(editor.active_text().unwrap(), "extends Node\n");

        assert!(editor.select(1));
        editor.insert_at_caret("var x := 1\n").unwrap();
        assert_eq!(
            editor.active_text().unwrap(),
            "var x := 1\nextends Node2D\n"
        );
        assert!(editor.select_path(&first.to_string_lossy()));
        assert_eq!(editor.active_text().unwrap(), "extends Node\n");

        assert!(editor.close(0));
        assert_eq!(editor.tab_count(), 1);
        assert_eq!(
            editor.active_text().unwrap(),
            "var x := 1\nextends Node2D\n"
        );
        assert!(editor.close_active());
        assert!(editor.active_tab().is_none());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn syntax_errors_are_reported_at_their_source_position() {
        let diagnostics = validate_source("extends Node\nfunc _ready(:\n\tpass\n");
        assert!(!diagnostics.is_empty());
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.line == 2));
        assert!(diagnostics.iter().all(|diagnostic| diagnostic.column >= 1));
    }
}
