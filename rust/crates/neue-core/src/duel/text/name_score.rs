//! `core/duel/text/DuelCommand.kt`'s `NameScore`: how well a typed fragment names a card: exact beats a prefix beats
//! word prefixes beats initials beats a substring.
//!
//! Parity lane: `duel-command`.

use super::{letter_or_digit, spaced};
use crate::kotlin;

/// `NameScore.of(query, name)`.
#[must_use]
pub fn of(query: &str, name: &str) -> i32 {
    let q = norm(query);
    let n = norm(name);
    if q.is_empty() || n.is_empty() {
        return 0;
    }
    if q == n {
        return 100;
    }
    if n.starts_with(&q) {
        return 80;
    }
    let qw = words(query);
    let nw = words(name);
    if !qw.is_empty() && word_prefixes(&qw, &nw) {
        return 70;
    }
    let initials: String = nw.iter().filter_map(|w| w.chars().next()).collect();
    let typed = kotlin::length(&q);
    if typed >= 2 && initials.starts_with(&q) {
        return 60;
    }
    if n.contains(&q) && typed >= 3 {
        return 50;
    }
    0
}

/// Every typed word is the start of a name word, in order.
fn word_prefixes(q: &[String], n: &[String]) -> bool {
    let mut names = n.iter();
    q.iter().all(|w| names.any(|x| x.starts_with(w.as_str())))
}

fn norm(s: &str) -> String {
    kotlin::lowercase(s).chars().filter(|c| letter_or_digit(*c)).collect()
}

fn words(s: &str) -> Vec<String> {
    spaced(&kotlin::lowercase(s).replace(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit(), " "))
}
