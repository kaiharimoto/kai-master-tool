//! `core/ai/lab/LabFacts.kt`: the deck's numbers worked out by the app before a word is written.
//!
//! `GuideFacts.odds` and `GuideFacts.percent` are the guide's (R6.2), borrowed here as `odds` and `percent`.
//!
//! Parity lane: `harness-lab`.

use crate::hand::binomial;
use crate::kotlin;

/// `GuideFacts.odds(cards, deck, hand)`.
fn odds(copies: i32, deck: i32, hand: i32) -> f64 {
    if deck <= 0 || copies <= 0 {
        0.0
    } else if hand >= deck {
        1.0
    } else {
        1.0 - binomial(deck - copies, hand) / binomial(deck, hand)
    }
}

/// `GuideFacts.percent(p)`.
fn percent(p: f64) -> String {
    format!("{}%", crate::layout::double_to_int((p * 100.0).round_ties_even()))
}

/// `LabFacts.lines(main)`: for each card, the most copies first, the chance to hold at least one in five cards and in six.
#[must_use]
pub fn lines(main: &[String]) -> String {
    if main.is_empty() {
        return String::new();
    }
    let size = i32::try_from(main.len()).unwrap_or(i32::MAX);
    let mut counts: Vec<(&str, i32)> = Vec::new();
    for card in main {
        match counts.iter_mut().find(|(c, _)| c == card) {
            Some(entry) => entry.1 += 1,
            None => counts.push((card, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| kotlin::compare(a.0, b.0)));
    let mut out = vec![format!(
        "The deck's numbers, worked out by the app (a {size}-card Main Deck; quote these, they are computed):"
    )];
    out.extend(counts.iter().map(|(card, k)| {
        let (five, six) = (percent(odds(*k, size, 5)), percent(odds(*k, size, 6)));
        format!("- {card} \u{d7}{k}: at least one in five cards {five}, in six {six}.")
    }));
    kotlin::trim(&out.join("\n")).to_string()
}
