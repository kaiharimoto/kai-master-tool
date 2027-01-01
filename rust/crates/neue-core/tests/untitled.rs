//! `deck/untitled.rs`, Rust's own: a deck without a name.

use neue_core::deck::untitled;

#[test]
fn a_deck_without_a_name_has_one_word_for_it() {
    assert_eq!(untitled::UNTITLED, "Untitled deck");
    for (name, called) in
        [("", untitled::UNTITLED), (" \u{a0}\n", untitled::UNTITLED), ("Lanterns", "Lanterns"), (" a", " a")]
    {
        assert_eq!(untitled::or_untitled(name), called, "{name:?}");
    }
}

#[test]
fn one_brought_back_under_the_word_of_a_file_is_called_by_ours() {
    for (name, called) in [
        ("Untitled Deck", untitled::UNTITLED),
        (untitled::UNTITLED, untitled::UNTITLED),
        ("Untitled Deck 2", "Untitled Deck 2"),
        ("", ""),
    ] {
        assert_eq!(untitled::brought(name), called, "{name:?}");
    }
}

#[test]
fn a_files_name_stays_what_it_was() {
    for (name, called) in [
        (untitled::UNTITLED, "Untitled Deck"),
        ("Untitled Deck", "Untitled Deck"),
        ("Untitled deck profile", "Untitled Deck profile"),
        ("Untitled decks of mine", "Untitled decks of mine"),
        ("My Untitled deck", "My Untitled deck"),
        ("Lanterns", "Lanterns"),
        ("", ""),
    ] {
        assert_eq!(untitled::in_a_file(name), called, "{name:?}");
    }
}
