//! The builder page laid out where the studio laid it out (`docs/rust/R3.md`): every node of the studio's semantics tree
//! that names a card or carries words — `Text`, `ContentDescription`, `EditableText` — has a box in the Rust page that
//! says the same, at the same pixels, and the Rust page says nothing the studio's does not. What is not drawn yet is
//! listed below by what it says and where, and the list may only shrink.

mod common;

use std::collections::BTreeSet;

/// What the studio's page says and the Rust page does not yet, by property, words and bounds. An entry drawn now fails
/// until it is taken off.
const NOT_YET_DRAWN: &[(&str, &str, [i32; 4])] = &[];

/// The most entries [`NOT_YET_DRAWN`] may hold: lowered as the list shrinks, never raised.
const NOT_YET_MOST: usize = 0;

#[test]
fn every_card_and_word_stands_where_the_studio_put_it() {
    let (state, faces) = common::scene();
    let placed = common::laid_out(&state, &faces);
    let ours = common::ours(&placed);
    let theirs = common::reference("plain");
    let waiting: BTreeSet<common::Read> =
        NOT_YET_DRAWN.iter().map(|(p, v, b)| ((*p).to_string(), (*v).to_string(), *b)).collect();
    // At its floor, nothing is left to draw: the comparison stays for the shots still to come (groups, selection).
    #[allow(clippy::absurd_extreme_comparisons)]
    let within = waiting.len() <= NOT_YET_MOST;
    assert!(within, "the list of what is not drawn yet grew: {}", waiting.len());
    let mut wrong = Vec::new();
    for read in theirs.difference(&ours) {
        if waiting.contains(read) {
            continue;
        }
        let near: Vec<[i32; 4]> =
            ours.iter().filter(|(p, v, _)| *p == read.0 && *v == read.1).map(|(_, _, b)| *b).collect();
        wrong.push(format!("{} {:?} at {:?}: ours at {near:?}", read.0, read.1, read.2));
    }
    for read in ours.difference(&theirs) {
        if !theirs.iter().any(|(p, v, _)| *p == read.0 && *v == read.1) {
            wrong.push(format!("{} {:?} at {:?}: not the studio's", read.0, read.1, read.2));
        }
    }
    for read in &waiting {
        if !theirs.contains(read) {
            wrong.push(format!("{read:?} is listed as not drawn yet and is not the studio's"));
        } else if ours.contains(read) {
            wrong.push(format!("{read:?} is drawn now: take it off the list"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of the studio's {} readings differ ({} not drawn yet):\n  {}",
        wrong.len(),
        theirs.len(),
        waiting.len(),
        wrong.join("\n  ")
    );
}
