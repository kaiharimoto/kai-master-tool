//! The duel's table against the studio's (`fixtures/ui/duel/`): each shot's whole window and every word of it, within the
//! bounds the frame's are held to. The dice and the coin that rest beside each field are not here yet (R7.3d), and only there
//! is a shot set aside ([`common::decks::Shot::aside`]). Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::{Shot, shots_of};

fn shots() -> Vec<Shot> {
    shots_of("duel")
}

#[test]
fn the_studio_has_drawn_every_shot() {
    let undrawn: Vec<String> = shots().into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name).collect();
    assert!(undrawn.is_empty(), "{undrawn:?}");
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<String> = shots().iter().flat_map(compare::window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in shots() {
        assert!(seen.insert(shot.scene().drawn().sha256()), "{} is drawn as another is", shot.name);
    }
}
