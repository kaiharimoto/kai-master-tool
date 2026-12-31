//! `core/duel/ai/DuelGuide.kt`: what Ai is handed of a deck's guide, its combos and its playbook at the table, each cut
//! to a budget ([`block`], [`playbook`]).
//!
//! Parity lanes: `ai-sleep`, `duel-brief`.

use crate::ai::playbook::playbook::Playbook;
use crate::ai::playbook::playbook_search::{self, ByState, Position};
use crate::ai::web::one_line;
use crate::duel::ai::combos::Combo;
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

/// `GUIDE_BUDGET`: the characters of a guide handed over.
pub const GUIDE_BUDGET: usize = 16_000;
/// `ENTRY_CAP`: the most of one entry.
pub const ENTRY_CAP: usize = 1_500;
/// `COMBO_BUDGET`: the characters of the combos handed over.
pub const COMBO_BUDGET: usize = 4_000;
/// `COMBO_CAP`: the most of one combo.
pub const COMBO_CAP: usize = 600;

/// `block(deckName, guide, combos, theirs, guideBudget, comboBudget)`: a deck's guide and combos, as many as fit, and how
/// many were left out.
#[must_use]
pub fn block(
    deck_name: &str,
    guide: &str,
    combos: &[Combo],
    theirs: bool,
    guide_budget: usize,
    combo_budget: usize,
) -> String {
    let entries = entries(guide);
    let deck = format!(
        "\u{201c}{}\u{201d}",
        if kotlin::is_blank(deck_name) { "this deck".to_string() } else { one_line::joined(deck_name) }
    );
    let mut out: Vec<String> = Vec::new();
    if !entries.is_empty() {
        out.push(if theirs {
            format!("Their deck's guide, {deck} (you read the table with full knowledge; a mark in brackets says whether a number still holds):")
        } else {
            format!("Your guide to how {deck} plays, at the table (a mark in brackets says whether a number still holds):")
        });
        let said: Vec<String> = entries.iter().map(|e| cut(e, ENTRY_CAP)).collect();
        let kept = fit(&said, guide_budget);
        out.extend(kept.iter().map(|e| format!("- {e}")));
        let left = said.len() - kept.len();
        if left > 0 {
            let noun = if left == 1 { "entry" } else { "entries" };
            out.push(format!("(and {left} more {noun} of the guide, left out for room)"));
        }
    }
    if !combos.is_empty() {
        if !entries.is_empty() {
            out.push(String::new());
        }
        out.push(if theirs {
            "Their deck's combos:".to_string()
        } else {
            format!("Your combos for {deck} (duel_combo run plays one by its id):")
        });
        let said: Vec<String> = combos
            .iter()
            .map(|c| {
                let needs = c.needs.join(", ");
                let needs = if kotlin::is_blank(&needs) { "nothing" } else { &needs };
                cut(&format!("{} (id {}; needs {needs}): {}", c.name, c.id, c.steps.join("; ")), COMBO_CAP)
            })
            .collect();
        let kept = fit(&said, combo_budget);
        out.extend(kept.iter().map(|c| format!("- {c}")));
        let left = said.len() - kept.len();
        if left > 0 {
            out.push(format!("(and {left} more; duel_combo list names them all)"));
        }
    }
    kotlin::trim_end(&out.join("\n")).to_string()
}

/// `entries(guide)`: a guide's entries, each on one line; words before the first dash are an entry too.
#[must_use]
pub fn entries(guide: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in kotlin::lines(guide) {
        if let Some(entry) = line.strip_prefix("- ") {
            out.push(kotlin::trim(entry).to_string());
        } else if !kotlin::is_blank(line) {
            match out.last_mut() {
                None => out.push(kotlin::trim(line).to_string()),
                Some(last) => {
                    last.push(' ');
                    last.push_str(kotlin::trim(line));
                }
            }
        }
    }
    out.retain(|e| !kotlin::is_blank(e));
    out
}

/// The items that fit, the first always.
fn fit(items: &[String], budget: usize) -> &[String] {
    let mut used = 0;
    for (i, item) in items.iter().enumerate() {
        let size = kotlin::length(item) + 3;
        if i > 0 && used + size > budget {
            return &items[..i];
        }
        used += size;
    }
    items
}

/// `cut(text, cap)`: `text` ended at a word within `cap`, with an ellipsis where it was cut.
#[must_use]
pub fn cut(text: &str, cap: usize) -> String {
    let t = kotlin::trim(text);
    if kotlin::length(t) <= cap {
        return t.to_string();
    }
    let head = crate::ai::take(t, cap - 1);
    let space = head.rfind(' ').map(|i| (i, kotlin::length(&head[..i])));
    let head = match space {
        Some((i, at)) if at > cap / 2 => &head[..i],
        _ => head.as_str(),
    };
    format!("{}\u{2026}", head.trim_end_matches([',', ';', ':', ' ']))
}
