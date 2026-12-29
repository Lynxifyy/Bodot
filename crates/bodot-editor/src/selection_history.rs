//! Inspected-object back/forward history.
//!
//! Upstream reference: `editor/editor_node.cpp` (`EditorHistory`) and
//! `editor/editor_data.cpp` (`EditorSelectionHistory`). Godot stores the
//! objects that were inspected in the editor and keeps a cursor so the
//! inspector can move back and forward without re-running selection logic.
//! Bodot keeps only the object IDs; resolving them to live `ObjectHandle`s is
//! the caller's job, so a deleted object remains a navigable history entry.

/// Back/forward history for the inspector object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSelectionHistory {
    entries: Vec<u64>,
    cursor: usize,
    capacity: usize,
}

impl Default for EditorSelectionHistory {
    fn default() -> Self {
        Self::with_capacity(100)
    }
}

impl EditorSelectionHistory {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::new(),
            cursor: 0,
            capacity: capacity.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Objects in navigation order.
    pub fn entries(&self) -> &[u64] {
        &self.entries
    }

    pub fn current(&self) -> Option<u64> {
        self.entries.get(self.cursor).copied()
    }

    pub fn can_go_back(&self) -> bool {
        self.cursor > 0 && !self.entries.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    /// Records a newly inspected object. Inspecting the current object is a
    /// no-op instead of pushing a duplicate, matching Godot's history.
    pub fn visit(&mut self, id: u64) -> bool {
        if self.current() == Some(id) {
            return false;
        }
        if !self.entries.is_empty() {
            self.entries.truncate(self.cursor + 1);
        }
        self.entries.push(id);
        if self.entries.len() > self.capacity {
            self.entries.remove(0);
        }
        self.cursor = self.entries.len() - 1;
        true
    }

    pub fn back(&mut self) -> Option<u64> {
        if !self.can_go_back() {
            return None;
        }
        self.cursor -= 1;
        self.current()
    }

    pub fn forward(&mut self) -> Option<u64> {
        if !self.can_go_forward() {
            return None;
        }
        self.cursor += 1;
        self.current()
    }

    /// Drops dead IDs while preserving the cursor on the nearest surviving
    /// entry. Returns true when the history changed.
    pub fn retain_alive(&mut self, mut is_alive: impl FnMut(u64) -> bool) -> bool {
        let before = self.entries.clone();
        let current = self.current();
        self.entries.retain(|id| is_alive(*id));
        if self.entries == before {
            return false;
        }
        self.cursor = current
            .and_then(|id| self.entries.iter().position(|entry| *entry == id))
            .unwrap_or_else(|| self.cursor.min(self.entries.len().saturating_sub(1)));
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_follow_visit_order() {
        let mut history = EditorSelectionHistory::default();
        assert!(history.visit(10));
        assert!(history.visit(20));
        assert!(history.visit(30));
        assert_eq!(history.current(), Some(30));
        assert_eq!(history.back(), Some(20));
        assert_eq!(history.back(), Some(10));
        assert_eq!(history.back(), None);
        assert_eq!(history.forward(), Some(20));
        assert_eq!(history.forward(), Some(30));
        assert_eq!(history.forward(), None);
    }

    #[test]
    fn visiting_after_back_truncates_forward_entries() {
        let mut history = EditorSelectionHistory::default();
        history.visit(1);
        history.visit(2);
        history.visit(3);
        history.back();
        assert!(history.visit(4));
        assert_eq!(history.entries(), &[1, 2, 4]);
        assert_eq!(history.current(), Some(4));
        assert!(!history.can_go_forward());
        assert!(!history.visit(4));
    }

    #[test]
    fn capacity_and_dead_entries_keep_the_cursor_valid() {
        let mut history = EditorSelectionHistory::with_capacity(3);
        history.visit(1);
        history.visit(2);
        history.visit(3);
        history.visit(4);
        assert_eq!(history.entries(), &[2, 3, 4]);
        history.back();
        assert_eq!(history.current(), Some(3));
        assert!(history.retain_alive(|id| id != 3));
        assert_eq!(history.entries(), &[2, 4]);
        assert_eq!(history.current(), Some(4));
        assert!(!history.retain_alive(|_| true));
    }
}
