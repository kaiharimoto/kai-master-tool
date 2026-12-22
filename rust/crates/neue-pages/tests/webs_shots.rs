//! The Format and Siding pages and the rules a deck is judged by, against the studio's (`fixtures/ui/format/`, `siding/` and
//! `rules/`): each shot's whole window and every word of it, within the bounds the frame's are held to. What of a
//! window is judged, where that is not the whole of it, is said by [`common::decks::Shot::parts`]. Linux only: the references
//! are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;

/// The pages.
const PAGES: [&str; 3] = ["format", "siding", "rules"];

#[test]
fn the_studio_has_drawn_every_shot() {
    for page in PAGES {
        let undrawn: Vec<String> =
            shots_of(page).into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name).collect();
        assert!(undrawn.is_empty(), "{page}: {undrawn:?}");
    }
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let shots = PAGES.into_iter().flat_map(shots_of);
    let wrong: Vec<String> = shots.flat_map(|shot| compare::window(&shot)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    for page in PAGES {
        let mut seen = BTreeSet::new();
        for shot in shots_of(page) {
            let drawn = shot.scene().framed.drawn();
            assert!(seen.insert(drawn.sha256()), "{page}: {} is drawn as another is", shot.name);
        }
    }
}
