//! `core/ai/CardWords.kt`: cards as a player writes them, read back into the pool's cards: a passcode, an exact name, a
//! name in any case or punctuation, a count in front ("3 Name", "3x Name") or behind ("Name x3"), or, failing all of
//! those, the one card a name search is sure of. A guess is reported, so Ai can say what it chose.
//!
//! Parity lane: `ai-words`.

use std::sync::LazyLock;

use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::model::card::{Card, CardId};
use crate::model::deck::Deck;
use crate::search::card_filter::CardFilter;
use crate::search::card_index::CardIndex;
use crate::search::search_query::SearchScope;

/// `CardWord`: a count and the words for a card; `explicit` when a count was written with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardWord {
    /// How many.
    pub count: i32,
    /// The card's words.
    pub text: String,
    /// Whether a count was written.
    pub explicit: bool,
}

/// `Resolved`: a card found, or the words no card answered and the names closest to them.
#[derive(Clone, Debug, PartialEq)]
pub enum Resolved<'a> {
    /// `Resolved.Found`.
    Found {
        /// The card.
        card: &'a Card,
        /// How many.
        count: i32,
        /// Whether a search was only sure enough.
        guessed: bool,
        /// Whether a count was written.
        explicit: bool,
    },
    /// `Resolved.Unknown`.
    Unknown {
        /// The words, as read.
        text: String,
        /// The names closest to them.
        suggestions: Vec<String>,
    },
}

static LEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(\\d{1,2})\\s*[xX\u{d7}]?\\s+(.+)$", false));
static TRAILING: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(.+?)\\s+[xX\u{d7}]\\s*(\\d{1,2})$", false));
static COUNTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\(\\d+\\)", false));

/// `String.removeSurrounding(prefix, suffix)`: both taken off only when both are there and do not overlap.
pub(crate) fn remove_surrounding<'a>(text: &'a str, prefix: &str, suffix: &str) -> &'a str {
    if text.len() >= prefix.len() + suffix.len() && text.starts_with(prefix) && text.ends_with(suffix) {
        &text[prefix.len()..text.len() - suffix.len()]
    } else {
        text
    }
}

/// `CardWords.split(raw)`: the count and the words of a line. A passcode alone (every unit a digit) is a card, not a
/// count.
#[must_use]
pub fn split(raw: &str) -> CardWord {
    let t = kotlin::trim(raw);
    let t = t.strip_prefix('-').unwrap_or(t);
    let t = kotlin::trim(t.strip_prefix('\u{2022}').unwrap_or(t));
    if !t.is_empty() && t.encode_utf16().all(kotlin::is_digit) {
        return CardWord { count: 1, text: t.to_string(), explicit: false };
    }
    if let Some(m) = LEADING.find(t) {
        return CardWord { count: count_of(m.group(1)), text: kotlin::trim(m.group(2)).to_string(), explicit: true };
    }
    if let Some(m) = TRAILING.find(t) {
        return CardWord { count: count_of(m.group(2)), text: kotlin::trim(m.group(1)).to_string(), explicit: true };
    }
    CardWord { count: 1, text: t.to_string(), explicit: false }
}

/// One or two ASCII digits, as `toInt()` reads them.
fn count_of(digits: &str) -> i32 {
    kotlin::to_int(digits).unwrap_or(0)
}

/// `CardWords.normal(s)`: lowercased, its letters and digits alone, a UTF-16 unit at a time (so a letter past U+FFFF
/// is dropped).
fn normal(s: &str) -> Vec<u16> {
    kotlin::lowercase(s).encode_utf16().filter(|u| kotlin::is_letter_or_digit(*u)).collect()
}

/// `CardWords.resolve(raw, index)`: the card a line means. A name that starts with a number is a name first.
#[must_use]
pub fn resolve<'a>(raw: &str, index: &'a CardIndex) -> Resolved<'a> {
    let found = |card, count, guessed, explicit| Resolved::Found { card, count, guessed, explicit };
    if let Some(card) = index.by_name(remove_surrounding(kotlin::trim(raw), "[[", "]]")) {
        return found(card, 1, false, false);
    }
    let word = split(raw);
    let (count, explicit) = (word.count, word.explicit);
    let text = kotlin::trim(remove_surrounding(remove_surrounding(&word.text, "[[", "]]"), "\"", "\"")).to_string();
    // A bullet with nothing after it names no card: a search for nothing finds whichever comes first (B49).
    if text.is_empty() {
        return Resolved::Unknown { text, suggestions: Vec::new() };
    }
    if let Some(card) = kotlin::to_int_or_null(&text).and_then(|code| index.by_id(CardId(code))) {
        return found(card, count, false, explicit);
    }
    if let Some(card) = index.by_name(&text) {
        return found(card, count, false, explicit);
    }
    let hits = index.search(&text, &CardFilter::NONE, SearchScope::Names, 5, || false).cards;
    let wanted = normal(&text);
    if let Some(card) = hits.iter().copied().find(|c| normal(&c.name) == wanted) {
        return found(card, count, false, explicit);
    }
    // One hit, or a first hit that starts with what was written: sure enough, and said so.
    if let Some(first) = hits.first().copied()
        && (hits.len() == 1 || (!wanted.is_empty() && normal(&first.name).starts_with(&wanted)))
    {
        return found(first, count, true, explicit);
    }
    Resolved::Unknown { text, suggestions: hits.iter().map(|c| c.name.clone()).collect() }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Main,
    Extra,
    Side,
}

fn words_of(text: &str) -> Vec<Vec<u16>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let words = units.split(|u| !kotlin::is_letter_or_digit(*u));
    words.filter(|word| !word.is_empty()).map(<[u16]>::to_vec).collect()
}

/// Whether `word` is one of `of`, which are plain.
fn among(word: &[u16], of: &[&str]) -> bool {
    of.iter().any(|plain| plain.encode_utf16().eq(word.iter().copied()))
}

/// Only how many: "(40)", "15 cards", "x15".
fn only_counts(words: &[Vec<u16>]) -> bool {
    const COUNTED: [&str; 9] = ["card", "cards", "monster", "monsters", "spell", "spells", "trap", "traps", "x"];
    let x = u16::from(b'x');
    words.iter().all(|word| {
        among(word, &COUNTED) || word.strip_prefix(&[x]).unwrap_or(word).iter().all(|unit| kotlin::is_digit(*unit))
    })
}

/// The section `line` is the heading of, and what else stands on it ("Side: 2 Quiet Reed"); none for any other line. A heading
/// is the section's word with "deck" or "board" after it, or with nothing but how many cards. A card whose name begins with
/// the word is a card: it was dropped, and what stood under it went to that section (B410).
fn heading(line: &str) -> Option<(Section, &str)> {
    if kotlin::lowercase(line) == "!side" {
        return Some((Section::Side, ""));
    }
    // As a deck file marks it ("#main"), or as markdown does ("## Side Deck", "**Side Deck**").
    let marks = ['#', '*', '_', '=', ' '];
    let line = line.trim_start_matches(marks);
    let (head, rest) = line.split_once(':').unwrap_or((line, ""));
    let head = kotlin::lowercase(head);
    let sections = [("main", Section::Main), ("extra", Section::Extra), ("side", Section::Side)];
    let (after, section) = sections.into_iter().find_map(|(word, of)| Some((head.strip_prefix(word)?, of)))?;
    let said = words_of(after);
    let deck = said.first().is_some_and(|word| among(word, &["deck", "decks", "decklist", "board"]));
    if !deck && !only_counts(&said) {
        return None;
    }
    let rest = rest.trim_matches(marks);
    Some((section, if only_counts(&words_of(&kotlin::lowercase(rest))) { "" } else { rest }))
}

/// `CardWords.deckList(text, index)`: a decklist in text, as players post them: section headings ("Main Deck (40)",
/// "Extra:", "Side Deck") and lines of "3 Card Name". Without headings every line is the Main Deck, and Extra Deck
/// monsters go to the Extra Deck by themselves. With it, what could not be read, in words.
#[must_use]
pub fn deck_list(text: &str, index: &CardIndex) -> (Deck, Vec<String>) {
    let (mut main, mut extra, mut side): (Vec<CardId>, Vec<CardId>, Vec<CardId>) = (Vec::new(), Vec::new(), Vec::new());
    let mut problems = Vec::new();
    let mut section: Option<Section> = None;
    for line in kotlin::lines(text).into_iter().map(kotlin::trim).filter(|l| !l.is_empty()) {
        // A card of exactly that name is that card, whatever it begins with.
        let titled = if index.by_name(&split(line).text).is_none() { heading(line) } else { None };
        let line = match titled {
            Some((of, rest)) => {
                section = Some(of);
                rest
            }
            None => line,
        };
        if line.is_empty() {
            continue;
        }
        let lower = kotlin::lowercase(line);
        let head = COUNTED.replace(lower.trim_end_matches(':'), "");
        let head = kotlin::trim(&head);
        if ["monsters", "spells", "traps", "monster", "spell", "trap"].contains(&head)
            || head.starts_with('#')
            || head.starts_with("//")
        {
            continue;
        }
        if split(line).text.is_empty() {
            continue;
        }
        match resolve(line, index) {
            Resolved::Found { card, count, guessed, .. } => {
                let target = match section {
                    Some(Section::Side) => &mut side,
                    Some(Section::Extra) => &mut extra,
                    _ if card.is_extra_deck() => &mut extra,
                    _ => &mut main,
                };
                for _ in 0..count.clamp(1, 3) {
                    target.push(card.id);
                }
                if guessed {
                    problems.push(format!("Read \u{201c}{}\u{201d} as {}.", split(line).text, card.name));
                }
            }
            Resolved::Unknown { text, suggestions } => {
                let closest = if suggestions.is_empty() {
                    ".".to_string()
                } else {
                    format!(" (closest: {}).", suggestions.iter().take(3).cloned().collect::<Vec<_>>().join(", "))
                };
                problems.push(format!("No card \u{201c}{text}\u{201d}{closest}"));
            }
        }
    }
    (Deck { main, extra, side }, problems)
}
