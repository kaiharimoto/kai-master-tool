//! The Decks page, what the builder's bar opens and the deck's own picture against the studio's (`fixtures/ui/decks/`): each
//! shot's whole window and every word of it, and the deck's picture pixel by pixel, within the bounds the frame's are held
//! to. A shot the studio has not drawn yet is named in [`NOT_DRAWN`]; one drawn since fails until its name is taken off.
//! Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::decks::{Shot, folder, shots, studio};
use common::{Read, covering, milli, ours, pixels, semantics_at};
use neue_specimen::page;
use neue_specimen::picture::Picture;

/// The shots the studio has yet to draw.
const NOT_DRAWN: &[&str] = &[
    "decks",
    "decks-dark",
    "decks-material",
    "decks-empty",
    "decks-phone",
    "decks-phone-360",
    "decks-lying",
    "decks-tablet",
    "versions",
    "versions-phone",
    "qr",
    "qr-dark",
    "qr-phone",
    "export",
    "history",
    "crop-empty",
    "crop",
    "crop-dark",
    "crop-phone",
    "picture",
    "picture-dark",
    "picture-groups",
    "picture-bands",
];

/// What the studio's files of a shot are called.
fn files(shot: &Shot) -> Vec<String> {
    if shot.of_the_deck() {
        ["picture", "list"].map(|shape| format!("{}-deckshot-{shape}", shot.name)).into()
    } else {
        vec![shot.name.clone()]
    }
}

#[test]
fn every_shot_the_studio_has_not_drawn_is_named_and_no_other() {
    let undrawn = |shot: &Shot| files(shot).iter().any(|name| studio(name).is_none());
    let names: Vec<String> = shots().into_iter().filter(undrawn).map(|shot| shot.name).collect();
    assert_eq!(names, NOT_DRAWN);
}

/// Whether a word is a time or a day, which the studio's say of the moment they are shot.
fn dated(words: &str) -> bool {
    let day = |part: &str| part.len() == 10 && part.bytes().filter(|b| *b == b'-').count() == 2;
    words == "Just now" || words.contains(" ago") || words.split(' ').any(day)
}

/// How `ours` is drawn against `theirs` within `area`; words where it is past the bound.
fn past(theirs: &Picture, ours: &Picture, area: [i32; 4], whole: bool) -> Option<String> {
    let raster = page::compare_within(theirs, ours, area.map(|v| v as u32)).expect("compared");
    let within = if whole { raster.within_bound() } else { raster.element_within_bound() };
    (!within).then(|| format!("{area:?}: {raster:?}"))
}

fn window(shot: &Shot) -> Vec<String> {
    let Some(theirs) = studio(&shot.name) else { return Vec::new() };
    let scene = shot.scene();
    let size = scene.framed.size;
    let edge = milli([size.0, size.1, size.0, size.1]);
    let shows = |r: &Read| r.2[0] < r.2[2] && r.2[1] < r.2[3] && !dated(&r.1);
    let within = |(property, words, b): Read| (property, words, [0, 1, 2, 3].map(|i| b[i].clamp(0, edge[i])));
    let read = |all: Vec<Read>| -> BTreeSet<Read> { all.into_iter().map(within).filter(shows).collect() };
    let semantics = semantics_at(&folder().join(format!("{}.semantics.jsonl", shot.name)));
    let (kotlin, rust) = (read(semantics.into_iter().collect()), read(ours(&scene.framed.lay_out())));
    let said = |who: &str, r: &Read| format!("{}: {who} {} {:?} at {}", shot.name, r.0, r.1, pixels(r.2));
    let mut wrong: Vec<String> = kotlin.difference(&rust).map(|r| said("the studio has", r)).collect();
    wrong.extend(rust.difference(&kotlin).map(|r| said("we have", r)));
    let drawn = scene.framed.drawn();
    // zlib is the platform's, so a code's modules are not the studio's: only the words round it are held to them.
    if !shot.name.starts_with("qr") {
        wrong.extend(past(&theirs, &drawn, [0, 0, size.0, size.1], true).map(|why| format!("{}: {why}", shot.name)));
    }
    let words = kotlin.iter().filter(|r| r.0 == "Text");
    wrong.extend(
        words.filter_map(|r| past(&theirs, &drawn, covering(r.2), false)).map(|w| format!("{}: {w}", shot.name)),
    );
    wrong
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<String> = shots().iter().filter(|shot| !shot.of_the_deck()).flat_map(window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_picture_of_the_deck_is_as_the_studio_draws_it() {
    let mut wrong = Vec::new();
    for shot in shots().iter().filter(|shot| shot.of_the_deck()) {
        let theirs: Vec<_> = files(shot).iter().map(|name| studio(name)).collect();
        if theirs.iter().all(Option::is_none) {
            continue;
        }
        for ((shape, png), theirs) in shot.pictures().into_iter().zip(theirs) {
            let Some(theirs) = theirs else { continue };
            let ours = Picture::decode(&png).expect("a picture");
            let (size, their_size) = ((ours.width(), ours.height()), (theirs.width(), theirs.height()));
            if size != their_size {
                wrong.push(format!("{} {shape}: {size:?} for the studio's {their_size:?}", shot.name));
                continue;
            }
            // Under the line that says the day.
            let area = [0, 520, size.0 as i32, size.1 as i32];
            wrong.extend(past(&theirs, &ours, area, true).map(|why| format!("{} {shape}: {why}", shot.name)));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in shots().iter().filter(|shot| !shot.of_the_deck()) {
        let drawn = shot.scene().framed.drawn();
        assert!(seen.insert(drawn.sha256()), "{} is drawn as another is", shot.name);
    }
}
