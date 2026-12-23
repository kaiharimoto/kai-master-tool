//! The guide's reader against the studio's (`fixtures/ui/reader/`), on a made-up guide: each shot's whole window and every
//! word of it, within the bounds the frame's are held to. A shot the studio has yet to draw is named in [`NOT_DRAWN`]. Linux
//! only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;

/// The shots the studio has yet to draw; one drawn since fails until its name is taken off.
const NOT_DRAWN: &[&str] = &[
    "cover",
    "cover-dark",
    "cover-material",
    "cover-phone",
    "cover-phone-360",
    "cover-lying",
    "at-abstract",
    "at-text",
    "at-callout",
    "at-lesson",
    "at-objectives",
    "at-cells",
    "at-cards",
    "at-engine",
    "at-line",
    "at-lanes",
    "at-board",
    "at-stepper",
    "at-odds",
    "at-chart",
    "at-worked",
    "at-formula",
    "at-ledger",
    "at-matrix",
    "at-table",
    "at-claim",
    "at-choice",
    "at-hands",
    "at-checklist",
    "at-term",
    "at-note",
    "at-lookup",
    "marked",
    "marked-phone",
    "contents-phone",
    "contents-lying",
    "suggest",
    "suggest-dark",
    "suggest-material",
    "suggest-cover",
    "suggest-phone",
    "suggest-lying",
    "suggest-outline-phone",
    "suggest-change",
    "edit",
    "edit-dark",
    "edit-cover",
    "edit-phone",
    "editor-text",
    "editor-text-phone",
    "editor-title",
    "editor-tagline",
    "editor-style",
    "editor-home",
    "editor-home-custom",
    "editor-home-dark",
    "editor-home-phone",
    "tools",
    "tools-phone",
    "update",
    "update-phone",
    "reviews",
    "reviews-dark",
    "reviews-phone",
    "reviews-lying",
    "reviews-release",
    "review-scope",
    "review-passage",
    "review-passage-phone",
    "empty",
    "empty-phone",
];

#[test]
fn the_studio_has_drawn_every_shot() {
    let shots = shots_of("reader").into_iter();
    let undrawn: Vec<String> = shots.filter(|s| s.studio(&s.name).is_none()).map(|s| s.name).collect();
    assert_eq!(undrawn, NOT_DRAWN);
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
