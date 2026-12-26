//! The duel's table against the studio's (`fixtures/ui/duel/`): each shot's whole window and every word of it, within the
//! bounds the frame's are held to, but for a caret that blinks in the studio's window ([`common::decks::Shot::aside`]).
//! Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::{Shot, shots_of};
use neue_pages::pages::duel::duels::Duels;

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

/// The dice are a few hundred pixels of a window, lost in how much of it differs, and one in another place would be too: each
/// is held to where the studio drew it, turned as it was and reading the same.
#[test]
fn every_die_and_coin_is_where_the_studio_throws_it() {
    let mut wrong = Vec::new();
    for shot in shots().iter().filter(|s| s.name.starts_with("dice") || s.name.starts_with("chance")) {
        let (Some(theirs), scene) = (shot.studio(&shot.name), shot.scene()) else { continue };
        let felt = scene.framed.lay_out().whole("duel:table").expect("a table").map(|v| v as u32);
        let ours = scene.drawn();
        let raster = neue_specimen::page::compare_within(&theirs, &ours, felt).expect("compared");
        let stray = if scene.framed.app.held::<Duels>().is_some_and(|d| d.state().is_some_and(|s| s.chain.is_empty())) {
            STRAY
        } else {
            STRAY_UNDER_AN_ARROW
        };
        if raster.over64 > stray {
            wrong.push(format!("{}: {raster:?}", shot.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// How many pixels of the table may be far from the studio's: the edges of a letter here and there, and those of the slanted
/// arrow from a link to its target, with a coin in the air a part of a millisecond on. A die is two thousand.
const STRAY: u64 = 60;
const STRAY_UNDER_AN_ARROW: u64 = 1_500;
