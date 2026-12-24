//! `core/search/EffectMatching.kt`: searching the printed text under a card's name.
//!
//! Kotlin's decisions are kept: **no index** (the raw text is walked and normalised as it is read, nothing copied and
//! nothing kept between queries), and **every text tier below every name tier** ([`PHRASE`] and [`TERMS`] under the
//! 460 of `TextMatching.score`'s lowest name tier), so widening the scope only appends rows.
//!
//! A word is a run of letters and digits as Kotlin's `Char.isLetterOrDigit` reads one UTF-16 unit: JDK 21's letters
//! ([`kotlin::is_letter_or_digit`]), and a character past U+FFFF never, since neither of its units is one.

use super::search_query::SearchQuery;
use crate::kotlin;

/// `EffectMatching.PHRASE`: the whole query, contiguous, in the card's text.
pub const PHRASE: i32 = 400;

/// `EffectMatching.TERMS`: every term present, scattered anywhere in the card's text.
pub const TERMS: i32 = 300;

/// `EffectMatching.MIN_LENGTH`: below this many UTF-16 units the query is a letter, not a search.
pub const MIN_LENGTH: usize = 3;

/// The unit a character is, when it is one: a character past U+FFFF is two.
fn unit(c: char) -> Option<u16> {
    u16::try_from(u32::from(c)).ok()
}

/// `Char.isLetterOrDigit()` asked of a character's units: never true past U+FFFF.
fn word(c: char) -> bool {
    unit(c).is_some_and(kotlin::is_letter_or_digit)
}

/// `EffectMatching.score`: `text` against `query`, or none when it does not match.
///
/// The whole query as one run is tried first ([`PHRASE`], its last word a prefix while it is being typed); then, for
/// two terms or more, every phrase as a run, every word whole and the partial word as a prefix ([`TERMS`]).
#[must_use]
pub fn score(text: &str, query: &SearchQuery) -> Option<i32> {
    if text.is_empty() || kotlin::length(&query.normalized) < MIN_LENGTH {
        return None;
    }
    if contains_run(text, &query.normalized, query.partial.is_some()) {
        return Some(PHRASE);
    }
    // A single term has already been tried, as the whole query.
    if query.term_count() < 2 {
        return None;
    }
    let every = query.phrases.iter().chain(&query.words).all(|term| contains_run(text, term, false))
        && query.partial.as_deref().is_none_or(|partial| contains_run(text, partial, true));
    every.then_some(TERMS)
}

/// `EffectMatching.containsRun`: whether `text` holds `needle` as a run of whole words.
///
/// `needle` is already normalised; `text` is raw card text, normalised as it is read. A space in the needle is one or
/// more characters that are not letters or digits in the text. The run starts on a word's start, and ends on a word's
/// end unless `prefix`, which is how the word still being typed matches the word it will be.
#[must_use]
pub fn contains_run(text: &str, needle: &str, prefix: bool) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut within = false;
    for (at, c) in text.char_indices() {
        // Candidate starts are word starts only: `and` is not found inside `Darkness and`'s first word.
        let inside = word(c);
        let starts = inside && !within;
        within = inside;
        if starts && matches_at(&text[at..], needle, prefix) {
            return true;
        }
    }
    false
}

/// `EffectMatching.matchesAt`: whether `needle` runs from the start of `text`.
fn matches_at(text: &str, needle: &str, prefix: bool) -> bool {
    let mut rest = text.chars().peekable();
    for wanted in needle.chars() {
        if wanted == ' ' {
            // A break: at least one character that is no letter or digit, then more word.
            if rest.peek().is_none_or(|c| word(*c)) {
                return false;
            }
            while rest.next_if(|c| !word(*c)).is_some() {}
            if rest.peek().is_none() {
                return false;
            }
        } else {
            // A character that is not a letter or digit means the text's word ended before the needle's did. A unit
            // of the needle that is half a pair is never a letter's lower case.
            let Some(c) = rest.next() else { return false };
            let (Some(have), Some(want)) = (unit(c), unit(wanted)) else { return false };
            if !kotlin::is_letter_or_digit(have) || kotlin::lowercase_char(have) != want {
                return false;
            }
        }
    }
    // The needle ran out inside a longer word: a match only while that word is being typed.
    prefix || rest.peek().is_none_or(|c| !word(*c))
}
