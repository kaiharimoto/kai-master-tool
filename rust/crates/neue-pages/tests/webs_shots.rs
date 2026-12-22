//! The Format and Siding pages and the rules a deck is judged by, against the studio's (`fixtures/ui/format/`, `siding/` and
//! `rules/`): each shot's whole window and every word of it, within the bounds the frame's are held to. A shot the studio has
//! not drawn yet is named in [`NOT_DRAWN`]; one drawn since fails until its name is taken off. Linux only: the references are
//! Linux's text.
#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;

use common::compare;
use common::decks::shots_of;

/// The shots the studio has yet to draw, by their page.
const NOT_DRAWN: &[(&str, &[&str])] = &[
    (
        "format",
        &[
            "format",
            "format-dark",
            "format-material",
            "format-phone",
            "format-lying",
            "format-tablet",
            "format-on-builder",
            "matchups",
            "matchups-dark",
            "matchups-phone",
            "format-empty",
            "format-empty-phone",
            "switch",
            "switch-narrow",
        ],
    ),
    (
        "siding",
        &[
            "siding",
            "siding-dark",
            "siding-material",
            "siding-phone",
            "siding-lying",
            "siding-tablet",
            "siding-list",
            "siding-extra",
            "siding-none",
            "siding-by-name",
            "siding-by-name-phone",
            "coverage",
            "coverage-dark",
            "coverage-phone",
            "opponent",
            "opponent-phone",
            "siding-unsaved",
            "siding-alone",
            "choose",
            "choose-dark",
            "choose-phone",
        ],
    ),
    (
        "rules",
        &[
            "legality",
            "legality-dark",
            "legality-phone",
            "genesys",
            "genesys-drawer",
            "genesys-drawer-material",
            "genesys-drawer-phone",
            "genesys-drawer-lying",
            "genesys-day",
        ],
    ),
];

#[test]
fn every_shot_the_studio_has_not_drawn_is_named_and_no_other() {
    for (page, not_drawn) in NOT_DRAWN {
        let undrawn = shots_of(page).into_iter().filter(|shot| shot.studio(&shot.name).is_none());
        let names: Vec<String> = undrawn.map(|shot| shot.name).collect();
        assert_eq!(names, *not_drawn, "{page}");
    }
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let shots = NOT_DRAWN.iter().flat_map(|(page, _)| shots_of(page));
    let wrong: Vec<String> = shots.flat_map(|shot| compare::window(&shot)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shot_of_the_list_is_a_state_of_its_own() {
    for (page, _) in NOT_DRAWN {
        let mut seen = BTreeSet::new();
        for shot in shots_of(page) {
            let drawn = shot.scene().framed.drawn();
            assert!(seen.insert(drawn.sha256()), "{page}: {} is drawn as another is", shot.name);
        }
    }
}
