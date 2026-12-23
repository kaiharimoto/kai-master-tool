//! The person's decks from the builder's own bar (`docs/improve/your-decks.md`). It is not Kotlin's, so nothing here is held
//! to it.

mod common;

use common::hands::Hands;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_kit::layout::Property;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::imports;
use neue_pages::library::{self, Library};
use neue_pages::shell::PageId;
use neue_pages::webs::{self, Webs};
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use tempfile::TempDir;

const NOW: i64 = 1_790_000_000_000;
const HOUR: i64 = 3_600_000;
const DECKS: &str = "action:decks";

/// The builder in a window over `count` decks, `d0` on it and changed last, each an hour older than the one before.
struct Desk {
    hands: Hands,
    _dir: TempDir,
}

impl Desk {
    fn new(width: i32, count: i64) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let db = neue_store::open(&root).expect("the database");
        let mut hands = Hands::new(Form::Desk, width, 900, 1.0);
        let card = hands.app.builder.cards.cards()[0].id;
        for i in 0..count {
            let entry = DeckEntry {
                id: format!("d{i}"),
                name: format!("Made-up {i}"),
                deck: Deck { main: vec![card], ..Deck::default() },
                created_at: 1,
                updated_at: NOW - i * HOUR,
                notes: String::new(),
            };
            decks::put(&db, &StoredDeck { entry, extended: None }).expect("a deck kept");
        }
        hands.app.library = Some(db);
        hands.app.folder = Some(root);
        webs::start(&mut hands.app);
        hands.app.with(|library: &mut Library, _| library.clock = || NOW);
        library::load(&mut hands.app, "d0");
        hands.app.builder.dirty = false;
        hands.lay_out();
        Desk { hands, _dir: dir }
    }

    fn at(&self, name: &str) -> Option<[f32; 4]> {
        self.hands.page.press_at(name)
    }

    fn click(&mut self, name: &str) {
        let at = self.at(name).unwrap_or_else(|| panic!("{name} is not there"));
        let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
        self.hands.dispatch(Input::Moved(x, y));
        self.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.hands.dispatch(Input::Released(x, y, Button::Primary));
        self.hands.lay_out();
    }

    /// The menu's rows: their words, what stands on their right, and whether they are the one in force.
    fn menu(&self) -> Vec<(String, String, bool)> {
        let rows = self.hands.app.menu.as_ref().map(|menu| menu.rows.as_slice()).unwrap_or_default();
        rows.iter().map(|r| (r.entry.label.clone(), r.entry.hint.clone().unwrap_or_default(), r.entry.chosen)).collect()
    }

    fn words(&self) -> Vec<String> {
        self.menu().into_iter().map(|row| row.0).collect()
    }

    fn on(&self) -> Option<&str> {
        self.hands.app.builder.deck_id.as_deref()
    }

    /// A card more in the deck on the builder, that nothing has saved yet.
    fn edit(&mut self) {
        let builder = &mut self.hands.app.builder;
        let card = builder.cards.cards()[1].id;
        builder.deck.main.push(card);
        builder.dirty = true;
        self.hands.lay_out();
    }

    fn kept(&self) -> Vec<StoredDeck> {
        decks::all(self.hands.app.library.as_ref().expect("a library")).expect("the decks")
    }

    fn cards_of(&self, id: &str) -> usize {
        self.kept().iter().find(|d| d.entry.id == id).map_or(0, |d| d.entry.deck.main.len())
    }

    fn auto_save(&mut self, on: bool) {
        self.hands.app.update_settings(|s| s.auto_save_on = on);
        self.hands.lay_out();
    }

    /// Where the deck's name starts, in pixels.
    fn name_starts(&self) -> f32 {
        let name = &self.hands.app.builder.name;
        let found = self.hands.page.readings();
        let at = found.iter().find(|s| s.property == Property::EditableText && &s.value == name);
        at.expect("the deck's name").exact[0]
    }
}

#[test]
fn another_deck_is_two_presses_away_and_the_page_never_turns() {
    let mut desk = Desk::new(1600, 3);
    desk.click(DECKS);
    assert_eq!(desk.hands.shell.page(), PageId::Builder);
    desk.click("menu:decks:deck-d2");
    assert_eq!((desk.on(), desk.hands.shell.page()), (Some("d2"), PageId::Builder));
    assert!(desk.hands.app.menu.is_none());
    assert!(!desk.hands.app.builder.dirty && !desk.hands.app.builder.history.can_undo());
}

#[test]
fn the_menu_has_the_last_eight_changed_then_a_new_one_then_all_of_them() {
    let mut desk = Desk::new(1600, 11);
    library::load(&mut desk.hands.app, "d3");
    desk.hands.lay_out();
    desk.click(DECKS);
    let rows = desk.menu();
    assert_eq!(rows.len(), 10);
    for (i, (name, age, on)) in rows.iter().take(8).enumerate() {
        let ago = if i == 0 { "just now".to_string() } else { format!("{i}h ago") };
        assert_eq!((name.as_str(), age.as_str(), *on), (format!("Made-up {i}").as_str(), ago.as_str(), i == 3));
    }
    assert_eq!((rows[8].0.as_str(), rows[9].0.as_str()), ("New deck", "All 11 decks \u{2192}"));
    assert!(!rows[8].1.is_empty() && !rows[9].1.is_empty(), "each says its key");
    desk.click("menu:decks:all");
    assert_eq!(desk.hands.shell.page(), PageId::Decks);
    // As many as it has room for is not more than it shows.
    let mut desk = Desk::new(1600, 8);
    desk.click(DECKS);
    assert_eq!(desk.words().last().map(String::as_str), Some("All decks \u{2192}"));
}

#[test]
fn with_no_deck_kept_it_still_begins_one_and_goes_to_their_page() {
    let mut desk = Desk::new(1600, 0);
    desk.click(DECKS);
    assert_eq!(desk.words(), ["New deck", "All decks \u{2192}"]);
    let first = &desk.hands.app.menu.as_ref().expect("open").rows[0];
    assert!(!first.entry.separator_before, "nothing before it to stand apart from");
}

#[test]
fn a_web_s_decks_are_left_to_their_own_switch() {
    let mut desk = Desk::new(1600, 3);
    desk.hands.app.with(|webs: &mut Webs, app| {
        let web = webs.create(app, "Spring");
        webs.add_from_library(app, &web, "d1").expect("a copy in the web");
    });
    assert_eq!(desk.kept().len(), 4);
    desk.click(DECKS);
    assert_eq!(desk.words(), ["Made-up 0", "Made-up 1", "Made-up 2", "New deck", "All decks \u{2192}"]);
}

#[test]
fn the_menu_reads_the_decks_as_they_are_when_it_opens() {
    let mut desk = Desk::new(1600, 3);
    desk.click(DECKS);
    desk.click(DECKS);
    // Saved again under the same id: nothing the library looks at to know it is old has moved.
    let mut second = desk.kept().into_iter().find(|d| d.entry.id == "d1").expect("kept");
    second.entry.name = "Renamed".into();
    decks::put(desk.hands.app.library.as_ref().expect("a library"), &second).expect("kept");
    desk.click(DECKS);
    assert!(desk.words().contains(&"Renamed".to_string()), "{:?}", desk.words());
}

#[test]
fn an_edit_auto_save_has_not_come_to_is_kept_before_another_deck_opens() {
    let mut desk = Desk::new(1600, 3);
    assert!(desk.hands.app.builder.prefs.auto_save);
    desk.edit();
    desk.click(DECKS);
    desk.click("menu:decks:deck-d1");
    assert_eq!((desk.on(), desk.cards_of("d0")), (Some("d1"), 2));
    // The same before a new deck, and for one that was never saved at all.
    desk.edit();
    desk.click(DECKS);
    desk.click("menu:decks:new");
    assert_eq!((desk.on(), desk.cards_of("d1")), (None, 2));
    desk.edit();
    desk.click(DECKS);
    desk.click("menu:decks:deck-d0");
    assert_eq!((desk.on(), desk.kept().len()), (Some("d0"), 4));
}

#[test]
fn with_auto_save_off_it_asks_what_the_decks_page_asks() {
    let mut desk = Desk::new(1600, 3);
    desk.auto_save(false);
    desk.edit();
    desk.click(DECKS);
    desk.click("menu:decks:deck-d1");
    assert_eq!((desk.on(), desk.cards_of("d0")), (Some("d1"), 2), "one saved before is saved");
    desk.click(DECKS);
    desk.click("menu:decks:new");
    desk.edit();
    desk.click(DECKS);
    desk.click("menu:decks:deck-d2");
    assert!(desk.hands.app.dialog_open() && desk.on().is_none(), "one never saved is asked about");
    desk.click("unsaved:discard");
    assert_eq!((desk.on(), desk.kept().len()), (Some("d2"), 3));
}

/// The critic's: a new deck begun between the edit and the deck opened next. The empty one has nothing to ask about, and the edit
/// was gone with no way back.
#[test]
fn an_edit_is_not_lost_through_a_new_deck() {
    for auto in [true, false] {
        let mut desk = Desk::new(1600, 3);
        desk.auto_save(auto);
        desk.edit();
        for row in ["new", "deck-d1"] {
            desk.click(DECKS);
            desk.click(&format!("menu:decks:{row}"));
        }
        assert_eq!((desk.on(), desk.cards_of("d0")), (Some("d1"), 2), "Auto save {auto}");
    }
}

/// While the library cannot be written the deck stays on the builder with its edit, whatever was to take its place.
#[test]
fn a_deck_that_cannot_be_saved_stays_where_it_is() {
    for auto in [true, false] {
        for row in ["new", "deck-d1"] {
            let mut desk = Desk::new(1600, 3);
            desk.auto_save(auto);
            desk.edit();
            let library = desk.hands.app.library.as_ref().expect("a library");
            library.execute_batch("PRAGMA query_only = ON").expect("read alone");
            desk.click(DECKS);
            desk.click(&format!("menu:decks:{row}"));
            assert_eq!((desk.on(), desk.hands.app.builder.deck.main.len()), (Some("d0"), 2), "{auto}, {row}");
            assert!(desk.hands.app.builder.dirty);
        }
    }
}

/// A deck read from a file, from the clipboard or off a code takes the builder's deck's place as well.
#[test]
fn an_edit_is_kept_before_a_deck_read_from_elsewhere() {
    type Reads = fn(&mut neue_pages::shell::App, &str) -> String;
    let ways: [Reads; 3] = [|app, text| imports::document(app, "Kites.ydk", text), imports::pasted, imports::scanned];
    for read in ways {
        for auto in [true, false] {
            for written in [true, false] {
                let mut desk = Desk::new(1600, 3);
                desk.auto_save(auto);
                desk.edit();
                let card = desk.hands.app.builder.cards.cards()[2].id.0;
                let text = format!("#main\n{card}\n{card}\n{card}\n#extra\n!side\n");
                if !written {
                    let library = desk.hands.app.library.as_ref().expect("a library");
                    library.execute_batch("PRAGMA query_only = ON").expect("read alone");
                }
                let said = read(&mut desk.hands.app, &text);
                let now = (desk.on(), desk.hands.app.builder.deck.main.len());
                if written {
                    assert_eq!((now, desk.cards_of("d0")), ((None, 3), 2), "Auto save {auto}: {said}");
                } else {
                    assert_eq!(now, (Some("d0"), 2), "Auto save {auto}: {said}");
                }
            }
        }
    }
}

/// With Auto save off, one never saved is asked about before a new deck too, and either answer begins it.
#[test]
fn a_deck_never_saved_is_asked_about_before_a_new_one() {
    for (answer, kept) in [("unsaved:discard", 3), ("unsaved:save", 4)] {
        let mut desk = Desk::new(1600, 3);
        desk.auto_save(false);
        desk.click(DECKS);
        desk.click("menu:decks:new");
        desk.edit();
        desk.click(DECKS);
        desk.click("menu:decks:new");
        assert!(desk.hands.app.dialog_open() && desk.hands.app.builder.deck.main.len() == 1);
        desk.click(answer);
        assert_eq!((desk.on(), desk.hands.app.builder.deck.main.len(), desk.kept().len()), (None, 0, kept));
    }
}

/// The deck already on the builder is no other deck: a press on it, here or on the Decks page, loses nothing not saved yet.
#[test]
fn a_press_on_the_deck_that_is_open_keeps_what_was_changed() {
    for auto in [true, false] {
        for from_page in [false, true] {
            let mut desk = Desk::new(1600, 3);
            desk.auto_save(auto);
            desk.edit();
            if from_page {
                desk.hands.app.go(PageId::Decks, None);
                desk.hands.dispatch(Input::Tick);
                desk.hands.lay_out();
                desk.click("decks:row:d0");
            } else {
                desk.click(DECKS);
                desk.click("menu:decks:deck-d0");
            }
            assert_eq!((desk.on(), desk.hands.shell.page()), (Some("d0"), PageId::Builder));
            assert_eq!(desk.hands.app.builder.deck.main.len(), 2, "Auto save {auto}, from the page {from_page}");
        }
    }
}

/// The same edit, not come to by Auto save, kept on the way through the Decks page too.
#[test]
fn the_decks_page_keeps_it_too() {
    let mut desk = Desk::new(1600, 3);
    desk.edit();
    desk.hands.app.go(PageId::Decks, None);
    desk.hands.dispatch(Input::Tick);
    desk.hands.lay_out();
    desk.click("decks:row:d1");
    assert_eq!((desk.on(), desk.cards_of("d0")), (Some("d1"), 2));
}

#[test]
fn a_deck_gone_since_the_menu_opened_leaves_the_builder_as_it_was() {
    let mut desk = Desk::new(1600, 3);
    desk.click(DECKS);
    decks::delete(desk.hands.app.library.as_ref().expect("a library"), "d1").expect("deleted");
    desk.click("menu:decks:deck-d1");
    assert_eq!((desk.on(), desk.hands.app.builder.deck.main.len()), (Some("d0"), 1));
}

/// The bar at every width a window is likely to have: nothing runs into the deck's name, and Decks is in the bar or in More.
#[test]
fn it_stands_clear_of_the_name_at_every_width_and_is_in_more_where_the_bar_has_no_room() {
    let wide = |at: [f32; 4]| at[2] - at[0];
    let roomy = Desk::new(1920, 3);
    let whole = ["shell:place", DECKS].map(|name| wide(roomy.at(name).expect(name)).to_bits());
    for width in (700..=1920).step_by(20) {
        let mut desk = Desk::new(width, 3);
        let name = desk.name_starts();
        let place = desk.at("shell:place").expect("the title");
        if let Some(decks) = desk.at(DECKS) {
            assert!(width >= 900, "{width}");
            assert!(place[2] <= decks[0] && decks[2] <= name, "{width}: {place:?} {decks:?} {name}");
            assert_eq!([wide(place), wide(decks)].map(f32::to_bits), whole, "{width}: neither is cut");
        } else {
            assert!(width < 900, "{width}");
            assert!(place[2] <= name, "{width}");
            desk.click("action:more");
            assert_eq!(desk.words()[0], "Decks\u{2026}", "{width}");
            desk.click("menu:more:decks");
            desk.click("menu:decks:deck-d1");
            assert_eq!(desk.on(), Some("d1"), "{width}");
        }
    }
}

/// Where there is room for both, the name stands on the deck's own edge as it did (NEUE-UI §7).
#[test]
fn the_name_keeps_its_place_on_the_deck_s_edge() {
    for width in [1600, 1920] {
        let desk = Desk::new(width, 3);
        let frame = desk.hands.frame();
        assert!((desk.name_starts() - (frame.deck_left + frame.inset) as f32).abs() < 1.0, "{width}");
    }
}

#[test]
fn more_does_not_say_again_what_the_bar_has() {
    let mut desk = Desk::new(1000, 3);
    assert!(desk.at(DECKS).is_some());
    desk.click("action:more");
    assert!(!desk.words().iter().any(|words| words.starts_with("Decks")), "{:?}", desk.words());
}

#[test]
fn a_finger_opens_a_deck_from_it_and_a_phone_has_its_tab_instead() {
    let mut tablet = Hands::new(Form::Tablet, 1280, 800, 1.0);
    tablet.tap(tablet.page.press_at(DECKS).map(|at| (at[0] + 4.0, at[1] + 4.0)).expect("Decks"));
    assert_eq!(tablet.app.menu.as_ref().map(|menu| menu.name.as_str()), Some("decks"));
    let phone = Hands::new(Form::Phone { tall: true }, 412, 915, 1.0);
    assert!(phone.page.press_at(DECKS).is_none());
}
