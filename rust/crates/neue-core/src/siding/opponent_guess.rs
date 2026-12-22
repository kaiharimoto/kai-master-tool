//! `core/siding/OpponentGuess.kt`: cards to know an opponent by, from the name typed for it: the cards of the archetypes it
//! spells, those that carry its name first; or, when it is itself a card's name, that card and what quotes it.
//!
//! Parity lane: `opponent-guess`.

use crate::kotlin;
use crate::model::card::{Card, CardCategory};
use crate::search::card_filter::CardFilter;
use crate::search::card_index::CardIndex;
use crate::search::search_query::SearchScope;

/// `ENOUGH`: below this many suggestions the name is searched for as well.
const ENOUGH: usize = 3;

/// `words`: lowercase words, apostrophes dropped, anything else but a letter or a digit a break. Kotlin reads a text a
/// UTF-16 unit at a time, so half of a letter past U+FFFF is a break too.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word: Vec<u16> = Vec::new();
    for unit in text.encode_utf16() {
        if unit == 0x27 || unit == 0x2019 {
            continue;
        }
        if kotlin::is_letter_or_digit(unit) {
            word.push(kotlin::lowercase_char(unit));
        } else if !word.is_empty() {
            out.push(String::from_utf16_lossy(&std::mem::take(&mut word)));
        }
    }
    if !word.is_empty() {
        out.push(String::from_utf16_lossy(&word));
    }
    out
}

/// `find`: where `run` starts among `words`, whole and in a row.
fn find(words: &[String], run: &[String]) -> Option<usize> {
    if run.is_empty() { None } else { words.windows(run.len()).position(|w| w == run) }
}

/// `archetypesIn`: the archetypes `name` spells, the longest first, then as they are written; one inside a longer one found
/// in the same words is left out.
#[must_use]
pub fn archetypes_in(name: &str, archetypes: &[String]) -> Vec<String> {
    let said = words(name);
    let mut found: Vec<(&String, usize, usize)> = archetypes
        .iter()
        .filter_map(|archetype| {
            let parts = words(archetype);
            find(&said, &parts).map(|at| (archetype, at, at + parts.len()))
        })
        .collect();
    found.sort_by(|a, b| {
        let long = |f: &(&String, usize, usize)| f.2 - f.1;
        long(b).cmp(&long(a)).then(a.1.cmp(&b.1)).then_with(|| kotlin::compare(a.0, b.0))
    });
    let mut kept: Vec<(&String, usize, usize)> = Vec::new();
    for f in found {
        let inside = kept.iter().any(|k| f.1 >= k.1 && f.2 <= k.2);
        if !inside && !kept.iter().any(|k| kotlin::equals_ignore_case(k.0, f.0)) {
            kept.push(f);
        }
    }
    kept.into_iter().map(|k| k.0.clone()).collect()
}

/// `rank`: an archetype's cards in the order a player would pick its faces: Main Deck effect monsters that carry its name,
/// its other Main Deck monsters, its Extra Deck, its Spells and Traps; the ones named for it first, then by name.
fn rank<'a>(archetype: &str, cards: impl Iterator<Item = &'a Card>) -> Vec<&'a Card> {
    let parts = words(archetype);
    let named = |card: &Card| find(&words(&card.name), &parts).is_some();
    let tier = |card: &Card| match (card.category(), card.is_extra_deck()) {
        (CardCategory::Monster, false) => {
            i32::from(!(kotlin::contains_ignore_case(&card.type_name, "Effect") && named(card)))
        }
        (CardCategory::Monster, true) => 2,
        _ => 3,
    };
    let mut ranked: Vec<(i32, bool, String, &Card)> =
        cards.map(|card| (tier(card), !named(card), kotlin::lowercase(&card.name), card)).collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| kotlin::compare(&a.2, &b.2)));
    ranked.into_iter().map(|r| r.3).collect()
}

/// `suggest`: up to `limit` cards for an opponent called `name`, the best first, each once.
#[must_use]
pub fn suggest(name: &str, index: &CardIndex, limit: usize) -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    if limit == 0 || kotlin::is_blank(name) {
        return out;
    }
    let add = |out: &mut Vec<Card>, card: &Card| {
        if out.len() < limit && card.is_playable() && !out.iter().any(|c| c.id == card.id) {
            out.push(card.clone());
        }
    };
    let unquoted = name.replace('"', " ");
    let clean = kotlin::trim(&unquoted);
    let matched = archetypes_in(clean, &index.archetypes());
    let quoted = format!("\"{clean}\"");
    let search = |query: &str, scope| index.search(query, &CardFilter::NONE, scope, limit * 2, || false).cards;

    // A deck named after one card is the cards that quote it, unless the name is also a whole archetype.
    let whole = matched.iter().any(|a| words(a) == words(clean));
    if let Some(card) = index.by_name(clean).filter(|_| !whole) {
        add(&mut out, card);
        for card in search(&quoted, SearchScope::Text) {
            add(&mut out, card);
        }
        if out.len() >= ENOUGH {
            return out;
        }
    }
    let of = |a: &String| rank(a, index.cards().iter().filter(|c| c.archetype.as_ref() == Some(a)));
    let ranked: Vec<Vec<&Card>> = matched.iter().map(of).collect();
    for turn in 0..ranked.iter().map(Vec::len).max().unwrap_or(0) {
        ranked.iter().filter_map(|list| list.get(turn)).for_each(|c| add(&mut out, c));
    }
    if out.len() < ENOUGH {
        let named = search(clean, SearchScope::Names);
        for card in search(&quoted, SearchScope::All).into_iter().chain(named) {
            add(&mut out, card);
        }
    }
    out
}
