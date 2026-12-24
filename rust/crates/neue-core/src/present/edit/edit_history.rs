//! `core/present/edit/EditHistory.kt`: undo and redo over whole values. An entry is the value before an edit and the
//! edit's words; a run of edits sharing a key, one drag or one stretch of typing, is one entry.
//!
//! Parity lane: `present-edits`.

use std::collections::VecDeque;

#[derive(Debug, Clone)]
struct Entry<T> {
    before: T,
    label: String,
    key: Option<String>,
}

/// `EditHistory`.
#[derive(Debug, Clone)]
pub struct EditHistory<T> {
    limit: usize,
    undos: VecDeque<Entry<T>>,
    redos: Vec<Entry<T>>,
}

impl<T> Default for EditHistory<T> {
    fn default() -> Self {
        Self::new(200)
    }
}

impl<T> EditHistory<T> {
    /// `EditHistory(limit)`: how many edits are kept.
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self { limit, undos: VecDeque::new(), redos: Vec::new() }
    }

    /// `canUndo`.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undos.is_empty()
    }

    /// `canRedo`.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redos.is_empty()
    }

    /// `undoLabel`: the words of the edit Undo would take back.
    #[must_use]
    pub fn undo_label(&self) -> Option<&str> {
        self.undos.back().map(|e| e.label.as_str())
    }

    /// `redoLabel`.
    #[must_use]
    pub fn redo_label(&self) -> Option<&str> {
        self.redos.last().map(|e| e.label.as_str())
    }

    /// What Undo would put back, and what Redo would; the rewrite's own, for whoever undoes only what is theirs.
    #[must_use]
    pub fn beside(&self) -> (Option<&T>, Option<&T>) {
        (self.undos.back().map(|e| &e.before), self.redos.last().map(|e| &e.before))
    }

    /// `push(before, label, coalesce)`: `before` is about to become something else.
    pub fn push(&mut self, before: T, label: &str, coalesce: Option<&str>) {
        self.redos.clear();
        if coalesce.is_some() && self.undos.back().is_some_and(|last| last.key.as_deref() == coalesce) {
            return;
        }
        self.undos.push_back(Entry { before, label: label.to_string(), key: coalesce.map(String::from) });
        while self.undos.len() > self.limit {
            self.undos.pop_front();
        }
    }

    /// `seal()`: ends a run, so the next edit with its key is an entry of its own.
    pub fn seal(&mut self) {
        if let Some(last) = self.undos.back_mut() {
            last.key = None;
        }
    }

    /// `undo(current)`: the value before the last edit, `current` kept for Redo.
    pub fn undo(&mut self, current: T) -> Option<T> {
        let e = self.undos.pop_back()?;
        self.redos.push(Entry { before: current, label: e.label, key: None });
        Some(e.before)
    }

    /// `redo(current)`.
    pub fn redo(&mut self, current: T) -> Option<T> {
        let e = self.redos.pop()?;
        self.undos.push_back(Entry { before: current, label: e.label, key: None });
        Some(e.before)
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.undos.clear();
        self.redos.clear();
    }
}
