//! When a chapter says something, as a goal counts it: by its own words, and never by its title, its number or its id. One that says again what
//! the guide says already, or said earlier in the same night, is refused to nobody and counts for nothing.
//!
//! **A fixed rule, and no opinion.** A text is its runs of three words. A chapter is new by the runs that stand nowhere before it: [`NEW`] of
//! them, which is a short paragraph, or half of all it has where it is shorter than two of those. So a copy with its numbers, its title or a
//! word here and there changed is nothing new, in whatever order it says it, and one that adds a paragraph is. What the rule cannot tell is the
//! same thought in quite other words.

use std::collections::BTreeSet;

use crate::ai::report::book::guide_book::{self, Chapter};
use crate::json::{self, Element};
use crate::kotlin;
use crate::kotlinx;

/// So many runs that stood nowhere before are something new.
pub const NEW: usize = 20;
/// How many words a run has.
const RUN: usize = 3;
/// A run as it is kept: so many letters.
const LETTERS: usize = 4;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// What names a thing and says nothing of it.
const NAMES: [&str; 3] = ["id", "type", "title"];

/// The runs of `chapter`, each once and in the order of their letters: four letters a word at the most, so never more than the chapter itself.
#[must_use]
pub fn runs(chapter: &Chapter) -> String {
    let text = kotlinx::encode(chapter, &guide_book::JSON).ok();
    let mut words = Vec::new();
    let whole = text.and_then(|text| json::parse(&text).ok());
    // Not its summary, which is a word about it, nor what the app stamped on it.
    if let Some(sections) = whole.as_ref().and_then(Element::as_object).and_then(|whole| whole.get("sections")) {
        said(sections, &mut words);
    }
    let all: BTreeSet<String> = match words.len() {
        0 => BTreeSet::new(),
        1..=RUN => BTreeSet::from([letters(&words)]),
        _ => words.windows(RUN).map(letters).collect(),
    };
    all.into_iter().collect()
}

/// Whether a chapter with these `runs` says anything that none of `known` does.
#[must_use]
pub fn adds(runs: &str, known: &[&str]) -> bool {
    let known: BTreeSet<&str> = known.iter().flat_map(|one| each(one)).collect();
    let all: BTreeSet<&str> = each(runs).collect();
    let new = all.iter().filter(|run| !known.contains(*run)).count();
    new > 0 && new >= NEW.min(all.len().div_ceil(2))
}

fn each(runs: &str) -> impl Iterator<Item = &str> {
    (0..runs.len() / LETTERS).filter_map(|at| runs.get(at * LETTERS..(at + 1) * LETTERS))
}

/// The words of all that `of` says, in its order, in small letters. One with a figure in it is any number.
fn said(of: &Element, words: &mut Vec<String>) {
    match of {
        Element::Object(object) => {
            object.entries().filter(|(key, _)| !NAMES.contains(key)).for_each(|(_, one)| said(one, words));
        }
        Element::Array(all) => all.iter().for_each(|one| said(one, words)),
        _ => {
            let text = kotlin::lowercase(of.content().unwrap_or_default());
            let each = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
            words.extend(
                each.map(|word| if word.encode_utf16().any(kotlin::is_digit) { "#".into() } else { word.to_string() }),
            );
        }
    }
}

/// A run by its letters: twenty-four bits of what it hashes to.
fn letters(run: &[String]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in run.iter().flat_map(|word| word.bytes().chain([0])) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    hash ^= hash >> 32;
    (0..LETTERS).map(|at| char::from(ALPHABET[usize::try_from(hash >> (at * 6) & 63).unwrap_or(0)])).collect()
}
