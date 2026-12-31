//! R6.2's `guide-writer` lane, in the shapes `ParityGuideWriter.kt` wrote Kotlin's answers: `reader_guide`'s actions on a
//! book, its pages, what a run changed told and undone, whether a guide is of the deck as it is, and the upgrade planned.

use crate::sums::hex_text;
use neue_core::ai::report::book::book_freshness::{self, DeckState};
use neue_core::ai::report::book::book_writer::{Answer, Context};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_pages::{self, Page};
use neue_core::ai::report::book::lookups::CardStats;
use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
use neue_core::ai::report::book::{book_checks, book_review, book_upgrade, write_brief};
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::json;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Typed};
use neue_core::model::deck::Deck;
use serde_json::{Map, Value, json};

use crate::guide::{
    blocks_of, field, int, list, list_or_null, object_of, said, stats_of, text, text_or_null, thrown, words,
};

/// The writer's clock in the exporter.
const NOW: i64 = 1_760_000_000_000;

pub fn book_of(text: &str) -> GuideBook {
    guide_book::read(Some(text)).expect("a book")
}

pub fn compact(book: &GuideBook) -> String {
    kotlinx::encode(book, &guide_book::JSON).expect("a finite book")
}

/// What a case is judged by, owned: the made-up cards, the deck, its Extra Deck, the version and the prints.
pub struct Setting {
    stats: Vec<(String, CardStats)>,
    deck: Option<Vec<String>>,
    extra: Option<Vec<String>>,
    version: String,
    print: String,
    notes: String,
    /// What its siding is judged by, where it is.
    side: Option<Vec<String>>,
}

impl Setting {
    pub fn read(input: &Value) -> Self {
        let s = field(input, "setting");
        let own = |key: &str| text(s, key).to_string();
        Self {
            stats: stats_of(input),
            deck: list_or_null(s, "deck"),
            extra: list_or_null(s, "extra"),
            version: own("version"),
            print: own("print"),
            notes: own("notes"),
            side: s.get("side").and_then(|_| list_or_null(s, "side")),
        }
    }

    /// Asks `with` with the context a write is judged by.
    pub fn judge<T>(&self, review_deck: Option<&Deck>, with: impl FnOnce(&Context) -> T) -> T {
        let key = guide_book::guide_name_key;
        let known = |name: &str| self.stats.iter().map(|(n, _)| n).find(|n| key(n) == key(name)).cloned();
        let stats = |name: &str| self.stats.iter().find(|(n, _)| n == name).map(|(_, s)| s.clone());
        // As the exporter judges siding: each card in is one of the setting's, and as many go out.
        let sided = |out: &[String], into: &[String]| {
            let side = self.side.as_deref().unwrap_or_default();
            let wrong = into.iter().filter(|c| !side.contains(c)).map(|c| format!("{c} is not in the Side Deck"));
            wrong.chain((out.len() != into.len()).then(|| format!("{} go out", out.len()))).collect()
        };
        with(&Context {
            known: &known,
            deck: self.deck.as_deref(),
            now: NOW,
            deck_print: &self.print,
            notes_hash: &self.notes,
            extra: self.extra.as_deref(),
            stats: &stats,
            app_version: &self.version,
            review_deck,
            sided: self.side.is_some().then_some(&sided),
            ruled: None,
        })
    }
}

/// How a message begins and goes on round a decoder's own words, which no port has.
const DID_NOT_READ: &[(&str, &str)] = &[
    ("The chapter did not read: ", " Each block needs"),
    ("The block did not read: ", " It needs"),
    ("The section did not read: ", " It needs"),
];

fn masked(message: &str) -> String {
    let roles = "\"\u{2026}\"}]}. ";
    if message.starts_with("roles did not read: each is") {
        return message.split_once(roles).map(|(head, _)| format!("{head}{roles}")).expect("the rest of it");
    }
    let Some((head, tail)) = DID_NOT_READ.iter().find(|(head, _)| message.starts_with(head)) else {
        return message.to_string();
    };
    let rest = message[head.len()..].find(tail).map_or("", |at| &message[head.len() + at..]);
    format!("{head}?{rest}")
}

pub fn answer(answer: Answer, book: &GuideBook) -> Value {
    thrown(answer.map(|r| {
        let mut out = Map::new();
        out.insert("message".to_string(), said(&masked(&r.message)));
        out.insert("ok".to_string(), json!(r.ok));
        if !r.book.same(book) {
            out.insert("book".to_string(), json!(compact(&r.book)));
        }
        Value::Object(out)
    }))
}

fn runs(input: &Value) -> Value {
    let book = book_of(text(input, "book"));
    let (sources, calculated, heard) = (list(input, "sources"), list(input, "calculated"), list(input, "heard"));
    let proofs = Proofs { sources: &sources, calculated: &calculated, heard: &heard, ..Proofs::default() };
    Setting::read(input).judge(None, |ctx| {
        Value::Array(
            list(input, "inputs")
                .iter()
                .map(|i| answer(reader_guide_tool::run(&book, &object_of(i), ctx, &proofs), &book))
                .collect(),
        )
    })
}

fn page(p: &Page) -> Value {
    let text = if kotlin::length(&p.text) > 2500 {
        json!({ "sha256": hex_text(&p.text), "units": kotlin::length(&p.text) })
    } else {
        said(&p.text)
    };
    json!({ "text": text, "from": p.from, "next": p.next, "total": p.total })
}

fn froms(input: &Value) -> Vec<i32> {
    field(input, "froms").as_array().expect("places").iter().map(int).collect()
}

fn pages(input: &Value) -> Value {
    let book = book_of(text(input, "book"));
    let c = &book.chapters[0];
    let froms = froms(input);
    let each = |f: &dyn Fn(i32) -> Page| froms.iter().map(|at| page(&f(*at))).collect::<Vec<_>>();
    json!({
        "stamp": guide_pages::stamp(c).expect("a finite chapter"),
        "json": each(&|at| guide_pages::json(c, at, 0).expect("a finite chapter")),
        "reserved": each(&|at| guide_pages::json(c, at, 5000).expect("a finite chapter")),
        "text": each(&|at| guide_pages::text(c, at).expect("a finite chapter")),
        "outline": guide_pages::outline(&book).expect("a finite book"),
    })
}

fn fresh(input: &Value) -> Value {
    let book = book_of(text(input, "book"));
    let also = list(input, "also");
    let asked = field(input, "asked").as_array().expect("prints");
    Value::Array(
        asked
            .iter()
            .map(|a| {
                let s = book_freshness::of(&book, a[0].as_str(), a[1].as_str(), &also);
                let deck = match s.deck {
                    DeckState::Current => "CURRENT",
                    DeckState::Changed => "CHANGED",
                    DeckState::Unknown => "UNKNOWN",
                };
                json!({
                    "deck": deck,
                    "olderDeck": s.older_deck,
                    "front": s.front_on_older_deck,
                    "olderNotes": s.older_notes,
                    "stale": s.stale(),
                    "words": book_freshness::words(&book, &s, "Helper"),
                })
            })
            .collect(),
    )
}

fn told(input: &Value) -> Value {
    let (was, now) = (text_or_null(input, "before"), text_or_null(input, "after"));
    let changes = book_review::changes(was, now).expect("finite books");
    let (added, removed) = book_review::diff(was, now).expect("finite books");
    // What an entry put back leaves, in the compact form; a file no reading makes a book, as it is.
    let left = |entry: &str, added: bool| {
        book_review::revert(was, now, entry, added)
            .expect("finite books")
            .map(|t| guide_book::read(Some(&t)).map_or(t, |b| compact(&b)))
    };
    let also = list(input, "also");
    json!({
        "changes": changes.iter().map(|c| json!([c.entry, c.chapter, c.added])).collect::<Vec<_>>(),
        "added": added,
        "removed": removed,
        "reverted": changes.iter().map(|c| left(&c.entry, c.added)).collect::<Vec<_>>(),
        "others": [left(&also[0], true), left(&also[1], false), left(&also[1], true)],
    })
}

/// `guide-writer`.
pub fn guide_writer(input: &Value) -> Value {
    match text(input, "op") {
        "runs" => runs(input),
        "numberTexts" => {
            let mut out: Vec<Vec<String>> = list(input, "texts")
                .iter()
                .map(|t| book_checks::number_texts(Some(&json::parse_strict(t).expect("JSON"))))
                .collect();
            out.push(book_checks::number_texts(None));
            json!(out)
        }
        "toolWords" => json!({
            "actions": reader_guide_tool::ACTIONS,
            "writes": reader_guide_tool::WRITES,
            "refusal": reader_guide_tool::numbers_refusal(&["5%", "1 in 4", "5%"].map(ToString::to_string)),
        }),
        "pages" => pages(input),
        "slices" => {
            let book = book_of(text(input, "book"));
            let short = |t: &str| json!([kotlin::length(t), hex_text(t)]);
            let one = |at: i32| {
                json!([
                    short(&guide_pages::names_json(&book, at)),
                    short(&guide_pages::home_json(&book.home, at).expect("a finite home")),
                    short(&guide_pages::style_json(&book, at)),
                ])
            };
            Value::Array(froms(input).into_iter().map(one).collect())
        }
        "outlineOf" => json!(guide_pages::outline(&book_of(text(input, "book"))).expect("a finite book")),
        "fresh" => fresh(input),
        "places" => {
            let book = book_of(text(input, "book"));
            let ids = field(input, "ids").as_array().expect("lists");
            json!(ids.iter().map(|i| book_freshness::chapters(&book, &words(i))).collect::<Vec<_>>())
        }
        "typed" => {
            let blocks = blocks_of(&list(input, "blocks"));
            json!(
                blocks.0.iter().map(|b| book_freshness::typed_numbers(b).expect("a finite block")).collect::<Vec<_>>()
            )
        }
        "briefs" => {
            let books: Vec<GuideBook> = list(input, "books").iter().map(|b| book_of(b)).collect();
            let of =
                |t: TuneIntensity| [None, Some(&books[0]), Some(&books[1])].map(|b| write_brief::of("Made-up", t, b));
            json!(TuneIntensity::ENTRIES.into_iter().flat_map(of).collect::<Vec<_>>())
        }
        "upgrade" => {
            let book = book_of(text(input, "book"));
            let one = |t: &String| thrown(book_upgrade::plan(&book, &[t]).map(|p| said(&book_upgrade::words(&p))));
            Value::Array(list(input, "titles").iter().map(one).collect())
        }
        "titles" => Value::Array(book_upgrade::TEXTBOOK_TITLES.iter().map(|t| said(t)).collect()),
        "told" => told(input),
        other => panic!("no op {other:?}"),
    }
}
