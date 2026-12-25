//! The guide's reader against the studio's (`fixtures/ui/reader/`), on a made-up guide: each shot's whole window and every
//! word of it, within the bounds the frame's are held to. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;

#[test]
fn the_studio_has_drawn_every_shot() {
    let shots = shots_of("reader").into_iter();
    let undrawn: Vec<String> = shots.filter(|s| s.studio(&s.name).is_none()).map(|s| s.name).collect();
    assert!(undrawn.is_empty(), "{undrawn:?}");
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<String> = shots_of("reader").into_iter().flat_map(|shot| compare::window(&shot)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    // With `NEUE_SHOTS_OUT` naming a folder, each is kept there to be looked at.
    let mut seen = BTreeSet::new();
    for shot in shots_of("reader") {
        let drawn = shot.scene().framed.drawn();
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            let png = drawn.encode().expect("a picture");
            std::fs::write(format!("{out}/{}.png", shot.name), png).expect("kept");
        }
        assert!(seen.insert(drawn.sha256()), "{} is drawn as another is", shot.name);
    }
}
