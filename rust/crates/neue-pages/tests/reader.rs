//! The guide's reader pressed as a window presses it, over a made-up guide in a data folder of its own: what each press, key
//! and turn of the wheel does is what Kotlin's does (`BookReader.kt`).

use neue_pages_common as common;

use common::hands::Hands;
use neue_core::ai::report::book::book_notes;
use neue_core::ai::report::book::book_suggestions::{self, BookSuggestions, writer};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::own_words;
use neue_core::kotlinx;
use neue_core::model::card::{BanStatus, Card};
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::Role;
use neue_kit::reader::{Does, Said, What};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::faces::Faces;
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::reader::exports;
use neue_pages::reader::page::{self, CONTENTS, LIST, SHEET};
use neue_pages::reader::shelf::{self, Books};
use neue_pages::reader::suggestions;
use neue_pages::shell::PageId;
use neue_parity::hurt::{self, Dice};
use neue_profile::DataRoot;
use tempfile::TempDir;

/// The made-up guide's text.
const GUIDE: &str = include_str!("../../../../fixtures/ui/reader/guide.json");

/// A small picture for a card that has none here.
const PICTURE: &[u8] = include_bytes!("../../../../fixtures/ui/builder/art/900000006.png");

/// The guide of the deck on the builder, open in a window.
struct Reading {
    hands: Hands,
    deck: String,
    dir: TempDir,
}

impl Reading {
    fn new(form: Form, (width, height): (i32, i32), density: f32, guide: Option<&str>) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut hands = Hands::new(form, width, height, density);
        hands.app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
        hands.app.folder = Some(root);
        library::save_builder(&mut hands.app).expect("the deck is saved");
        let deck = hands.app.builder.deck_id.clone().expect("a kept deck");
        if let Some(guide) = guide {
            shelf::write(&hands.app, &guide_book::path(&deck), guide).expect("the guide is written");
        }
        let mut reading = Reading { hands, deck, dir };
        reading.open();
        reading
    }

    fn desk() -> Self {
        Self::new(Form::Desk, (1920, 1080), 1.0, Some(GUIDE))
    }

    fn phone() -> Self {
        Self::new(Form::Phone { tall: true }, (720, 1560), 2.0, Some(GUIDE))
    }

    fn open(&mut self) {
        page::open(&mut self.hands.app, None);
        self.settle();
    }

    /// The window laid out until nothing more of it changes.
    fn settle(&mut self) {
        for _ in 0..3 {
            self.hands.lay_out();
        }
    }

    fn at(&self, name: &str) -> (f32, f32) {
        let r = self.hands.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name} to press"));
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
    }

    fn has(&self, name: &str) -> bool {
        self.hands.page.press_at(name).is_some()
    }

    fn click(&mut self, name: &str) {
        let at = self.at(name);
        self.hands.dispatch(Input::Moved(at.0, at.1));
        self.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        self.hands.clock += 40;
        self.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        self.settle();
    }

    /// Gone to by the contents' own row.
    fn go(&mut self, id: &str) {
        self.hands.app.with(|books: &mut Books, _| books.jump = Some(id.to_string()));
        self.settle();
    }

    fn wheel(&mut self, notches: f32) {
        let (width, height) = self.hands.size;
        self.hands.dispatch(Input::Moved(width as f32 * 0.6, height as f32 * 0.6));
        self.hands.dispatch(Input::Wheel(turned(notches)));
        self.settle();
    }

    fn key(&mut self, key: &str) {
        self.hands.dispatch(Input::Key(key, false, false, false));
        self.settle();
    }

    fn typed(&mut self, words: &str) {
        self.hands.typed(words);
        self.settle();
    }

    /// What is read, of what is in sight.
    fn said(&self) -> Vec<String> {
        let shows = |r: &neue_kit::layout::Reading| r.exact[0] < r.exact[2] && r.exact[1] < r.exact[3];
        self.hands.page.readings().into_iter().filter(shows).map(|r| r.value).collect()
    }

    fn says(&self, words: &str) -> bool {
        self.said().iter().any(|said| said == words)
    }

    fn mentions(&self, words: &str) -> bool {
        self.said().iter().any(|said| said.contains(words))
    }

    fn down(&self) -> i32 {
        self.hands.app.scrolled(LIST)
    }

    fn marks(&self) -> book_notes::BookNotes {
        shelf::marks(&self.hands.app, &self.deck)
    }

    fn file(&self, path: &str) -> String {
        shelf::read(&self.hands.app, path).expect("the file")
    }

    /// The names of the pictures' places to touch, of `kind`.
    fn tags(&self, kind: &str) -> Vec<String> {
        let all = self.hands.page.presses().into_iter().map(|(press, _)| press.name.clone());
        all.filter(|n| n.starts_with("reader:tag:") && n.split_once('|').is_some_and(|(_, t)| t.starts_with(kind)))
            .collect()
    }
}

/// The wheel turned `notches` down the page.
fn turned(notches: f32) -> Wheel {
    Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 }
}

fn guide() -> GuideBook {
    guide_book::read(Some(GUIDE)).expect("the made-up guide").with_ids()
}

// ---- opening, and where it is left -----------------------------------------------------------------------------------

#[test]
fn it_opens_from_the_builder_s_guide_and_from_decks_and_stands_over_the_window() {
    let mut reading = Reading::desk();
    assert!(reading.says("Lantern Parade") && reading.says("Contents"));
    reading.click(page::CLOSE);
    assert!(!reading.hands.app.dialog_open());
    reading.click("action:guide");
    assert!(reading.has(page::CLOSE));
    reading.click(page::CLOSE);
    reading.hands.dispatch(Input::Key("k", true, false, false));
    reading.typed("handbook");
    reading.key("enter");
    assert!(reading.has(page::CLOSE), "the palette's own row");
    reading.click(page::CLOSE);
    reading.hands.app.go(PageId::Decks, None);
    reading.hands.dispatch(Input::Tick);
    reading.settle();
    assert!(reading.says("Guide \u{b7} 4 chapters"), "{:?}", reading.said());
    let row = format!("decks:guide:{}", reading.deck);
    reading.click(&row);
    assert!(reading.has(page::CLOSE));
}

#[test]
fn a_guide_opens_again_where_it_was_left() {
    let mut reading = Reading::desk();
    reading.wheel(14.0);
    reading.wheel(3.0);
    let down = reading.down();
    assert!(down > 1_000, "{down}");
    reading.click(page::CLOSE);
    reading.open();
    assert_eq!(reading.down(), down);
}

#[test]
fn the_place_is_kept_when_the_window_and_the_words_change_size() {
    let mut reading = Reading::desk();
    reading.go("against/claim");
    let claim = |reading: &Reading| {
        let at = reading.hands.page.whole("reader:marks:against/claim").expect("the claim's marks");
        assert!(at[3] > 0.0 && at[3] < reading.hands.size.1 as f32, "{at:?}");
    };
    claim(&reading);
    for size in [(1_100, 900), (700, 1_000), (1_920, 1_080)] {
        reading.hands.size = size;
        reading.settle();
        claim(&reading);
    }
    reading.hands.app.font_scale = 1.4;
    reading.settle();
    claim(&reading);
}

/// A link followed in the very step the window changes size stands where the same link does once the size has settled.
#[test]
fn a_place_gone_to_as_the_window_changes_size_is_the_place_it_is_at_that_size() {
    let guide = guide();
    let sections = guide.chapters.iter().flat_map(|c| c.sections.iter().map(|s| s.id.clone()));
    let places: Vec<String> = guide.chapters.iter().map(|c| c.id.clone()).chain(sections).collect();
    assert!(places.len() > 5);
    let (mut once, mut after) = (Reading::desk(), Reading::desk());
    for size in [(1_100, 900), (420, 900), (1_920, 1_080), (700, 1_000)] {
        for place in &places {
            for reading in [&mut once, &mut after] {
                reading.hands.size = (1_366, 768);
                reading.go(&places[0]);
            }
            once.hands.size = size;
            once.go(place);
            after.hands.size = size;
            after.settle();
            after.go(place);
            assert_eq!(once.down(), after.down(), "{place} at {size:?}");
        }
    }
}

#[test]
fn only_the_rows_in_sight_are_made() {
    let mut book = guide();
    let chapter = book.chapters[0].clone();
    for i in 0..60 {
        let mut next = chapter.clone();
        next.id = format!("more-{i}");
        for section in &mut next.sections {
            section.id = format!("{}-{i}", section.id);
        }
        book.chapters.push(next);
    }
    let long = guide_book::write(&book).expect("a long guide");
    let long = guide_book::read(Some(&long)).map(|b| guide_book::write(&b.with_ids()).expect("ids")).expect("a guide");
    let mut reading = Reading::new(Form::Desk, (1_920, 1_080), 1.0, Some(&long));
    reading.wheel(400.0);
    let marks = reading.hands.page.targets("reader:marks:").len();
    assert!((1..12).contains(&marks), "{marks} rows");
    assert!(reading.down() > 30_000, "{}", reading.down());
}

/// The wheel turned down to the guide's end and up to its cover, at a desk and on a phone: no turn goes the other way.
fn read_through(book: &GuideBook, what: &str) {
    let text = guide_book::write(book).expect("a guide");
    for (form, size, density) in [(Form::Desk, (1_920, 1_080), 1.0), (Form::Phone { tall: true }, (720, 1_560), 2.0)] {
        let mut reading = Reading::new(form, size, density, Some(&text));
        for way in [5.0, -5.0] {
            let mut stood = reading.down();
            for turn in 0.. {
                reading.wheel(way);
                let now = reading.down();
                let on = (now - stood) as f32 * way;
                assert!(on >= 0.0 && turn < 2_000, "{what}, {form:?}, turn {turn} by {way}: from {stood} to {now}");
                if now == stood {
                    break;
                }
                stood = now;
            }
            assert!(if way > 0.0 { stood > 8_000 } else { stood == 0 }, "{what}, {form:?}: {stood}");
        }
    }
}

/// The reader goes by the names of its rows, and a guide may give two of them one: a chapter copied with its blocks' ids, or one called as
/// the cover or the glossary is (B1639).
#[test]
fn a_guide_is_read_to_its_end_and_back_whatever_its_parts_are_called() {
    read_through(&guide(), "the made-up guide");
    let mut copied = guide();
    for i in 0..6 {
        let mut next = copied.chapters[0].clone();
        next.id = format!("more-{i}");
        copied.chapters.push(next);
    }
    read_through(&copied, "chapters alike");
    for (name, sections) in [("Cover", ["Head", "Contents"]), ("Glossary", ["0", "1"])] {
        let mut called = guide();
        let chapter = &mut called.chapters[1];
        (chapter.id, chapter.title) = (String::new(), name.to_string());
        for (section, title) in chapter.sections.iter_mut().zip(sections) {
            (section.id, section.title) = (String::new(), title.to_string());
        }
        read_through(&called.with_ids(), name);
    }
}

#[test]
fn nothing_asks_for_a_frame_while_nothing_moves() {
    let mut reading = Reading::desk();
    reading.go("lines/first");
    assert_eq!(reading.hands.shell.wakes(&reading.hands.app, reading.hands.clock).filter(|at| *at < i64::MAX), None);
}

// ---- the contents ----------------------------------------------------------------------------------------------------

#[test]
fn the_contents_come_with_the_first_chapter_and_say_where_it_is() {
    let mut reading = Reading::desk();
    assert!(!reading.has("reader:go:lines"), "the cover has the window");
    reading.go("lines/odds");
    assert!(reading.has("reader:go:lines/numbers") && !reading.has("reader:go:start/idea"));
    assert!(reading.says("02/04"), "{:?}", reading.said());
    reading.click("reader:go:against");
    assert!(reading.says("03/04"));
    // Closed they stay closed, and the page has the middle.
    reading.click(page::INDEX);
    assert!(!reading.has("reader:go:lines"));
}

#[test]
fn a_phone_s_contents_stand_over_the_page_and_go_with_the_press() {
    let mut reading = Reading::phone();
    reading.click(page::INDEX);
    assert!(reading.has("reader:go:against"));
    reading.key("escape");
    assert!(!reading.has("reader:go:against") && reading.has(page::CLOSE));
    reading.click(page::INDEX);
    reading.click("reader:go:against");
    assert!(!reading.has("reader:go:against") && reading.down() > 0);
}

#[test]
fn a_finger_along_the_contents_never_moves_the_page_under_them() {
    let mut reading = Reading::phone();
    reading.go("lines/one");
    let was = reading.down();
    reading.click(page::INDEX);
    // They all fit, so there is nothing of them to scroll; and the veil beside them is no way to the page either.
    for x in [300.0, 700.0] {
        reading.hands.drag((x, 1_300.0), (x, 700.0), 10);
        reading.hands.wait(1_500);
        assert_eq!(reading.down(), was, "from {x}");
    }
}

#[test]
fn a_search_finds_words_and_enter_goes_to_the_first() {
    let mut reading = Reading::desk();
    reading.click(page::INDEX);
    reading.click("reader:find");
    reading.typed("shuffle well");
    assert!(reading.has("reader:go:against/drill") && !reading.has("reader:go:start"), "{:?}", reading.said());
    reading.key("enter");
    assert!(reading.down() > 0 && !reading.has("reader:clear"));
    reading.click(page::INDEX);
    reading.click(page::INDEX);
    reading.click("reader:find");
    reading.typed("nothing at all");
    assert!(reading.says("No matches"));
    // Esc lets go of what was typed first, and only then of the guide.
    reading.key("escape");
    assert!(!reading.says("No matches") && reading.has(page::CLOSE));
}

// ---- references ------------------------------------------------------------------------------------------------------

#[test]
fn a_reference_opens_on_a_sheet_and_only_continue_here_moves_the_page() {
    let mut reading = Reading::desk();
    reading.go("start/after");
    let was = reading.down();
    let link = reading.tags("link:").into_iter().next().expect("a reference in the words");
    reading.click(&link);
    assert!(reading.has(page::SHEET_GO) && reading.down() == was);
    assert!(reading.says("The lines"), "{:?}", reading.said());
    reading.key("escape");
    assert!(!reading.has(page::SHEET_GO) && reading.down() == was);
    reading.click(&link);
    reading.click(page::SHEET_GO);
    assert!(!reading.has(page::SHEET_GO) && reading.down() > was);
    reading.click(page::RETURN);
    assert_eq!(reading.down(), was);
    assert!(!reading.has(page::RETURN));
}

#[test]
fn a_card_opens_large_with_the_passages_that_name_it_and_one_of_them_is_gone_to() {
    let mut reading = Reading::desk();
    reading.go("start/why");
    let card = reading.tags("entry:").into_iter().next().expect("a card's name in the words");
    reading.click(&card);
    assert!(reading.says("Made-up Lantern") && reading.says("In this guide"), "{:?}", reading.said());
    let last = reading.hands.page.presses().iter().filter(|(p, _)| p.name.starts_with("opened:passage:")).count() - 1;
    let was = reading.down();
    reading.hands.app.scrolls.insert("scroll:dialog:opened".into(), 100_000.0);
    reading.settle();
    reading.click(&format!("opened:passage:{last}"));
    assert!(!reading.has("opened:close") && reading.down() > was);
}

#[test]
fn a_name_rested_on_says_what_it_is_at_the_side_it_is_not_on() {
    let mut reading = Reading::desk();
    reading.go("start/why");
    let card = reading.tags("entry:").into_iter().next().expect("a card's name in the words");
    let at = reading.at(&card);
    reading.hands.dispatch(Input::Moved(at.0, at.1));
    assert!(!reading.says("ATK"));
    reading.hands.wait(299);
    assert!(!reading.says("ATK"));
    reading.hands.wait(1);
    assert!(reading.says("ATK"), "{:?}", reading.said());
    let shown = reading.hands.page.readings().into_iter().find(|r| r.value == "ATK").expect("its attack");
    let middle = reading.hands.size.0 as f32 / 2.0;
    assert_eq!(shown.exact[0] < middle, at.0 > middle, "{:?} for a name at {at:?}", shown.exact);
    reading.hands.dispatch(Input::Moved(2.0, 900.0));
    assert!(!reading.says("ATK"));
}

// ---- what is played with --------------------------------------------------------------------------------------------

#[test]
fn a_line_s_board_goes_a_step_at_a_time_and_its_cards_slide_and_rest() {
    let mut reading = Reading::desk();
    reading.go("lines/first");
    let text = |reading: &Reading| reading.hands.app.held::<Books>().and_then(|b| b.steps.get("lines/first")).copied();
    assert_eq!(text(&reading), None);
    let back = |step: usize| format!("reader:step:{step}/lines/first");
    let last = (0..9).rev().find(|s| reading.has(&back(*s))).expect("a step before the last");
    reading.click(&back(last));
    assert_eq!(text(&reading), Some(last));
    let wakes = |reading: &Reading| reading.hands.shell.wakes(&reading.hands.app, reading.hands.clock);
    assert!(wakes(&reading).is_some(), "the cards are on their way");
    reading.hands.wait(600);
    assert_eq!(wakes(&reading), None, "they have come");
}

#[test]
fn a_forbidden_card_of_a_board_says_so_in_its_corner() {
    let mut reading = Reading::desk();
    let state = &mut reading.hands.app.builder;
    let forbidden = |card: &Card| Card { tcg_ban_status: BanStatus::Forbidden, ..card.clone() };
    let cards = state.cards.cards().iter().map(forbidden).collect();
    state.renew_pool(CardIndex::build(cards));
    // The builder under it has marks of its own, the same wherever the guide is.
    let mut noughts = |at: &str| {
        reading.go(at);
        reading.said().iter().filter(|said| *said == "0").count()
    };
    let bare = noughts("lines/formula");
    assert!(noughts("lines/first") > bare);
}

#[test]
fn a_stepper_shows_one_frame_and_the_odds_another_hand() {
    let mut reading = Reading::desk();
    reading.go("lines/stepper");
    assert!(!reading.has("reader:frame:0/lines/stepper"));
    reading.click("reader:frame:1/lines/stepper");
    assert!(reading.has("reader:frame:0/lines/stepper") && reading.has("reader:frame:2/lines/stepper"));
    reading.go("lines/odds");
    let five = reading.has("reader:five:lines/odds");
    let (six, other) = ("reader:six:lines/odds", "reader:five:lines/odds");
    reading.click(if five { other } else { six });
    assert_eq!(reading.has(other), !five);
}

#[test]
fn a_hand_keeps_its_answer_back_and_the_grade_is_the_person_s() {
    let mut reading = Reading::desk();
    reading.go("against/hands");
    reading.click("reader:answer:0/against/hands");
    reading.click("reader:missed:0/against/hands");
    assert_eq!(reading.marks().of("against/hands").and_then(|m| m.graded(0)), Some(false));
    assert!(reading.says("You missed it"));
    reading.click("reader:again:0/against/hands");
    assert_eq!(reading.marks().of("against/hands").and_then(|m| m.graded(0)), None);
    assert!(reading.has("reader:answer:0/against/hands"));
}

#[test]
fn a_checklist_ticks_and_the_file_says_so() {
    let mut reading = Reading::desk();
    reading.go("against/check");
    let ticks = |reading: &Reading| reading.marks().of("against/check").map(|m| m.ticks.clone()).unwrap_or_default();
    let second = "reader:tag:against/check|check:1";
    reading.click(second);
    assert_eq!(ticks(&reading), [1]);
    reading.click(second);
    assert!(ticks(&reading).is_empty());
}

// ---- the person's marks ----------------------------------------------------------------------------------------------

#[test]
fn marks_come_out_as_the_pointer_passes_and_a_note_is_kept() {
    let mut reading = Reading::desk();
    reading.go("start/why");
    assert!(!reading.has("reader:note:start/why"));
    let marks = reading.hands.page.whole("reader:marks:start/why").expect("the marks' room");
    reading.hands.dispatch(Input::Moved(marks[0] + 40.0, marks[3] - 4.0));
    assert!(reading.has("reader:note:start/why"), "under the paragraph");
    reading.hands.dispatch(Input::Moved(1.0, 1.0));
    assert!(!reading.has("reader:note:start/why"), "passed by");
    assert!(marks[3] - marks[1] > 2.0 * 24.0, "the paragraph is in the marks' room: {marks:?}");
    reading.hands.dispatch(Input::Moved(marks[0] + 40.0, marks[1] + 6.0));
    assert!(reading.has("reader:note:start/why"), "on the paragraph's own words");
    reading.click("reader:highlight:on/start/why");
    assert!(reading.marks().of("start/why").is_some_and(|m| m.highlight));
    reading.click("reader:note:start/why");
    reading.typed("Say it aloud");
    reading.click("reader:note-keep");
    assert_eq!(reading.marks().of("start/why").map(|m| m.note.clone()), Some("Say it aloud".into()));
    reading.click("reader:note:start/why");
    reading.click("reader:note-remove");
    assert_eq!(reading.marks().of("start/why").map(|m| m.note.clone()), Some(String::new()));
}

#[test]
fn a_note_half_written_is_there_again_however_the_reader_was_left() {
    let mut reading = Reading::phone();
    let field = "reader:note-field:start/why";
    let written = |reading: &Reading, words: &str| reading.has(field) && reading.said().iter().any(|s| s == words);
    reading.go("start/why");
    reading.click("reader:note:start/why");
    reading.typed("Say it");
    // Back closes the guide, and × does.
    assert!(reading.hands.shell.back(&mut reading.hands.app));
    reading.settle();
    assert!(!reading.has(page::CLOSE));
    reading.open();
    assert!(written(&reading, "Say it"), "{:?}", reading.said());
    // A press on it, and it is written on.
    reading.click(field);
    reading.typed(" aloud");
    reading.click(page::CLOSE);
    reading.open();
    assert!(written(&reading, "Say it aloud"), "{:?}", reading.said());
    // The search takes the keys, and another note is begun: neither takes it.
    reading.click(field);
    reading.click(page::INDEX);
    reading.click("reader:find");
    reading.typed("lantern");
    assert!(reading.hands.shell.back(&mut reading.hands.app) && reading.hands.shell.back(&mut reading.hands.app));
    reading.settle();
    assert!(written(&reading, "Say it aloud"), "{:?}", reading.said());
    reading.go("start/tip");
    reading.click("reader:note:start/tip");
    reading.typed("Another");
    reading.go("start/why");
    assert!(written(&reading, "Say it aloud"), "{:?}", reading.said());
    // Each is kept, or let go of, by its own words, and is not there after that.
    reading.click("reader:note-of:start/why|reader:note-keep");
    assert_eq!(reading.marks().of("start/why").map(|m| m.note.clone()), Some("Say it aloud".into()));
    reading.go("start/tip");
    assert!(reading.says("Another"), "{:?}", reading.said());
    reading.click("reader:note-of:start/tip|reader:note-cancel");
    assert!(reading.marks().of("start/tip").is_none());
    reading.click(page::CLOSE);
    reading.open();
    assert!(!reading.has(field) && !reading.has("reader:note-field:start/tip"));
}

#[test]
fn the_paper_of_the_running_head_presses_nothing_and_scrolls() {
    let mut reading = Reading::phone();
    reading.go("start/why");
    // Until a card named in the words lies under the head, beside its words.
    let mut under = None;
    for _ in 0..40 {
        reading.hands.drag((360.0, 1_000.0), (360.0, 970.0), 10);
        reading.hands.wait(1_500);
        let presses = reading.hands.page.presses();
        let named = presses.iter().filter(|(p, _)| p.name.contains("start/why|") || p.name.contains("start/tip|card"));
        let hidden = named.map(|(_, r)| *r).find(|r| r[1] >= 100.0 && r[3] <= 240.0 && r[2] - r[0] > 20.0);
        if let Some(r) = hidden {
            under = Some((f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
            break;
        }
    }
    let under = under.expect("a name under the head");
    let was = reading.down();
    reading.hands.tap(under);
    reading.settle();
    assert!(reading.has("reader:note:start/tip") && !reading.says("In this guide"), "a press through the head");
    assert_eq!(reading.down(), was);
    reading.hands.drag(under, (under.0, under.1 + 300.0), 10);
    assert!(reading.down() < was, "a finger begun on the head still scrolls the guide");
}

#[test]
fn each_note_half_written_keeps_its_own_words_and_its_own_guide() {
    let mut reading = Reading::phone();
    let other = "another-deck";
    shelf::write(&reading.hands.app, &guide_book::path(other), GUIDE).expect("the other guide is written");
    for (block, words) in [("start/why", "The first"), ("start/tip", "The second")] {
        reading.go(block);
        reading.click(&format!("reader:note:{block}"));
        reading.typed(words);
    }
    // One opened and left with nothing written in it.
    reading.go("start/lesson");
    reading.click("reader:note:start/lesson");
    reading.click(page::CLOSE);
    // The other deck's guide has the same blocks, and none of these.
    page::open(&mut reading.hands.app, Some(other));
    reading.settle();
    for block in ["start/why", "start/tip", "start/lesson"] {
        reading.go(block);
        assert!(!reading.has(&format!("reader:note-field:{block}")), "{block} in another deck's guide");
    }
    reading.click(page::CLOSE);
    reading.open();
    reading.go("start/lesson");
    assert!(!reading.has("reader:note-field:start/lesson"), "nothing was written there");
    // The second is taken up first: its own words go on, and the first's stay.
    reading.go("start/tip");
    reading.click("reader:note-field:start/tip");
    reading.typed(" on");
    reading.click("reader:note-keep");
    reading.go("start/why");
    reading.click("reader:note-of:start/why|reader:note-keep");
    let kept = |block: &str| reading.marks().of(block).map(|m| m.note.clone());
    assert_eq!(kept("start/why"), Some("The first".into()));
    assert_eq!(kept("start/tip"), Some("The second on".into()));
    assert_eq!(kept("start/lesson"), None);
    assert_eq!(shelf::marks(&reading.hands.app, other).of("start/why"), None);
}

#[test]
fn a_note_begun_on_a_sheet_is_gone_on_with_on_the_page() {
    let mut reading = Reading::phone();
    reading.go("start/after");
    let link = reading.tags("link:").into_iter().next().expect("a reference in the words");
    reading.click(&link);
    reading.click("reader:note:lines/formula");
    reading.typed("By heart");
    assert!(reading.hands.shell.back(&mut reading.hands.app));
    reading.settle();
    // The keys went with the sheet: what is typed now is no part of a note out of sight.
    reading.typed("x");
    reading.go("lines/formula");
    assert!(reading.has("reader:note-field:lines/formula") && reading.says("By heart"), "{:?}", reading.said());
}

/// Whether what is called `name` stands whole in the window over a soft keyboard `ime` dp high, under the reader's bar.
fn clear(reading: &Reading, name: &str, ime: f32) -> bool {
    let hands = &reading.hands;
    let (density, foot) = (hands.kit.density, hands.size.1 as f32 - ime * hands.kit.density);
    let whole = hands.page.whole(name).filter(|r| r[1] >= 48.0 * density && r[3] <= foot);
    whole.is_some() && hands.page.press_at(name).is_some_and(|r| Some(r) == whole)
}

fn keyboard(reading: &mut Reading, dp: f32) {
    reading.hands.app.ime = (dp * reading.hands.kit.density) as i32;
    reading.settle();
}

fn turn(reading: &mut Reading) {
    let (width, height) = reading.hands.size;
    reading.hands.size = (height, width);
    reading.hands.app.builder.form = Form::Phone { tall: width > height };
    reading.settle();
}

#[test]
fn what_a_finger_writes_stands_over_the_keyboard_whichever_way_the_phone_is() {
    let mut reading = Reading::phone();
    for block in ["start/tip", "start/lesson", "lines/caption", "against/term"] {
        keyboard(&mut reading, 0.0);
        reading.go(block);
        // Low on the screen, where the keyboard comes.
        reading.hands.drag((360.0, 500.0), (360.0, 1_000.0), 10);
        reading.hands.wait(1_500);
        let note = format!("reader:note:{block}");
        if !reading.has(&note) {
            reading.go(block);
        }
        reading.click(&note);
        let field = format!("reader:note-field:{block}");
        keyboard(&mut reading, 300.0);
        assert!(clear(&reading, &field, 300.0), "{block}: as the keyboard comes");
        reading.typed("Said here");
        assert!(clear(&reading, &field, 300.0), "{block}: as it is written");
        keyboard(&mut reading, 0.0);
        turn(&mut reading);
        keyboard(&mut reading, 220.0);
        assert!(clear(&reading, &field, 220.0), "{block}: lying down");
        reading.typed(" too");
        keyboard(&mut reading, 0.0);
        turn(&mut reading);
        keyboard(&mut reading, 300.0);
        assert!(clear(&reading, &field, 300.0), "{block}: upright again");
        assert_eq!(reading.hands.shell.field(&reading.hands.app), Some("Said here too"));
        // And it may be read away from.
        reading.hands.drag((360.0, 800.0), (360.0, 400.0), 10);
        reading.hands.wait(1_500);
        let there = reading.down();
        reading.settle();
        assert_eq!(reading.down(), there, "{block}: held where it was");
        reading.click("reader:close");
        reading.open();
    }
}

#[test]
fn the_foot_of_the_guide_is_reached_with_the_keyboard_out() {
    let mut reading = Reading::phone();
    let foot = |reading: &mut Reading| {
        for _ in 0..60 {
            reading.hands.drag((360.0, 800.0), (360.0, 200.0), 10);
            reading.hands.wait(1_500);
        }
        reading.down()
    };
    let without = foot(&mut reading);
    keyboard(&mut reading, 300.0);
    // The same last line at the foot of a list 300 dp shorter.
    assert_eq!(foot(&mut reading), without + 600);
}

#[test]
fn a_passage_s_editor_keeps_its_field_over_the_keyboard_lying_down() {
    let mut reading = writing(Reading::phone());
    reading.go("start/why");
    reading.click("reader:words:start/why/0");
    reading.click("editor:field:text");
    turn(&mut reading);
    keyboard(&mut reading, 220.0);
    let caret = reading.hands.page.caret_in();
    assert!(!caret.is_empty(), "no caret");
    let shows = |reading: &Reading| {
        let r = reading.hands.page.press_at("editor:field:text").unwrap_or_default();
        r[3] - r[1]
    };
    assert!(shows(&reading) >= 40.0, "{} px of the field", shows(&reading));
    reading.typed("Said lying down. ");
    assert!(shows(&reading) >= 40.0);
    // What stands round it is reached by scrolling, and all of it by putting the keyboard away.
    keyboard(&mut reading, 0.0);
    assert!(reading.has("editor:save") && reading.has("editor:cancel"));
}

#[test]
fn a_section_of_no_title_has_its_edit_above_its_first_words_and_not_on_them() {
    const UNTITLED: &str = r#"{"title":"Lanterns","chapters":[{"id":"one","title":"One","sections":[
        {"id":"one/only","title":"","blocks":[{"type":"text","id":"one/only/1","text":"Light the first lantern."}]}]}]}"#;
    let mut reading = Reading::new(Form::Desk, (1920, 1080), 1.0, Some(UNTITLED));
    reading.click("reader:edit");
    let section = reading.hands.page.whole("reader:words:one/only/0").expect("its edit");
    let words = reading.hands.page.whole("reader:words:one/only/1/0").expect("its words");
    assert!(section[3] <= words[1] && section[3] - section[1] >= 32.0, "no room under it: {section:?}, {words:?}");
}

#[test]
fn a_suggestion_half_written_is_there_again_however_the_reader_was_left() {
    let mut reading = marking(Reading::phone());
    let other = "another-deck";
    shelf::write(&reading.hands.app, &guide_book::path(other), GUIDE).expect("the other guide is written");
    let (change, rename) = ("change|start|start/idea|start/why", "rename|start|start/deck");
    reading.click(page::INDEX);
    if !reading.has(&format!("suggest:ask:{rename}")) {
        reading.click(page::INDEX);
    }
    reading.click(&format!("suggest:ask:{rename}"));
    reading.click(&format!("suggest:field:{rename}"));
    reading.typed("Forty ");
    reading.click(page::INDEX);
    reading.go("start/why");
    reading.click(&format!("suggest:ask:{change}"));
    reading.click(&format!("suggest:field:{change}"));
    reading.typed("Plainer");
    let before = reading.suggestions();
    reading.click(page::CLOSE);
    page::open(&mut reading.hands.app, Some(other));
    reading.settle();
    let mut reading = marking(reading);
    reading.click(page::INDEX);
    reading.go("start/why");
    assert!(!reading.has(&format!("suggest:field:{change}")), "in another deck's guide");
    reading.click(page::CLOSE);
    reading.open();
    let mut reading = marking(reading);
    assert_eq!(reading.suggestions(), before, "nothing of it is kept by itself");
    assert!(reading.has(&format!("suggest:field:{rename}")), "the title");
    reading.click(page::INDEX);
    reading.go("start/why");
    assert!(reading.has(&format!("suggest:field:{change}")) && reading.says("Plainer"), "{:?}", reading.said());
    reading.click(&format!("suggest:keep:{change}"));
    assert!(reading.suggestions().items.iter().any(|s| s.text == "Plainer"));
}

/// A pass, First, with a comment of the person's on `start/why` and one there that the writer declined.
fn begun(reading: &mut Reading) {
    let doc = r#"{"version":1,"passes":[{"id":"p","name":"First","at":1,"savedAt":1}],"items":[
        {"id":"s","pass":"p","kind":"comment","target":T,"text":"Is it?","at":1},
        {"id":"d","pass":"p","kind":"comment","target":T,"text":"And this?","at":1,"thread":[
        {"text":"It is.","at":2,"by":"ai","kind":"declined","name":"Ai"}]}]}"#;
    let id = Reading::block("start/why");
    let mut parts = id.split('|');
    let mut next = || parts.next().expect("a part");
    let target = format!(r#"{{"chapter":"{}","section":"{}","block":"{}"}}"#, next(), next(), next());
    let path = book_suggestions::path(&reading.deck);
    shelf::write(&reading.hands.app, &path, &doc.replace('T', &target)).expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
}

/// Critic A's must on B844: whatever keeps the words from the file, they stay in their field and can be kept again.
#[test]
fn what_is_written_for_a_suggestion_is_let_go_only_once_the_file_has_it() {
    let block = Reading::block("start/why");
    let of = |what: &str| format!("{what}|{block}");
    let keys = [
        "pass".to_string(),
        "rename|start".to_string(),
        of("comment"),
        of("change"),
        of("delete"),
        "reply|s".to_string(),
        "edit|s".to_string(),
        "reopen|d".to_string(),
    ];
    for key in keys {
        let mut reading = Reading::desk();
        begun(&mut reading);
        let mut reading = marking(reading);
        reading.go("start/why");
        reading.over(if key == "rename|start" { "start" } else { &block });
        reading.click(&format!("suggest:ask:{key}"));
        let (field, keep) = (format!("suggest:field:{key}"), format!("suggest:keep:{key}"));
        reading.click(&field);
        reading.typed("Second words");
        let file = reading.hands.app.folder.as_ref().expect("a folder").clone();
        let at = format!("ai/{}", book_suggestions::path(&reading.deck));
        let guides = reading.dir.path().join("data/ai/guides");
        let aside = guides.with_file_name("aside");
        let before = file.read(&at).expect("the file");
        let mut tried = |why: &str, said: &str| {
            reading.click(&keep);
            let there = reading.said().iter().any(|words| words.ends_with("Second words"));
            assert!(reading.has(&field) && there, "{key}, {why}: {:?}", reading.said());
            assert!(reading.said().iter().any(|words| words.contains(said)), "{key}, {why}: {:?}", reading.said());
        };
        file.write(&at, &[0xff, 0xfe]).expect("written");
        tried("out of reach", "could not be read just now");
        file.write(&at, b"spoilt").expect("written");
        tried("unknown", "cannot be read by this version of Neue");
        file.write(&at, &before).expect("written");
        std::fs::rename(&guides, &aside).expect("aside");
        std::fs::write(&guides, "in the way").expect("written");
        // With the folder gone so is the suggestion that a reply, an edit or a reopening is about, which is said first.
        let about = ["reply", "edit", "reopen"].iter().any(|what| key.starts_with(what));
        tried("not written", if about { "was taken back meanwhile" } else { "could not be saved" });
        std::fs::remove_file(&guides).expect("away");
        std::fs::rename(&aside, &guides).expect("back");
        assert_eq!(file.read(&at).expect("the file"), before, "{key}");
        reading.click(&keep);
        assert!(!reading.has(&field), "{key}");
        let kept = book_suggestions::write(&reading.suggestions()).expect("written");
        assert_eq!(kept.matches("Second words").count(), 1, "{key}: {kept}");
    }
}

/// What a writer or another device made of a suggestion while words were written for it: they are kept, or stay and it is said.
#[test]
fn a_suggestion_that_became_another_meanwhile_loses_no_words() {
    let block = Reading::block("start/why");
    let becomes = |reading: &mut Reading, now: BookSuggestions| {
        let path = book_suggestions::path(&reading.deck);
        shelf::write(&reading.hands.app, &path, &book_suggestions::write(&now).expect("text")).expect("written");
        shelf::changed(&mut reading.hands.app);
        reading.settle();
    };
    let open = |key: &str| {
        let mut reading = Reading::desk();
        begun(&mut reading);
        let mut reading = marking(reading);
        reading.go("start/why");
        reading.over(&block);
        reading.click(&format!("suggest:ask:{key}"));
        reading.click(&format!("suggest:field:{key}"));
        reading.typed("Second words");
        reading
    };
    let there =
        |reading: &Reading| book_suggestions::write(&reading.suggestions()).expect("text").contains("Second words");
    // Answered, or withdrawn, while its words are changed: they stay in their field, in the record.
    let mut reading = open("edit|s");
    let mut now = reading.suggestions();
    now.items[0].state = "CLEARED".into();
    becomes(&mut reading, now);
    reading.click("suggest:record");
    reading.click("suggest:keep:edit|s");
    assert!(reading.has("suggest:field:edit|s") && !there(&reading));
    assert!(reading.mentions("was cleared meanwhile"), "{:?}", reading.said());
    // Open again already: what was to be said as it was reopened is a reply.
    let mut reading = open("reopen|d");
    let mut now = reading.suggestions();
    now.items[1].thread.push(kotlinx::constant(r#"{"text":"","at":3,"by":"person","kind":"reopened"}"#));
    becomes(&mut reading, now);
    reading.click("suggest:keep:reopen|d");
    assert!(!reading.has("suggest:field:reopen|d") && there(&reading));
    // Taken back elsewhere, and not heard of here.
    let mut reading = open("reply|s");
    let mut now = reading.suggestions();
    now.items.remove(0);
    let path = book_suggestions::path(&reading.deck);
    shelf::write(&reading.hands.app, &path, &book_suggestions::write(&now).expect("text")).expect("written");
    reading.click("suggest:keep:reply|s");
    assert!(reading.has("suggest:field:reply|s") && !there(&reading));
    assert!(reading.mentions("was taken back meanwhile"), "{:?}", reading.said());
}

/// A pass is worked in, and said to be saved, only once the file has it.
#[test]
fn a_pass_that_could_not_be_written_is_not_worked_in() {
    let mut reading = Reading::desk();
    begun(&mut reading);
    let mut reading = marking(reading);
    let at = format!("ai/{}", book_suggestions::path(&reading.deck));
    let file = reading.hands.app.folder.as_ref().expect("a folder").clone();
    file.write(&at, &[0xff, 0xfe]).expect("written");
    reading.click("suggest:new");
    reading.click("suggest:save");
    assert!(reading.says("First") && !reading.has("suggest:pass:p"), "{:?}", reading.said());
    assert!(!reading.said().iter().any(|words| words.starts_with("Saved ") && !words.starts_with("Saved as you go")));
}

/// Words half written go on in the pass they were begun in, and a run chosen is held with nothing written about it yet.
#[test]
fn a_suggestion_half_written_goes_on_in_its_own_pass_and_about_its_own_words() {
    let mut reading = Reading::desk();
    begun(&mut reading);
    let mut reading = marking(reading);
    reading.click("suggest:new");
    reading.click("suggest:pass:p");
    let block = Reading::block("start/why");
    let change = format!("change|{block}");
    reading.go("start/why");
    reading.over(&block);
    reading.click(&format!("suggest:ask:{change}"));
    let r = reading.hands.page.press_at(&format!("grip:suggest:words:{block}")).expect("its words");
    reading.sweep((r[0] + 150.0, r[1] + 6.0), (r[0] + 2.0, r[1] + 6.0));
    reading.click(page::CLOSE);
    reading.open();
    let mut reading = marking(reading);
    assert!(reading.says("First") && !reading.has("suggest:pass:p"), "the pass it was begun in: {:?}", reading.said());
    reading.go("start/why");
    reading.click(&format!("suggest:field:{change}"));
    reading.typed("Shorter");
    // The passage rewritten meanwhile: the run is no longer what was chosen.
    let rewritten =
        GUIDE.replace("[[Made-up Lantern]] is the **starter**. It", "Nothing here is as it was. The Lantern");
    assert_ne!(rewritten, GUIDE);
    let kept = |reading: &Reading| reading.suggestions().items.last().cloned().expect("one");
    let path = guide_book::path(&reading.deck);
    reading.click(&format!("suggest:keep:{change}"));
    let one = kept(&reading);
    let whole = suggestions::words_of(&Reading::found("start/why"));
    assert_eq!((one.pass.as_str(), one.text.as_str()), ("p", "Shorter"));
    assert!(!one.was.is_empty() && whole.starts_with(&one.was), "{:?}", one.was);
    reading.over(&block);
    reading.click(&format!("suggest:ask:{change}"));
    let r = reading.hands.page.press_at(&format!("grip:suggest:words:{block}")).expect("its words");
    reading.sweep((r[0] + 150.0, r[1] + 6.0), (r[0] + 2.0, r[1] + 6.0));
    reading.click(&format!("suggest:field:{change}"));
    reading.typed("Again");
    shelf::write(&reading.hands.app, &path, &rewritten).expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    reading.click(&format!("suggest:keep:{change}"));
    let one = kept(&reading);
    assert_eq!((one.text.as_str(), one.was.as_str()), ("Again", ""));
}

/// Lying down over a keyboard the strip goes, unless a pass's name is being written in it.
#[test]
fn the_strip_stays_while_a_pass_is_named_over_the_keyboard() {
    let mut reading = Reading::phone();
    begun(&mut reading);
    let mut reading = marking(reading);
    turn(&mut reading);
    keyboard(&mut reading, 220.0);
    assert!(!reading.has("suggest:new"), "no room for it");
    keyboard(&mut reading, 0.0);
    reading.click("suggest:ask:pass");
    reading.click("suggest:field:pass");
    keyboard(&mut reading, 220.0);
    reading.typed(" and last");
    assert!(reading.has("suggest:field:pass") && reading.has("suggest:keep:pass"), "{:?}", reading.said());
}

#[test]
fn a_note_changed_elsewhere_is_never_written_over() {
    let mut reading = Reading::desk();
    reading.go("start/why");
    let marks = reading.hands.page.whole("reader:marks:start/why").expect("the marks' room");
    reading.hands.dispatch(Input::Moved(marks[0] + 40.0, marks[3] - 4.0));
    reading.click("reader:note:start/why");
    reading.typed("Mine");
    let path = book_notes::path(&reading.deck);
    let theirs =
        r#"{"version":1,"later":{"kept":true},"marks":[{"block":"start/why","note":"Theirs","at":5,"colour":"x"}]}"#;
    shelf::write(&reading.hands.app, &path, theirs).expect("written elsewhere");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    assert!(!reading.has("reader:note-keep") && reading.says("Theirs"), "{:?}", reading.said());
    reading.click("reader:note-draft");
    reading.click("reader:note-keep");
    assert_eq!(reading.marks().of("start/why").map(|m| m.note.clone()), Some("Mine".into()));
    let kept = reading.file(&path);
    assert!(kept.contains("later") && kept.contains("colour"), "{kept}");
}

/// Bytes that are not UTF-8.
const NO_WORDS: &[u8] = b"{\"version\":1,\"text\":\"\xff\xfe\"}";

/// The file at `path` made one of them, as another program may leave it.
fn spoil(reading: &Reading, path: &str) {
    let root = reading.hands.app.folder.clone().expect("the data folder");
    root.write(&format!("ai/{path}"), NO_WORDS).expect("written");
}

fn raw(reading: &Reading, path: &str) -> Vec<u8> {
    let root = reading.hands.app.folder.clone().expect("the data folder");
    root.read(&format!("ai/{path}")).expect("the file")
}

#[test]
fn a_guide_and_suggestions_that_are_no_words_are_never_written_over() {
    let mut reading = writing(Reading::desk());
    let path = guide_book::path(&reading.deck);
    reading.click("reader:title");
    reading.click("editor:field:title");
    reading.typed(" again");
    spoil(&reading, &path);
    reading.click("editor:save");
    assert_eq!(raw(&reading, &path), NO_WORDS);

    let mut reading = marking(Reading::desk());
    reading.click("suggest:new");
    let path = book_suggestions::path(&reading.deck);
    spoil(&reading, &path);
    reading.click("suggest:new");
    assert_eq!(raw(&reading, &path), NO_WORDS);
}

#[test]
fn a_file_that_cannot_be_read_is_left_as_it_is_and_said() {
    let mut reading = Reading::desk();
    let path = book_notes::path(&reading.deck);
    shelf::write(&reading.hands.app, &path, "not a note").expect("written elsewhere");
    shelf::changed(&mut reading.hands.app);
    reading.go("start/why");
    let marks = reading.hands.page.whole("reader:marks:start/why").expect("the marks' room");
    reading.hands.dispatch(Input::Moved(marks[0] + 40.0, marks[3] - 4.0));
    reading.click("reader:highlight:on/start/why");
    assert_eq!(reading.file(&path), "not a note");
    assert!(reading.said().iter().any(|s| s.starts_with("Your saved notes could not be read")), "{:?}", reading.said());

    // Bytes that are no words are no more written over than words that are no notes.
    spoil(&reading, &path);
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    reading.click("reader:highlight:on/start/why");
    assert_eq!(raw(&reading, &path), NO_WORDS);

    let broken = Reading::new(Form::Desk, (1_920, 1_080), 1.0, Some("{\"chapters\":3}"));
    assert!(broken.said().iter().any(|s| s.contains("this version cannot read it")), "{:?}", broken.said());
}

#[test]
fn a_mark_whose_part_has_gone_waits_at_the_end_until_it_is_removed() {
    let mut reading = Reading::desk();
    let path = book_notes::path(&reading.deck);
    let marks = r#"{"version":1,"marks":[{"block":"gone/one","note":"An old thought","at":5}]}"#;
    shelf::write(&reading.hands.app, &path, marks).expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    reading.wheel(10_000.0);
    assert!(reading.says("Your notes on parts rewritten") && reading.says("An old thought"), "{:?}", reading.said());
    reading.click("reader:forget:gone/one");
    assert!(reading.marks().marks.is_empty() && !reading.says("Your notes on parts rewritten"));
}

// ---- at the edges ----------------------------------------------------------------------------------------------------

#[test]
fn every_control_of_the_bar_is_in_a_window_360_dp_wide() {
    let reading = Reading::new(Form::Phone { tall: true }, (720, 1_280), 2.0, Some(GUIDE));
    for name in [page::CLOSE, page::INDEX, "reader:edit", page::TOOLS] {
        let r = reading.hands.page.press_at(name).unwrap_or_else(|| panic!("{name}"));
        assert!(r[0] >= 0.0 && r[2] <= 720.0, "{name}: {r:?}");
    }
}

#[test]
fn the_bar_has_its_words_whole_however_large_the_letters_are() {
    const EDIT: &str = "reader:edit";
    let mut wrong = Vec::new();
    for width in [320, 360, 390, 411, 480, 560, 620, 673, 712, 780, 900] {
        for letters in [1.0_f32, 1.15, 1.3, 1.5, 1.8, 2.0] {
            let mut reading = Reading::new(Form::Phone { tall: true }, (width, 900), 1.0, Some(GUIDE));
            reading.hands.app.font_scale = letters;
            reading.go("start/after");
            for state in ["read", "followed", "written"] {
                match state {
                    "followed" => {
                        let link = reading.tags("link:").into_iter().next().expect("a reference in the words");
                        reading.click(&link);
                        reading.click(page::SHEET_GO);
                    }
                    "written" => {
                        if !reading.has(EDIT) {
                            reading.click(page::TOOLS);
                        }
                        reading.click(EDIT);
                    }
                    _ => {}
                }
                reading.settle();
                let bar = reading.hands.page.presses().into_iter().filter(|(_, r)| r[3] <= 48.0 && r[2] > r[0]);
                let bar: Vec<_> = bar.map(|(press, r)| (press.name.clone(), r)).collect();
                if !bar.iter().any(|(name, _)| name == page::TOOLS) || !bar.iter().any(|(name, _)| name == page::CLOSE)
                {
                    wrong.push(format!("{width} at {letters}, {state}: {bar:?}"));
                }
                let set = reading.hands.kit.clone().with_text(letters);
                for read in
                    reading.hands.page.readings().iter().filter(|r| r.exact[3] <= 48.0 && r.exact[2] > r.exact[0])
                {
                    let whole = set.width_of(&read.value, Role::Text) as f32 * 0.98;
                    let own = ["Contents", "Back", "Done", "Edit", "Suggest", "Publish", "Update", "More"];
                    let own = own.contains(&read.value.as_str()) || read.value.contains("/04");
                    if read.exact[2] - read.exact[0] + 1.0 < whole && own {
                        wrong.push(format!("{width} at {letters}, {state}: {:?} is cut", read.value));
                    }
                }
                if let Some((_, r)) = bar.iter().find(|(_, r)| r[2] > width as f32) {
                    wrong.push(format!("{width} at {letters}, {state}: {r:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_wheel_over_the_contents_and_a_sheet_moves_them_and_not_the_page() {
    let mut reading = Reading::new(Form::Desk, (1_200, 420), 1.0, Some(GUIDE));
    reading.go("start/after");
    let was = reading.down();
    let contents = reading.hands.page.targets(CONTENTS).first().expect("the contents").1;
    reading.hands.dispatch(Input::Moved(contents[0] + 20.0, contents[1] + 40.0));
    reading.hands.dispatch(Input::Wheel(turned(2.0)));
    reading.settle();
    assert!(reading.hands.app.scrolled(CONTENTS) > 0);
    assert_eq!(reading.down(), was);
    let link = reading.tags("link:").into_iter().next().expect("a reference in the words");
    reading.click(&link);
    reading.hands.size.1 = 160;
    reading.settle();
    let was = reading.down();
    let sheet = reading.hands.page.targets(SHEET).first().expect("the sheet").1;
    reading.hands.dispatch(Input::Moved(sheet[0] + 40.0, sheet[1] + 40.0));
    reading.hands.dispatch(Input::Wheel(turned(2.0)));
    reading.settle();
    assert!(reading.hands.app.scrolled(SHEET) > 0);
    assert_eq!(reading.down(), was);
}

// ---- a deck's guide goes with it -------------------------------------------------------------------------------------

#[test]
fn a_copy_of_the_deck_takes_the_guide_and_the_marks_and_a_deck_deleted_leaves_none() {
    let mut reading = Reading::desk();
    let deck = reading.deck.clone();
    shelf::write(&reading.hands.app, &book_notes::path(&deck), r#"{"marks":[{"block":"start/why","highlight":true}]}"#)
        .expect("a mark");
    let copy = library::duplicate(&mut reading.hands.app, &deck).expect("a copy");
    assert_eq!(reading.file(&guide_book::path(&copy)), GUIDE);
    assert!(reading.file(&book_notes::path(&copy)).contains("highlight"));
    library::delete(&mut reading.hands.app, &deck).expect("deleted");
    assert!(!shelf::there(&reading.hands.app, &guide_book::path(&deck)));
    assert!(!shelf::there(&reading.hands.app, &book_notes::path(&deck)));
    assert!(shelf::there(&reading.hands.app, &guide_book::path(&copy)));
}

#[test]
fn a_deck_with_no_guide_offers_another_s_and_turns_the_reader_alone() {
    let mut reading = Reading::desk();
    let deck = reading.deck.clone();
    let copy = library::duplicate(&mut reading.hands.app, &deck).expect("a copy");
    reading.click(page::CLOSE);
    let root = reading.hands.app.folder.clone().expect("the folder");
    root.remove_file(&format!("ai/{}", guide_book::path(&deck))).expect("gone");
    reading.open();
    assert!(reading.says("No guide yet"));
    reading.click(&format!("reader:other:{copy}"));
    assert!(reading.says("Lantern Parade") && reading.has(page::INDEX), "{:?}", reading.said());
    assert_eq!(reading.hands.app.builder.deck_id, Some(deck));
}

#[test]
fn a_guide_is_begun_by_hand_and_added_to_and_given_to_a_friend() {
    let mut reading = Reading::desk();
    let deck = reading.deck.clone();
    reading.click(page::CLOSE);
    let root = reading.hands.app.folder.clone().expect("the folder");
    let file = format!("ai/{}", guide_book::path(&deck));
    root.remove_file(&file).expect("gone");
    reading.open();
    assert!(reading.says("Write it myself"), "{:?}", reading.said());
    reading.click("reader:begin");
    reading.typed("Lamps first, kettles after.");
    reading.click("adding:save");
    // It goes on being written, with the ways to add to it under what is there.
    assert!(reading.says("+ Add a paragraph") && reading.says("+ Add a chapter"), "{:?}", reading.said());
    let made = guide_book::read(shelf::read(&reading.hands.app, &guide_book::path(&deck)).as_deref()).expect("a guide");
    assert_eq!((made.chapters.len(), made.chapters[0].title.as_str()), (1, "How I play it"));
    let id = made.chapters[0].id.clone();
    reading.click(&format!("reader:add-paragraph:{id}"));
    reading.typed("Never both in one turn.");
    reading.click("adding:save");
    reading.click("reader:add-chapter");
    reading.typed("Going second");
    reading.click("adding:text");
    reading.typed("Wait for them.");
    reading.click("adding:save");
    let text = shelf::read(&reading.hands.app, &guide_book::path(&deck)).expect("the file");
    let made = guide_book::read(Some(&text)).expect("a guide");
    let blocks: Vec<usize> = made.chapters.iter().map(|c| c.sections[0].blocks.0.len()).collect();
    assert_eq!((blocks, made.chapters[1].title.as_str()), (vec![2, 1], "Going second"));
    // All of it is theirs from the first word, and Ai leaves it so (B1707).
    let own = shelf::read(&reading.hands.app, &own_words::path(&deck)).expect("noted");
    let own = own_words::read(Some(&own)).expect("reads").standing(&made.with_ids());
    let said: Vec<&str> = own.iter().flat_map(|w| w.texts.iter().map(String::as_str)).collect();
    let all =
        ["How I play it", "Lamps first, kettles after.", "Never both in one turn.", "Going second", "Wait for them."];
    assert_eq!(said, all);
    // A file this version cannot read is never begun again over.
    reading.click("reader:share");
    assert!(reading.says("A file that opens in any browser") && reading.says("A PDF"), "{:?}", reading.said());
    reading.click("share:close");
    reading.click(page::CLOSE);
    root.write(&file, b"{broken").expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.open();
    assert!(!reading.has("reader:begin"), "{:?}", reading.said());
}

// ---- writing in it by hand -------------------------------------------------------------------------------------------

/// The reader with its edit mode on.
fn writing(mut reading: Reading) -> Reading {
    if reading.has("reader:edit") {
        reading.click("reader:edit");
    } else {
        reading.click(page::TOOLS);
        reading.click("reader:edit");
    }
    assert!(reading.says("Choose a heading or passage to edit."), "{:?}", reading.said());
    reading
}

#[test]
fn a_passage_is_chosen_written_in_and_saved() {
    for make in [Reading::desk, Reading::phone] {
        let mut reading = writing(make());
        reading.go("start/why");
        let touched = reading.tags("").iter().any(|tag| tag.starts_with("reader:tag:start/why|"));
        assert!(!touched, "nothing in the words is touched while they are written in");
        reading.click("reader:words:start/why/0");
        reading.click("editor:field:text");
        reading.typed("**Say** so. ");
        assert!(reading.says("[[ ]] around a card's name shows the card. ** ** around words makes them bold."));
        let before = reading.file(&guide_book::path(&reading.deck));
        reading.click("editor:cancel");
        assert!(reading.says("Discard your unsaved changes?"));
        reading.click("editor:keep");
        reading.click("editor:save");
        let after = reading.file(&guide_book::path(&reading.deck));
        assert!(after != before && after.contains("**Say** so. "), "nothing was saved");
        assert!(!reading.has("editor:save") && reading.has(page::CLOSE));
        let book = guide_book::read(Some(&after)).expect("a guide");
        assert_eq!(book.chapters.len(), guide().chapters.len());
    }
}

#[test]
fn a_draft_stands_while_the_passage_changes_elsewhere_and_either_can_be_kept() {
    let mut reading = writing(Reading::desk());
    reading.go("start/why");
    reading.click("reader:words:start/why/0");
    reading.click("editor:field:text");
    reading.typed("Mine. ");
    let path = guide_book::path(&reading.deck);
    let mut theirs = guide();
    let place = neue_pages::reader::editing::Place {
        chapter: "start".into(),
        section: theirs.chapters[0]
            .sections
            .iter()
            .find(|s| s.blocks.0.iter().any(|b| b.id() == "start/why"))
            .expect("its section")
            .id
            .clone(),
        block: "start/why".into(),
        ..Default::default()
    };
    let edit = neue_pages::reader::editing::edit_at(&theirs, &place).expect("the words");
    let app = &reading.hands.app;
    let draft = vec![("text".to_string(), "Theirs, whole.".to_string())];
    neue_pages::reader::editing::save_text(app, &reading.deck, &edit, &draft).expect("saved elsewhere");
    theirs = guide_book::read(Some(&reading.file(&path))).expect("a guide");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    assert!(reading.says("This text changed elsewhere. Compare both versions before saving."), "{:?}", reading.said());
    assert!(reading.says("Theirs, whole."));
    reading.key("Enter");
    reading.click("editor:draft:text");
    reading.click("editor:save");
    let now = guide_book::read(Some(&reading.file(&path))).expect("a guide");
    assert_ne!(now, theirs);
    assert!(reading.file(&path).contains("Mine. ") && !reading.file(&path).contains("Theirs, whole."));
}

#[test]
fn a_passage_taken_out_elsewhere_can_only_be_copied() {
    let mut reading = writing(Reading::desk());
    reading.go("start/why");
    reading.click("reader:words:start/why/0");
    reading.click("editor:field:text");
    reading.typed("Mine. ");
    let mut gone = guide();
    for section in &mut gone.chapters[0].sections {
        section.blocks.0.retain(|b| b.id() != "start/why");
    }
    let text = guide_book::write(&gone).expect("written");
    shelf::write(&reading.hands.app, &guide_book::path(&reading.deck), &text).expect("written elsewhere");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    assert!(reading.says("This passage moved or was removed. Copy your draft before closing."));
    reading.click("editor:copy");
    let copied =
        reading.hands.app.asked.iter().any(|ask| matches!(ask, Ask::Copy { text, .. } if text.contains("Mine. ")));
    assert!(copied, "{:?}", reading.hands.app.asked);
    assert_eq!(reading.file(&guide_book::path(&reading.deck)), text);
}

#[test]
fn the_cover_s_line_and_the_home_are_written_from_the_cover() {
    let mut reading = writing(Reading::desk());
    reading.click("reader:tagline");
    reading.click("tagline:template:custom");
    reading.click("tagline:caption");
    reading.typed("Light one before dusk");
    assert!(reading.says("Cover preview"));
    reading.click("editor:save");
    let book =
        |reading: &Reading| guide_book::read(Some(&reading.file(&guide_book::path(&reading.deck)))).expect("a guide");
    assert!(book(&reading).key_tagline.text.ends_with("Light one before dusk"));
    reading.click("reader:design");
    reading.click("home:custom");
    reading.click("home:desktop:small");
    reading.click("editor:save");
    let home = book(&reading).home;
    assert!(home.enabled && home.desktop_size == "small", "{home:?}");
    assert!(reading.has("reader:design"), "the cover is gone to, whatever it is called");
}

#[test]
fn a_design_and_a_key_tagline_written_in_are_asked_about_before_they_are_let_go() {
    for make in [Reading::desk, Reading::phone] {
        let mut reading = writing(make());
        let before = reading.file(&guide_book::path(&reading.deck));
        for (opens, first, field, stands) in [
            ("reader:tagline", "tagline:template:custom", "tagline:caption", "tagline:caption"),
            ("reader:design", "home:custom", "home:css", "home:css"),
        ] {
            // Nothing written, nothing asked.
            reading.click(opens);
            reading.key("escape");
            assert!(!reading.has("editor:save"), "{opens}");
            reading.click(opens);
            reading.click(first);
            reading.click(field);
            reading.typed("lanterns");
            for way in ["escape", "editor:cancel"] {
                if way == "escape" {
                    reading.key(way);
                } else {
                    reading.click(way);
                }
                assert!(reading.says("Discard your unsaved changes?"), "{opens} by {way}: {:?}", reading.said());
                assert!(!reading.has(stands), "nothing is written in while it asks");
                reading.click("editor:keep");
                assert!(reading.said().iter().any(|said| said.ends_with("lanterns")), "{opens} by {way}");
            }
            reading.key("escape");
            reading.click("editor:discard");
            assert!(!reading.has("editor:save") && reading.has(opens), "{opens}");
        }
        assert_eq!(reading.file(&guide_book::path(&reading.deck)), before);
    }
}

#[test]
fn the_guide_s_title_and_its_style_are_written_from_the_strip() {
    let mut reading = writing(Reading::desk());
    reading.click("reader:title");
    reading.click("editor:field:title");
    reading.key("End");
    reading.typed(", again");
    reading.click("editor:save");
    assert!(reading.says("Lantern Parade, again"), "{:?}", reading.said());
    reading.click("reader:style");
    reading.click("editor:field:writingStyle");
    reading.typed("First person.");
    reading.click("editor:save");
    assert!(reading.file(&guide_book::path(&reading.deck)).contains("First person."));
}

impl Reading {
    /// What was asked of the window, once what is being made is made: the window goes on meanwhile.
    fn made(&mut self) -> Option<Ask> {
        for _ in 0..6_000 {
            self.hands.dispatch(Input::Tick);
            if let Some(ask) = self.hands.app.asked.pop() {
                self.hands.dispatch(Input::Tick);
                self.settle();
                return Some(ask);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        None
    }

    /// The guide kept as `words`, from its tools, which are open.
    fn kept(&mut self, words: &str) -> (String, Vec<u8>) {
        self.click(&format!("tools:keep:{words}"));
        match self.made() {
            Some(Ask::KeepDocument { name, bytes, .. }) => (name, bytes),
            other => panic!("{words}: {other:?}"),
        }
    }

    fn off(&self, name: &str) -> bool {
        let all = self.hands.page.presses();
        all.into_iter().find(|(p, _)| p.name == name).unwrap_or_else(|| panic!("no {name}")).0.off
    }

    fn rewrite(&mut self, change: impl FnOnce(&mut GuideBook)) {
        let path = guide_book::path(&self.deck);
        let mut book = guide_book::read(Some(&self.file(&path))).expect("a guide");
        change(&mut book);
        shelf::write(&self.hands.app, &path, &guide_book::write(&book).expect("written")).expect("written");
        shelf::changed(&mut self.hands.app);
        self.settle();
    }
}

#[test]
fn a_guide_is_kept_as_a_print_a_page_and_a_file_made_away_from_the_window() {
    let mut reading = Reading::desk();
    reading.click(page::TOOLS);
    for (words, end) in [("PDF", ".pdf"), ("Slide PDF", ".pdf"), ("HTML", ".html"), ("JSON", ".json")] {
        reading.click(&format!("tools:keep:{words}"));
        // Nothing is made on the window's own thread, and one file at a time.
        assert!(reading.hands.app.asked.is_empty(), "{words}");
        assert!(reading.off("tools:keep:PDF") && reading.off("tools:keep:JSON"), "{words}");
        let Some(Ask::KeepDocument { name, bytes, .. }) = reading.made() else { panic!("{words}") };
        assert!(name.to_lowercase().ends_with(end) && bytes.len() > 1_000, "{name}, {}", bytes.len());
        assert!(!reading.off("tools:keep:PDF"), "{words}");
    }
}

#[test]
fn a_file_half_made_as_the_reader_closes_is_never_offered() {
    let mut reading = Reading::desk();
    reading.click(page::TOOLS);
    reading.click("tools:keep:JSON");
    reading.click("tools:close");
    reading.click(page::CLOSE);
    for _ in 0..30 {
        reading.hands.dispatch(Input::Tick);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(reading.hands.app.asked.is_empty());
}

#[test]
fn a_campaign_s_own_chapter_stays_home() {
    let mut reading = Reading::desk();
    reading.click(page::TOOLS);
    let words = ["PDF", "Slide PDF", "HTML", "JSON"];
    let alone = words.map(|words| reading.kept(words).1);
    reading.rewrite(|book| {
        let mut own = book.chapters[0].clone();
        (own.id, own.title) = ("swarm-progress".into(), "What the campaign keeps".into());
        book.chapters.push(own);
    });
    for (words, alone) in words.into_iter().zip(alone) {
        let bytes = reading.kept(words).1;
        assert!(bytes == alone, "{words} says something of it");
        assert!(!String::from_utf8_lossy(&bytes).contains("swarm-progress"), "{words}");
    }
    // Nor is it in what a deck's profile is made from.
    let profiled = neue_pages::present::service::book(&reading.hands.app, Some(&reading.deck)).expect("the guide");
    assert!(
        profiled.chapters.iter().any(|c| c.id == "start")
            && !profiled.chapters.iter().any(|c| c.id == "swarm-progress")
    );
}

/// The card a cover shows large is one of the guide's own, never of a campaign's chapter.
#[test]
fn a_campaign_s_chapter_never_gives_the_cover_its_card() {
    let mut reading = Reading::desk();
    let cards = reading.hands.app.builder.cards.cards().to_vec();
    for (i, card) in cards.iter().enumerate() {
        // Each picture another's shape, so that a page tells one from the next.
        let made = skia_safe::surfaces::raster_n32_premul((40 + i32::try_from(i % 60).expect("small"), 60));
        reading.hands.app.faces.put(card.id.0, made.expect("a surface").image_snapshot());
    }
    let text = guide_book::write(&guide()).expect("written");
    let another = cards.iter().find(|card| !text.contains(&card.name)).expect("a card it does not name").name.clone();
    reading.rewrite(|book| (book.home.enabled, book.home.artwork) = (true, "cover".into()));
    reading.click(page::TOOLS);
    let alone = reading.kept("HTML").1;
    assert!(String::from_utf8_lossy(&alone).contains(r#"class="cover-image""#));
    reading.rewrite(|book| {
        let mut own = book.chapters[0].clone();
        (own.id, own.title) = ("swarm-progress".into(), "What the campaign keeps".into());
        let lesson = own.sections.iter().flat_map(|s| &s.blocks.0).find_map(|block| match block {
            guide_book::Block::Lesson(lesson) => Some(lesson.clone()),
            _ => None,
        });
        let mut lesson = lesson.expect("a lesson");
        (lesson.id, lesson.card) = ("swarm-progress/lesson".into(), another.clone());
        own.sections.truncate(1);
        own.sections[0].id = "swarm-progress/one".into();
        own.sections[0].blocks.0 = vec![guide_book::Block::Lesson(lesson)];
        book.chapters.insert(0, own);
        assert_eq!(neue_core::ai::report::book::book_pdf::hero(book).as_ref(), Some(&another), "the test tells");
    });
    let page = reading.kept("HTML").1;
    assert!(page == alone, "another card on the cover: {} bytes, and {} without the chapter", page.len(), alone.len());
}

#[test]
fn a_guide_with_no_time_of_its_own_is_dated_today() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| book.updated_at = 0);
    reading.click(page::TOOLS);
    let page = String::from_utf8(reading.kept("HTML").1).expect("words");
    assert!(!page.contains("January 1970"));
}

#[test]
fn a_guide_is_dated_by_its_own_time() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| book.updated_at = 1_000_000_000_000);
    reading.click(page::TOOLS);
    let page = String::from_utf8(reading.kept("HTML").1).expect("words");
    assert!(page.contains("Updated 9 September 2001"), "the day it was last changed, and not today");
}

/// `GuideExport.picture` asks the library for what is not here, and draws a card without one only where there is none.
#[test]
fn a_card_whose_picture_is_not_here_is_fetched_before_a_file_is_written() {
    for (words, comes) in [("PDF", true), ("Slide PDF", true), ("HTML", true), ("PDF", false)] {
        let mut reading = Reading::desk();
        reading.hands.app.faces = Faces::new();
        reading.hands.app.faces.fetch(true);
        reading.click(page::TOOLS);
        reading.click(&format!("tools:keep:{words}"));
        let owed = reading.hands.app.faces.owed();
        assert!(!owed.is_empty(), "{words}");
        for _ in 0..20 {
            reading.hands.dispatch(Input::Tick);
            reading.settle();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(reading.hands.app.asked.is_empty() && reading.off("tools:keep:PDF"), "{words} waits for them");
        for passcode in owed {
            if comes {
                reading.hands.app.faces.add(passcode, PICTURE).expect("a picture");
            } else {
                reading.hands.app.faces.fail(passcode);
            }
        }
        reading.settle();
        let Some(Ask::KeepDocument { bytes, missing, .. }) = reading.made() else { panic!("no {words}") };
        assert_eq!(missing > 0, !comes, "{words}: {missing} without a picture");
        let mut without = Reading::desk();
        without.hands.app.faces = Faces::new();
        without.click(page::TOOLS);
        let plain = without.kept(words).1;
        // Drawn with it where it came, and as with none where it is nowhere.
        assert_eq!(bytes != plain, comes, "{words}");
        assert!(reading.hands.app.faces.owed().is_empty());
    }
    // The book itself draws no card.
    let mut reading = Reading::desk();
    reading.hands.app.faces = Faces::new();
    reading.hands.app.faces.fetch(true);
    reading.click(page::TOOLS);
    assert!(reading.kept("JSON").0.contains(".json"));
}

#[test]
fn a_second_file_asked_for_while_one_is_made_is_not_heard() {
    let mut reading = Reading::desk();
    let deck = reading.deck.clone();
    exports::deliver(&mut reading.hands.app, &deck, exports::Kind::Json, false);
    exports::deliver(&mut reading.hands.app, &deck, exports::Kind::Html, false);
    assert!(matches!(reading.made(), Some(Ask::KeepDocument { name, .. }) if name.contains(".json")));
    assert_eq!(exports::making(&reading.hands.app), None);
}

/// The person's marks go out with the page and the print where they asked for them, and with nothing else; what they suggest
/// of the guide goes out with none (B169).
#[test]
fn marks_leave_with_a_page_and_a_print_alone_where_asked_for_and_a_suggestion_with_nothing() {
    const SWITCH: &str = "tools:marks";
    let kinds = ["PDF", "HTML", "Slide PDF", "JSON"];
    let mut reading = Reading::desk();
    reading.click(page::TOOLS);
    // Nothing to ask where there are none.
    assert!(!reading.has(SWITCH));
    let plain = kinds.map(|words| reading.kept(words).1);
    let deck = reading.deck.clone();
    let suggested = r#"{"version":1,"passes":[{"id":"p","name":"A private pass","at":1,"savedAt":1}],"items":[{"id":"s",
        "pass":"p","kind":"comment","target":{"chapter":"start"},"text":"A private question","at":1}]}"#;
    shelf::write(&reading.hands.app, &book_suggestions::path(&deck), suggested).expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    for (words, plain) in kinds.iter().zip(&plain) {
        assert!(reading.kept(words).1 == *plain, "{words} says something of what is suggested");
    }
    let marks = r#"{"version":1,"marks":[{"block":"start/why","note":"Zanzibar","highlight":true,"at":5}]}"#;
    shelf::write(&reading.hands.app, &book_notes::path(&deck), marks).expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.click("tools:close");
    reading.click(page::TOOLS);
    // Off as it opens: each file is the one made of a guide with no marks, to the byte.
    assert!(reading.has(SWITCH));
    for (words, plain) in kinds.iter().zip(&plain) {
        assert!(reading.kept(words).1 == *plain, "{words} says something of the person's marks");
    }
    reading.click(SWITCH);
    for ((words, plain), goes) in kinds.iter().zip(&plain).zip([true, true, false, false]) {
        assert_eq!(reading.kept(words).1 != *plain, goes, "{words}");
    }
    assert!(String::from_utf8_lossy(&reading.kept("HTML").1).contains("Zanzibar"));
    // And off again the next time.
    reading.click("tools:close");
    reading.click(page::TOOLS);
    let again = reading.kept("HTML").1 == plain[1];
    assert!(again, "the switch was still on");
}

/// A chapter that never leaves the app has nothing to ask about, whatever the person wrote on it.
#[test]
fn a_mark_on_a_chapter_that_stays_home_is_not_asked_about() {
    let mut reading = Reading::desk();
    let deck = reading.deck.clone();
    let marks = r#"{"version":1,"marks":[{"block":"start/why","note":"Zanzibar","highlight":true,"at":5}]}"#;
    shelf::write(&reading.hands.app, &book_notes::path(&deck), marks).expect("written");
    reading.rewrite(|book| {
        for chapter in &mut book.chapters {
            if chapter.sections.iter().any(|s| s.blocks.0.iter().any(|b| b.id() == "start/why")) {
                chapter.id = "swarm-progress".into();
            }
        }
    });
    reading.click(page::TOOLS);
    assert!(reading.has("tools:keep:PDF") && !reading.has("tools:marks"));
}

/// Open guide is the person's own look at it, their marks on it, with nothing asked.
#[test]
fn open_guide_shows_the_persons_marks() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| {
        book.home.enabled = true;
        book.home.artwork = "none".into();
    });
    let deck = reading.deck.clone();
    let marks = r#"{"version":1,"marks":[{"block":"start/why","note":"Zanzibar","at":5}]}"#;
    shelf::write(&reading.hands.app, &book_notes::path(&deck), marks).expect("written");
    exports::open(&mut reading.hands.app, &deck, None, false).expect("a page of its own");
    let Some(Ask::OpenGuide { html, .. }) = reading.made() else { panic!("no page") };
    assert!(html.contains("Zanzibar"));
}

/// Kotlin's print was told of the Extra and Side Decks of the deck on the builder alone (B1781).
#[test]
fn a_print_of_a_deck_off_the_builder_has_its_other_zones() {
    let mut reading = Reading::desk();
    reading.click(page::TOOLS);
    let live = reading.kept("PDF").1;
    reading.click("tools:close");
    let deck = reading.deck.clone();
    reading.hands.app.builder.deck_id = Some("another".into());
    page::open(&mut reading.hands.app, Some(&deck));
    reading.settle();
    reading.click(page::TOOLS);
    assert_eq!(reading.kept("PDF").1.len(), live.len());
}

#[test]
fn the_guide_s_page_is_made_and_opened_and_its_tuner_beside_it() {
    let mut reading = writing(Reading::desk());
    reading.click("reader:design");
    reading.click("home:custom");
    reading.click("home:artwork:none");
    reading.click("home:preview");
    assert!(reading.says("Opening guide\u{2026}") && reading.off("editor:cancel") && reading.off("editor:save"));
    reading.key("escape");
    assert!(reading.has("editor:cancel"), "it stands until what it asked for is opened");
    let Some(Ask::OpenGuide { html, finish: None, tuner: false }) = reading.made() else { panic!("no page") };
    assert!(html.contains("Lantern Parade") && !reading.off("editor:save"));
    // With a pack that has one, its tuner is offered, and made beside the page.
    reading.click("home:artwork:custom");
    assert!(!reading.has("home:tuner"));
    let bytes = include_bytes!("../../../../fixtures/ui/reader/art-pack.zip").to_vec();
    reading.hands.app.with(|books: &mut Books, _| books.picked = Some(("art.zip".into(), bytes)));
    reading.settle();
    assert!(reading.says("Paste tuner picks or JSON"), "{:?}", reading.said());
    reading.click("home:tuner");
    let Some(Ask::OpenGuide { finish: Some(finish), tuner: true, .. }) = reading.made() else { panic!("no tuner") };
    assert!(finish.contains("Tune") && finish.contains("Artwork settings"));
    reading.click("home:detach");
    assert!(!reading.has("home:tuner"));
}

#[test]
fn a_page_that_cannot_be_made_is_said_in_the_editor_that_asked() {
    let mut reading = writing(Reading::desk());
    reading.click("reader:design");
    reading.click("home:custom");
    reading.click("home:artwork:custom");
    let bytes = include_bytes!("../../../../fixtures/ui/reader/art-pack.zip").to_vec();
    reading.hands.app.with(|books: &mut Books, _| books.picked = Some(("art.zip".into(), bytes)));
    reading.settle();
    // Its pack goes from the folder as it is asked for.
    let root = reading.hands.app.folder.clone().expect("the data folder");
    for pack in root.list(neue_store::guide_art::DIR).expect("the packs") {
        root.write(&format!("{}/{pack}", neue_store::guide_art::DIR), b"spoilt").expect("written");
    }
    reading.click("home:preview");
    for _ in 0..6_000 {
        reading.hands.dispatch(Input::Tick);
        if exports::opening(&reading.hands.app).is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    reading.settle();
    assert!(reading.hands.app.asked.is_empty());
    // It is said at the editor's foot, as Kotlin says it.
    reading.wheel(20.0);
    assert!(reading.says("The saved art pack has changed."), "{:?}", reading.said());
    assert!(reading.hands.app.notes.said().is_none_or(|note| !note.words().contains("art pack")));
}

const EMPTY: &str = " cannot be empty.";

/// A heading that has no words yet is opened to be given some, and is not scolded for it before anything is typed.
#[test]
fn a_heading_without_words_is_not_scolded_as_it_is_opened() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| book.title = String::new());
    let mut reading = writing(reading);
    reading.click("reader:title");
    assert!(reading.has("editor:field:title") && !reading.mentions(EMPTY), "{:?}", reading.said());
    reading.click("editor:field:title");
    reading.typed("Dusk");
    assert!(!reading.off("editor:save"));
}

#[test]
fn ctrl_s_saves_a_passage_and_never_one_with_a_problem_and_esc_asks_first() {
    let mut reading = writing(Reading::desk());
    let path = guide_book::path(&reading.deck);
    reading.click("reader:title");
    reading.click("editor:field:title");
    let before = reading.file(&path);
    for _ in 0.."Lantern Parade".len() {
        reading.key("backspace");
    }
    reading.key_with("s", (true, false));
    assert!(reading.has("editor:save") && reading.file(&path) == before, "a guide has a title");
    assert!(reading.mentions(EMPTY), "{:?}", reading.said());
    reading.typed("Dusk");
    reading.key("escape");
    assert!(reading.says("Discard your unsaved changes?"));
    reading.click("editor:keep");
    reading.key_with("s", (true, false));
    assert!(!reading.has("editor:save") && reading.file(&path).contains("Dusk"));
}

#[test]
fn the_saved_words_can_be_taken_in_the_place_of_a_draft() {
    let mut reading = writing(Reading::desk());
    reading.click("reader:title");
    reading.click("editor:field:title");
    reading.typed(", mine");
    reading.rewrite(|book| book.title = "Theirs".into());
    assert!(reading.says("Theirs") && reading.off("editor:save"));
    reading.click("editor:saved:title");
    assert!(reading.off("editor:save"), "there is nothing left to save");
    reading.click("editor:cancel");
    assert!(!reading.has("editor:save"), "nor to ask about");
}

#[test]
fn a_passage_asked_for_that_is_not_there_leaves_the_place_kept() {
    let mut reading = Reading::desk();
    reading.go("against/claim");
    reading.click(page::CLOSE);
    let (deck, down) = (reading.deck.clone(), reading.down());
    reading.open();
    let kept = reading.down();
    assert!(kept > 1_000 && down == 0);
    reading.click(page::CLOSE);
    reading.hands.app.with(|books: &mut Books, _| books.landing.insert(deck.clone(), "gone/for/good".into()));
    reading.open();
    assert_eq!(reading.down(), kept);
    reading.click(page::CLOSE);
    reading.hands.app.with(|books: &mut Books, _| books.landing.insert(deck, "start/why".into()));
    reading.open();
    assert!(reading.down() < kept && reading.down() > 0);
}

#[test]
fn a_home_saved_while_the_guide_is_marked_up_leaves_the_page_where_it_is() {
    let mut reading = marking(Reading::desk());
    reading.go("against/claim");
    let down = reading.down();
    reading.click(page::TOOLS);
    reading.click("reader:design");
    reading.click("home:custom");
    reading.click("home:artwork:none");
    reading.click("editor:save");
    assert!(down > 1_000 && reading.down() > 1_000, "{down}, then {}", reading.down());
    // Read and not marked up, the cover it changed is gone to.
    let mut reading = Reading::desk();
    reading.go("against/claim");
    reading.click(page::TOOLS);
    reading.click("reader:design");
    reading.click("home:custom");
    reading.click("home:artwork:none");
    reading.click("editor:save");
    assert_eq!(reading.down(), 0);
}

#[test]
fn another_deck_of_the_same_name_is_offered_first() {
    let mut reading = Reading::desk();
    let deck = reading.deck.clone();
    let copies = [0, 1].map(|_| library::duplicate(&mut reading.hands.app, &deck).expect("a copy"));
    reading.click(page::CLOSE);
    let root = reading.hands.app.folder.clone().expect("the folder");
    root.remove_file(&format!("ai/{}", guide_book::path(&deck))).expect("gone");
    for own in &copies {
        // Each in its turn has this deck's name, whichever the library lists first.
        for copy in &copies {
            let name = if copy == own { library::names(&reading.hands.app)[&deck].clone() } else { "Another".into() };
            let library = reading.hands.app.library.as_deref().expect("the library");
            neue_store::decks::rename(library, copy, &name, 1).expect("renamed");
        }
        reading.open();
        assert!(reading.has(&format!("reader:other:{own}")), "{:?}", reading.said());
        reading.click(page::CLOSE);
    }
}

#[test]
fn the_last_chapter_is_the_one_in_sight_at_the_very_end() {
    let mut reading = Reading::desk();
    for _ in 0..60 {
        reading.wheel(30.0);
    }
    let end = reading.down();
    reading.wheel(30.0);
    assert_eq!(reading.down(), end);
    // What stands last is the glossary and the sources, which are no chapter.
    assert!(!reading.said().iter().any(|said| said.ends_with("/04")), "{:?}", reading.said());
}

#[test]
fn a_chapter_on_the_cover_is_gone_to() {
    let mut reading = Reading::desk();
    let tag = reading.tags("chapter:").into_iter().nth(1).expect("the cover's own contents");
    reading.click(&tag);
    assert!(reading.down() > 1_000 && reading.says("02/04"), "{:?}", reading.said());
}

#[test]
fn a_home_s_link_goes_to_its_chapter_and_shows_no_sheet() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| {
        book.home.enabled = true;
        book.big_idea = "Read [[#against]] first.".into();
    });
    let link = reading.tags("link:").into_iter().next().expect("a reference on the cover");
    assert!(link.starts_with("reader:tag:cover|"), "{link}");
    reading.click(&link);
    assert!(!reading.has(page::SHEET_GO) && reading.says("03/04"), "{:?}", reading.said());
}

#[test]
fn five_and_six_cards_are_offered_only_for_a_hand_of_one_of_them() {
    for (hand, offered) in [(5, true), (6, true), (4, false)] {
        let mut reading = Reading::desk();
        reading.rewrite(|book| {
            let blocks = book.chapters.iter_mut().flat_map(|c| &mut c.sections).flat_map(|s| &mut s.blocks.0);
            for block in blocks {
                if let guide_book::Block::Odds(odds) = block {
                    odds.hand = hand;
                }
            }
        });
        reading.go("lines/odds");
        assert_eq!(reading.says("Six cards"), offered, "a hand of {hand}");
    }
}

#[test]
fn a_link_to_a_video_has_its_mark_and_one_arrow() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| {
        let guide_book::Block::Text(text) = &mut book.chapters[0].sections[0].blocks.0[1] else { panic!("no words") };
        text.links[0].url = "https://www.youtube.com/watch?v=made-up".into();
        text.links[0].label = "Watch it \u{2192}".into();
    });
    reading.go("start/why");
    assert!(reading.says("Watch it \u{2192}"), "{:?}", reading.said());
    let wide = |reading: &Reading| {
        let all = reading.hands.page.presses().into_iter().map(|(p, _)| p.name.clone());
        let at = reading.hands.page.whole(&all.into_iter().find(|n| n.contains("browse")).expect("the link"));
        at.map(|r| r[2] - r[0]).expect("its place")
    };
    let own = wide(&reading);
    reading.rewrite(|book| {
        let guide_book::Block::Text(text) = &mut book.chapters[0].sections[0].blocks.0[1] else { panic!("no words") };
        text.links[0].label = "Watch it".into();
    });
    assert!((wide(&reading) - own).abs() < 2.0, "one arrow, its own or the app's: {} and {own}", wide(&reading));
    let browse = reading.hands.page.presses().into_iter().map(|(p, _)| p.name.clone());
    let browse = browse.into_iter().find(|n| n.contains("browse")).expect("the link");
    reading.click(&browse);
    let asked = reading.hands.app.asked.pop();
    assert!(matches!(&asked, Some(Ask::Browse(url)) if url.contains("youtube.com")), "{asked:?}");
}

// ---- Editor Suggestions ----------------------------------------------------------------------------------------------

/// The mode has its key wherever the reader is open, and does nothing under another dialog or away from it (`GUIDE_EDITOR`).
#[test]
fn the_desk_s_key_turns_the_suggesting_on_and_off() {
    let mut reading = Reading::desk();
    let keyed = |r: &mut Reading| {
        r.hands.dispatch(Input::Key("e", true, true, false));
        r.settle();
    };
    keyed(&mut reading);
    if !reading.has("suggest:new") {
        reading.click(page::INDEX);
    }
    assert!(reading.says("Editor Suggestions"), "{:?}", reading.said());
    keyed(&mut reading);
    assert!(!reading.says("Editor Suggestions"));
}

/// The reader with the guide being marked up.
fn marking(mut reading: Reading) -> Reading {
    if reading.has("reader:suggest") {
        reading.click("reader:suggest");
    } else {
        reading.click(page::TOOLS);
        reading.click("reader:suggest");
    }
    if !reading.has("suggest:new") {
        reading.click(page::INDEX);
    }
    assert!(reading.says("Editor Suggestions"), "{:?}", reading.said());
    reading
}

impl Reading {
    /// The block called `id`, and where it is as a control's name says it.
    fn block(id: &str) -> String {
        for chapter in guide().chapters {
            for section in &chapter.sections {
                if section.blocks.0.iter().any(|b| b.id() == id) {
                    return format!("{}|{}|{id}", chapter.id, section.id);
                }
            }
        }
        panic!("no block {id}")
    }

    fn found(id: &str) -> guide_book::Block {
        let all = guide().chapters.into_iter().flat_map(|c| c.sections).flat_map(|s| s.blocks.0);
        all.into_iter().find(|b| b.id() == id).expect("the block")
    }

    fn suggestions(&self) -> BookSuggestions {
        book_suggestions::read(shelf::read(&self.hands.app, &book_suggestions::path(&self.deck)).as_deref())
    }

    /// The pointer over the part or block called `name`.
    fn over(&mut self, name: &str) {
        let r = self.hands.page.whole(&format!("suggest:over:{name}")).unwrap_or_else(|| panic!("{name} is not here"));
        self.hands.dispatch(Input::Moved(r[0] + 60.0, r[1] + 14.0));
        self.settle();
    }

    fn key_with(&mut self, key: &str, (ctrl, alt): (bool, bool)) {
        self.hands.dispatch(Input::Key(key, ctrl, false, alt));
        self.settle();
    }

    /// A hand from the middle of `name` to `by` pixels from there.
    fn drag(&mut self, name: &str, by: (f32, f32)) {
        let (x, y) = self.at(name);
        self.sweep((x, y), (x + by.0, y + by.1));
    }

    fn sweep(&mut self, (x, y): (f32, f32), to: (f32, f32)) {
        let by = (to.0 - x, to.1 - y);
        self.hands.dispatch(Input::Moved(x, y));
        self.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.settle();
        for part in 1..=4 {
            let part = part as f32 / 4.0;
            self.hands.dispatch(Input::Moved(x + by.0 * part, y + by.1 * part));
            self.settle();
        }
        self.hands.dispatch(Input::Released(x + by.0, y + by.1, Button::Primary));
        self.settle();
    }
}

#[test]
fn a_title_wanted_is_kept_in_a_pass_and_never_changes_the_guide() {
    let mut reading = marking(Reading::desk());
    let before = reading.file(&guide_book::path(&reading.deck));
    reading.over("start");
    reading.click("suggest:ask:rename|start");
    reading.click("suggest:field:rename|start");
    reading.typed(", first");
    reading.key("enter");
    let kept = reading.suggestions();
    assert_eq!((kept.passes.len(), kept.passes[0].name.as_str(), kept.items.len()), (1, "Pass 1", 1));
    assert!(kept.items[0].title.ends_with(", first") && kept.items[0].was == guide().chapters[0].title);
    assert!(reading.says(&format!("\u{2192} {}", kept.items[0].title)) && reading.says("1 of 1 open"));
    // The title as it stands takes the suggestion back.
    reading.click("suggest:ask:rename|start");
    reading.click("suggest:field:rename|start");
    reading.key("end");
    for _ in 0..", first".len() {
        reading.key("backspace");
    }
    reading.click("suggest:keep:rename|start");
    assert!(reading.suggestions().items.is_empty());
    assert_eq!(reading.file(&guide_book::path(&reading.deck)), before);
}

/// A chapter is struck out as a block is: a reason may be given, and none is asked for (B178).
#[test]
fn a_chapter_is_struck_out_without_a_word_as_a_block_is() {
    let mut reading = marking(Reading::desk());
    reading.over("start");
    reading.click("suggest:ask:delete|start");
    reading.click("suggest:keep:delete|start");
    let kept = reading.suggestions().items;
    assert_eq!(kept.iter().map(|s| (s.kind.as_str(), s.text.as_str())).collect::<Vec<_>>(), [("delete", "")]);
}

#[test]
fn a_chapter_is_moved_by_its_number_or_by_a_key_and_moved_back() {
    let mut reading = marking(Reading::desk());
    let ids: Vec<String> = guide().chapters.iter().map(|c| c.id.clone()).collect();
    reading.over(&ids[0]);
    reading.key_with("down", (false, true));
    let kept = reading.suggestions();
    assert_eq!(kept.items[0].order, [&ids[1], &ids[0], &ids[2], &ids[3]].map(Clone::clone));
    assert!(reading.says("The order now"));
    let grip = format!("grip:suggest:move:|{}", ids[0]);
    reading.drag(&grip, (0.0, -32.0));
    assert!(reading.suggestions().items.is_empty(), "back where it was, there is nothing to suggest");
    reading.drag(&grip, (3.0, 70.0));
    assert_eq!(reading.suggestions().items[0].order, [&ids[1], &ids[2], &ids[0], &ids[3]].map(Clone::clone));
}

#[test]
fn a_change_is_asked_for_with_the_words_it_is_about() {
    let mut reading = marking(Reading::desk());
    reading.go("start/why");
    let block = Reading::block("start/why");
    reading.over(&block);
    reading.click(&format!("suggest:ask:change|{block}"));
    let words = format!("grip:suggest:words:{block}");
    let r = reading.hands.page.press_at(&words).expect("its words");
    reading.sweep((r[0] + 150.0, r[1] + 6.0), (r[0] + 2.0, r[1] + 6.0));
    reading.click(&format!("suggest:field:change|{block}"));
    reading.typed("Say it shorter");
    reading.click(&format!("suggest:keep:change|{block}"));
    let kept = reading.suggestions();
    let one = &kept.items[0];
    assert_eq!((one.kind.as_str(), one.text.as_str()), ("change", "Say it shorter"));
    let whole = suggestions::words_of(&Reading::found("start/why"));
    assert!(!one.was.is_empty() && whole.starts_with(&one.was) && one.was != whole, "{:?} of {whole:?}", one.was);
    // Beside its words, in the wide desk's margin, where nothing else stands there.
    reading.go("against/claim");
    let place =
        reading.hands.page.whole(&format!("suggest:over:{}", Reading::block("against/claim"))).expect("its own");
    assert!(place[0] > reading.hands.size.0 as f32 / 2.0, "{place:?}");
}

#[test]
fn an_answer_that_arrives_meanwhile_is_kept_and_a_declined_one_stays_open() {
    let mut reading = marking(Reading::desk());
    reading.go("start/why");
    let block = Reading::block("start/why");
    reading.over(&block);
    reading.click(&format!("suggest:ask:comment|{block}"));
    reading.click(&format!("suggest:field:comment|{block}"));
    reading.typed("Is that so?");
    reading.click(&format!("suggest:keep:comment|{block}"));
    let id = reading.suggestions().items[0].id.clone();
    // Answered elsewhere, and not yet heard of here.
    let path = book_suggestions::path(&reading.deck);
    let given = writer::Given { id: &id, kind: "declined", why: "It is.", changed: "" };
    let signed = kotlinx::constant(r#"{"by":"writer","name":"Ai","model":"","connection":"","asked":true,"at":9}"#);
    let answered = writer::answer(&reading.suggestions(), &guide(), given, &signed).expect("read").expect("answered");
    shelf::write(&reading.hands.app, &path, &book_suggestions::write(&answered).expect("written")).expect("written");
    reading.click(&format!("suggest:ask:reply|{id}"));
    reading.click(&format!("suggest:field:reply|{id}"));
    reading.typed("Then say why.");
    reading.click(&format!("suggest:keep:reply|{id}"));
    let one = reading.suggestions().items[0].clone();
    assert_eq!(one.thread.len(), 2, "{:?}", one.thread);
    assert!(one.state == "OPEN" && reading.says("Then say why.") && reading.says("It is."), "{:?}", reading.said());
    // Once the writer has spoken it is withdrawn, never taken away.
    assert!(!reading.has(&format!("suggest:take-back:{id}")));
    reading.click(&format!("suggest:withdraw:{id}"));
    assert_eq!(reading.suggestions().items[0].state, "WITHDRAWN");
    reading.click("suggest:record");
    reading.click(&format!("suggest:ask:reopen|{id}"));
    reading.click(&format!("suggest:keep:reopen|{id}"));
    assert_eq!(reading.suggestions().items[0].state, "OPEN");
}

#[test]
fn passes_are_begun_named_marked_done_and_opened_again_and_saving_says_when() {
    let mut reading = marking(Reading::desk());
    reading.click("suggest:new");
    reading.click("suggest:ask:pass");
    reading.click("suggest:field:pass");
    reading.typed(", in spring");
    reading.click("suggest:keep:pass");
    reading.click("suggest:done");
    let first = reading.suggestions().passes[0].clone();
    assert!(first.done && first.name == "Pass 1, in spring");
    reading.click("suggest:new");
    assert!(reading.says("Pass 2") && reading.says("Open Pass 1, in spring"));
    reading.key_with("s", (true, false));
    assert!(reading.said().iter().any(|said| said.starts_with("Saved ")), "{:?}", reading.said());
    reading.click(&format!("suggest:pass:{}", first.id));
    assert!(reading.says("Pass 1, in spring \u{b7} done"));
}

#[test]
fn a_file_of_suggestions_that_cannot_be_read_is_never_written_over() {
    let mut reading = Reading::desk();
    let path = book_suggestions::path(&reading.deck);
    shelf::write(&reading.hands.app, &path, "not one").expect("written");
    shelf::changed(&mut reading.hands.app);
    let mut reading = marking(reading);
    reading.click("suggest:new");
    assert_eq!(reading.file(&path), "not one");
    assert!(reading.said().iter().any(|said| said.contains("cannot be read by this version of Neue")));
}

#[test]
fn suggestions_on_a_part_taken_out_wait_at_the_end() {
    let mut reading = marking(Reading::desk());
    reading.go("start/why");
    let block = Reading::block("start/why");
    reading.over(&block);
    reading.click(&format!("suggest:ask:delete|{block}"));
    reading.click(&format!("suggest:keep:delete|{block}"));
    assert_eq!(reading.suggestions().items.len(), 1, "a block is struck out without a word");
    let mut gone = guide();
    for section in &mut gone.chapters[0].sections {
        section.blocks.0.retain(|b| b.id() != "start/why");
    }
    let text = guide_book::write(&gone).expect("written");
    shelf::write(&reading.hands.app, &guide_book::path(&reading.deck), &text).expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    for _ in 0..200 {
        reading.wheel(20.0);
        if reading.says("Suggestions on parts rewritten") {
            return;
        }
    }
    panic!("{:?}", reading.said());
}

#[test]
fn a_finger_has_every_control_of_the_outline_and_esc_puts_the_mode_away() {
    let mut reading = marking(Reading::phone());
    assert!(reading.has("suggest:ask:rename|start") && reading.has("suggest:save") == reading.says("Pass 1"));
    let edge = reading.hands.size.0 as f32;
    for name in ["suggest:close", "suggest:new", "suggest:ask:comment|start", "suggest:ask:delete|start"] {
        let r = reading.hands.page.whole(name).unwrap_or_else(|| panic!("no {name}"));
        assert!(r[0] >= 0.0 && r[2] <= edge, "{name} is past the edge: {r:?}");
    }
    reading.key("escape");
    reading.key("escape");
    assert!(!reading.has("suggest:close") && reading.has(page::CLOSE));
}

#[test]
fn a_file_of_suggestions_spoilt_while_the_reader_is_open_is_never_written_over() {
    let mut reading = marking(Reading::desk());
    reading.click("suggest:new");
    let path = book_suggestions::path(&reading.deck);
    shelf::write(&reading.hands.app, &path, "spoilt").expect("written");
    reading.click("suggest:new");
    assert_eq!(reading.file(&path), "spoilt");
}

#[test]
fn a_file_of_suggestions_that_cannot_be_read_just_now_is_left_and_said() {
    let mut reading = marking(Reading::desk());
    reading.click("suggest:new");
    let whole = format!("ai/{}", book_suggestions::path(&reading.deck));
    let kept = |reading: &Reading| reading.hands.app.folder.as_ref().expect("a folder").read(&whole).expect("a file");
    let before = kept(&reading);
    let put = |reading: &Reading, bytes: &[u8]| {
        reading.hands.app.folder.as_ref().expect("a folder").write(&whole, bytes).expect("written");
    };
    put(&reading, &[0xff, 0xfe]);
    // What the reader holds stays on show, and nothing is made of a file it could not read.
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    assert!(reading.says("Pass 1"), "{:?}", reading.said());
    reading.click("suggest:new");
    assert_eq!(kept(&reading), [0xff, 0xfe]);
    let said = reading.said();
    assert!(said.iter().any(|words| words.contains("could not be read just now")), "{said:?}");
    // Readable again, the same press is taken.
    put(&reading, &before);
    reading.click("suggest:new");
    assert_eq!(reading.suggestions().passes.len(), 2);
}

#[test]
fn a_suggestion_that_arrives_meanwhile_is_kept_beside_the_person_s_next() {
    let mut reading = marking(Reading::desk());
    reading.click("suggest:new");
    let path = book_suggestions::path(&reading.deck);
    let mut theirs = reading.suggestions();
    theirs.passes.push(kotlinx::constant(r#"{"id":"p-theirs","name":"From the other desk","at":1,"savedAt":1}"#));
    shelf::write(&reading.hands.app, &path, &book_suggestions::write(&theirs).expect("written")).expect("written");
    reading.click("suggest:new");
    let names: Vec<String> = reading.suggestions().passes.into_iter().map(|p| p.name).collect();
    assert!(names.len() == 3 && names.iter().any(|n| n == "From the other desk"), "{names:?}");
    // So is what is asked in it, and what was taken back there since is gone.
    let item = |id: &str| {
        let text = r#"{"id":"ID","pass":"p-theirs","kind":"comment","target":{"chapter":"start"},"text":"T","at":2}"#;
        kotlinx::constant::<book_suggestions::Suggestion>(&text.replace("ID", id))
    };
    let elsewhere = |reading: &mut Reading, items: &[&str]| {
        let doc = BookSuggestions { items: items.iter().map(|id| item(id)).collect(), ..reading.suggestions() };
        shelf::write(&reading.hands.app, &path, &book_suggestions::write(&doc).expect("written")).expect("written");
        reading.click("suggest:new");
        reading.suggestions().items.into_iter().map(|s| s.id).collect::<Vec<_>>()
    };
    assert_eq!(elsewhere(&mut reading, &["s-one", "s-two"]), ["s-one", "s-two"]);
    assert_eq!(elsewhere(&mut reading, &["s-two", "s-three"]), ["s-two", "s-three"]);
}

#[test]
fn a_pass_that_is_gone_is_no_longer_worked_in_and_the_others_stand_newest_first() {
    let mut reading = marking(Reading::desk());
    let path = book_suggestions::path(&reading.deck);
    let passes = r#"{"version":1,"passes":[{"id":"a","name":"Oldest","at":1,"savedAt":1},
        {"id":"b","name":"Middle","at":2,"savedAt":2},{"id":"c","name":"Newest","at":3,"savedAt":3}],"items":[]}"#;
    let write = |reading: &mut Reading, text: &str| {
        shelf::write(&reading.hands.app, &path, text).expect("written");
        shelf::changed(&mut reading.hands.app);
        reading.settle();
    };
    write(&mut reading, passes);
    let left = |reading: &Reading, id: &str| reading.at(&format!("suggest:pass:{id}")).0;
    assert!(reading.says("Newest") && left(&reading, "b") < left(&reading, "a"));
    write(&mut reading, &passes.replace(r#",{"id":"c","name":"Newest","at":3,"savedAt":3}"#, ""));
    assert!(reading.says("Middle") && reading.has("suggest:pass:a") && !reading.has("suggest:pass:b"));
}

#[test]
fn a_declined_suggestion_can_be_opened_again() {
    let mut reading = Reading::desk();
    let path = book_suggestions::path(&reading.deck);
    let declined = r#"{"version":1,"passes":[{"id":"p","name":"First","at":1,"savedAt":1}],"items":[{"id":"s","pass":"p",
        "kind":"comment","target":{"chapter":"start"},"text":"Is it?","at":1,"thread":[
        {"text":"It is.","at":2,"by":"ai","kind":"declined","name":"Ai"}]},
        {"id":"t","pass":"p","kind":"comment","target":{"chapter":"lines"},"text":"And this?","at":1}]}"#;
    shelf::write(&reading.hands.app, &path, declined).expect("written");
    shelf::changed(&mut reading.hands.app);
    reading = marking(reading);
    assert!(reading.has("suggest:ask:reopen|s") && !reading.has("suggest:ask:edit|s"));
    assert!(!reading.has("suggest:ask:reopen|t") && reading.has("suggest:ask:edit|t"));
}

/// Only the reader's own controls write the person's side (`SuggestionsLawTest`).
#[test]
fn only_the_reader_writes_the_person_s_side() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    let mut folders = vec![crates];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder").flatten() {
            let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
            if path.is_dir() {
                if !["target", "tests", "neue-lanes"].contains(&name.as_str()) {
                    folders.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") && name != "book_suggestions.rs" {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if text.contains("book_suggestions") && text.contains("editor::") {
                    found.push(name);
                }
            }
        }
    }
    assert_eq!(found, ["suggestions.rs"]);
}

#[test]
fn each_endnote_is_named_by_its_place() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| {
        let blocks = &mut book.chapters[2].sections;
        let blocks = blocks.iter_mut().map(|s| &mut s.blocks.0).find(|b| b.iter().any(|b| b.id() == "against/note"));
        let blocks = blocks.expect("the notes' section");
        let at = blocks.iter().position(|b| b.id() == "against/note").expect("the note");
        let guide_book::Block::Note(mut second) = blocks[at].clone() else { panic!("no note") };
        (second.id, second.reference, second.text) = ("against/more".into(), "more".into(), "Three more.".into());
        blocks.insert(at + 1, guide_book::Block::Note(second));
    });
    let mut reading = writing(reading);
    reading.go("against/noted");
    assert!(reading.says("Edit endnote 1") && reading.says("Edit endnote 2"), "{:?}", reading.said());
}

#[test]
fn the_first_chapter_s_sections_are_out_before_it_begins() {
    let mut reading = Reading::desk();
    reading.wheel(1.0);
    assert!(!reading.says("01/04"), "the cover is still at the top");
    assert!(reading.has("reader:go:lines") && reading.has("reader:go:start/idea"));
}

#[test]
fn a_term_opens_on_a_sheet_of_its_own_entry_alone() {
    let mut reading = Reading::desk();
    reading.rewrite(|book| {
        let blocks = book.chapters.iter_mut().flat_map(|c| &mut c.sections).map(|s| &mut s.blocks.0);
        for blocks in blocks {
            let Some(at) = blocks.iter().position(|b| b.id() == "against/term") else { continue };
            let guide_book::Block::Term(mut next) = blocks[at].clone() else { panic!("no term") };
            (next.id, next.term) = ("against/next".into(), "Second wind".into());
            (next.definition, next.also) = ("A turn after the turn.".into(), Vec::new());
            blocks.insert(at + 1, guide_book::Block::Term(next));
        }
        let guide_book::Block::Text(text) = &mut book.chapters[0].sections[0].blocks.0[3] else { panic!("no words") };
        text.text = "Find an Opener, and mind the Second wind.".into();
    });
    reading.go("start/after");
    let link = reading.tags("link:glossary/").into_iter().next().expect("the term in the words");
    reading.click(&link);
    let app = &reading.hands.app;
    let dialog = app.top_dialog().expect("the reader") as &dyn std::any::Any;
    let reader = dialog.downcast_ref::<page::Reader>().expect("the reader");
    let (kit, wide) = (&reading.hands.kit, reader.sheet_wide(&reading.hands.kit));
    let sheet = reader.sheet(kit, app, wide).expect("its sheet");
    let shown: Vec<&str> = sheet.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(shown, [link.split_once("|link:").expect("a link").1]);
}

// ---- what mistakes got past ------------------------------------------------------------------------------------------

#[test]
fn the_words_stay_where_they_are_when_what_is_over_them_grows() {
    let mut reading = Reading::desk();
    reading.go("start/why");
    let place = |reading: &Reading| {
        let app = &reading.hands.app;
        let dialog = app.top_dialog().expect("the reader") as &dyn std::any::Any;
        let reader = dialog.downcast_ref::<page::Reader>().expect("the reader");
        let (kit, wide) = (&reading.hands.kit, reading.hands.size.0);
        let list = reader.list(kit, app, wide).expect("its list");
        let at = list.rows.iter().position(|row| row.id == "start/idea").expect("the first row");
        reader.tops(kit, app, &list, wide)[at] - reading.down()
    };
    let (stood, down) = (place(&reading), reading.down());
    reading.click("reader:edit");
    assert!(reading.down() > down, "the cover and the headings are taller with their words to edit");
    assert_eq!(place(&reading), stood);
    let (stood, down) = (place(&reading), reading.down());
    reading.wheel(1.0);
    assert!(reading.down() > down && place(&reading) < stood, "a turn of the wheel still turns the page");
    reading.wheel(-1.0);
    reading.click("reader:edit");
    reading.go("start");
    assert!(reading.down() < down, "a place gone to is gone to");
}

// ---- what mistakes got past ------------------------------------------------------------------------------------------

#[test]
fn a_guide_that_does_not_read_says_that_it_is_there_and_left_alone() {
    let mut reading = Reading::desk();
    let path = guide_book::path(&reading.deck);
    let there = "The guide\u{2019}s file is there but this version cannot read it. It is left as it is.";
    shelf::write(&reading.hands.app, &path, "{\"chapters\": 7").expect("written");
    shelf::changed(&mut reading.hands.app);
    reading.settle();
    assert!(reading.says("No guide yet") && reading.says(there), "{:?}", reading.said());
    // A deck with none says only that.
    let mut none = Reading::new(Form::Desk, (1920, 1080), 1.0, None);
    none.settle();
    assert!(none.says("No guide yet") && !none.says(there));
}

#[test]
fn a_suggestion_is_timed_by_the_device_s_own_clock() {
    for (zone, says) in
        [((|_| 0) as fn(i64) -> i64, "9 Sep, 01:46"), (|_| 7_200_000, "9 Sep, 03:46"), (|_| -7_200_000, "8 Sep, 23:46")]
    {
        let mut reading = Reading::desk();
        reading.hands.app.zone = zone;
        let suggested = r#"{"version":1,"passes":[{"id":"p","name":"A pass","at":1}],"items":[{"id":"s","pass":"p",
            "kind":"comment","target":{"chapter":"start"},"text":"Is it?","at":1,
            "thread":[{"by":"person","text":"Yes.","at":1000000000000}]}]}"#;
        shelf::write(&reading.hands.app, &book_suggestions::path(&reading.deck), suggested).expect("written");
        reading.click(page::CLOSE);
        reading.open();
        let reading = marking(reading);
        assert!(reading.said().iter().any(|said| said.contains(says)), "{says}: {:?}", reading.said());
    }
}

#[test]
fn a_card_choice_is_written_in_by_hand() {
    let mut reading = writing(Reading::desk());
    reading.go("against/choice");
    reading.click("reader:words:against/choice/0");
    reading.click("editor:field:why");
    reading.typed("Two is right. ");
    reading.click("editor:save");
    let book = guide_book::read(Some(&reading.file(&guide_book::path(&reading.deck)))).expect("a guide");
    let all = book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0);
    let whys: Vec<&str> =
        all.filter_map(|b| if let guide_book::Block::Choice(b) = b { Some(b.why.as_str()) } else { None }).collect();
    assert!(whys.iter().any(|why| why.contains("Two is right.")), "{whys:?}");
}

/// Every line of the guide's is worked as every other field is (B673): the search, a note, a passage, the cover's line.
#[test]
fn what_is_written_in_a_guide_is_worked_as_every_field_is() {
    let mut reading = Reading::desk();
    reading.click(page::INDEX);
    reading.hands.works_with("reader:find", "reed pond");
    let mut reading = Reading::desk();
    reading.go("start/why");
    let marks = reading.hands.page.whole("reader:marks:start/why").expect("the marks' room");
    reading.hands.dispatch(Input::Moved(marks[0] + 40.0, marks[3] - 4.0));
    reading.click("reader:note:start/why");
    let presses = reading.hands.page.presses();
    let note =
        presses.iter().find(|(press, _)| press.text).map(|(press, _)| press.name.clone()).expect("a note's line");
    reading.hands.works_with(&note, "reed pond");
    let mut reading = writing(Reading::desk());
    reading.go("start/why");
    reading.click("reader:words:start/why/0");
    reading.hands.works_with("editor:field:text", "reed pond");
    let mut reading = writing(Reading::desk());
    reading.click("reader:tagline");
    reading.click("tagline:template:custom");
    reading.hands.works_with("tagline:caption", "reed pond");
}

/// `B327`: every field of the reader and of its editors is chosen in, copied from and taken back.
#[test]
fn the_reader_s_fields_are_chosen_in() {
    let mut reading = Reading::desk();
    reading.click(page::INDEX);
    reading.click("reader:find");
    reading.hands.chooses("the search");
    let mut reading = writing(Reading::desk());
    reading.click("reader:tagline");
    reading.click("tagline:template:custom");
    for name in ["tagline:figure", "tagline:caption"] {
        reading.click(name);
        reading.hands.chooses(name);
    }
    let mut reading = Reading::desk();
    reading.go("start/why");
    let marks = reading.hands.page.whole("reader:marks:start/why").expect("the marks' room");
    reading.hands.dispatch(Input::Moved(marks[0] + 40.0, marks[3] - 4.0));
    reading.click("reader:highlight:on/start/why");
    reading.click("reader:note:start/why");
    reading.hands.chooses("a note");
    let mut reading = marking(Reading::desk());
    reading.over("start");
    reading.click("suggest:ask:rename|start");
    reading.click("suggest:field:rename|start");
    reading.hands.chooses("a suggestion");
    let mut reading = writing(Reading::desk());
    reading.click("reader:design");
    reading.click("home:importing");
    reading.click("home:imported");
    reading.hands.chooses("a design");
    let mut reading = writing(Reading::desk());
    reading.click("reader:title");
    reading.click("editor:field:title");
    reading.hands.chooses("the title");
    reading.key("escape");
    assert!(reading.says("Discard your unsaved changes?"));
    let field = |r: &Reading| r.hands.shell.field(&r.hands.app).map(str::to_string);
    let (was, dispatch) = (field(&reading), Input::Key("a", true, false, false));
    reading.hands.dispatch(dispatch);
    reading.key("delete");
    assert_eq!(field(&reading), was, "nothing is written while it asks");
}

#[test]
fn a_deck_profile_is_made_on_present_of_the_guides_own_deck() {
    let mut reading = Reading::desk();
    reading.click(page::TOOLS);
    reading.click("tools:profile");
    reading.settle();
    assert_eq!(reading.hands.shell.page(), PageId::Present);
    assert!(reading.says("Make the profile"), "{:?}", reading.said());
    assert!(reading.says("4 of 4 chapters"), "{:?}", reading.said());
}

/// `check(!swarmWritesOnDesk(…))`, before a passage, the cover's line and the home are kept: the words stay in the editor.
#[test]
fn an_edit_waits_while_the_desk_s_campaign_writes_the_guide() {
    let mut reading = writing(Reading::desk());
    let desk = common::far_desk::FarDesk::of(&mut reading.hands.app);
    let running = common::far_desk::says(&reading.deck, "running", 0);
    let before = reading.file(&guide_book::path(&reading.deck));
    let updates = "Your desk is updating this guide. Pause the campaign or edit on the desk.";
    let tagline = "Your desk is updating this guide. Edit its tagline on the desk or pause that campaign.";
    let tries: [(&str, &[&str], &str); 3] = [
        ("reader:tagline", &["tagline:template:custom", "tagline:caption"], tagline),
        ("reader:design", &["home:custom", "home:desktop:small"], updates),
        ("reader:words:start/why/0", &["editor:field:text"], updates),
    ];
    for (opens, presses, why) in tries {
        desk.shows(Some(running.clone()));
        if opens.contains("words") {
            reading.go("start/why");
        }
        reading.click(opens);
        for press in presses {
            reading.click(press);
        }
        if !opens.contains("design") {
            reading.typed("Say so. ");
        }
        reading.click("editor:save");
        assert!(reading.says(why) && reading.has("editor:save"), "{opens}: {:?}", reading.said());
        assert_eq!(reading.file(&guide_book::path(&reading.deck)), before, "{opens}");
        // Paused, the same words are kept with the next press.
        desk.shows(Some(common::far_desk::says(&reading.deck, "paused", 0)));
        reading.click("editor:save");
        assert!(!reading.has("editor:save"), "{opens}: {:?}", reading.said());
        assert_ne!(reading.file(&guide_book::path(&reading.deck)), before, "{opens}");
        let path = guide_book::path(&reading.deck);
        shelf::write(&reading.hands.app, &path, &before).expect("put back");
        shelf::changed(&mut reading.hands.app);
        reading.settle();
    }
}

/// A guide somebody else wrote, made bad: it is drawn from its first page to its last, or said not to read, within a moment.
#[test]
fn a_broken_guide_is_drawn_or_said_not_to_read() {
    let mut dice = Dice(hurt::seed());
    let mut good = hurt::documents("guide-book");
    good.retain(|text| text.contains("chapters"));
    good.push(GUIDE.to_string());
    let (mut desk, mut phone) = (Reading::desk(), Reading::phone());
    for n in 0..hurt::cases(12) {
        let one = if n % 2 == 0 { GUIDE.to_string() } else { dice.pick(&good).clone() };
        let bad = hurt::spoilt(&mut dice, &[one]);
        for of in [&mut desk, &mut phone] {
            let begun = std::time::Instant::now();
            shelf::write(&of.hands.app, &guide_book::path(&of.deck), &bad).expect("the guide is written");
            of.open();
            for _ in 0..6 {
                of.wheel(-40.0);
            }
            assert!(
                begun.elapsed().as_secs() < 20,
                "{n} took {:?}: {}",
                begun.elapsed(),
                bad.chars().take(300).collect::<String>()
            );
        }
    }
}

/// What a listener is told of the guide, in order: a heading by its depth, the words, a table's rows, a control in brackets.
fn told(reading: &Reading) -> Vec<String> {
    let page = reading.hands.page.said();
    let list = page.all().into_iter().find(|s| s.does == Does::Scrolls(LIST.into())).expect("the guide's list");
    let line = |s: &&Said| match (s.what, &s.does) {
        (What::Heading, _) => format!("{} {}", "#".repeat(usize::from(s.level.unwrap_or(0))), s.name),
        (What::Switch, _) => format!("[{}] {}", if s.on == Some(true) { "x" } else { " " }, s.name),
        (_, Does::Press(_)) => format!("({})", s.name),
        _ => s.name.clone(),
    };
    list.all().iter().skip(1).map(line).collect()
}

/// Every line a listener comes to as the guide is moved on from where it stands to its end, once each.
fn heard(reading: &mut Reading) -> Vec<String> {
    let (mut all, mut last) = (Vec::<String>::new(), Vec::new());
    for _ in 0..400 {
        let now = told(reading);
        if now == last {
            return all;
        }
        for line in &now {
            if !all.contains(line) {
                all.push(line.clone());
            }
        }
        last = now;
        reading.hands.dispatch(Input::Asked(&Does::Scrolls(LIST.into()), neue_pages::desk::Ask::On));
        reading.settle();
    }
    panic!("the guide has no end");
}

#[test]
fn a_guide_is_read_from_its_title_to_its_sources_by_the_tree_alone() {
    for begin in [Reading::desk, Reading::phone] {
        let mut reading = begin();
        let quiet = told(&reading);
        assert!(!quiet.iter().any(|line| line.starts_with('#')), "nobody listens: {quiet:?}");
        reading.hands.app.listened = true;
        reading.settle();
        let all = heard(&mut reading);
        // The headings are the guide's own, in its order and each as deep as it is.
        let deep = |n: usize| {
            all.iter().filter_map(move |l| l.strip_prefix(&format!("{} ", "#".repeat(n)))).collect::<Vec<_>>()
        };
        assert_eq!(deep(1), ["Lantern Parade"]);
        let chapters = [
            "Contents",
            "Chapter 1: Start here",
            "Chapter 2: The lines",
            "Chapter 3: Against other decks",
            "Chapter 4: Not written yet",
            "Glossary",
            "Sources",
        ];
        assert_eq!(deep(2), chapters);
        let sections =
            ["The idea", "The deck list", "One card", "How often", "Marsh Choir", "Hands to solve", "Opener"];
        assert_eq!(deep(3), sections);
        // A paragraph whole, a table by its rows, a chart by its values, a board by its cards; in the book's order.
        let in_order = [
            "(Chapter 2: The lines)",
            "## Chapter 1: Start here",
            "Made-up Lantern is the starter. It finds Made-up Heron, and the Heron finds the rest of the Parade.",
            "(More about lamps)",
            "#### Tip, Made-up Heron",
            "(Show Figure 2.1)",
            "[ ] Name the three openers",
            "[ ] Say what stops the first of them",
            "Made-up Abacus: Keep it for the play the other side cannot do without.",
            "From: Made-up Lantern; Action: finds; To: Made-up Heron",
            "1. Made-up Lantern, Main Phase 1",
            "Stopped by: Made-up Abacus",
            "(Board after step 2, Made-up Heron)",
            "The board after step 3 of 3: face up: Made-up Quarry; set: Made-up Bobbin",
            "1. Before anything.",
            "Any opener: 74%",
            "Copies: 9, Now; Five cards, going first: 74%; Six cards, going second: 81%",
            "Your hand: Lantern; Empty: Play it; One card: Play it late",
            "Hand 2 of 2: Made-up Abacus, Made-up Abacus, Made-up Bobbin, Made-up Pergola, Made-up Quill",
            "[ ] Count the Side Deck",
            "[ ] Shuffle well",
            "[ ] Say hello",
            "(Show note 1)",
            "#### Note 1",
            "A made-up friend",
        ];
        let places: Vec<usize> = in_order
            .iter()
            .map(|line| {
                all.iter().position(|own| own == line).unwrap_or_else(|| panic!("{line} is not heard: {all:#?}"))
            })
            .collect();
        assert!(places.is_sorted(), "{places:?}\n{all:#?}");
        // What is kept back is kept back from a listener too, and what does nothing is not offered.
        assert!(
            !all.iter().any(|line| line.contains("Lantern first, then set both") || line == "2. The Lantern is up.")
        );
        assert!(!all.iter().any(|line| ["(Show)", "(Open)", "(Tick)"].contains(&line.as_str())), "{all:#?}");
    }
}

#[test]
fn what_is_done_in_a_guide_is_heard() {
    let mut reading = Reading::desk();
    reading.hands.app.listened = true;
    let press = |reading: &mut Reading, name: &str| {
        let page = reading.hands.page.said();
        let own = page.all().into_iter().find(|s| s.name == name && matches!(s.does, Does::Press(_)));
        let own = own.unwrap_or_else(|| panic!("no {name}: {:#?}", told(reading))).clone();
        assert!(reading.hands.dispatch(Input::Asked(&own.does, neue_pages::desk::Ask::Press)).handled, "{name}");
        reading.settle();
    };
    let has = |reading: &Reading, line: &str| told(reading).iter().any(|own| own == line);
    reading.go("against/check");
    press(&mut reading, "Shuffle well");
    assert!(has(&reading, "[x] Shuffle well") && has(&reading, "[ ] Say hello"));
    reading.go("against/hands");
    press(&mut reading, "Show the answer");
    assert!(has(&reading, "Lantern first, then set both."), "{:#?}", told(&reading));
    reading.go("lines/one");
    press(&mut reading, "Board after step 1, Made-up Lantern");
    let board = "The board after step 1 of 3: ";
    assert!(told(&reading).iter().any(|line| line.starts_with(board)), "{:#?}", told(&reading));
    reading.go("lines/stepper");
    press(&mut reading, "Next step");
    assert!(told(&reading).iter().any(|line| line == "2. The Lantern is up."), "{:#?}", told(&reading));
}

#[test]
fn words_a_listener_comes_to_out_of_sight_are_brought_into_it() {
    let mut reading = Reading::desk();
    reading.hands.app.listened = true;
    reading.settle();
    let words = |reading: &Reading| -> Vec<Said> {
        let page = reading.hands.page.said();
        page.all().into_iter().filter(|s| matches!(s.does, Does::Stands(_))).cloned().collect()
    };
    let foot = reading.hands.size.1 as f32;
    let next = words(&reading).into_iter().find(|s| s.at[1] >= foot).expect("what comes next is told");
    assert!(reading.hands.dispatch(Input::Asked(&next.does, neue_pages::desk::Ask::Show)).redraw);
    reading.settle();
    let now = words(&reading).into_iter().find(|s| s.id == next.id).expect("the same words");
    assert!(now.at[1] >= 0.0 && now.at[1] < foot * 0.6, "{:?}", now.at);
    assert_eq!(now.name, next.name);
}

/// B1888: with no network a board's cards were "Ma de…" and the deck in its groups white squares. Their names stand under the board, and the deck
/// in words, until the pictures are here; and every row keeps its own room meanwhile.
#[test]
fn a_guide_s_boards_and_deck_are_read_by_name_while_no_picture_is_to_be_had() {
    for (form, size, density) in [(Form::Phone { tall: true }, (720, 24_000), 2.0), (Form::Desk, (1920, 12_000), 1.0)] {
        let mut reading = Reading::new(form, size, density, Some(GUIDE));
        let why = "so the cards stand by name";
        let by_name = |reading: &Reading| reading.said().iter().filter(|said| said.starts_with("By name: ")).count();
        let stood = reading.hands.page.cut_words();
        assert!(by_name(&reading) == 0, "{:?}", reading.said());
        let faces = std::mem::take(&mut reading.hands.app.faces);
        for card in reading.hands.app.builder.cards.cards().to_vec() {
            reading.hands.app.faces.miss(card.id.0);
        }
        reading.settle();
        for _ in 0..3 {
            reading.settle();
            // At a desk a card is large enough to carry its own, but in the deck's rows of fifteen.
            let many = if form.phone() { 5 } else { 1 };
            assert!(by_name(&reading) >= many, "{form:?}, {}: {:?}", by_name(&reading), reading.said());
            assert!(reading.said().iter().any(|said| said.contains(why)));
        }
        drop(stood);
        reading.hands.app.faces = faces;
        reading.settle();
        reading.settle();
        assert!(by_name(&reading) == 0 && !reading.said().iter().any(|said| said.contains(why)));
    }
}
