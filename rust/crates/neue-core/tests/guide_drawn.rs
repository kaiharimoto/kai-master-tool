//! One made-up book with every kind of block (`fixtures/guide-forms/book.json`), as its print and its page have it: both say all of its
//! words, whatever letters they are in, and nothing of it is drawn where nobody sees it. Every card is made up.

mod told;

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use neue_core::ai::report::book::book_charts;
use neue_core::ai::report::book::book_grid;
use neue_core::ai::report::book::book_html::{self, Page};
use neue_core::ai::report::book::book_marks::{self, BookMarks, MarkedRun};
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::book_pdf::{self, Print};
use neue_core::ai::report::book::guide_book::{self, Chart, GuideBook};
use neue_core::ai::report::book::ink::{self, Op};
use neue_core::ai::report::book::pen::{BookType, Faces, Pen};
use neue_core::kotlinx;
use neue_core::pdf::pdf_document::PdfDocument;
use neue_core::pdf::true_type::TrueType;
use told::{BOOK, unsaid};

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

/// The words of a print as a reader of prints has them: each number drawn, by what its font says that it stands for.
fn copied(pdf: &[u8]) -> String {
    let pdf = String::from_utf8_lossy(pdf);
    let hex = |s: &str| u32::from_str_radix(s, 16).expect("a number");
    let maps: Vec<HashMap<u32, String>> = pdf
        .split("begincmap")
        .skip(1)
        .map(|map| {
            let lines = map.split("endcmap").next().expect("its end").lines().filter_map(|l| {
                let (from, to) = l.strip_prefix('<')?.strip_suffix('>')?.split_once("> <")?;
                let units: Vec<u16> = to
                    .as_bytes()
                    .chunks(4)
                    .map(|u| u16::from_str_radix(std::str::from_utf8(u).ok()?, 16).ok())
                    .collect::<Option<_>>()?;
                Some((hex(from), String::from_utf16_lossy(&units)))
            });
            lines.collect()
        })
        .collect();
    let mut out = String::new();
    for set in pdf.split("BT /F").skip(1) {
        let font: usize = set.split(' ').next().expect("a font").parse().expect("its number");
        let words = set.split('<').nth(1).and_then(|w| w.split('>').next()).expect("words");
        for at in (0..words.len()).step_by(4) {
            out.push_str(maps[font - 1].get(&hex(&words[at..at + 4])).expect("every number drawn is told"));
        }
        out.push(' ');
    }
    out
}

/// A page's words, of the one layout named.
fn read(html: &str, lay: &str) -> String {
    let from = html.split(&format!("<div class=\"lay {lay}\">")).nth(1).expect("the layout");
    let own = from.split("<div class=\"lay ").next().expect("the layout");
    let mut out = String::new();
    for piece in own.split('<').skip(1) {
        out.push_str(piece.split_once('>').map_or("", |(_, words)| words));
    }
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")]
        .iter()
        .fold(out, |t, (a, b)| t.replace(a, b))
}

fn page() -> String {
    let (faces, notes) = (Faces::of(&family()), BookNotes::default());
    book_html::render(&book(), &Page::plain(&faces, &notes), &guide_book::kept).expect("a page")
}

#[test]
fn a_print_and_a_page_say_every_word_of_a_guide_in_whatever_letters() {
    let notes = BookNotes::default();
    let pdf = book_pdf::render(&book(), &family(), &Print::plain(&notes), &guide_book::kept).expect("a print");
    let said = copied(&pdf);
    assert_eq!(unsaid(&said), Vec::<String>::new(), "of the print");
    assert!(
        said.contains("\u{7070}\u{6d41}\u{3046}\u{3089}\u{3089}") && said.contains('\u{1f642}'),
        "each letter its own"
    );
    let html = page();
    for lay in ["phone", "desk", "wide"] {
        assert_eq!(unsaid(&read(&html, lay)), Vec::<String>::new(), "of the page's {lay}");
    }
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

/// Every letter that a font lacks is drawn as the same box, and copied as itself; a print with none is as it was.
#[test]
fn letters_a_font_lacks_are_each_copied_as_themselves() {
    let print = |words: &str| {
        let mut doc = PdfDocument::new(None, "Made up", "Nobody");
        let font = doc.font(font("inter_regular"));
        let page = doc.page(200.0, 100.0);
        doc.draw_on(page).text(font, 12.0, (10.0, 20.0), words, 0.0, 0.0);
        doc.write()
    };
    let words = "\u{7070}\u{6d41}a\u{7070}\u{1f642}";
    let lacking = print(words);
    assert_eq!(neue_core::kotlin::trim_end(&copied(&lacking)), words);
    let identity = |pdf: &[u8]| String::from_utf8_lossy(pdf).contains("/CIDToGIDMap /Identity");
    assert!(!identity(&lacking) && identity(&print("a word")));
}
