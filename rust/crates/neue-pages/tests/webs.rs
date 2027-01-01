//! The Format page and the web on the builder's bar, pressed as a window presses them, over a library of their own: every
//! action, menu row, key and gesture they have does what Kotlin's does (`FormatPage.kt`, `Matchups.kt`, `Webs.kt`,
//! `WebSwitch.kt`).

use neue_pages_common as common;

use common::window::{Window, field};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::deck::deck_groups_codec;
use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::{self, Turn};
use neue_core::web::web_codec;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::library;
use neue_pages::menus::{Ask, From};
use neue_pages::shell::{Drawn, PageId};
use neue_pages::webs::{self, View, Webs};
use neue_store::decks;

const NAMES: [&str; 5] = [
    "Lantern Parade",
    "Marsh Choir",
    "Glass Heron",
    "Tin Orchard, the list from the winter regional and a name long enough to wrap",
    "Quiet Harbour",
];

fn format() -> Window {
    Window::desk(PageId::Format)
}

fn tile(window: &Window, at: usize) -> String {
    format!("format:tile:{}", window.ids()[at])
}

/// A press on a row of the menu called `menu`.
fn choose(window: &mut Window, menu: &str, key: &str) {
    window.click(&format!("menu:{menu}:{key}"));
    window.settled();
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:?}", window.said());
}

#[test]
fn an_empty_page_offers_the_first_web_and_a_second_is_new_web() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.go(PageId::Format);
    says(&window, "No webs yet.");
    assert!(window.says("0 webs"), "{:?}", window.said());
    window.click("format:first");
    window.settled();
    assert_eq!((window.web().name.as_str(), window.web().entries.len()), ("Spring Regional", 0));
    says(&window, "Spring Regional \u{b7} 0 decks \u{b7} 0 yours");
    says(&window, "No decks in this web yet.");
    window.click("format:new");
    window.settled();
    assert_eq!(window.web().name, "New web", "and it is the one open");
    let names = window.hands.app.held::<Webs>().map(|w| w.library().webs.iter().map(|w| w.name.clone()).collect());
    assert_eq!(names, Some(vec!["Spring Regional".to_string(), "New web".to_string()]));
    // The other is a press away, and its page is its own.
    let first = window.hands.app.held::<Webs>().expect("webs").library().webs[0].id.clone();
    window.click(&format!("format:web:{first}"));
    assert_eq!(window.web().name, "Spring Regional");
}

#[test]
fn the_page_lists_the_web_s_decks_with_whose_they_are_and_their_shares() {
    let window = format();
    assert_eq!(window.names(), NAMES);
    says(&window, "Winter Regional \u{b7} 5 decks \u{b7} 2 yours");
    for words in ["20%", "30%", "15%", "Shares written down add up to 65%."] {
        says(&window, words);
    }
    let said = window.said();
    let shown: Vec<&String> = said.iter().filter(|s| NAMES.contains(&s.as_str())).collect();
    assert_eq!(shown, NAMES.iter().collect::<Vec<_>>(), "in the web's order");
    assert_eq!(said.iter().filter(|s| *s == "Mine").count(), 5);
    let deck = &window.deck(&window.ids()[0]).entry.deck;
    let counts = format!("{} \u{b7} {} \u{b7} {}", deck.main.len(), deck.extra.len(), deck.side.len());
    says(&window, &counts);
}

/// Whether a caret is drawn in sight of the box called `name`.
fn caret_in_sight(window: &Window, name: &str) -> bool {
    let caret = window.hands.page.caret_in().into_iter().next().expect("a caret");
    let at = window.hands.app.scrolled(name);
    assert_eq!(caret.name, name);
    caret.top >= at && caret.foot <= at + caret.room
}

#[test]
fn a_long_note_is_scrolled_to_what_is_being_written_and_the_wheel_may_look_elsewhere() {
    const SCROLL: &str = "scroll:format:notes";
    for query in [false, true] {
        let mut window = Window::desk(PageId::Format);
        window.click("format:notes");
        let words = "Everyone sides the same three cards. ".repeat(60);
        // A key at a time, and as an input method hands over all of it.
        if query {
            window.hands.dispatch(Input::Query(&words));
        } else {
            window.typed(&words);
        }
        assert!(caret_in_sight(&window, SCROLL), "the end, where the caret is");
        let foot = window.hands.app.scrolled(SCROLL);
        let (_, most) = window.hands.page.scroll("format:notes").expect("a box that scrolls");
        assert_eq!(foot, most, "the whole of the last line");
        // A line up is in sight still, and moves nothing.
        window.key("up");
        assert_eq!(window.hands.app.scrolled(SCROLL), foot);
        window.key("home");
        assert!(caret_in_sight(&window, SCROLL) && window.hands.app.scrolled(SCROLL) == 0, "and its start");
        window.key("end");
        assert_eq!(window.hands.app.scrolled(SCROLL), foot);
        let at = window.at("format:notes");
        window.point(at);
        let up = Wheel { notches: -1.0, shift: false, system: WheelSystem::Linux, lines: 3.0 };
        window.hands.dispatch(Input::Wheel(up));
        window.settled();
        assert!(window.hands.app.scrolled(SCROLL) < foot, "the wheel is not undone");
    }
}

#[test]
fn the_name_and_the_notes_are_written_where_they_stand_and_kept_as_they_are_typed() {
    let mut window = format();
    window.click("format:name");
    window.typed(" 2027");
    assert_eq!(window.web().name, "Winter Regional 2027");
    // Enter ends a name, and the keys are the page's again.
    window.key("enter");
    window.typed("x");
    assert_eq!(window.web().name, "Winter Regional 2027");
    window.click("format:notes");
    window.key("enter");
    window.typed("Bring dice.");
    assert!(window.web().notes.ends_with("full of Saddles.\nBring dice."), "{}", window.web().notes);
    // Escape lets go of the field and nothing else.
    window.key("escape");
    let kept = neue_store::prefs::webs(window.hands.app.library.as_deref().expect("a library")).expect("read").value;
    assert!(kept.webs[0].notes.ends_with("Bring dice."), "written as it is let go of");
    window.typed("x");
    assert!(window.web().notes.ends_with("dice."));
    // Nor is it left for later when the page is.
    window.click("format:notes");
    window.typed(" And water.");
    window.go(PageId::Decks);
    let kept = neue_store::prefs::webs(window.hands.app.library.as_deref().expect("a library")).expect("read").value;
    assert!(kept.webs[0].notes.ends_with("And water."), "written as the page is left");
    window.go(PageId::Format);
    // And a press elsewhere.
    window.click("format:name");
    window.click_at((1_900.0, 1_070.0), Button::Primary);
    window.typed("x");
    assert_eq!(window.web().name, "Winter Regional 2027");
    // Kept: another app over the same library reads them.
    let library = window.hands.app.library.as_deref().expect("a library");
    let kept = neue_store::prefs::webs(library).expect("read").value;
    assert_eq!(kept.webs[0].name, "Winter Regional 2027");
    assert!(kept.webs[0].updated_at_epoch_ms > 0);
}

#[test]
fn a_tile_opens_its_deck_on_the_builder_and_a_right_click_its_menu_there() {
    let mut window = format();
    window.point(window.at(&tile(&window, 1)));
    window.right_click(&tile(&window, 1));
    let at = window.at(&tile(&window, 1));
    assert_eq!(window.hands.app.menu.as_ref().map(|m| m.at), Some(at));
    let rows = [
        "Open in the builder",
        "Side this deck | Matchups",
        "\u{2605} One of mine",
        "Share of the field\u{2026} | 30%",
        "Earlier in the web",
        "Later in the web",
        "Copy to my library",
        "Remove from the web",
    ];
    assert_eq!(window.menu(), rows);
    choose(&mut window, "tile", "open");
    assert_eq!(window.hands.shell.page(), PageId::Builder);
    assert_eq!(window.hands.app.builder.name, NAMES[1]);
    window.go(PageId::Format);
    says(&window, "\u{b7} on the builder");
    window.click(&tile(&window, 2));
    window.settled();
    assert_eq!((window.hands.shell.page(), window.hands.app.builder.name.as_str()), (PageId::Builder, NAMES[2]));
}

#[test]
fn the_first_deck_goes_no_earlier_the_last_no_later_and_one_unknown_says_so() {
    let mut window = format();
    window.right_click(&tile(&window, 0));
    let menu = window.menu();
    assert_eq!((menu[2].as_str(), menu[4].as_str()), ("Not one of mine", "[Earlier in the web]"));
    // A row that is off does nothing and leaves the menu where it is.
    window.click("menu:tile:earlier");
    assert_eq!(window.names(), NAMES);
    choose(&mut window, "tile", "later");
    assert_eq!(window.names()[..2], [NAMES[1], NAMES[0]]);
    window.right_click(&tile(&window, 1));
    choose(&mut window, "tile", "earlier");
    assert_eq!(window.names(), NAMES);
    window.right_click(&tile(&window, 4));
    let menu = window.menu();
    assert_eq!((menu[3].as_str(), menu[5].as_str()), ("Share of the field\u{2026} | \u{2014}", "[Later in the web]"));
}

#[test]
fn a_deck_is_marked_as_the_person_s_from_its_tile_and_from_its_menu() {
    let mut window = format();
    let mine = |window: &Window| window.web().entries.iter().map(|e| e.mine).collect::<Vec<_>>();
    assert_eq!(mine(&window), [true, false, false, true, false]);
    let second = window.ids()[1].clone();
    window.click(&format!("format:mine:{second}"));
    assert_eq!(mine(&window), [true, true, false, true, false]);
    assert_eq!(window.hands.shell.page(), PageId::Format, "the tile under it is not opened");
    says(&window, "3 yours");
    window.right_click(&tile(&window, 1));
    choose(&mut window, "tile", "mine");
    assert_eq!(mine(&window), [true, false, false, true, false]);
}

#[test]
fn an_edit_of_a_web_is_dated_for_the_other_devices() {
    let mut window = format();
    let id = window.web().id;
    window.hands.app.with(|webs: &mut Webs, app| {
        let mut old = webs.selected().cloned().expect("a web");
        old.updated_at_epoch_ms = 5;
        webs.adopt(app, old);
    });
    assert_eq!((window.web().id, window.web().updated_at_epoch_ms), (id, 5));
    let second = window.ids()[1].clone();
    window.click(&format!("format:mine:{second}"));
    assert!(window.web().updated_at_epoch_ms > 1_700_000_000_000);
}

#[test]
fn a_share_is_chosen_from_the_menu_where_the_tile_s_stood() {
    let mut window = format();
    window.right_click(&tile(&window, 4));
    let at = window.hands.app.menu.as_ref().map(|m| m.at);
    choose(&mut window, "tile", "share");
    assert_eq!(window.hands.app.menu.as_ref().map(|m| m.at), at);
    let shares = ["Unknown", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "50%"];
    assert_eq!(window.menu(), shares);
    assert_eq!(window.chosen(), ["Unknown"]);
    choose(&mut window, "share", "35");
    assert_eq!(window.web().entries[4].share, Some(35));
    assert_eq!(window.web().entries[4].share_source.as_deref(), Some("hand"));
    says(&window, "Shares written down add up to 100%.");
    window.right_click(&tile(&window, 4));
    choose(&mut window, "tile", "share");
    assert_eq!(window.chosen(), ["35%"]);
    choose(&mut window, "share", "unknown");
    assert_eq!(window.web().entries[4].share, None);
    // With none written down, the line says what the page is for.
    for at in 0..3 {
        window.right_click(&tile(&window, at));
        choose(&mut window, "tile", "share");
        choose(&mut window, "share", "unknown");
    }
    says(&window, "Star the decks you play; click one to open it in the builder.");
}

#[test]
fn a_deck_is_copied_out_and_removing_one_asks_first() {
    let mut window = format();
    let (id, before) = (window.ids()[1].clone(), window.kept().len());
    // What is written on it goes along.
    let mut noted = window.deck(&id);
    noted.entry.notes = "Mulligan nothing.".into();
    decks::put(window.hands.app.library.as_deref().expect("a library"), &noted).expect("kept");
    webs::reread(&mut window.hands.app);
    window.settled();
    window.right_click(&tile(&window, 1));
    choose(&mut window, "tile", "copy");
    says(&window, "\u{201c}Marsh Choir\u{201d} copied to your library");
    let copies: Vec<_> = window.kept().into_iter().filter(|d| d.entry.name == NAMES[1]).collect();
    assert_eq!((window.kept().len(), copies.len()), (before + 1, 2));
    assert_eq!(copies[0].entry.deck, copies[1].entry.deck);
    assert!(copies.iter().all(|d| d.entry.notes == "Mulligan nothing."));
    assert_eq!(window.names(), NAMES, "the web keeps its own");
    window.right_click(&tile(&window, 1));
    choose(&mut window, "tile", "remove");
    says(&window, "Remove \u{201c}Marsh Choir\u{201d}");
    says(&window, "The deck leaves \u{201c}Winter Regional\u{201d} and is deleted");
    window.click("confirm:cancel");
    assert_eq!(window.names(), NAMES);
    window.right_click(&tile(&window, 1));
    choose(&mut window, "tile", "remove");
    window.click("confirm:do");
    window.settled();
    says(&window, "Removed \u{201c}Marsh Choir\u{201d}");
    assert_eq!(window.names().len(), 4);
    assert!(!window.kept().iter().any(|d| d.entry.id == id), "a web's decks are nowhere else");
    assert!(window.kept().iter().any(|d| d.entry.name == NAMES[1]), "and the copy stays");
}

#[test]
fn a_library_deck_is_copied_in_with_everything_it_has() {
    let mut window = format();
    window.click("format:library");
    assert_eq!(window.menu(), ["[Your library has no decks yet]"], "a web's decks are not the library's");
    window.key("escape");
    window.keep("mine", "River Clock", &[0, 0, 1], Some(r#"{"notes":"kept"}"#));
    window.click("format:library");
    let said = "[A copy comes into the web; the library keeps its own]";
    assert_eq!(window.menu(), [said, "River Clock | 3"]);
    window.click("menu:weblibrary:said");
    assert_eq!(window.names(), NAMES);
    choose(&mut window, "weblibrary", "mine");
    says(&window, "Copied \u{201c}River Clock\u{201d} into Winter Regional");
    assert_eq!(window.names()[5], "River Clock");
    let copy = window.deck(&window.ids()[5]);
    let own = window.deck("mine");
    assert_ne!(copy.entry.id, "mine");
    assert_eq!((copy.entry.deck, copy.extended), (own.entry.deck, own.extended));
    assert!(!window.web().entries[5].mine);
}

/// The deck called `id` on the builder, with another name and its last card gone, which nobody saved.
fn with_changes(window: &mut Window, id: &str) -> neue_core::model::deck::Deck {
    let app = &mut window.hands.app;
    assert!(library::load(app, id));
    app.builder.prefs.auto_save = false;
    app.builder.name = "River at Night".into();
    app.builder.deck.main.pop();
    app.builder.dirty = true;
    window.settled();
    window.hands.app.builder.deck.clone()
}

/// A copy is of the deck as a person sees it, into a web and out of one, and that is said (LATER 95).
#[test]
fn a_deck_with_changes_not_saved_goes_into_a_web_and_out_of_one_with_them() {
    let mut window = format();
    window.keep("mine", "River Clock", &[0, 0, 1], Some(r#"{"notes":"kept"}"#));
    let stands = with_changes(&mut window, "mine");
    window.click("format:library");
    assert_eq!(window.menu()[1], "River at Night | 2");
    choose(&mut window, "weblibrary", "mine");
    says(
        &window,
        "Copied \u{201c}River at Night\u{201d} into Winter Regional, with the changes you have not saved yet",
    );
    let (copy, own) = (window.deck(&window.ids()[5]), window.deck("mine"));
    assert_eq!((copy.entry.name.as_str(), &copy.entry.deck), ("River at Night", &stands));
    assert_eq!((own.entry.name.as_str(), own.entry.deck.main.len()), ("River Clock", 3), "what is saved stays");
    assert!(copy.extended.is_some_and(|all| all.get("notes").is_some()));

    let (id, before) = (window.ids()[1].clone(), window.kept());
    let stands = with_changes(&mut window, &id);
    window.right_click(&tile(&window, 1));
    choose(&mut window, "tile", "copy");
    says(&window, "\u{201c}River at Night\u{201d} copied to your library, with the changes you have not saved yet");
    let new: Vec<_> = window.kept().into_iter().filter(|d| !before.contains(d)).collect();
    assert_eq!(new.len(), 1, "the copy, and nothing else is written");
    assert_eq!(new[0].entry.deck, stands);
}

#[test]
fn a_file_is_asked_for_and_read_into_the_web_or_as_one() {
    let mut window = format();
    let web = window.web().id;
    window.click("format:import");
    window.click("format:open");
    let into = |into: Option<String>| Ask::Web { into, from: From::File };
    assert_eq!(window.asked(), [into(Some(web.clone())), into(None)]);
    let deck = "#main\n900000003\n900000003\n!side\n900000004\n";
    webs::file(&mut window.hands.app, Some(&web), "Reed.Boat.ydk", deck);
    window.settled();
    says(&window, "Added \u{201c}Reed.Boat\u{201d} to Winter Regional");
    assert_eq!(window.deck(&window.ids()[5]).entry.deck.main, [CardId(900_000_003); 2]);
    // A deck opened as a web is not one; a web opened anywhere is a new web, even over another.
    webs::file(&mut window.hands.app, None, "Reed.ydk", deck);
    window.settled();
    says(&window, "That is a deck, not a web: open a web first, then Import deck");
    webs::file(&mut window.hands.app, Some(&web), "field.ydkw", &field());
    window.settled();
    says(&window, "Opened \u{201c}Winter Regional\u{201d}: 5 decks");
    assert_eq!(window.names(), NAMES);
    assert_ne!(window.web().id, web);
}

#[test]
fn a_web_opened_twice_is_two_and_its_plans_follow_its_decks_to_their_new_ids() {
    let window = format();
    let ids = window.ids();
    let siding = deck_siding::read(window.deck(&ids[0]).extended.as_ref());
    let against: Vec<&str> = siding.matchups.iter().filter_map(|m| m.deck_id.as_deref()).collect();
    assert!(!against.is_empty() && against.iter().all(|id| ids.iter().any(|own| own == id)), "{against:?} in {ids:?}");
    assert!(ids.iter().all(|id| !id.starts_with("w-")), "none keeps the file's own");
}

#[test]
fn export_hands_over_a_file_that_opens_as_the_same_web() {
    let mut window = format();
    window.click("format:export");
    let asked = window.asked();
    let [Ask::Keep { name, text }] = asked.as_slice() else { panic!("{asked:?}") };
    assert_eq!(name, "Winter Regional.ydkw");
    let (file, was) = (web_codec::read(text).expect("a web"), web_codec::read(&field()).expect("a web"));
    assert_eq!((&file.name, &file.notes, file.decks.len()), (&was.name, &was.notes, 5));
    for (deck, was) in file.decks.iter().zip(&was.decks) {
        assert_eq!((&deck.name, deck.mine, deck.share), (&was.name, was.mine, was.share));
        assert_eq!(deck.document.deck, was.document.deck);
        let groups = |d: &web_codec::WebFileDeck| deck_groups_codec::read(d.document.extended.as_ref()).groups;
        assert_eq!(groups(deck), groups(was), "groups and all");
    }
    // Where there is a share sheet, it is asked which.
    window.hands.app.shares = true;
    window.hands.lay_out();
    window.click("format:export");
    assert_eq!(window.menu(), ["Save the .ydkw file", "Share the .ydkw file\u{2026}"]);
    choose(&mut window, "webexport", "share");
    let shared = window.asked();
    assert!(matches!(shared.as_slice(), [Ask::ShareFile { name: n, text: t }] if n == name && t == text));
    window.click("format:export");
    choose(&mut window, "webexport", "save");
    assert!(matches!(window.asked().as_slice(), [Ask::Keep { .. }]));
}

#[test]
fn a_web_with_no_decks_cannot_be_exported_and_says_why() {
    let mut window = format();
    window.click("format:new");
    window.settled();
    window.click("format:export");
    assert_eq!(window.asked(), []);
    assert_eq!(window.why_not("format:export").as_deref(), Some("The web has no decks"));
}

#[test]
fn deleting_a_web_asks_first_and_takes_its_decks_with_it() {
    let mut window = format();
    window.keep("mine", "River Clock", &[0], None);
    window.click("format:delete");
    says(&window, "Delete \u{201c}Winter Regional\u{201d}");
    says(&window, "The web and its 5 decks will be removed from this computer.");
    window.click("confirm:cancel");
    assert_eq!(window.names().len(), 5);
    // With sync on, the other devices delete them too, and it is said (B1036).
    let more = "Sync is on: it is deleted on your other devices too.";
    assert!(!window.mentions(more));
    let place = tempfile::tempdir().expect("a folder");
    common::place::meets(&mut window.hands.app, "Desk", place.path());
    window.settled();
    window.click("format:delete");
    says(&window, more);
    window.click("confirm:cancel");
    window.hands.app.update_settings(|s| s.sync.service = "off".into());
    window.click("format:delete");
    window.click("confirm:do");
    window.settled();
    says(&window, "Deleted \u{201c}Winter Regional\u{201d}");
    says(&window, "No webs yet.");
    let left: Vec<String> = window.kept().into_iter().map(|d| d.entry.id).collect();
    assert_eq!(left, ["mine"]);
}

#[test]
fn the_matchups_say_what_is_written_and_open_the_siding_editor_on_one() {
    let mut window = format();
    window.click("format:view:2");
    assert_eq!(window.hands.app.held::<Webs>().map(|w| w.view), Some(View::Matchups));
    says(&window, "How each of your decks sides against the field.");
    let ids = window.ids();
    let siding = deck_siding::read(window.deck(&ids[0]).extended.as_ref());
    let ours = siding.matchups.iter().filter(|m| m.deck_id.is_some());
    let written = ours.flat_map(|m| Turn::ENTRIES.map(|t| m.plan(t).sided())).filter(|sided| *sided).count();
    assert!(written > 0);
    says(&window, &format!("{written} of 8 plans written"));
    says(&window, "Not sided yet");
    says(&window, "30% of the field");
    // The other of the person's decks has a matchups' table of its own, and no deck of anybody else's has.
    let own = |at: usize| window.has(&format!("format:own:{}", ids[at]));
    assert_eq!([0, 1, 2, 3, 4].map(own), [true, false, false, true, false]);
    window.click(&format!("format:own:{}", ids[3]));
    says(&window, "0 of 8 plans written");
    assert!(!window.has(&format!("format:side:{}", ids[3])), "not against itself");
    window.click(&format!("format:side:{}", ids[1]));
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    says(&window, "Marsh Choir");
    assert!(window.mentions("Tin Orchard"), "sided as the deck chosen");
}

#[test]
fn matchups_with_no_deck_marked_say_how_to_mark_one() {
    let mut window = format();
    for at in [0, 3] {
        let id = window.ids()[at].clone();
        window.click(&format!("format:mine:{id}"));
    }
    window.click("format:view:2");
    says(&window, "None of these decks is marked as yours.");
    window.click("format:view:1");
    says(&window, "None of these decks is marked as yours.");
    says(&window, "Mark the deck you play \u{2014} Mine, on its tile \u{2014} and the event is read from its side");
    window.click("format:view:0");
    assert!(window.has(&tile(&window, 0)));
}

#[test]
fn siding_a_deck_from_its_menu_opens_the_editor_as_it() {
    let mut window = format();
    window.right_click(&tile(&window, 3));
    choose(&mut window, "tile", "side");
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    assert!(window.mentions("Tin Orchard"));
    // Its web is the one the Format page is on from then, whichever was.
    let (web, deck) = (window.web().id, window.ids()[3].clone());
    window.hands.app.with(|webs: &mut Webs, app| webs.create(app, "Another"));
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &deck, None));
    window.settled();
    assert_eq!(window.web().id, web);
}

#[test]
fn the_builder_steps_through_the_web_of_its_deck_and_past_its_end_to_its_start() {
    let mut window = format();
    window.click(&tile(&window, 3));
    window.settled();
    says(&window, "Winter Regional \u{b7} 4/5");
    window.click("action:web-next");
    window.settled();
    assert_eq!(window.hands.app.builder.name, NAMES[4]);
    window.alt("right");
    window.settled();
    assert_eq!(window.hands.app.builder.name, NAMES[0], "round to the first");
    window.alt("left");
    window.settled();
    assert_eq!(window.hands.app.builder.name, NAMES[4]);
    window.click("action:web-previous");
    window.settled();
    assert_eq!(window.hands.app.builder.name, NAMES[3]);
    assert_eq!(window.hands.shell.page(), PageId::Builder);
}

#[test]
fn stepping_saves_the_deck_it_leaves() {
    let mut window = format();
    window.click(&tile(&window, 1));
    window.settled();
    let card = window.hands.app.builder.cards.cards()[7].clone();
    let before = window.hands.app.builder.deck.side.len();
    assert!(window.hands.app.builder.add_card(&card, neue_core::model::deck::DeckSection::Side) || before == 15);
    window.hands.app.builder.dirty = true;
    let now = window.hands.app.builder.deck.clone();
    window.alt("right");
    window.settled();
    assert_eq!(window.deck(&window.ids()[1]).entry.deck, now);
}

#[test]
fn the_web_s_menu_on_the_builder_opens_any_deck_its_matchups_and_its_page() {
    let mut window = format();
    window.click(&tile(&window, 0));
    window.settled();
    window.click("action:web");
    let rows = window.menu();
    assert_eq!(rows[..2], ["Lantern Parade \u{b7} yours | 1", "Marsh Choir | 2"]);
    assert_eq!(rows[5..], ["Side this deck | Matchups", "Open the web in Format"]);
    assert_eq!(window.chosen(), ["Lantern Parade \u{b7} yours"]);
    let third = window.ids()[2].clone();
    choose(&mut window, "web", &third);
    assert_eq!(window.hands.app.builder.name, NAMES[2]);
    window.click("action:web");
    choose(&mut window, "web", "side");
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    says(&window, "Glass Heron");
    window.go(PageId::Builder);
    window.click("action:web");
    choose(&mut window, "web", "format");
    assert_eq!(window.hands.shell.page(), PageId::Format);
}

#[test]
fn the_web_s_steps_fold_the_bar_s_actions_away_before_the_deck_s_name() {
    let mut names = Vec::new();
    for width in (1240..=1920).step_by(40) {
        let mut window = Window::over(Form::Desk, (width, 1080), 1.0, PageId::Format);
        window.click(&tile(&window, 0));
        window.settled();
        let presses = window.hands.page.presses();
        let [left, _, right, _] =
            presses.iter().find(|(press, _)| press.name == "action:deck-name").expect("its name").1;
        names.push(right - left);
        assert_eq!(window.has("action:more"), width < 1640, "{width}");
    }
    let whole = names.last().copied().expect("a width");
    assert!(
        whole > 100.0 && names.iter().all(|name| (name - whole).abs() < 0.5),
        "its name is whole at every width: {names:?}"
    );
}

#[test]
fn a_deck_in_no_web_has_no_switch_and_one_alone_says_so() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    assert!(!window.has("action:web"));
    window.alt("right");
    let web = window.hands.app.with(|webs: &mut Webs, app| webs.create(app, ""));
    let deck = "#main\n900000003\n";
    webs::file(&mut window.hands.app, Some(&web), "Alone.ydk", deck);
    window.go(PageId::Format);
    window.click(&tile(&window, 0));
    window.settled();
    says(&window, "Web \u{b7} 1/1");
    for step in ["action:web-next", "action:web-previous"] {
        assert_eq!(window.why_not(step).as_deref(), Some("The only deck in the web"));
    }
}

#[test]
fn a_finger_has_more_on_a_tile_a_hold_for_its_menu_and_three_ways_to_import() {
    let mut window = Window::phone(PageId::Format);
    window.tap("format:import");
    assert_eq!(window.menu(), ["A .ydk or .ydkx file", "Scan a QR code | Camera", "A picture of a QR code"]);
    window.key("escape");
    let web = window.web().id;
    for (key, from) in [("camera", From::Camera), ("picture", From::Picture), ("file", From::File)] {
        window.tap("format:import");
        window.tap(&format!("menu:webimport:{key}"));
        assert_eq!(window.asked(), [Ask::Web { into: Some(web.clone()), from }]);
    }
    let first = window.ids()[0].clone();
    window.tap(&format!("format:more:{first}"));
    assert_eq!(window.menu()[0], "Open in the builder");
    window.key("escape");
    assert!(window.menu().is_empty());
    let at = window.at(&tile(&window, 0));
    window.hands.finger(0, FingerPhase::Down, at);
    window.hands.wait(700);
    assert_eq!(window.menu().len(), 8, "a finger held is the right-click");
    window.hands.finger(0, FingerPhase::Up, at);
    window.key("escape");
    window.tap(&tile(&window, 0));
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Builder);
}

#[test]
fn a_long_web_scrolls_to_its_last_deck_and_a_drag_opens_none() {
    let mut window = format();
    let web = window.web().id;
    for n in 0..60 {
        webs::file(&mut window.hands.app, Some(&web), &format!("Deck {n}.ydk"), "#main\n900000003\n");
    }
    window.settled();
    let last = tile(&window, 64);
    assert!(!window.says("Deck 59"));
    window.point((1_200.0, 700.0));
    for _ in 0..80 {
        window.hands.dispatch(Input::Wheel(neue_pages::desk::Wheel {
            notches: 1.0,
            shift: false,
            system: neue_pages::desk::WheelSystem::Linux,
            lines: 3.0,
        }));
        window.hands.wait(16);
    }
    window.hands.wait(1_000);
    window.hands.lay_out();
    assert!(window.says("Deck 59") && window.at(&last).1 < 1080.0);
    // Another web starts at its top.
    window.click("format:new");
    window.settled();
    assert_eq!(window.hands.app.held::<Webs>().expect("webs").library().webs.len(), 2);
}

#[test]
fn everything_on_a_narrow_phone_stands_inside_it() {
    let mut window = Window::over(Form::Phone { tall: true }, (720, 1560), 2.0, PageId::Format);
    for view in 0..3 {
        window.tap(&format!("format:view:{view}"));
        window.settled();
        for r in window.hands.page.readings() {
            let b = r.exact;
            assert!(b[0] >= 0.0 && b[2] <= 720.0, "view {view}: {:?} at {b:?}", r.value);
        }
    }
}

/// `name` brought into sight by scrolling the page, and how much of it, in dp.
fn brought(window: &mut Window, name: &str, density: f32) -> Option<(f32, f32)> {
    for step in 0..200 {
        window.hands.app.scrolls.insert("scroll:format".to_string(), step as f32 * 20.0 * density);
        window.hands.lay_out();
        if let Some(at) = window.hands.page.press_at(name)
            && at[3] - at[1] > 30.0 * density
        {
            return Some(((at[2] - at[0]) / density, (at[3] - at[1]) / density));
        }
    }
    None
}

#[test]
fn every_deck_of_a_web_is_reached_on_a_phone_either_way_up_and_with_the_largest_letters() {
    for (size, tall) in [((1080, 1920), true), ((1920, 1080), false)] {
        for letters in [1.0, 2.0] {
            let mut window = Window::over(Form::Phone { tall }, size, 3.0, PageId::Builder);
            window.hands.app.font_scale = letters;
            window.go(PageId::Format);
            for id in window.ids() {
                let more = brought(&mut window, &format!("format:more:{id}"), 3.0);
                assert!(more.is_some_and(|(wide, _)| wide > 40.0), "{size:?} x{letters}: {id} {more:?}");
            }
            for view in ["format:view:1", "format:view:2"] {
                assert!(brought(&mut window, view, 3.0).is_some(), "{view}");
                window.click(view);
                window.settled();
                let last = window.ids().pop().expect("a deck");
                let side = if view.ends_with('1') { "format:costs:" } else { "format:side:" };
                assert!(brought(&mut window, &format!("{side}{last}"), 3.0).is_some(), "{size:?} x{letters}: {side}");
            }
        }
    }
}

#[test]
fn an_upright_tablet_shows_a_web_s_decks_with_the_largest_letters() {
    let mut window = Window::over(Form::Tablet, (1600, 2560), 2.0, PageId::Builder);
    window.hands.app.font_scale = 2.0;
    window.go(PageId::Format);
    for id in window.ids() {
        let more = brought(&mut window, &format!("format:more:{id}"), 2.0);
        assert!(more.is_some_and(|(wide, _)| wide > 40.0), "{id} {more:?}");
    }
}

#[test]
fn a_finger_and_a_wheel_over_any_list_of_format_move_the_whole_page_on_a_phone() {
    for (size, tall) in [((1080, 1920), true), ((1920, 1080), false)] {
        for (view, row) in [("format:view:0", "tile:"), ("format:view:1", "costs:"), ("format:view:2", "side:")] {
            let mut window = Window::over(Form::Phone { tall }, size, 3.0, PageId::Builder);
            window.go(PageId::Format);
            brought(&mut window, view, 3.0).expect("the tabs");
            window.click(view);
            window.settled();
            // The first that has one: a deck of one's own costs itself nothing.
            let rows = window.ids().into_iter().map(|id| format!("format:{row}{id}"));
            let row = rows.into_iter().find(|name| brought(&mut window, name, 3.0).is_some()).expect("a row");
            let at = window.at(&row);
            let others = |window: &Window| {
                let mut all = window.hands.app.scrolls.clone();
                (all.remove("scroll:format").unwrap_or(0.0), all)
            };
            let before = others(&window);
            window.hands.drag(at, (at.0, at.1 - 300.0), 12);
            window.hands.wait(1_000);
            let dragged = others(&window);
            assert!(dragged.0 > before.0 + 100.0, "{size:?} {row}: a finger moved it {} to {}", before.0, dragged.0);
            brought(&mut window, &row, 3.0).expect("the row again");
            let before = others(&window);
            window.point(window.at(&row));
            window.hands.dispatch(Input::Wheel(neue_pages::desk::Wheel {
                notches: 1.0,
                shift: false,
                system: neue_pages::desk::WheelSystem::Linux,
                lines: 3.0,
            }));
            window.hands.wait(1_000);
            let wheeled = others(&window);
            assert!(wheeled.0 > before.0, "{size:?} {row}: the wheel moved it {} to {}", before.0, wheeled.0);
            assert_eq!(wheeled.1, before.1, "{size:?} {row}: a list of its own moved");
        }
    }
}

#[test]
fn a_still_page_asks_for_nothing() {
    let mut window = format();
    window.hands.wait(20_000);
    for view in 0..3 {
        window.click(&format!("format:view:{view}"));
        window.hands.wait(20_000);
        assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None, "view {view}");
    }
}

/// How words are set is what says what is chosen, what to press first and what is only by the way: `T`itle, `t`ext, `l`abel,
/// `m`edium, `q`uiet.
#[test]
fn every_word_is_set_as_kotlin_sets_it() {
    let mut window = format();
    let tin = "Tin Orchard, the list from the winter regional and a name long enough to wrap";
    window.is_set(&[
        ("T", "Winter Regional \u{b7} 5 decks \u{b7} 2 yours"),
        ("l", "Webs"),
        ("tm", "Winter Regional"),
        ("l", "5"),
        ("tm", "Export .ydkw"),
        ("t", "Import deck"),
        ("t", "Delete web"),
        ("tm", "The field"),
        ("tq", "The event"),
        ("tq", "Matchups"),
        ("tq", "Shares written down add up to 65%."),
        ("tm", "Mine"),
        ("tq", "Mine"),
        ("l", "20%"),
        ("tm", "Marsh Choir"),
        ("lq", "40 \u{b7} 15 \u{b7} 15"),
    ]);
    // The tile under the pointer says its counts in ink.
    window.point(window.at(&tile(&window, 0)));
    window.is_set(&[("l", "40 \u{b7} 15 \u{b7} 15")]);
    window.click("format:view:2");
    window.is_set(&[
        ("tm", "Matchups"),
        ("tq", "The field"),
        ("tm", "\u{2605} Lantern Parade"),
        ("t", "3 of 8 plans written"),
        ("tm", "Siding guide \u{b7} PDF"),
        ("l", "When you go first"),
        ("tm", tin),
        ("tq", "30% of the field"),
        ("t", "4 out \u{b7} 4 in"),
        ("tq", "Not sided yet"),
        ("t", "Start"),
    ]);
    // Another web in the list is only by the way.
    window.click("format:new");
    window.settled();
    window.is_set(&[("t", "Winter Regional"), ("lq", "5"), ("tm", "New web")]);
}

#[test]
fn a_tile_with_no_face_keeps_the_room_of_one() {
    let mut window = format();
    let web = window.web().id;
    webs::file(&mut window.hands.app, Some(&web), "Nothing.ydk", "#main\n");
    webs::file(&mut window.hands.app, Some(&web), "One.ydk", "#main\n900000003\n");
    window.settled();
    let named = |words: &str| {
        let all = window.hands.page.readings();
        all.into_iter().find(|r| r.value == words).unwrap_or_else(|| panic!("no {words}")).exact[1]
    };
    assert_eq!(named("Nothing").to_bits(), named("One").to_bits());
}

#[test]
fn siding_a_deck_of_another_web_opens_that_web_and_a_reason_alone_is_said() {
    let mut window = format();
    let (web, ids) = (window.web().id, window.ids());
    let tin = window.names()[3].clone();
    let against = format!("format:side:{}", ids[2]);
    window.click("format:view:2");
    window.click(&format!("format:own:{}", ids[3]));
    let words = |window: &Window, words: &str| window.said().iter().filter(|s| *s == words).count();
    assert_eq!((words(&window, "Start"), words(&window, "Open"), words(&window, "Not sided yet")), (4, 0, 8));
    // Only why, for the second turn: a start, though nothing is sided (B85).
    window.click(&against);
    window.settled();
    window.click("siding:why:1");
    window.typed("Slow hands");
    window.key("enter");
    window.typed("only.");
    window.key("escape");
    window.click("siding:back");
    window.settled();
    // The page begins again on the first of the person's, as Kotlin's does.
    window.click(&format!("format:own:{}", ids[3]));
    assert_eq!((words(&window, "Start"), words(&window, "Open"), words(&window, "Not sided yet")), (3, 1, 7));
    says(&window, "0 out \u{b7} 0 in \u{b7} \u{201c}Slow hands\u{201d}");
    // Another web open, and a deck of the first sided: the page is back on the first.
    window.click("format:new");
    window.settled();
    assert_ne!(window.web().id, web);
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[3], None));
    window.settled();
    says(&window, &tin);
    window.go(PageId::Format);
    assert_eq!(window.web().id, web);
}

#[test]
fn a_web_with_one_deck_has_nobody_to_side_against() {
    let mut window = format();
    window.click("format:new");
    window.settled();
    let web = window.web().id;
    webs::file(&mut window.hands.app, Some(&web), "One.ydk", "#main\n900000003\n");
    window.settled();
    let id = window.ids()[0].clone();
    window.click(&format!("format:mine:{id}"));
    window.click("format:view:2");
    window.is_set(&[("tq", "There is nobody else in this web to side against yet.")]);
    assert!(!window.says("When you go first"));
}

#[test]
fn a_web_s_decks_are_left_out_of_the_decks_page_until_they_are_copied_out() {
    let mut window = format();
    window.keep("mine", "River Clock", &[0, 0, 1], None);
    window.go(PageId::Decks);
    says(&window, "River Clock");
    assert!(NAMES.iter().all(|name| !window.mentions(name)), "{:?}", window.said());
    window.go(PageId::Format);
    window.right_click(&tile(&window, 1));
    choose(&mut window, "tile", "copy");
    window.go(PageId::Decks);
    let shown = window.said().iter().filter(|said| *said == NAMES[1]).count();
    assert_eq!(shown, 1, "the copy, and never the web's own");
    // One taken into the web is a copy: the library keeps its own.
    window.go(PageId::Format);
    window.click("format:library");
    choose(&mut window, "weblibrary", "mine");
    window.go(PageId::Decks);
    assert_eq!(window.said().iter().filter(|said| *said == "River Clock").count(), 1);
}

/// The rows of the menu open that stand apart from the one before.
fn apart(window: &Window) -> Vec<String> {
    let rows = window.hands.app.menu.iter().flat_map(|menu| &menu.rows);
    rows.filter(|row| row.entry.separator_before).map(|row| row.entry.label.clone()).collect()
}

#[test]
fn the_rows_that_stand_apart_and_the_words_that_open_something() {
    let mut window = format();
    window.right_click(&tile(&window, 1));
    assert_eq!(apart(&window), ["Earlier in the web", "Copy to my library", "Remove from the web"]);
    window.key("escape");
    window.keep("own", "One of mine", &[0], None);
    window.keep("two", "Another of mine", &[1], None);
    window.click("format:library");
    let rows = window.menu();
    assert_eq!(apart(&window), [rows[1].split(" | ").next().expect("a name")], "the decks from the line over them");
    window.key("escape");
    // Each word's tail is drawn and never read, so what it takes is seen in where the next stands.
    let kit = &window.hands.kit;
    let across = |words: &str, role| kit.width_of(words, role) as f32;
    let ellipsis = across("\u{2026}", neue_kit::kit::Role::Text);
    let at = |name: &str| window.hands.page.press_at(name).expect("there");
    let import = at("format:import");
    let expected = across("Import deck", neue_kit::kit::Role::Text) + ellipsis + 16.0;
    assert!((import[2] - import[0] - expected).abs() <= 2.0, "{import:?} for {expected}");
}

#[test]
fn a_tile_pointed_at_asks_for_a_frame_and_the_same_one_again_does_not() {
    let mut window = format();
    let at = window.at(&tile(&window, 1));
    assert!(window.hands.dispatch(Input::Moved(at.0, at.1)).redraw);
    window.hands.lay_out();
    assert!(!window.hands.dispatch(Input::Moved(at.0 + 1.0, at.1)).redraw);
}

#[test]
fn on_a_phone_the_page_says_its_web_over_itself_and_the_web_s_tag_is_the_chosen_one() {
    let mut window = Window::phone(PageId::Format);
    window.is_set(&[("tq", "Winter Regional \u{b7} 5 decks \u{b7} 2 yours"), ("tm", "Winter Regional")]);
    window.tap("format:import");
    assert_eq!(apart(&window), ["Scan a QR code"]);
}

/// Ai's notes on a deck that joins a web are among the web's own from then on, where it reads them, whoever put the deck there
/// (`onJoined`, B353); with Ai off nothing of it is touched.
#[test]
fn a_deck_put_in_a_web_takes_ai_s_notes_on_it_along() {
    for on in [true, false] {
        let mut window = format();
        window.hands.app.update_settings(|s| s.ai.enabled = on);
        let root = window.hands.app.folder.clone().expect("a folder");
        library::save_builder(&mut window.hands.app).expect("kept");
        let deck = window.hands.app.builder.deck_id.clone().expect("a deck");
        root.create_dir("ai/decks").expect("made");
        let notes = ai_memory::path(MemoryKind::Deck, Some(&deck));
        root.write(&format!("ai/{notes}"), b"# Deck\n\n- Keep the lamp for the second turn.\n").expect("written");
        let web = window.web().id.clone();
        window.hands.app.with(|webs: &mut Webs, app| {
            webs.reread(app);
            webs.add_from_library(app, &web, &deck).expect("added")
        });
        let theirs = root.read(&format!("ai/{}", ai_memory::path(MemoryKind::Web, Some(&web)))).unwrap_or_default();
        let theirs = String::from_utf8(theirs).expect("text");
        assert_eq!(theirs.contains("Keep the lamp for the second turn."), on, "{theirs}");
    }
}

/// The menu offered the thirty changed last and said nothing of the rest (B317).
#[test]
fn every_deck_of_a_large_library_can_be_brought_into_a_web() {
    let mut window = format();
    for i in 0..45 {
        window.keep(&format!("deck{i}"), &format!("Made-up deck {i}"), &[0, 1, 2], None);
    }
    window.click("format:library");
    let offered = window.menu().iter().filter(|row| row.contains("Made-up deck")).count();
    assert_eq!(offered, 45);
}

/// The list ran past the window's foot, and the webs there could not be opened (B82).
#[test]
fn every_web_of_a_long_list_can_be_opened() {
    let mut window = Window::desk(PageId::Format);
    let made: Vec<String> = window
        .hands
        .app
        .with(|webs: &mut Webs, app| (0..40).map(|i| webs.create(app, &format!("Made-up web {i}"))).collect());
    window.settled();
    let list = window.hands.app.held::<Webs>().expect("them").library().webs.last().expect("one").id.clone();
    assert!(made.contains(&list));
    // The one made last is open: another is, so that the click is what opens it.
    let first = window.hands.app.held::<Webs>().expect("them").library().webs[0].id.clone();
    window.click(&format!("format:web:{first}"));
    assert_ne!(window.web().id, list);
    window.hands.app.scrolls.insert("scroll:format:webs".to_string(), 100_000.0);
    window.hands.lay_out();
    let row = format!("format:web:{list}");
    let r = window.hands.page.press_at(&row).expect("its row");
    assert!(r[3] - r[1] > 30.0 && r[3] <= window.hands.size.1 as f32, "in sight: {r:?}");
    window.click(&row);
    assert_eq!(window.web().id, list);
}

/// A pixel lost in the rounding of a line's height is one the box cannot be scrolled by: it was asked for again and again, and the page
/// laid out anew each time.
#[test]
fn a_page_with_a_note_being_written_comes_to_rest() {
    let mut window = Window::over(Form::Desk, (1280, 720), 1.25, PageId::Format);
    window.hands.app.font_scale = 1.45;
    window.settled();
    window.click("format:notes");
    for lines in 0..6 {
        window.settled();
        let drawn = Drawn { placed: &window.hands.page, size: window.hands.size, density: 1.25 };
        assert!(!window.hands.shell.settle(&mut window.hands.app, &drawn), "{lines} lines on");
        window.key("enter");
    }
}
