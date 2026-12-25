//! What a cut on the builder breaks is said as it is made, with the way back: the combos and the playbook's lines that used the
//! card whose last copy went (B354). Every card here is made up.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod common;

use common::window::Window;
use neue_core::ai::playbook::playbook;
use neue_core::model::card::Card;
use neue_core::model::deck::DeckSection;
use neue_pages::builder::Form;
use neue_pages::library;
use neue_pages::shell::PageId;

/// The builder on a saved deck whose playbook has a line that needs its first card.
fn desk() -> (Window, Card) {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    let app = &mut w.hands.app;
    library::save_builder(app).expect("kept");
    let deck = app.builder.deck_id.clone().expect("a deck");
    let card = app.builder.cards.by_id(app.builder.deck.main[0]).expect("a card").clone();
    let name = &card.name;
    let line = format!(
        r#"{{"id":"l1","kind":"LINE","title":"The first","steps":[{{"card":"{name}","action":"Summon it."}}]}}"#
    );
    let root = app.folder.clone().expect("a folder");
    root.create_dir("ai/playbooks").expect("made");
    let book = format!(r#"{{"deckId":"{deck}","entries":[{line}]}}"#);
    root.write(&format!("ai/{}", playbook::path(&deck)), book.as_bytes()).expect("written");
    w.settled();
    (w, card)
}

fn copies(w: &Window, card: &Card) -> i32 {
    w.hands.app.builder.deck.main.iter().filter(|id| **id == card.id).count().try_into().expect("few")
}

#[test]
fn the_last_copy_gone_says_what_used_it_and_undo_puts_it_back() {
    let (mut w, card) = desk();
    let had = copies(&w, &card);
    let said = format!("\u{2212} {}: used by 1 playbook line", card.name);
    // One left: nothing is broken.
    w.hands.app.builder.set_count(&card, DeckSection::Main, 1);
    w.settled();
    assert!(!w.mentions(&said), "{:?}", w.said());
    w.hands.app.builder.set_count(&card, DeckSection::Main, 0);
    w.settled();
    assert!(w.mentions(&said), "{:?}", w.said());
    w.click("shell:note");
    w.settled();
    assert_eq!(copies(&w, &card), 1);
    assert!(had >= 1 && !w.mentions(&said), "{:?}", w.said());
}

#[test]
fn another_deck_opened_is_no_cut() {
    let (mut w, card) = desk();
    w.hands.app.builder.new_deck();
    w.settled();
    assert!(!w.mentions(&card.name) || !w.mentions("used by 1 playbook line"), "{:?}", w.said());
}
