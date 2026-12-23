//! The guide's reader pressed as a window presses it, over a made-up guide in a data folder of its own: what each press, key
//! and turn of the wheel does is what Kotlin's does (`BookReader.kt`).

mod common;

use common::hands::Hands;
use neue_core::ai::report::book::book_notes;
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::reader::page::{self, CONTENTS, LIST, SHEET};
use neue_pages::reader::shelf::{self, Books};
use neue_pages::shell::PageId;
use neue_profile::DataRoot;
use tempfile::TempDir;

/// The made-up guide's text.
const GUIDE: &str = include_str!("../../../../fixtures/ui/reader/guide.json");

/// The guide of the deck on the builder, open in a window.
struct Reading {
    hands: Hands,
    deck: String,
    _dir: TempDir,
}

impl Reading {
    fn new(form: Form, (width, height): (i32, i32), density: f32, guide: Option<&str>) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut hands = Hands::new(form, width, height, density);
        hands.app.library = Some(neue_store::open(&root).expect("the database"));
        hands.app.folder = Some(root);
        library::save_builder(&mut hands.app).expect("the deck is saved");
        let deck = hands.app.builder.deck_id.clone().expect("a kept deck");
        if let Some(guide) = guide {
            shelf::write(&hands.app, &guide_book::path(&deck), guide).expect("the guide is written");
        }
        let mut reading = Reading { hands, deck, _dir: dir };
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
        self.hands.dispatch(Input::Typed(words));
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
    for name in [page::CLOSE, page::INDEX, page::UPDATE, page::TOOLS] {
        let r = reading.hands.page.press_at(name).unwrap_or_else(|| panic!("{name}"));
        assert!(r[0] >= 0.0 && r[2] <= 720.0, "{name}: {r:?}");
    }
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
    for reading in [Reading::desk(), Reading::phone()] {
        let mut reading = writing(reading);
        reading.go("start/why");
        let touched = reading.tags("").iter().any(|tag| tag.starts_with("reader:tag:start/why|"));
        assert!(!touched, "nothing in the words is touched while they are written in");
        reading.click("reader:words:start/why/0");
        reading.click("editor:field:text");
        reading.typed("Say so. ");
        let before = reading.file(&guide_book::path(&reading.deck));
        reading.click("editor:cancel");
        assert!(reading.says("Discard your unsaved changes?"));
        reading.click("editor:keep");
        reading.click("editor:save");
        let after = reading.file(&guide_book::path(&reading.deck));
        assert!(after != before && after.contains("Say so. "), "nothing was saved");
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

#[test]
fn a_guide_is_kept_as_a_print_a_page_and_a_file() {
    let mut reading = Reading::desk();
    reading.click(page::TOOLS);
    for (words, end) in [("PDF", ".pdf"), ("Slides", ".pdf"), ("HTML", ".html"), ("JSON", ".json")] {
        reading.click(&format!("tools:keep:{words}"));
        let kept = reading.hands.app.asked.pop();
        let Some(Ask::KeepDocument { name, bytes }) = kept else { panic!("{words}: {kept:?}") };
        assert!(name.to_lowercase().ends_with(end) && bytes.len() > 1_000, "{name}, {}", bytes.len());
    }
}
