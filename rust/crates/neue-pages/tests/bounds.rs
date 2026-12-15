//! The builder page laid out where the studio laid it out (`docs/rust/R3.md`): every node of the studio's semantics tree
//! that names a card or carries words — `Text`, `ContentDescription`, `EditableText` — has a box in the Rust page that
//! says the same, at the same pixels, and the Rust page says nothing else, nothing twice. What is not drawn yet is
//! listed below by what it says and where, and the list may only shrink.

mod common;

use std::collections::BTreeSet;

use common::Read;
use neue_pages::scene::Shot;

/// One reading not drawn yet: its shot, property, words and bounds, and where the Rust page says it instead.
type NotYet = (&'static str, &'static str, &'static str, [i32; 4], Option<[i32; 4]>);

/// What the studio's page says and the Rust page does not yet, by shot, property, words and bounds, and where the Rust
/// page says it instead, if it does. An entry drawn now fails until it is taken off.
///
/// "New question" is set in Text, whose intrinsic width Skia here measures as exactly 88 pixels, and Compose's Skia a
/// hair over: its box is a pixel wider in the studio (89), so the words are where Compose's are and their box is not.
/// "Nothing here.", exactly 122 here, is 122 there too: the two builds differ in this one line's advances, not in how a
/// width is rounded. The references are Linux's text, so the list is held exactly on Linux; on another system an entry
/// may be said in either place.
const NOT_YET_DRAWN: &[NotYet] = &[
    ("groups-as-is", "Text", "New question", [1560, 134, 1649, 154], Some([1560, 134, 1648, 154])),
    ("groups-fitted", "Text", "New question", [1560, 134, 1649, 154], Some([1560, 134, 1648, 154])),
    ("groups-separate", "Text", "New question", [1560, 134, 1649, 154], Some([1560, 134, 1648, 154])),
];

/// The most entries [`NOT_YET_DRAWN`] may hold: lowered as the list shrinks, never raised.
const NOT_YET_MOST: usize = 3;

fn read(property: &str, value: &str, bounds: [i32; 4]) -> Read {
    (property.to_string(), value.to_string(), common::milli(bounds))
}

/// What is not drawn yet: the studio's readings the Rust page does not say, and what it says in their place; held
/// exactly (`strict`) where the references' text was drawn.
#[derive(Default)]
struct Waiting {
    theirs: BTreeSet<Read>,
    instead: BTreeSet<Read>,
    strict: bool,
}

impl Waiting {
    fn of(shot: &str) -> Self {
        let mut waiting = Waiting { strict: cfg!(target_os = "linux"), ..Waiting::default() };
        for (s, property, words, theirs, instead) in NOT_YET_DRAWN {
            if *s == shot {
                waiting.theirs.insert(read(property, words, *theirs));
                if let Some(ours) = instead {
                    waiting.instead.insert(read(property, words, *ours));
                }
            }
        }
        waiting
    }
}

/// Every way `ours` is not `theirs` less what is `waiting`: a reading of ours twice, one of theirs we do not say there,
/// one we say that they do not, and a waiting one that is drawn, is not theirs, or is no longer said in its place.
fn differences(theirs: &BTreeSet<Read>, ours: &[Read], waiting: &Waiting) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut said = BTreeSet::new();
    for reading in ours {
        if !said.insert(reading.clone()) {
            wrong.push(format!("{} {:?} at {}: ours twice", reading.0, reading.1, common::pixels(reading.2)));
        }
    }
    let expected: BTreeSet<Read> = theirs.difference(&waiting.theirs).cloned().collect();
    for reading in expected.difference(&said) {
        let near: Vec<String> = said
            .iter()
            .filter(|(p, v, _)| *p == reading.0 && *v == reading.1)
            .map(|(_, _, b)| common::pixels(*b))
            .collect();
        wrong.push(format!(
            "{} {:?} at {}: ours at [{}]",
            reading.0,
            reading.1,
            common::pixels(reading.2),
            near.join(", ")
        ));
    }
    for reading in said.difference(&expected) {
        if waiting.instead.contains(reading) || (!waiting.strict && waiting.theirs.contains(reading)) {
            continue;
        }
        let why = if waiting.theirs.contains(reading) { "drawn now: take it off the list" } else { "not the studio's" };
        wrong.push(format!("{} {:?} at {}: {why}", reading.0, reading.1, common::pixels(reading.2)));
    }
    for reading in waiting.theirs.difference(theirs) {
        wrong.push(format!("{reading:?} is listed as not drawn yet and is not the studio's"));
    }
    for reading in waiting.instead.difference(&said) {
        if waiting.strict {
            wrong.push(format!("{reading:?} is listed as said in its place and is not: take it off the list"));
        }
    }
    wrong
}

#[test]
fn every_card_and_word_stands_where_the_studio_put_it() {
    let within = NOT_YET_DRAWN.len() <= NOT_YET_MOST;
    assert!(within, "the list of what is not drawn yet grew: {}", NOT_YET_DRAWN.len());
    let mut report = Vec::new();
    for shot in Shot::ALL {
        let (state, faces) = common::shot(shot);
        let ours = common::ours(&common::laid_out_in(shot.look(), &state, &faces));
        let theirs = common::reference(shot.name());
        let waiting = Waiting::of(shot.name());
        let wrong = differences(&theirs, &ours, &waiting);
        if !wrong.is_empty() {
            report.push(format!(
                "{}: {} of the studio's {} readings differ ({} not drawn yet):\n  {}",
                shot.name(),
                wrong.len(),
                theirs.len(),
                waiting.theirs.len(),
                wrong.join("\n  ")
            ));
        } else if waiting.strict && ours.len() + waiting.theirs.len() != theirs.len() + waiting.instead.len() {
            report.push(format!("{}: {} readings for the studio's {}", shot.name(), ours.len(), theirs.len()));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

#[test]
fn a_card_said_twice_a_word_moved_or_one_too_many_is_noticed() {
    let (state, faces) = common::scene();
    let ours = common::ours(&common::laid_out(&state, &faces));
    let theirs = common::reference("plain");
    let none = Waiting { strict: true, ..Waiting::default() };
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

    let waiting = Waiting { theirs: [card].into(), instead: BTreeSet::new(), strict: true };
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
    let main: Vec<[i32; 4]> = cards
        .iter()
        .map(|(_, _, b)| common::covering(*b))
        .filter(|b| b[1] >= 160 && b[1] < 1500 && b[0] >= 800)
        .collect();
    assert_eq!(main.iter().map(|b| b[0]).min(), Some(800), "{main:?}");
    assert_eq!(main.iter().map(|b| b[2]).max(), Some(3040), "{main:?}");
    // A card 2 × 163.254 high: its first row ends at 326.508, rounded to 327.
    assert!(main.contains(&[800, 160, 1024, 487]), "{main:?}");
    // The pool's first card, its cell twice the studio's.
    let first = state.results().0[0].name.clone();
    assert!(cards.contains(&&read("ContentDescription", &first, [144, 384, 424, 792])), "{cards:?}");
}
