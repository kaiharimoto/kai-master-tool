//! `core/ai/playbook/PlaybookNames.kt`: the card names an entry is written with, read as the cards they mean. A name that
//! is a card's stays; one that means exactly one card of those near the entry is written as that card's printed name;
//! anything else is kept as written and said, never a reason to refuse the entry.
//!
//! Parity lane: `ai-playbook`.

use crate::ai::vision::name_match;
use crate::ai::{distinct, distinct_by, take};
use crate::kotlin;

use super::playbook::{Play, Step};
use super::playbook_edits::Draft;

/// `PlaybookNames.Read`: a name read, with what was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// A card's own name, as printed.
    Exact {
        /// What was written.
        written: String,
        /// The card's name.
        name: String,
    },
    /// A short name, nickname or initials that mean one card of those near it.
    Resolved {
        /// What was written.
        written: String,
        /// The card's name.
        name: String,
    },
    /// No card, or more than one: kept as written.
    Unknown {
        /// What was written.
        written: String,
        /// The likeliest, for the answer.
        nearest: Vec<String>,
    },
}

/// `PlaybookNames.read(written, exact, near, all)`: `written` read as a card. `exact` is the printed name of the card
/// whose name it is; `near` are the cards it most likely means; `all` every card's name, for the nearest guesses.
#[must_use]
pub fn read(
    written: &str,
    exact: &dyn Fn(&str) -> Option<String>,
    near: &[String],
    all: &dyn Fn() -> Vec<String>,
) -> Read {
    let w = kotlin::trim(written).to_string();
    if let Some(name) = exact(&w) {
        return Read::Exact { written: w, name };
    }
    let n = name_match::normal(&w);
    if kotlin::length(&n) < 2 {
        return Read::Unknown { written: w, nearest: Vec::new() };
    }
    let words: Vec<&str> = kotlin::split(&n, ' ').collect();
    let pool = distinct_by(near.iter().filter(|c| !kotlin::is_blank(c)).cloned(), |c| name_match::normal(c));
    // Initials: "asc" is A Synthetic Card.
    if words.len() == 1 && kotlin::length(&n) >= 3 {
        let mut by_initials = pool.iter().filter(|c| initials(c) == n);
        if let (Some(one), None) = (by_initials.next(), by_initials.next()) {
            return Read::Resolved { written: w, name: one.clone() };
        }
    }
    // Every word of it begins a word of the name, in order. A name it begins comes before one it only appears in.
    if kotlin::length(&n.replace(' ', "")) >= 3 {
        let by_words: Vec<&String> = pool
            .iter()
            .filter(|c| starts_words(&words, &kotlin::split(&name_match::normal(c), ' ').collect::<Vec<_>>()))
            .collect();
        let leading: Vec<&String> =
            by_words.iter().copied().filter(|c| name_match::normal(c).starts_with(words[0])).collect();
        match (leading.as_slice(), by_words.as_slice()) {
            ([one], _) | ([], [one]) => return Read::Resolved { written: w, name: (*one).clone() },
            (_, [_, _, ..]) => {
                let nearest = distinct(leading.iter().chain(&by_words).map(|c| (*c).clone()));
                return Read::Unknown { written: w, nearest: nearest.into_iter().take(3).collect() };
            }
            _ => {}
        }
    }
    // Misspelled: one card of those near it scores sure, clearly above the next.
    let mut scored: Vec<(&String, f64)> = pool.iter().map(|c| (c, name_match::score(&w, c))).collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let sure: Vec<&(&String, f64)> = scored.iter().filter(|(_, s)| *s >= name_match::SURE).collect();
    let clear = match sure.as_slice() {
        [] => false,
        [_] => true,
        [first, second, ..] => first.1 - second.1 >= 0.08,
    };
    if clear {
        return Read::Resolved { written: w, name: sure[0].0.clone() };
    }
    let likely = scored.iter().filter(|(_, s)| *s > 0.5).map(|(c, _)| (*c).clone());
    let guessed = name_match::best(&w, &all(), 3).into_iter().map(|s| s.name);
    let nearest = distinct(likely.chain(guessed)).into_iter().take(3).collect();
    Read::Unknown { written: w, nearest }
}

/// `PlaybookNames.startsWords(words, name)`: whether each of `words` begins a word of `name`'s, in order, each word of
/// the name used once.
#[must_use]
pub fn starts_words(words: &[&str], name: &[&str]) -> bool {
    let mut j = 0;
    for w in words {
        while j < name.len() && !name[j].starts_with(w) {
            j += 1;
        }
        if j == name.len() {
            return false;
        }
        j += 1;
    }
    true
}

fn initials(name: &str) -> String {
    let normal = name_match::normal(name);
    kotlin::split(&normal, ' ').map(|w| take(w, 1)).collect()
}

/// `PlaybookNames.apply(draft, read)`: the `draft` with what resolved written as printed, and every name read, once each.
#[must_use]
pub fn apply(draft: &Draft, read: &dyn Fn(&str) -> Read) -> (Draft, Vec<Read>) {
    let mut seen: Vec<(String, Read)> = Vec::new();
    let mut one = |name: &str| -> String {
        if kotlin::is_blank(name) {
            return name.to_string();
        }
        let key = kotlin::trim(name);
        let found = if let Some((_, r)) = seen.iter().find(|(k, _)| k == key) {
            r.clone()
        } else {
            let r = read(name);
            seen.push((key.to_string(), r.clone()));
            r
        };
        match found {
            Read::Exact { name, .. } | Read::Resolved { name, .. } => name,
            Read::Unknown { .. } => key.to_string(),
        }
    };
    let cards = draft.cards.as_ref().map(|c| c.iter().map(|n| one(n)).collect());
    let needs = draft.needs.as_ref().map(|c| c.iter().map(|n| one(n)).collect());
    let steps = draft
        .steps
        .as_ref()
        .map(|list| list.iter().map(|s| Step { card: one(&s.card), ..s.clone() }).collect::<Vec<_>>());
    (Draft { cards, needs, steps, ..draft.clone() }, seen.into_iter().map(|(_, r)| r).collect())
}

/// `PlaybookNames.words(reads)`: what was rewritten and what was not a card; empty when all were exact.
#[must_use]
pub fn words(reads: &[Read]) -> String {
    let fixed: Vec<String> = reads
        .iter()
        .filter_map(|r| match r {
            Read::Resolved { written, name } => Some(format!("“{written}” → {name}")),
            _ => None,
        })
        .collect();
    let unknown: Vec<String> = reads
        .iter()
        .filter_map(|r| match r {
            Read::Unknown { written, nearest } if nearest.is_empty() => Some(format!("“{written}”")),
            Read::Unknown { written, nearest } => Some(format!("“{written}” (did you mean {}?)", nearest.join(" / "))),
            _ => None,
        })
        .collect();
    let mut out = String::new();
    if !fixed.is_empty() {
        out.push_str(" Names written as printed: ");
        out.push_str(&fixed.join("; "));
        out.push('.');
    }
    if !unknown.is_empty() {
        out.push_str(
            " Not a card's name, kept as written — the table finds a line by its cards' exact names, so name the card: ",
        );
        out.push_str(&unknown.join("; "));
        out.push('.');
    }
    out
}

/// `PlaybookNames.unknown(play, isCard)`: the names an entry is written with that are no card's.
#[must_use]
pub fn unknown(play: &Play, is_card: &dyn Fn(&str) -> bool) -> Vec<String> {
    let all = play.cards.iter().chain(&play.needs).chain(play.steps.iter().map(|s| &s.card));
    distinct(all.map(|c| kotlin::trim(c)).filter(|c| !kotlin::is_blank(c) && !is_card(c)).map(str::to_string))
}
