//! `core/ai/report/book/BookKinds.kt`: the field after each step of a line, drawn as the reader plays it.
//!
//! Parity lane: `guide-ink`.

use super::guide_book::{Block, GuideBook};
use crate::ai::report::reader_guide::Line;
use crate::kotlin;

/// `FrameState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameState {
    /// What is face up.
    pub up: Vec<String>,
    /// What is set.
    pub down: Vec<String>,
    /// What resolves.
    pub active: Vec<String>,
    /// What changed.
    pub changed: Vec<String>,
}

/// The cards of `held` that `end` keeps, then the rest of `end`; all of them before the last step.
fn shown(held: &[String], end: &[String], last: bool) -> Vec<String> {
    if !last || end.is_empty() {
        return held.to_vec();
    }
    let kept = held.iter().filter(|c| end.contains(c));
    kept.chain(end.iter().filter(|c| !held.contains(c))).cloned().collect()
}

/// `frameStates(line, kind)`: `kind` is M, S or T, or none for a card not known.
#[must_use]
pub fn frame_states(line: &Line, kind: &dyn Fn(&str) -> Option<char>) -> Vec<FrameState> {
    let (mut up, mut down): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut before: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (i, s) in line.steps.iter().enumerate() {
        let mut active = Vec::new();
        if matches!(kind(&s.card), Some('T' | 'S')) {
            if let Some(at) = down.iter().position(|c| *c == s.card) {
                down.remove(at);
                active.push(s.card.clone());
            } else {
                down.push(s.card.clone());
            }
        } else if !kotlin::is_blank(&s.card) && !up.contains(&s.card) {
            up.push(s.card.clone());
        }
        let last = i + 1 == line.steps.len();
        let (show_up, show_down) = (shown(&up, &line.end_board, last), shown(&down, &line.end_set, last));
        let mut now: Vec<String> = Vec::new();
        for card in show_up.iter().chain(&show_down) {
            if !now.contains(card) {
                now.push(card.clone());
            }
        }
        let mut changed: Vec<String> = now.iter().filter(|c| !before.contains(c)).cloned().collect();
        if changed.is_empty() {
            changed.push(s.card.clone());
        }
        before = now;
        if last {
            active.clear();
        }
        out.push(FrameState { up: show_up, down: show_down, active, changed });
    }
    out
}

/// `guessKind(book)`: without the card pool, a card some line sets, or one in a role named for traps, is a trap; the rest
/// monsters.
#[must_use]
pub fn guess_kind(book: &GuideBook, name: &str) -> char {
    let set = book.blocks().any(|b| matches!(b, Block::Line(b) if b.line.end_set.iter().any(|c| c == name)));
    let trap = book
        .roles
        .iter()
        .any(|r| kotlin::contains_ignore_case(&r.name, "trap") && r.cards.iter().any(|c| c.card == name));
    if set || trap || name.contains("Welcome") { 'T' } else { 'M' }
}
