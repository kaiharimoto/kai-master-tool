//! `core/ai/voice/Voice.kt`'s `Hints`: the words a transcriber is told to expect, and what it writes for silence.
//!
//! Parity lane: `duel-speech`.

use crate::duel::text::distinct;
use crate::kotlin;

/// The game's own words, after a table's. Kotlin's own table, three cards' names among them.
const GAME: [&str; 17] = [
    "Yu-Gi-Oh!",
    "hand trap",
    "Extra Deck",
    "Side Deck",
    "Main Deck",
    "Special Summon",
    "Normal Summon",
    "Link",
    "Xyz",
    "Synchro",
    "Fusion",
    "Pendulum",
    "banish",
    "GY",
    "Ash Blossom",
    "Maxx \"C\"",
    "Nibiru",
];

/// What a transcriber writes for silence or noise.
const NOTHING: [&str; 12] = [
    "[blank_audio]",
    "(silence)",
    "[silence]",
    "[music]",
    "(music)",
    "you",
    "thank you",
    "[inaudible]",
    "thanks for watching",
    "thank you for watching",
    "thank you so much for watching",
    "please subscribe",
];

/// `prompt(cards, most)`: `cards` and then the game's words, each once, up to `most` UTF-16 units.
#[must_use]
pub fn prompt(cards: &[String], most: usize) -> String {
    let mut out = String::new();
    let mut held = 0;
    for w in distinct(cards.iter().map(String::as_str)).into_iter().chain(GAME) {
        let n = kotlin::length(w);
        if held + n + 2 > most {
            break;
        }
        if !out.is_empty() {
            out.push_str(", ");
            held += 2;
        }
        out.push_str(w);
        held += n;
    }
    out
}

/// `isNothing(text)`: what a transcriber writes for silence or noise, which is no message at all.
#[must_use]
pub fn is_nothing(text: &str) -> bool {
    let t = kotlin::lowercase(kotlin::trim(text));
    let t = t.trim_matches(['.', ' ', '!', '?']);
    let within = |open: char, close: char| t.starts_with(open) && t.ends_with(close);
    t.is_empty() || NOTHING.contains(&t) || within('[', ']') || within('(', ')')
}
