//! A deck that nobody has named is called "Untitled deck" on every page, and a file made of it is called what it always was (B1793).

use neue_pages_common as common;

use common::window::Window;
use neue_pages::deck_files::{self, Format, Which};
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::{imports, library};

/// What the file is called that the builder's deck is exported to.
fn file(w: &mut Window) -> String {
    deck_files::export(&mut w.hands.app, &Which::Builder, Format::Ydk);
    let kept = w.asked().into_iter().find_map(|ask| match ask {
        Ask::Keep { name, .. } => Some(name),
        _ => None,
    });
    kept.expect("a file")
}

#[test]
fn a_new_deck_is_called_so_and_its_files_as_before() {
    let mut w = Window::desk(PageId::Builder);
    let deck = w.hands.app.builder.deck.clone();
    w.hands.app.builder.new_deck();
    assert_eq!(w.hands.app.builder.name, "Untitled deck");
    w.hands.app.builder.deck = deck;
    w.settled();
    assert!(w.says("Untitled deck"));
    assert_eq!(file(&mut w), "Untitled Deck.ydk");
}

#[test]
fn its_own_file_brought_back_is_called_so_again() {
    let mut w = Window::desk(PageId::Builder);
    imports::document(&mut w.hands.app, "Untitled Deck.ydk", "#main\n900000001\n");
    assert_eq!(w.hands.app.builder.name, library::UNTITLED);
    assert_eq!(file(&mut w), "Untitled Deck.ydk");
    // The rest of a name a person gave is theirs.
    imports::document(&mut w.hands.app, "Untitled Deck of mine.ydk", "#main\n900000001\n");
    assert_eq!(w.hands.app.builder.name, "Untitled Deck of mine");
}
