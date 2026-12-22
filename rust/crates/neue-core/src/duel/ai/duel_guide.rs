//! `core/duel/ai/DuelGuide.kt`, borrowed: only the playbook's block in a cue, which Sleep's probes ask as the table does.
//! The guide's and the combos' blocks are the table's own slice.
//!
//! Parity lane: `ai-sleep`.

use crate::ai::playbook::playbook::Playbook;
use crate::ai::playbook::playbook_search::{self, ByState, Position};
use crate::kotlin;

/// `DuelGuide.PLAYBOOK_BUDGET`: the playbook's room in each cue.
pub const PLAYBOOK_BUDGET: i32 = 6_000;

/// `DuelGuide.playbook(book, at, budget, by)`: the playbook's entries for a position, empty when it holds nothing for it.
#[must_use]
pub fn playbook(book: &Playbook, at: &Position, budget: i32, by: Option<&ByState<'_>>) -> String {
    let (text, left) = playbook_search::relevant(book, at, budget, by);
    if kotlin::is_blank(&text) {
        return String::new();
    }
    let more =
        if left > 0 { format!("\n({left} more entries: playbook_search, playbook_read.)") } else { String::new() };
    format!(
        "Your playbook for this position (the entries the cards in play touch, a line the hand can start first):\n{text}{more}"
    )
}
