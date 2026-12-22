//! `core/shootout/store/PlanPrint.kt`: a siding plan's fingerprint, the cards out and in by canonical passcode.

use crate::kotlin;
use crate::model::card::CardId;
use crate::siding::deck_siding::SidePlan;

/// `of(plan, canonical)`: `-1x2 +5`, sorted, the note no part of it; `=` for a plan that changes nothing.
pub fn of(plan: &SidePlan, canonical: impl Fn(CardId) -> CardId) -> String {
    let counted = |ids: &[CardId]| {
        let mut out = std::collections::BTreeMap::new();
        for id in ids {
            *out.entry(canonical(*id).0).or_insert(0_i32) += 1;
        }
        out
    };
    let words = |sign: char, cards: std::collections::BTreeMap<i32, i32>| {
        cards.into_iter().map(move |(id, n)| if n > 1 { format!("{sign}{id}x{n}") } else { format!("{sign}{id}") })
    };
    let all: Vec<String> = words('-', counted(&plan.out)).chain(words('+', counted(&plan.into))).collect();
    if all.is_empty() { "=".to_string() } else { all.join(" ") }
}

/// `delta(print)`: what a print does to a main deck, card by card, copies out negative; a token that will not read is
/// passed over.
#[must_use]
pub fn delta(print: &str) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = Vec::new();
    for token in print.split(' ') {
        let (sign, body) = match (token.strip_prefix('-'), token.strip_prefix('+')) {
            (Some(body), _) => (-1, body),
            (_, Some(body)) => (1, body),
            _ => continue,
        };
        let (id, n) = match body.split_once('x') {
            Some((id, n)) => (kotlin::to_int_or_null(id), kotlin::to_int_or_null(n)),
            None => (kotlin::to_int_or_null(body), Some(1)),
        };
        let (Some(id), Some(n)) = (id, n) else { continue };
        let moved = i32::wrapping_mul(sign, n);
        match out.iter_mut().find(|(card, _)| *card == id) {
            Some((_, copies)) => *copies = copies.wrapping_add(moved),
            None => out.push((id, moved)),
        }
    }
    out
}
