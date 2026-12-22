//! The Decks page, what the builder's bar opens and the deck's own picture against the studio's (`fixtures/ui/decks/`): each
//! shot's whole window and every word of it, and the deck's picture pixel by pixel, within the bounds the frame's are held
//! to. A shot the studio has not drawn yet is named in [`NOT_DRAWN`]; one drawn since fails until its name is taken off.
//! Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::{Shot, shots};
use neue_specimen::picture::Picture;

/// The shots the studio has yet to draw.
const NOT_DRAWN: &[&str] = &[];

/// The shots of something not brought over whole yet: a deck's versions say the games played at each, which are read from
/// Prep's ledger (R7.4b). Each must still differ, so one that has come right is taken off.
const WAITING: &[&str] = &["versions", "versions-phone"];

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
    let undrawn = |shot: &Shot| files(shot).iter().any(|name| shot.studio(name).is_none());
    let names: Vec<String> = shots().into_iter().filter(undrawn).map(|shot| shot.name).collect();
    assert_eq!(names, NOT_DRAWN);
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let mut wrong = Vec::new();
    for shot in shots().iter().filter(|shot| !shot.of_the_deck()) {
        let differs = compare::window(shot);
        if !WAITING.contains(&shot.name.as_str()) {
            wrong.extend(differs);
        } else if differs.is_empty() {
            wrong.push(format!("{} is as the studio draws it: take it off WAITING", shot.name));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_picture_of_the_deck_is_as_the_studio_draws_it() {
    let mut wrong = Vec::new();
    for shot in shots().iter().filter(|shot| shot.of_the_deck()) {
        let theirs: Vec<_> = files(shot).iter().map(|name| shot.studio(name)).collect();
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
            wrong.extend(compare::past(&theirs, &ours, area, true).map(|why| format!("{} {shape}: {why}", shot.name)));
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
