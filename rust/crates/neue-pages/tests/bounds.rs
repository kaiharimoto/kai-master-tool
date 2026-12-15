//! The builder page laid out where the studio laid it out (`docs/rust/R3.md`): every node of the studio's semantics tree
//! that names a card or carries words — `Text`, `ContentDescription`, `EditableText` — has a box in the Rust page that
//! says the same, at the same pixels, and the Rust page says nothing else, nothing twice. What is not drawn yet is
//! listed below by what it says and where, and the list may only shrink.

mod common;

use std::collections::BTreeSet;

use common::Read;

/// What the studio's page says and the Rust page does not yet, by property, words and bounds. An entry drawn now fails
/// until it is taken off.
const NOT_YET_DRAWN: &[(&str, &str, [i32; 4])] = &[];

/// The most entries [`NOT_YET_DRAWN`] may hold: lowered as the list shrinks, never raised.
const NOT_YET_MOST: usize = 0;

fn read(property: &str, value: &str, bounds: [i32; 4]) -> Read {
    (property.to_string(), value.to_string(), bounds)
}

/// Every way `ours` is not `theirs` less what is `waiting`: a reading of ours twice, one of theirs we do not say there,
/// one we say that they do not, and a waiting one that is drawn or is not theirs.
fn differences(theirs: &BTreeSet<Read>, ours: &[Read], waiting: &BTreeSet<Read>) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut said = BTreeSet::new();
    for reading in ours {
        if !said.insert(reading.clone()) {
            wrong.push(format!("{} {:?} at {:?}: ours twice", reading.0, reading.1, reading.2));
        }
    }
    let expected: BTreeSet<Read> = theirs.difference(waiting).cloned().collect();
    for reading in expected.difference(&said) {
        let near: Vec<[i32; 4]> =
            said.iter().filter(|(p, v, _)| *p == reading.0 && *v == reading.1).map(|(_, _, b)| *b).collect();
        wrong.push(format!("{} {:?} at {:?}: ours at {near:?}", reading.0, reading.1, reading.2));
    }
    for reading in said.difference(&expected) {
        let why = if waiting.contains(reading) { "drawn now: take it off the list" } else { "not the studio's" };
        wrong.push(format!("{} {:?} at {:?}: {why}", reading.0, reading.1, reading.2));
    }
    for reading in waiting.difference(theirs) {
        wrong.push(format!("{reading:?} is listed as not drawn yet and is not the studio's"));
    }
    wrong
}

#[test]
fn every_card_and_word_stands_where_the_studio_put_it() {
    let (state, faces) = common::scene();
    let ours = common::ours(&common::laid_out(&state, &faces));
    let theirs = common::reference("plain");
    let waiting: BTreeSet<Read> = NOT_YET_DRAWN.iter().map(|(p, v, b)| read(p, v, *b)).collect();
    // At its floor, nothing is left to draw: the comparison stays for the shots still to come (groups, selection).
    #[allow(clippy::absurd_extreme_comparisons)]
    let within = waiting.len() <= NOT_YET_MOST;
    assert!(within, "the list of what is not drawn yet grew: {}", waiting.len());
    let wrong = differences(&theirs, &ours, &waiting);
    assert!(
        wrong.is_empty(),
        "{} of the studio's {} readings differ ({} not drawn yet):\n  {}",
        wrong.len(),
        theirs.len(),
        waiting.len(),
        wrong.join("\n  ")
    );
    assert_eq!(ours.len(), theirs.len() - waiting.len());
}

#[test]
fn a_card_said_twice_a_word_moved_or_one_too_many_is_noticed() {
    let (state, faces) = common::scene();
    let ours = common::ours(&common::laid_out(&state, &faces));
    let theirs = common::reference("plain");
    let none = BTreeSet::new();
    assert!(differences(&theirs, &ours, &none).is_empty());
    let card = read("ContentDescription", "Made-up Lantern", [400, 80, 512, 243]);
    let hide = read("Text", "Hide", [1857, 50, 1888, 70]);
    assert!(ours.contains(&card) && ours.contains(&hide));

    let mut twice = ours.clone();
    twice.push(card.clone());
    let wrong = differences(&theirs, &twice, &none);
    assert!(wrong.len() == 1 && wrong[0].contains("ours twice"), "{wrong:?}");

    let moved: Vec<Read> =
        ours.iter().map(|r| if *r == hide { read("Text", "Hide", [1858, 50, 1889, 70]) } else { r.clone() }).collect();
    let wrong = differences(&theirs, &moved, &none);
    assert!(
        wrong.len() == 2 && wrong.iter().any(|w| w.contains("ours at [[269, 98, 300, 118], [1858, 50, 1889, 70]]")),
        "{wrong:?}"
    );

    let mut more = ours.clone();
    more.push(read("Text", "Hide", [10, 10, 41, 30]));
    let wrong = differences(&theirs, &more, &none);
    assert!(wrong.len() == 1 && wrong[0].contains("not the studio's"), "{wrong:?}");

    let waiting: BTreeSet<Read> = [card].into();
    let wrong = differences(&theirs, &ours, &waiting);
    assert!(wrong.len() == 1 && wrong[0].contains("drawn now"), "{wrong:?}");
}

#[test]
fn at_twice_the_density_the_deck_and_the_pool_stand_twice_as_far() {
    let (state, faces) = common::scene();
    let ours = common::ours(&common::laid_out_at(&state, &faces, 3840, 2160, 2.0));
    let cards: Vec<&Read> =
        ours.iter().filter(|(p, v, _)| p == "ContentDescription" && v.starts_with("Made-up")).collect();
    // The Main Deck from the deck's edge to the column's other edge, under the bar and the deck's row.
    let main: Vec<[i32; 4]> =
        cards.iter().map(|(_, _, b)| *b).filter(|b| b[1] >= 160 && b[1] < 1500 && b[0] >= 800).collect();
    assert_eq!(main.iter().map(|b| b[0]).min(), Some(800), "{main:?}");
    assert_eq!(main.iter().map(|b| b[2]).max(), Some(3040), "{main:?}");
    // A card 2 × 163.254 high: its first row ends at 326.508, rounded to 327.
    assert!(main.contains(&[800, 160, 1024, 487]), "{main:?}");
    // The pool's first card, its cell twice the studio's.
    let first = state.results().0[0].name.clone();
    assert!(cards.contains(&&read("ContentDescription", &first, [144, 384, 424, 792])), "{cards:?}");
}
