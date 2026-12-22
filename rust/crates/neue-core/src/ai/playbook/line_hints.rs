//! `core/ai/playbook/LineHints.kt`: a playbook's lines as the search reads them, each line's needs and its steps' cards
//! by passcode, sure only when a run proved it as it stands.
//!
//! Parity lane: `ai-playbook`.

use crate::duel::search::playbook_order::LineHint;
use crate::kotlin;

use super::playbook::{Kind, Play, Playbook};

/// `LineHints.of(book, byName, canonical, checkedOnly)`: `book`'s lines. One is left out when a card it needs is no card
/// `by_name` knows or none of its steps' cards is; a step whose card is no card is skipped.
#[must_use]
pub fn of(
    book: &Playbook,
    by_name: &dyn Fn(&str) -> Option<i32>,
    canonical: &dyn Fn(i32) -> i32,
    checked_only: bool,
) -> Vec<LineHint> {
    let one = |p: &Play| {
        let needs: Option<Vec<i32>> = p
            .needs
            .iter()
            .map(|n| kotlin::trim(n))
            .filter(|n| !n.is_empty())
            .map(|n| by_name(n).map(canonical))
            .collect();
        let needs = needs.filter(|n| !n.is_empty())?;
        let cards: Vec<i32> = p
            .steps
            .iter()
            .map(|s| kotlin::trim(&s.card))
            .filter(|c| !c.is_empty())
            .filter_map(|c| by_name(c).map(canonical))
            .collect();
        (!cards.is_empty()).then(|| LineHint { needs, cards, sure: p.checked() })
    };
    book.entries.iter().filter(|p| p.kind == Kind::Line && (!checked_only || p.checked())).filter_map(one).collect()
}
