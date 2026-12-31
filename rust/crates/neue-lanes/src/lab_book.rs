//! R6.5a's `lab-book`, in the shape `ParityLabBook.kt` wrote Kotlin's answers: the harness lab and the guide's book.

use crate::sums::hex_text;
use neue_core::ai::brain::{brain_measure, brain_series};
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::exam::author_exam::ExamRun;
use neue_core::ai::lab::guide_measures::{self, Against, Claim, Deck};
use neue_core::ai::lab::lab_book::{self, Beside, Proofs};
use neue_core::ai::lab::lab_trial::RunRecord;
use neue_core::ai::lab::{lab_judge, lab_start, lab_verify};
use neue_core::ai::report::book::book_writer::Context;
use neue_core::ai::report::book::guide_book::{self, Block, Chapter, GuideBook};
use neue_core::ai::report::session_report::SessionReport;
use neue_core::json;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use serde_json::{Value, json};

use crate::course::{field, flag, list, maybe, text};
use crate::guide::{object_of, thrown, words};

const LENIENT: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn held(t: &str) -> String {
    format!("{} {}", hex_text(t), kotlin::length(t))
}

fn given<T: Typed>(t: &str) -> T {
    kotlinx::decode(t, &LENIENT).expect("the exporter wrote it")
}

fn book(t: &str) -> GuideBook {
    guide_book::read(Some(t)).expect("a book")
}

fn deck(input: &Value) -> Deck {
    let d = list(input, "deck");
    Deck { main: words(&d[0]), extra: words(&d[1]), side: words(&d[2]) }
}

fn all(input: &Value, key: &str) -> Vec<String> {
    words(field(input, key))
}

const TEXTS: [(&str, &str); 8] = [
    ("alpha wisp", "Add 1 \"Echo\" card from your deck, or Special Summon Bravo Imp."),
    ("echo gem", "Draw 1 card."),
    ("bravo imp", ""),
    ("paper lantern", "You can send 1 \"X\" card."),
    ("tango fused", "2 monsters"),
    ("alpha wisp prime", "x"),
    ("lantern", "Paper."),
    ("elk", "Draw."),
];

fn card_text(name: &str) -> Option<String> {
    let name = kotlin::lowercase(name);
    TEXTS.iter().find(|(card, _)| *card == name).map(|(_, text)| (*text).to_string())
}

fn run(input: &Value) -> Value {
    let main = field(input, "deck").as_array().map(|_| all(input, "deck"));
    let known = |name: &str| {
        let cards =
            ["Echo Gem", "Alpha Wisp", "Bravo Imp", "Moth", "Paper Lantern", "Lantern", "Tango Fused", "Delta Ox"];
        let mut cards = cards.iter().chain(["Stray Card"].iter());
        cards.find(|c| kotlin::equals_ignore_case(c, kotlin::trim(name))).map(ToString::to_string)
    };
    let extra = ["Tango Fused".to_string()];
    let ctx = Context {
        known: &known,
        deck: main.as_deref(),
        now: 5,
        deck_print: "print-1",
        notes_hash: "notes-1",
        extra: Some(&extra),
        stats: &|_| None,
        app_version: "",
        review_deck: None,
        sided: None,
        ruled: None,
    };
    let turns: Vec<ChatTurn> = given(text(input, "transcript"));
    let (notes, facts) = (all(input, "notes"), all(input, "facts"));
    let beside = Beside { transcript: &turns, notes: &notes, app_facts: &facts };
    let sent = object_of(text(input, "input"));
    thrown(lab_book::run(&sent, &book(text(input, "book")), &ctx, beside, flag(input, "partial")).and_then(|o| {
        let message = o.result.message;
        Ok(json!({ "ok": {
            "message": if kotlin::length(&message) <= 600 { message } else { held(&message) },
            "ok": o.result.ok,
            "book": held(&guide_book::write(&o.result.book)?),
            "refused": o.refused,
            "kept": o.kept_sections,
            "sent": o.sent_sections,
        } }))
    }))
}

fn read(input: &Value) -> Value {
    let (x, d) = (book(text(input, "book")), deck(input));
    let t = guide_measures::textbook(&x, &d).expect("a book");
    let steps = x.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0).filter_map(|b| match b {
        Block::Line(b) => Some(&b.line.steps),
        _ => None,
    });
    let steps = steps.flatten().map(|s| {
        let named = |c: &Claim| match c {
            Claim::Supported => "SUPPORTED",
            Claim::NotInText => "NOT_IN_TEXT",
            Claim::Uncheckable => "UNCHECKABLE",
        };
        guide_measures::step_claims(s, &d, &card_text).iter().map(named).collect::<Vec<_>>()
    });
    let plain = book(
        r#"{"title":"Plain","chapters":[{"title":"Only","sections":[{"title":"S","blocks":[{"type":"text","text":"Words."}]}]}]}"#,
    );
    json!({
        "words": guide_measures::words(&x),
        "prose": guide_measures::prose(&x),
        "played": guide_measures::played(&x),
        "textbook": [
            t.claims, t.claims_whole, t.claims_evidenced, t.choices, t.choices_reasoned, t.main_explained, t.worked,
            t.terms, t.terms_before_use,
        ],
        "steps": steps.collect::<Vec<_>>(),
        "text": kotlin::lines(&lab_judge::text(&x)),
        "brief": held(&lab_judge::brief(&d, &x, &plain)),
    })
}

/// `lab-book`: a trial's runs and the guide's book.
pub fn lab_book(input: &Value) -> Value {
    match text(input, "op") {
        "run" => run(input),
        "actions" => json!(lab_book::ACTIONS.iter().chain(lab_book::WRITES).collect::<Vec<_>>()),
        "measure" => {
            let proofs =
                Proofs { sources: all(input, "sources"), calculated: all(input, "calculated"), ..Proofs::default() };
            let against = Against {
                deck: &deck(input),
                field: &all(input, "field"),
                proofs: &proofs,
                intensity: text(input, "intensity"),
                text: &card_text,
            };
            let record: RunRecord = given(text(input, "record"));
            let m = guide_measures::of(&book(text(input, "book")), &record, against).expect("a book");
            json!(kotlinx::encode(&m, &Config::DEFAULT).expect("measures").split(",\"").collect::<Vec<_>>())
        }
        "book" => read(input),
        "lacks" => json!(lab_verify::checklist(
            &book(text(input, "book")),
            &deck(input),
            &all(input, "field"),
            text(input, "intensity")
        )),
        "shown" => {
            let plain = book(
                r#"{"title":"Plain","chapters":[{"title":"Only","sections":[{"title":"S","blocks":[{"type":"text","text":"Words."}]}]}]}"#,
            );
            let none = book(r#"{"title":"Nothing yet"}"#);
            json!(kotlin::lines(&lab_judge::brief(&deck(input), &plain, &none)))
        }
        "own" => {
            let (start, end) = (maybe(input, "start").map(book), book(text(input, "end")));
            let before = start.as_ref().map(|s| {
                let had = |c: &Chapter| lab_start::before(s, c).map(|b| format!("{}|{}", b.id, b.title));
                end.chapters.iter().map(had).collect::<Vec<_>>()
            });
            let added = lab_start::added(start.as_ref(), &end);
            json!({
                "own": guide_book::write(&lab_start::own(start.as_ref(), &end)).expect("a book"),
                "added": added.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(),
                "before": before,
            })
        }
        "texts" => json!(lab_book::texts_of(Some(&json::parse(text(input, "json")).expect("JSON")))),
        "brain" => {
            let runs: Vec<ExamRun> = given(text(input, "runs"));
            let report: Option<SessionReport> = maybe(input, "report").map(given);
            let series = brain_series::Reading {
                pairs: 10,
                both: 3,
                only_with: 4,
                only_without: 2,
                neither: 1,
                unpaired: 0,
                short: Vec::new(),
                drawn: 0,
            };
            let series = flag(input, "series").then_some(&series);
            json!(brain_measure::read(&runs, &[], report.as_ref(), series).lines())
        }
        op => panic!("no such question: {op}"),
    }
}
