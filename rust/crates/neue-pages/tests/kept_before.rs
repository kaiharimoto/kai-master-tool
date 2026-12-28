//! What stands on the builder is saved before another deck takes its place (B162), pressed as a window presses it, inside
//! the wait of Auto save.

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckSection};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::library;
use neue_pages::shell::PageId;

/// The scene's cards by their places in its pool.
fn cards(window: &Window, places: std::ops::Range<usize>) -> Deck {
    let main: Vec<CardId> = window.hands.app.builder.cards.cards()[places].iter().map(|card| card.id).collect();
    Deck { main, ..Deck::default() }
}

/// Two saved decks, the first on the builder with a card taken out and not saved.
fn changed(auto: bool) -> Window {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.keep("a", "First", &[0, 1, 2, 3], None);
    window.keep("b", "Second", &[5, 6], None);
    window.hands.app.update_settings(|s| s.auto_save_on = auto);
    assert!(library::load(&mut window.hands.app, "a"));
    window.go(PageId::Decks);
    let first = window.hands.app.builder.cards.cards()[0].clone();
    assert!(window.hands.app.builder.remove_at(&first, DeckSection::Main, 0));
    window.settled();
    window
}

fn main(window: &Window, id: &str) -> usize {
    window.deck(id).entry.deck.main.len()
}

/// The library refusing every write, or taking them again.
fn refuses(window: &Window, on: &str) {
    let library = window.hands.app.library.as_deref().expect("a library");
    library.execute_batch(&format!("PRAGMA query_only = {on}")).expect("set");
}

/// What the app last said.
fn said(window: &Window) -> String {
    window.hands.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default()
}

#[test]
fn a_deck_opened_from_decks_keeps_what_auto_save_still_owes() {
    let mut window = changed(true);
    window.click("decks:row:b");
    window.settled();
    assert_eq!((window.hands.app.builder.name.as_str(), main(&window, "a")), ("Second", 3));
}

#[test]
fn the_deck_on_the_builder_opened_again_is_as_it_stands() {
    for auto in [true, false] {
        let mut window = changed(auto);
        window.click("decks:row:a");
        window.settled();
        assert_eq!(window.hands.shell.page(), PageId::Builder);
        assert_eq!(window.hands.app.builder.deck.main.len(), 3, "auto save {auto}");
        assert!(window.hands.app.builder.history.can_undo());
    }
}

/// B983: two decks were named, with no card in them yet, and were gone when the next was begun.
#[test]
fn a_deck_somebody_named_is_kept_before_it_has_a_card() {
    let mut window = changed(true);
    let names = |window: &Window| -> Vec<String> {
        let library = window.hands.app.library.as_deref().expect("a library");
        let mut names: Vec<_> =
            neue_store::decks::all(library).expect("read").into_iter().map(|d| d.entry.name).collect();
        names.sort();
        names
    };
    let new = |window: &mut Window| {
        window.hands.dispatch(Input::Key("n", true, false, false));
        window.settled();
    };
    let call = |window: &mut Window, name: &str| {
        let builder = &mut window.hands.app.builder;
        (builder.name, builder.dirty) = (name.to_string(), true);
    };
    new(&mut window);
    call(&mut window, "Herons");
    new(&mut window);
    assert_eq!(names(&window), ["First", "Herons", "Second"]);
    // One nobody named, or only looked at the name of, leaves nothing behind.
    call(&mut window, " ");
    new(&mut window);
    assert!(library::load(&mut window.hands.app, "b"));
    assert_eq!(names(&window), ["First", "Herons", "Second"]);
    // With Auto save off it is asked about, as a deck with cards is.
    window.hands.app.update_settings(|s| s.auto_save_on = false);
    new(&mut window);
    call(&mut window, "Kilns");
    new(&mut window);
    assert!(window.mentions("Kilns") && window.hands.app.dialog_open(), "{:?}", window.said());
}

#[test]
fn a_new_deck_and_an_import_keep_it_and_undo_goes_back_to_it() {
    let new_by_key = |window: &mut Window| {
        window.hands.dispatch(Input::Key("n", true, false, false));
    };
    let new_on_decks = |window: &mut Window| window.click("decks:new");
    let dropped = |window: &mut Window| window.hands.app.given("Third.ydk", b"#main\n900000009\n");
    for (at, does) in [&new_by_key as &dyn Fn(&mut Window), &new_on_decks, &dropped].into_iter().enumerate() {
        let mut window = changed(true);
        does(&mut window);
        window.settled();
        assert_ne!(window.hands.app.builder.name, "First", "{at}");
        assert_eq!((main(&window, "a"), window.deck("a").entry.name.as_str()), (3, "First"), "{at}");
        window.hands.app.builder.undo();
        assert_eq!(window.hands.app.builder.deck_id.as_deref(), Some("a"), "{at}");
        assert_eq!(window.kept().len(), 2, "never a second copy: {at}");
    }
}

#[test]
fn an_edit_that_cannot_be_saved_stays_on_the_builder() {
    let by_key = |window: &mut Window| {
        window.hands.dispatch(Input::Key("n", true, false, false));
    };
    let on_decks = |window: &mut Window| window.click("decks:new");
    let another = |window: &mut Window| window.click("decks:row:b");
    let dropped = |window: &mut Window| window.hands.app.given("Third.ydk", b"#main\n900000009\n");
    for (at, does) in [&by_key as &dyn Fn(&mut Window), &on_decks, &another, &dropped].into_iter().enumerate() {
        let mut window = changed(true);
        // Groups that neither read nor could be set aside: nothing is written over them.
        let sql = "UPDATE deckEntity SET extendedJson = '{' WHERE id = 'a'";
        window.hands.app.library.as_deref().expect("a library").execute(sql, []).expect("written");
        does(&mut window);
        window.settled();
        let builder = &window.hands.app.builder;
        assert_eq!((builder.name.as_str(), builder.deck.main.len(), builder.dirty), ("First", 3, true), "{at}");
    }
}

#[test]
fn a_version_put_back_keeps_a_deck_never_saved_whatever_auto_save_says() {
    for auto in [true, false] {
        let mut window = changed(auto);
        for places in [9..11, 12..15] {
            assert!(library::load(&mut window.hands.app, "b"));
            let next = cards(&window, places);
            window.hands.app.builder.set_cards(next, "changed");
            library::save_builder(&mut window.hands.app).expect("saved");
        }
        window.hands.app.builder.new_deck();
        window.hands.app.builder.name = "Never saved".into();
        let built = cards(&window, 0..40);
        window.hands.app.builder.set_cards(built, "built");
        window.go(PageId::Decks);
        window.right_click("decks:row:b");
        window.click("menu:deck:versions");
        window.settled();
        let presses = window.hands.page.presses();
        let back = presses.iter().map(|(press, _)| press.name.clone()).find(|name| name.starts_with("versions:back:"));
        window.click(&back.expect("an older version"));
        window.settled();
        assert_eq!(window.hands.app.builder.deck_id.as_deref(), Some("b"));
        let kept = window.kept().into_iter().find(|d| d.entry.name == "Never saved").expect("kept");
        assert_eq!(kept.entry.deck.main.len(), 40, "auto save {auto}");
    }
}

#[test]
fn a_deleted_deck_is_not_brought_back_by_what_it_was_owed() {
    let mut window = changed(true);
    library::delete(&mut window.hands.app, "a").expect("deleted");
    assert!(window.kept().iter().all(|d| d.entry.id != "a"));
    assert_eq!(window.hands.app.builder.name, "Second");
}

/// `B320`: a library that refuses the save keeps nothing, so nothing takes the deck's place, and the person is told why.
#[test]
fn a_deck_that_could_not_be_kept_stays_on_the_builder_whatever_was_to_take_its_place() {
    let key = |window: &mut Window| {
        window.hands.dispatch(Input::Key("n", true, false, false));
    };
    let new_on_decks = |window: &mut Window| window.click("decks:new");
    let row = |window: &mut Window| window.click("decks:row:b");
    let dropped = |window: &mut Window| window.hands.app.given("Third.ydk", b"#main\n900000009\n");
    let scanned = |window: &mut Window| {
        let app = &mut window.hands.app;
        let code = neue_core::ydk::deck_exports::ydke_encode(&app.builder.deck);
        neue_pages::imports::scanned(app, &code);
    };
    let ways: [&dyn Fn(&mut Window); 5] = [&key, &new_on_decks, &row, &dropped, &scanned];
    for (at, does) in [true, false].into_iter().flat_map(|auto| ways.iter().map(move |way| (auto, way))) {
        let mut window = changed(at);
        refuses(&window, "on");
        does(&mut window);
        window.settled();
        let builder = &window.hands.app.builder;
        assert_eq!((builder.deck_id.as_deref(), builder.deck.main.len(), builder.dirty), (Some("a"), 3, true), "{at}");
        assert!(said(&window).starts_with("The deck was not saved: "), "{at}: {}", said(&window));
        // Once it can be written it is, and the other takes its place.
        refuses(&window, "off");
        window.go(PageId::Decks);
        does(&mut window);
        window.settled();
        assert_eq!(main(&window, "a"), 3, "{at}");
        assert!(window.hands.app.builder.deck_id.as_deref() != Some("a"), "{at}");
    }
}

type Way = (&'static str, fn(&mut Window));

/// Every way another deck comes, but one of a web, which saves whatever it leaves without a question.
const WAYS: [Way; 5] = [
    ("the key", |w| {
        w.hands.dispatch(Input::Key("n", true, false, false));
    }),
    ("New deck on Decks", |w| w.click("decks:new")),
    ("a deck opened", |w| w.click("decks:row:b")),
    ("a file", |w| w.hands.app.given("Third.ydk", b"#main\n900000009\n")),
    ("a code", |w| {
        let app = &mut w.hands.app;
        let deck = Deck { main: vec![CardId(900_000_009)], ..Deck::default() };
        neue_pages::imports::scanned(app, &neue_core::ydk::deck_exports::ydke_encode(&deck));
    }),
];

/// `B624`: with Auto save off a changed deck went with New deck, and the undo with the next one opened.
#[test]
fn a_saved_deck_is_saved_before_any_other_with_auto_save_off_and_on() {
    for auto in [true, false] {
        for (way, takes) in WAYS {
            let mut window = changed(auto);
            takes(&mut window);
            window.settled();
            assert!(
                !window.hands.app.dialog_open() && window.hands.app.builder.deck_id.as_deref() != Some("a"),
                "{way}"
            );
            assert_eq!(main(&window, "a"), 3, "{way}, Auto save {auto}");
        }
    }
}

/// A deck never saved, with Auto save off, is the person's to keep or let go, whatever is to take its place.
#[test]
fn a_deck_never_saved_is_asked_about_before_any_other() {
    for (way, takes) in WAYS {
        for answer in [None, Some("unsaved:discard"), Some("unsaved:save")] {
            let mut window = changed(false);
            let app = &mut window.hands.app;
            assert!(library::save_builder(app).is_ok());
            app.builder.new_deck();
            app.builder.name = "Never saved".into();
            let built = cards(&window, 0..5);
            window.hands.app.builder.set_cards(built, "built");
            window.settled();
            takes(&mut window);
            window.settled();
            assert!(window.hands.app.dialog_open(), "{way}");
            assert_eq!(window.hands.app.builder.deck.main.len(), 5, "nothing done yet: {way}");
            if let Some(answer) = answer {
                window.click(answer);
            } else {
                window.key("escape");
            }
            window.settled();
            let app = &window.hands.app;
            assert!(!app.dialog_open());
            assert_eq!(
                app.builder.name == "Never saved" && app.builder.deck.main.len() == 5,
                answer.is_none(),
                "{way}"
            );
            let kept = window.kept().iter().filter(|d| d.entry.name == "Never saved").count();
            assert_eq!(kept, usize::from(answer == Some("unsaved:save")), "{way}, {answer:?}");
        }
    }
}

/// *Save it* pressed while the library refuses: the deck stays, the question with it, and the person is told why.
#[test]
fn a_question_answered_by_a_save_that_fails_stays_up() {
    for (way, takes) in WAYS {
        let mut window = changed(false);
        assert!(library::save_builder(&mut window.hands.app).is_ok());
        window.hands.app.builder.new_deck();
        window.hands.app.builder.name = "Never saved".into();
        let built = cards(&window, 0..5);
        window.hands.app.builder.set_cards(built, "built");
        window.settled();
        takes(&mut window);
        window.settled();
        refuses(&window, "on");
        window.click("unsaved:save");
        window.settled();
        let builder = &window.hands.app.builder;
        assert_eq!((builder.name.as_str(), builder.deck.main.len(), builder.dirty), ("Never saved", 5, true), "{way}");
        assert_eq!(builder.deck_id, None, "a deck that is nowhere has no id: {way}");
        assert!(window.hands.app.dialog_open(), "{way}");
        assert!(said(&window).starts_with("The deck was not saved: "), "{way}: {}", said(&window));
        // Pressed again once the library takes it, it is kept and the other comes.
        refuses(&window, "off");
        window.click("unsaved:save");
        window.settled();
        assert!(!window.hands.app.dialog_open() && window.hands.app.builder.name != "Never saved", "{way}");
        let kept = window.kept().into_iter().find(|d| d.entry.name == "Never saved").expect("kept");
        assert_eq!(kept.entry.deck.main.len(), 5, "{way}");
    }
}

/// A step along a web asks nothing, and is not taken while the library refuses the deck it would leave.
#[test]
fn a_step_along_a_web_waits_for_the_deck_it_leaves() {
    for auto in [true, false] {
        let mut window = changed(auto);
        refuses(&window, "on");
        assert!(!library::step_to(&mut window.hands.app, "b"));
        let builder = &window.hands.app.builder;
        assert_eq!((builder.deck_id.as_deref(), builder.deck.main.len(), builder.dirty), (Some("a"), 3, true));
        assert!(said(&window).starts_with("The deck was not saved: ") && !window.hands.app.dialog_open());
        refuses(&window, "off");
        assert!(library::step_to(&mut window.hands.app, "b"));
        assert_eq!((window.hands.app.builder.deck_id.as_deref(), main(&window, "a")), (Some("b"), 3));
    }
}

/// An empty deck never saved and never named has nothing to lose. One somebody named has (B983).
#[test]
fn an_empty_deck_never_saved_is_not_asked_about() {
    for (way, takes) in WAYS {
        let mut window = changed(false);
        assert!(library::save_builder(&mut window.hands.app).is_ok());
        window.hands.app.builder.new_deck();
        window.hands.app.builder.dirty = true;
        assert_eq!(window.hands.app.builder.name, library::UNTITLED);
        window.settled();
        takes(&mut window);
        window.settled();
        assert!(!window.hands.app.dialog_open(), "{way}");
        assert_eq!(window.kept().len(), 2, "{way}");
    }
}

/// A deck scanned from its code is on the builder, and so is the page (B934).
#[test]
fn a_code_scanned_on_another_page_turns_to_the_builder() {
    for code in ["#main\n900000001\n", "https://example.com"] {
        let mut window = changed(false);
        window.hands.app.builder.dirty = false;
        window.go(PageId::Decks);
        neue_pages::imports::scanned(&mut window.hands.app, code);
        window.settled();
        assert_eq!(window.hands.shell.page(), PageId::Builder, "{code}");
    }
}

/// A code with no deck in it takes nobody's place, so nothing is asked or saved for it.
#[test]
fn a_code_with_no_deck_in_it_asks_nothing() {
    let mut window = changed(false);
    neue_pages::imports::scanned(&mut window.hands.app, "https://example.com");
    window.settled();
    let builder = &window.hands.app.builder;
    assert!(!window.hands.app.dialog_open() && builder.dirty && builder.deck_id.as_deref() == Some("a"));
}

/// Files called `names`, a deck in each, dropped together.
fn dropped(window: &mut Window, names: &[&str]) {
    for name in names {
        window.hands.app.given(&format!("{name}.ydk"), b"#main\n900000001\n900000002\n");
    }
    window.settled();
}

/// Four files dropped together on an empty builder with Auto save off: the first is on it, and three wait.
fn three_waiting() -> Window {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.update_settings(|s| s.auto_save_on = false);
    dropped(&mut window, &["One", "Two", "Three", "Four"]);
    let waits = "3 are waiting: each is saved before the next, and the last stays open.";
    assert!(window.mentions(waits), "{:?}", window.said());
    window
}

fn names(window: &Window) -> Vec<String> {
    let mut names: Vec<_> = window.kept().into_iter().map(|d| d.entry.name).collect();
    names.sort();
    names
}

/// Files dropped together are one question, and none of them is lost by its answer (B871).
#[test]
fn several_files_dropped_together_are_asked_about_once_and_all_come() {
    let all = ["One", "Three", "Two"];
    for (answer, kept) in [("unsaved:save", &all[..]), ("unsaved:discard", &all[1..])] {
        let mut window = three_waiting();
        window.click(answer);
        window.settled();
        assert!(!window.hands.app.dialog_open() && window.hands.app.builder.name == "Four", "{answer}");
        assert_eq!(names(&window), kept, "{answer}: only what the person let go of is gone");
    }
    // Put away, the first stays on the builder and it is said that the others did not come.
    let mut window = three_waiting();
    window.key("escape");
    window.settled();
    assert!(!window.hands.app.dialog_open() && window.hands.app.builder.name == "One" && names(&window).is_empty());
    assert_eq!(said(&window), "3 decks were not taken in. \u{201c}One\u{201d} is on the builder");
}

/// The library refusing partway leaves the question up, of the deck that stands there now, with the rest in it; they come once it
/// takes them.
#[test]
fn files_that_wait_come_once_the_library_takes_the_one_before() {
    let mut window = three_waiting();
    refuses(&window, "on");
    window.click("unsaved:discard");
    window.settled();
    assert!(window.hands.app.dialog_open() && window.hands.app.builder.name == "Two");
    assert!(window.mentions("\u{201c}Two\u{201d} has never been saved."), "{:?}", window.said());
    refuses(&window, "off");
    window.click("unsaved:save");
    window.settled();
    assert!(!window.hands.app.dialog_open() && window.hands.app.builder.name == "Four");
    assert_eq!(names(&window), ["Three", "Two"]);
}

/// A deck that arrives while files wait answers their question, and one opened from the library takes their turn: either way it is
/// said that they did not come.
#[test]
fn files_that_wait_give_way_to_another_deck_and_it_is_said() {
    let mut window = three_waiting();
    let deck = cards(&window, 0..3);
    window.hands.app.builder.adopt(deck, "Another", None);
    window.settled();
    assert!(!window.hands.app.dialog_open() && window.hands.app.builder.name == "Another");
    assert_eq!(said(&window), "3 decks were not taken in. \u{201c}Another\u{201d} is on the builder");

    let mut window = three_waiting();
    neue_pages::imports::scanned(&mut window.hands.app, "#main\n900000001\n");
    window.settled();
    assert!(window.hands.app.dialog_open() && !window.mentions("are waiting"), "{:?}", window.said());
    assert_eq!(said(&window), "3 decks were not taken in. \u{201c}One\u{201d} is on the builder");
}

/// What was open as the files dropped is closed by the page turned to, and the first Escape after that is the question's.
#[test]
fn the_first_escape_closes_the_question_whatever_was_open_as_the_files_dropped() {
    for open in ["nothing", "a menu", "the palette"] {
        let mut window = changed(false);
        assert!(library::keep_standing(&mut window.hands.app));
        match open {
            "a menu" => window.right_click("decks:row:b"),
            "the palette" => drop(window.hands.dispatch(Input::Chosen(DeskAction::Palette))),
            _ => {}
        }
        window.settled();
        assert_eq!(window.hands.app.menu.is_some() || window.hands.app.palette.is_some(), open != "nothing", "{open}");
        dropped(&mut window, &["One", "Two", "Three"]);
        let app = &window.hands.app;
        assert!(app.dialog_open() && app.menu.is_none() && app.palette.is_none(), "{open}");
        window.key("escape");
        window.settled();
        assert!(!window.hands.app.dialog_open() && window.hands.app.builder.name == "One", "{open}");
    }
}

/// The covers a scanned deck came with are chosen for it once it is saved, for it alone and once (B1354).
#[test]
fn a_scanned_deck_s_covers_are_its_own_once_it_is_saved() {
    let text = "#main\n900000009\n900000009\n900000008\n#extra\n!side\n";
    let parsed = neue_core::ydk::ydk_codec::parse(text).document;
    let miniz = neue_core::ydk::deck_qr::Miniz;
    let code = neue_core::ydk::deck_qr::write("Scanned", &parsed, &[900_000_008, 900_000_009], &miniz, None);
    let code = code.expect("writes").expect("fits").parts.concat();
    let covers = |w: &Window, id: &str| library::covers(&w.hands.app, id).to_vec();
    let own = vec![900_000_008, 900_000_009];
    for away in [false, true] {
        let save = |w: &mut Window| {
            if away {
                library::save_away(&mut w.hands.app, true);
                w.hands.app.library.as_ref().expect("a library").settle();
                library::heard(&mut w.hands.app).expect("asked").came.expect("saved");
            } else {
                library::save_builder(&mut w.hands.app).expect("saved");
            }
            w.hands.app.builder.deck_id.clone().expect("an id")
        };
        // Undone before it was saved, back to a deck deleted since: that one gets none of them, and put back it has them.
        let mut w = changed(false);
        library::save_builder(&mut w.hands.app).expect("saved");
        neue_pages::imports::scanned(&mut w.hands.app, &code);
        assert_eq!(w.hands.app.builder.name, "Scanned");
        library::delete(&mut w.hands.app, "a").expect("deleted");
        w.hands.app.builder.undo();
        let other = save(&mut w);
        assert_eq!(covers(&w, &other), Vec::<i32>::new());
        w.hands.app.builder.redo();
        let scanned = save(&mut w);
        assert!(scanned != other && w.hands.app.builder.name == "Scanned");
        assert_eq!(covers(&w, &scanned), own);
        // Once: what is chosen for it later stands.
        library::set_covers(&mut w.hands.app, &scanned, None);
        w.hands.app.builder.undo();
        w.hands.app.builder.redo();
        assert_eq!(save(&mut w), scanned);
        assert_eq!(covers(&w, &scanned), Vec::<i32>::new());
        // A new deck in its place, not saved, takes none with it.
        neue_pages::imports::scanned(&mut w.hands.app, &code);
        w.hands.app.builder.new_deck();
        let empty = save(&mut w);
        assert_eq!(covers(&w, &empty), Vec::<i32>::new());
    }
}
