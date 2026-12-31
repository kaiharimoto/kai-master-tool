//! When a chapter says something, as a goal counts it: by its own words, and never by its title, its number or its id. One that says again what
//! the guide says already, or said earlier in the same night, is refused to nobody and counts for nothing.
//!
//! **A fixed rule, and no opinion.** A text is its runs of three words. A word is known where it stands in a run that stood before, in the guide or
//! in the chapter itself. A chapter is new by the words that are not: [`NEW`] of them, which is a short paragraph, counted only where [`TOGETHER`]
//! or more stand side by side, as those of a sentence of its own do; or half of all it has, where it is shorter than two of those paragraphs. So a
//! copy with its numbers, its title or one word in ten changed is nothing new, however long it is and in whatever order it says it, and one that
//! adds a paragraph is. What the rule cannot tell is the same thought in quite other words, or with every third word another.

use std::collections::BTreeSet;

use crate::ai::report::book::guide_book::{self, Chapter};
use crate::json::{self, Element};
use crate::kotlin;
use crate::kotlinx;

/// So many words that stood nowhere before are something new.
pub const NEW: usize = 20;
/// So many of them stand side by side where somebody wrote a sentence or two. A word changed alone makes one, for its neighbours stand where they
/// stood; changed at one in ten by chance, not one copy in fifty has [`NEW`] in such stretches, were it three thousand words long.
pub const TOGETHER: usize = 12;
/// How many words a run has.
const RUN: usize = 3;
/// A run as it is kept: so many letters.
const LETTERS: usize = 4;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// What names a thing and says nothing of it.
const NAMES: [&str; 3] = ["id", "type", "title"];

/// The runs of `chapter`, in the order it says them: four letters a word at the most, so hardly more than the chapter itself.
#[must_use]
pub fn runs(chapter: &Chapter) -> String {
    let text = kotlinx::encode(chapter, &guide_book::JSON).ok();
    let mut words = Vec::new();
    let whole = text.and_then(|text| json::parse(&text).ok());
    // Not its summary, which is a word about it, nor what the app stamped on it.
    if let Some(sections) = whole.as_ref().and_then(Element::as_object).and_then(|whole| whole.get("sections")) {
        said(sections, &mut words);
    }
    match words.len() {
        0 => String::new(),
        1..=RUN => letters(&words),
        _ => words.windows(RUN).map(letters).collect(),
    }
}

/// Whether a chapter with these `runs` says anything that none of `known` does.
#[must_use]
pub fn adds(runs: &str, known: &[&str]) -> bool {
    let mut stood: BTreeSet<&str> = known.iter().flat_map(|one| each(one)).collect();
    // A run of its own said a second time stood before as well.
    let known: Vec<bool> = each(runs).map(|run| !stood.insert(run)).collect();
    if known.is_empty() {
        return false;
    }
    let words = known.len() + RUN - 1;
    let new = |word: usize| !known[word.saturating_sub(RUN - 1)..known.len().min(word + 1)].contains(&true);
    let news: Vec<bool> = (0..words).map(new).collect();
    let side_by_side = news.split(|new| !new).map(<[bool]>::len);
    if words < 2 * NEW {
        return side_by_side.sum::<usize>() >= words.div_ceil(2);
    }
    side_by_side.filter(|n| *n >= TOGETHER).sum::<usize>() >= NEW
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
