//! R6.3's lane `guide-flow`: a guide laid out on the grid (`BookFlow`), in the shapes `ParityGuideFlow.kt` wrote Kotlin's
//! answers: every item, its gap, its lines, what stands beside it and every mark it draws, a line of text each.

use std::rc::Rc;

use neue_core::ai::report::book::book_flow::{
    self, Back, BookFlow, Decks, Gap, Item, Known, Piece, Reading, Scroll, blocks_of_play, frame_id,
};
use neue_core::ai::report::book::book_grid::{self, BookGrid, Scale, Type};
use neue_core::ai::report::book::guide_book::{Block, Chapter, GuideBook};
use neue_core::ai::report::book::ink::Weight;
use neue_core::ai::report::book::pen::Faces;
use neue_core::kotlin::{self, float_to_string};
use serde_json::{Value, json};

use crate::guide::{field, list, said, text};
use crate::guide_ink::{Names, faces, lines};
use crate::guide_writer::book_of;

/// The reader's grid, as `ReaderLayout` works one out.
fn reader(desktop: bool, width: f32, columns: i32, note: bool) -> BookGrid {
    let base = if desktop { book_grid::DESK } else { book_grid::PHONE };
    let gap = if width >= 560.0 { 16.0 } else { 8.0 };
    let size = if note { 17.0 * 0.85 } else { 17.0 };
    let lead = size * if note { 1.45 } else { 1.55 };
    let (n, between) = if columns == 4 {
        (4.0, 3.0)
    } else if columns == 6 {
        (6.0, 5.0)
    } else {
        (10.0, 9.0)
    };
    BookGrid {
        width,
        margin: 0.0,
        columns,
        column: (width - between * gap) / n,
        gutter: gap,
        scale: Scale {
            body: Type { size, lead, weight: Weight::Regular, wrap_lead: lead },
            label: Type { size: 14.0, lead, weight: Weight::Medium, wrap_lead: 19.0 },
            ..base.scale
        },
        ..base
    }
}

/// A way a guide is laid out: its grid, its scroll, and whether its art stands beside the words.
fn way(name: &str) -> (BookGrid, Option<Scroll>, bool) {
    let reading =
        |heading: f32, annotation, card_width| Some(Reading { spacing: 54.0, heading, annotation, card_width });
    match name {
        "page" => (book_grid::PHONE, None, false),
        "slides" => (BookGrid { name: "slides-words", columns: 6, ..book_grid::SLIDES }, None, true),
        "phone" => (book_grid::PHONE, Some(Scroll::PHONE), false),
        "desk" => (book_grid::DESK, Some(Scroll::DESK), false),
        "wide" => (book_grid::DESK, Some(Scroll::WIDE), false),
        "reader" => {
            let scroll = Scroll { reading: reading(17.0 * 1.9, None, 130.0), ..Scroll::PHONE };
            (reader(false, 360.0, 6, false), Some(scroll), false)
        }
        _ => {
            let notes = Some(reader(true, 240.0, 4, true));
            let wide = Some(reader(true, 880.0, 10, false));
            let scroll = Scroll { wide, reading: reading(17.0 * 2.4, notes, 168.0), ..Scroll::PHONE };
            (reader(true, 612.0, 6, false), Some(scroll), false)
        }
    }
}

fn piece(p: &Piece, step: &str, out: &mut Vec<String>) {
    let size = [p.drawing.width, p.drawing.height].map(float_to_string).join(" ");
    out.push(format!("{step}piece {} {size}", p.lines));
    lines(&p.drawing.ops, &format!("{step}  "), out);
}

fn item(i: &Item, step: &str, out: &mut Vec<String>) {
    let block = i.block.map_or("-".to_string(), Block::id);
    let wide = if i.wide { "wide" } else { "-" };
    out.push(format!("{step}item {} {} {wide} {block} {}", i.gap.name(), i.lines(), i.id));
    for p in &i.pieces {
        piece(p, &format!("{step}  "), out);
    }
    if let Some(side) = &i.side {
        out.push(format!("{step}  beside"));
        item(side, &format!("{step}    "), out);
    }
}

fn told(lines: &[String]) -> Value {
    Value::Array(lines.iter().map(|l| said(l)).collect())
}

fn items(all: &[Item]) -> Value {
    let mut out = Vec::new();
    for i in all {
        item(i, "", &mut out);
    }
    told(&out)
}

fn pieces(all: &[Option<Piece>]) -> Value {
    let mut out = Vec::new();
    for p in all {
        match p {
            Some(p) => piece(p, "", &mut out),
            None => out.push("none".to_string()),
        }
    }
    told(&out)
}

/// Lays the case's book out in a way and asks `with` of it.
fn flowing<T>(input: &Value, way_of: &str, faces: &Faces, with: impl FnOnce(&BookFlow) -> T) -> T {
    let book = book_of(text(input, "book"));
    let deck = |key: &str| input.get(key).map(|_| list(input, key));
    let (main, extra, side) = (deck("main"), deck("extra"), deck("side"));
    let names = Names::read(input);
    let kind = |name: &str| {
        names.stats(name).map(|s| match s.frame.as_str() {
            "spell" => 'S',
            "trap" => 'T',
            _ => 'M',
        })
    };
    let (grid, scroll, aside) = way(way_of);
    names.marks("all", |marks| {
        let decks = Decks { main: main.as_deref(), extra: extra.as_deref(), side: side.as_deref() };
        let known = Known::of(&book, decks, Some(Rc::new(kind)), marks);
        with(&BookFlow::new(faces, &book, known, grid, aside, scroll).expect("a book whose blocks write"))
    })
}

fn figure(f: &BookFlow) -> Option<Piece> {
    f.cover_figure()
}

fn chapters(f: &BookFlow) -> Value {
    let each = |c: &book_flow::LaidChapter| {
        let section =
            |s: &book_flow::LaidSection| json!({ "head": format!("{} {}", s.id, s.title), "items": items(&s.items) });
        json!({
            "head": format!("{} {} {}", c.id, c.number, c.title),
            "opener": items(&c.opener),
            "sections": c.sections.iter().map(section).collect::<Vec<_>>(),
        })
    };
    Value::Array(f.chapters().iter().map(each).collect())
}

const HEADS: &[&str] = &[
    "Concurrent sums, from zero",
    "One word",
    "What a long chapter title is and why it is the",
    "Unbreakablelongwordthatdoesnotfitonthehead at all",
    "A \u{2013} dash after one and then very many more words",
    "The deck (as it was in the spring of the year)",
    " spaced   out   words that go on and on and on ",
    "",
    "Go for it, and the, of",
    ": odd start that goes on for longer than a head may",
];

fn front(f: &BookFlow, input: &Value) -> Value {
    let back = f.back(&|id| format!("of {id}"));
    let all = &f.book.chapters;
    let length = |c: &Chapter| kotlin::length(&c.title).to_string();
    let nothing = |_: &Chapter| String::new();
    let contents = [
        f.contents(all, &back, &length),
        f.contents(all.get(1..).unwrap_or_default(), &[], &nothing),
        f.contents(&[], &[], &nothing),
    ];
    let parts = [1, 2, 3, 4, 5, 40].map(|room| {
        let (parts, fits) = f.contents_parts(all, &back, room);
        let sizes: Vec<String> = parts.iter().map(|p| p.len().to_string()).collect();
        format!("{} {fits}", sizes.join(" "))
    });
    let mut heads: Vec<Option<Piece>> = HEADS
        .iter()
        .map(|h| {
            let n = kotlin::length(h);
            Some(f.running_head(i32::try_from(n).ok(), h, &format!("p. {n}")))
        })
        .collect();
    heads.push(Some(f.running_head(None, " ", " ")));
    let words = [
        f.label_piece("Your note", f.body()),
        f.label_piece("Your note", 3),
        f.words_piece("Search in the Main Phase.", f.body(), false),
        f.words_piece("Search in the Main Phase.", 1, true),
    ];
    let margin = f.margin().map_or("null".to_string(), |m| float_to_string(m.width()));
    let place = [f.body_x(), f.width()].map(float_to_string).join(" ");
    let mut places = vec![format!("{} {place} {} {margin}", f.body(), f.hierarchy)];
    places.extend([Gap::None, Gap::Line, Gap::Two, Gap::Field, Gap::Kicker].map(|g| {
        let lines: Vec<String> = (1..=12).map(|n| f.gap_lines(g, n).to_string()).collect();
        format!("{} {}", g.name(), lines.join(" "))
    }));
    let listed = ["Alpha Wisp", "alpha wisp", "Alpha Wisp", "Echo Gem"].map(ToString::to_string);
    let mut counts: Vec<String> = [("Starters", &[][..]), (" going second ", &[]), ("Nobody", &[]), ("", &listed)]
        .iter()
        .map(|(role, cards)| {
            let n = f.count_of(role, cards);
            format!("Named(count={}, many={}, one={}, of={})", n.count, n.many, n.one, n.of)
        })
        .collect();
    counts.extend(Names::read(input).all().map(|n| f.limit_of(n).to_string()));
    let listing = |b: &Back| format!("{} {} {}", b.id, b.title, b.page);
    json!({
        "top": pieces(&[Some(f.cover_top(None)), Some(f.cover_top(Some("Alpha Wisp"))), f.cover_figure(), Some(f.cover_head())]),
        "back": back.iter().map(listing).collect::<Vec<_>>(),
        "contents": pieces(&contents.map(Some)),
        "parts": parts,
        "heads": pieces(&heads),
        "glossary": items(&f.glossary()),
        "words": pieces(&words.map(Some)),
        "places": places,
        "counts": counts,
    })
}

/// What the reader asks of a flow beside its chapters.
fn asked(f: &BookFlow, extra: &[String]) -> Value {
    let book: &GuideBook = f.book;
    let blocks: Vec<&Block> = book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0).collect();
    let (mut ticked, mut boards, mut steps, mut notes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut puzzles, mut frames) = (Vec::new(), Vec::new());
    for whole in blocks {
        match whole {
            Block::Checklist(b) => ticked.push(f.checklist(whole, b, &[0, 7])),
            Block::Objectives(b) => ticked.push(f.objectives(whole, b, &[1])),
            Block::Hands(b) => puzzles.extend(b.hands.iter().map(|h| Some(f.puzzle(h, false)))),
            Block::Line(b) if blocks_of_play::has_board(b) => {
                boards.extend((0..b.line.steps.len()).chain([99]).map(|at| f.line_board(whole, b, at)));
            }
            Block::Lanes(b) => steps.extend(f.steps(&b.line, None)),
            Block::Stepper(b) => frames.extend((0..f.stepper_frames(b).len()).map(|i| frame_id(b, i))),
            Block::Callout(b) => notes.extend(f.annotation(whole, b)),
            _ => {}
        }
    }
    let one = |name: &str, n: i32| [(name.to_string(), n)];
    let mut counted = vec![
        Some(f.counted("", Some(3), &one("Alpha Wisp", 2), "")),
        Some(f.counted("In", None, &one("Nobody", 1), "+")),
    ];
    counted.extend(f.deck_rows("Deck", extra).into_iter().map(Some));
    json!({
        "ticked": items(&ticked),
        "puzzles": pieces(&puzzles),
        "boards": items(&boards),
        "steps": items(&steps),
        "frames": frames,
        "counted": pieces(&counted),
        "notes": items(&notes),
    })
}

fn words(input: &Value) -> Value {
    let (heads, phrases) = (list(input, "heads"), list(input, "words"));
    let fits = |n: usize| move |t: &str| kotlin::length(t) <= n;
    let whole = [8, 20, 30, 200].map(|n| heads.iter().map(|h| book_flow::whole(h, &fits(n))).collect::<Vec<_>>());
    let hyphen = [1, 2, 3, 5, 8, 11].map(|n| {
        let at = |w: &String| book_flow::hyphen_at(&w.encode_utf16().collect::<Vec<_>>(), &fits(n));
        phrases.iter().map(at).collect::<Vec<_>>()
    });
    let more = ["Alpha, one card.", "Why?! ", "[[Alpha Wisp]] **now**."].map(ToString::to_string);
    let same = [("The main line", "the MAIN-line!"), ("a", "b"), ("", "?"), ("\u{c9}", "\u{e9}")];
    json!({
        "whole": whole,
        "hyphen": hyphen,
        "continued": heads.iter().chain(&more).map(|t| book_flow::continued(t)).collect::<Vec<_>>(),
        "same": same.map(|(a, b)| book_flow::same(a, b).to_string()),
    })
}

pub fn guide_flow(input: &Value) -> Value {
    let op = text(input, "op");
    if op == "words" {
        return words(input);
    }
    let faces = faces(input);
    match op {
        "chapters" => flowing(input, text(input, "way"), &faces, chapters),
        "front" => flowing(input, text(input, "way"), &faces, |f| front(f, input)),
        "asked" => flowing(input, text(input, "way"), &faces, |f| asked(f, &list(input, "extra"))),
        "tagline" => pieces(&["page", "slides", "desk"].map(|way| flowing(input, way, &faces, figure))),
        other => panic!("no such question: {other} ({})", field(input, "op")),
    }
}
