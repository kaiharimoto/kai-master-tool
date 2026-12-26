//! The saved decks one by one, where one of them does not read (B1225).

use std::time::Duration;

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
    assert_eq!(decks::ids(&library).expect("read"), ["b", "c", "a"], "the last saved first, the broken one too");
    assert!(decks::is_its_own_fault(&decks::by_id(&library, "b").expect_err("it does not read")));
    let other = neue_store::open(&root).expect("again");
    other.execute_batch("BEGIN EXCLUSIVE").expect("held");
    library.busy_timeout(Duration::ZERO).expect("set");
    assert!(!decks::is_its_own_fault(&decks::by_id(&library, "a").expect_err("another has it")));
}
