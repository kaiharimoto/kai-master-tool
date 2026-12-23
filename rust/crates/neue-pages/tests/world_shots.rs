//! The World's page against the studio's (`fixtures/ui/world/`): each shot's whole window and every word of it, within the
//! bounds the frame's are held to. What of a window is judged, where that is not the whole of it, is said by
//! [`common::decks::Shot::parts`]. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use common::compare;
use common::decks::{Shot, shots_of};

/// Whether a shot is of what is here: the boards stand in the Browser, which is R7.6c's.
fn here(shot: &Shot) -> bool {
    shot.arg("world-app").is_none()
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let shots = shots_of("world").into_iter().filter(here);
    let wrong: Vec<String> = shots.flat_map(|shot| compare::window(&shot)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_scene_is_drawn() {
    // With `NEUE_SHOTS_OUT` naming a folder, each is kept there to be looked at.
    for shot in shots_of("world").into_iter().filter(here) {
        let drawn = shot.scene().framed.drawn();
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            std::fs::write(format!("{out}/{}.png", shot.name), drawn.encode().expect("a picture")).expect("kept");
        }
    }
}
