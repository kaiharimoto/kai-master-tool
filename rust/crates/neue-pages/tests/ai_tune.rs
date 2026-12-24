//! Fine Tuning's ways in and Learn About You's: what each way says and asks, why a start waits, and that nothing begins but by
//! the person's own press.

mod common;

use common::ai::{DESK, Made, called, open};
use common::window::Window;
use neue_core::ai::chat::{MODE_REFACTOR, MODE_WRITE};
use neue_pages::ai::hands;
use neue_pages::builder::Form;

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2000), 1.0);

/// The launcher over a saved deck.
fn asked() -> (Window, Made) {
    let (mut w, made) = open(TALL);
    w.hands.app.builder.deck_id = Some("d".into());
    w.click("ai:teach");
    (w, made)
}

fn write(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("kept");
}

#[test]
fn each_way_says_what_it_does_and_how_long_it_takes() {
    let (mut w, _) = asked();
    assert!(w.says("Fine Tuning \u{b7} deck") && w.says("Start teaching"));
    assert!(w.says("About fifteen minutes") && w.says("A matchup, too"));
    assert!(w.mentions("one at a time; stop whenever you like. It may add up to 20,000 characters to the guide."));
    for (way, start, says) in [
        ("study", "Start studying", "Adds the key cards' rulings and how recent tournament lists build it. It may add"),
        ("principles", "Start learning", "rounds of reading and reasoning, from the card text alone. It may add"),
        (
            "write",
            "Start writing",
            "Every chapter but the card-by-card, building and rulings ones; the lines and matchups that matter. With no notes on the deck yet",
        ),
        ("course", "Open the course", "It only reads and follows the guide's own links"),
    ] {
        w.click(&format!("ai:tune:way:{way}"));
        assert!(w.says(start) && w.mentions(says), "{way}: {:?}", w.said());
        assert_eq!(w.says("A matchup, too"), way == "study" || way == "principles", "{way}");
        assert_eq!(w.says("Intensity"), way != "course", "{way}");
        assert_eq!(w.has("ai:tune:address"), way == "course", "{way}");
    }
    w.click("ai:tune:way:study");
    w.click("ai:tune:intensity:2");
    assert!(w.says("Half an hour or more") && w.mentions("60,000 characters"));
    w.is_set(&[("tm", "Deep"), ("tm", "Study it yourself"), ("tq", "I'll teach you")]);
    assert!(!w.has("ai:tune:way:refactor") && !w.has("ai:tune:way:seminar"), "there is no guide and no seminar yet");
}

#[test]
fn a_start_says_what_it_waits_for_and_begins_nothing_of_itself() {
    let (mut w, made) = open(TALL);
    w.click("ai:teach");
    assert_eq!(w.why_not("ai:tune:start").as_deref(), Some("Save the deck first"));
    assert!(w.says("Save \u{201c}deck\u{201d} first: the guide belongs to a saved deck."));
    w.click("ai:tune:cancel");
    let (mut w, _) = asked();
    assert_eq!(w.why_not("ai:tune:start"), None);
    common::studies::given(&mut w);
    w.click("ai:tune:start");
    assert!(w.mentions("A lesson of Fine Tuning is not in this version yet"), "{:?}", w.said());
    w.click("ai:tune:way:course");
    assert_eq!(w.why_not("ai:tune:start").as_deref(), Some("Paste the course's address"));
    w.click("ai:tune:address");
    w.typed("https://guides.example.com/lanterns");
    assert_eq!(w.why_not("ai:tune:start"), None);
    w.click("ai:tune:start");
    assert!(w.says("no browser here") && w.has("ai:tune:start"), "why not is said under it: {:?}", w.said());
    w.click("ai:tune:replays");
    w.click("ai:tune:way:study");
    w.click("ai:tune:way:course");
    assert!(w.says("https://guides.example.com/lanterns"), "what was typed stays: {:?}", w.said());
    w.click("ai:tune:cancel");
    assert!(!w.has("ai:tune:start") && made.0.borrow().begun.is_empty(), "nothing begins but by its start");
}

#[test]
fn a_guide_is_refactored_only_where_there_is_one() {
    let (mut w, _) = open(TALL);
    w.hands.app.builder.deck_id = Some("d".into());
    hands::teach(&mut w.hands.app, Some(MODE_REFACTOR));
    w.settled();
    assert_eq!(w.why_not("ai:tune:start").as_deref(), Some("The guide is empty: teach or study the deck first"));
    w.click("ai:tune:cancel");
    write(&w, "ai/guides/d.md", "# Guide\n\n- Open on one lantern.\n");
    hands::teach(&mut w.hands.app, Some(MODE_REFACTOR));
    w.settled();
    assert_eq!(w.why_not("ai:tune:start"), None);
    assert!(w.has("ai:tune:way:refactor") && w.says("Checks the claims that matter against the cards."));
    w.click("ai:tune:intensity:0");
    assert!(w.says("A quick pass: drops and merges, checking only what looks wrong."));
    w.click("ai:tune:cancel");
    hands::teach(&mut w.hands.app, Some(MODE_WRITE));
    w.settled();
    assert!(w.says("Start writing") && !w.mentions("With no notes on the deck yet"));
}

#[test]
fn a_matchup_is_chosen_from_the_library_s_other_decks() {
    let (mut w, _) = asked();
    assert!(w.mentions("Save the opponent's list as a deck of your library"));
    w.click("ai:tune:cancel");
    w.keep("d", "deck", &[0], None);
    w.keep("b", "Tin", &[1], None);
    w.keep("a", "paper", &[2], None);
    w.keep("c", " ", &[3], None);
    w.click("ai:teach");
    assert!(w.mentions("Pick the deck you expect to face, and Ai learns that matchup"));
    w.click("ai:tune:against");
    assert_eq!(w.menu(), ["No \u{2014} the deck alone", "Against paper", "Against Tin", "Against Untitled"]);
    assert_eq!(w.chosen(), ["No \u{2014} the deck alone"]);
    let tin = called(&w, "menu:").into_iter().find(|name| name.ends_with(":b")).expect("its row");
    w.click(&tin);
    w.settled();
    assert!(w.mentions("Against Tin") && w.mentions("You teach the matchup too: Ai asks how you play it"));
    w.click("ai:tune:way:study");
    assert!(w.mentions("Ai reads every card of \u{201c}Tin\u{201d} and maps the matchup both ways"));
    // Opened again, it asks again.
    w.click("ai:tune:cancel");
    w.click("ai:teach");
    assert!(!w.mentions("Against Tin"));
}

#[test]
fn a_seminar_is_offered_where_one_of_this_deck_is_kept() {
    let (mut w, _) = open(TALL);
    w.hands.app.builder.deck_id = Some("d".into());
    let kept = |id: &str, deck: &str, at: i64, long: i64| {
        let text = format!(r#"{{"id":"{id}","deck":"{deck}","startedAt":{at},"durationMs":{long}}}"#);
        write(&w, &format!("ai/seminars/d/{id}.json"), &text);
    };
    kept("old", "d", 1_797_800_000_000, 65_000);
    kept("new", "d", 1_797_975_000_000, 3_725_000);
    kept("other", "e", 1_797_999_000_000, 1_000);
    kept(".half", "d", 1_797_999_000_000, 1_000);
    w.click("ai:teach");
    w.click("ai:tune:way:seminar");
    assert!(w.says("Start learning") && w.mentions(" \u{b7} 1:02:05"), "the newest: {:?}", w.said());
    assert!(w.mentions("rounds: the seminar read a part at a time"));
    w.click("ai:tune:seminar");
    assert_eq!(w.menu().len(), 2);
    let old = called(&w, "menu:").into_iter().find(|name| name.ends_with(":old")).expect("its row");
    w.click(&old);
    w.settled();
    assert!(w.mentions(" \u{b7} 1:05"));
}

#[test]
fn learn_about_you_needs_no_deck_and_only_a_connection() {
    let (mut w, made) = open(DESK);
    w.click("ai:about");
    assert!(w.says("Learn About You") && w.says("About fifteen minutes") && w.why_not("ai:tune:start").is_none());
    w.click("ai:tune:intensity:0");
    assert!(w.says("About five minutes") && w.mentions("questions, one at a time"));
    w.click("ai:profile:open");
    w.settled();
    assert!(w.has("ai:living:learn") && !w.has("ai:tune:start"));
    w.click("ai:living:edit");
    w.settled();
    w.key("escape");
    w.click("ai:about");
    w.hands.app.update_settings(|s| s.ai.connections.clear());
    w.settled();
    assert_eq!(w.why_not("ai:tune:start").as_deref(), Some("Set up Ai first"));
    w.click("ai:tune:cancel");
    assert!(!w.has("ai:tune:start") && made.0.borrow().begun.is_empty(), "nothing begins but by its start");
}
