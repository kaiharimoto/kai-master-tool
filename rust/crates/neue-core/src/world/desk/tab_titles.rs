//! `core/world/desk/TabTitles.kt`: a tab's title in the room its strip has, the words that tell it from its neighbours
//! first.
//!
//! Parity lane: `world-tabs`.

use crate::ai::{take, units};
use crate::kotlin;

/// `TabTitles.FLOOR`: the fewest characters a cut title keeps.
pub const FLOOR: usize = 12;

/// `TabTitles.STOP`: words that carry no difference between two titles.
pub const STOP: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "for", "and", "or", "by", "with", "from", "at", "as", "into", "what",
    "which", "each", "every", "is", "are", "was", "how", "its", "it", "this", "that",
];

const JOINS: &[&str] = &["\u{2014}", "\u{2013}", "-", "\u{b7}", ":", "|", "/"];
const QUOTES: [char; 6] = ['"', '\u{201c}', '\u{201d}', '\'', '\u{2018}', '\u{2019}'];

/// Runs of regex's `\s` as one space.
fn spaced(title: &str) -> String {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    let mut out = String::new();
    let mut in_space = false;
    for c in title.chars() {
        if !space(c) {
            out.push(c);
        } else if !in_space {
            out.push(' ');
        }
        in_space = space(c);
    }
    out
}

/// `clean(title)`: without its quotes, one space between words.
#[must_use]
pub fn clean(title: &str) -> String {
    let once = spaced(title);
    let bare = kotlin::trim(&once).trim_matches(QUOTES).replace(['\u{201c}', '\u{201d}', '"'], "");
    kotlin::trim(&bare).to_string()
}

/// `short(title, max, siblings)`: `title` in at most `max` characters, never under [`FLOOR`].
#[must_use]
pub fn short(title: &str, max: usize, siblings: &[String]) -> String {
    let room = max.max(FLOOR);
    let full = clean(title);
    if kotlin::length(&full) <= room {
        return full;
    }
    let words: Vec<&str> = full.split(' ').filter(|w| !w.is_empty()).collect();
    let or = |some: Vec<&'_ str>, all: &[&'_ str]| -> Vec<String> {
        if some.is_empty() { all } else { &some }.iter().map(|w| (*w).to_string()).collect()
    };
    let meaning = |w: &&&str| !STOP.contains(&kotlin::lowercase(w).as_str()) && !JOINS.contains(w);
    let meaningful = or(words.iter().filter(meaning).copied().collect(), &words);
    let others: Vec<String> = siblings.iter().map(|s| clean(s)).filter(|s| *s != full).collect();
    let shared = shared_words(&others);
    let meaningful: Vec<&str> = meaningful.iter().map(String::as_str).collect();
    let apart = meaningful.iter().filter(|w| !shared.contains(&kotlin::lowercase(w))).copied().collect();
    let joined = capital(&or(apart, &meaningful).join(" "));
    if kotlin::length(&joined) <= room { joined } else { cut(&joined, room) }
}

/// Words in more than half of `titles`, and in at least two.
fn shared_words(titles: &[String]) -> Vec<String> {
    if titles.len() < 2 {
        return Vec::new();
    }
    let mut counts: Vec<(String, usize)> = Vec::new();
    for t in titles {
        let low = kotlin::lowercase(t);
        for w in crate::ai::distinct(low.split(' ').filter(|w| !w.is_empty())) {
            match counts.iter_mut().find(|(k, _)| k == w) {
                Some((_, n)) => *n += 1,
                None => counts.push((w.to_string(), 1)),
            }
        }
    }
    let need = (titles.len() / 2 + 1).max(2);
    counts.into_iter().filter(|(_, n)| *n >= need).map(|(w, _)| w).collect()
}

/// `text` cut to `room` characters, at a word's end where one falls late enough, with `…`.
fn cut(text: &str, room: usize) -> String {
    let limit = room - 1;
    let all = units(text);
    let end = (FLOOR - 1..=limit).rev().find(|i| all.get(*i) == Some(&u16::from(b' '))).unwrap_or(limit);
    format!("{}\u{2026}", kotlin::trim_end(&take(text, end)))
}

/// `replaceFirstChar { if (it.isLowerCase()) it.uppercaseChar() else it }`. A letter in title case (`ǅ`) is no lower case.
fn capital(s: &str) -> String {
    let mut all = units(s);
    if let Some(first) = all.first_mut().filter(|u| !matches!(**u, 0x01c5 | 0x01c8 | 0x01cb | 0x01f2)) {
        *first = kotlin::uppercase_char(*first);
    }
    crate::ai::text_of(&all)
}
