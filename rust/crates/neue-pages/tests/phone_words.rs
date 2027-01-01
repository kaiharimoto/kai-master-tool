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

/// What `page`'s scene shows on a tablet lying down, with letters twice their size.
fn on_a_tablet(page: &str, name: &str) -> Scene {
    let shots = shots_of(page);
    let mut scene = shots.iter().find(|shot| shot.name == name).expect("the shot").scene();
    let w = &mut scene.framed;
    (w.size, w.density, w.app.font_scale) = ((1280, 780), 1.0, 2.0);
    w.app.builder.form = Form::Tablet;
    w.app.update_settings(|s| s.ai.enabled = true);
    settle(w);
    settle(w);
    scene
}

/// B1567: the last of what is offered on an empty desktop stood across the taskbar's words on a tablet with large letters.
#[test]
fn an_empty_desktop_s_ways_stand_over_the_taskbar() {
    for name in ["none", "fresh-tablet"] {
        let placed = on_a_tablet("world", name).framed.lay_out();
        let bar = placed.whole("world:apps").expect("the taskbar")[1];
        for i in 0..3 {
            let way = placed.whole(&format!("world:suggest:{i}")).expect("what is offered");
            assert!(way[3] <= bar + 0.5, "{name}: way {i} ends at {}, and the taskbar begins at {bar}", way[3]);
        }
    }
}

/// B1567: the last word of the log's head was "C\u{2026}" there.
#[test]
fn the_log_s_head_says_its_words_whole_on_a_tablet() {
    let placed = on_a_tablet("duel", "ai-seat").framed.lay_out();
    let cut = placed.cut_words();
    assert!(!cut.iter().any(|one| ["Combos", "Thinking", "Catch up"].contains(&one.as_str())), "{cut:?}");
    let combos = placed.whole("duel:combos").expect("Combos");
    assert!(combos[2] <= 1280.0 && combos[2] - combos[0] > 100.0, "{combos:?}");
    // The way to answer a chain had no room beside the way not to.
    let placed = on_a_tablet("duel", "ai-foot").framed.lay_out();
    let respond = placed.whole("duel:log:respond").expect("Respond");
    assert!(respond[2] <= 1280.0 && respond[2] - respond[0] > 60.0, "{respond:?}");
}
