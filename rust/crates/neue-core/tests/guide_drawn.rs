//! One made-up book with every kind of block (`fixtures/guide-forms/book.json`), as its print and its page have it: nothing
//! of it is drawn where nobody sees it. Every card is made up.

use std::path::Path;
use std::rc::Rc;

use neue_core::ai::report::book::book_charts;
use neue_core::ai::report::book::book_grid;
use neue_core::ai::report::book::book_marks::{self, BookMarks, MarkedRun};
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::book_pdf::{self, Print};
use neue_core::ai::report::book::guide_book::{self, Chart, GuideBook};
use neue_core::ai::report::book::ink::{self, Op};
use neue_core::ai::report::book::pen::{BookType, Faces, Pen};
use neue_core::kotlinx;
use neue_core::pdf::true_type::TrueType;

const BOOK: &str = include_str!("../../../../fixtures/guide-forms/book.json");

fn font(name: &str) -> Rc<TrueType> {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/table/src/commonMain/composeResources/font");
    let bytes = std::fs::read(at.join(format!("{name}.ttf"))).expect("a font");
    Rc::new(TrueType::new(bytes).expect("a font that reads"))
}

fn family() -> BookType {
    let medium = font("guide_instrumentsans_medium");
    BookType {
        regular: font("guide_instrumentsans_regular"),
        bold: Rc::clone(&medium),
        medium,
        fallback_regular: Some(font("inter_regular")),
        fallback_medium: Some(font("inter_medium")),
    }
}

fn book() -> GuideBook {
    guide_book::read(Some(BOOK)).expect("the made-up guide").with_ids()
}

/// A browser refuses a box less than nothing high, and says so.
#[test]
fn a_bar_too_low_to_have_a_hollow_is_drawn_all_the_same() {
    let faces = Faces::of(&family());
    let chart: Chart = kotlinx::decode(r#"{"kind":"distribution"}"#, &guide_book::JSON).expect("a chart");
    let mut low = 0;
    for held in 1..=40 {
        let model = book_charts::model(&chart, 40, held, "", 3).expect("a chart");
        let pen = Pen::new(&faces, "", book_grid::PHONE);
        let drawn = pen.record(352.0, |p| book_charts::draw(p, &model, 0.0, 352.0));
        for op in drawn.flat() {
            if let Op::FillRect { area, .. } | Op::StrokeRect { area, .. } = op {
                assert!(area.w > 0.0 && area.h > 0.0, "{held} held: {area:?}");
                low += i32::from(area.h <= 1.5);
            }
        }
    }
    assert!(low > 20, "{low}");
}

/// A word past the page's edge is cut off in the print.
#[test]
fn no_words_run_off_a_print() {
    let (family, notes) = (family(), BookNotes::default());
    let faces = Faces::of(&family);
    for (n, sheet) in book_pdf::recorded(&book(), &family, &Print::plain(&notes)).expect("the pages").iter().enumerate()
    {
        for op in sheet.flat() {
            if let Op::Text(t) = op {
                let end = t.x + faces.by_weight(t.weight).width(&t.text, t.size, t.tracking);
                assert!(end <= sheet.width, "page {}: {:?} ends at {end}", n + 1, t.text);
            }
        }
    }
}

#[test]
fn a_word_longer_than_its_line_is_cut_and_its_card_stands_before_the_first_piece_alone() {
    let family = family();
    let faces = Faces::of(&family);
    let (regular, medium) = (&faces.regular, &faces.medium);
    let long = "Itisoneverylongwordthatnobodywouldwriteandsomebodypastes";
    let card = |name: &str| (name == long).then(|| name.to_string());
    let marks = BookMarks { card: Some(&card), ..BookMarks::NONE };
    let lines = book_marks::lines(&format!("So: [[{long}]] ends."), &marks, (regular, medium), 16.0, 120.0, 0.0);
    let mut said = String::new();
    for run in lines.iter().flat_map(|line| &line.runs) {
        match run {
            MarkedRun::Words { x, text, .. } => {
                assert!(x + regular.width(text, 16.0, 0.0) <= 120.0, "{text}");
                said.push_str(text);
            }
            MarkedRun::Mark { x, .. } => {
                assert!(*x < 0.5, "at the line's head");
                said.push('*');
            }
        }
    }
    assert!(lines.len() > 3, "{said}");
    assert_eq!(said, format!("So:*{long} ends."), "nothing lost, and the last piece goes on with what follows");
}

/// A phone's labels stand in a column of 52, and this one is a hair wider, or nine points in the reader's type: its end is in the
/// gutter, not a line of its own.
#[test]
fn a_word_a_hair_longer_than_its_line_stands_whole() {
    let family = family();
    let faces = Faces::of(&family);
    let label = |size: f32, width: f32| {
        book_marks::lines("Monsters", &BookMarks::NONE, (&faces.medium, &faces.medium), size, width, 0.0).len()
    };
    assert_eq!((label(12.0, 52.0), label(14.0, 52.0), label(12.0, 40.0)), (1, 1, 2));
}

#[test]
fn a_letter_and_its_accent_written_apart_are_one() {
    for (apart, one) in [
        ("cafe\u{301}", "caf\u{e9}"),
        ("Zoe\u{308}", "Zo\u{eb}"),
        ("\u{160}ima", "\u{160}ima"),
        ("q\u{301}", "q\u{301}"),
        ("\u{301}", "\u{301}"),
    ] {
        assert_eq!(ink::normal(apart), one);
    }
}
