//! `core/ai/lab/LabVerify.kt`: the app's own check of a book before a run ends: what it still lacks against the deck, the
//! field and the intensity.
//!
//! Parity lane: `lab-book`.

use super::guide_measures::{self, Deck};
use super::joined;
use crate::ai::distinct;
use crate::ai::report::book::guide_book::{Block, Chapter, GuideBook};
use crate::kotlin;

/// `LabVerify.checklist(book, deck, field, intensity)`: none when nothing is missing.
#[must_use]
pub fn checklist(book: &GuideBook, deck: &Deck, field: &[String], intensity: &str) -> Option<String> {
    // The names whose lower case is not among `has`, each once.
    let without = |names: Vec<&String>, has: &[String]| -> Vec<String> {
        distinct(names.into_iter().cloned()).into_iter().filter(|n| !has.contains(&kotlin::lowercase(n))).collect()
    };
    let lack = |list: &[String], what: &str| (!list.is_empty()).then(|| format!("{what}: {}.", joined(list)));

    let planned: Vec<String> = book.chapters.iter().filter(|c| !c.written()).map(|c| c.title.clone()).collect();
    let written = book.chapters.len() - planned.len();
    let target = guide_measures::target(intensity);
    let short = i32::try_from(written).is_ok_and(|w| w < target);

    let in_roles: Vec<String> = book.roles.iter().flat_map(|r| &r.cards).map(|c| kotlin::lowercase(&c.card)).collect();
    let no_role = without(deck.main.iter().collect(), &in_roles);
    let roles = if book.roles.is_empty() {
        Some("No roles yet: set_front with every Main Deck card in one role.".to_string())
    } else {
        lack(&no_role, "In the Main Deck but in no role")
    };

    let named: Vec<String> = book.cards().iter().map(|c| kotlin::lowercase(c)).collect();
    let unnamed = without(deck.main.iter().chain(&deck.extra).chain(&deck.side).collect(), &named);

    let mut bare: Vec<String> = Vec::new();
    let mut sided: Vec<String> = Vec::new();
    for block in book.chapters.iter().flat_map(Chapter::blocks) {
        match block {
            Block::Line(b) if b.line.steps.iter().all(|s| s.stopped_by.is_empty()) => bare.push(b.line.name.clone()),
            Block::Ledger(b) => sided.push(kotlin::lowercase(&b.side.matchup)),
            _ => {}
        }
    }
    let open: Vec<String> =
        field.iter().filter(|f| !kotlin::is_blank(f) && !sided.contains(&kotlin::lowercase(f))).cloned().collect();

    let lacks: Vec<String> = [
        lack(&planned, "Planned and not written"),
        short.then(|| format!("{written} chapters written; this intensity asks for {target}.")),
        roles,
        lack(&unnamed, "Never named in the book"),
        lack(&bare, "Lines with no step that says what stops it"),
        lack(&open, "Decks of the field with no siding ledger"),
    ]
    .into_iter()
    .flatten()
    .map(|l| format!("- {l}"))
    .collect();
    (!lacks.is_empty()).then(|| {
        format!(
            "Before you finish, the app checked the book against the deck and the field. What it still lacks:\n{}\nWrite what you can of it now, within this run; then say what is written and what is left.",
            lacks.join("\n")
        )
    })
}
