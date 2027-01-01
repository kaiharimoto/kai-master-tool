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
use neue_core::ai::report::book::book_slides;
use neue_core::ai::report::book::guide_book::{self, Block, Chart, GuideBook};
use neue_core::ai::report::book::ink::{self, Op};
use neue_core::ai::report::book::pen::{BookType, Faces, Pen, Setting};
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
    let lines =
        book_marks::lines(&format!("So: [[{long}]] ends."), &marks, (regular, medium), 16.0, (120.0, true), 0.0);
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

/// "Monsters" beside a board is a hair wider than a phone's column. The app's own word stands whole, its end in the gutter; a writer's is
/// cut, for the next column's words begin there.
#[test]
fn the_name_of_a_boards_zone_is_never_cut() {
    let family = family();
    let faces = Faces::of(&family);
    let pen = Pen::new(&faces, "", book_grid::PHONE);
    let label = Setting::from(pen.grid.scale.label);
    let lines = |how: Setting| pen.line_count("Monsters", pen.grid.column, how);
    assert_eq!((lines(label), lines(label.uncut())), (2, 1));
    let zones = r#"{"title":"T","chapters":[{"title":"C","sections":[{"title":"S","blocks":[{"type":"board","monsters":["A"],"backrow":["B"]},
        {"type":"stepper","title":"D","frames":[{"words":"W","you":{"hand":5,"monsters":["A"]},"them":{"hand":5,"monsters":["B"]}}]}]}]}]}"#;
    let (book, notes) = (guide_book::read(Some(zones)).expect("a guide").with_ids(), BookNotes::default());
    let sheets = book_pdf::recorded(&book, &family, &Print::plain(&notes)).expect("the pages");
    let words = |of: &str| {
        let said = |sheet: &ink::Drawing| {
            sheet.flat().into_iter().filter(|op| matches!(op, Op::Text(t) if t.text == of)).count()
        };
        sheets.iter().map(said).sum::<usize>()
    };
    assert_eq!((words("Monsters"), words("monsters")), (1, 2));
}

/// Each piece goes where the word went.
#[test]
fn every_piece_of_a_long_reference_can_be_touched() {
    let family = family();
    let faces = Faces::of(&family);
    let long = "Itisoneverylongnamethatnobodywouldgivetoafigure";
    let link = |name: &str| (name == "#f").then(|| (long.to_string(), "f".to_string()));
    let marks = BookMarks::NONE.with_refs(&link);
    let lines = book_marks::lines("See [[#f]].", &marks, (&faces.regular, &faces.medium), 16.0, (120.0, true), 0.0);
    let pieces: Vec<&MarkedRun> = lines.iter().skip(1).flat_map(|line| &line.runs).collect();
    assert!(pieces.len() > 2, "{pieces:?}");
    for piece in pieces {
        assert!(matches!(piece, MarkedRun::Words { link: Some(to), .. } if to == "f"), "{piece:?}");
    }
}

/// Words stand beside each other and never on each other, in a table whose words are a letter too long for their columns (reviewer A's).
#[test]
fn no_words_of_a_print_stand_on_others() {
    let table = r#"{"title":"T","chapters":[{"title":"C","sections":[{"title":"S","blocks":[{"type":"table","header":["One","Two","Three"],
        "rows":[["Some words of a row here","aaaaaaiii","aaaaaaiii"],["Some words of a row here","aaaaaaai","aaaaaaai"]]}]}]}]}"#;
    let (family, notes) = (family(), BookNotes::default());
    let faces = Faces::of(&family);
    let small = guide_book::read(Some(table)).expect("a guide").with_ids();
    for book in [small, book()] {
        let mut beside = 0;
        for sheet in book_pdf::recorded(&book, &family, &Print::plain(&notes)).expect("the pages") {
            let mut words: Vec<(f32, f32, f32, String)> = Vec::new();
            for op in sheet.flat() {
                if let Op::Text(t) = op {
                    let end = t.x + faces.by_weight(t.weight).width(&t.text, t.size, t.tracking);
                    words.push((t.baseline, t.x, end, t.text.clone()));
                }
            }
            words.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            for two in words.windows(2).filter(|two| (two[0].0 - two[1].0).abs() < 1.0) {
                assert!(two[0].2 <= two[1].1 + 0.1, "{two:?}");
                beside += 1;
            }
        }
        assert!(beside > 3, "{beside}");
    }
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

/// A block's own links are in a print and in slides, to be pressed, and on a page, each by its name; and one that is no `https` address is in none.
#[test]
fn a_blocks_own_links_go_where_they_say() {
    let book = r#"{"title":"T","chapters":[{"id":"c","title":"C","sections":[{"title":"S","blocks":[{"type":"text","text":"Words.","links":[
        {"label":"The \"first\" of them","url":"https://guides.example/a(1)?b=2&c=%203"},{"label":"Unsafe","url":"javascript:alert(1)"}]}]}]}]}"#;
    let (book, family, notes) =
        (guide_book::read(Some(book)).expect("a guide").with_ids(), family(), BookNotes::default());
    let print = Print::plain(&notes);
    let pdf = book_pdf::render(&book, &family, &print, &guide_book::kept).expect("a print");
    let slides = book_slides::render(&book, &family, &print, &guide_book::kept).expect("slides");
    for made in [pdf, slides] {
        let text = String::from_utf8_lossy(&made).to_string();
        let goes: Vec<&str> = text.split("/S /URI /URI (").skip(1).filter_map(|rest| rest.split(')').next()).collect();
        assert_eq!(goes, ["https://guides.example/a%281%29?b=2&c=%203"]);
        let said = copied(&made);
        assert!(said.contains("The \"first\" of them \u{2192}") && !said.contains("Unsafe"), "{said}");
    }
    let faces = Faces::of(&family);
    let html = book_html::render(&book, &Page::plain(&faces, &notes), &guide_book::kept).expect("a page");
    let link = r#"<a href="https://guides.example/a(1)?b=2&amp;c=%203" target="_blank" rel="noopener noreferrer" aria-label="The &quot;first&quot; of them""#;
    assert_eq!((html.matches(link).count(), html.contains("javascript:alert")), (3, false));
}

/// Whatever is in an address, nothing of it closes the string that it stands in.
#[test]
fn an_address_in_a_print_is_only_an_address() {
    let mut doc = PdfDocument::new(None, "Made up", "Nobody");
    let page = doc.page(200.0, 100.0);
    doc.draw_on(page).web((10.0, 20.0, 30.0, 40.0), "https://guides.example/caf\u{e9}) /Launch (\\x\n");
    let made = doc.write();
    let text = String::from_utf8_lossy(&made);
    assert!(text.contains("/Rect [10 40 40 80] /Border [0 0 0] /A << /S /URI /URI (https://guides.example/caf%C3%A9%29%20/Launch%20%28%5Cx%0A) >> >>"));
}

/// The person's own note on any block is in the copy they make with their marks: on a chapter's summary too, which stands on its opener and was
/// asked for none. A note under a figure's number and a kind this version does not know are drawn as no block, and can be marked nowhere.
#[test]
fn a_print_and_a_page_have_the_persons_note_on_every_block() {
    let (book, family) = (book(), family());
    let marked: Vec<String> = (book.blocks())
        .filter(|b| !matches!(b, Block::Note(_) | Block::Unknown(_) | Block::Visual(_)))
        .map(Block::id)
        .collect();
    assert!(marked.len() > 40 && marked.iter().any(|id| id == "start/abstract"), "{marked:?}");
    let word = |n: usize| format!("Mynote{n}x");
    let notes = marked.iter().enumerate().fold(BookNotes::default(), |notes, (n, id)| notes.note(id, &word(n), 1));
    let pdf = book_pdf::render(&book, &family, &Print::plain(&notes), &guide_book::kept).expect("a print");
    let faces = Faces::of(&family);
    let html = book_html::render(&book, &Page::plain(&faces, &notes), &guide_book::kept).expect("a page");
    let mut said = vec![("the print", copied(&pdf))];
    said.extend(["phone", "desk", "wide"].map(|lay| (lay, read(&html, lay))));
    for (form, words) in said {
        let missing: Vec<&String> =
            (0..marked.len()).filter(|n| !words.contains(&word(*n))).map(|n| &marked[n]).collect();
        assert!(missing.is_empty(), "{form} has no note of {missing:?}");
    }
}

/// A heading over several chapters stands once in the contents, above the first of them.
#[test]
fn the_contents_have_the_headings_over_the_chapters() {
    let book = r#"{"title":"T","chapters":[{"id":"a","title":"One","sections":[{"title":"S","blocks":[{"type":"text","text":"W."}]}],"part":"First things"},{"id":"b","title":"Two","sections":[{"title":"S","blocks":[{"type":"text","text":"W."}]}],"part":"First things"},
        {"id":"c","title":"Three","sections":[{"title":"S","blocks":[{"type":"text","text":"W."}]}],"part":"Last things"}]}"#;
    let (family, notes) = (family(), BookNotes::default());
    let book = guide_book::read(Some(book)).expect("a guide");
    let sheets = book_pdf::recorded(&book, &family, &Print::plain(&notes)).expect("the pages");
    let said: Vec<String> = sheets[0]
        .flat()
        .into_iter()
        .filter_map(|op| if let Op::Text(t) = op { Some(t.text.clone()) } else { None })
        .collect();
    let at = |words: &str| -> Vec<usize> { (0..said.len()).filter(|i| said[*i] == words).collect() };
    assert_eq!((at("First things").len(), at("Last things").len()), (1, 1), "{said:?}");
    let order = ["First things", "One", "Two", "Last things", "Three"].map(|words| at(words)[0]);
    assert!(order.is_sorted(), "{said:?}");
}

/// The layout measures each letter by itself, and so does a print. A browser that set some closer would leave the room it saved before the next
/// bold word or link, up to twice a space.
#[test]
fn a_page_sets_its_letters_as_they_were_measured() {
    assert!(page().contains("svg text{text-rendering:geometricPrecision;font-kerning:none}"));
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
    // The map has a place for each glyph and one for each letter that is lacking, two bytes each.
    let text = String::from_utf8_lossy(&lacking);
    let map = text.split("/CIDToGIDMap ").nth(1).and_then(|rest| rest.split(' ').next()).expect("its number");
    let length =
        text.split(&format!("\n{map} 0 obj")).nth(1).and_then(|o| o.split("/Length ").nth(1)).expect("the map");
    let length: i32 = length.split([' ', '>']).next().expect("its length").parse().expect("a number");
    assert_eq!(length, 2 * (font("inter_regular").glyph_count + 3));
}
