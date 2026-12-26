//! A card's foil, its name stamped in it and the light on both (`fixtures/ui/foil/`): the builder at a desk and on a phone, a
//! card lit by the pointer and one chosen, and a card full screen, each held to the studio's picture, whole window and every
//! word. The cards are the made-up scene's with marks where a name is printed (`tools/rust/foil_scene.py`). Linux only: the
//! references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;
use neue_specimen::picture;

/// The shots the studio has yet to draw; one drawn since fails until its name is taken off.
const NOT_DRAWN: [&str; 0] = [];

#[test]
fn the_studio_has_drawn_every_foil() {
    let undrawn = shots_of("foil").into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name);
    assert_eq!(undrawn.collect::<Vec<_>>(), NOT_DRAWN);
}

#[test]
fn every_foil_is_as_the_studio_draws_it() {
    let only = std::env::var("NEUE_ONLY").ok();
    let shots = shots_of("foil").into_iter().filter(|s| only.as_ref().is_none_or(|only| s.name == *only));
    let wrong: Vec<String> = shots.flat_map(|shot| compare::window(&shot)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_foil_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in shots_of("foil") {
        assert!(seen.insert(shot.scene().framed.drawn().sha256()), "{} is drawn as another is", shot.name);
    }
}

/// How many pixels of a shot may be more than a shade from the studio's: a few of a letter's edge. A shot named here has more,
/// and why: the words beside the pointer, which these pictures leave out; the soft edges of a card turned in perspective; a
/// picture Coil had decoded for a wider box when a card asked for it, which is a race of its own.
const PAST: [(&str, usize); 6] = [
    ("lit", 700),
    ("lit-classic", 700),
    ("chosen", 700),
    ("phone-wide", 16_000),
    ("shown-tipped", 1_500),
    ("shown-turned", 1_500),
];

#[test]
fn every_foil_shines_as_the_studios_does() {
    let mut wrong = Vec::new();
    for shot in shots_of("foil") {
        let Some(theirs) = shot.studio(&shot.name) else { continue };
        let ours = shot.scene().drawn();
        let far = |x, y| picture::distance(theirs.rgb(x, y), ours.rgb(x, y)) > 8;
        let past: usize = (0..ours.height()).map(|y| (0..ours.width()).filter(|x| far(*x, y)).count()).sum();
        let most = PAST.iter().find(|(name, _)| *name == shot.name).map_or(40, |(_, most)| *most);
        if past > most {
            wrong.push(format!("{}: {past} pixels, and {most} at most", shot.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
