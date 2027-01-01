//! What the app itself says of a guide, to the person and to Ai: what of it is older than the deck, how long ago an earlier version stood, and which
//! deck of the field a line names. Each was a small mistake that no kept answer noticed.

use neue_core::ai::report::book::book_freshness::{self, DeckState};
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::book_writer::{Context, Written};
use neue_core::ai::report::book::chapter_past::{self, ChapterPast};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_review::{self, Against, ReviewItem};
use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
use neue_core::ai::report::book::review_record::{ReviewRecord, ReviewStatus};
use neue_core::json::{self, Element};

const MINUTE: i64 = 60_000;
/// Any time, so that an hour can have passed since.
const NOW: i64 = 1_000 * 24 * 60 * MINUTE;

fn run(book: &GuideBook, input: &str, proofs: &Proofs<'_>) -> Written {
    let Ok(Element::Object(input)) = json::parse(input) else { panic!("no object: {input}") };
    let ctx = Context {
        known: &|_| None,
        deck: None,
        now: NOW,
        deck_print: "new",
        notes_hash: "n",
        extra: None,
        stats: &|_| None,
        app_version: "2.0.0",
        review_deck: None,
        sided: None,
        ruled: None,
    };
    reader_guide_tool::run(book, &input, &ctx, proofs).expect("an answer")
}

/// Two written chapters and one only planned, each written on the deck and the notes named.
fn book(front: &str, prints: [&str; 2], notes: [&str; 2]) -> GuideBook {
    let one = |id: usize| {
        format!(
            r#"{{"id":"c{id}","title":"Chapter {id}","deckPrint":"{}","notesHash":"{}","sections":[{{"id":"s{id}","title":"S","blocks":[{{"type":"text","id":"b{id}","text":"Wait."}}]}}]}}"#,
            prints[id], notes[id]
        )
    };
    let text = format!(
        r#"{{"title":"Lamps","deckPrint":"{front}","chapters":[{},{},{{"id":"c2","title":"Later","deckPrint":"old"}}]}}"#,
        one(0),
        one(1)
    );
    guide_book::read(Some(&text)).expect("a guide")
}

fn said(book: &GuideBook, print: Option<&str>, notes: Option<&str>) -> (DeckState, Vec<String>) {
    let status = book_freshness::of(book, print, notes, &["former".to_string()]);
    let words = book_freshness::words(book, &status, "Ai");
    (status.deck, words)
}

/// What is older than the deck is said of the chapters that are, of the whole guide where all are, and of its roles where they alone are.
#[test]
fn what_is_older_is_said_of_what_it_is_so_of() {
    let none = ["", ""];
    let (deck, words) = said(&book("new", ["old", "new"], none), Some("new"), None);
    assert!(deck == DeckState::Changed && words.len() == 1, "{words:?}");
    assert!(words[0].starts_with("The deck has changed since chapter 01 was written:"), "{words:?}");
    let (_, words) = said(&book("new", ["old", "old"], none), Some("new"), None);
    assert!(words[0].starts_with("The deck has changed since the guide was written:"), "{words:?}");
    let (deck, words) = said(&book("old", ["new", "new"], none), Some("new"), None);
    assert!(
        deck == DeckState::Changed && words[0].starts_with("The deck has changed since the guide's roles were set:")
    );
    // An earlier print of this very deck is it, and a deck nobody has told of says nothing.
    for (front, prints, print, state) in [
        ("new", ["former", "new"], Some("new"), DeckState::Current),
        ("", ["", "new"], Some("new"), DeckState::Current),
        ("new", ["", ""], Some("new"), DeckState::Current),
        ("", ["", ""], Some("new"), DeckState::Unknown),
        ("old", ["old", "old"], None, DeckState::Unknown),
        ("old", ["old", "old"], Some(" "), DeckState::Unknown),
    ] {
        assert_eq!(
            said(&book(front, prints, none), print, None),
            (state, Vec::new()),
            "{front:?} {prints:?} {print:?}"
        );
    }
    let (_, words) = said(&book("new", ["new", "new"], ["n", "m"]), Some("new"), Some("n"));
    assert_eq!(words, ["Ai's notes on this deck have changed since chapter 02 was written."]);
    let (_, words) = said(&book("new", ["new", "new"], ["m", "m"]), Some("new"), Some("n"));
    assert_eq!(words, ["Ai's notes on this deck have changed since this was written."]);
    assert!(said(&book("new", ["new", "new"], ["", ""]), Some("new"), Some("n")).1.is_empty());
}

/// How long ago each version stood: in minutes, in hours up to two days, in days; never before now, though the clock was set back.
#[test]
fn an_earlier_version_says_how_long_ago_it_stood() {
    let now = book("new", ["new", "new"], ["", ""]);
    for (ago, words) in [
        (-5 * MINUTE, "0 min ago"),
        (0, "0 min ago"),
        (59 * MINUTE + 59_999, "59 min ago"),
        (60 * MINUTE, "1 h ago"),
        (47 * 60 * MINUTE + 59 * MINUTE, "47 h ago"),
        (48 * 60 * MINUTE, "2 days ago"),
        (72 * 60 * MINUTE, "3 days ago"),
    ] {
        let mut other = now.clone();
        other.chapters[0].title = "Another".into();
        let past = chapter_past::remember(&ChapterPast::default(), (&now, &other), "write_chapter", NOW - ago);
        let proofs = Proofs { past: Some(&past), ..Proofs::default() };
        let list = run(&other, r#"{"action":"restore_chapter","id":"c0"}"#, &proofs).message;
        assert!(list.starts_with(&format!("- 1: \"Chapter 0\", 1 blocks, until {words}\n")), "{words}: {list}");
    }
    let none = run(
        &now,
        r#"{"action":"restore_chapter","id":"c0"}"#,
        &Proofs { past: Some(&ChapterPast::default()), ..Proofs::default() },
    );
    assert!(!none.ok && none.message.starts_with("No earlier version of c0 is kept:"), "{}", none.message);
}

/// A deck of the field is named by whole words alone: its name inside another, at either end, is not it, and none is named by nothing.
#[test]
fn a_deck_is_named_by_whole_words() {
    let field = [("Ash".to_string(), 22.0), (" ".to_string(), 22.0)];
    let proofs = Proofs { field: &field, ..Proofs::default() };
    let wrote = |line: &str| {
        let chapter = format!(
            r#"{{"action":"write_chapter","chapter":{{"title":"New","summary":"Of it.","sections":[{{"title":"S","blocks":[{{"type":"text","text":"{line}"}}]}}]}}}}"#
        );
        run(&GuideBook::new("Made"), &chapter, &proofs)
    };
    let yes = wrote("The share of Ash is 22% of the field, so the second answer stays in for it then.");
    assert!(yes.ok, "{}", yes.message);
    for line in [
        "The share of Ashen is 22% of the field, so the second answer stays in for it then.",
        "The share of Flash is 22% of the field, so the second answer stays in for it then.",
        "The share of that is 22% of the field, so the second answer stays in for it then.",
        "You beat Ash in 22% of the games of it, so the second answer stays in for it then.",
    ] {
        assert!(!wrote(line).ok, "{line}");
    }
    // Near enough to be that share, it is told which it is; far from it, it is not.
    let near = wrote("The share of Ash is 25% of the field, so the second answer stays in for it then.").message;
    assert!(near.contains("in your web Ash has a share of 22, in percent"), "{near}");
    let far = wrote("The share of Ash is 32% of the field, so the second answer stays in for it then.").message;
    assert!(!far.contains("in your web") && far.contains("nothing here has it"), "{far}");
}

/// The sheet of reviews a person hands on is opened by a spreadsheet, and a cell of it that begins as a formula would be run there.
#[test]
fn no_cell_of_the_review_sheet_is_a_formula() {
    let guide = book("new", ["new", "new"], ["", ""]);
    let against = || Against { deck_print: "new", deck: None, teaching_hash: None, now: NOW };
    let none = BookNotes::default();
    let items = guide_review::scan(&guide, &none, against()).expect("scanned");
    let item = items.iter().find(|i| i.block_id == "b0").expect("the passage");
    for (said, cell) in [
        ("=1+1", "\"'=1+1\""),
        ("+1", "\"'+1\""),
        ("-1", "\"'-1\""),
        ("@SUM(A1)", "\"'@SUM(A1)\""),
        ("'quoted", "\"''quoted\""),
        (" =1", "\"' =1\""),
        ("He said \"wait\"", "\"He said \"\"wait\"\"\""),
        ("1+1=2", "\"1+1=2\""),
    ] {
        let record = ReviewRecord { reason: said.into(), ..decided(item, NOW) };
        let mut notes = BookNotes::default();
        notes.reviews.push((item.key.clone(), record));
        let sheet = guide_review::csv(std::slice::from_ref(item), &notes);
        assert!(sheet.contains(&format!(",{cell},")), "{said}: {sheet}");
    }
}

fn decided(item: &ReviewItem, at: i64) -> ReviewRecord {
    ReviewRecord {
        revision: item.revision.clone(),
        status: ReviewStatus::Verified,
        evidence: "The card's own text".into(),
        reason: "It reads so".into(),
        reviewer: "One".into(),
        independent: "Another".into(),
        counterexample: "None was found".into(),
        at,
    }
}

/// A passage is signed off by whoever did it, with what shows it and a day that has been.
#[test]
fn a_decision_says_who_and_why_and_when() {
    let guide = book("new", ["new", "new"], ["", ""]);
    let against = Against { deck_print: "new", deck: None, teaching_hash: None, now: NOW };
    let items = guide_review::scan(&guide, &BookNotes::default(), against).expect("scanned");
    let item = items.iter().find(|i| i.block_id == "b0").expect("the passage");
    let why = |change: &dyn Fn(&mut ReviewRecord)| {
        let mut record = decided(item, NOW);
        change(&mut record);
        guide_review::problem(item, &record, NOW)
    };
    assert_eq!(why(&|_| {}), None);
    for (at, right) in [(NOW, true), (1, true), (0, false), (-1, false), (NOW + 1, false)] {
        assert_eq!(why(&|r| r.at = at).is_none(), right, "{at}");
    }
    for empty in ["", " ", "?", "-", "None", "TBD", "todo", "n/a", "pending"] {
        assert_eq!(why(&|r| r.reviewer = empty.into()).as_deref(), Some("Name the person who reviewed this passage."));
        assert_eq!(why(&|r| r.reason = empty.into()).as_deref(), Some("Record the reason for the decision."));
        assert_eq!(why(&|r| r.evidence = empty.into()).as_deref(), Some("Add the source or evidence ID."));
        // Left open, it asks for nothing.
        assert_eq!(why(&|r| (r.status, r.reason) = (ReviewStatus::Open, empty.into())), None);
    }
    assert!(why(&|r| r.revision.push('x')).is_some_and(|why| why.starts_with("The passage changed.")));
}
