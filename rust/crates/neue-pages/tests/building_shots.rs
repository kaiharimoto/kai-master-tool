//! The pool's lists and filters, the search pop-out, a card opened large and the deck's questions against the studio's pictures
//! of them (`fixtures/ui/building/`): each shot's whole window and every word of it, within the bounds the frame's are held
//! to. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::compare;
use common::decks::shots_of;

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let shots = shots_of("building");
    let wrong: Vec<String> = shots.iter().flat_map(compare::window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_studio_has_drawn_every_one() {
    let undrawn = |shot: &&common::decks::Shot| shot.studio(&shot.name).is_none();
    let names: Vec<String> = shots_of("building").iter().filter(undrawn).map(|shot| shot.name.clone()).collect();
    assert!(names.is_empty(), "{names:?}");
}
