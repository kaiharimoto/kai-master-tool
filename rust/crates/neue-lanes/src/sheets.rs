//! R6.3's lanes of the app's plain sheets, in the shapes `ParitySheets.kt` wrote Kotlin's answers: `session-report`, a Fine
//! Tuning session's report kept, compared and printed, `sheet-pages`, the decklist to hand in, and `siding-guide`, the plans
//! against a field.

use std::rc::Rc;

use neue_core::ai::chat::ChatTurn;
use neue_core::ai::report::report_measures;
use neue_core::ai::report::report_pdf::{self, KeyCard, Printing};
use neue_core::ai::report::session_report::{self, SessionReport};
use neue_core::kotlinx::{self, Config};
use neue_core::model::card::CardId;
use neue_core::pdf::decklist_page::{self, Decklist, Row};
use neue_core::pdf::pdf_document::PdfImage;
use neue_core::pdf::typeset::SheetFonts;
use neue_core::siding::deck_siding::Turn;
use neue_core::siding::siding_guide::{self, GuideCard, GuideContent, GuideMatchup, GuidePlan, GuideStyle, GuideTurn};
use neue_parity::sha256_hex;
use serde_json::{Value, json};

use crate::guide::{field, int, list, text};
use crate::pdf::app_font;

fn fonts(input: &Value) -> SheetFonts {
    let font = |name: &str| Rc::new(app_font(input, name));
    SheetFonts { regular: font("inter_regular"), bold: font("inter_bold"), mono: font("jetbrainsmono_regular") }
}

/// A file whole by its digest, and what its pages draw, line by line.
fn file(bytes: &[u8]) -> Value {
    let text: String = bytes.iter().map(|b| char::from(*b)).collect();
    let pages = text.split("stream\n").filter(|s| s.starts_with("BT /F"));
    let drawn: Vec<&str> = pages.flat_map(|s| s.split("\nend").next().unwrap_or_default().split('\n')).collect();
    json!({ "bytes": bytes.len(), "sha256": sha256_hex(bytes), "drawn": drawn })
}

fn log(input: &Value, key: &str) -> Vec<SessionReport> {
    session_report::read(field(input, key).as_str())
}

fn written(log: &[SessionReport]) -> String {
    session_report::write(log).expect("a report writes")
}

fn kept(input: &Value) -> Value {
    let log = log(input, "text");
    let next: SessionReport = kotlinx::decode(
        r#"{"deckId":"d","deckName":"Made-up deck","at":7,"mode":"tune","understanding":50,"playing":40,"mirror":30}"#,
        &Config::DEFAULT,
    )
    .expect("a report");
    let all: Vec<&SessionReport> = log.iter().chain([&next]).collect();
    let change = |r: &&SessionReport| {
        [session_report::change(&log, r, |r| r.understanding), session_report::change(&log, r, |r| r.mirror)]
    };
    json!({
        "written": written(&log),
        "again": session_report::read(Some(&written(&log))) == log,
        "minutes": log.iter().map(SessionReport::minutes).collect::<Vec<_>>(),
        "added": written(&session_report::add(&log, next.clone(), None)),
        "last": written(&session_report::add(&log, next.clone(), Some(1))),
        "change": all.iter().flat_map(change).collect::<Vec<_>>(),
    })
}

fn words(input: &Value) -> Value {
    let raw =
        |v: &Value| (!v.is_null()).then(|| f64::from_bits(u64::from_str_radix(text(v, "bits"), 16).expect("bits")));
    let scores = field(input, "scores").as_array().expect("scores").iter().map(|v| session_report::score(raw(v)));
    let modes = session_report::MODES.iter().chain(&["", "other"]).map(|m| session_report::mode_words(m));
    json!({
        "modes": modes.collect::<Vec<_>>(),
        "scores": scores.collect::<Vec<_>>(),
        "paths": (["d1", "a/b", "", "\u{c9} x"].map(session_report::path)),
        "none": report_measures::NONE,
    })
}

fn doc(input: &Value) -> Value {
    let doc = session_report::parse(field(input, "text").as_str());
    let section = |s: &session_report::Section| std::iter::once(&s.name).chain(&s.entries).cloned().collect::<Vec<_>>();
    json!({
        "title": doc.title,
        "sections": doc.sections.iter().map(section).collect::<Vec<_>>(),
        "count": doc.entry_count(),
        "empty": doc.is_empty(),
        "cards": doc.card_mentions(),
    })
}

fn asked(input: &Value) -> Value {
    let turns: Vec<ChatTurn> =
        kotlinx::decode(text(input, "turns"), &Config { ignore_unknown_keys: true, ..Config::DEFAULT })
            .expect("the turns");
    let one = |a: &session_report::Asked| [a.question.clone(), a.answer.clone()];
    json!({
        "asked": session_report::questions(&turns).iter().map(one).collect::<Vec<_>>(),
        "reported": session_report::reported(&turns),
    })
}

fn guide(input: &Value) -> Value {
    let fonts = fonts(input);
    let cards: Vec<KeyCard> = (900_000_001..).zip(list(input, "cards")).collect();
    let image = |id: i32| (id % 2 == 1).then(|| Rc::new(PdfImage::rgb(1, 1, vec![1, 2, 3]).expect("one pixel")));
    let log = log(input, "log");
    let name = if log.len() > 4 {
        "A deck whose name is too long for the head of the page it stands on"
    } else {
        "Made-up deck"
    };
    let doc = session_report::parse(Some(text(input, "text")));
    let with = Printing { fonts: &fonts, zlib: None };
    file(&report_pdf::guide(&doc, name, &log, &cards, "1 October", &image, &with))
}

fn session(input: &Value) -> Value {
    let fonts = fonts(input);
    let doc = session_report::parse(Some(text(input, "text")));
    let with = Printing { fonts: &fonts, zlib: None };
    let report = &log(input, "report")[0];
    file(&report_pdf::session(report, &log(input, "log"), &doc, "1 October", &with))
}

pub fn session_report(input: &Value) -> Value {
    match text(input, "op") {
        "log" => kept(input),
        "words" => words(input),
        "doc" => doc(input),
        "asked" => asked(input),
        "guide" => guide(input),
        "session" => session(input),
        other => panic!("no such question: {other}"),
    }
}

pub fn sheet_pages(input: &Value) -> Value {
    let words = list(input, "words");
    let row = |v: &Value| -> Row { (int(&v[0]), v[1].as_str().expect("a name").to_string()) };
    let rows = |i: usize| -> Vec<Row> { field(input, "rows")[i].as_array().expect("rows").iter().map(row).collect() };
    let list = Decklist {
        first_name: words[0].clone(),
        last_name: words[1].clone(),
        card_game_id: words[2].clone(),
        country: words[3].clone(),
        event_name: words[4].clone(),
        event_date: words[5].clone(),
        deck_name: words[6].clone(),
        monsters: rows(0),
        spells: rows(1),
        traps: rows(2),
        side: rows(3),
        extra: rows(4),
    };
    file(&decklist_page::write(&list, &fonts(input), None))
}

fn plan(v: &Value) -> Option<GuidePlan> {
    let card = |v: &Value| GuideCard {
        id: CardId(int(&v[0])),
        name: v[1].as_str().expect("a name").to_string(),
        count: int(&v[2]),
    };
    let cards = |key: &str| field(v, key).as_array().expect("cards").iter().map(card).collect();
    (!v.is_null()).then(|| GuidePlan { out: cards("out"), into: cards("into"), note: text(v, "note").to_string() })
}

fn matchup(v: &Value) -> GuideMatchup {
    let turn = |v: &Value| GuideTurn {
        turn: if field(v, "first") == true { Turn::First } else { Turn::Second },
        plan: plan(field(v, "plan")),
        theirs: plan(field(v, "theirs")),
    };
    let all = |key: &str| field(v, key).as_array().expect("a list");
    let share = field(v, "share");
    GuideMatchup {
        name: text(v, "name").to_string(),
        share: (!share.is_null()).then(|| int(share)),
        note: text(v, "note").to_string(),
        covers: all("covers").iter().map(|id| CardId(int(id))).collect(),
        turns: all("turns").iter().map(turn).collect(),
    }
}

pub fn siding_guide(input: &Value) -> Value {
    let words = list(input, "words");
    let content = GuideContent {
        deck_name: words[0].clone(),
        web_name: words[1].clone(),
        counts: words[2].clone(),
        web_notes: words[3].clone(),
        coverage: list(input, "coverage"),
        matchups: field(input, "matchups").as_array().expect("matchups").iter().map(matchup).collect(),
    };
    let print = |id: i32| PdfImage::rgb(1, 1, vec![1, 2, u8::try_from(id % 100).expect("a byte")]).expect("one pixel");
    let image = |id: CardId| (id.0 % 3 != 0).then(|| Rc::new(print(id.0)));
    let style = if field(input, "list") == true { GuideStyle::List } else { GuideStyle::Art };
    file(&siding_guide::write(&content, &fonts(input), &image, None, style))
}
