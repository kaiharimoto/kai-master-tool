//! What a cut on the builder breaks is said as it is made, with the way back: the combos and the playbook's lines that used the
//! card whose last copy went (B354). Every card here is made up.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::window::Window;
use neue_core::ai::playbook::playbook;
use neue_core::model::card::Card;
use neue_core::model::deck::DeckSection;
use neue_pages::builder::Form;
use neue_pages::library;
use neue_pages::shell::{Note, PageId};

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

/// What is offered beside a note stays under the hand on its way to it, as the builder's own note comes and goes.
#[test]
fn a_notes_action_stands_still_as_another_note_comes_and_goes() {
    let (mut w, _) = desk();
    w.hands
        .app
        .notes
        .say(Note::new("Your unsaved deck was kept as Lantern.ydkx.").with("Open", |_| {}).lasting(60_000));
    w.settled();
    let at = w.at("shell:note");
    w.hands.app.builder.say("Couldn't reach the card database.");
    w.settled();
    assert!(w.says("Couldn't reach the card database."), "{:?}", w.said());
    assert_eq!(w.at("shell:note"), at, "as another comes");
    w.hands.app.builder.toast = None;
    w.settled();
    assert_eq!(w.at("shell:note"), at, "and as it goes");
}

/// The note's Undo is of the cut it speaks of: what was edited since stays, and a cut that was itself an undo is put back and not
/// followed by another step taken back (B1315).
#[test]
fn the_undo_of_a_cut_takes_back_that_cut_alone() {
    let (mut w, card) = desk();
    w.hands.app.builder.set_count(&card, DeckSection::Main, 0);
    w.settled();
    let other = w.hands.app.builder.deck.main.last().copied().expect("a card");
    let other = w.hands.app.builder.cards.by_id(other).expect("known").clone();
    w.hands.app.builder.set_count(&other, DeckSection::Main, 0);
    w.settled();
    w.click("shell:note");
    w.settled();
    assert_eq!((copies(&w, &card), copies(&w, &other)), (0, 0));
    assert!(w.mentions("The deck has changed since."), "{:?}", w.said());

    let (mut w, card) = desk();
    w.hands.app.builder.set_count(&card, DeckSection::Main, 0);
    library::save_builder(&mut w.hands.app).expect("kept");
    let id = w.hands.app.builder.deck_id.clone().expect("saved");
    assert!(library::load(&mut w.hands.app, &id));
    w.settled();
    let first = w.hands.app.builder.deck.clone();
    let other = w.hands.app.builder.cards.by_id(first.main[0]).expect("known").clone();
    w.hands.app.builder.set_count(&other, DeckSection::Main, 0);
    w.hands.app.builder.set_count(&card, DeckSection::Main, 1);
    w.settled();
    w.hands.app.builder.undo();
    w.settled();
    w.click("shell:note");
    w.settled();
    assert_eq!((copies(&w, &card), copies(&w, &other)), (1, 0));
}

/// Not even one whose own playbook uses a card that it does not hold and the deck before it did.
#[test]
fn another_deck_opened_is_no_cut() {
    let (mut w, card) = desk();
    let root = w.hands.app.folder.clone().expect("a folder");
    let app = &mut w.hands.app;
    let one = app.builder.deck_id.clone().expect("a deck");
    let other = library::duplicate(app, &one).expect("a copy");
    assert!(library::load(app, &other));
    app.builder.set_count(&card, DeckSection::Main, 0);
    library::save_builder(app).expect("kept");
    assert!(library::load(app, &one));
    w.settled();
    w.hands.app.notes = neue_pages::shell::Notes::default();
    let book = root.read(&format!("ai/{}", playbook::path(&one))).expect("its playbook");
    root.write(&format!("ai/{}", playbook::path(&other)), &book).expect("written");
    assert!(copies(&w, &card) > 0);
    assert!(library::load(&mut w.hands.app, &other));
    w.settled();
    assert_eq!(copies(&w, &card), 0);
    assert!(!w.mentions("used by 1 playbook line"), "{:?}", w.said());
    // The same cut made here is one.
    assert!(library::load(&mut w.hands.app, &one));
    w.settled();
    w.hands.app.builder.set_count(&card, DeckSection::Main, 0);
    w.settled();
    assert!(w.mentions("used by 1 playbook line"), "{:?}", w.said());
}
