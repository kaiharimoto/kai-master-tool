//! R6.3's lanes of what a guide is exported as, in the shapes `ParityGuideExport.kt` wrote Kotlin's answers: `guide-export`,
//! the phone's PDF, the slides and the one-file HTML page, each file whole by its size and its digest; and `guide-reading`,
//! the guide as words that reflow, whole.

use std::rc::Rc;

use neue_core::ai::report::book::book_flow::Decks;
use neue_core::ai::report::book::book_html::{self, Page};
use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::book_pdf::{self, Print};
use neue_core::ai::report::book::guide_book::{self, GuideBook, guide_name_key};
use neue_core::ai::report::book::guide_card_links::GuideCardLinks;
use neue_core::ai::report::book::guide_deck_fit::GuideDeckFit;
use neue_core::ai::report::book::guide_reading_html::{self, Reading};
use neue_core::ai::report::book::ink::{Drawing, Op, Weight};
use neue_core::ai::report::book::pdf_ink::Pictures;
use neue_core::ai::report::book::pen::BookType;
use neue_core::ai::report::book::{book_slides, svg_ink};
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::kotlin::float_to_string;
use neue_core::layout::group_bands::{self, BandInput};
use neue_core::model::card::{Card, CardId};
use neue_core::pdf::pdf_document::PdfImage;
use neue_parity::sha256_hex;
use serde_json::{Value, json};

use crate::deck::card_of;
use crate::guide::{field, list, said, text};
use crate::guide_ink::{Names, faces};
use crate::guide_writer::book_of;
use crate::pdf::app_font;

const PICTURED: [&str; 5] = ["Alpha Wisp", "Bravo Wisp", "Echo Gem", "Golf Myth", "Lima Rank"];
const BACK: &str = "data:image/webp;base64,CCCC";

fn yes(input: &Value, key: &str) -> bool {
    input.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn href(name: &str) -> Option<String> {
    PICTURED.iter().position(|n| *n == name).map(|i| format!("data:image/png;base64,AAA{i}"))
}

fn hero(name: &str) -> Option<String> {
    (name == "Alpha Wisp").then(|| "data:image/jpeg;base64,BBB\"&".to_string())
}

/// The case's cards, by a name whatever its case.
fn cards(input: &Value) -> Vec<Card> {
    input.get("cards").and_then(Value::as_array).map(|all| all.iter().map(card_of).collect()).unwrap_or_default()
}

fn links<'a>(book: &'a GuideBook, cards: &[Card]) -> GuideCardLinks<'a> {
    let card = |n: &str| cards.iter().find(|c| guide_name_key(&c.name) == guide_name_key(n)).cloned();
    GuideCardLinks::new(book, &["Kilo Fused".to_string()], &card).expect("a book whose blocks write")
}

/// A float from its bits.
fn float(v: &Value) -> f32 {
    f32::from_bits(u32::from_str_radix(v.as_str().expect("bits"), 16).expect("bits"))
}

fn digest(bytes: &[u8]) -> Value {
    json!({ "bytes": bytes.len(), "sha256": sha256_hex(bytes) })
}

/// What stands on a page: its words, its cards and its places to touch, each by where it is.
fn page(d: &Drawing) -> Value {
    let s = |all: &[f32]| all.iter().map(|x| float_to_string(*x)).collect::<Vec<_>>().join(" ");
    let one = |op: &&Op| {
        Some(said(&match op {
            Op::Text(t) => format!("{} {}", s(&[t.x, t.baseline, t.size]), t.text),
            Op::Card { name, area: a } => format!("{} card {name}", s(&[a.x, a.top, a.w])),
            Op::Artwork { name, area: a } => format!("{} art {name}", s(&[a.x, a.top, a.w])),
            Op::Tag { tag, area: a } => format!("{} {tag}", s(&[a.x, a.top, a.w, a.h])),
            _ => return None,
        }))
    };
    Value::Array(d.flat().iter().filter_map(one).collect())
}

/// The case's book, deck and names, and what they are asked with.
fn with_deck<T>(input: &Value, ask: impl FnOnce(&GuideBook, Decks, &Names, &BookNotes) -> T) -> T {
    let (main, extra, side) = (list(input, "main"), list(input, "extra"), list(input, "side"));
    let decks = Decks { main: Some(&main), extra: Some(&extra), side: Some(&side) };
    let notes = book_notes::read(Some(text(input, "notes")));
    ask(&book_of(text(input, "book")), decks, &Names::read(input), &notes)
}

fn letter(names: &Names, name: &str) -> Option<char> {
    names.stats(name).map(|s| match s.frame.as_str() {
        "spell" => 'S',
        "trap" => 'T',
        _ => 'M',
    })
}

fn printed(input: &Value, slides: bool) -> Value {
    let font = |name: &str| Rc::new(app_font(input, name));
    let medium = font("guide_instrumentsans_medium");
    let family = BookType {
        regular: font("guide_instrumentsans_regular"),
        bold: Rc::clone(&medium),
        medium,
        fallback_regular: Some(font("inter_regular")),
        fallback_medium: Some(font("inter_medium")),
    };
    let pictured = yes(input, "pictured");
    let rgb = |last: u8| Rc::new(PdfImage::rgb(1, 1, vec![1, 2, last]).expect("one pixel"));
    let images: Vec<Rc<PdfImage>> = (0..5).map(rgb).collect();
    let larger = Rc::new(PdfImage::jpeg(3, 3, b"a larger one".to_vec()));
    let art = |name: &str| PICTURED.iter().position(|n| *n == name && pictured).map(|i| Rc::clone(&images[i]));
    let hero = |name: &str| (name == "Alpha Wisp" && pictured).then(|| Rc::clone(&larger));
    let back = pictured.then(|| Rc::new(PdfImage::rgb(1, 1, vec![9, 9, 9]).expect("one pixel")));
    with_deck(input, |book, decks, names, notes| {
        names.marks("all", |marks| {
            let kind = |name: &str| letter(names, name);
            let print = Print {
                pictures: Pictures { art: &art, hero: &hero, back },
                updated: text(input, "updated"),
                decks,
                kind: Some(Rc::new(kind)),
                marks,
                ..Print::plain(notes)
            };
            // Kotlin's recording knows neither the Side Deck nor what a card is.
            let plain = Print { decks: Decks { side: None, ..decks }, marks, ..Print::plain(notes) };
            let file = if slides {
                book_slides::render(book, &family, &print, &guide_book::kept)
            } else {
                book_pdf::render(book, &family, &print, &guide_book::kept)
            };
            let mut out = json!({ "file": digest(&file.expect("a file")) });
            if pictured {
                let pages = if slides {
                    book_slides::recorded(book, &family, &plain)
                } else {
                    book_pdf::recorded(book, &family, &plain)
                };
                out["pages"] = Value::Array(pages.expect("the pages").iter().map(page).collect());
            }
            if !slides {
                out["hero"] = json!(book_pdf::hero(book));
            }
            out
        })
    })
}

fn html(input: &Value) -> Value {
    let faces = faces(input);
    let linked = yes(input, "linked");
    let cards = cards(input);
    with_deck(input, |book, decks, names, notes| {
        let links = links(book, &cards);
        let kind = |name: &str| letter(names, name);
        let (art, larger) = (|name: &str| href(name).filter(|_| linked), |name: &str| hero(name).filter(|_| linked));
        let html = names.marks("all", |marks| {
            let page = Page {
                fonts: &[(Weight::Regular, &[1, 2, 3, 4]), (Weight::Medium, &[5]), (Weight::Mono, &[6])],
                fallback: &[(Weight::Regular, &[7, 8]), (Weight::Medium, &[9])],
                art: &art,
                hero: &larger,
                back: linked.then_some(BACK),
                updated: if linked { "1 October" } else { "" },
                decks,
                kind: Some(Rc::new(kind)),
                marks,
                links: linked.then_some(&links),
                card_css: ".card{}",
                card_js: "go()",
                ..Page::plain(&faces, notes)
            };
            book_html::render(book, &page, &guide_book::kept).expect("a page")
        });
        let mut out = json!({ "page": digest(html.as_bytes()) });
        if yes(input, "whole") {
            out["text"] = html.split("<figure").map(said).collect();
        }
        out
    })
}

pub fn guide_export(input: &Value) -> Value {
    match text(input, "op") {
        "pdf" => printed(input, false),
        "slides" => printed(input, true),
        "html" => html(input),
        "numbers" => {
            let xs: Vec<f32> = field(input, "xs").as_array().expect("numbers").iter().map(float).collect();
            json!({
                "n": xs.iter().map(|x| svg_ink::n(*x)).collect::<Vec<_>>(),
                "gray": xs.iter().chain(&[0.5, 0.2, 0.95, 0.35]).map(|x| svg_ink::gray(*x)).collect::<Vec<_>>(),
            })
        }
        other => panic!("no such question: {other}"),
    }
}

/// Colours in pairs, each the darkest that takes black lettering and the one just darker, on every side of the sum.
const EDGES: [i32; 14] = [
    0x00_d900, 0x00_da00, 0xff_a900, 0xff_aa00, 0x00_cbff, 0x00_ccff, 0xff_95ff, 0xff_96ff, 0x8c_ce1e, 0x8c_cf1e,
    0x3c_cfc8, 0x3c_d0c8, 0xbc_bbbc, 0xbc_bcbc,
];

fn fit(which: &str, decks: Decks) -> Option<GuideDeckFit> {
    if which == "none" {
        return None;
    }
    let zones = [decks.main, decks.extra, decks.side].map(Option::unwrap_or_default);
    let mut names: Vec<String> = Vec::new();
    for name in zones.iter().copied().flatten() {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    let ids: Vec<(String, i32)> = names.into_iter().zip(900_000_001..).collect();
    let id = |name: &str| ids.iter().find(|(n, _)| n == name).map(|(_, id)| *id).expect("a card of the deck");
    let group = |id: &str, name: &str, color: i32, order: i32| DeckGroup {
        id: id.to_string(),
        name: name.to_string(),
        color,
        order,
    };
    let held = [
        ("Alpha Wisp", "s"),
        ("Bravo Wisp", "s"),
        ("Hotel Shade", "h"),
        ("Delta Ox", "h"),
        ("India Fused", "e"),
        ("Lima Rank", "e"),
        ("Mike Rank", "gone"),
        ("Charlie Imp", "o"),
    ];
    let groups = DeckGroups {
        groups: vec![
            group("s", "Starters", 0, 1),
            group("h", "Hand <traps>", 3, 0),
            group("e", "Ex", 9, 2),
            group("o", "One", 1, 3),
        ],
        assignments: held.iter().map(|(n, g)| (CardId(id(n)), g.to_string())).collect(),
        fitted: ["Bravo Wisp", "Alpha Wisp"].map(|n| CardId(id(n))).to_vec(),
    };
    let palette = vec![(0, 0xd0_4040), (1, 0xf0_f0a0), (3, 0x20_4080)];
    let mut fit = GuideDeckFit { groups, ids: ids.clone(), palette, shown: None, shown_ids: Vec::new() };
    match which {
        "shown" | "another deck shown" => {
            let codes: Vec<i32> = zones[0].iter().map(|n| id(n)).collect();
            let of = |code: &i32| fit.groups.assignments.iter().find(|(c, _)| c.0 == *code).map(|(_, g)| g.clone());
            let cells: Vec<Option<String>> = codes.iter().map(of).collect();
            let order: Vec<String> = fit.groups.ordered().iter().map(|g| g.id.clone()).collect();
            fit.shown = group_bands::layout(&BandInput::new(&codes, &cells, &order, (500.0, 900.0)), None);
            fit.shown_ids = if which == "shown" { codes } else { codes[1..].to_vec() };
        }
        "a card unknown" => fit.ids.retain(|(n, _)| n != "Echo Gem"),
        "a group a card" => {
            let mut names: Vec<&String> = Vec::new();
            for name in zones[0] {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            fit.groups = DeckGroups::default();
            for (at, name) in (0_usize..).zip(names) {
                let short: String =
                    name.chars().take(if at.is_multiple_of(3) { usize::MAX } else { 2 + at % 4 }).collect();
                let place = i32::try_from(at).expect("few cards");
                fit.groups.groups.push(group(&format!("g{at}"), &short, place, place));
                fit.groups.assignments.push((CardId(id(name)), format!("g{at}")));
            }
            fit.palette = (0..).zip(EDGES).collect();
        }
        "no groups" => fit.groups = DeckGroups { fitted: fit.groups.fitted, ..DeckGroups::default() },
        _ => {}
    }
    Some(fit)
}

pub fn guide_reading(input: &Value) -> Value {
    let full = yes(input, "full");
    let cards = cards(input);
    let art = |name: &str| {
        let elsewhere = match name {
            "Hotel Shade" => Some("https://example.com/x.png".to_string()),
            "Delta Ox" => Some("data:image/png;base64,".to_string()),
            _ => None,
        };
        href(name).or(elsewhere).filter(|_| full)
    };
    let image = |name: &str| name.starts_with("plate").then(|| name.as_bytes().to_vec());
    with_deck(input, |book, decks, names, notes| {
        let (links, fit) = (links(book, &cards), fit(text(input, "fit"), decks));
        let kind = |name: &str| letter(names, name);
        let html = names.marks(if full { "all" } else { "none" }, |marks| {
            let reading = Reading {
                decks: if yes(input, "deck") { decks } else { Decks::default() },
                art: &art,
                back: full.then_some(BACK),
                marks,
                kind: if full { Some(Rc::new(kind)) } else { None },
                links: full.then_some(&links),
                image: &image,
                fit: fit.as_ref(),
                ..Reading::plain(notes)
            };
            let line = |text: &String| guide_reading_html::line(book, text, &reading).expect("a line");
            match input.get("lines") {
                Some(_) => list(input, "lines").iter().map(line).collect::<Vec<_>>(),
                None => vec![guide_reading_html::render(book, &reading).expect("a page")],
            }
        });
        if input.get("lines").is_some() {
            return json!(html);
        }
        let html = html.concat();
        // `split` at either mark, as Kotlin's at both.
        let parts = html.split("<div class=\"cg-block\"").flat_map(|p| p.split("<span class=\"cg-fit-cell\""));
        parts.map(said).collect()
    })
}
