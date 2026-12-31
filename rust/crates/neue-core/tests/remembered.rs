//! What marks the entries Ai wrote into its memory by itself after a chat (LATER 40). Every word is made up.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_core::ai::deck_learning;
use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::ai::memory::remembered::{self, Mark, Marks};
use neue_core::sync::sync::{self, ConflictRule};
use neue_core::sync::{sync_engine, sync_merges};

fn change(added: &[&str], removed: &[&str]) -> MemoryChange {
    let all = |of: &[&str]| of.iter().map(ToString::to_string).collect();
    MemoryChange { path: "USER.md".into(), added: all(added), removed: all(removed) }
}

fn entries(of: &[&str]) -> Vec<String> {
    of.iter().map(ToString::to_string).collect()
}

#[test]
fn it_stands_as_long_as_what_it_wrote_does() {
    let mark = remembered::of(&change(&["Plays on Fridays."], &["Plays on Mondays."]), "one", 5);
    let there = entries(&["Likes lamps.", "Plays on Fridays."]);
    assert_eq!(mark.stands("USER.md", &there), Some(change(&["Plays on Fridays."], &["Plays on Mondays."])));
    assert_eq!(mark.stands("USER.md", &entries(&["Plays on Fridays, late."])), None, "the person's now");
    let took = remembered::of(&change(&[], &["Likes ponds."]), "one", 6);
    assert_eq!(took.stands("USER.md", &there), Some(change(&[], &["Likes ponds."])));
    assert_eq!(took.stands("USER.md", &entries(&["Likes ponds."])), None, "put back");
}

#[test]
fn what_no_longer_stands_goes_and_only_so_many_stay() {
    let there: Vec<String> = (0..60).map(|n| format!("Entry {n}.")).collect();
    let marks = (0..60)
        .fold(Marks::default(), |marks, n| marks.with(remembered::of(&change(&[&there[n]], &[]), "one", 0), &there));
    assert_eq!(marks.marks.len(), remembered::MOST);
    let one = marks.with(remembered::of(&change(&["New."], &[]), "two", 9), &entries(&["New."]));
    assert_eq!(one.marks.len(), 1);
    assert_eq!(remembered::read(Some(&remembered::write(&one).expect("written"))), Some(one));
    assert_eq!((remembered::read(None), remembered::read(Some("{\"marks\":["))), (Some(Marks::default()), None));
}

#[test]
fn two_devices_marks_are_one_list_the_same_on_both() {
    let at = |text: &str, at: i64| remembered::of(&change(&[text], &[]), "one", at);
    let kept = |marks: &[Mark]| remembered::write(&Marks { marks: marks.to_vec() }).expect("written");
    let (desk, phone) = (kept(&[at("A.", 1), at("B.", 3)]), kept(&[at("A.", 1), at("C.", 2)]));
    let one = remembered::joined(&desk, &phone).expect("joined");
    assert_eq!(remembered::joined(&phone, &desk).as_deref(), Some(one.as_str()));
    assert_eq!(remembered::read(Some(&one)).expect("reads").marks, [at("A.", 1), at("C.", 2), at("B.", 3)]);
    assert_eq!(remembered::joined(&one, &desk).as_deref(), Some(one.as_str()));
    assert_eq!(remembered::joined("torn", &desk), None);
}

/// They go with the deck and with everything forgotten, and travel by a rule of their own.
#[test]
fn they_go_with_the_deck_and_travel_as_marks() {
    let at = remembered::path("decks/lamps.md");
    assert_eq!(
        (at.as_str(), remembered::path("USER.md").as_str()),
        ("remembered/decks/lamps.json", "remembered/USER.json")
    );
    let own = deck_learning::paths("lamps", &[]);
    assert!(own.contains(&at) && own.contains(&remembered::path("guides/lamps.md")), "{own:?}");
    assert!(deck_learning::FORGOTTEN.contains(&remembered::FOLDER));
    let synced = [format!("ai/{at}"), "ai/remembered/USER.json".to_string()];
    for at in &synced {
        assert_eq!(sync::rule(at), ConflictRule::Remembered);
        assert!(!sync_merges::reads(at, ConflictRule::Remembered, b"{\"marks\":"));
    }
    let one = |at: i64| {
        remembered::write(&Marks {
            marks: vec![Mark { chat: "one".into(), at, wrote: vec![remembered::print("A.")], took: Vec::new() }],
        })
    };
    let (desk, phone) = (one(1).expect("written"), one(2).expect("written"));
    let both = sync_engine::joined(ConflictRule::Remembered, None, desk.as_bytes(), phone.as_bytes(), true);
    assert_eq!(both.expect("joined").map(|b| String::from_utf8(b).expect("text")), remembered::joined(&desk, &phone));
}
