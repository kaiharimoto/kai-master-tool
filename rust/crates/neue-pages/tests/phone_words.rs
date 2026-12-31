//! What is told or pressed on a phone is said whole and stands inside the page, with letters of their own size and twice it: figures
//! beside one another, a table's columns and the rows of a dialog go on to another line where they have no room (LATER 48, 52).
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use neue_pages::builder::Form;

fn upright(page: &str, name: &str, wide: i32, letters: f32) -> Scene {
    let shots = shots_of(page);
    let mut scene = shots.iter().find(|shot| shot.name == name).expect("the shot").scene();
    let w = &mut scene.framed;
    (w.size, w.density, w.app.font_scale) = ((wide, 740), 1.0, letters);
    w.app.builder.form = Form::Phone { tall: true };
    settle(w);
    settle(w);
    scene
}

/// None of `whole` is cut in that scene, wherever on the page it stands.
fn said_whole(page: &str, name: &str, whole: &[&str]) {
    for wide in [360, 412] {
        for letters in [1.0, 2.0] {
            let scene = upright(page, name, wide, letters);
            let cut = scene.framed.lay_out().cut_words();
            for words in whole {
                assert!(!cut.iter().any(|one| one.contains(words)), "{name}, {wide} dp, letters x{letters}: {cut:?}");
            }
        }
    }
}

/// The presses of `names` stand between the page's sides, wide enough for a finger.
fn stand_inside(page: &str, name: &str, names: &[&str]) {
    for wide in [320, 360, 412] {
        for letters in [1.0, 2.0] {
            let scene = upright(page, name, wide, letters);
            let placed = scene.framed.lay_out();
            for one in names {
                let r = placed.whole(one).unwrap_or_else(|| panic!("no {one}"));
                let inside = r[0] >= 0.0 && r[2] <= wide as f32 + 0.5 && r[2] - r[0] >= 20.0;
                assert!(inside, "{name}, {wide} dp, letters x{letters}: {one} is at {r:?}");
            }
        }
    }
}

/// B1541: a connection's *Only* and *Up* had no width at the end of its row.
#[test]
fn a_campaign_s_order_is_a_finger_s_on_a_phone() {
    let names = ["ai:campaign:only:0:0", "ai:campaign:only:0:1", "ai:campaign:up:0:1", "ai:campaign:up:1:1"];
    stand_inside("ai", "campaign-two-phone", &names);
}

/// B1543: figures and presses beside one another, with letters twice their size.
#[test]
fn figures_side_by_side_go_on_to_another_line() {
    said_whole("mapper", "library-phone", &["Counted from"]);
    said_whole("mapper", "compare-phone", &["95 %:"]);
    said_whole("reader", "copies-phone", &["Copy page"]);
    stand_inside("reader", "copies-phone", &["recovered:copy-page"]);
    // The label over its figure, and not small against it; why a card fails is whole.
    for wide in [360, 412] {
        let scene = &mut upright("rules", "genesys-drawer-phone", wide, 2.0);
        let cut = scene.framed.lay_out().cut_words();
        assert!(!cut.iter().any(|one| one.contains("Points") || one.contains("does not allow")), "{wide} dp: {cut:?}");
    }
}

/// B1543: the World's three words and their figures stand on the phone's own bar.
#[test]
fn the_world_s_bar_has_its_last_word_and_figure() {
    for wide in [360, 412] {
        let scene = upright("world", "library-evidence-phone", wide, 2.0);
        let placed = scene.framed.lay_out();
        for name in ["world:dock:switch", "world:dock:status"] {
            let (cell, figure) = (placed.whole(name).expect("its place"), placed.words_of(name).expect("its figure"));
            assert!(
                figure[2] + 2.0 <= cell[2],
                "{wide} dp: {name}'s figure ends at {figure:?}, and its place at {cell:?}"
            );
        }
    }
}

/// B1544: Prep's days, its rounds and what a decklist asks for.
#[test]
fn prep_s_lines_are_said_whole() {
    said_whole("prep", "plan-phone", &["Settle the", "Print the decklist", " days"]);
    said_whole("prep", "day-phone", &["Record", "Rounds", "Marsh Choir \u{b7}", "said "]);
    said_whole("prep", "decklist-phone", &["as on your ID", "CARD GAME ID"]);
}

/// B1545: a table of the World on a phone: how a number stands and since when, and every column's own word.
#[test]
fn the_world_s_tables_are_read_on_a_phone() {
    said_whole("world", "library-evidence-phone", &["Checked", "Stale", "Quoted", "Estimate", " 2026"]);
    said_whole("world", "app-matchups-phone", &["Against", "Games", "Rate", "range", "Their card", "Made-up"]);
}
