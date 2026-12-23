//! The Present page, its editor, its show and the presenter's view against the studio's (`fixtures/ui/present/`): each shot's
//! whole window and every word of it, within the bounds the frame's are held to. The slides themselves are held closer by
//! `tests/slides.rs`. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;

/// The shots the studio has yet to draw; one drawn since fails until its name is taken off.
const NOT_DRAWN: &[&str] = &[];

#[test]
fn the_studio_has_drawn_every_shot() {
    let undrawn = shots_of("present").into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name);
    assert_eq!(undrawn.collect::<Vec<_>>(), NOT_DRAWN);
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<String> = shots_of("present").iter().flat_map(compare::window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in shots_of("present") {
        assert!(seen.insert(shot.scene().framed.drawn().sha256()), "{} is drawn as another is", shot.name);
    }
}
