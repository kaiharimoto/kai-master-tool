//! What opening Decks… costs over a large library: `cargo run --release -p neue-pages --example your_decks_cost`.

use std::time::Instant;

use neue_core::model::deck::{Deck, DeckEntry};
use neue_pages::builder::Form;
use neue_pages::library;
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let kept = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&kept.path().join("data")).expect("a data folder");
    let db = neue_store::open(&root).expect("the database");
    let mut hands = common::hands::Hands::new(Form::Desk, 1600, 900, 1.0);
    let deck: Deck = hands.app.builder.deck.clone();
    for i in 0..300 {
        let (id, name) = (format!("d{i}"), format!("Made-up {i}"));
        let entry = DeckEntry { id, name, deck: deck.clone(), created_at: 1, updated_at: i, notes: String::new() };
        decks::put(&db, &StoredDeck { entry, extended: None }).expect("a deck kept");
    }
    hands.app.library = Some(db);
    hands.app.folder = Some(root);
    let mut took: Vec<_> = (0..200)
        .map(|_| {
            let from = Instant::now();
            assert_eq!(library::lately(&mut hands.app).0.len(), 300);
            from.elapsed()
        })
        .collect();
    took.sort();
    println!("300 decks read: median {:?}, 95th {:?}, worst {:?}", took[100], took[190], took[199]);
}
