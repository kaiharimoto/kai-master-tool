//! `core/ai/lab/LabFacts.kt`: the deck's numbers worked out by the app before a word is written.
//!
//! Parity lane: `harness-lab`.

use crate::ai::report::book::guide_facts::{odds, percent};
use crate::kotlin;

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
