//! Every control of a bar or a row that has many is whole in a small window, at the letters' own size and a third larger: as
//! wide as it is in a large one. What a fixed width decided did not know how large the letters are (B951 to B955).
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use neue_kit::layout::{Placed, Property};
use neue_pages::builder::Form;

/// A studio's scene in a window `wide` dp wide.
fn sized(scene: &mut Scene, wide: i32, letters: f32) -> Placed {
    // The app's own words, and not the picture's.
    neue_pages::places::as_the_studio(false);
    let window = &mut scene.framed;
    (window.size, window.density, window.app.font_scale) = ((wide, 720), 1.0, letters);
    window.app.builder.form = Form::Desk;
    drop(window.lay_out());
    settle(window);
    settle(window);
    window.lay_out()
}

/// What of `names` is narrower in some window than in a large one.
fn cut(scene: &mut Scene, names: &[&str]) -> Vec<String> {
    let across = |placed: &Placed, name: &str| placed.press_at(name).map_or(-1.0, |r| r[2] - r[0]);
    let mut out = Vec::new();
    // At the letters' own size: with larger ones a large window may cut them too.
    let large = sized(scene, 1_920, 1.0);
    for letters in [1.0, 1.3] {
        // What stands about the words is not all as large as the letters, and a glyph is the size it is.
        let grown = |name: &str| if name == "shell:full" { 1.0 } else { 1.0 + (letters - 1.0) * 0.6 };
        let whole: Vec<f32> = names.iter().map(|name| across(&large, name) * grown(name)).collect();
        for wide in (1_000..=1_920).step_by(60) {
            let placed = sized(scene, wide, letters);
            for (name, whole) in names.iter().zip(&whole) {
                let now = across(&placed, name);
                if *whole <= 0.0 || now + 1.0 < *whole {
                    out.push(format!("{wide} dp, letters {letters}: {name} is {now} of {whole}"));
                }
            }
        }
    }
    out
}

fn whole(page: &str, shot: &str, names: &[&str]) {
    whole_in(&mut scene(page, shot), names);
}

fn whole_in(scene: &mut Scene, names: &[&str]) {
    let cut = cut(scene, names);
    assert!(cut.is_empty(), "{} cut:\n{}", cut.len(), cut.join("\n"));
}

#[test]
fn the_side_column_can_be_brought_back_from_the_deck_s_row() {
    whole("building", "panes-away", &["deck:show-cards", "deck:show-column"]);
}

#[test]
fn shootout_s_results_and_trust_and_full_screen_are_in_reach() {
    whole("shootout", "ai-steps", &["shootout:results", "shootout:trust", "shell:full"]);
}

#[test]
fn the_mapper_s_turns_and_its_ways_to_show_the_boards_are_in_reach() {
    let ways = ["mapper:show:0", "mapper:show:1", "mapper:show:2", "mapper:show:3"];
    whole("mapper", "library", &[ways.as_slice(), &["mapper:side:0", "mapper:side:1", "shell:full"]].concat());
}

#[test]
fn a_token_can_be_made_from_your_site_s_settings() {
    whole("settings", "site", &["settings:site:save", "settings:site:make"]);
}

#[test]
fn ai_can_be_stopped_with_something_written_to_it() {
    whole("ai", "queue", &["ai:queue", "ai:stop"]);
}

/// Where `words` stand in a scene `wide` dp wide: how wide and how tall each of them is.
fn said(scene: &mut Scene, wide: i32, letters: f32, words: impl Fn(&str) -> bool) -> Vec<(f32, f32)> {
    let placed = sized(scene, wide, letters);
    let texts = placed.readings().into_iter().filter(|r| r.property == Property::Text && words(&r.value));
    texts.map(|r| (r.exact[2] - r.exact[0], r.exact[3] - r.exact[1])).collect()
}

fn scene(page: &str, shot: &str) -> Scene {
    shots_of(page).into_iter().find(|s| s.name == shot).expect("a shot").scene()
}

#[test]
fn a_deck_s_last_tag_is_whole() {
    let mut scene = scene("decks", "decks");
    let large = sized(&mut scene, 1_920, 1.0);
    let tags: Vec<String> = large.presses().iter().map(|(p, _)| p.name.clone()).collect();
    let tags: Vec<&str> = tags.iter().map(String::as_str).filter(|n| n.starts_with("decks:tag:")).collect();
    assert!(tags.iter().any(|t| t.starts_with("decks:tag:4:")), "a deck with five: {tags:?}");
    whole_in(&mut scene, &tags);
}

#[test]
fn the_side_deck_says_how_many_it_has_beside_the_board() {
    let mut scene = scene("siding", "siding-extra");
    for letters in [1.0, 1.3] {
        for wide in (1_000..=1_920).step_by(60) {
            let counts = said(&mut scene, wide, letters, |w| w == "15");
            assert_eq!(counts.len(), 2, "the Extra Deck's and the Side Deck's");
            assert!(
                counts.iter().all(|(across, _)| *across >= 12.0 * letters),
                "{wide} dp, letters {letters}: {counts:?}"
            );
        }
    }
}

#[test]
fn a_card_s_group_under_a_hand_is_as_tall_as_its_letters() {
    let mut scene = scene("shootout", "setup-first");
    let group = |w: &str| w.starts_with("Made-up ") && w.len() < 20;
    for letters in [1.0, 1.3] {
        let groups = said(&mut scene, 1_000, letters, group);
        assert!(!groups.is_empty(), "groups under the hand");
        assert!(groups.iter().all(|(_, tall)| *tall >= 13.9 * letters), "letters {letters}: {groups:?}");
    }
}

/// What a networked table asks can be answered on a phone, and the table left (B960).
#[test]
fn whoever_plays_on_a_phone_can_answer_and_leave() {
    let shots: [(&str, &[&str]); 2] = [
        ("guest-phone", &["duel:net:respond", "duel:net:pass", "duel:net:leave"]),
        ("asked-phone", &["duel:net:refuse", "duel:net:allow", "duel:net:leave"]),
    ];
    for (shot, names) in shots {
        let mut scene = scene("duel", shot);
        for letters in [1.0, 1.3] {
            for wide in [320, 360, 412] {
                let window = &mut scene.framed;
                (window.size, window.density, window.app.font_scale) = ((wide, 780), 1.0, letters);
                settle(window);
                let placed = window.lay_out();
                for name in names {
                    let at = placed.press_at(name).unwrap_or_else(|| panic!("{shot}: no {name}"));
                    let said = format!("{shot} at {wide} dp, letters {letters}: {name} is {at:?}");
                    // As wide as a finger's own, and in the window.
                    assert!(at[2] - at[0] >= 32.0 && at[2] <= wide as f32 && at[3] - at[1] >= 32.0, "{said}");
                }
            }
        }
    }
}

/// The second list a deck is checked against goes under the first where a phone has no room for both (B967).
#[test]
fn genesys_can_be_read_on_a_phone() {
    let mut scene = scene("rules", "genesys-drawer-phone");
    for letters in [1.0, 1.3] {
        let window = &mut scene.framed;
        (window.size, window.density, window.app.font_scale) = ((360, 780), 1.0, letters);
        settle(window);
        let at = window.lay_out().press_at("rules:genesys").expect("Genesys");
        assert!(at[2] - at[0] >= 60.0 * letters && at[2] <= 360.0, "letters {letters}: {at:?}");
    }
}
