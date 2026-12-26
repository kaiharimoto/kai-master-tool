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

/// Its last numbers were off a phone's side (B967).
#[test]
fn every_number_of_a_stress_test_is_on_a_phone_s_page() {
    for letters in [1.0, 1.3] {
        let mut scene = scene("mapper", "stress-phone");
        let window = &mut scene.framed;
        (window.size, window.density, window.app.font_scale) = ((360, 1_600), 1.0, letters);
        settle(window);
        let placed = window.lay_out();
        let read = placed.readings();
        let kept: Vec<_> = read.iter().filter(|r| r.value.starts_with("kept by ")).collect();
        assert!(kept.len() >= 3, "letters {letters}: {}", kept.len());
        for r in kept {
            let [left, top, right, bottom] = r.exact;
            let one = bottom - top < 24.0 * letters;
            assert!(right <= 344.5 && right - left > 60.0 && one, "letters {letters}: {:?} at {:?}", r.value, r.exact);
        }
    }
}

/// The same scene on a tablet held upright.
fn upright(scene: &mut Scene, wide: i32, letters: f32) -> Placed {
    neue_pages::places::as_the_studio(false);
    let window = &mut scene.framed;
    (window.size, window.density, window.app.font_scale) = ((wide, wide * 8 / 5), 1.0, letters);
    window.app.builder.form = Form::Tablet;
    drop(window.lay_out());
    settle(window);
    settle(window);
    window.lay_out()
}

/// How wide the words that begin with `words` are.
fn words_wide(placed: &Placed, words: &str) -> Option<f64> {
    let read = placed.readings();
    read.iter().find(|r| r.property == Property::Text && r.value.starts_with(words)).map(|r| {
        let [left, _, right, _] = r.exact;
        f64::from(right - left)
    })
}

#[test]
fn what_a_set_leaves_and_a_starter_s_name_are_read_on_an_upright_tablet() {
    for (shot, words) in [("stress", "The other seat holds"), ("starters", "Made-up")] {
        for wide in [600, 800] {
            for letters in [1.0, 1.3] {
                let mut scene = scene("mapper", shot);
                let placed = upright(&mut scene, wide, letters);
                let across = words_wide(&placed, words).unwrap_or(0.0);
                assert!(across > 100.0, "{shot}, {wide} dp, letters {letters}: {across}");
                assert_eq!(placed.press_at("mapper:close"), None, "nothing beside the list");
            }
        }
    }
}

#[test]
fn a_matchup_s_deck_is_named_on_an_upright_tablet() {
    for letters in [1.0, 1.3] {
        let mut scene = scene("format", "matchups");
        let placed = upright(&mut scene, 800, letters);
        let across = words_wide(&placed, "Marsh Choir").unwrap_or(0.0);
        assert!(across > 60.0, "letters {letters}: {across}");
    }
}

#[test]
fn which_hand_is_asked_about_is_read_over_how_far_the_session_has_come() {
    for wide in [600, 800] {
        for letters in [1.0, 1.3] {
            let mut scene = scene("shootout", "trial");
            let placed = upright(&mut scene, wide, letters);
            let across = words_wide(&placed, "G").unwrap_or(0.0);
            assert!(across > 100.0, "{wide} dp, letters {letters}: {across}");
        }
    }
}

#[test]
fn what_is_looked_for_to_put_on_a_list_has_room_on_an_upright_tablet() {
    // At 900 dp the search by itself has its three panes, and one that adds to a list has not the room.
    for (wide, letters) in [(800, 1.0), (800, 1.3), (900, 1.0)] {
        let mut scene = scene("building", "studio-list");
        let placed = upright(&mut scene, wide, letters);
        let field = placed.press_at("studio:query").expect("the search");
        assert!(field[2] - field[0] > 300.0, "letters {letters}: {field:?}");
    }
}

#[test]
fn every_way_to_sync_is_in_reach_on_an_upright_tablet() {
    let last = |scene: &mut Scene, wide: i32| {
        let at = upright(scene, wide, 1.3).press_at("settings:sync:place:3").expect("the last way");
        at[2] - at[0]
    };
    let mut scene = scene("settings", "sync");
    let whole = last(&mut scene, 1_280);
    for wide in [600, 800, 900, 1_000] {
        assert!(last(&mut scene, wide) + 1.0 > whole, "{wide} dp: of {whole}");
    }
}

#[test]
fn a_slide_has_room_between_its_panes_on_an_upright_tablet() {
    let mut scene = scene("present", "editor");
    let placed = upright(&mut scene, 800, 1.0);
    let notes = placed.press_at("present:notes").expect("the notes under the slide");
    assert!(notes[2] - notes[0] > 300.0, "{notes:?}");
    let closer = placed.press_at("present:zoom:in").expect("closer");
    assert!(closer[2] - closer[0] > 20.0, "{closer:?}");
}

#[test]
fn a_web_s_deck_is_named_in_the_bar_of_an_upright_tablet() {
    for letters in [1.0, 1.3] {
        let mut scene = scene("format", "switch");
        let placed = upright(&mut scene, 800, letters);
        let name = placed.press_at("action:deck-name").expect("the name");
        assert!(name[2] - name[0] > 60.0, "letters {letters}: {name:?}");
    }
}

#[test]
fn what_stands_at_the_taskbar_s_right_end_is_never_pushed_off_it() {
    for (shot, names) in [("thoughts", ["world:ai"].as_slice()), ("notices", &["world:notices"])] {
        for letters in [1.0, 1.3] {
            let mut scene = scene("world", shot);
            let large = upright(&mut scene, 1_280, letters);
            let small = upright(&mut scene, 800, letters);
            for name in names {
                let [now, then] = [&small, &large].map(|placed| placed.press_at(name).expect(name));
                let enough = if *name == "world:ai" { 40.0 } else { then[2] - then[0] - 1.0 };
                // Saying little, Ai's cell is no wider than what it says: the apps have the rest.
                assert!(*name != "world:ai" || now[2] - now[0] < 236.0, "{shot}, letters {letters}: {now:?}");
                assert!(now[2] <= 800.0 && now[2] - now[0] >= enough, "{shot}, letters {letters}: {now:?}, {then:?}");
            }
        }
    }
}

#[test]
fn which_turn_a_plan_is_for_is_read_on_an_upright_tablet() {
    for letters in [1.0, 1.15, 1.3] {
        let mut scene = scene("siding", "siding");
        let across = words_wide(&upright(&mut scene, 800, letters), "Going second").expect("a turn");
        assert!(across > 80.0 * f64::from(letters), "letters {letters}: {across}");
    }
}

#[test]
fn the_side_column_is_brought_back_and_every_switch_reached_on_a_small_upright_tablet() {
    let mut scene = scene("building", "panes-away");
    let placed = upright(&mut scene, 600, 1.3);
    let wide = |placed: &Placed, name: &str| placed.press_at(name).map_or(-1.0, |r| r[2] - r[0]);
    assert!(wide(&placed, "deck:show-column") > 60.0 && wide(&placed, "deck:show-cards") > 60.0);
    scene.framed.app.scrolls.insert("scroll:across:deck".into(), 10_000.0);
    let placed = scene.framed.lay_out();
    assert!(wide(&placed, "deck:side") > 12.0, "{:?}", placed.press_at("deck:side"));
}

#[test]
fn a_setting_is_looked_for_beside_ai_on_a_small_upright_tablet() {
    for letters in [1.0, 1.3] {
        let mut scene = scene("settings", "ai-connections");
        let placed = upright(&mut scene, 600, letters);
        for name in ["settings:find", "settings:topics"] {
            let at = placed.press_at(name).expect(name);
            assert!(at[2] - at[0] > 60.0, "letters {letters}: {name} at {at:?}");
        }
    }
}

/// A page was left 150 dp of a tablet 600 dp wide, and 24 of one 800 wide where the panel had been drawn out on a larger one.
#[test]
fn ai_s_panel_leaves_a_page_a_phone_s_width_or_has_it_all() {
    let panel = |scene: &mut Scene, wide| {
        let placed = upright(scene, wide, 1.0);
        placed.whole("spot:chessy.panel").expect("the panel")
    };
    let mut scene = scene("settings", "ai-connections");
    for drawn_out in [400.0, 720.0] {
        scene.framed.app.update_settings(|s| s.ai.panel_width = drawn_out);
        let at = panel(&mut scene, 600);
        assert!(at[0] <= 64.0 && at[2] >= 600.0, "it has the page: {at:?}");
        let at = panel(&mut scene, 800);
        assert!(at[0] >= 48.0 + 320.0 && at[2] - at[0] >= 320.0, "a page beside it: {at:?}");
    }
}
