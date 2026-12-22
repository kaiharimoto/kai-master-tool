//! The Format, Siding and Prep pages and the rules a deck is judged by, against the studio's (`fixtures/ui/format/`,
//! `siding/`, `prep/` and `rules/`): each shot's whole window and every word of it, within the bounds the frame's are held
//! to. What of a window is judged, where that is not the whole of it, is said by [`common::decks::Shot::parts`]. A shot the
//! studio has yet to draw is named in [`NOT_DRAWN`]. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;

/// The pages.
const PAGES: [&str; 4] = ["format", "siding", "prep", "rules"];

/// The shots the studio has yet to draw, by their page; one drawn since fails until its name is taken off.
const NOT_DRAWN: [(&str, &[&str]); 2] = [
    (
        "format",
        &["event", "event-dark", "event-material", "event-phone", "event-tablet", "event-field", "event-unplayed"],
    ),
    (
        "prep",
        &[
            "plan",
            "plan-dark",
            "plan-phone",
            "plan-lying",
            "plan-tablet",
            "practice",
            "practice-dark",
            "practice-material",
            "practice-phone",
            "ledger",
            "ledger-phone",
            "drills",
            "drills-dark",
            "drills-phone",
            "drills-lying",
            "decklist",
            "decklist-phone",
            "day",
            "day-dark",
            "day-phone",
            "none",
            "none-phone",
        ],
    ),
];

#[test]
fn the_studio_has_drawn_every_shot() {
    for page in PAGES {
        let undrawn: Vec<String> =
            shots_of(page).into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name).collect();
        let waited = NOT_DRAWN.iter().find(|(of, _)| *of == page).map_or(&[][..], |(_, names)| names);
        assert_eq!(undrawn, waited, "{page}");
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
    // With `NEUE_SHOTS_OUT` naming a folder, each is kept there to be looked at.
    for page in PAGES {
        let mut seen = BTreeSet::new();
        for shot in shots_of(page) {
            let drawn = shot.scene().framed.drawn();
            if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
                let png = drawn.encode().expect("a picture");
                std::fs::write(format!("{out}/{page}-{}.png", shot.name), png).expect("kept");
            }
            assert!(seen.insert(drawn.sha256()), "{page}: {} is drawn as another is", shot.name);
        }
    }
}
