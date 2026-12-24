//! Ai's panel against the studio's (`fixtures/ui/ai/`), from the same made-up conversations. Its face and the marks beside its
//! name are another part's (R7.8e) and are set aside. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use common::compare;
use common::decks::{Shot, shots_of};

/// The shots the studio has yet to draw, or whose window is another part's; one drawn since fails until it is taken off.
const NOT_DRAWN: [&str; 0] = [];

#[test]
fn the_studio_has_drawn_every_shot() {
    let shots = shots_of("ai").into_iter().filter(|s| s.studio(&s.name).is_none());
    assert_eq!(shots.map(|s| s.name).collect::<Vec<_>>(), NOT_DRAWN);
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    // Your desk on the phone (`desk*`) is `neue_pages::remote`'s, whose own tests are to hold it to these pictures.
    let shots: Vec<Shot> = shots_of("ai").into_iter().filter(|shot| !shot.name.starts_with("desk")).collect();
    let touched = |shot: &&Shot| shot.arg("touch").is_some();
    let desk = shots.iter().filter(|shot| !touched(shot)).flat_map(compare::window);
    let wrong: Vec<String> = desk.chain(shots.iter().filter(touched).flat_map(compare::panel)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
