//! The saved decks one by one, where one of them does not read (B1225).

use std::time::Duration;

use neue_core::json::Element;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_profile::DataRoot;
use neue_store::decks;

#[test]
fn a_row_that_does_not_read_is_told_from_a_library_that_does_not_answer() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let library = neue_store::open(&root).expect("the database");
    let deck = Deck { main: vec![CardId(900_000_001)], ..Deck::default() };
    for (id, at) in [("a", 1), ("b", 3), ("c", 2)] {
        decks::save(&library, id, "Made up", &deck, None, "", at).expect("kept");
    }
    library.execute("UPDATE deckEntity SET createdAtEpochMs = 'no time' WHERE id = 'b'", []).expect("broken");
    assert_eq!(decks::ids(&library).expect("read"), ["a", "c", "b"], "the last saved last, the broken one too");
    assert!(decks::is_its_own_fault(&decks::by_id(&library, "b").expect_err("it does not read")));
    let other = neue_store::open(&root).expect("again");
    other.execute_batch("BEGIN EXCLUSIVE").expect("held");
    library.busy_timeout(Duration::ZERO).expect("set");
    assert!(!decks::is_its_own_fault(&decks::by_id(&library, "a").expect_err("another has it")));
}

/// What a save answers is what a reading of the row gives: made at its first saving, changed at its last.
#[test]
fn a_deck_saved_is_answered_as_it_is_kept() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let library = neue_store::open(&root).expect("the database");
    assert!(!decks::has_any(&library).expect("asked"));
    let deck =
        Deck { main: vec![CardId(900_000_001); 2], extra: vec![CardId(900_000_002)], side: vec![CardId(900_000_003)] };
    let Ok(Element::Object(payload)) = neue_core::json::parse_strict(r#"{"kept":"made up"}"#) else { panic!("JSON") };
    for at in [5, 9] {
        let saved = decks::save(&library, "d1", "Made up", &deck, Some(&payload), "a note", at).expect("kept");
        assert_eq!(decks::by_id(&library, "d1").expect("asked"), Some(saved.clone()));
        assert_eq!((saved.entry.created_at, saved.entry.updated_at, saved.entry.deck), (5, at, deck.clone()));
    }
    assert!(decks::has_any(&library).expect("asked"));
}
