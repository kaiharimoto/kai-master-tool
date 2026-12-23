//! The first deck, as someone new builds it with a mouse and a keyboard (`docs/usability/first-deck.md`).

mod common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::imports;
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_store::decks;

const SEARCH: &str = "field:search";

fn desk() -> Window {
    Window::over(Form::Desk, (1440, 900), 1.0, PageId::Builder)
}

fn query(window: &Window) -> &str {
    &window.hands.app.builder.query
}

fn typed(window: &mut Window, words: &str) {
    window.hands.dispatch(Input::Typed(words));
    window.settled();
}

/// Words as a keyboard gives them (`neue-app`'s `KeyboardInput`): each key first, and its letter only where nothing took
/// the key.
fn keyed(window: &mut Window, words: &str) {
    for letter in words.chars() {
        let (lower, shift) = (letter.to_ascii_lowercase().to_string(), letter.is_ascii_uppercase());
        let key = if letter == ' ' { "space" } else { &lower };
        if !window.hands.dispatch(Input::Key(key, false, shift, false)).handled {
            window.hands.dispatch(Input::Typed(&letter.to_string()));
        }
        window.settled();
    }
}

fn ctrl(window: &mut Window, key: &str) {
    window.hands.dispatch(Input::Key(key, true, false, false));
    window.settled();
}

/// A press on the search gives it the keys: what is typed next is a search, never the page's own keys.
#[test]
fn the_search_is_pressed_typed_in_and_typed_over() {
    let mut window = desk();
    assert!(!window.has("search:clear"));
    window.click(SEARCH);
    typed(&mut window, "made-up l");
    assert_eq!(query(&window), "made-up l");
    ctrl(&mut window, "a");
    typed(&mut window, "heron");
    assert_eq!(query(&window), "heron", "all of it is marked, and typed over");
    typed(&mut window, "s");
    window.key("backspace");
    assert_eq!(query(&window), "heron", "and only once");
    ctrl(&mut window, "a");
    window.key("backspace");
    assert!(query(&window).is_empty() && !window.has("search:clear"));
    typed(&mut window, "kettle");
    ctrl(&mut window, "a");
    window.key("escape");
    window.click(SEARCH);
    typed(&mut window, "s");
    assert_eq!(query(&window), "kettles", "Esc lets go of the mark with the keys");
    window.click("search:clear");
    typed(&mut window, "anchor");
    assert_eq!(query(&window), "anchor", "emptied, it keeps the keys");
}

/// What is copied goes where it is meant to: a deck to the builder, words to the search while it has the keys.
#[test]
fn a_paste_in_the_search_is_a_deck_or_words() {
    let mut window = desk();
    window.click(SEARCH);
    ctrl(&mut window, "v");
    assert_eq!(window.asked(), [Ask::PasteDeck]);
    let cards = window.hands.app.builder.deck.total_cards();
    imports::pasted(&mut window.hands.app, "  made-up heron\nand more");
    assert_eq!((query(&window), window.hands.app.builder.deck.total_cards()), ("made-up heron", cards));
    imports::pasted(&mut window.hands.app, "#main\n900000001\n");
    assert_eq!((query(&window), window.hands.app.builder.deck.total_cards()), ("made-up heron", 1));
}

/// A name is typed where it stands, and is a change to be saved with no card changed: Auto save says Saved and means it.
#[test]
fn a_deck_is_named_where_it_stands_and_the_name_is_kept() {
    let mut window = desk();
    window.hands.app.builder.new_deck();
    window.hands.app.builder.dirty = false;
    window.settled();
    window.click("action:name");
    typed(&mut window, "Friday night");
    let builder = &window.hands.app.builder;
    assert_eq!((builder.name.as_str(), builder.dirty), ("Friday night", true), "written over Untitled Deck");
    assert!(builder.query.is_empty() && window.says("Save"));
    library::save_builder(&mut window.hands.app).expect("saved");
    let kept = decks::all(window.hands.app.library.as_ref().expect("a library")).expect("the decks");
    assert!(kept.iter().any(|deck| deck.entry.name == "Friday night"));
    window.key("enter");
    typed(&mut window, "z");
    assert_eq!(window.hands.app.builder.name, "Friday night", "Enter is the end of it");
    // Taken up again its own name is there to change, and a name taken away whole is none.
    window.click("action:name");
    typed(&mut window, "s");
    assert_eq!(window.hands.app.builder.name, "Friday nights");
    for _ in 0.."Friday nights".len() {
        window.key("backspace");
    }
    window.key("escape");
    assert_eq!(window.hands.app.builder.name, "Untitled Deck");
}

/// Every letter is the name's while it is written, those the page has a use for too; and it is marked and typed over.
#[test]
fn no_letter_of_a_name_is_a_key_of_the_page() {
    const ALL: &str = "Friday night, abcdefghijklmnopqrstuvwxyz";
    let mut window = desk();
    window.hands.app.builder.new_deck();
    window.settled();
    let was = (window.hands.app.builder.groups_on, window.hands.app.builder.deck.total_cards());
    window.click("action:name");
    keyed(&mut window, ALL);
    assert_eq!(window.hands.app.builder.name, ALL);
    assert_eq!((window.hands.app.builder.groups_on, window.hands.app.builder.deck.total_cards()), was);
    ctrl(&mut window, "a");
    keyed(&mut window, "Mine");
    assert_eq!(window.hands.app.builder.name, "Mine");
    ctrl(&mut window, "v");
    assert_eq!(window.asked(), [Ask::PasteWords]);
    window.click(SEARCH);
    keyed(&mut window, "made g");
    assert_eq!((query(&window), window.hands.app.builder.name.as_str()), ("made g", "Mine"));
}

/// The two glyphs beside a count of copies are pressed as they look.
#[test]
fn a_copy_is_added_and_taken_beside_its_count() {
    let mut window = desk();
    window.hands.app.builder.new_deck();
    window.settled();
    window.click_at(window.hands.middle("card:pool:0"), Button::Primary);
    window.settled();
    let count = |window: &Window| window.hands.app.builder.deck.total_cards();
    let home = window.hands.app.builder.inspected().expect("a card read").required_section();
    let word = neue_pages::builder::section_word(home);
    assert!(window.why_not(&format!("copies:fewer:{word}")).is_some());
    for copies in 1..=2 {
        window.click(&format!("copies:another:{word}"));
        assert_eq!(count(&window), copies);
    }
    window.click("copies:another:side");
    assert_eq!((count(&window), window.hands.app.builder.deck.side.len()), (3, 1));
    assert!(window.why_not(&format!("copies:another:{word}")).is_some(), "three is all there may be");
    window.click(&format!("copies:fewer:{word}"));
    window.click("copies:fewer:side");
    assert_eq!((count(&window), window.hands.app.builder.deck.side.len()), (1, 0));
}

/// One's own code pasted back makes no second deck.
#[test]
fn the_deck_that_is_open_is_not_brought_in_again() {
    let mut window = desk();
    let code = neue_core::ydk::deck_exports::ydke_encode(&window.hands.app.builder.deck);
    let name = window.hands.app.builder.name.clone();
    let said = imports::pasted(&mut window.hands.app, &code);
    assert_eq!(said, format!("That is the deck you have open: {} cards.", window.hands.app.builder.deck.total_cards()));
    assert_eq!(window.hands.app.builder.name, name);
}

/// Another deck never takes the place of one Auto save still owes, however soon it is asked for; and two friends' decks
/// are not called the same.
#[test]
fn a_deck_just_edited_is_kept_before_another_takes_its_place() {
    let mut window = desk();
    let kept = |window: &Window| -> Vec<(String, usize)> {
        let library = window.hands.app.library.as_ref().expect("a library");
        let mut all: Vec<_> = decks::all(library)
            .expect("the decks")
            .into_iter()
            .map(|deck| (deck.entry.name, deck.entry.deck.total_cards()))
            .filter(|(name, _)| name.starts_with("Pasted") || name.starts_with("Mine"))
            .collect();
        all.sort();
        all
    };
    window.hands.app.builder.new_deck();
    imports::pasted(&mut window.hands.app, "#main\n900000001\n");
    imports::pasted(&mut window.hands.app, "#main\n900000001\n900000002\n");
    assert_eq!(window.hands.app.builder.name, "Pasted deck 2");
    window.hands.app.builder.rename("Mine");
    window.hands.app.run(DeskAction::NewDeck);
    window.settled();
    assert!(window.mentions("Started a new deck. \u{201c}Mine\u{201d} is kept in Decks."));
    assert_eq!(kept(&window), [("Mine".to_string(), 2), ("Pasted deck".to_string(), 1)]);
    assert_eq!(window.hands.app.builder.deck.total_cards(), 0);
    // With Auto save off nothing is written that was not asked for.
    window.hands.app.update_settings(|s| s.auto_save_on = false);
    imports::pasted(&mut window.hands.app, "#main\n900000001\n");
    window.hands.app.builder.rename("Mine too");
    window.hands.app.run(DeskAction::NewDeck);
    window.settled();
    assert_eq!(kept(&window).len(), 2);
}

/// The pool's Side switch does what the empty Side Deck says of it, by a mouse and by a finger.
#[test]
fn side_sends_the_quick_add_to_the_side_deck() {
    for (form, size) in [(Form::Desk, (1440, 900)), (Form::Phone { tall: true }, (390, 780))] {
        let mut window = Window::over(form, size, 1.0, PageId::Builder);
        window.hands.app.builder.new_deck();
        window.settled();
        let touch = form.touch();
        assert!(!touch || window.mentions("Turn on Side, then double-tap a card"));
        let press = |window: &mut Window| if touch { window.tap("pool:to-side") } else { window.click("pool:to-side") };
        press(&mut window);
        assert!(window.hands.app.builder.prefs.pool_to_side, "{form:?}");
        let said = if touch { "Double-tap a card to add it" } else { "now adds to the Side Deck." };
        assert!(window.mentions(said), "{form:?}: {:?}", window.said());
        let at = window.hands.middle("card:pool:0");
        if touch {
            window.hands.double_tap(at, at);
        } else {
            window.click_at(at, Button::Secondary);
        }
        window.settled();
        let deck = &window.hands.app.builder.deck;
        assert_eq!((deck.side.len(), deck.total_cards()), (1, 1), "{form:?}");
        press(&mut window);
        assert!(!window.hands.app.builder.prefs.pool_to_side);
    }
}

/// With no Ctrl A and no key to hold, a finger empties the search by a word beside it.
#[test]
fn a_finger_clears_the_search() {
    let mut window = Window::over(Form::Phone { tall: true }, (390, 780), 1.0, PageId::Builder);
    let at = window.hands.middle(SEARCH);
    window.hands.tap(at);
    typed(&mut window, "made-up l");
    window.tap("search:clear");
    typed(&mut window, "heron");
    assert_eq!(query(&window), "heron", "and the keys are still the search's");
}

/// The index out over the page says what each page is for, a practice hand among it, and none of it is cut; pinned beside
/// the page it says the names alone. A phone's More says the same words.
#[test]
fn the_index_says_what_each_page_is_for() {
    let mut window = desk();
    window.click("shell:place");
    for page in PageId::ALL.into_iter().filter(|page| page.numeral().is_some()) {
        window.is_set(&[("lq", page.does())]);
    }
    assert!(window.mentions("draw a practice hand"));
    window.key("escape");
    window.hands.app.update_settings(|s| s.rail_pinned = true);
    window.settled();
    assert!(window.says("Shootout") && !window.mentions("draw a practice hand"));
    let mut phone = Window::over(Form::Phone { tall: true }, (390, 780), 1.0, PageId::Builder);
    phone.tap("action:more");
    assert!(phone.mentions("draw a practice hand"), "{:?}", phone.said());
}

/// The name being written is one deck's: another that takes its place keeps its own, however it came.
#[test]
fn a_name_being_written_is_not_the_next_deck_s() {
    let mut window = desk();
    window.hands.app.builder.rename("Mine");
    window.settled();
    window.click("action:name");
    typed(&mut window, "s");
    window.hands.app.run(DeskAction::NewDeck);
    window.settled();
    assert!(window.says("Untitled Deck") && !window.says("Mines"), "{:?}", window.said());
    typed(&mut window, "x");
    assert_eq!(window.hands.app.builder.name, "Untitled Deck");
    assert!(window.hands.app.builder.query.is_empty());
}

/// Lying down, a phone's pages are listed by their names.
#[test]
fn a_phone_lying_down_names_its_pages() {
    let window = Window::over(Form::Phone { tall: false }, (780, 390), 1.0, PageId::Builder);
    for name in ["Builder", "Decks", "Siding", "Format", "Prep", "Duel"] {
        assert!(window.says(name), "{name}: {:?}", window.said());
    }
}

/// The Android walk's words (`neue-android/walk.sh`, 11b): the text list of a deck whose one card the pool does not have
/// is no deck to paste, so with the keys in the search its first line goes there, and into the name while that is written.
#[test]
fn the_list_of_a_deck_nobody_knows_is_pasted_as_words() {
    let mut window = desk();
    let file = "#main\n900999999\n#extra\n!side\n";
    imports::document(&mut window.hands.app, "walk-unknown.ydk", file);
    window.settled();
    assert_eq!(window.hands.app.builder.deck.total_cards(), 1);
    let builder = neue_pages::deck_files::Which::Builder;
    neue_pages::deck_files::export(&mut window.hands.app, &builder, neue_pages::deck_files::Format::Text);
    let asked = window.asked();
    let [Ask::Copy { text, .. }] = asked.as_slice() else { panic!("{asked:?}") };
    window.click(SEARCH);
    ctrl(&mut window, "v");
    assert_eq!(window.asked(), [Ask::PasteDeck]);
    imports::pasted(&mut window.hands.app, text);
    assert_eq!(query(&window), "Main Deck (1)");
    assert_eq!(window.hands.app.builder.deck.total_cards(), 1, "the deck is as it was");
    window.click("action:name");
    ctrl(&mut window, "v");
    assert_eq!(window.asked(), [Ask::PasteWords]);
}

/// Duel stands among a phone's tabs where Shootout stood (kai, 23 December 2026), and Shootout is in More with what it is
/// for. A page only More has lights no tab.
#[test]
fn duel_is_a_phone_s_tab_and_shootout_is_in_more() {
    let lit = |window: &Window| -> Vec<String> {
        let tabs = window.hands.page.presses().into_iter().filter(|(press, _)| press.name.starts_with("shell:go:"));
        tabs.filter(|(press, _)| press.caption.is_none()).map(|(press, _)| press.name.clone()).collect()
    };
    for (tall, size) in [(true, (390, 780)), (false, (780, 390))] {
        let mut phone = Window::over(Form::Phone { tall }, size, 1.0, PageId::Builder);
        assert_eq!(lit(&phone), ["shell:go:builder"]);
        assert!(!phone.has("shell:go:shootout"));
        let presses = phone.hands.page.presses();
        let (duel, _) = presses.iter().find(|(press, _)| press.name == "shell:go:duel").expect("its tab");
        assert_eq!(duel.label.as_deref(), Some("Duel"), "what a screen reader says");
        phone.tap("shell:go:duel");
        assert_eq!(phone.hands.shell.page(), PageId::Duel);
        assert_eq!(lit(&phone), ["shell:go:duel"]);
        assert!(phone.has("duel:test"), "the practice hand, one touch from the deck");
        phone.tap("action:more");
        let more = phone.menu();
        for page in [PageId::Shootout, PageId::Duel] {
            let row = format!("{} | {}", page.title(), page.does());
            assert!(more.contains(&row), "{row:?} is not in {more:#?}");
        }
        phone.go(PageId::Shootout);
        assert_eq!(phone.hands.shell.page(), PageId::Shootout);
        assert!(lit(&phone).is_empty(), "{:?}", lit(&phone));
    }
}
