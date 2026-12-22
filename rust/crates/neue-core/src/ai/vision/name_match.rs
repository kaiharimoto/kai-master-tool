//! `core/ai/vision/NameMatch.kt`: a card name as read, matched to the card it means: each known name scored by the edit
//! distance of the two normalised, a prefix counting as nearly whole.
//!
//! Parity lanes: `ai-playbook`, `duel-names`.

use crate::ai::{count, text_of, units};
use crate::kotlin;

/// `NameMatch.Scored`.
#[derive(Debug, Clone, PartialEq)]
pub struct Scored {
    /// The card's name.
    pub name: String,
    /// How well it was read, 0 to 1.
    pub score: f64,
}

/// `NameMatch.SURE`: a match this sure is taken without asking.
pub const SURE: f64 = 0.86;

/// `NameMatch.normal(s)`: lower case, punctuation as spaces, runs of space as one.
#[must_use]
pub fn normal(s: &str) -> String {
    let mut out: Vec<u16> = Vec::new();
    let mut space = false;
    for unit in units(&kotlin::lowercase(s)) {
        if kotlin::is_letter_or_digit(unit) {
            out.push(unit);
            space = false;
        } else if !space && !out.is_empty() {
            out.push(u16::from(b' '));
            space = true;
        }
    }
    kotlin::trim(&text_of(&out)).to_string()
}

/// `NameMatch.distance(a, b)`: the edit distance, in UTF-16 units.
#[must_use]
pub fn distance(a: &str, b: &str) -> usize {
    distance_units(&units(a), &units(b))
}

fn distance_units(a: &[u16], b: &[u16]) -> usize {
    if a == b {
        return 0;
    }
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            let cost = usize::from(x != y);
            cur.push((cur[j] + 1).min(prev[j + 1] + 1).min(prev[j] + cost));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// `NameMatch.score(read, name)`: how well `read` names `name`, 0 to 1.
#[must_use]
pub fn score(read: &str, name: &str) -> f64 {
    let (r_text, n_text) = (normal(read), normal(name));
    let (r, n) = (units(&r_text), units(&n_text));
    if r.is_empty() || n.is_empty() {
        return 0.0;
    }
    if r == n {
        return 1.0;
    }
    // Cut short on the screen: the start of the name, whole words.
    if r.len() >= 6 && n.starts_with(&r) {
        return 0.9 * (0.6 + 0.4 * count(r.len()) / count(n.len()));
    }
    let whole = 1.0 - count(distance_units(&r, &n)) / count(r.len().max(n.len()));
    let head = if r.len() < n.len() { 1.0 - count(distance_units(&r, &n[..r.len()])) / count(r.len()) } else { 0.0 };
    whole.max(head * 0.85 * (0.6 + 0.4 * count(r.len()) / count(n.len())))
}

/// `NameMatch.best(read, names, limit)`: the best of `names` for `read`, most likely first, at most `limit`.
#[must_use]
pub fn best(read: &str, names: &[String], limit: usize) -> Vec<Scored> {
    let r = units(&normal(read));
    let Some(first) = r.first().copied() else { return Vec::new() };
    let mut out: Vec<Scored> = names
        .iter()
        // A name far longer or shorter, or sharing no first letter with any word, is no match.
        .filter(|name| {
            let n = units(&normal(name));
            n.first().is_some_and(|c| *c == first || n.split(|u| *u == 32).any(|w| w.first() == Some(&first)))
                && n.len() <= r.len() * 4 + 8
        })
        .map(|name| Scored { name: name.clone(), score: score(read, name) })
        .filter(|s| s.score > 0.35)
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(limit);
    out
}
