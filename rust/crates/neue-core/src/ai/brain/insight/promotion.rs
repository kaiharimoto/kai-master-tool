//! `core/ai/brain/insight/Promotion.kt`: a hypothesis the person's own later games supported made a principle of the
//! deck's playbook, by the person's click; its state is measured by a record of the experiment's own counts.
//!
//! Parity lane: `ai-insight`.

use crate::ai::brain::brain_checks::BrainCheck;
use crate::ai::brain::brain_items::BrainState;
use crate::ai::playbook::playbook::{Kind, Play, Source, line_print};
use crate::ai::playbook::playbook_edits::Draft;
use crate::kotlin;

use super::hypotheses::{Hypothesis, SUPPORTED};

/// `Promotion.KIND`: a ledger-rate experiment on the person's own games.
pub const KIND: &str = "insight";

/// `Promotion.refusal(h)`: why it cannot be made an entry, or none.
#[must_use]
pub fn refusal(h: &Hypothesis) -> Option<String> {
    if !kotlin::is_blank(&h.promoted) {
        Some(format!("already in the playbook as {}", h.promoted))
    } else if h.status != SUPPORTED {
        Some(format!("only a hypothesis your later games supported becomes an entry; {} is {}", h.id, h.status))
    } else if h.with_games < h.need || h.without_games < h.need {
        Some(format!("its games are short of the {} a side it fixed", h.need))
    } else {
        None
    }
}

/// `Promotion.ref(h)`: the source an entry made of it carries, what a twin is known by.
#[must_use]
pub fn source_ref(h: &Hypothesis) -> String {
    format!("hypothesis {}", h.id)
}

/// `Promotion.draft(h, card)`: the principle it says, about a card by its printed name.
#[must_use]
pub fn draft(h: &Hypothesis, card: &str) -> Draft {
    let note = format!("{} of your games logged after it was registered", h.with_games.wrapping_add(h.without_games));
    Draft {
        kind: Some(Kind::Principle),
        title: Some(format!("Games with {card} in the opening hand went worse")),
        body: Some(format!("{}\n{}.", kotlin::trim(&h.statement), counts(h, card))),
        cards: Some(vec![card.to_string()]),
        sources: Some(vec![Source { ref_: source_ref(h), note }]),
        ..Draft::default()
    }
}

/// `Promotion.record(play, h, now)`: the record that makes the entry measured, on its words as written.
#[must_use]
pub fn record(play: &Play, h: &Hypothesis, now: i64) -> BrainCheck {
    let card = play.cards.first().map_or("", String::as_str);
    BrainCheck {
        item: format!("p:{}", play.id),
        kind: KIND.to_string(),
        print: line_print(play),
        deck: String::new(),
        state: BrainState::Measured.word().to_string(),
        why: format!("{} (p {} under its {})", counts(h, card), fmt(h.p.unwrap_or(1.0)), fmt(h.alpha)),
        at: now,
        seed: None,
        followed: None,
        decided: None,
        library: String::new(),
        cards: Vec::new(),
    }
}

fn counts(h: &Hypothesis, card: &str) -> String {
    format!(
        "With {card}: lost {} of {}; without: {} of {}, on your games logged after the hypothesis was registered",
        h.with_lost, h.with_games, h.without_lost, h.without_games
    )
}

fn fmt(x: f64) -> String {
    kotlin::double_to_string((x * 10_000.0).round_ties_even() / 10_000.0)
}
