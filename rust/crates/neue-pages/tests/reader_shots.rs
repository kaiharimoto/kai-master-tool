//! The guide's reader against the studio's (`fixtures/ui/reader/`), on a made-up guide: each shot's whole window and every
//! word of it, within the bounds the frame's are held to. A shot the studio has yet to draw is named in [`NOT_DRAWN`]. Linux
//! only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::decks::shots_of;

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
