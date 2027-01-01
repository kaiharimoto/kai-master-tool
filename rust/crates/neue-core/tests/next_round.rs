//! Who the next round is against, kept on this device (B1665).

use neue_core::kotlinx::constant;
use neue_core::prep::next_round::{self, NextRound};
use neue_core::stored::generated::{DeckWeb, PrepEvent};

fn round(deck: Option<&str>) -> NextRound {
    NextRound { event: "ev-1".into(), against: "Glass Heron".into(), deck: deck.map(String::from) }
}

#[test]
fn what_is_kept_is_read_again_and_what_does_not_read_is_no_round() {
    for deck in [None, Some("d-1")] {
        assert_eq!(next_round::read(&next_round::write(&round(deck)).expect("written")), Some(round(deck)));
    }
    assert_eq!(
        next_round::read(r#"{"event":"ev-1","against":"Glass Heron","later":[1]}"#),
        Some(round(None)),
        "a later build's"
    );
    for text in ["", "{", "[]", r#"{"event":"ev-1"}"#] {
        assert_eq!(next_round::read(text), None, "{text}");
    }
    // In a folder that no sync and no backup has, and no older app opens.
    assert_eq!(next_round::PATH.split_once('/').map(|(folder, _)| folder), Some(next_round::FOLDER));
}

#[test]
fn it_stands_until_the_event_is_over_or_gone_or_the_deck_is_out_of_its_web() {
    let event: PrepEvent = constant(r#"{"id":"ev-1","name":"The Lantern Open","date":"2027-01-03"}"#);
    let on = |today: &str| round(None).stands(Some(&event), today, None);
    assert!(on("2026-12-20") && on("2027-01-03"));
    assert!(on("2027-01-04"), "a second day, or a round past midnight");
    assert!(!on("2027-01-05"));
    let undated = PrepEvent { date: String::new(), ..event.clone() };
    assert!(round(None).stands(Some(&undated), "2027-01-05", None), "no date is no end");
    assert!(!round(None).stands(None, "2027-01-03", None));
    assert!(!round(None).stands(Some(&PrepEvent { id: "ev-2".into(), ..event.clone() }), "2027-01-03", None));

    let web: DeckWeb = constant(r#"{"id":"w","name":"Field","entries":[{"deckId":"d-1"}]}"#);
    let in_web = |deck| round(deck).stands(Some(&event), "2027-01-03", Some(&web));
    assert!(in_web(Some("d-1")) && !in_web(Some("d-2")));
    assert!(in_web(None), "a name typed is no deck of the web's");
    assert!(round(Some("d-2")).stands(Some(&event), "2027-01-03", None), "a web that is not known takes nothing out");
}
