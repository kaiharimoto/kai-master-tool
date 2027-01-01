//! The Decks page pressed as a window presses it, over a library of its own in a folder of its own: every action, menu row,
//! key and gesture it has does what Kotlin's does (`DecksPage.kt`, `VersionsDialog.kt`, `CardActions.kt`).

use neue_pages_common as common;

use common::hands::Hands;
use neue_core::json;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckSection};
use neue_kit::layout::Property;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::library::{self, Library};
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use tempfile::TempDir;

/// A moment, and the decks' own times before it.
const NOW: i64 = 1_790_000_000_000;
const HOUR: i64 = 3_600_000;

/// The page in a window over three decks: `a` changed last and with everything in it, `b` an hour before, `c` a month.
struct Shelf {
    hands: Hands,
    /// Kept while the test runs.
    _dir: TempDir,
}

/// Cards of the scene's own pool, by their place in it.
fn ids(hands: &Hands, at: &[usize]) -> Vec<CardId> {
    at.iter().map(|i| hands.app.builder.cards.cards()[*i].id).collect()
}

fn stored(id: &str, name: &str, deck: Deck, updated_at: i64) -> StoredDeck {
    let entry = neue_core::model::deck::DeckEntry {
        id: id.into(),
        name: name.into(),
        deck,
        created_at: 1,
        updated_at,
        notes: format!("notes of {id}"),
    };
    StoredDeck { entry, extended: None }
}

impl Shelf {
    fn new(form: Form, (width, height): (i32, i32), density: f32) -> Self {
        Self::with(form, (width, height), density, |hands| {
            let (a, b) = (ids(hands, &[0, 0, 0, 1, 1, 2]), ids(hands, &[3, 3, 4]));
            let (extra, side) = (ids(hands, &[5]), ids(hands, &[0]));
            let mut whole = stored("a", "Lantern Parade", Deck { main: a, extra, side }, NOW - 5 * 60_000);
            let payload = json::parse_strict(r#"{"notes":"kept"}"#).expect("a payload");
            whole.extended = payload.as_object().cloned();
            let plain = Deck { main: b, ..Deck::default() };
            let old = Deck { main: ids(hands, &[6]), ..Deck::default() };
            vec![
                whole,
                stored("b", "Marsh Choir", plain, NOW - HOUR),
                stored("c", "Tin Orchard", old, NOW - 30 * 24 * HOUR),
            ]
        })
    }

    fn with(form: Form, size: (i32, i32), density: f32, decks: impl FnOnce(&Hands) -> Vec<StoredDeck>) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let db = neue_store::open(&root).expect("the database");
        let mut hands = Hands::new(form, size.0, size.1, density);
        for deck in decks(&hands) {
            decks::put(&db, &deck).expect("a deck kept");
        }
        hands.app.library = Some(neue_store::shelf::Shelf::new(db));
        hands.app.folder = Some(root);
        hands.app.builder.dirty = false;
        neue_pages::webs::start(&mut hands.app);
        hands.app.with(|library: &mut Library, _| library.clock = || NOW);
        hands.app.go(PageId::Decks, None);
        hands.dispatch(Input::Tick);
        let mut shelf = Shelf { hands, _dir: dir };
        shelf.hands.lay_out();
        assert_eq!(shelf.hands.shell.page(), PageId::Decks);
        shelf
    }

    fn desk() -> Self {
        Self::new(Form::Desk, (1920, 1080), 1.0)
    }

    fn phone() -> Self {
        Self::new(Form::Phone { tall: true }, (720, 1560), 2.0)
    }

    /// The middle of what is called `name`.
    fn at(&self, name: &str) -> (f32, f32) {
        let r = self.hands.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name} to press"));
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
    }

    fn has(&self, name: &str) -> bool {
        self.hands.page.press_at(name).is_some()
    }

    fn point(&mut self, at: (f32, f32)) {
        self.hands.dispatch(Input::Moved(at.0, at.1));
    }

    /// Clicked with the mouse's button.
    fn click_at(&mut self, at: (f32, f32), button: Button) {
        self.point(at);
        self.hands.dispatch(Input::Pressed(at.0, at.1, button, false));
        self.hands.clock += 40;
        self.hands.dispatch(Input::Released(at.0, at.1, button));
    }

    fn click(&mut self, name: &str) {
        self.click_at(self.at(name), Button::Primary);
    }

    /// The mouse's button held from one place to another.
    fn click_drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.point(from);
        self.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
        self.point(to);
        self.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    }

    /// A row's own action, which the pointer brings out.
    fn act(&mut self, action: &str, deck: &str) {
        self.point(self.at(&format!("decks:row:{deck}")));
        self.click(&format!("decks:{action}:{deck}"));
    }

    fn said(&self) -> Vec<String> {
        let shows = |r: &neue_kit::layout::Reading| r.exact[0] < r.exact[2] && r.exact[1] < r.exact[3];
        self.hands.page.readings().into_iter().filter(shows).map(|r| r.value).collect()
    }

    fn says(&self, words: &str) -> bool {
        self.said().iter().any(|said| said == words)
    }

    /// The decks' names from the top.
    fn names(&self) -> Vec<String> {
        let names = ["Lantern Parade", "Lantern Parade copy", "Marsh Choir", "Tin Orchard"];
        self.said().into_iter().filter(|said| names.contains(&said.as_str())).collect()
    }

    fn kept(&self) -> Vec<StoredDeck> {
        decks::all(self.hands.app.library.as_deref().expect("a library")).expect("the decks")
    }

    fn deck(&self, id: &str) -> StoredDeck {
        self.kept().into_iter().find(|d| d.entry.id == id).unwrap_or_else(|| panic!("no deck {id}"))
    }

    fn menu(&self) -> Vec<String> {
        let rows = self.hands.app.menu.as_ref().map(|menu| menu.rows.iter().map(|row| row.entry.label.clone()));
        rows.map(Iterator::collect).unwrap_or_default()
    }

    /// The note or the builder's own word showing.
    fn noted(&self, words: &str) -> bool {
        self.said().iter().any(|said| said.contains(words))
    }

    fn typed(&mut self, words: &str) {
        self.hands.typed(words);
    }

    fn key(&mut self, key: &str) {
        self.hands.dispatch(Input::Key(key, false, false, false));
    }

    fn asked(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.hands.app.asked)
    }
}

const ROW_MENU: [&str; 8] = [
    "Open",
    "Player's guide",
    "Duplicate",
    "Versions\u{2026}",
    "Make default",
    "Choose covers\u{2026}",
    "Export\u{2026}",
    "Delete\u{2026}",
];

// ---- the builder's note ----------------------------------------------------------------------------------------------

#[test]
fn a_notes_undo_takes_back_the_edit_it_tells_of_and_no_later_one() {
    let mut shelf = Shelf::desk();
    library::load(&mut shelf.hands.app, "a");
    shelf.hands.app.go(PageId::Builder, None);
    let whole = shelf.hands.app.builder.deck.clone();
    let card = shelf.hands.app.builder.cards.by_id(whole.main[0]).expect("a card").clone();
    let removed = format!("Removed {}.", card.name);
    let take = |shelf: &mut Shelf| {
        assert!(shelf.hands.app.builder.remove_at(&card, DeckSection::Main, 0));
        shelf.hands.dispatch(Input::Tick);
        shelf.hands.lay_out();
        assert!(shelf.says(&removed) && shelf.has("shell:toast"), "{:?}", shelf.said());
    };
    take(&mut shelf);
    shelf.click("shell:toast");
    assert_eq!(shelf.hands.app.builder.deck, whole, "put back");
    assert!(!shelf.says(&removed), "and the note is gone");
    // An edit made since is not taken back in its place.
    take(&mut shelf);
    let other = shelf.hands.app.builder.cards.by_id(whole.main[5]).expect("a card").clone();
    assert!(shelf.hands.app.builder.add_card(&other, DeckSection::Side));
    let after = shelf.hands.app.builder.deck.clone();
    shelf.hands.app.builder.take_back();
    assert_eq!((&shelf.hands.app.builder.deck, shelf.hands.app.builder.said()), (&after, None));
    shelf.hands.app.builder.say("Only words.");
    shelf.hands.lay_out();
    assert!(shelf.says("Only words.") && !shelf.has("shell:toast"));
}

// ---- what is on it ---------------------------------------------------------------------------------------------------

#[test]
fn the_desk_lists_every_deck_the_last_changed_first_under_its_heads() {
    let shelf = Shelf::desk();
    assert_eq!(shelf.names(), ["Lantern Parade", "Marsh Choir", "Tin Orchard"]);
    for words in ["3 decks", "Deck", "Main \u{b7} Extra \u{b7} Side", "Tags", "Changed"] {
        assert!(shelf.says(words), "{words}: {:?}", shelf.said());
    }
    for words in ["6 \u{b7} 1 \u{b7} 1", "3 \u{b7} 0 \u{b7} 0", "5m ago", "1h ago", "2026-08-22"] {
        assert!(shelf.says(words), "{words}: {:?}", shelf.said());
    }
    // Every name starts on one line, past the room for three covers, and every column stands under its head.
    let left = |words: &str| {
        let all = shelf.hands.page.readings();
        all.into_iter().find(|r| r.property == Property::Text && r.value == words).expect("the words").bounds.x
    };
    assert_eq!([left("Lantern Parade"), left("Marsh Choir"), left("Tin Orchard")], [left("Deck"); 3]);
    assert_eq!(left("6 \u{b7} 1 \u{b7} 1"), left("Main \u{b7} Extra \u{b7} Side"));
}

#[test]
fn a_row_s_covers_are_those_chosen_and_still_in_the_deck_else_the_most_played() {
    let mut shelf = Shelf::desk();
    let cards = ids(&shelf.hands, &[0, 1, 5, 9]);
    let name = |shelf: &Shelf, id: CardId| shelf.hands.app.builder.cards.by_id(id).expect("a card").name.clone();
    let shown = |shelf: &Shelf| -> Vec<String> {
        let row = shelf.hands.page.press_at("decks:covers:a").expect("the covers");
        let all = shelf.hands.page.readings().into_iter();
        let inside = |r: &neue_kit::layout::Reading| {
            r.property == Property::ContentDescription && r.exact[1] >= row[1] && r.exact[3] <= row[3]
        };
        all.filter(inside).map(|r| r.value).collect()
    };
    assert_eq!(shown(&shelf), [name(&shelf, cards[0])], "three copies of it");
    let chosen = vec![cards[3].0, cards[2].0, cards[1].0];
    library::set_covers(&mut shelf.hands.app, "a", Some(chosen));
    shelf.hands.lay_out();
    assert_eq!(shown(&shelf), [name(&shelf, cards[2]), name(&shelf, cards[1])], "one is not in the deck");
}

/// On a phone lying down it stood under the page's foot, and nothing scrolled (B313).
#[test]
fn an_empty_library_s_new_deck_is_reached_on_a_phone_lying_down() {
    let mut shelf = Shelf::with(Form::Phone { tall: false }, (1280, 560), 2.0, |_| Vec::new());
    shelf.hands.app.scrolls.insert("scroll:decks".to_string(), 100_000.0);
    shelf.hands.lay_out();
    let seen = |r: &[f32; 4]| r[3] - r[1] > 24.0 && r[3] <= 560.0;
    let all = shelf.hands.page.presses().into_iter().filter(|(press, _)| press.name == "decks:new");
    let lowest = all.map(|(_, r)| r).max_by(|a, b| a[1].total_cmp(&b[1])).expect("New deck");
    assert!(seen(&lowest) && lowest[1] > 200.0, "{lowest:?}");
}

#[test]
fn an_empty_library_says_so_and_offers_a_new_deck() {
    let mut shelf = Shelf::with(Form::Desk, (1280, 800), 1.0, |_| Vec::new());
    assert!(shelf.says("0 decks") && shelf.says("Nothing yet."), "{:?}", shelf.said());
    shelf.click("decks:new");
    assert_eq!(shelf.hands.shell.page(), PageId::Builder);
    assert!(shelf.hands.app.builder.deck.is_empty());
}

#[test]
fn a_deck_on_the_builder_and_the_default_say_so() {
    let mut shelf = Shelf::desk();
    library::load(&mut shelf.hands.app, "b");
    shelf.hands.lay_out();
    assert!(shelf.says("On the builder"));
    shelf.act("default", "b");
    assert_eq!(shelf.hands.app.settings().default_deck_id.as_deref(), Some("b"));
    assert!(shelf.says("On the builder \u{b7} Default \u{b7} opens in the Builder"), "{:?}", shelf.said());
    assert!(shelf.says("Not default") && !shelf.says("Make default"));
    shelf.act("default", "b");
    assert_eq!(shelf.hands.app.settings().default_deck_id, None);
}

// ---- finding one -----------------------------------------------------------------------------------------------------

#[test]
fn typing_finds_decks_by_name_and_by_a_card_in_them_and_esc_gives_the_keys_back() {
    let mut shelf = Shelf::desk();
    assert_eq!(shelf.hands.shell.field(&shelf.hands.app), None, "no field has the keys as it opens");
    shelf.typed("marsh");
    assert_eq!(shelf.names().len(), 3, "typed at nothing");
    shelf.click("decks:find");
    assert_eq!(shelf.hands.shell.field(&shelf.hands.app), Some(""));
    shelf.typed("MARSH");
    assert_eq!(shelf.names(), ["Marsh Choir"]);
    for _ in 0..5 {
        shelf.key("backspace");
    }
    assert_eq!(shelf.names().len(), 3);
    // By a card in it, which the row then names.
    let card = shelf.hands.app.builder.cards.by_id(ids(&shelf.hands, &[6])[0]).expect("a card").name.clone();
    shelf.typed(&card);
    assert!(shelf.names().contains(&"Tin Orchard".to_string()));
    assert!(shelf.says(&format!("With {card}")), "{:?}", shelf.said());
    shelf.hands.dispatch(Input::Query("no deck has this"));
    assert!(shelf.names().is_empty() && shelf.says("No matches."));
    shelf.key("escape");
    assert_eq!(shelf.hands.shell.field(&shelf.hands.app), None, "Esc lets go of the field");
    assert_eq!(shelf.hands.shell.page(), PageId::Decks, "and of nothing else");
}

#[test]
fn a_press_elsewhere_lets_go_of_the_field_and_what_was_found_stays() {
    let mut shelf = Shelf::desk();
    shelf.click("decks:find");
    shelf.typed("tin");
    shelf.click_at((960.0, 1000.0), Button::Primary);
    assert_eq!(shelf.hands.shell.field(&shelf.hands.app), None);
    assert_eq!(shelf.names(), ["Tin Orchard"]);
    // Another page and back, and every deck is there again, as on Kotlin's page.
    shelf.hands.app.go(PageId::Prep, None);
    shelf.hands.dispatch(Input::Tick);
    shelf.hands.app.go(PageId::Decks, None);
    shelf.hands.dispatch(Input::Tick);
    assert_eq!(shelf.names().len(), 3);
}

/// Left while a tag was kept to, far down the list and with the field typed in, it is come to again as it was first opened.
#[test]
fn come_to_again_every_deck_is_there_from_the_first() {
    let mut shelf = Shelf::with(Form::Desk, (1280, 600), 1.0, |hands| {
        let main = ids(hands, &[0]);
        let deck =
            |i: i64| stored(&format!("d{i}"), "Marsh Choir", Deck { main: main.clone(), ..Deck::default() }, NOW - i);
        (0..40).map(deck).collect()
    });
    shelf.click("decks:strip:0");
    shelf.hands.app.scrolls.insert("scroll:decks".into(), 900.0);
    shelf.hands.lay_out();
    assert!(!shelf.has("decks:row:d0"), "the first is out of sight");
    shelf.click("decks:find");
    for page in [PageId::Prep, PageId::Decks] {
        shelf.hands.app.go(page, None);
        shelf.hands.dispatch(Input::Tick);
        shelf.hands.lay_out();
    }
    assert!(shelf.hands.app.held::<Library>().expect("the library").tag.is_none(), "the tag is let go");
    assert_eq!(shelf.hands.page.scroll("scroll:decks").expect("the list").0, 0);
    assert_eq!(shelf.hands.shell.field(&shelf.hands.app), None, "and nothing typed is the field's");
}

/// What was found scrolls clear of the soft keyboard, or its last could not be read.
#[test]
fn the_last_deck_found_is_seen_over_the_keyboard() {
    for (tall, size, keyboard) in [(true, (720, 1560), 600), (false, (1560, 720), 300)] {
        let mut shelf = Shelf::with(Form::Phone { tall }, size, 2.0, |hands| {
            let main = ids(hands, &[0]);
            let deck = |i: i64| {
                stored(&format!("d{i}"), "Marsh Choir", Deck { main: main.clone(), ..Deck::default() }, NOW - i)
            };
            (0..40).map(deck).collect()
        });
        let last = |shelf: &mut Shelf| {
            shelf.hands.app.scrolls.insert("scroll:decks".into(), 100_000.0);
            shelf.hands.lay_out();
            shelf.hands.page.press_at("decks:row:d39").expect("the last")
        };
        let whole = last(&mut shelf);
        shelf.hands.app.ime = keyboard;
        let now = last(&mut shelf);
        assert_eq!(now.map(f32::to_bits), whole.map(f32::to_bits), "a keyboard that is not this page's moves nothing");
        shelf.hands.app.ime = 0;
        shelf.hands.app.scrolls.insert("scroll:decks".into(), 0.0);
        shelf.hands.lay_out();
        shelf.hands.tap(shelf.at("decks:find"));
        shelf.hands.app.ime = keyboard;
        // Its coming shows the field first.
        shelf.hands.dispatch(Input::Tick);
        shelf.hands.lay_out();
        let [_, top, _, foot] = last(&mut shelf);
        assert!(foot <= (size.1 - keyboard) as f32 && top > 0.0 && foot > top, "{top} to {foot}, {tall}");
    }
}

/// On a phone lying down the field scrolls with the decks, under the page's own head, and it lay behind the keyboard it asks for.
#[test]
fn the_field_decks_are_found_by_stands_over_the_keyboard_of_a_phone_lying_down() {
    for (size, density, keyboard) in [((2400, 1080), 2.625, 560), ((2400, 1080), 2.625, 700), ((1480, 720), 2.0, 400)] {
        let mut shelf = Shelf::with(Form::Phone { tall: false }, size, density, |hands| {
            let main = ids(hands, &[0]);
            let deck = |i: i64| {
                stored(&format!("d{i}"), "Marsh Choir", Deck { main: main.clone(), ..Deck::default() }, NOW - i)
            };
            (0..40).map(deck).collect()
        });
        let field = |shelf: &Shelf| shelf.hands.page.press_at("decks:find").expect("the field");
        shelf.hands.tap(shelf.at("decks:find"));
        let before = field(&shelf);
        shelf.hands.app.ime = keyboard;
        for _ in 0..3 {
            shelf.hands.dispatch(Input::Tick);
            shelf.hands.lay_out();
        }
        let now = field(&shelf);
        assert!(before[3] > (size.1 - keyboard) as f32, "it would be behind it: {before:?}");
        assert!(
            now[3] <= (size.1 - keyboard) as f32 && now[3] - now[1] >= before[3] - before[1],
            "{before:?}, {now:?}"
        );
    }
}

/// A library whose second and third decks lean on Spells, as the pool has them.
fn tagged() -> Shelf {
    Shelf::with(Form::Desk, (1920, 1080), 1.0, |hands| {
        let cards = hands.app.builder.cards.cards();
        let of = |word: &str| cards.iter().find(|c| c.type_name.contains(word)).expect("one of the kind").id;
        let (monster, spell) = (of("Monster"), of("Spell"));
        let deck = |id| Deck { main: vec![id; 5], ..Deck::default() };
        vec![
            stored("a", "Lantern Parade", deck(monster), NOW),
            stored("b", "Marsh Choir", deck(spell), NOW - 1),
            stored("c", "Tin Orchard", deck(spell), NOW - 2),
        ]
    })
}

#[test]
fn a_tag_over_the_list_keeps_to_its_decks_until_it_is_pressed_again() {
    let mut shelf = tagged();
    let all: Vec<(String, usize)> = shelf.hands.app.held::<Library>().expect("the library").all_tags().to_vec();
    assert_eq!(all, [("Spell-heavy".to_string(), 2), ("Monster-heavy".to_string(), 1)], "the most used first");
    shelf.click("decks:strip:0");
    assert_eq!(shelf.names(), ["Marsh Choir", "Tin Orchard"]);
    shelf.click("decks:strip:1");
    assert_eq!(shelf.names(), ["Lantern Parade"], "another in its place");
    shelf.click("decks:strip:1");
    assert_eq!(shelf.names().len(), 3, "the same again lets go");
    shelf.click("decks:strip:0");
    shelf.click("decks:all");
    assert_eq!(shelf.names().len(), 3);
    // Each says what a press on it would do.
    shelf.click("decks:strip:0");
    let does = |shelf: &Shelf, name: &str| {
        let all = shelf.hands.page.presses();
        all.iter()
            .find(|(press, _)| press.name == name)
            .and_then(|(press, _)| press.caption.clone())
            .expect("a caption")
    };
    let words = ["decks:strip:0", "decks:strip:1", "decks:tag:0:b"].map(|name| does(&shelf, name));
    assert_eq!(words, ["Clear", "Filter", "Clear"]);
    shelf.click("decks:all");
    assert_eq!(does(&shelf, "decks:tag:0:b"), "Filter");
    // A deck's own tag does the same, and opens nothing.
    shelf.click("decks:tag:0:a");
    assert_eq!((shelf.names(), shelf.hands.shell.page()), (vec!["Lantern Parade".to_string()], PageId::Decks));
}

#[test]
fn a_deck_whose_cards_or_whose_pool_changed_is_tagged_anew() {
    let mut shelf = tagged();
    let tags = |shelf: &Shelf| -> Vec<Vec<String>> {
        let library = shelf.hands.app.held::<Library>().expect("the library");
        (0..3).map(|at| library.tags(at).to_vec()).collect()
    };
    assert_eq!(tags(&shelf), [["Monster-heavy"], ["Spell-heavy"], ["Spell-heavy"]]);
    let monster = shelf.deck("a").entry.deck;
    let changed = StoredDeck {
        entry: neue_core::model::deck::DeckEntry { deck: monster, ..shelf.deck("c").entry },
        extended: None,
    };
    decks::put(shelf.hands.app.library.as_deref().expect("a library"), &changed).expect("a deck kept");
    neue_pages::library::reread(&mut shelf.hands.app);
    assert_eq!(tags(&shelf), [["Monster-heavy"], ["Spell-heavy"], ["Monster-heavy"]]);
    // As many cards, every one of them a trap.
    let mut cards = shelf.hands.app.builder.cards.cards().to_vec();
    for card in &mut cards {
        card.type_name = "Trap Card".into();
    }
    shelf.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards));
    neue_pages::library::reread(&mut shelf.hands.app);
    assert_eq!(tags(&shelf), [["Trap-heavy"], ["Trap-heavy"], ["Trap-heavy"]]);
}

/// Three hundred decks, ten of them on the page: how high each stands is measured once, not at every key and turn of the wheel.
#[test]
fn a_long_library_is_measured_once() {
    let mut shelf = Shelf::with(Form::Desk, (1920, 1080), 1.0, |hands| {
        let main = ids(hands, &[0]);
        let deck = |n: i64| {
            stored(&format!("d{n}"), &format!("Deck {n}"), Deck { main: main.clone(), ..Deck::default() }, NOW - n)
        };
        (0..300).map(deck).collect()
    });
    let heights = |shelf: &Shelf| shelf.hands.app.held::<Library>().expect("the library").heights();
    let once = heights(&shelf);
    assert!((300..=600).contains(&once), "each of them: {once}");
    for _ in 0..3 {
        shelf.hands.lay_out();
    }
    assert_eq!(heights(&shelf), once);
    // However many searches find other cards to say, only so many are kept.
    let library = shelf.hands.app.held::<Library>().expect("the library");
    for n in 0..20_000 {
        assert_eq!(library.tall(format!("made up {n}"), || n), n);
    }
    assert!(library.heights() <= 8_192, "{}", library.heights());
}

// ---- opening one -----------------------------------------------------------------------------------------------------

#[test]
fn a_press_on_a_row_opens_its_deck_on_the_builder_saved_and_with_nothing_to_undo() {
    let mut shelf = Shelf::desk();
    shelf.hands.app.builder.new_deck();
    shelf.hands.app.builder.dirty = false;
    shelf.click("decks:row:b");
    let state = &shelf.hands.app.builder;
    assert_eq!(shelf.hands.shell.page(), PageId::Builder);
    assert_eq!((state.name.as_str(), state.deck_id.as_deref()), ("Marsh Choir", Some("b")));
    assert_eq!(state.deck.main, ids(&shelf.hands, &[3, 3, 4]));
    assert!(!state.dirty && !state.history.can_undo() && !state.history.can_redo());
}

#[test]
fn a_right_click_opens_no_deck_but_its_menu_where_the_pointer_is() {
    let mut shelf = Shelf::desk();
    let at = shelf.at("decks:row:b");
    shelf.click_at(at, Button::Secondary);
    assert_eq!(shelf.menu(), ROW_MENU);
    assert_eq!(shelf.hands.app.menu.as_ref().map(|m| m.at), Some(at));
    assert_eq!(shelf.hands.shell.page(), PageId::Decks);
    shelf.click("menu:deck:open");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("b"));
    // Over something that stands on the row it is the row's still.
    let mut shelf = Shelf::desk();
    let at = shelf.at("decks:covers:c");
    shelf.click_at(at, Button::Secondary);
    assert_eq!(shelf.menu(), ROW_MENU);
    shelf.click("menu:deck:open");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("c"));
}

#[test]
fn an_edited_deck_saved_before_is_saved_before_another_opens() {
    let mut shelf = Shelf::desk();
    shelf.hands.app.update_settings(|s| s.auto_save_on = false);
    library::load(&mut shelf.hands.app, "a");
    let more = ids(&shelf.hands, &[7])[0];
    shelf.hands.app.builder.deck.main.push(more);
    shelf.hands.app.builder.dirty = true;
    shelf.hands.lay_out();
    shelf.click("decks:row:b");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("b"));
    let saved = shelf.deck("a");
    assert_eq!(saved.entry.deck.main.last(), Some(&more));
    assert_eq!(saved.entry.notes, "notes of a", "its notes kept");
    assert!(saved.extended.is_some_and(|x| x.get("notes").is_some()), "and what the app does not own");
}

/// The page with a deck on the builder that was never saved.
fn unsaved() -> Shelf {
    let mut shelf = Shelf::desk();
    shelf.hands.app.update_settings(|s| s.auto_save_on = false);
    shelf.hands.app.builder.new_deck();
    let cards = ids(&shelf.hands, &[8, 8]);
    let state = &mut shelf.hands.app.builder;
    (state.deck.main, state.name, state.dirty) = (cards, "Fresh".to_string(), true);
    shelf.hands.lay_out();
    shelf.click("decks:row:b");
    shelf
}

#[test]
fn a_deck_never_saved_is_asked_about_before_another_takes_its_place() {
    let mut shelf = unsaved();
    assert!(shelf.says("Keep the unsaved deck?"), "{:?}", shelf.said());
    assert_eq!(shelf.hands.app.builder.name, "Fresh", "nothing done yet");
    shelf.key("escape");
    assert!(!shelf.hands.app.dialog_open() && shelf.hands.app.builder.name == "Fresh");
    shelf.click("decks:row:b");
    shelf.click("unsaved:discard");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("b"));
    assert_eq!(shelf.kept().len(), 3, "not kept");
    let mut shelf = unsaved();
    shelf.click("unsaved:save");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("b"));
    assert!(shelf.kept().iter().any(|d| d.entry.name == "Fresh" && d.entry.deck.main.len() == 2));
    // An empty one that was never saved is nothing to keep.
    let mut shelf = Shelf::desk();
    shelf.hands.app.update_settings(|s| s.auto_save_on = false);
    shelf.hands.app.builder.new_deck();
    shelf.hands.lay_out();
    shelf.click("decks:row:b");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("b"));
}

/// As Ai may save it while the question stands: from there on it is a deck to keep, "Discard it" or not.
#[test]
fn a_deck_saved_while_it_was_asked_about_is_not_let_go() {
    let mut shelf = unsaved();
    library::save_builder(&mut shelf.hands.app).expect("saved");
    let kept = shelf.hands.app.builder.deck_id.clone().expect("an id");
    let more = ids(&shelf.hands, &[7])[0];
    shelf.hands.app.builder.deck.main.push(more);
    shelf.hands.app.builder.dirty = true;
    shelf.click("unsaved:discard");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("b"));
    assert_eq!(shelf.deck(&kept).entry.deck.main.last(), Some(&more));
}

// ---- its actions -----------------------------------------------------------------------------------------------------

#[test]
fn a_row_s_actions_come_out_under_the_pointer_and_go_with_it() {
    let mut shelf = Shelf::desk();
    assert!(!shelf.has("decks:copy:a") && !shelf.has("decks:copy:b"));
    shelf.point(shelf.at("decks:row:b"));
    let all = ["open", "copy", "export", "default", "versions", "delete"];
    assert!(all.iter().all(|action| shelf.has(&format!("decks:{action}:b"))));
    assert!(!shelf.has("decks:copy:a"), "one row's at a time");
    shelf.point(shelf.at("decks:delete:b"));
    assert!(shelf.has("decks:copy:b"), "over an action the pointer is on the row still");
    shelf.hands.dispatch(Input::Left);
    assert!(!shelf.has("decks:copy:b"));
}

/// A pointer over the field, the tags or the heads is on no deck.
#[test]
fn no_row_s_actions_come_out_from_above_the_rows() {
    let mut shelf = Shelf::desk();
    let first = shelf.hands.page.press_at("decks:row:a").expect("the first row");
    for y in [shelf.at("decks:find").1, first[1] - 2.0] {
        shelf.point((first[0] + 400.0, y));
        assert!(!shelf.has("decks:copy:a"), "at {y}, and the row begins at {}", first[1]);
    }
    shelf.point((first[0] + 400.0, first[1] + 2.0));
    assert!(shelf.has("decks:copy:a") && !shelf.has("decks:copy:b"));
}

/// Deleted from another device while it was listed: a press on it opens nothing, and it is listed no more.
#[test]
fn a_deck_gone_since_the_list_was_read_leaves_it_when_it_is_pressed() {
    let mut shelf = Shelf::desk();
    let was = shelf.hands.app.builder.deck.clone();
    decks::delete(shelf.hands.app.library.as_deref().expect("a library"), "b").expect("deleted");
    shelf.click("decks:row:b");
    assert_eq!((shelf.hands.shell.page(), &shelf.hands.app.builder.deck), (PageId::Decks, &was));
    assert_eq!(shelf.names(), ["Lantern Parade", "Tin Orchard"]);
}

#[test]
fn a_row_s_actions_are_the_row_s_that_comes_under_a_still_pointer() {
    let mut shelf = Shelf::desk();
    shelf.point(shelf.at("decks:row:b"));
    let at = shelf.at("decks:copy:b").1;
    shelf.click("decks:copy:b");
    // The copy stands first, and every row went down by one.
    let kept = shelf.kept();
    let under: Vec<&str> =
        kept.iter().map(|d| d.entry.id.as_str()).filter(|id| shelf.has(&format!("decks:copy:{id}"))).collect();
    assert_eq!(under.len(), 1, "{under:?}");
    let [_, top, _, foot] = shelf.hands.page.press_at(&format!("decks:row:{}", under[0])).expect("the row");
    assert!(at >= top && at < foot, "{top} {at} {foot}");
}

#[test]
fn duplicate_copies_the_cards_the_payload_the_notes_and_the_covers() {
    let mut shelf = Shelf::desk();
    let cover = ids(&shelf.hands, &[1])[0].0;
    library::set_covers(&mut shelf.hands.app, "a", Some(vec![cover]));
    shelf.act("copy", "a");
    assert!(shelf.noted("Duplicated \u{201c}Lantern Parade\u{201d}"), "{:?}", shelf.said());
    // What went well goes by itself: only a failure stands.
    shelf.hands.wait(20_000);
    assert!(shelf.hands.app.notes.said().is_none());
    assert_eq!(shelf.names()[0], "Lantern Parade copy", "changed now, so first");
    let copy = shelf.kept().into_iter().find(|d| d.entry.name == "Lantern Parade copy").expect("the copy");
    let whole = shelf.deck("a");
    assert_ne!(copy.entry.id, "a");
    assert_eq!(
        (&copy.entry.deck, &copy.extended, &copy.entry.notes),
        (&whole.entry.deck, &whole.extended, &whole.entry.notes)
    );
    assert_eq!(library::covers(&shelf.hands.app, &copy.entry.id), [cover]);
    // It begins as its source's version.
    let root = shelf.hands.app.folder.as_ref().expect("a folder");
    let versions = library::versions(root, &copy.entry.id);
    let source = library::versions(root, "a");
    assert_eq!((versions.len(), source.len()), (1, 1));
    assert_eq!((versions[0].parent_deck.as_deref(), &versions[0].parent), (Some("a"), &Some(source[0].print.clone())));
}

/// The deck `a` on the builder, with another name and another card that nobody saved.
fn with_changes(shelf: &mut Shelf) -> Deck {
    let more = ids(&shelf.hands, &[7])[0];
    let app = &mut shelf.hands.app;
    library::load(app, "a");
    app.builder.prefs.auto_save = false;
    app.builder.name = "Lantern Night".into();
    app.builder.deck.main.push(more);
    app.builder.dirty = true;
    app.builder.deck.clone()
}

/// What is made of a deck that is open is made of it as a person sees it, and that is said (LATER 95).
#[test]
fn a_deck_with_changes_not_saved_is_duplicated_with_them_and_stays_as_it_was_saved() {
    let mut shelf = Shelf::desk();
    let was = shelf.deck("a");
    let stands = with_changes(&mut shelf);
    shelf.act("copy", "a");
    let said = "Duplicated \u{201c}Lantern Night\u{201d}, with the changes you have not saved yet";
    assert!(shelf.noted(said), "{:?}", shelf.said());
    let copy = shelf.kept().into_iter().find(|d| d.entry.name == "Lantern Night copy").expect("the copy");
    assert_eq!((&copy.entry.deck, &copy.entry.notes), (&stands, &was.entry.notes));
    assert!(copy.extended.is_some_and(|all| all.get("notes").is_some()), "what the deck carries goes with it");
    assert_eq!(shelf.deck("a"), was, "nothing of it is saved by this");
    assert!(shelf.hands.app.builder.dirty && shelf.hands.app.builder.deck == stands);
    // Its first version is of its own cards, after its source's.
    let root = shelf.hands.app.folder.as_ref().expect("a folder");
    let (own, source) = (library::versions(root, &copy.entry.id), library::versions(root, "a"));
    assert_eq!((own.len(), source.len()), (1, 1));
    assert_ne!(own[0].print, source[0].print);
    assert_eq!((own[0].parent_deck.as_deref(), &own[0].parent), (Some("a"), &Some(source[0].print.clone())));
    // Another deck's copy says nothing of it.
    shelf.act("copy", "b");
    assert!(!shelf.noted("not saved yet"), "{:?}", shelf.said());
}

#[test]
fn a_deck_with_changes_not_saved_is_exported_with_them_and_its_menu_says_so() {
    let mut shelf = Shelf::desk();
    let stands = with_changes(&mut shelf);
    let last = stands.main.last().expect("a card").0.to_string();
    shelf.act("export", "a");
    assert_eq!(shelf.menu()[0], "With the changes you have not saved yet");
    shelf.click("menu:export:ydkx");
    let asked = shelf.asked();
    let [Ask::Keep { name, text }] = asked.as_slice() else { panic!("{asked:?}") };
    assert!(
        name == "Lantern Night.ydkx" && text.contains(&last) && text.contains("\"notes\":\"kept\""),
        "{name}: {text}"
    );
    shelf.act("export", "b");
    assert_eq!(shelf.menu()[0], "YDK file", "another deck is as it was saved");
}

/// B1282: on a phone it said "from this computer".
#[test]
fn a_deck_is_deleted_from_what_it_is_on() {
    for (form, size, here) in [
        (Form::Desk, (1920, 1080), "computer"),
        (Form::Tablet, (1280, 800), "device"),
        (Form::Phone { tall: true }, (412, 915), "device"),
    ] {
        let mut shelf = Shelf::new(form, size, 1.0);
        if form.touch() {
            shelf.hands.tap(shelf.at("decks:more:a"));
            let delete = shelf.at("menu:deck:delete");
            shelf.hands.tap(delete);
        } else {
            shelf.act("delete", "a");
        }
        let asks = format!("\u{201c}Lantern Parade\u{201d} will be removed from this {here}. This cannot be undone.");
        assert!(shelf.says(&asks), "{form:?}: {:?}", shelf.said());
    }
}

/// B1293: on a phone it said "from this tablet".
#[test]
fn your_picture_of_a_card_is_deleted_from_what_it_is_on() {
    for (form, size, here) in [
        (Form::Desk, (1920, 1080), "computer"),
        (Form::Tablet, (1280, 800), "device"),
        (Form::Phone { tall: true }, (412, 915), "device"),
    ] {
        let mut shelf = Shelf::new(form, size, 1.0);
        let card = shelf.hands.app.builder.cards.cards()[0].clone();
        let kept = neue_pages::own_art::keep(&mut shelf.hands.app, card.id.0, &two_colours(30, 50), 1).expect("kept");
        neue_pages::own_art::choose(&mut shelf.hands.app, &card, kept);
        neue_pages::own_art::ask_remove(&mut shelf.hands.app, &card);
        shelf.hands.lay_out();
        let name = &card.name;
        let asks =
            format!("Your picture for \u{201c}{name}\u{201d} will be deleted from this {here}. This cannot be undone.");
        assert!(shelf.says(&asks), "{form:?}: {:?}", shelf.said());
    }
}

#[test]
fn deleting_asks_first_and_takes_everything_kept_for_the_deck() {
    let mut shelf = Shelf::desk();
    while library::sweep_versions(&mut shelf.hands.app) {}
    library::load(&mut shelf.hands.app, "a");
    library::set_covers(&mut shelf.hands.app, "a", Some(vec![1]));
    library::set_covers(&mut shelf.hands.app, "b", Some(vec![2]));
    shelf.hands.app.update_settings(|s| s.default_deck_id = Some("a".into()));
    shelf.hands.lay_out();
    let kept =
        |shelf: &Shelf, id: &str| library::versions(shelf.hands.app.folder.as_ref().expect("a folder"), id).len();
    assert_eq!((kept(&shelf, "a"), kept(&shelf, "b")), (1, 1));
    shelf.act("delete", "a");
    let asks = "\u{201c}Lantern Parade\u{201d} will be removed from this computer. This cannot be undone.";
    assert!(shelf.says(asks), "{:?}", shelf.said());
    shelf.click("confirm:cancel");
    assert_eq!(shelf.kept().len(), 3, "Cancel deletes nothing");
    // With sync on, the other devices delete it too, and it is said (B1036).
    // A service chosen and no place in it yet syncs nothing.
    shelf.hands.app.update_settings(|s| s.sync.service = "folder".into());
    shelf.act("delete", "a");
    assert!(shelf.says(asks), "{:?}", shelf.said());
    shelf.click("confirm:cancel");
    let place = tempfile::tempdir().expect("a folder");
    common::place::meets(&mut shelf.hands.app, "Desk", place.path());
    shelf.hands.lay_out();
    shelf.act("delete", "a");
    let asks = format!("{asks} Sync is on: it is deleted on your other devices too.");
    assert!(shelf.says(&asks), "{:?}", shelf.said());
    shelf.click("confirm:cancel");
    shelf.hands.app.update_settings(|s| s.sync.service = "off".into());
    shelf.act("delete", "a");
    shelf.click("confirm:do");
    assert_eq!(shelf.names(), ["Marsh Choir", "Tin Orchard"]);
    assert_eq!((kept(&shelf, "a"), kept(&shelf, "b")), (0, 1), "its versions, and nobody else's");
    assert_eq!(shelf.hands.app.settings().default_deck_id, None);
    assert!(library::covers(&shelf.hands.app, "a").is_empty());
    assert_eq!(library::covers(&shelf.hands.app, "b"), [2]);
    // It was on the builder, which opens the one changed last of those left.
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("b"));
}

#[test]
fn deleting_the_last_deck_leaves_a_new_one_and_deleting_another_leaves_the_builder_alone() {
    let mut shelf = Shelf::desk();
    library::load(&mut shelf.hands.app, "c");
    shelf.hands.lay_out();
    for id in ["b", "a"] {
        shelf.act("delete", id);
        shelf.click("confirm:do");
        assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("c"), "still on it");
    }
    shelf.act("delete", "c");
    shelf.click("confirm:do");
    assert!(shelf.hands.app.builder.deck_id.is_none() && shelf.hands.app.builder.deck.is_empty());
    assert!(shelf.says("Nothing yet."));
}

#[test]
fn export_writes_the_files_the_code_and_the_list_and_a_row_that_cannot_says_why() {
    let mut shelf = Shelf::desk();
    let labels = ["YDK file", "YDKX file, with groups", "YDKe code", "Text list", "QR code to scan"];
    shelf.act("export", "a");
    assert_eq!(shelf.menu(), labels);
    shelf.click("menu:export:ydk");
    let asked = shelf.asked();
    let [Ask::Keep { name, text }] = asked.as_slice() else { panic!("{asked:?}") };
    assert_eq!(name, "Lantern Parade.ydk");
    assert!(text.contains("#main") && !text.contains("ydkx-extended"), "{text}");
    shelf.act("export", "a");
    shelf.click("menu:export:ydkx");
    let asked = shelf.asked();
    let [Ask::Keep { name, text }] = asked.as_slice() else { panic!("{asked:?}") };
    assert!(name == "Lantern Parade.ydkx" && text.contains("\"notes\":\"kept\""), "{text}");
    shelf.act("export", "b");
    shelf.click("menu:export:ydke");
    let asked = shelf.asked();
    let [Ask::Copy { text, said }] = asked.as_slice() else { panic!("{asked:?}") };
    assert!(text.starts_with("ydke://") && said == "YDKe code copied");
    let back = neue_core::ydk::deck_exports::ydke_decode(text).expect("a code");
    assert_eq!(back.main, ids(&shelf.hands, &[3, 3, 4]));
    shelf.act("export", "b");
    shelf.click("menu:export:text");
    let asked = shelf.asked();
    let [Ask::Copy { text, said }] = asked.as_slice() else { panic!("{asked:?}") };
    let card = &shelf.hands.app.builder.cards.by_id(ids(&shelf.hands, &[3])[0]).expect("a card").name;
    assert!(text.contains(card.as_str()) && said == "Decklist copied as text", "{text}");
    // A deck of nothing has no code to scan.
    let mut shelf = Shelf::with(Form::Desk, (1920, 1080), 1.0, |_| vec![stored("e", " ", Deck::default(), NOW)]);
    shelf.act("export", "e");
    let rows = &shelf.hands.app.menu.as_ref().expect("the menu").rows;
    assert_eq!(rows[4].reason.as_deref(), Some("The deck is empty"));
    assert!(rows[..4].iter().all(|row| !row.entry.disabled));
    shelf.click("menu:export:ydk");
    let asked = shelf.asked();
    assert!(matches!(asked.as_slice(), [Ask::Keep { name, .. }] if name == "deck.ydk"), "{asked:?}");
}

#[test]
fn a_share_sheet_is_offered_only_where_there_is_one_and_takes_the_live_deck() {
    let mut shelf = Shelf::phone();
    shelf.hands.app.shares = true;
    library::load(&mut shelf.hands.app, "a");
    shelf.hands.app.builder.name = "Renamed".into();
    let more = ids(&shelf.hands, &[7])[0];
    shelf.hands.app.builder.deck.main = vec![more];
    shelf.hands.lay_out();
    for (row, live) in [("share-code", true), ("share-file", true), ("ydk", false)] {
        shelf.hands.tap(shelf.at("decks:more:a"));
        shelf.hands.tap(shelf.at("menu:deck:export"));
        assert_eq!(shelf.menu().len(), 7);
        shelf.hands.tap(shelf.at(&format!("menu:export:{row}")));
        let asked = shelf.asked();
        match asked.as_slice() {
            [Ask::ShareText { text, .. }] => {
                let deck = neue_core::ydk::deck_exports::ydke_decode(text).expect("a code");
                assert_eq!(deck.main, [more]);
            }
            [Ask::ShareFile { name, text }] => {
                assert!(text.contains("\"notes\":\"kept\""), "with what the deck carries: {text}");
                assert!(name == "Renamed.ydkx" && text.contains(&more.0.to_string()), "{name}: {text}");
            }
            [Ask::Keep { name, .. }] => assert!(!live && name == "Lantern Parade.ydk", "as it is saved: {name}"),
            other => panic!("{other:?}"),
        }
    }
}

// ---- covers ----------------------------------------------------------------------------------------------------------

#[test]
fn covers_are_picked_in_order_and_a_fourth_lets_go_of_the_first() {
    let mut shelf = Shelf::desk();
    shelf.click("decks:covers:a");
    assert!(shelf.says("Covers for \u{201c}Lantern Parade\u{201d}"), "{:?}", shelf.said());
    let cards: Vec<i32> = ids(&shelf.hands, &[0, 1, 2, 5]).into_iter().map(|id| id.0).collect();
    let picked = |shelf: &Shelf| library::covers(&shelf.hands.app, "a").to_vec();
    // None picked: Clear cannot be pressed, and says why.
    let off = shelf.hands.page.presses().into_iter().find(|(p, _)| p.name == "covers:clear").map(|(p, _)| p.clone());
    assert_eq!(off.and_then(|p| p.reason).as_deref(), Some("No covers picked"));
    for id in &cards[..3] {
        shelf.click(&format!("covers:pick:{id}"));
    }
    assert_eq!(picked(&shelf), cards[..3]);
    shelf.click(&format!("covers:pick:{}", cards[3]));
    assert_eq!(picked(&shelf), cards[1..], "the first gave way");
    shelf.click(&format!("covers:pick:{}", cards[2]));
    assert_eq!(picked(&shelf), [cards[1], cards[3]], "one picked is taken off");
    shelf.click("covers:clear");
    assert!(picked(&shelf).is_empty() && shelf.hands.app.dialog_open());
    shelf.click("covers:done");
    assert!(!shelf.hands.app.dialog_open());
}

#[test]
fn a_deck_of_many_cards_scrolls_in_the_picker_to_its_last() {
    let mut shelf = Shelf::with(Form::Desk, (1280, 800), 1.0, |hands| {
        let all: Vec<CardId> = hands.app.builder.cards.cards().iter().map(|c| c.id).collect();
        vec![stored("a", "Lantern Parade", Deck { main: all, ..Deck::default() }, NOW)]
    });
    shelf.click("decks:covers:a");
    let (_, most) = shelf.hands.page.scroll("scroll:dialog:covers").expect("the grid scrolls");
    assert!(most > 0, "more than fits");
    shelf.hands.app.scrolls.insert("scroll:dialog:covers".into(), most as f32);
    shelf.hands.lay_out();
    let last = shelf.hands.app.builder.cards.cards().last().expect("a card").id.0;
    shelf.click(&format!("covers:pick:{last}"));
    assert_eq!(library::covers(&shelf.hands.app, "a"), [last]);
}

// ---- versions --------------------------------------------------------------------------------------------------------

/// A version whose file is held as the deck is saved is not made again over itself, whichever look at it is refused; and one that never
/// reads again keeps no later version from being made (B1420).
#[test]
fn a_version_that_cannot_be_read_now_is_not_made_again() {
    let mut shelf = Shelf::desk();
    while library::sweep_versions(&mut shelf.hands.app) {}
    library::load(&mut shelf.hands.app, "b");
    let root = shelf.hands.app.folder.clone().expect("a folder");
    let mut first = library::versions(&root, "b").remove(0);
    let at = neue_core::deck::deck_versions::path("b", &first.print);
    first.label = "Before the regional".into();
    let kept = neue_core::deck::deck_versions::encode(&first).expect("written");
    root.write(&at, kept.as_bytes()).expect("written");
    let as_kept = |root: &DataRoot| String::from_utf8(root.read(&at).expect("there")).expect("words") == kept;
    for times in [1, 2, 3, u32::MAX] {
        root.refuse(&at, times);
        library::save_builder(&mut shelf.hands.app).expect("saved");
        root.refuse(&at, 0);
        assert!(as_kept(&root), "written over, refused {times} times");
    }
    let more = ids(&shelf.hands, &[7])[0];
    shelf.hands.app.builder.deck.main.push(more);
    root.refuse(&at, u32::MAX);
    library::save_builder(&mut shelf.hands.app).expect("saved");
    root.refuse(&at, 0);
    assert_eq!(library::versions(&root, "b").len(), 2, "the next is made all the same");
    assert!(as_kept(&root));
}

#[test]
fn versions_say_what_changed_and_one_put_back_is_one_step_of_undo() {
    let mut shelf = Shelf::desk();
    while library::sweep_versions(&mut shelf.hands.app) {}
    library::load(&mut shelf.hands.app, "b");
    let more = ids(&shelf.hands, &[7])[0];
    shelf.hands.app.builder.deck.main.push(more);
    library::save_builder(&mut shelf.hands.app).expect("saved");
    // The same cards again, or only the Side Deck changed: no version.
    shelf.hands.app.builder.deck.side.push(more);
    library::save_builder(&mut shelf.hands.app).expect("saved");
    shelf.hands.lay_out();
    shelf.act("versions", "b");
    let name = shelf.hands.app.builder.cards.by_id(more).expect("a card").name.clone();
    let said = shelf.said();
    for words in ["Versions of \u{201c}Marsh Choir\u{201d}", "v2", "Now", "v1", "Saved", "The first version kept."] {
        assert!(shelf.says(words), "{words}: {said:?}");
    }
    assert!(shelf.says(&format!("From v1: +1 {name}")), "{said:?}");
    let place = |words: &str| said.iter().position(|s| s == words);
    assert!(place("v2") < place("v1"), "the newest first");
    let root = shelf.hands.app.folder.as_ref().expect("a folder");
    let first = library::versions(root, "b")[0].print.clone();
    // Another deck is on the builder: the version's own is opened first.
    library::load(&mut shelf.hands.app, "a");
    shelf.click(&format!("versions:back:{first}"));
    let state = &shelf.hands.app.builder;
    assert_eq!((shelf.hands.shell.page(), state.deck_id.as_deref()), (PageId::Builder, Some("b")));
    assert_eq!(state.deck.main, ids(&shelf.hands, &[3, 3, 4]));
    assert_eq!(state.said(), Some("Put v1 back. Save to keep it."));
    assert!(state.dirty && !shelf.hands.app.dialog_open());
    shelf.hands.app.builder.undo();
    assert_eq!(shelf.hands.app.builder.deck.main.len(), 4);
}

/// The Mapper's boards, the goldfish's results and the combos go with a copy, as in Kotlin (B1358): it began with none of them.
#[test]
fn a_duplicate_has_its_source_s_boards_results_and_combos() {
    let mut shelf = Shelf::desk();
    let app = &mut shelf.hands.app;
    let root = app.folder.clone().expect("a folder");
    let of = |id: &str| {
        [
            format!("effects/{}", neue_core::duel::mapper::mapper_files::library(id, true)),
            format!("effects/{}", neue_core::duel::effects::goldfish::goldfish_result::path(id)),
            neue_core::ai::deck_learning::outside(id).remove(0),
        ]
    };
    let train = |id: &str| format!("effects/{}/train/loop.json", neue_core::duel::mapper::mapper_files::deck(id));
    for path in of("a").into_iter().chain([train("a")]) {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(&path, path.as_bytes()).expect("written");
    }
    let copy = library::duplicate(app, "a").expect("a copy");
    // What a training works in is large, and this device's own.
    assert!(root.read(&train(&copy)).is_err());
    for (from, to) in of("a").into_iter().zip(of(&copy)) {
        assert_eq!(root.read(&to).ok(), Some(from.into_bytes()), "{to}");
    }
}

#[test]
fn a_duplicate_s_versions_say_where_it_came_from() {
    let mut shelf = Shelf::desk();
    shelf.act("copy", "a");
    let copy = shelf.kept()[0].entry.id.clone();
    shelf.act("versions", &copy);
    let said = shelf.said();
    assert!(
        shelf.says("Duplicated from \u{201c}Lantern Parade\u{201d} at its v1: its games at that list count here too."),
        "{said:?}"
    );
    // Its print is its source's, and so its own parent's (B74).
    assert!(
        shelf.says("The list it was duplicated as.") && !said.iter().any(|s| s.contains("no change by card")),
        "{said:?}"
    );
    shelf.click("versions:close");
    assert!(!shelf.hands.app.dialog_open());
    // A copy of the copy came from the copy, not from where that came from.
    shelf.act("copy", &copy);
    let again = shelf.kept()[0].entry.id.clone();
    assert_ne!(again, copy);
    shelf.act("versions", &again);
    assert!(
        shelf.said().iter().any(|s| s.starts_with("Duplicated from \u{201c}Lantern Parade copy\u{201d} at its v1"))
    );
}

// ---- a finger, and the window's edges ----------------------------------------------------------------------------------

#[test]
fn a_finger_has_more_and_a_hold_in_place_of_the_actions_a_pointer_brings_out() {
    let mut shelf = Shelf::phone();
    assert!(!shelf.has("decks:covers:a"), "a finger on the covers opens the deck");
    shelf.hands.tap(shelf.at("decks:more:b"));
    assert_eq!(shelf.menu(), ROW_MENU);
    shelf.hands.tap(shelf.at("menu:deck:default"));
    assert_eq!(shelf.hands.app.settings().default_deck_id.as_deref(), Some("b"));
    // Held: the menu once it is time and not before, and no deck opened as the finger lifts.
    let at = shelf.at("decks:row:c");
    shelf.hands.finger(0, FingerPhase::Down, at);
    shelf.hands.wait(399);
    assert!(shelf.hands.app.menu.is_none());
    shelf.hands.wait(1);
    assert_eq!(shelf.menu(), ROW_MENU);
    assert!(shelf.hands.shell.caption(&shelf.hands.app).is_none(), "its menu is what it is held for");
    shelf.hands.finger(0, FingerPhase::Up, at);
    assert_eq!((shelf.menu().len(), shelf.hands.shell.page()), (8, PageId::Decks));
    assert_eq!(shelf.hands.shell.wakes(&shelf.hands.app, shelf.hands.clock), None, "asleep again");
}

#[test]
fn a_finger_that_moves_or_lifts_first_opens_no_menu() {
    let mut shelf = Shelf::phone();
    let at = shelf.at("decks:row:c");
    shelf.hands.finger(0, FingerPhase::Down, at);
    shelf.hands.finger(0, FingerPhase::Moved, (at.0 + 60.0, at.1));
    shelf.hands.wait(1_000);
    shelf.hands.finger(0, FingerPhase::Up, (at.0 + 60.0, at.1));
    assert!(shelf.hands.app.menu.is_none() && shelf.hands.shell.page() == PageId::Decks, "nor a deck");
    shelf.hands.tap(at);
    shelf.hands.wait(1_000);
    assert!(shelf.hands.app.menu.is_none());
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("c"), "a tap opens");
}

#[test]
fn import_offers_a_file_and_what_was_copied() {
    let mut shelf = Shelf::phone();
    shelf.hands.tap(shelf.at("decks:import"));
    assert_eq!(shelf.menu(), ["Paste a deck", "A .ydk or .ydkx file", "Scan a QR code", "A picture of a QR code"]);
    let mut shelf = Shelf::desk();
    shelf.click("decks:import");
    assert_eq!(shelf.menu(), ["Open a deck file\u{2026}", "Paste a deck"]);
    shelf.hands.app.menu = None;
    shelf.hands.dispatch(Input::Key("v", true, false, false));
    assert_eq!((shelf.asked(), shelf.hands.shell.page()), (vec![Ask::PasteDeck], PageId::Decks));
    // The keys are a field's while it has them.
    shelf.click("decks:find");
    shelf.hands.dispatch(Input::Key("v", true, false, false));
    assert_eq!(shelf.asked(), [Ask::PasteWords]);
}

#[test]
fn everything_on_a_narrow_phone_s_page_stands_inside_it() {
    let shelf = Shelf::phone();
    assert!(shelf.says("3 decks"), "its head is on the page: {:?}", shelf.said());
    assert!(shelf.said().iter().any(|s| s == "6 \u{b7} 1 \u{b7} 1 \u{b7} 5m ago"), "{:?}", shelf.said());
    for (press, r) in shelf.hands.page.presses() {
        if press.name.starts_with("decks:") && !press.name.starts_with("decks:strip") {
            assert!(r[0] >= 0.0 && r[2] <= 720.0, "{}: {r:?}", press.name);
        }
    }
    // Lying down, and a desk's window too narrow for its bar to name the page.
    let lying = Shelf::new(Form::Phone { tall: false }, (1560, 720), 2.0);
    assert!(lying.has("decks:more:a") && lying.says("3 decks"));
    let narrow = Shelf::new(Form::Desk, (560, 700), 1.0);
    assert!(narrow.says("3 decks") && narrow.has("decks:new") && narrow.has("decks:import"));
}

/// A guide written over months is read whole to count its chapters. Many of them are counted away from the window, which wakes
/// the page once they are, and one is not read again until it changes.
#[test]
fn many_guides_are_counted_away_from_the_window_and_once() {
    let mut shelf = Shelf::with(Form::Desk, (1920, 1080), 1.0, |hands| {
        let main = ids(hands, &[0]);
        let deck = |i: i64| {
            stored(
                &format!("d{i}"),
                &format!("Marsh Choir {i}"),
                Deck { main: main.clone(), ..Deck::default() },
                NOW - i,
            )
        };
        (0..9).map(deck).collect()
    });
    let book = |chapters: usize| {
        let of: Vec<String> = (0..chapters).map(|n| format!(r#"{{"id":"c{n}","title":"One"}}"#)).collect();
        format!(r#"{{"title":"A guide","chapters":[{}]}}"#, of.join(","))
    };
    let root = shelf.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/guides").expect("made");
    for i in 0..9 {
        root.write(&format!("ai/guides/d{i}.book.json"), book(i + 1).as_bytes()).expect("written");
    }
    let opened = |shelf: &mut Shelf| {
        shelf.hands.app.go(PageId::Builder, None);
        shelf.hands.dispatch(Input::Tick);
        shelf.hands.app.go(PageId::Decks, None);
        shelf.hands.dispatch(Input::Tick);
        shelf.hands.lay_out();
    };
    opened(&mut shelf);
    let begun = std::time::Instant::now();
    while !shelf.says("Guide \u{b7} 9 chapters") {
        assert!(begun.elapsed() < std::time::Duration::from_mins(1), "{:?}", shelf.said());
        std::thread::sleep(std::time::Duration::from_millis(5));
        shelf.hands.dispatch(Input::Tick);
        shelf.hands.lay_out();
    }
    assert!(shelf.says("Guide \u{b7} 1 chapter") && shelf.says("Guide \u{b7} 5 chapters"));
    // The next time they stand there at once, and one written since is counted again.
    root.write("ai/guides/d4.book.json", book(12).as_bytes()).expect("written");
    opened(&mut shelf);
    assert!(shelf.says("Guide \u{b7} 9 chapters") && shelf.says("Guide \u{b7} 12 chapters"), "{:?}", shelf.said());
    // Many written since are counted away again, and what the others have is said meanwhile.
    for i in 0..5 {
        root.write(&format!("ai/guides/d{i}.book.json"), book(20 + i).as_bytes()).expect("written");
    }
    shelf.hands.app.go(PageId::Builder, None);
    shelf.hands.dispatch(Input::Tick);
    shelf.hands.app.go(PageId::Decks, None);
    shelf.hands.dispatch(Input::Tick);
    shelf.hands.lay_out();
    assert!(shelf.says("Guide \u{b7} 9 chapters"), "{:?}", shelf.said());
}

#[test]
fn a_long_library_scrolls_and_only_what_is_in_sight_is_made() {
    let mut shelf = Shelf::with(Form::Desk, (1280, 600), 1.0, |hands| {
        let main = ids(hands, &[0]);
        let deck =
            |i: i64| stored(&format!("d{i}"), "Marsh Choir", Deck { main: main.clone(), ..Deck::default() }, NOW - i);
        (0..200).map(deck).collect()
    });
    let rows =
        |shelf: &Shelf| shelf.hands.page.presses().iter().filter(|(p, _)| p.name.starts_with("decks:row:")).count();
    assert!(rows(&shelf) < 30, "{} rows made", rows(&shelf));
    let (_, most) = shelf.hands.page.scroll("scroll:decks").expect("the list scrolls");
    shelf.hands.app.scrolls.insert("scroll:decks".into(), most as f32);
    shelf.hands.lay_out();
    assert!(shelf.has("decks:row:d199") && !shelf.has("decks:row:d0"));
    let last = shelf.hands.page.press_at("decks:row:d199").expect("the last row");
    assert!((last[3] - 600.0).abs() < 1.0, "its foot is the window's: {last:?}");
    // Fewer found than it was scrolled past: what there is shows, from the top.
    shelf.click("decks:find");
    shelf.hands.dispatch(Input::Query("nothing like it"));
    shelf.hands.dispatch(Input::Query(""));
    assert!(rows(&shelf) > 0);
    shelf.click("decks:row:d199");
    assert_eq!(shelf.hands.app.builder.deck_id.as_deref(), Some("d199"));
}

#[test]
fn a_still_page_asks_for_nothing() {
    let mut shelf = Shelf::desk();
    shelf.point(shelf.at("decks:row:a"));
    assert_eq!(shelf.hands.shell.wakes(&shelf.hands.app, shelf.hands.clock), None);
    let at = shelf.at("decks:row:a");
    assert!(!shelf.hands.dispatch(Input::Moved(at.0 + 1.0, at.1)).redraw, "along a row nothing changes");
}

// ---- the builder's History -------------------------------------------------------------------------------------------

/// The builder on `b` with three edits made to it.
fn edited() -> Shelf {
    let mut shelf = Shelf::desk();
    while library::sweep_versions(&mut shelf.hands.app) {}
    shelf.click("decks:row:b");
    for at in [7, 8, 9] {
        let card = shelf.hands.app.builder.cards.cards()[at].clone();
        let mut deck = shelf.hands.app.builder.deck.clone();
        deck.main.push(card.id);
        shelf.hands.app.builder.set_cards(deck, "Added");
    }
    shelf.hands.lay_out();
    shelf
}

fn hints(shelf: &Shelf) -> Vec<Option<String>> {
    shelf.hands.app.menu.as_ref().expect("the menu").rows.iter().map(|row| row.entry.hint.clone()).collect()
}

#[test]
fn the_history_says_each_step_and_a_press_goes_to_the_deck_as_it_was() {
    let mut shelf = edited();
    let name = |shelf: &Shelf, at: usize| shelf.hands.app.builder.cards.cards()[at].name.clone();
    let main = |shelf: &Shelf| shelf.hands.app.builder.deck.main.len();
    shelf.click("action:history");
    let added = [9, 8, 7].map(|at| format!("+ {}", name(&shelf, at)));
    let day = library::day(NOW - HOUR);
    let mut words = vec!["Done".to_string()];
    words.extend(added.clone());
    words.extend(["Saved versions".to_string(), format!("v1 \u{b7} {day}")]);
    assert_eq!(shelf.menu(), words);
    let said = [None, Some("Now"), Some("Undo 1"), Some("Undo 2"), None, Some("Put back")];
    assert_eq!(hints(&shelf), said.map(|hint| hint.map(String::from)));
    shelf.click("menu:history:done-2");
    assert_eq!(main(&shelf), 4, "as it was just after the first");
    shelf.click("action:history");
    assert_eq!(shelf.menu()[..5], ["Undone", &added[1], &added[0], "Done", &added[2]].map(String::from));
    assert_eq!(hints(&shelf)[1..3], ["Redo 1", "Redo 2"].map(|hint| Some(hint.to_string())));
    shelf.click("menu:history:redo-2");
    assert_eq!(main(&shelf), 6, "both put back");
    // A version put back is a step like any other.
    shelf.click("action:history");
    shelf.click("menu:history:v1");
    assert_eq!(main(&shelf), 3);
    assert_eq!(shelf.hands.app.builder.said(), Some("Put v1 back. Save to keep it."));
    shelf.hands.app.builder.undo();
    assert_eq!(main(&shelf), 6);
}

#[test]
fn a_long_history_says_how_much_more_there_is_and_a_finger_is_offered_its_mistake_first() {
    let mut shelf = Shelf::new(Form::Tablet, (2560, 1600), 2.0);
    shelf.hands.tap(shelf.at("decks:row:b"));
    let whole = shelf.hands.app.builder.deck.clone();
    for n in 0..16 {
        let mut deck = whole.clone();
        deck.main.truncate(1 + n % 2);
        shelf.hands.app.builder.set_cards(deck, "Cut");
    }
    shelf.hands.lay_out();
    let name = if shelf.has("action:history") { "action:history" } else { "action:more" };
    shelf.hands.tap(shelf.at(name));
    if name == "action:more" {
        shelf.hands.tap(shelf.at("menu:more:history"));
    }
    let menu = shelf.menu();
    assert!(menu[0].starts_with("Undo: ") && menu[1] == "Done", "{menu:?}");
    assert_eq!(menu.len(), 17, "{menu:?}");
    assert_eq!(menu[16], "2 earlier");
    let before = shelf.hands.app.builder.deck.main.len();
    shelf.hands.tap(shelf.at("menu:history:undo"));
    assert_ne!(shelf.hands.app.builder.deck.main.len(), before);
    // Nothing changed: the way to it says why not.
    let mut shelf = Shelf::desk();
    shelf.hands.app.builder.new_deck();
    shelf.hands.app.builder.history = neue_pages::edits::History::default();
    shelf.hands.app.go(PageId::Builder, None);
    shelf.hands.dispatch(Input::Tick);
    shelf.hands.lay_out();
    let off = shelf.hands.page.presses().into_iter().find(|(p, _)| p.name == "action:history").map(|(p, _)| p.clone());
    assert_eq!(off.and_then(|p| p.reason).as_deref(), Some("Nothing changed yet"));
}

#[test]
fn the_builder_s_export_writes_the_deck_as_it_stands() {
    let mut shelf = edited();
    shelf.click("action:export");
    shelf.click("menu:export:ydk");
    let last = shelf.hands.app.builder.deck.main[5].0.to_string();
    let asked = shelf.asked();
    assert!(
        matches!(asked.as_slice(), [Ask::Keep { name, text }] if name == "Marsh Choir.ydk" && text.contains(&last)),
        "{asked:?}"
    );
    // By its keys, where Export stands.
    shelf.hands.dispatch(Input::Key("e", true, false, false));
    let export = shelf.hands.page.press_at("action:export").expect("Export");
    assert_eq!(shelf.hands.app.menu.as_ref().map(|m| m.at), Some((export[0], export[3] + 4.0)));
}

// ---- a deck as QR codes ----------------------------------------------------------------------------------------------

/// The bounds of the words.
fn stands(shelf: &Shelf, words: &str) -> [i32; 4] {
    let all = shelf.hands.page.readings();
    all.into_iter()
        .find(|r| r.value == words)
        .unwrap_or_else(|| panic!("no {words}: {:?}", shelf.said()))
        .exact
        .map(|v| v as i32)
}

/// The page's pixels, and whether the one at a place is black.
fn black(shelf: &mut Shelf) -> impl Fn(i32, i32) -> bool + use<> {
    let (width, height) = shelf.hands.size;
    let info = skia_safe::ImageInfo::new_n32_premul((width, height), None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(skia_safe::Color::from_rgb(200, 0, 0));
    shelf.hands.page.paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec();
    move |x, y| pixels[((y * width + x) * 4) as usize..][..3] == [0, 0, 0]
}

/// The page's pixels, by their place.
fn colours(shelf: &Shelf) -> impl Fn(i32, i32) -> [u8; 3] + use<> {
    let (width, height) = shelf.hands.size;
    let info =
        skia_safe::ImageInfo::new((width, height), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(skia_safe::Color::WHITE);
    shelf.hands.shell.lay_out(&shelf.hands.kit, &shelf.hands.app, width, height).paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec();
    move |x, y| {
        let at = ((y * width + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    }
}

#[test]
fn a_deck_that_fits_one_code_shows_it_whole_and_copies_its_line() {
    let mut shelf = Shelf::desk();
    shelf.hands.app.update_settings(|s| s.covers.0 = vec![("a".into(), vec![900_000_001])]);
    shelf.act("export", "a");
    shelf.click("menu:export:qr");
    assert!(shelf.says("Main 6 \u{b7} Extra 1 \u{b7} Side 1. Scan it with Neue Master Tool on a phone or tablet: Import, then Scan a QR code."), "{:?}", shelf.said());
    assert!(shelf.noted("Carries ") && !shelf.noted(" of 1") && !shelf.noted("stayed behind"));
    // The code is as wide as the window lets it be, 1080 less 290 dp, its modules black over its words.
    let words = shelf.said().into_iter().find(|s| s.starts_with("Carries")).expect("what it carries");
    let what = stands(&shelf, &words);
    let (left, foot) = (what[0], what[1] - 12);
    let dark = black(&mut shelf);
    let first = (0..790).find(|i| dark(left + i, foot - 790 + i)).expect("a module");
    // Its first finder's corner stands as far in as down, past four whole modules, and is seven of them wide.
    let run = (first..790).take_while(|i| dark(left + i, foot - 790 + first)).count();
    assert!(run % 7 == 0 && first as usize >= run / 7 * 4, "{first} {run}");
    assert!(!dark(left + first - 1, foot - 790 + first) && !dark(left + first, foot - 791 + first));
    shelf.click("qr:copy");
    let asked = shelf.asked();
    let [Ask::Copy { text, said }] = asked.as_slice() else { panic!("{asked:?}") };
    assert_eq!(said, "YDKe code copied");
    let back = neue_core::ydk::deck_exports::ydke_decode(text).expect("a code");
    assert_eq!(back, shelf.deck("a").entry.deck);
    assert!(shelf.has("qr:done"), "copying leaves it open");
    shelf.click("qr:done");
    assert!(!shelf.has("qr:done"));
}

#[test]
fn a_deck_past_one_code_shows_them_all_at_once_numbered_in_the_grid_that_fits() {
    let noisy = |hands: &Hands| {
        let mut deck = stored("n", " ", Deck { main: ids(hands, &[0]), ..Deck::default() }, NOW);
        // Words zlib cannot make much smaller.
        let mut r = 7_u64;
        let mut word = || {
            r = r.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            format!("{:x}", r >> 8)
        };
        let words = (0..220).map(|_| word()).collect::<String>();
        deck.extended =
            json::parse_strict(&format!(r#"{{"notes":"{words}"}}"#)).expect("a payload").as_object().cloned();
        vec![deck]
    };
    let mut shelf = Shelf::with(Form::Desk, (1920, 1080), 1.0, noisy);
    shelf.act("export", "n");
    shelf.click("menu:export:qr");
    assert!(shelf.says("Untitled deck"));
    assert!(shelf.noted("The deck is in 3 codes."), "{:?}", shelf.said());
    let [one, two, three] = ["1 of 3", "2 of 3", "3 of 3"].map(|words| stands(&shelf, words));
    assert!(one[1] == two[1] && two[1] == three[1], "one line of them on a wide window");
    // (1520 − 2 × 16) ÷ 3 = 496 each, 16 between.
    assert_eq!((two[0] - one[0], three[0] - two[0]), (512, 512));
    // The dialog is the grid's width and 48 dp more, its actions ending there.
    let done = shelf.hands.page.press_at("qr:done").expect("Done").map(|v| v as i32);
    assert_eq!(done[2] - one[0], 3 * 496 + 2 * 16 + 48);
    // A phone's grid is as many across as leave each what a camera reads: two were squeezed into its 280 dp (B73).
    let mut shelf = Shelf::with(Form::Phone { tall: true }, (720, 1560), 2.0, noisy);
    shelf.hands.tap(shelf.at("decks:more:n"));
    shelf.hands.tap(shelf.at("menu:deck:export"));
    shelf.hands.tap(shelf.at("menu:export:qr"));
    assert!(shelf.says("Done") && shelf.says("Copy the YDKe code"), "{:?}", shelf.said());
    let (one, two) = (stands(&shelf, "1 of 3"), stands(&shelf, "2 of 3"));
    assert!(two[0] == one[0] && two[1] - one[1] >= 400, "one under the other: {one:?} {two:?}");
}

#[test]
fn the_palette_shows_the_builders_deck_as_it_stands_there() {
    let mut shelf = Shelf::desk();
    library::load(&mut shelf.hands.app, "a");
    shelf.hands.app.builder.name = "Renamed".into();
    neue_pages::deck_files::export(
        &mut shelf.hands.app,
        &neue_pages::deck_files::Which::Builder,
        neue_pages::deck_files::Format::Qr,
    );
    shelf.hands.lay_out();
    assert!(shelf.says("Renamed") && shelf.says("Copy the YDKe code"));
}

// ---- the marks a reader has --------------------------------------------------------------------------------------------

/// How dark the words are drawn, all their ink together.
fn weight(shelf: &mut Shelf, words: &str) -> i32 {
    let r = stands(shelf, words);
    let seen = colours(shelf);
    (r[1]..r[3]).flat_map(|y| (r[0]..r[2]).map(move |x| (x, y))).map(|(x, y)| 255 - i32::from(seen(x, y)[0])).sum()
}

#[test]
fn the_deck_on_the_builder_is_the_one_named_in_medium() {
    let mut shelf = Shelf::desk();
    let plain = weight(&mut shelf, "Marsh Choir");
    library::load(&mut shelf.hands.app, "b");
    shelf.hands.app.go(PageId::Decks, None);
    shelf.hands.dispatch(Input::Tick);
    shelf.point((1000.0, 1000.0));
    shelf.hands.lay_out();
    assert!(weight(&mut shelf, "Marsh Choir") > plain, "it is set heavier than it was");
}

#[test]
fn a_rows_actions_say_what_opens_something_and_what_goes_somewhere() {
    let mut shelf = Shelf::desk();
    shelf.point(shelf.at("decks:row:b"));
    // How much further an action reaches past its words than before them: the mark after them, which is not read aloud.
    let tail = |words: &str, name: &str| {
        let press = shelf.hands.page.press_at(&format!("decks:{name}:b")).expect("the action").map(|v| v as i32);
        let said = stands(&shelf, words);
        (press[2] - said[2]) - (said[0] - press[0])
    };
    assert_eq!((tail("Duplicate", "copy"), tail("Make default", "default")), (0, 0), "these only do something");
    let opens = tail("Export", "export");
    assert_eq!((tail("Versions", "versions"), tail("Delete", "delete")), (opens, opens));
    assert!(opens > 0 && tail("Open", "open") > opens, "an arrow is wider than three dots");
}

#[test]
fn a_rows_actions_are_whole_in_a_window_of_any_width_or_behind_more() {
    let names = ["open", "copy", "export", "default", "versions", "delete"];
    for wide in (1_024..=1_920).step_by(32) {
        let mut shelf = Shelf::new(Form::Desk, (wide, 800), 1.0);
        shelf.point(shelf.at("decks:row:b"));
        let at = |name: &str| shelf.hands.page.press_at(&format!("decks:{name}:b"));
        assert_eq!(at("more").is_some(), wide < 1_440, "{wide}: where Kotlin's go behind More");
        if let Some(more) = at("more") {
            assert!(names.iter().all(|name| at(name).is_none()), "{wide}: both are there");
            assert!(more[2] - more[0] > 30.0, "{wide}: {more:?}");
        } else {
            for name in names {
                let r = at(name).unwrap_or_default();
                assert!(r[2] - r[0] > 30.0 && r[2] < wide as f32, "{wide}: {name} at {r:?}");
            }
        }
    }
}

#[test]
fn a_phones_rows_say_their_counts_their_age_and_their_tags_with_a_mark_only_between() {
    let shelf = Shelf::phone();
    for words in ["6 \u{b7} 1 \u{b7} 1 \u{b7} 5m ago", "3 \u{b7} 0 \u{b7} 0 \u{b7} 1h ago"] {
        assert!(shelf.says(words), "{words}: {:?}", shelf.said());
    }
    for shelf in [&Shelf::desk(), &shelf] {
        let marks = shelf.hands.page.readings().into_iter().filter(|r| r.value == " \u{b7} ").collect::<Vec<_>>();
        let all = shelf.hands.page.readings();
        for mark in marks {
            let before = all.iter().any(|r| r.value != mark.value && r.bounds.x + r.bounds.width == mark.bounds.x);
            assert!(before, "a mark with no tag before it at {:?}", mark.bounds);
        }
    }
}

// ---- the deck's picture ------------------------------------------------------------------------------------------------

/// The picture asked to be kept: its name, its size and how many cards had none.
fn taken(shelf: &mut Shelf) -> (String, (i32, i32), usize) {
    let asked = shelf.asked();
    let [Ask::KeepPicture { name, png, missing }] = asked.as_slice() else { panic!("{} asked", asked.len()) };
    let image = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(png)).expect("a picture");
    (name.clone(), (image.width(), image.height()), *missing)
}

#[test]
fn the_builders_deck_is_taken_as_a_picture_in_the_shape_the_settings_say() {
    let mut shelf = Shelf::desk();
    library::load(&mut shelf.hands.app, "a");
    shelf.hands.app.builder.name = " Lantern: \"Parade\"/2 ".into();
    shelf.hands.app.go(PageId::Builder, None);
    shelf.hands.dispatch(Input::Tick);
    shelf.hands.lay_out();
    shelf.click("action:picture");
    let (name, size, missing) = taken(&mut shelf);
    assert_eq!(name, "Lantern   Parade  2 2026-09-21.png");
    assert_eq!((size.0, missing), (3200, 0));
    let six = size.1;
    // The day is the device's own.
    shelf.hands.app.zone = |_| 86_399_999;
    shelf.click("action:picture");
    assert_eq!(taken(&mut shelf).0, "Lantern   Parade  2 2026-09-22.png");
    // A row more of cards is as much taller as a card is; ten stand in a row.
    shelf.hands.app.builder.deck.main = ids(&shelf.hands, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    shelf.key("nothing");
    shelf.hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Screenshot);
    shelf.hands.dispatch(Input::Tick);
    assert_eq!(taken(&mut shelf).1.1, six);
    let eleventh = ids(&shelf.hands, &[10])[0];
    shelf.hands.app.builder.deck.main.push(eleventh);
    shelf.hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Screenshot);
    shelf.hands.dispatch(Input::Tick);
    let taller = taken(&mut shelf).1.1 - six;
    assert!((taller - 432).abs() <= 1, "148.15 dp of a card at 86 to 59, twice: {taller}");
    // A list is a column of rows, half as wide.
    shelf.hands.app.update_settings(|s| s.shot_style = "list".into());
    shelf.hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Screenshot);
    shelf.hands.dispatch(Input::Tick);
    assert_eq!(taken(&mut shelf).1.0, 3240);
}

#[test]
fn a_picture_counts_the_cards_that_had_none_and_an_empty_deck_is_still_one() {
    let mut shelf = Shelf::desk();
    let mut card = shelf.hands.app.builder.cards.cards()[0].clone();
    card.id = CardId(900_000_999);
    let mut pool = shelf.hands.app.builder.cards.cards().to_vec();
    pool.push(card);
    shelf.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(pool));
    shelf.hands.app.builder.deck = Deck { main: vec![CardId(900_000_999)], ..Deck::default() };
    neue_pages::shot::take(&mut shelf.hands.app);
    assert_eq!(taken(&mut shelf).2, 1);
    shelf.hands.app.builder.deck = Deck::default();
    shelf.hands.app.builder.name = "  ".into();
    neue_pages::shot::take(&mut shelf.hands.app);
    let (name, size, missing) = taken(&mut shelf);
    assert!(name.starts_with("Deck ") && size.0 == 3200 && missing == 0);
}

// ---- a card's artwork --------------------------------------------------------------------------------------------------

/// A made-up picture's file, `width` by `height`: red to its left half, blue to its right.
fn two_colours(width: i32, height: i32) -> Vec<u8> {
    let info = skia_safe::ImageInfo::new_n32_premul((width, height), None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(skia_safe::Color::RED);
    let mut paint = skia_safe::Paint::default();
    paint.set_color(skia_safe::Color::BLUE);
    surface.canvas().draw_rect(skia_safe::Rect::new(width as f32 / 2.0, 0.0, width as f32, height as f32), &paint);
    let png = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None);
    png.expect("a PNG").as_bytes().to_vec()
}

/// The builder with its first card read, that card having a second printing of its own.
fn reading() -> (Shelf, neue_core::model::card::Card) {
    let mut shelf = Shelf::desk();
    let mut pool = shelf.hands.app.builder.cards.cards().to_vec();
    pool[0].alternate_ids = vec![CardId(900_000_901)];
    shelf.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(pool));
    library::load(&mut shelf.hands.app, "a");
    shelf.hands.app.go(PageId::Builder, None);
    shelf.hands.dispatch(Input::Tick);
    let card = shelf.hands.app.builder.cards.cards()[0].clone();
    let at = neue_core::model::deck::DeckSection::Main;
    shelf.hands.app.builder.selection = Some(neue_pages::builder::Selection::InDeck(card.id, at, 0));
    shelf.point((3.0, 700.0));
    shelf.hands.lay_out();
    (shelf, card)
}

fn art_of(shelf: &Shelf, card: CardId) -> Option<i32> {
    shelf.hands.app.settings().arts.0.iter().find(|(of, _)| *of == card.0).map(|(_, choice)| *choice)
}

#[test]
fn a_key_or_the_arrows_step_a_cards_artwork_round_and_its_own_is_no_choice() {
    let (mut shelf, card) = reading();
    assert!(shelf.says("1 / 2"), "{:?}", shelf.said());
    shelf.key("a");
    assert_eq!(art_of(&shelf, card.id), Some(900_000_901));
    assert_eq!(shelf.hands.app.faces.worn(card.id.0), 900_000_901, "and it is drawn with it");
    assert!(shelf.says("2 / 2"), "{:?}", shelf.said());
    assert_eq!(shelf.hands.app.builder.deck.main[0], card.id, "the deck keeps the card it was built with");
    shelf.key("a");
    assert_eq!((art_of(&shelf, card.id), shelf.hands.app.faces.worn(card.id.0)), (None, card.id.0));
    // The arrows, where the card part shows them, step the same, back round the end.
    let window = shelf.hands.size;
    shelf.hands.size = (window.0, 2400);
    shelf.hands.lay_out();
    shelf.click("art:back");
    assert_eq!(art_of(&shelf, card.id), Some(900_000_901));
    shelf.click("art:on");
    assert_eq!(art_of(&shelf, card.id), None);
}

/// Of three the two ways round part: A goes on, and Shift A back.
#[test]
fn shift_steps_a_cards_artwork_the_other_way() {
    let (mut shelf, mut card) = reading();
    let mut pool = shelf.hands.app.builder.cards.cards().to_vec();
    card.alternate_ids.push(CardId(900_000_902));
    pool[0] = card.clone();
    shelf.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(pool));
    shelf.hands.lay_out();
    shelf.hands.dispatch(Input::Key("a", false, true, false));
    assert_eq!(art_of(&shelf, card.id), Some(900_000_902));
    shelf.hands.dispatch(Input::Key("a", false, true, false));
    assert_eq!(art_of(&shelf, card.id), Some(900_000_901));
    shelf.key("a");
    assert_eq!(art_of(&shelf, card.id), Some(900_000_902));
}

#[test]
fn a_window_with_an_artwork_chosen_settles_and_asks_for_nothing_more() {
    let (mut shelf, _) = reading();
    shelf.key("a");
    let placed = shelf.hands.shell.lay_out(&shelf.hands.kit, &shelf.hands.app, 1920, 1080);
    let drawn = neue_pages::shell::Drawn { placed: &placed, size: (1920, 1080), density: 1.0 };
    assert!(!shelf.hands.shell.settle(&mut shelf.hands.app, &drawn), "it is as it stands");
}

#[test]
fn a_card_with_one_artwork_says_so() {
    let (mut shelf, _) = reading();
    let other = shelf.hands.app.builder.cards.cards()[1].clone();
    let at = neue_core::model::deck::DeckSection::Main;
    shelf.hands.app.builder.selection = Some(neue_pages::builder::Selection::InDeck(other.id, at, 3));
    shelf.key("a");
    assert!(shelf.noted(&format!("{} has one artwork", other.name)), "{:?}", shelf.said());
    assert!(!shelf.has("art:on"));
}

/// The files the person's own pictures are kept in.
fn kept_art(shelf: &Shelf) -> Vec<String> {
    shelf.hands.app.folder.as_ref().expect("a folder").files("custom-art").unwrap_or_default()
}

/// Red and blue as [`two_colours`] draws them, in the kind of file most sites give.
const WEBP: &[u8] = include_bytes!("answers/webp/lossy.webp");

/// What a card's own picture is drawn as at a height of its art, left and right.
fn sides(shelf: &Shelf, card: CardId) -> Option<[skia_safe::Color; 2]> {
    let faces = &shelf.hands.app.faces;
    let image = faces.best(faces.worn(card.0))?;
    let pixels = image.peek_pixels()?;
    let (x, y) = (image.width() / 4, image.height() / 2);
    Some([pixels.get_color((x, y)), pixels.get_color((3 * x, y))])
}

fn red_and_blue(of: Option<[skia_safe::Color; 2]>) -> bool {
    of.is_some_and(|[a, b]| a.r() > 245 && a.g() < 10 && a.b() < 10 && b.b() > 245 && b.g() < 10 && b.r() < 10)
}

/// Today's app keeps a person's picture as it came, and shows it: a WebP too, which stands in the folder with its choice beside it when
/// this app is opened over it (B1588).
#[test]
fn an_own_artwork_that_todays_app_kept_as_a_webp_is_shown() {
    let (mut shelf, card) = reading();
    let folder = shelf.hands.app.folder.clone().expect("a folder");
    folder.create_dir(&format!("custom-art/{}", card.id.0)).expect("made");
    folder.write(&format!("custom-art/{}/1765000000000.webp", card.id.0), WEBP).expect("written");
    neue_pages::own_art::choose(&mut shelf.hands.app, &card, -1);
    shelf.hands.dispatch(Input::Tick);
    shelf.hands.lay_out();
    assert_eq!(art_of(&shelf, card.id), Some(-1));
    assert!(red_and_blue(sides(&shelf, card.id)), "{:?}", sides(&shelf, card.id));
}

/// One dropped, and one chosen in the system's dialog or pasted, opens to be cropped as any other does, and is kept.
#[test]
fn a_webp_dropped_or_chosen_becomes_a_cards_own_art() {
    use neue_pages::brought;
    let ways: [fn(&mut neue_pages::shell::App); 3] = [
        |app| app.given("Saved from a site.png", WEBP),
        |app| {
            app.given("first.png", &two_colours(80, 40));
            brought::picture(app, false, "chosen.webp", WEBP);
        },
        |app| {
            app.given("first.png", &two_colours(80, 40));
            brought::picture(app, true, "pasted.png", WEBP);
        },
    ];
    for (n, brings) in ways.into_iter().enumerate() {
        let (mut shelf, card) = reading();
        shelf.hands.app.faces.put_whole(card.id.0, decoded(&two_colours(813, 1185)));
        brings(&mut shelf.hands.app);
        shelf.hands.lay_out();
        assert!(shelf.says("Your own art") && !shelf.says("That is not a picture Neue can read."), "{n}");
        shelf.click("crop:replace");
        assert_eq!(kept_art(&shelf).len(), 1, "{n}");
        assert!(red_and_blue(sides(&shelf, card.id)), "{n}: {:?}", sides(&shelf, card.id));
    }
}

fn decoded(file: &[u8]) -> skia_safe::Image {
    neue_pages::faces::pixels(file).expect("a picture")
}

/// A picture another app lets go of over a phone's page goes where a desk's drop does; a deck's file, which a desk takes, does not
/// come this way (B1555).
#[test]
fn what_another_app_lets_go_of_here_is_a_picture_or_nothing() {
    let (mut shelf, _) = reading();
    let deck = shelf.hands.app.builder.deck.clone();
    neue_pages::brought::dropped(&mut shelf.hands.app, "Brought.ydk", b"#main\n900000001\n");
    assert_eq!(
        shelf.hands.app.notes.said().map(neue_pages::shell::Note::words),
        Some("That is not a picture Neue can read.")
    );
    assert!(shelf.hands.app.builder.deck == deck && !shelf.hands.app.dialog_open());
    neue_pages::brought::dropped(&mut shelf.hands.app, "art.png", &two_colours(800, 400));
    shelf.hands.lay_out();
    assert!(shelf.says("Your own art"), "{:?}", shelf.said());
}

#[test]
fn a_picture_dropped_is_cropped_into_the_cards_art_box_and_kept_as_its_own() {
    let (mut shelf, card) = reading();
    // The card's own original: green all over, at the render's size.
    let info = skia_safe::ImageInfo::new_n32_premul((813, 1185), None);
    let mut green = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    green.canvas().clear(skia_safe::Color::GREEN);
    let original = green.image_snapshot();
    shelf.hands.app.given("art.png", &two_colours(800, 400));
    shelf.hands.lay_out();
    assert!(shelf.says("Your own art"), "{:?}", shelf.said());
    // While the original is on its way there is nothing to put it in, and the action says why.
    let asked = shelf.hands.app.faces.wanted_whole();
    assert_eq!(asked, Some(card.id.0));
    shelf.click("crop:replace");
    assert!(shelf.has("crop:replace") && kept_art(&shelf).is_empty(), "it does nothing yet");
    shelf.hands.app.faces.put_whole(card.id.0, original);
    shelf.hands.lay_out();
    // The card as it will look stands beside it: its frame, and the middle of the picture in its art box.
    let under = stands(&shelf, "As it will look");
    let seen = colours(&shelf);
    let (left, foot) = (under[0], under[1] - 8);
    assert_eq!(seen(left + 4, foot - 4), [0, 255, 0]);
    assert_eq!((seen(left + 60, foot - 190), seen(left + 160, foot - 190)), ([255, 0, 0], [0, 0, 255]));
    // The box dragged to the picture's right edge: all blue.
    let r = shelf.hands.page.press_at("grip:crop").expect("the picture");
    let middle = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    shelf.point(middle);
    shelf.hands.dispatch(Input::Pressed(middle.0, middle.1, Button::Primary, false));
    shelf.point((middle.0 + 2_000.0, middle.1));
    shelf.hands.dispatch(Input::Released(middle.0 + 2_000.0, middle.1, Button::Primary));
    shelf.click("crop:replace");
    assert!(!shelf.has("crop:replace"), "it closes");
    assert_eq!(kept_art(&shelf), [format!("custom-art/{}/{NOW}.png", card.id.0)]);
    assert_eq!(art_of(&shelf, card.id), Some(-1));
    assert!(shelf.says("3 / 3"), "{:?}", shelf.said());
    let drawn = shelf.hands.app.faces.best(shelf.hands.app.faces.worn(card.id.0)).expect("the picture kept");
    assert_eq!((drawn.width(), drawn.height()), (813, 1185));
    let pixels = drawn.peek_pixels().expect("its pixels");
    let colour = |x: i32, y: i32| pixels.get_color((x, y));
    assert_eq!(colour(5, 5), skia_safe::Color::GREEN, "the frame stays as printed");
    assert_eq!((colour(200, 500), colour(600, 500)), (skia_safe::Color::BLUE, skia_safe::Color::BLUE));
}

#[test]
fn the_crop_is_resized_by_its_corner_the_wheel_and_a_pinch_and_put_back_by_auto_align() {
    let (mut shelf, _) = reading();
    shelf.hands.app.given("art.png", &two_colours(400, 400));
    shelf.hands.lay_out();
    let whole = weight_of_box(&mut shelf);
    // The wheel toward the person grows it, and it is already as large as it goes; away, it shrinks about the pointer.
    let r = shelf.hands.page.press_at("grip:crop").expect("the picture");
    let middle = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    shelf.point(middle);
    let turn = |notches| {
        let system = neue_pages::desk::WheelSystem::Linux;
        Input::Wheel(neue_pages::desk::Wheel { notches, shift: false, system, lines: 3.0 })
    };
    shelf.hands.dispatch(turn(1.0));
    assert_eq!(weight_of_box(&mut shelf), whole);
    shelf.hands.dispatch(turn(-3.0));
    let small = weight_of_box(&mut shelf);
    assert!(small[0] > whole[0] && small[2] < whole[2], "{small:?} in {whole:?}");
    // Its corner taken hold of is dragged alone, the other three keeping its shape.
    shelf.click_drag((small[2] as f32, small[3] as f32), (small[2] as f32 - 60.0, small[3] as f32 - 60.0));
    let smaller = weight_of_box(&mut shelf);
    assert!((smaller[0], smaller[1]) == (small[0], small[1]) && smaller[2] < small[2], "{smaller:?} in {small:?}");
    shelf.click("crop:auto");
    assert_eq!(weight_of_box(&mut shelf)[0], whole[0], "nothing plain round it: all of it");
}

/// Where the crop box stands: from the first of its edges to the last, along the middle of the picture and down it.
fn weight_of_box(shelf: &mut Shelf) -> [i32; 4] {
    let r = shelf.hands.page.press_at("grip:crop").expect("the picture").map(|v| v as i32);
    let dark = black(shelf);
    let square = |x: i32, y: i32| dark(x, y);
    let mut found = [i32::MAX, i32::MAX, 0, 0];
    for (x, y) in (r[1]..r[3]).flat_map(|y| (r[0]..r[2]).map(move |x| (x, y))) {
        if square(x, y) {
            found = [found[0].min(x), found[1].min(y), found[2].max(x), found[3].max(y)];
        }
    }
    // From the middle of one handle's outer edge, 4.5 dp out, to the box.
    [found[0] + 4, found[1] + 4, found[2] - 4, found[3] - 4]
}

#[test]
fn whole_card_keeps_the_picture_as_it_is_and_remove_asks_before_it_is_deleted() {
    let (mut shelf, card) = reading();
    shelf.hands.size = (1920, 2400);
    shelf.hands.lay_out();
    shelf.click("art:own");
    assert!(shelf.says("Drop a picture here"), "{:?}", shelf.said());
    shelf.click("crop:whole");
    assert!(kept_art(&shelf).is_empty() && shelf.has("crop:whole"), "with no picture it does nothing");
    shelf.click("crop:choose");
    shelf.click("crop:paste");
    shelf.hands.dispatch(Input::Key("v", true, false, false));
    assert_eq!(shelf.asked(), [Ask::ChoosePicture, Ask::PastePicture, Ask::PastePicture]);
    shelf.hands.app.given("words.png", b"not a picture");
    assert!(shelf.has("crop:whole"));
    let picture = two_colours(300, 500);
    shelf.hands.app.given("mine", &picture);
    shelf.hands.lay_out();
    shelf.click("crop:whole");
    let kept = kept_art(&shelf);
    let folder = shelf.hands.app.folder.clone().expect("a folder");
    assert_eq!(folder.read(&kept[0]).expect("the file"), picture, "to the byte");
    assert_eq!(art_of(&shelf, card.id), Some(-1));
    shelf.click("art:remove");
    assert!(shelf.noted("This cannot be undone.") && shelf.says("Remove your picture"));
    shelf.click("confirm:cancel");
    assert_eq!(kept_art(&shelf).len(), 1);
    shelf.click("art:remove");
    shelf.click("confirm:do");
    assert!(kept_art(&shelf).is_empty() && art_of(&shelf, card.id).is_none());
    assert!(shelf.says("1 / 2") && !shelf.has("art:remove"), "{:?}", shelf.said());
}

#[test]
fn a_finger_pinches_the_crop_smaller_and_the_picture_is_not_scrolled_from_under_it() {
    let mut shelf = Shelf::phone();
    library::load(&mut shelf.hands.app, "a");
    let card = shelf.hands.app.builder.cards.cards()[0].clone();
    neue_pages::art_crop::ArtCrop::open(&mut shelf.hands.app, &card, Some(two_colours(400, 400)));
    shelf.hands.lay_out();
    let before = weight_of_box(&mut shelf);
    let r = shelf.hands.page.press_at("grip:crop").expect("the picture");
    let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    shelf.hands.finger(1, FingerPhase::Down, (x - 40.0, y));
    shelf.hands.finger(2, FingerPhase::Down, (x + 40.0, y));
    for apart in [40.0, 50.0, 60.0] {
        shelf.hands.finger(1, FingerPhase::Moved, (x - apart, y));
        shelf.hands.finger(2, FingerPhase::Moved, (x + apart, y));
    }
    shelf.hands.finger(1, FingerPhase::Up, (x - 60.0, y));
    // The one left holds nothing.
    let pinched = weight_of_box(&mut shelf);
    shelf.hands.finger(2, FingerPhase::Moved, (x - 200.0, y));
    shelf.hands.finger(2, FingerPhase::Up, (x - 200.0, y));
    assert_eq!(weight_of_box(&mut shelf), pinched);
    let (was, now) = (before[2] - before[0], pinched[2] - pinched[0]);
    assert!((now * 3 - was * 2).abs() < 40, "two thirds as wide: {now} of {was}");
    assert_eq!(shelf.hands.page.press_at("grip:crop"), Some(r), "nothing scrolled");
}

// ---- a file dropped on the window --------------------------------------------------------------------------------------

#[test]
fn a_deck_file_dropped_is_the_builders_next_deck_and_anything_else_says_why_not() {
    let mut shelf = Shelf::desk();
    shelf.hands.app.given("Reed Boat.YDK", b"#main\n900000003\n900000004\n!side\n900000005\n");
    shelf.hands.dispatch(Input::Tick);
    assert_eq!(shelf.hands.shell.page(), PageId::Builder);
    let builder = &shelf.hands.app.builder;
    assert_eq!((builder.name.as_str(), builder.deck.main.len(), builder.deck.side.len()), ("Reed Boat", 2, 1));
    assert!(builder.history.can_undo(), "a step back from it");
    // An older program's file, whose comment is not UTF-8: read as the Import dialog reads it.
    shelf.hands.app.given("Clay Pot.ydk", b"#created by Jos\xe9\n#main\n900000003\n");
    assert_eq!((shelf.hands.app.builder.name.as_str(), shelf.hands.app.builder.deck.main.len()), ("Clay Pot", 1));
    shelf.hands.app.builder.undo();
    // One with no deck in it takes nobody's place and says why (B870).
    for (file, why) in [
        (&b""[..], "\u{201c}page.ydk\u{201d} holds no cards. Your deck is as it was."),
        (b"<!DOCTYPE html>\n<html>\n", "\u{201c}page.ydk\u{201d} holds no cards: 2 lines in it could not be read."),
    ] {
        shelf.hands.app.given("page.ydk", file);
        shelf.hands.lay_out();
        assert!(shelf.noted(why), "{:?}", shelf.said());
        assert_eq!(shelf.hands.app.builder.name, "Reed Boat");
    }
    // One Notepad saved as "Unicode" is read (B873), with its mark and without.
    let words = "#main\r\n900000003\r\n900000004\r\n";
    let unicode: Vec<u8> = words.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for file in [[&[0xff, 0xfe][..], &unicode].concat(), unicode] {
        shelf.hands.app.given("Notepad.ydk", &file);
        assert_eq!((shelf.hands.app.builder.name.as_str(), shelf.hands.app.builder.deck.main.len()), ("Notepad", 2));
        shelf.hands.app.builder.undo();
    }
    shelf.hands.app.given("notes.txt", b"#main\n900000003\n");
    shelf.hands.lay_out();
    assert!(shelf.noted("That is not a deck file or a picture Neue can read."));
    assert_eq!(shelf.hands.app.builder.name, "Reed Boat");
    shelf.hands.app.builder.selection = None;
    shelf.hands.app.given("a.png", &two_colours(10, 10));
    shelf.hands.lay_out();
    assert!(shelf.noted("Point at a card, then drop the picture"), "{:?}", shelf.said());
}

#[test]
fn a_deck_past_every_code_leaves_its_notes_behind_and_says_so() {
    let mut r = 7_u64;
    let mut word = || {
        r = r.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        format!("{:x}", r >> 8)
    };
    let words = (0..4_000).map(|_| word()).collect::<String>();
    let mut shelf = Shelf::with(Form::Desk, (1920, 1080), 1.0, |hands| {
        let mut deck = stored("n", "Long", Deck { main: ids(hands, &[0]), ..Deck::default() }, NOW);
        let payload = json::parse_strict(&format!(r#"{{"notes":"{words}"}}"#)).expect("a payload");
        deck.extended = payload.as_object().cloned();
        vec![deck]
    });
    shelf.act("export", "n");
    shelf.click("menu:export:qr");
    assert!(shelf.noted("Too much even for 24 codes: ") && shelf.noted(" stayed behind."), "{:?}", shelf.said());
}

#[test]
fn the_tag_kept_to_is_the_one_in_medium_over_the_list() {
    let mut shelf = Shelf::desk();
    let (all, one) = (weight(&mut shelf, "All"), weight(&mut shelf, "Monster-heavy"));
    shelf.click("decks:strip:0");
    shelf.point((1000.0, 1000.0));
    shelf.hands.lay_out();
    assert!(weight(&mut shelf, "All") < all && weight(&mut shelf, "Monster-heavy") > one);
}

#[test]
fn a_phones_tags_are_one_line_a_finger_runs_along_and_a_tap_still_keeps_to_one() {
    // Archetypes enough that the tags are wider than the phone.
    let archetypes = |hands: &Hands| {
        let deck = |i: usize| {
            let main = vec![ids(hands, &[i])[0]; 12];
            stored(&format!("d{i}"), &format!("Deck {i}"), Deck { main, ..Deck::default() }, NOW)
        };
        (0..8).map(deck).collect()
    };
    let mut shelf = Shelf::with(Form::Phone { tall: true }, (720, 1560), 2.0, archetypes);
    let mut pool = shelf.hands.app.builder.cards.cards().to_vec();
    for (i, card) in pool.iter_mut().enumerate() {
        card.archetype = Some(format!("Archetype {i}"));
    }
    shelf.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(pool));
    shelf.hands.app.with(|library: &mut Library, app| library.read(app));
    shelf.hands.lay_out();
    let tags = |shelf: &Shelf| shelf.hands.app.held::<Library>().expect("the library").all_tags().len();
    assert!(tags(&shelf) > 5, "{} tags", tags(&shelf));
    let line = shelf.at("decks:all").1;
    let last = format!("decks:strip:{}", tags(&shelf) - 1);
    let shown = |shelf: &Shelf, name: &str| {
        let r = shelf.hands.page.press_at(name);
        r.is_some_and(|r| r[0] < r[2] && (f32::midpoint(r[1], r[3]) - line).abs() < 1.0)
    };
    assert!(!shown(&shelf, &last), "it is past the edge");
    // Down the line does nothing to it; along it, it follows the finger to its end and no further.
    shelf.hands.drag((600.0, line), (600.0, line + 200.0), 5);
    assert!(!shown(&shelf, &last));
    for _ in 0..6 {
        shelf.hands.drag((700.0, line), (20.0, line), 8);
    }
    assert!(shown(&shelf, &last) && !shown(&shelf, "decks:all"));
    let r = shelf.hands.page.press_at(&last).expect("the last");
    assert!(r[2] <= 720.0 - 31.0, "its end is the margin's: {r:?}");
    assert!(shelf.hands.app.held::<Library>().expect("the library").tag.is_none(), "a run is not a tap");
    shelf.hands.tap(shelf.at(&last));
    assert!(shelf.hands.app.held::<Library>().expect("the library").tag.is_some());
}

#[test]
fn a_deck_changed_long_ago_is_dated_where_the_device_is() {
    let mut shelf = Shelf::desk();
    let says = |shelf: &Shelf, words: &str| shelf.hands.page.readings().iter().any(|r| r.value.contains(words));
    // 14:13 by UTC.
    assert!(says(&shelf, "2026-08-22"));
    shelf.hands.app.zone = |_| 10 * HOUR;
    shelf.hands.lay_out();
    assert!(says(&shelf, "2026-08-23") && !says(&shelf, "2026-08-22"));
    assert!(says(&shelf, "5m ago"), "how long ago is no day");
}

/// Sixty decks, every second one with five tags, in a window of `form`.
fn sixty(form: Form, size: (i32, i32), density: f32, letters: f32) -> Shelf {
    let mut shelf = Shelf::with(form, size, density, |hands| {
        let (a, b, x) = (ids(hands, &[0]), ids(hands, &[1]), ids(hands, &[2, 3]));
        (0..60)
            .map(|n| {
                let deck = if n % 2 == 0 {
                    let main = a.iter().cycle().take(6).chain(b.iter().cycle().take(6)).copied().collect();
                    Deck { main, extra: vec![x[0], x[0], x[1], x[1]], ..Deck::default() }
                } else {
                    Deck { main: a.clone(), ..Deck::default() }
                };
                stored(&format!("d{n}"), &format!("Deck {n}"), deck, NOW - n)
            })
            .collect()
    });
    let mut cards = shelf.hands.app.builder.cards.cards().to_vec();
    cards[0].archetype = Some("Made-up archetype".into());
    cards[1].archetype = Some("Made-up others".into());
    cards[2].frame_type = "fusion".into();
    cards[3].frame_type = "xyz".into();
    shelf.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards));
    neue_pages::library::reread(&mut shelf.hands.app);
    shelf.hands.app.font_scale = letters;
    shelf.hands.lay_out();
    shelf
}

/// The rows out of sight are only their height, so it has to be the one they are drawn at (B958; critic A's).
#[test]
fn a_row_stands_where_it_stands_however_far_the_list_is_scrolled() {
    let mut bad = Vec::new();
    for (form, size, density) in [
        (Form::Phone { tall: true }, (720, 1560), 2.0),
        (Form::Phone { tall: false }, (1560, 720), 2.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Tablet, (1600, 2560), 2.0),
        (Form::Desk, (1000, 720), 1.0),
        (Form::Desk, (1300, 900), 1.0),
        (Form::Desk, (1920, 1080), 1.0),
    ] {
        for letters in [1.0_f32, 1.3] {
            let mut shelf = sixty(form, size, density, letters);
            let lists = shelf.hands.page.targets("scroll:");
            let list = lists.into_iter().find(|(name, _)| name.contains("decks")).expect("a list").0;
            let most = shelf.hands.page.scroll(&list).expect("scrolls").1;
            let mut stood = std::collections::BTreeMap::new();
            let mut worst = 0;
            for by in (0..=most).step_by(300) {
                shelf.hands.app.scrolls.insert(list.clone(), by as f32);
                shelf.hands.lay_out();
                let now = shelf.hands.page.scroll(&list).expect("scrolls").1;
                for n in 0..60 {
                    if let Some(row) = shelf.hands.page.whole(&format!("decks:row:d{n}")) {
                        let y = row[1] as i32 + by.min(now);
                        worst = worst.max((y - *stood.entry(n).or_insert(y)).abs());
                    }
                }
            }
            assert_eq!(stood.len(), 60, "every row was seen");
            if worst > 1 {
                bad.push((format!("{form:?} {size:?} {letters}"), worst));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// On an upright tablet More stood on the tags, and neither could be read (B968).
#[test]
fn a_tablet_s_more_stands_beside_the_tags() {
    for letters in [1.0_f32, 1.3] {
        let shelf = sixty(Form::Tablet, (1600, 2560), 2.0, letters);
        let more = shelf.hands.page.press_at("decks:more:d0").expect("More");
        let tags = ["Made-up archetype", "Made-up others", "Fusion", "Xyz", "Monster-heavy"];
        let texts = shelf.hands.page.readings();
        let on = |r: &[f32; 4]| r[0] < more[2] && more[0] < r[2] && r[1] < more[3] && more[1] < r[3];
        let under: Vec<&str> = texts
            .iter()
            .filter(|r| tags.contains(&r.value.as_str()) && on(&r.exact))
            .map(|r| r.value.as_str())
            .collect();
        assert!(under.is_empty(), "letters {letters}: {under:?} under {more:?}");
    }
}
