//! What a guide saved as a file carries of the person's marks (B169, Kotlin's `BookNotesTest`).

use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::guide_book::{self, GuideBook};

fn book(chapter: &str) -> GuideBook {
    let text = r#"{"title":"A guide","chapters":[{"id":"CH","title":"One","sections":[{"id":"s","title":"First",
        "blocks":[{"type":"text","text":"Begin here.","id":"a"},{"type":"text","text":"Then here.","id":"b"}]}]}]}"#;
    guide_book::read(Some(&text.replace("CH", chapter))).expect("a guide")
}

fn asks(notes: &BookNotes, book: &GuideBook) -> bool {
    notes.on_export(&guide_book::for_export(book, guide_book::kept))
}

#[test]
fn a_file_carries_none_of_them_unless_asked() {
    let some = BookNotes::default().note("a", "Zanzibar", 1).highlight("b", true, 2);
    assert_eq!(some.clone().for_export(false), BookNotes::default());
    assert_eq!(some.clone().for_export(true), some);
    // Ticks and grades are not what is asked about.
    let more = some.tick("b", 0, true, 2).grade("c", 0, Some(false), 3).grade("d", 1, Some(true), 3);
    assert_eq!(more.for_export(true), some);
}

#[test]
fn it_is_asked_about_only_where_a_highlight_or_a_note_would_be_on_the_file() {
    let (none, book) = (BookNotes::default(), book("ch"));
    assert!(asks(&none.note("a", "Zanzibar", 1), &book));
    assert!(asks(&none.highlight("b", true, 1), &book));
    assert!(asks(&none.note("a/frame/2", "Zanzibar", 1), &book));
    assert!(!asks(&none, &book));
    assert!(!asks(&none.tick("a", 0, true, 1), &book), "a tick alone");
    assert!(!asks(&none.note("gone", "Zanzibar", 1), &book), "a part a rewrite took out");
    let blank = book_notes::read(Some(r#"{"marks":[{"block":"a","note":"  "}]}"#));
    assert!(!asks(&blank, &book), "a note of nothing");
}

#[test]
fn a_chapter_that_never_leaves_the_app_is_not_asked_about() {
    assert!(!asks(&BookNotes::default().note("a", "Zanzibar", 1), &book("swarm-progress")));
}

/// B419: by its first letters alone, a person's own chapter was taken for one of Heavy Swarm's and left out of every export.
#[test]
fn a_persons_chapter_that_begins_with_swarm_is_theirs() {
    let chapter = |title: &str| format!(r#"{{"title":"{title}","sections":[{{"title":"S"}}]}}"#);
    let titles = ["Swarm of Herons", "Swarm progress", "Swarm regional", "Swarm"];
    let text = format!(r#"{{"title":"T","chapters":[{}]}}"#, titles.map(chapter).join(","));
    let book = guide_book::read(Some(&text)).expect("a guide").with_ids();
    assert!(!book.chapters.iter().any(guide_book::is_view), "{:?}", book.chapters);
    let shared = guide_book::for_export(&book, guide_book::kept);
    assert_eq!(shared.chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), titles);
}
