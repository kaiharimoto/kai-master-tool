//! A logged round pressed to mend it, and what the record so far still asks (`docs/improve/round-mended.md`). Neither is
//! Kotlin's, whose round can only be taken out and logged again, last.

mod common;

use common::demo;
use common::window::Window;
use neue_core::stored::generated::{PrepDoc, TestGame};
use neue_pages::builder::Form;
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;

/// The made-up event's day, three rounds in: won, lost to Glass Heron, won.
fn day() -> Window {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    demo::prep(&mut window.hands.app);
    window.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Day);
    window.go(PageId::Prep);
    window
}

fn doc(window: &Window) -> PrepDoc {
    window.hands.app.held::<Prep>().expect("Prep").doc().clone()
}

fn round(window: &Window, n: i32) -> TestGame {
    doc(window).games.into_iter().find(|g| g.round == Some(n)).expect("the round")
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:#?}", window.said());
}

fn never(window: &Window, words: &str) {
    assert!(!window.mentions(words), "{words:?} is in {:#?}", window.said());
}

fn against(window: &Window) -> String {
    let readings = window.hands.page.readings();
    let at = window.hands.page.press_at("prep:in:round").expect("the field");
    let inside = readings
        .iter()
        .find(|r| r.property == neue_kit::layout::Property::EditableText && r.exact[1] >= at[1] && r.exact[3] <= at[3]);
    inside.map(|r| r.value.clone()).unwrap_or_default()
}

fn mend(window: &mut Window, n: i32) -> TestGame {
    let was = round(window, n);
    window.click(&format!("prep:mend:{}", was.id));
    was
}

#[test]
fn a_round_is_mended_in_its_place_and_nothing_else_of_it_changes() {
    let mut window = day();
    let (before, next) = (doc(&window), "Round 4");
    says(&window, next);
    let was = mend(&mut window, 2);
    never(&window, next);
    says(&window, "mend who it was, or how it ended");
    assert_eq!(against(&window), was.opponent_name);
    // How it ended: 2-1, a win.
    window.click("prep:round:1");
    let now = round(&window, 2);
    let expected = TestGame { result: "W".into(), note: "2\u{2013}1".into(), reason: None, ..was.clone() };
    assert_eq!(now, expected);
    let after = doc(&window);
    assert_eq!(after.games.len(), before.games.len());
    let ids = |doc: &PrepDoc| doc.games.iter().map(|g| g.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&after), ids(&before), "where it stood");
    says(&window, next);
    assert_eq!(against(&window), "", "the next round begins with nobody named");
    // Its note takes it back whole.
    window.click("shell:note");
    assert_eq!(doc(&window), before);
}

#[test]
fn who_it_was_is_mended_alone() {
    let mut window = day();
    let was = mend(&mut window, 2);
    // Another deck of the field.
    let other = usize::from(was.opponent == window.ids()[1]);
    window.click(&format!("prep:round-foe:{other}"));
    let named = against(&window);
    assert_ne!(named, was.opponent_name);
    window.click("prep:mended");
    let now = round(&window, 2);
    assert_eq!((now.opponent_name.as_str(), now.opponent.as_str()), (named.as_str(), window.ids()[other + 1].as_str()));
    assert_ne!(now.opponent, was.opponent);
    assert_eq!((now.result, now.note, now.at, now.id), (was.result, was.note, was.at, was.id.clone()));
    // With the list that deck has now, and mended back, with the other's: never the last one's.
    let theirs = |window: &Window, deck: &str| {
        let list = window.deck(deck).entry.deck;
        let cards = round(window, 2).opponent_cards.expect("their list as it is");
        assert!(cards.iter().all(|id| list.main.iter().chain(&list.extra).chain(&list.side).any(|c| c.0 == *id)));
        cards
    };
    let first = theirs(&window, &now.opponent);
    mend(&mut window, 2);
    window.click(&format!("prep:round-foe:{}", 1 - other));
    window.click("prep:mended");
    assert_eq!(round(&window, 2).opponent, was.opponent);
    assert_ne!(theirs(&window, &was.opponent), first);
}

#[test]
fn a_round_pressed_again_or_kept_as_it_was_is_as_it_was() {
    let mut window = day();
    let before = doc(&window);
    let was = mend(&mut window, 1);
    window.click(&format!("prep:mend:{}", was.id));
    says(&window, "Round 4");
    assert_eq!((doc(&window), against(&window)), (before.clone(), String::new()));
    mend(&mut window, 1);
    window.click("prep:mended");
    assert_eq!(doc(&window), before);
    // One round, then another: the second is the one mended.
    mend(&mut window, 1);
    let second = mend(&mut window, 2);
    assert_eq!(against(&window), second.opponent_name);
    window.click("prep:round:5");
    assert_eq!(round(&window, 2).reason.as_deref(), Some("TIME"));
    assert_eq!(round(&window, 1), before.games.iter().find(|g| g.round == Some(1)).cloned().expect("round 1"));
}

#[test]
fn a_round_against_nobody_named_is_given_a_name() {
    let mut window = day();
    window.click("prep:round:3");
    assert_eq!(round(&window, 4).opponent_name, "Unknown");
    mend(&mut window, 4);
    assert_eq!(against(&window), "");
    window.click("prep:in:round");
    window.typed("Paper Comet");
    window.click("prep:mended");
    let now = round(&window, 4);
    assert_eq!(
        (now.opponent.as_str(), now.opponent_name.as_str(), now.result.as_str()),
        ("Paper Comet", "Paper Comet", "L")
    );
}

#[test]
fn a_round_being_mended_is_let_go_when_another_tab_is_turned_to_or_it_is_taken_out() {
    let mut window = day();
    mend(&mut window, 2);
    for tab in [Tab::Plan, Tab::Day] {
        window.hands.app.with(|prep: &mut Prep, _| prep.tab = tab);
        window.settled();
    }
    says(&window, "Round 4");
    let was = mend(&mut window, 3);
    window.click(&format!("prep:unlog:{}", was.id));
    says(&window, "report it within 5 minutes");
    window.click("prep:round:0");
    assert_eq!(doc(&window).games.iter().filter(|g| g.round.is_some()).count(), 3, "a round of its own");
}

#[test]
fn the_record_says_what_it_still_asks() {
    let mut window = day();
    // One answer: the record that would do is said only before there is one.
    never(&window, "or better makes");
    says(&window, "Win all 4 left for Top 8.");
    window.click("prep:round:4");
    says(&window, "Win all 3 left, and tie-breakers decide Top 8, a draw counted as a loss.");
    window.click("prep:round:2");
    says(&window, "Play on, though this record will probably miss Top 8, a draw counted as a loss.");
    let mut doc = doc(&window);
    doc.games.clear();
    window.prepare(doc);
    window.settled();
    says(&window, "6-1 or better makes Top 8");
    never(&window, "Press a round to mend it.");
}

#[test]
fn a_round_says_that_it_can_be_pressed() {
    let mut window = day();
    says(&window, "Press a round to mend it.");
    mend(&mut window, 2);
    never(&window, "Press a round to mend it.");
}
