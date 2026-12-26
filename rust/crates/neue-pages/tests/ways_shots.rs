//! The builder in every way it is laid out (`fixtures/ui/ways/`): on a window so narrow that its panes are layers, at another
//! size of the interface, on a phone upright and lying down at each stop of its dock, and on a tablet, each held to the
//! studio's picture, whole window and every word. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;

/// The shots the studio has yet to draw; one drawn since fails until its name is taken off.
const NOT_DRAWN: [&str; 0] = [];

#[test]
fn the_studio_has_drawn_every_way() {
    let undrawn = shots_of("ways").into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name);
    assert_eq!(undrawn.collect::<Vec<_>>(), NOT_DRAWN);
}

#[test]
fn every_way_is_as_the_studio_draws_it() {
    let only = std::env::var("NEUE_ONLY").ok();
    let shots = shots_of("ways").into_iter().filter(|s| only.as_ref().is_none_or(|only| s.name == *only));
    let wrong: Vec<String> = shots.flat_map(|shot| compare::window(&shot)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_way_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in shots_of("ways") {
        assert!(seen.insert(shot.scene().framed.drawn().sha256()), "{} is drawn as another is", shot.name);
    }
}
