//! A guide's reviews, by Kotlin's tests' own names (`ReviewCenterTest`, `GuideTextEditTest`), and the Review Center and
//! Update guide pressed as a window presses them. Every guide here is made up.

use neue_pages_common as common;

use common::far_desk::{FarDesk, says};
use common::hands::Hands;
use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::ai::report::book::guide_review::{self, Against, ReviewItem};
use neue_core::ai::report::book::review_record::{ReviewRecord, ReviewStatus};
use neue_core::kotlinx::constant;
use neue_core::sync::sha256;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::reader::editing::{self, Place};
use neue_pages::reader::page::{self, UPDATE};
use neue_pages::reader::reviewing::{self, Change, Checked, Filter};
use neue_pages::reader::shelf::{self, Books};
use neue_profile::DataRoot;
use tempfile::TempDir;

const BOOK: &str = r#"{"title":"Guide","deckPrint":"current","futureRoot":true,"chapters":[
    {"id":"ch","title":"Timing","deckPrint":"earlier","futureValue":"Keep","sections":[{"id":"s","title":"Window","blocks":[
    {"type":"text","id":"a","text":"I keep a copy."},{"type":"text","id":"b","text":"At 50% of hands."}]}]},
    {"id":"two","title":"Second","deckPrint":"earlier","sections":[{"id":"t","title":"Example","blocks":[
    {"type":"text","id":"c","text":"One more."}]}]}]}"#;
const PRINT: Checked<'static> = Checked { print: "current", deck: None };

/// The guide of the deck on the builder, with a window over it.
struct Desk {
    hands: Hands,
    deck: String,
    _dir: TempDir,
}

fn scoped() -> BookNotes {
    let mut notes = BookNotes::default();
    notes.review_scope = "Test format".into();
    notes
}

fn rows(book: &GuideBook, notes: &BookNotes) -> Vec<ReviewItem> {
    let against = Against { deck_print: "current", deck: None, teaching_hash: None, now: library::now() };
    guide_review::scan(book, notes, against).expect("its passages")
}

/// An open question on the passage called `key`.
fn question(key: &str) -> ReviewRecord {
    let all = rows(&guide_book::read(Some(BOOK)).expect("a guide"), &scoped());
    let revision = &all.iter().find(|i| i.key == key).expect("the passage").revision;
    constant(&format!(r#"{{"revision":"{revision}","status":"TESTING","reason":"Private {key}","at":10}}"#))
}

impl Desk {
    fn new(form: Form, (width, height): (i32, i32), density: f32) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut hands = Hands::new(form, width, height, density);
        hands.app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
        hands.app.folder = Some(root);
        library::save_builder(&mut hands.app).expect("the deck is saved");
        let deck = hands.app.builder.deck_id.clone().expect("a kept deck");
        let own = Desk { hands, deck, _dir: dir };
        own.write(&guide_book::path(&own.deck), BOOK);
        own.write(&book_notes::path(&own.deck), &book_notes::write(&scoped()).expect("written"));
        own
    }

    fn wide() -> Self {
        Self::new(Form::Desk, (1920, 1080), 1.0)
    }

    fn write(&self, path: &str, text: &str) {
        shelf::write(&self.hands.app, path, text).expect("written");
    }

    fn raw(&self) -> String {
        shelf::read(&self.hands.app, &guide_book::path(&self.deck)).expect("the guide")
    }

    fn book(&self) -> GuideBook {
        guide_book::read(Some(&self.raw())).expect("a guide").with_ids()
    }

    fn notes(&self) -> BookNotes {
        shelf::marks(&self.hands.app, &self.deck)
    }

    fn save(&self, base: &BookNotes, change: &Change<'_>) -> Result<usize, String> {
        reviewing::save(&self.hands.app, &self.deck, base, PRINT, change)
    }

    // ---- the window ----

    fn open(mut self) -> Self {
        page::open(&mut self.hands.app, None);
        self.settle();
        self
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.hands.lay_out();
        }
    }

    fn click(&mut self, name: &str) {
        let r = self.hands.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name} to press"));
        let at = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.hands.dispatch(Input::Moved(at.0, at.1));
        self.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        self.hands.clock += 40;
        self.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        // A hand's next press is no sooner; two a moment apart are a double-click.
        self.hands.clock += 1_000;
        self.settle();
    }

    /// Turned to, where it is below what is in sight.
    fn reach(&mut self, name: &str) {
        for _ in 0..12 {
            if self.hands.page.press_at(name).is_some() {
                return;
            }
            let (width, height) = self.hands.size;
            self.hands.dispatch(Input::Moved(width as f32 / 2.0, height as f32 / 2.0));
            let turn = Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 3.0 };
            self.hands.dispatch(Input::Wheel(turn));
            self.settle();
        }
        panic!("{name} is not reached in {:?}: {:?}", self.hands.size, self.said());
    }

    fn typed(&mut self, words: &str) {
        self.hands.typed(words);
        self.settle();
    }

    fn said(&self) -> Vec<String> {
        self.hands.page.readings().into_iter().map(|r| r.value).collect()
    }

    fn says(&self, words: &str) -> bool {
        self.said().iter().any(|said| said.contains(words))
    }

    /// Asked of the reader by its own control's name.
    fn ask(&mut self, name: &str) {
        self.hands.app.with(|books: &mut Books, _| books.asked = Some(name.to_string()));
        self.settle();
    }
}

#[test]
fn read_modify_write_preserves_marks_other_decisions_and_disclosure() {
    let desk = Desk::wide();
    let notes = scoped();
    desk.save(&notes, &Change::Decision("a", question("a"))).expect("saved");
    shelf::save_marks(&desk.hands.app, &desk.deck, &notes, &notes.note("a", "Keep this note", 1)).expect("saved");
    desk.save(&notes, &Change::Decision("b", question("b"))).expect("saved");
    let merged = desk.notes();
    assert_eq!(merged.of("a").map(|m| m.note.as_str()), Some("Keep this note"));
    assert_eq!(merged.reviews.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    assert!(desk.save(&notes, &Change::Decision("a", question("a"))).is_err());
    let place = Place { methodology: true, ..Place::default() };
    let base = editing::edit_at(&desk.book(), &place).expect("the disclosure");
    let draft = |said: &str| vec![("methodology".to_string(), said.to_string())];
    let app = &desk.hands.app;
    editing::save_text(app, &desk.deck, &base, &draft("Reviewed by the pilot")).expect("saved");
    assert!(desk.book().updated_at > 0);
    assert_eq!(desk.book().methodology, "Reviewed by the pilot");
    assert!(!desk.raw().contains("Private a"));
    assert_eq!(desk.notes(), merged);
    assert!(editing::save_text(app, &desk.deck, &base, &draft("Old draft")).is_err());
}

#[test]
fn changed_text_or_scope_cannot_receive_an_older_decision() {
    let desk = Desk::wide();
    let (notes, path) = (scoped(), guide_book::path(&desk.deck));
    desk.write(&path, &BOOK.replace("I keep", "I remove"));
    assert!(desk.save(&notes, &Change::Decision("a", question("a"))).is_err());
    desk.write(&path, BOOK);
    desk.save(&notes, &Change::Scope("new date")).expect("saved");
    assert!(desk.save(&notes, &Change::Decision("a", question("a"))).is_err());
    assert!(desk.notes().reviews.is_empty());
}

#[test]
fn importing_questions_is_version_bound_and_searchable() {
    let desk = Desk::wide();
    let hash = sha256::hex_text(&desk.raw());
    let report = format!(r#"{{"book_sha256":"{hash}","notes":{{"a":["Test","Look for exception"]}}}}"#);
    assert_eq!(desk.save(&scoped(), &Change::Findings(&report)), Ok(1));
    let out = desk.notes();
    let items = rows(&desk.book(), &out);
    let only = |filter, search: &str| {
        let shown = reviewing::queue(&items, &out, filter, search);
        shown.iter().map(|i| i.key.clone()).collect::<Vec<_>>()
    };
    assert_eq!(only(Filter::Open, "EXCEPTION"), ["a"]);
    assert_eq!(only(Filter::Saved, ""), ["a"]);
    assert_eq!(only(Filter::Findings, "").last().map(String::as_str), Some("a"));
    assert_eq!(only(Filter::Release, "").len(), 8);
    assert!(!items.iter().any(|i| i.complete));
    assert!(desk.save(&out, &Change::Findings(&report)).is_err());
}

#[test]
fn review_updates_only_the_selected_deck_stamp_and_retains_newer_fields() {
    let desk = Desk::wide();
    let first = desk.book();
    let chapter = &first.chapters[1];
    reviewing::mark_reviewed(&desk.hands.app, &desk.deck, chapter, "new").expect("saved");
    let after = desk.book();
    assert!(after.updated_at > first.updated_at);
    let mut wanted = first.clone();
    wanted.updated_at = after.updated_at;
    wanted.chapters[1].deck_print = "new".into();
    assert_eq!(after, wanted);
    assert!(desk.raw().contains("futureValue") && desk.raw().contains("futureRoot"));
    assert!(reviewing::mark_reviewed(&desk.hands.app, &desk.deck, chapter, "other").is_err());
    assert_eq!(desk.book(), after);
}

#[test]
fn a_narrow_reader_can_find_a_passage_and_save_an_open_question() {
    for form in [(Form::Phone { tall: true }, (720, 1560), 2.0), (Form::Phone { tall: false }, (1560, 720), 2.0)] {
        let mut desk = Desk::new(form.0, form.1, form.2).open();
        let before = desk.raw();
        desk.ask("reader:reviews");
        desk.click("reviews:filter:5");
        assert!(desk.says("Check the exact edition before publishing"));
        desk.click("reviews:filter:6");
        desk.click("reviews:find");
        desk.hands.chooses("the Review Center's search");
        for _ in 0..2 {
            desk.hands.dispatch(Input::Key("backspace", false, false, false));
        }
        desk.typed("I keepsake");
        assert!(desk.says("No passages in this view."));
        for _ in 0.."sake".len() {
            desk.hands.dispatch(Input::Key("backspace", false, false, false));
        }
        desk.settle();
        desk.reach("reviews:passage:a");
        desk.click("reviews:passage:a");
        assert!(desk.says("Review passage"));
        desk.reach("reviews:status:5");
        desk.click("reviews:status:5");
        desk.click("reviews:save");
        assert_eq!(desk.notes().review("a").map(|r| r.status), Some(ReviewStatus::Testing));
        assert!(desk.says("Decision saved \u{b7} Still testing"));
        assert_eq!(desk.raw(), before);
    }
}

/// B843, as every dialog that scrolls itself does.
#[test]
fn a_passage_is_looked_for_over_the_keyboard_of_a_phone_lying_down() {
    let mut desk = Desk::wide().open();
    desk.ask("reader:reviews");
    desk.hands.low("reviews:find", None);
}

#[test]
fn a_decision_half_written_is_asked_about_before_it_goes() {
    let mut desk = Desk::wide().open();
    desk.ask("reader:reviews");
    desk.click("reviews:passage:a");
    desk.click("reviews:reason");
    desk.typed("Is that so?");
    desk.hands.dispatch(Input::Key("escape", false, false, false));
    desk.settle();
    assert!(desk.hands.page.press_at("reviews:discard").is_some());
    desk.click("reviews:keep");
    desk.click("reviews:save");
    assert_eq!(desk.notes().review("a").map(|r| r.reason.clone()), Some("Is that so?".into()));
    desk.click("reviews:passage:a");
    desk.click("reviews:status:3");
    let save = desk.hands.page.presses().into_iter().find(|(p, _)| p.name == "reviews:save").expect("Save").0;
    assert!(save.off, "verified by nobody, on nothing");
    desk.click("reviews:back");
    desk.click("reviews:discard");
    assert_eq!(desk.notes().review("a").map(|r| r.status), Some(ReviewStatus::Open));
}

#[test]
fn the_scope_is_kept_and_a_report_chosen_adds_its_questions() {
    let mut desk = Desk::wide().open();
    desk.ask("reader:reviews");
    desk.click("reviews:setup");
    desk.click("reviews:scope");
    desk.typed(", spring");
    desk.click("reviews:save");
    assert_eq!(desk.notes().review_scope, "Test format, spring");
    desk.click("reviews:setup");
    desk.click("reviews:import");
    assert_eq!(desk.hands.app.asked.pop(), Some(Ask::ChooseFindings));
    let report =
        format!(r#"{{"book_sha256":"{}","notes":{{"b":["Test","Count it again"]}}}}"#, sha256::hex_text(&desk.raw()));
    desk.hands.app.with(|books: &mut Books, _| books.picked = Some(("found.json".into(), report.into_bytes())));
    desk.settle();
    assert!(desk.says("1 finding added for review") && desk.says("Count it again"), "{:?}", desk.said());
    desk.click("reviews:setup");
    desk.click("reviews:export");
    let Some(Ask::KeepDocument { name, bytes, .. }) = desk.hands.app.asked.pop() else { panic!("nothing to keep") };
    assert_eq!(name, "Private guide review.csv");
    assert!(String::from_utf8(bytes).expect("words").contains("Count it again"));
}

#[test]
fn a_passage_is_read_in_context_and_written_in_from_its_review() {
    let mut desk = Desk::wide().open();
    desk.ask("reader:reviews");
    desk.click("reviews:passage:c");
    desk.click("reviews:edit");
    desk.click("editor:field:text");
    desk.typed("Not ");
    desk.click("editor:save");
    assert!(desk.raw().contains("Not One more.") || desk.raw().contains("One more.Not "));
    desk.click("reviews:passage:c");
    desk.click("reviews:visit");
    assert!(desk.hands.page.press_at("reviews:setup").is_none(), "the page is shown");
    let visited = desk.hands.app.scrolled(page::LIST);
    desk.hands.app.with(|books: &mut Books, _| books.jump = Some("two".into()));
    desk.settle();
    let chapter = desk.hands.app.scrolled(page::LIST);
    desk.hands.app.with(|books: &mut Books, _| books.jump = Some("c".into()));
    desk.settle();
    assert_eq!(visited, desk.hands.app.scrolled(page::LIST), "the block itself, and not its chapter at {chapter}");
    assert!(visited > 0);
}

#[test]
fn a_chapter_is_marked_reviewed_and_the_reminder_put_away_until_the_deck_changes() {
    let mut desk = Desk::wide().open();
    assert!(desk.says("Update (!)"));
    let long = format!(r#""text":"One more.{}""#, " And then one more, said at some length.".repeat(200));
    desk.write(&guide_book::path(&desk.deck), &BOOK.replace(r#""text":"One more.""#, &long));
    shelf::changed(&mut desk.hands.app);
    desk.settle();
    desk.hands.app.with(|books: &mut Books, _| books.jump = Some("ch".into()));
    desk.settle();
    desk.click(UPDATE);
    assert!(desk.says("Chapter 01") && desk.says("Changes to check"));
    desk.click("review:done");
    assert!(desk.hands.page.press_at("review:close").is_none(), "it goes once it is done");
    let book = desk.book();
    assert!(book.chapters[0].deck_print != "earlier" && book.chapters[1].deck_print == "earlier");
    desk.click(UPDATE);
    assert!(desk.says("This chapter matches the current deck."));
    desk.click("reader:reminder");
    desk.click("review:close");
    assert!(!desk.says("Update (!)") && desk.says("Update"));
    // Put away, it is still away when the guide is opened again; another deck is another matter.
    desk.click(page::CLOSE);
    let mut desk = desk.open();
    assert!(!desk.says("Update (!)"));
    desk.click(UPDATE);
    desk.click("reader:numbers");
    assert!(desk.hands.page.press_at("review:close").is_none());
    desk.click(page::CLOSE);
    desk.hands.app.builder.deck.main.pop();
    let desk = desk.open();
    assert!(desk.says("Update (!)"));
}

#[test]
fn a_chapter_is_not_marked_reviewed_while_the_desk_s_campaign_writes_the_guide() {
    let mut desk = Desk::wide().open();
    let far = FarDesk::of(&mut desk.hands.app);
    far.shows(Some(says(&desk.deck, "running", 0)));
    let long = format!(r#""text":"One more.{}""#, " And then one more, said at some length.".repeat(200));
    desk.write(&guide_book::path(&desk.deck), &BOOK.replace(r#""text":"One more.""#, &long));
    shelf::changed(&mut desk.hands.app);
    desk.settle();
    desk.hands.app.with(|books: &mut Books, _| books.jump = Some("ch".into()));
    desk.settle();
    let was = desk.book();
    desk.click(UPDATE);
    desk.click("review:done");
    assert!(desk.says("Pause the campaign before reviewing this chapter."));
    assert_eq!(desk.book(), was, "nothing is written");
    far.shows(Some(says(&desk.deck, "paused", 0)));
    desk.click("review:done");
    assert!(desk.hands.page.press_at("review:close").is_none() && desk.book() != was, "it is once the desk waits");
}

// ---- what review asked for --------------------------------------------------------------------------------------------

fn item(key: &str, more: impl Fn(&mut ReviewItem)) -> ReviewItem {
    let all = rows(&guide_book::read(Some(BOOK)).expect("a guide"), &scoped());
    let mut one = all.into_iter().find(|i| i.key == "a").expect("a passage");
    one.key = key.into();
    (one.status, one.stale, one.complete, one.release, one.needs_second) =
        (ReviewStatus::Open, false, false, false, false);
    one.blocker = String::new();
    more(&mut one);
    one
}

#[test]
fn the_queue_shows_what_each_view_is_for_and_what_to_check_first() {
    let mut notes = scoped();
    notes.reviews = vec![("known".into(), question("a"))];
    let items = [
        item("plain", |_| ()),
        item("known", |i| i.status = ReviewStatus::Testing),
        item("blocked", |i| i.blocker = "Count it".into()),
        item("stale", |i| i.stale = true),
        item("second", |i| i.needs_second = true),
        item("checked", |i| (i.needs_second, i.complete, i.status) = (true, true, ReviewStatus::Verified)),
        item("gate", |i| (i.release, i.status) = (true, ReviewStatus::Author)),
    ];
    let shown = |filter| {
        let shown = reviewing::queue(&items, &notes, filter, "");
        shown.iter().map(|i| i.key.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(shown(Filter::Open), ["stale", "blocked", "known", "plain", "second"]);
    assert_eq!(shown(Filter::Findings), ["blocked", "known"]);
    assert_eq!(shown(Filter::Author), ["known"]);
    assert_eq!(shown(Filter::External), ["second"]);
    assert_eq!(shown(Filter::Saved), ["known"]);
    assert_eq!(shown(Filter::Release), ["gate"]);
    assert_eq!(shown(Filter::All).len(), items.len());
}

#[test]
fn a_scope_changed_elsewhere_refuses_a_decision_and_a_scope() {
    let desk = Desk::wide();
    let mut elsewhere = scoped();
    elsewhere.review_scope = "Another format".into();
    desk.write(&book_notes::path(&desk.deck), &book_notes::write(&elsewhere).expect("written"));
    let why = "The review scope changed. Reopen the review.".to_string();
    assert_eq!(desk.save(&scoped(), &Change::Scope("mine")), Err(why.clone()));
    assert_eq!(desk.save(&scoped(), &Change::Decision("a", question("a"))), Err(why));
    assert_eq!(desk.notes(), elsewhere);
}

#[test]
fn a_time_as_late_as_a_number_can_be_goes_round_in_a_review_too() {
    let desk = Desk::wide();
    let late = BOOK.replace("\"futureRoot\":true", "futureRoot:true,\"updatedAt\":9223372036854775807");
    desk.write(&guide_book::path(&desk.deck), &late);
    let chapter = desk.book().chapters[0].clone();
    reviewing::mark_reviewed(&desk.hands.app, &desk.deck, &chapter, "new").expect("saved");
    assert!(desk.book().chapters[0].deck_print == "new" && desk.book().updated_at < i64::MAX);
}

#[test]
fn a_decision_on_words_that_changed_begins_again() {
    let mut desk = Desk::wide().open();
    desk.save(&scoped(), &Change::Decision("a", question("a"))).expect("saved");
    desk.write(
        &guide_book::path(&desk.deck),
        &BOOK.replace("I keep a copy.", "I keep two copies, one for each half of the match."),
    );
    shelf::changed(&mut desk.hands.app);
    desk.ask("reader:reviews");
    let first = desk.hands.page.whole("reviews:passage:a").expect("the first").to_vec();
    assert!(desk.said().iter().any(|s| s.contains("Changed \u{b7} Check again")));
    desk.click("reviews:passage:a");
    assert!(desk.says("Earlier version \u{b7} Still testing") && desk.says("Private a"));
    let fields: Vec<String> = desk.said();
    assert_eq!(fields.iter().filter(|s| *s == "Private a").count(), 1, "in what was said, not in the new decision");
    desk.click("reviews:back");
    // The passage, now three lines long, is measured again.
    let long = "I keep a copy, and then I say so at a length that no window has the room for on one line. ".repeat(6);
    desk.write(&guide_book::path(&desk.deck), &BOOK.replace("I keep a copy.", &long));
    shelf::changed(&mut desk.hands.app);
    desk.settle();
    let now = desk.hands.page.whole("reviews:passage:a").expect("the first");
    assert!(now[3] - now[1] > first[3] - first[1], "{now:?} after {first:?}");
    let all = desk.hands.page.presses().into_iter().map(|(p, _)| p.name.clone());
    let names = all.filter(|n| n.starts_with("reviews:passage:") && n != "reviews:passage:a");
    let tops: Vec<f32> = names.map(|n| desk.hands.page.whole(&n).expect("a passage")[1]).collect();
    let next = tops.iter().filter(|top| **top > now[1]).copied().fold(f32::INFINITY, f32::min);
    assert!(next.is_finite() && next >= now[3], "the next, at {next}, stands over {now:?}");
}

#[test]
fn a_chapter_to_check_says_what_of_it_changed() {
    let mut desk = Desk::wide();
    let print = desk.hands.app.builder.deck.clone();
    let find = |id| desk.hands.app.builder.cards.by_id(id);
    let print = neue_core::ai::evidence::ledger::fingerprint(&print, Some(&find));
    let text = BOOK
        .replace(r#""title":"Second","deckPrint":"earlier""#, &format!(r#""title":"Second","deckPrint":"{print}""#));
    let text = text.replacen(r#""deckPrint":"earlier""#, r#""deckPrint":"earlier","notesHash":"then""#, 1);
    let text =
        text.replacen(&format!(r#""deckPrint":"{print}""#), &format!(r#""deckPrint":"{print}","notesHash":"then""#), 1);
    desk.write(&guide_book::path(&desk.deck), &text);
    desk = desk.open();
    // Nothing is taught of the deck yet: only the deck changed.
    desk.ask("reader:update");
    assert!(desk.said().iter().any(|s| s.starts_with("01   Timing \u{b7} Deck")), "{:?}", desk.said());
    desk.click("review:close");
    // Taught since, with the guide as it was: read again.
    let notes =
        neue_core::ai::memory::ai_memory::path(neue_core::ai::memory::ai_memory::MemoryKind::Guide, Some(&desk.deck));
    desk.write(&notes, "What is taught now.");
    shelf::changed(&mut desk.hands.app);
    desk.settle();
    desk.ask("reader:update");
    let said = desk.said();
    assert!(said.iter().any(|s| s.starts_with("01   Timing \u{b7} Deck and notes")), "{said:?}");
    assert!(said.iter().any(|s| s.starts_with("02   Second \u{b7} Notes")), "{said:?}");
}

#[test]
fn a_reminder_put_away_comes_back_with_the_next_change_of_the_deck() {
    let mut desk = Desk::wide().open();
    desk.click(UPDATE);
    desk.click("reader:reminder");
    desk.click("review:close");
    assert!(!desk.says("Update (!)"));
    desk.hands.app.builder.deck.main.pop();
    desk.settle();
    assert!(desk.says("Update (!)"), "another deck, while the guide is open");
}

#[test]
fn a_reminder_that_could_not_be_put_away_still_stands() {
    let mut desk = Desk::wide().open();
    // A folder where its file would be.
    let root = desk.hands.app.folder.clone().expect("the data folder");
    root.create_dir(&format!("ai/{}", page::reminder_path(&desk.deck))).expect("a folder");
    desk.click(UPDATE);
    desk.click("reader:reminder");
    assert!(desk.says("Dismiss reminder") && desk.says("Could not save the reminder setting."), "{:?}", desk.said());
    desk.click("review:close");
    assert!(desk.says("Update (!)"));
}

#[test]
fn older_numbers_are_flagged_until_the_deck_changes() {
    let mut desk = Desk::wide().open();
    let flagged = |desk: &Desk| {
        let top = desk.hands.app.top_dialog().expect("the reader") as &dyn std::any::Any;
        top.downcast_ref::<page::Reader>().expect("the reader").flag_numbers
    };
    desk.click(UPDATE);
    desk.click("reader:numbers");
    assert!(flagged(&desk));
    // Putting the reminder away is no change of the deck.
    desk.ask("reader:reminder");
    assert!(flagged(&desk));
    desk.hands.app.builder.deck.main.pop();
    desk.settle();
    assert!(!flagged(&desk));
}

#[test]
fn a_chapter_is_marked_reviewed_against_a_deck_and_never_one_of_a_campaign() {
    let desk = Desk::wide();
    let before = desk.raw();
    let chapter = desk.book().chapters[0].clone();
    let none = reviewing::mark_reviewed(&desk.hands.app, &desk.deck, &chapter, " ");
    assert_eq!(none, Err("Could not save the review.".into()), "against no deck");
    let own = Chapter { id: "swarm-progress".into(), ..chapter };
    let theirs = reviewing::mark_reviewed(&desk.hands.app, &desk.deck, &own, "current");
    assert_eq!(theirs, Err("Could not save the review.".into()));
    assert_eq!(desk.raw(), before);
}

#[test]
fn decisions_a_newer_version_wrote_are_said_and_kept() {
    let mut desk = Desk::wide();
    let path = book_notes::path(&desk.deck);
    let newer =
        r#"{"version":1,"marks":[],"reviews":{"a passage":{"status":["one","two"]}},"reviewScope":"Test format"}"#;
    desk.write(&path, newer);
    desk = desk.open();
    desk.click(page::TOOLS);
    desk.click("reader:reviews");
    assert!(
        desk.says("Some saved decisions cannot be read. Check recovered copies before continuing."),
        "{:?}",
        desk.said()
    );
    assert_eq!(shelf::read(&desk.hands.app, &path).as_deref(), Some(newer));
    // Without them it says nothing of the kind.
    let mut desk = Desk::wide().open();
    desk.click(page::TOOLS);
    desk.click("reader:reviews");
    assert!(!desk.said().iter().any(|said| said.contains("cannot be read")));
}

/// Heavy Swarm writes a deck's guide on a thread of its own, and another device's notes come on another: each reads the file, and
/// writes it a moment later. What the person saves in between was gone with that write, or took it away.
#[test]
fn a_save_waits_for_whoever_is_writing_the_guide() {
    let desk = Desk::wide();
    let app = &desk.hands.app;
    let root = app.folder.clone().expect("a folder");
    // `path` read, held for a moment, and written with one field more, by another thread that began before `saves`.
    let beside = |path: &str, saves: &dyn Fn()| {
        let (root, writer, at) = (root.clone(), app.books.clone(), format!("ai/{path}"));
        let (began, begins) = std::sync::mpsc::channel();
        let other = std::thread::spawn(move || {
            writer.with(|| {
                let text = String::from_utf8(root.read(&at).expect("there")).expect("text");
                began.send(()).expect("told");
                std::thread::sleep(std::time::Duration::from_millis(60));
                let more = text.replacen("{\"madeUpElsewhere\": true,", "{", 1);
                let more = more.replacen('{', "{\"madeUpElsewhere\": true,", 1);
                root.write(&at, more.as_bytes()).expect("written");
            });
        });
        begins.recv().expect("under way");
        saves();
        other.join().expect("written");
        let kept = shelf::read(app, path).expect("there");
        assert!(kept.contains("madeUpElsewhere"), "the other writer's stays: {path}");
    };
    let chapter = desk.book().chapters.into_iter().find(|c| c.deck_print != "newer").expect("a chapter");
    let of = |book: GuideBook| book.chapters.into_iter().find(|c| c.id == chapter.id).expect("the chapter").deck_print;
    beside(&guide_book::path(&desk.deck), &|| {
        reviewing::mark_reviewed(app, &desk.deck, &chapter, "newer").expect("saved");
    });
    assert_eq!(of(desk.book()), "newer");
    let notes = scoped();
    let base = desk.notes();
    desk.save(&base, &Change::Scope("made up")).expect("saved");
    let base = desk.notes();
    beside(&book_notes::path(&desk.deck), &|| {
        shelf::save_marks(app, &desk.deck, &base, &base.note("a", "Keep this note", 1)).expect("saved");
    });
    assert_eq!(desk.notes().of("a").map(|m| m.note.clone()).as_deref(), Some("Keep this note"));
    let base = desk.notes();
    beside(&book_notes::path(&desk.deck), &|| {
        desk.save(&base, &Change::Scope(&notes.review_scope)).expect("saved");
    });
    assert_eq!(desk.notes().review_scope, notes.review_scope);
}
