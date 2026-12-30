//! The life points, the phases and End turn beside the duel's table, at Android's largest letters (B1241).
use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use neue_kit::kit::Role;
use neue_kit::layout::{Property, Reading};
use neue_pages::builder::Form;

const NOW: &str = "duel:phase:now";

/// The column's words, each with its role and its line's height.
const WORDS: [(&str, Role, f32); 15] = [
    ("8000", Role::Title, 28.0),
    ("6500", Role::Title, 28.0),
    ("Rival", Role::Label, 16.0),
    ("Player 1", Role::Label, 16.0),
    ("Thinking", Role::Label, 16.0),
    ("Turn 1", Role::Label, 16.0),
    ("Next", Role::Label, 16.0),
    ("Main 1…", Role::TextMedium, 20.0),
    ("End turn", Role::Text, 20.0),
    ("Draw", Role::Text, 20.0),
    ("Standby", Role::Text, 20.0),
    ("Main 1", Role::TextMedium, 20.0),
    ("Battle", Role::Text, 20.0),
    ("Main 2", Role::Text, 20.0),
    ("End", Role::Text, 20.0),
];

fn scene_in(shot: &str, form: Form, size: (i32, i32), letters: f32) -> Scene {
    let shot = shots_of("duel").into_iter().find(|s| s.name == shot).expect(shot);
    let mut scene = shot.scene();
    neue_pages::places::as_the_studio(false);
    let window = &mut scene.framed;
    (window.size, window.density, window.app.font_scale) = (size, 1.0, letters);
    window.app.builder.form = form;
    window.app.scrolls.clear();
    window.app.update_settings(|s| s.text_scale = Some(1.0));
    settle(window);
    settle(window);
    scene
}

fn over(a: [f32; 4], b: [f32; 4]) -> bool {
    a[1] + 1.0 < b[3] && b[1] + 1.0 < a[3] && a[0] + 1.0 < b[2] && b[0] + 1.0 < a[2]
}

/// The column cannot grow: its words are as large as it has room for, none cut across or at its foot, and End turn and the phase now
/// are a finger's to press on every form. A phone lying down that has no room for the phase next leaves it to the phase now's menu.
#[test]
fn the_life_points_the_phases_and_end_turn_are_whole_at_larger_letters() {
    let (upright, lying) = (Form::Phone { tall: true }, Form::Phone { tall: false });
    let mut wrong = Vec::new();
    for (form, size) in [
        (upright, (360, 740)),
        (lying, (740, 360)),
        (lying, (800, 360)),
        (lying, (640, 360)),
        (lying, (844, 390)),
        (lying, (914, 411)),
        (Form::Tablet, (600, 960)),
        (Form::Tablet, (800, 1280)),
        (Form::Tablet, (960, 600)),
        (Form::Tablet, (1280, 800)),
    ] {
        // At their own size, on a phone lying down: End turn was cut in half there (B1257).
        let own = (form == lying).then_some(1.0);
        for letters in own.into_iter().chain([1.3, 1.5, 2.0]) {
            let scene = scene_in("field", form, size, letters);
            let page = scene.framed.lay_out();
            let kit = scene.framed.kit().with_text(1.0);
            let at = format!("{form:?} {size:?} x{letters}");
            let column = page.press_at("duel:score:0").expect("the life points")[0];
            let all = page.readings();
            let said = |word: &str| {
                let here = |r: &&Reading| r.property == Property::Text && r.value == word;
                all.iter().find(|r| here(r) && (r.exact[0] - column).abs() < 1.0).map(|r| r.exact)
            };
            let short = page.press_at(NOW).is_some();
            let phases: &[&str] = if short {
                &["Main 1…"]
            } else {
                &["Draw", "Standby", "Main 1", "Battle", "Main 2", "End", "Turn 1"]
            };
            for word in ["8000", "6500", "Rival", "Player 1", "Thinking", "End turn"].iter().chain(phases) {
                if said(word).is_none() {
                    wrong.push(format!("{at}: nothing says {word}"));
                }
            }
            for (word, role, line) in WORDS {
                let Some(b) = said(word) else { continue };
                // How many times its size it is by its width, which its height has to be too: cut either way they part.
                let (wide, tall) = ((b[2] - b[0]) / kit.width_of(word, role) as f32, (b[3] - b[1]) / line);
                if (wide - tall).abs() > 0.09 || wide.min(tall) < 0.94 || b[2] > size.0 as f32 {
                    wrong.push(format!("{at}: {word} is {wide} by {tall}, {b:?}"));
                }
                for (other, ..) in WORDS.iter().filter(|(x, ..)| *x != word) {
                    if said(other).is_some_and(|x| over(x, b)) {
                        wrong.push(format!("{at}: {word} lies over {other}"));
                    }
                }
            }
            for name in ["duel:phase:end", if short { NOW } else { "duel:phase:0" }] {
                let b = page.press_at(name).expect("its box");
                if b[2] - b[0] < 48.0 || b[3] - b[1] < 20.0 {
                    wrong.push(format!("{at}: {name} is {b:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// B1376: a pile's count had the room of its letters, and at the largest hid the card's back, and itself, on a phone lying down; and at
/// their own size the other player's Decks said nothing. It covers half the pile at most, whole, at both ends of the table.
#[test]
fn a_piles_count_leaves_its_card_in_sight_at_larger_letters() {
    let mut wrong = Vec::new();
    for size in [(640, 360), (800, 360), (844, 390), (914, 411)] {
        for letters in [1.0, 1.3, 2.0] {
            let mut scene = scene_in("field", Form::Phone { tall: false }, size, letters);
            // As fine as a phone's screen: a hair too wide is one there.
            (scene.framed.size, scene.framed.density) = ((size.0 * 2, size.1 * 2), 2.0);
            settle(&mut scene.framed);
            settle(&mut scene.framed);
            let page = scene.framed.lay_out();
            let kit = scene.framed.kit().with_text(1.0);
            let all = page.readings();
            for (seat, pile) in (0..2).flat_map(|seat| ["Deck", "Extra Deck", "GY"].map(|pile| (seat, pile))) {
                let at = format!("{size:?} x{letters}: {seat}'s {pile}");
                let b = page.whole(&format!("duel:pile:{seat}:{pile}")).expect("a pile");
                let inside = |e: [f32; 4]| e[0] >= b[0] && e[1] >= b[1] - 1.0 && e[2] <= b[2] && e[3] <= b[3] + 1.0;
                let said = |r: &&Reading| r.property == Property::Text && inside(r.exact);
                let Some((count, e)) = all.iter().find(said).map(|r| (r.value.as_str(), r.exact)) else {
                    wrong.push(format!("{at} says nothing in {b:?}"));
                    continue;
                };
                assert!(count.parse::<i32>().is_ok(), "{at}: {count}");
                let (wide, tall) = (e[2] - e[0], e[3] - e[1]);
                // At its own size at least, 16 dp high; larger only where it leaves half its card in sight.
                if tall < 32.0 || tall > (b[3] - b[1]).max(64.0) / 2.0 + 1.0 {
                    wrong.push(format!("{at}: {count} is {tall} high in {b:?}"));
                }
                // Figures with less than their room are not drawn.
                let own = kit.width_of(count, Role::Label) as f32;
                if wide < own || wide < own * tall / 32.0 - 1.5 {
                    wrong.push(format!("{at}: {count} is cut: {wide} of {own} at {tall} high, in {b:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// The name of an empty GY too, the shortest there is: where the table has less room beside larger letters it was a hair too wide for
/// the other seat's, and was not drawn.
#[test]
fn an_empty_gy_is_named_whole_at_larger_letters() {
    for size in [(640, 360), (800, 360), (844, 390), (914, 411)] {
        for letters in [1.0, 1.3, 2.0] {
            let mut scene = scene_in("opening", Form::Phone { tall: false }, size, letters);
            (scene.framed.size, scene.framed.density) = ((size.0 * 2, size.1 * 2), 2.0);
            settle(&mut scene.framed);
            settle(&mut scene.framed);
            let own = scene.framed.kit().with_text(1.0).width_of("GY", Role::Label) as f32;
            let all = scene.framed.lay_out().readings();
            let named: Vec<f32> =
                all.iter().filter(|r| r.value == "GY").map(|r| r.exact[2] - r.exact[0]).filter(|w| *w >= own).collect();
            assert_eq!(named.len(), 2, "{size:?} x{letters}: {named:?} of {own}");
        }
    }
}
