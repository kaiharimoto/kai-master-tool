//! The Decks page, what the builder's bar opens and the deck's own picture against the studio's (`fixtures/ui/decks/`): each
//! shot's whole window and every word of it, and the deck's picture pixel by pixel, within the bounds the frame's are held
//! to. A shot the studio has not drawn yet is named in [`NOT_DRAWN`]; one drawn since fails until its name is taken off.
//! Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::decks::{Shot, folder_of, shots};
use common::{answers, compare};
use neue_specimen::picture::Picture;

/// The shots the studio has yet to draw.
const NOT_DRAWN: &[&str] = &[];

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
    let wrong: Vec<String> = shots().iter().filter(|shot| !shot.of_the_deck()).flat_map(compare::window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// What of a picture is under the line that says the day.
fn under(ours: &Picture) -> [i32; 4] {
    [0, 520, ours.width() as i32, ours.height() as i32]
}

#[test]
fn every_picture_of_the_deck_is_as_the_studio_draws_it() {
    let mut wrong = Vec::new();
    for shot in shots().iter().filter(|shot| shot.of_the_deck()) {
        let theirs: Vec<_> = files(shot).iter().map(|name| shot.studio(name)).collect();
        if theirs.iter().all(Option::is_none) && !answers::writing() {
            continue;
        }
        for (((shape, png), theirs), name) in shot.pictures().into_iter().zip(theirs).zip(files(shot)) {
            let ours = Picture::decode(&png).expect("a picture");
            let stem = folder_of(&shot.page).join(&name);
            // One of our own is held to what it was, and Kotlin's to its bound.
            let past = |theirs: &Picture| {
                if answers::own(&stem) {
                    return answers::redrawn(theirs, &ours, under(&ours), &[]);
                }
                compare::past(theirs, &ours, under(&ours), true)
            };
            let differs = theirs.as_ref().is_none_or(|theirs| {
                let sized = (ours.width(), ours.height()) == (theirs.width(), theirs.height());
                !sized || past(theirs).is_some()
            });
            if answers::alone(&folder_of(&shot.page).join(format!("{name}.png")), differs, &ours) {
                continue;
            }
            let Some(theirs) = theirs else { continue };
            let (size, their_size) = ((ours.width(), ours.height()), (theirs.width(), theirs.height()));
            if size != their_size {
                wrong.push(format!("{} {shape}: {size:?} for the studio's {their_size:?}", shot.name));
                continue;
            }
            wrong.extend(past(&theirs).map(|why| format!("{} {shape}: {why}", shot.name)));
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
