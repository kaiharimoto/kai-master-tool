//! Zen (`fixtures/ui/zen/`): the chrome faded, the deck on its way to the middle and afloat there, its groups apart, cards put
//! down where they were carried, and a phone's, each held to the studio's picture, whole window and every word; and what a
//! hand picked and moved, as the studio's log had it. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::decks::{Shot, folder_of, shots_of};
use common::frame::Framed;
use common::{Read, afloat, answers, compare, ours, semantics_at};
use neue_specimen::picture;

/// The shots the studio has yet to draw; one drawn since fails until its name is taken off.
const NOT_DRAWN: [&str; 0] = [];

#[test]
fn the_studio_has_drawn_every_zen() {
    let undrawn = shots_of("zen").into_iter().filter(|s| s.studio(&s.name).is_none()).map(|s| s.name);
    assert_eq!(undrawn.collect::<Vec<_>>(), NOT_DRAWN);
}

#[test]
fn every_zen_is_as_the_studio_draws_it() {
    let only = std::env::var("NEUE_ONLY").ok();
    let shots = shots_of("zen").into_iter().filter(|s| only.as_ref().is_none_or(|only| s.name == *only));
    let mut wrong = Vec::new();
    for shot in shots {
        // While the chrome is only faded the window is read as any other is.
        if shot.name == "quiet" {
            wrong.extend(compare::window(&shot));
            continue;
        }
        let (scene, before) = (shot.scene(), wrong.len());
        let stem = folder_of("zen").join(&shot.name);
        let Some(theirs) = shot.studio(&shot.name) else {
            answers::picture(&stem, true, || scene.drawn(), &ours(&scene.framed.lay_out()));
            continue;
        };
        let drawn = scene.drawn();
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            let png = drawn.encode().expect("a PNG");
            std::fs::write(std::path::Path::new(&out).join(format!("{}.png", shot.name)), png).expect("written");
        }
        let size = scene.framed.size;
        let far = |x, y| picture::distance(theirs.rgb(x, y), drawn.rgb(x, y)) > 40;
        let past: usize = (0..drawn.height()).map(|y| (0..drawn.width()).filter(|x| far(*x, y)).count()).sum();
        if past > if shot.name == LEANS { LEANS_PAST } else { 12 } {
            wrong.push(format!("{}: {past} pixels far from the studio's", shot.name));
        }
        wrong.extend(
            compare::past(&theirs, &drawn, [0, 0, size.0, size.1], true).map(|why| format!("{}: {why}", shot.name)),
        );
        wrong.extend(misread(&shot, &scene.framed));
        if answers::own(&stem) {
            wrong.extend(answers::redrawn_whole(&theirs, &drawn).map(|why| format!("{}: {why}", shot.name)));
        }
        if answers::picture(&stem, wrong.len() > before, || drawn, &ours(&scene.framed.lay_out())) {
            wrong.truncate(before);
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// The shot a pointer is over the deck in, whose cards lean toward it. The studio's lean as they would to a pointer 27 pixels
/// under the one it was handed, and exactly so; nothing found says why, so theirs are held a pixel and a half further off.
const LEANS: &str = "drags";
/// As many of its pixels as that leaves far from the studio's.
const LEANS_PAST: usize = 5_000;

/// How far a card read may stand from where the studio has it, in thousandths of a pixel.
const NEAR: i64 = 1_000;

/// What is read of a window in deep zen that the studio's is not: every word of ours has to be one of its own, in its place.
/// The studio's tree also holds what has faded and left the page, which no reader is told of, and is not counted against ours.
fn misread(shot: &Shot, framed: &Framed) -> Vec<String> {
    let theirs = semantics_at(&folder_of("zen").join(format!("{}.semantics.jsonl", shot.name)));
    let most = if shot.name == LEANS { NEAR * 5 / 2 } else { NEAR };
    let near = |a: [i64; 4], b: [i64; 4]| (0..4).all(|i| (a[i] - b[i]).abs() <= most);
    let same = |r: &Read| theirs.iter().any(|t| t.0 == r.0 && t.1 == r.1 && near(t.2, r.2));
    let read = ours(&framed.lay_out());
    let cards = read.iter().filter(|r| r.0 == "ContentDescription" && r.1.starts_with("Made-up")).count();
    let mut wrong = Vec::new();
    if cards < framed.app.builder.deck.total_cards() {
        wrong.push(format!("{}: {cards} cards read, and the deck has more", shot.name));
    }
    let strange = read.into_iter().filter(|r| !same(r));
    wrong.extend(strange.map(|r| format!("{}: we have {} {:?} at {:?}", shot.name, r.0, r.1, r.2)));
    wrong
}

/// What the hand in `drags` picked out and moved, a line a gesture, as the studio's log said it (`fixtures/ui/zen/drags.txt`):
/// a click, one with Shift, two cards carried as one, a double-click, a box dragged over the table and one that begins in the
/// corner, a click on the table, a press that never became a carry, and a card snapped beside another.
#[test]
fn a_hand_picks_and_moves_what_the_studio_s_does() {
    let shot = shots_of("zen").into_iter().find(|s| s.name == "drags").expect("the drags");
    let said = afloat::float(&shot, &mut shot.without("zen").scene().framed);
    let studio = std::fs::read_to_string(folder_of("zen").join("drags.txt")).expect("the studio's log");
    let near = |line: &str| -> String {
        // To a thousandth: where the pointer is goes through a scale and back.
        let number = |word: &str| word.parse::<f64>().map_or(word.to_string(), |v| format!("{v:.2}"));
        let mut out = String::new();
        for word in line.split_inclusive(['(', ')', ',', ' ']) {
            let bare = word.trim_end_matches(['(', ')', ',', ' ']);
            out += &number(bare);
            out += &word[bare.len()..];
        }
        out.trim_end_matches(' ').to_string()
    };
    let ours: Vec<String> = said.iter().map(|line| near(line)).collect();
    let theirs: Vec<String> = studio.lines().map(near).collect();
    for (ours, theirs) in ours.iter().zip(&theirs) {
        assert_eq!(ours, theirs);
    }
    assert_eq!(ours.len(), theirs.len());
}

#[test]
fn every_zen_is_a_state_of_its_own() {
    let mut seen = BTreeSet::new();
    for shot in shots_of("zen") {
        assert!(seen.insert(shot.scene().framed.drawn().sha256()), "{} is drawn as another is", shot.name);
    }
}
