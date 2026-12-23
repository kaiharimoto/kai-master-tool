//! `core/duel/mapper/compare/CompareWords.kt`: a comparison of two decks in words, for the page, Ai and the notes.
//!
//! Parity lane: `mapper-files`.

use super::paired::{self, Paired, Verdict};
use super::version_compare::{Check, Comparison};
use crate::duel::effects::goldfish::words::{count, pct};
use crate::kotlin;

/// `CompareWords.interval(i)`.
#[must_use]
pub fn interval(i: (f64, f64)) -> String {
    format!("{} to {}", paired::points(i.0), paired::points(i.1))
}

/// `CompareWords.headline(c, ask, change)`.
#[must_use]
pub fn headline(c: &Comparison, ask: &str, change: &str) -> String {
    let p = &c.paired;
    if p.hands() == 0 {
        return "No hands compared.".to_string();
    }
    format!(
        "With {change}, {} of hands reach {ask}, against {} as it is: {} points (95 %: {}), on {} hands dealt the same.",
        pct(p.b()),
        pct(p.a()),
        paired::points(p.difference()),
        interval(p.interval()),
        count(p.hands())
    )
}

/// `CompareWords.verdict(p, change)`.
#[must_use]
pub fn verdict(p: &Paired, change: &str) -> String {
    match p.verdict() {
        Verdict::Nothing => "No hands compared.".to_string(),
        Verdict::BBetter => {
            let mut letters = change.chars();
            let first = letters.next().map(|c| kotlin::uppercase(&c.to_string())).unwrap_or_default();
            format!("{first}{} is better: the interval is above zero.", letters.as_str())
        }
        Verdict::ABetter => "The deck as it is is better: the interval is below zero.".to_string(),
        Verdict::Alike => "Within a point either way: alike, as far as this ask can tell.".to_string(),
        Verdict::Unsure => "Not settled: the interval still holds zero, so more hands would say.".to_string(),
    }
}

/// `CompareWords.changed(p, change)`: the hands whose answer the change moved.
#[must_use]
pub fn changed(p: &Paired, change: &str) -> String {
    if p.discordant() == 0 {
        return "No hand changed its answer.".to_string();
    }
    format!(
        "{} hands changed: {} won with {change}, {} lost (a split this uneven by chance: p = {}).",
        count(p.discordant()),
        count(p.only_b),
        count(p.only_a),
        p_value(p.p_value())
    )
}

/// `CompareWords.undecided(p)`: the hands no answer was found for, counted both ways.
#[must_use]
pub fn undecided(p: &Paired) -> Option<String> {
    if p.undecided_a.wrapping_add(p.undecided_b) == 0 {
        return None;
    }
    let (lo, hi) = p.bounds();
    Some(format!(
        "{} hands as it is and {} with the change ran out of room undecided; counted both ways, the difference is between {} and {} points.",
        count(p.undecided_a),
        count(p.undecided_b),
        paired::points(lo),
        paired::points(hi)
    ))
}

/// `CompareWords.refused(g, name)`: why nothing was compared, naming the cards to write.
#[must_use]
pub fn refused(g: &Check, name: &dyn Fn(i32) -> String) -> String {
    if g.diff.is_empty() {
        return "The two versions hold the same cards: there is nothing to compare.".to_string();
    }
    let cards: Vec<String> = g.unwritten.iter().map(|c| name(*c)).collect();
    let (has, it, these) = if cards.len() == 1 { ("has", "it", "it") } else { ("have", "them", "these") };
    format!(
        "Not compared: {} {has} no written effect the engine trusts, yet something in the deck could pick {it} — the comparison would count {it} as doing nothing. Write {these} first.",
        cards.join(", ")
    )
}

/// `CompareWords.all(c, ask, change, name)`.
#[must_use]
pub fn all(c: &Comparison, ask: &str, change: &str, name: &dyn Fn(i32) -> String) -> Vec<String> {
    if let Some(guard) = c.guard.as_ref().filter(|g| !g.ok()) {
        return vec![refused(guard, name)];
    }
    let mut out = vec![headline(c, ask, change), verdict(&c.paired, change), changed(&c.paired, change)];
    out.extend(undecided(&c.paired));
    out.extend(c.guard.iter().flat_map(|g| g.questions.iter().cloned()));
    if c.stopped {
        out.push("Stopped before it settled; the counts so far are shown.".to_string());
    }
    out
}

/// `CompareWords.pValue(p)`: a chance as a person reads it.
#[must_use]
pub fn p_value(p: f64) -> String {
    if p < 0.001 {
        "< 0.001".to_string()
    } else if p >= 0.995 {
        "1".to_string()
    } else {
        kotlin::double_to_string((p * 1000.0).round_ties_even() / 1000.0)
    }
}
