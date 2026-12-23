//! The saved decks by name alone, held to the decks read whole.

use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_profile::DataRoot;
use neue_store::deck_names;
use neue_store::decks::{self, StoredDeck};

#[test]
fn they_are_the_decks_read_whole_without_their_cards() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let db = neue_store::open(&root).expect("the database");
    assert_eq!(deck_names::lately(&db).expect("read"), []);
    for (id, name, at) in
        [("a", "Lantern Parade", 5), ("b", "", 9), ("c", "Marsh \u{201c}Choir\u{201d}", 7), ("d", "Old", -3)]
    {
        let deck = Deck { main: vec![CardId(900_000_001); 3], ..Deck::default() };
        let entry =
            DeckEntry { id: id.into(), name: name.into(), deck, created_at: 1, updated_at: at, notes: String::new() };
        decks::put(&db, &StoredDeck { entry, extended: None }).expect("a deck kept");
    }
    let whole: Vec<_> = decks::all(&db).expect("read").into_iter().map(|d| d.entry).collect();
    let whole: Vec<_> = whole.into_iter().map(|e| (e.id, e.name, e.updated_at)).collect();
    let names = deck_names::lately(&db).expect("read");
    assert_eq!(names, whole);
    assert_eq!(names.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["b", "c", "a", "d"], "the last saved first");
}
