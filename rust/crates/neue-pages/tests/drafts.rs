//! What is half written in a dialog as a phone ends the app out of sight (B1674): it stands there when the same thing is opened again, goes
//! with what it was written of, and nothing that hides its letters is ever among it.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::path::Path;

use common::ai::connection;
use common::window::Window;
use neue_core::ai::report::book::{book_notes, guide_book};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::ai::crew::start::{self, Proposal};
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::present::holder::Presentations;
use neue_pages::reader::page;
use neue_pages::reader::shelf::{self, Books};
use neue_pages::shell::PageId;

const FILE: &str = "ai/run/drafts.json";
const DECK: &str = "made-up-deck";
const BOOK: &str = r#"{"title":"Guide","chapters":[{"id":"ch","title":"Timing","sections":[{"id":"s","title":"Window","blocks":[
    {"type":"text","id":"a","text":"I keep a copy."},{"type":"text","id":"b","text":"At 50% of hands."}]}]}]}"#;

fn window() -> Window {
    Window::bare(Form::Desk, (1920, 1400), 1.0)
}

fn kept(w: &Window) -> Option<String> {
    let bytes = w.hands.app.folder.as_ref().expect("a folder").read(FILE).ok()?;
    Some(String::from_utf8(bytes).expect("words"))
}

fn write(w: &mut Window, field: &str, words: &str) {
    w.click(field);
    w.typed(words);
    w.settled();
}

// ---- a guide -----------------------------------------------------------------------------------------------------------------

fn guide() -> Window {
    let w = window();
    shelf::write(&w.hands.app, &guide_book::path(DECK), BOOK).expect("a guide");
    w
}

fn reads(w: &mut Window) {
    page::open(&mut w.hands.app, Some(DECK));
    (0..3).for_each(|_| w.settled());
}

/// The review of the passage `b`, over the guide.
fn reviews(w: &mut Window, press: &str) {
    reads(w);
    w.hands.app.with(|books: &mut Books, _| books.asked = Some("reader:reviews".into()));
    (0..3).for_each(|_| w.settled());
    w.click(press);
    w.settled();
}

fn edits(w: &mut Window) {
    reviews(w, "reviews:passage:b");
    w.click("reviews:edit");
    w.settled();
}

fn says(w: &Window, name: &str) -> Vec<String> {
    let at = w.hands.page.press_at(name).expect("a field");
    let within = |r: &[f32; 4]| r[0] >= at[0] - 1.0 && r[1] >= at[1] - 1.0 && r[3] <= at[3] + 1.0;
    w.hands.page.readings().into_iter().filter(|r| within(&r.exact)).map(|r| r.value).collect()
}

#[test]
fn a_guide_s_text_half_written_stands_in_its_editor_again_and_is_saved_from_there() {
    let mut w = guide();
    edits(&mut w);
    write(&mut w, "editor:field:text", " And more.");
    let mut w = w.ended();
    assert!(!w.has("editor:save"), "nothing opens by itself");
    edits(&mut w);
    assert!(w.mentions("At 50% of hands. And more."), "{:?}", w.said());
    w.click("editor:save");
    w.settled();
    let book = shelf::read(&w.hands.app, &guide_book::path(DECK)).expect("the guide");
    assert!(book.contains("At 50% of hands. And more."), "{book}");
    // Saved, it is no draft any more.
    let w = w.ended();
    assert_eq!(kept(&w), None);
}

/// What another device saved meanwhile is asked about, as it is while the editor is open.
#[test]
fn a_guide_s_text_changed_elsewhere_meanwhile_is_compared_and_never_written_over() {
    let mut w = guide();
    edits(&mut w);
    write(&mut w, "editor:field:text", " And more.");
    let mut w = w.ended();
    let theirs = BOOK.replace("At 50% of hands.", "In most hands.");
    shelf::write(&w.hands.app, &guide_book::path(DECK), &theirs).expect("theirs");
    edits(&mut w);
    assert!(w.mentions("Saved elsewhere") && w.mentions("In most hands."), "{:?}", w.said());
    assert!(w.mentions("At 50% of hands. And more.") && w.why_not("editor:save").is_some());
    w.click("editor:saved:text");
    w.settled();
    assert!(!w.mentions("And more.") && w.why_not("editor:save").is_some(), "{:?}", w.said());
}

#[test]
fn a_note_half_written_stands_in_the_guide_again() {
    let mut w = Window::bare(Form::Phone { tall: true }, (900, 1950), 2.5);
    shelf::write(&w.hands.app, &guide_book::path(DECK), BOOK).expect("a guide");
    reads(&mut w);
    w.hands.app.with(|books: &mut Books, _| books.jump = Some("a".into()));
    (0..3).for_each(|_| w.settled());
    w.click("reader:note:a");
    w.typed("Say it");
    w.settled();
    // Ended twice, the second time with the guide not opened at all.
    let mut w = w.ended().ended();
    reads(&mut w);
    assert!(says(&w, "reader:note-field:a").contains(&"Say it".to_string()), "{:?}", w.said());
    w.click("reader:note-of:a|reader:note-keep");
    w.settled();
    let marks = shelf::read(&w.hands.app, &book_notes::path(DECK)).expect("kept");
    assert!(marks.contains("Say it"), "{marks}");
    assert_eq!(kept(&w.ended()), None);
}

#[test]
fn a_decision_and_a_scope_half_written_stand_in_the_review_again() {
    let mut w = guide();
    reviews(&mut w, "reviews:passage:b");
    w.click("reviews:status:5");
    write(&mut w, "reviews:reason", "Is that so?");
    write(&mut w, "reviews:counterexample", "Not going second.");
    let mut w = w.ended();
    reviews(&mut w, "reviews:setup");
    write(&mut w, "reviews:scope", "Spring");
    let mut w = w.ended();
    reviews(&mut w, "reviews:setup");
    assert!(says(&w, "reviews:scope").contains(&"Spring".to_string()), "{:?}", w.said());
    let mut w = w.ended();
    reviews(&mut w, "reviews:passage:b");
    assert!(w.mentions("Is that so?") && w.mentions("Not going second."), "{:?}", w.said());
}

/// A deck that is deleted takes what was half written of its guide along, and nothing else.
#[test]
fn a_deck_s_end_takes_its_drafts_along() {
    let mut w = guide();
    edits(&mut w);
    write(&mut w, "editor:field:text", " And more.");
    let mut w = w.ended();
    start::open(&mut w.hands.app, None);
    w.settled();
    write(&mut w, "ai:start:brief", "Look at the field");
    let w = w.ended();
    let all = kept(&w).expect("both");
    assert!(all.contains("And more.") && all.contains("Look at the field"), "{all}");
    shelf::forget(&w.hands.app, DECK);
    let all = kept(&w).expect("the other");
    assert!(!all.contains("And more.") && all.contains("Look at the field"), "{all}");
}

// ---- Ai's ---------------------------------------------------------------------------------------------------------------------

#[test]
fn what_a_crew_is_to_do_stands_in_its_start_again_apart_from_what_ai_proposed() {
    let proposal = || Proposal { brief: "Find three lists".into(), preset: "study".into(), ..Proposal::default() };
    let mut w = window();
    start::open(&mut w.hands.app, None);
    w.settled();
    write(&mut w, "ai:start:brief", "Look at the field");
    let mut w = w.ended();
    start::open(&mut w.hands.app, Some(proposal()));
    w.settled();
    assert!(w.mentions("Find three lists") && !w.mentions("Look at the field"), "{:?}", w.said());
    write(&mut w, "ai:start:brief", " of spring");
    let mut w = w.ended();
    start::open(&mut w.hands.app, None);
    w.settled();
    assert!(w.mentions("Look at the field") && !w.mentions("Find three"), "{:?}", w.said());
    while w.hands.app.close_dialog() {}
    start::open(&mut w.hands.app, Some(proposal()));
    w.settled();
    assert!(w.mentions("Find three lists of spring"), "{:?}", w.said());
}

/// Opens what the palette calls `words`, of the talk that is open.
fn palette(w: &mut Window, words: &str) {
    w.hands.app.run(DeskAction::Palette);
    w.hands.dispatch(Input::Tick);
    w.settled();
    w.typed(words);
    w.settled();
    w.key("enter");
    w.settled();
}

fn talks(w: &mut Window) {
    w.go(PageId::Present);
    w.until("the talks are read", |w| w.hands.app.held::<Presentations>().is_some_and(|p| p.loaded));
    w.settled();
}

fn talking(w: &mut Window) {
    let open = |w: &Window| w.hands.app.held::<Presentations>().is_some_and(|p| p.open().is_some());
    w.until("a talk is open", open);
    w.hands.app.update_settings(|s| {
        s.ai.connections = vec![connection("one")];
        s.ai.active = Some("one".into());
    });
    w.settled();
}

#[test]
fn what_the_slides_are_to_become_stands_there_again_for_the_same_talk() {
    let mut w = window();
    talks(&mut w);
    w.click("present:new");
    w.click("presentnew:blank");
    talking(&mut w);
    palette(&mut w, "Restyle these slides");
    write(&mut w, "presentai:field", "Like a paper lamp");
    let mut w = w.ended();
    talks(&mut w);
    let tile = w.does("present:open:").first().expect("the talk").clone();
    w.click(&format!("present:open:{tile}"));
    talking(&mut w);
    palette(&mut w, "Restyle these slides");
    assert!(w.mentions("Like a paper lamp"), "{:?}", w.said());
}

/// A skill changed meanwhile is not written over, and what was typed waits beside it.
#[test]
fn what_cannot_be_saved_in_ai_s_memory_waits_with_what_it_was_written_over() {
    const SKILL: &str = "skills/tune-siding/SKILL.md";
    let reads = |w: &mut Window| {
        hands::open_brain(&mut w.hands.app, SKILL);
        w.until("it is read", |w| !w.says("Reading\u{2026}") && w.has("ai:memory:close"));
    };
    let mut w = window();
    shelf::write(&w.hands.app, SKILL, "Look first.\n").expect("a skill");
    reads(&mut w);
    w.click("ai:memory:edit");
    w.hands.dispatch(Input::Query("Look last.\n"));
    w.settled();
    shelf::write(&w.hands.app, SKILL, "Look first, and twice.\n").expect("Ai's");
    let mut w = w.ended();
    assert_eq!(shelf::read(&w.hands.app, SKILL).as_deref(), Some("Look first, and twice.\n"));
    reads(&mut w);
    assert!(w.mentions("Look last."), "{:?}", w.said());
    w.click("ai:memory:save");
    w.settled();
    assert!(w.mentions("was changed since you opened it"), "{:?}", w.said());
    assert_eq!(shelf::read(&w.hands.app, SKILL).as_deref(), Some("Look first, and twice.\n"));
}

// ---- the file --------------------------------------------------------------------------------------------------------------------

#[test]
fn a_file_of_a_later_build_s_is_left_as_it_is() {
    let w = window();
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/run").and_then(|()| root.write(FILE, b"[1, 2")).expect("written");
    let mut w = w.ended();
    start::open(&mut w.hands.app, None);
    w.settled();
    write(&mut w, "ai:start:brief", "Look at the field");
    w.hands.app.out_of_sight();
    w.settled();
    assert!(w.mentions("does not read, and is not written over"), "{:?}", w.said());
    assert_eq!(kept(&w.ended()).as_deref(), Some("[1, 2"));
}

/// Ended between the write and the rename, the app leaves the old file whole and a half beside it, which nobody reads; once renamed, the new
/// one is whole. Each dialog has one of the two and never both.
#[test]
fn an_app_ended_in_the_middle_of_the_write_leaves_one_of_the_two_whole() {
    let brief = |w: &mut Window, words: &str| {
        start::open(&mut w.hands.app, None);
        w.settled();
        write(w, "ai:start:brief", words);
    };
    let mut w = window();
    brief(&mut w, "The old words");
    let w = w.ended();
    let old = kept(&w).expect("the old");
    let root = w.hands.app.folder.clone().expect("a folder");
    let new = old.replace("The old words", "The new words");
    for cut in [0, new.len() / 2, new.len()] {
        root.write(&format!("{FILE}.writing-1-{cut}.tmp"), &new.as_bytes()[..cut]).expect("a half");
    }
    let mut w = w.ended();
    assert_eq!(kept(&w).as_deref(), Some(old.as_str()));
    start::open(&mut w.hands.app, None);
    w.settled();
    assert!(w.mentions("The old words") && !w.mentions("The new words"), "{:?}", w.said());
    write(&mut w, "ai:start:brief", " and more");
    let w = w.ended();
    assert!(kept(&w).expect("whole").contains("The old words and more"), "the halves are in nobody's way");
    // Renamed, it is the new one alone.
    root.write(FILE, new.as_bytes()).expect("the new");
    let mut w = w.ended();
    start::open(&mut w.hands.app, None);
    w.settled();
    assert!(w.mentions("The new words") && !w.mentions("The old words"), "{:?}", w.said());
}

/// A note that was kept, and the app ended by something else before the draft of it went: it is not asked about as if it had changed.
#[test]
fn a_note_kept_just_before_a_crash_is_not_asked_about_again() {
    let mut w = guide();
    shelf::write(&w.hands.app, "run/drafts.json", r#"{"drafts":{"reader|made-up-deck":{"of":"made-up-deck","words":{"note|a":{"text":"Say it"},"note|b":{"text":"And this"}}}}}"#).expect("a draft");
    let notes = shelf::marks(&w.hands.app, DECK);
    shelf::save_marks(&w.hands.app, DECK, &notes, &notes.note("a", "Say it", 1)).expect("kept");
    reads(&mut w);
    let left = w.hands.app.held::<Books>().expect("the books").left[DECK].clone();
    assert_eq!(left.notes.iter().map(|note| note.block.as_str()).collect::<Vec<_>>(), ["b"]);
    assert!(!w.mentions("changed elsewhere"), "{:?}", w.said());
}

/// A deck deleted under its open guide, by a sync say: what is half written there is kept for nobody.
#[test]
fn a_deck_deleted_under_its_open_editor_leaves_no_draft() {
    let mut w = guide();
    edits(&mut w);
    write(&mut w, "editor:field:text", " And more.");
    shelf::forget(&w.hands.app, DECK);
    assert_eq!(kept(&w.ended()), None);
}

/// A password's or a key's letters are hidden, and no file that has such a field hands anything to be kept: whoever adds one to these, or
/// a draft to one that hides its letters, is stopped here.
#[test]
fn nothing_that_hides_its_letters_hands_over_what_it_holds() {
    fn sources(at: &Path, all: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(at).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, all);
            } else if path.extension().is_some_and(|e| e == "rs") {
                all.push((path.display().to_string(), std::fs::read_to_string(&path).expect("words")));
            }
        }
    }
    let mut all = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
    let hides = |text: &str| text.contains(".hidden()");
    let hands_over = |text: &str| text.contains("drafts::put(");
    assert!(all.iter().filter(|(_, text)| hides(text)).count() >= 3, "the fields that hide their letters are found");
    assert!(all.iter().filter(|(_, text)| hands_over(text)).count() >= 7, "and those that hand something over");
    let both: Vec<&String> = all.iter().filter(|(_, text)| hides(text) && hands_over(text)).map(|(at, _)| at).collect();
    assert!(both.is_empty(), "{both:?}");
}

/// What was deleted or cleared while a page of Ai's memory waited half written does not come back by it: a skill is refused, and of a file of
/// entries only what the person added is put there.
#[test]
fn what_was_deleted_meanwhile_does_not_come_back_by_what_was_half_written() {
    const SKILL: &str = "skills/tune-siding/SKILL.md";
    let begun = |path: &str, had: &str, typed: &str, now: Option<&str>| {
        let mut w = window();
        let reads = |w: &mut Window| {
            hands::open_brain(&mut w.hands.app, path);
            w.until("it is read", |w| !w.says("Reading\u{2026}") && w.has("ai:memory:close"));
        };
        shelf::write(&w.hands.app, path, had).expect("written");
        reads(&mut w);
        w.click("ai:memory:edit");
        w.hands.dispatch(Input::Query(typed));
        w.settled();
        // What was typed is refused as the app ends, and waits as a draft.
        let root = w.hands.app.folder.clone().expect("a folder");
        root.write(&format!("ai/{path}"), &[0xff, 0xfe, 0x00]).expect("no text");
        let mut w = w.ended();
        match now {
            Some(now) => shelf::write(&w.hands.app, path, now).expect("cleared"),
            None => root.remove_file(&format!("ai/{path}")).expect("deleted"),
        }
        reads(&mut w);
        // Words that cannot be saved stop it once.
        for _ in 0..2 {
            if w.has("ai:memory:close") {
                w.click("ai:memory:close");
                w.settled();
            }
        }
        assert!(!w.has("ai:memory:close"));
        shelf::read(&w.hands.app, path).map(|text| text.trim_matches('\n').to_string())
    };
    assert_eq!(begun(SKILL, "Look first.\n", "Look first, twice.\n", None), None, "a skill stays deleted");
    assert_eq!(
        begun("MEMORY.md", "- aaa\n- bbb\n", "- aaa\n", Some("\n")).as_deref(),
        Some(""),
        "a cleared file stays so"
    );
    assert_eq!(begun("MEMORY.md", "- aaa\n- bbb\n", "- aaa\n", None), None, "a deleted one is not made again");
    assert_eq!(begun("MEMORY.md", "- aaa\n- bbb\n", "- aaa\n- ccc\n", Some("\n")).as_deref(), Some("- ccc"));
    assert_eq!(begun("MEMORY.md", "- aaa\n- bbb\n", "- aaa\n", Some("- bbb\n- ddd\n")).as_deref(), Some("- ddd"));
}
