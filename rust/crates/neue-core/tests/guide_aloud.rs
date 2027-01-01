//! A guide as it is heard: every kind of block says itself, in the book's order, and nothing of the page's markup is in it.

use neue_core::ai::report::book::book_flow::{Decks, Known};
use neue_core::ai::report::book::book_marks::BookMarks;
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::book_refs::BookRefs;
use neue_core::ai::report::book::guide_aloud::{Aloud, Heard, Kind};
use neue_core::ai::report::book::guide_book::{self, Block, Checklist, GuideBook, Table};
use neue_core::ai::report::book::guide_reading_html::Reading;
use neue_core::kotlinx;

fn made_up() -> GuideBook {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ui/reader/guide.json");
    let text = std::fs::read_to_string(path).expect("the made-up guide");
    guide_book::read(Some(&text)).expect("a guide").with_ids()
}

fn with<R>(book: &GuideBook, notes: &BookNotes, does: impl FnOnce(&Aloud<'_>) -> R) -> R {
    let reading = Reading::plain(notes);
    let known = Known::of(book, Decks::default(), None, BookMarks::NONE);
    let refs = BookRefs::new(book, true).expect("its references");
    does(&Aloud::new(book, known, refs, reading))
}

fn said(kind: &str) -> Vec<Heard> {
    let (book, notes) = (made_up(), BookNotes::default());
    let block = book.blocks().find(|b| b.kind() == kind).unwrap_or_else(|| panic!("no {kind}"));
    with(&book, &notes, |aloud| aloud.block(block, true))
}

#[test]
fn every_kind_of_block_says_something_and_none_of_its_markup() {
    let (book, notes) = (made_up(), BookNotes::default());
    with(&book, &notes, |aloud| {
        for block in book.blocks() {
            let all = aloud.block(block, true);
            assert!(!all.is_empty(), "{} says nothing", block.kind());
            for heard in &all {
                let rows = if let Kind::Table(rows) = &heard.kind { rows.clone() } else { Vec::new() };
                for words in rows.iter().chain([&heard.words]) {
                    assert!(!words.contains(['<', '>', '\n']) && !words.contains("&amp;"), "{}: {words}", block.kind());
                    assert!(!words.contains("[[") && !words.contains("**"), "{}: {words}", block.kind());
                }
            }
        }
    });
}

fn words(all: &[Heard]) -> Vec<&str> {
    all.iter().map(|h| h.words.as_str()).collect()
}

#[test]
fn a_figure_is_heard_by_its_values_and_a_table_a_row_at_a_time() {
    let chart = said("chart");
    assert_eq!(chart[0], Heard::heading(4, "Copies against the chance to open one"));
    let Kind::Table(rows) = &chart[1].kind else { panic!("{chart:?}") };
    assert_eq!(rows[0], "Copies: 6; Five cards, going first: 100%; Six cards, going second: 100%");
    let table = said("table");
    assert_eq!(table[0].words, "Card, What it stops");
    assert_eq!(
        table[0].kind,
        Kind::Table(vec![
            "Card: Made-up Chisel; What it stops: The search".into(),
            "Card: Made-up Dowel; What it stops: The summon".into(),
        ])
    );
    assert_eq!(words(&said("odds")), ["Opening an opener", "Any opener: 100%", "The Lantern itself: 88%"]);
    let board = ["Face up: Made-up Quarry, Made-up Heron", "Set: Made-up Bobbin", "What the turn leaves."];
    assert_eq!(words(&said("board")), board);
}

#[test]
fn a_line_of_a_list_knows_which_it_is() {
    let frames = said("stepper");
    let of = |k| frames.iter().filter(|h| h.line == Some(k)).map(|h| h.words.as_str()).collect::<Vec<_>>();
    assert_eq!(frames[0].line, None);
    assert_eq!(of(0)[0], "1. Before anything.");
    assert_eq!(of(1)[0], "2. The Lantern is up.");
    assert_eq!(of(1).last(), Some(&"New: Made-up Lantern"));
}

#[test]
fn a_deck_is_heard_by_its_groups_each_card_once_with_its_copies() {
    let mut main = vec!["Made-up Lantern".to_string(); 3];
    main.push("Made-up <Heron> & Co".into());
    let (book, notes) = (made_up(), BookNotes::default());
    let decks = Decks { main: Some(&main), ..Decks::default() };
    let reading = Reading { decks, ..Reading::plain(&notes) };
    let refs = BookRefs::new(&book, true).expect("its references");
    let aloud = Aloud::new(&book, Known::of(&book, decks, None, BookMarks::NONE), refs, reading);
    let cells = book.blocks().find(|b| matches!(b, Block::Cells(_))).expect("the deck");
    let all = aloud.block(cells, true);
    let said = words(&all);
    assert!(said.iter().any(|w| w.contains("3 Made-up Lantern")), "{said:?}");
    assert!(said.iter().any(|w| w.contains("Made-up <Heron> & Co")), "{said:?}");
    // The small whole deck over the groups says only how many.
    assert!(!said.iter().any(|w| w.contains("Made-up Lantern, Made-up Lantern")), "{said:?}");
}

#[test]
fn a_board_says_what_stands_on_it_after_a_step() {
    let book = made_up();
    let line = book.blocks().find_map(|b| if let Block::Line(l) = b { Some(l) } else { None }).expect("a line");
    let kind = |_: &str| Some('M');
    let last = line.line.steps.len() - 1;
    let said = Aloud::board(line, last, &kind).expect("a board").words;
    assert!(said.starts_with(&format!("The board after step {0} of {0}: face up: ", last + 1)), "{said}");
    assert_eq!(Aloud::board(line, last + 1, &kind), None);
}

#[test]
fn words_that_begin_with_a_new_line_are_not_lost() {
    let row = |text: &str| vec![text.to_string(), "\nafter **it** too".to_string()];
    let table = Table {
        header: row("\nHead"),
        rows: vec![row("\nfoo **bar** baz")],
        ..kotlinx::constant(r#"{"header":[],"rows":[]}"#)
    };
    let list: Checklist = kotlinx::constant(r#"{"items":["\nfirst **thing**"],"title":"\nThe **title**"}"#);
    let (book, notes) = (made_up(), BookNotes::default());
    with(&book, &notes, |aloud| {
        let all = aloud.block(&Block::Table(table.clone()), true);
        assert_eq!(all[0].kind, Kind::Table(vec!["Head: foo bar baz; after it too: after it too".into()]));
        assert_eq!(words(&aloud.block(&Block::Checklist(list.clone()), true)), ["The title", "first thing"]);
    });
}

#[test]
fn what_is_heard_is_as_long_as_its_words_and_its_rows() {
    assert_eq!(Heard::plain("four").long(), 4);
    let table = Heard { kind: Kind::Table(vec!["ab".into(), "cde".into()]), ..Heard::plain("x") };
    assert_eq!(table.long(), 6);
}

#[test]
fn a_title_is_read_with_its_names_and_none_of_its_marks() {
    let (book, notes) = (made_up(), BookNotes::default());
    with(&book, &notes, |aloud| {
        assert_eq!(aloud.words("**One** card: [[Made-up Lantern]] & more"), "One card: Made-up Lantern & more");
    });
}

/// The whole of the made-up guide as it is heard, block by block.
fn transcript() -> String {
    let (book, notes) = (made_up(), BookNotes::default());
    with(&book, &notes, |aloud| {
        let mut out = String::new();
        for block in book.blocks() {
            out.push_str(&format!("[{}]\n", block.kind()));
            for heard in aloud.block(block, true) {
                let line = heard.line.map(|n| format!("{n}: ")).unwrap_or_default();
                match &heard.kind {
                    Kind::Heading(level) => out.push_str(&format!("{line}#{level} {}\n", heard.words)),
                    Kind::Words => out.push_str(&format!("{line}{}\n", heard.words)),
                    Kind::Table(rows) => {
                        out.push_str(&format!("{line}table: {}\n", heard.words));
                        for row in rows {
                            out.push_str(&format!("  {row}\n"));
                        }
                    }
                }
            }
        }
        out
    })
}

/// Word for word, beside this file: a listener has nothing else. What is heard otherwise is read there before it is kept.
#[test]
fn the_whole_guide_as_it_is_heard() {
    let heard = transcript();
    let kept = include_str!("guide_aloud.txt");
    let other = heard.lines().zip(kept.lines()).find(|(heard, kept)| heard != kept);
    assert_eq!(other, None, "the first line that is heard otherwise, and as it is kept");
    assert_eq!(heard.lines().count(), kept.lines().count());
}
