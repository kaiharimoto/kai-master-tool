//! R6.2's `guide-review` lane, in the shapes `ParityGuideReview.kt` wrote Kotlin's answers: the person's marks and private
//! decisions beside a guide, the review those are of, and the queue a writer is shown.

use crate::sums::hex_text;
use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::book_writer::Context;
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::report::book::guide_review::{self, Against, ReviewItem};
use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
use neue_core::ai::report::book::review_record::ReviewRecord;
use neue_core::json;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use serde_json::{Map, Value, json};

use crate::guide::{field, int, list, object_of, text, text_or_null, thrown};
use crate::guide_writer::book_of;

/// When it is, where Kotlin reads the clock: the cases' dates are long past or long to come.
const NOW: i64 = 1_760_000_000_000;

fn long(v: &Value) -> i64 {
    v.as_i64().expect("a whole number")
}

fn written(n: &BookNotes) -> Value {
    thrown(book_notes::write(n).map(|t| json!(t)))
}

fn held(input: &Value) -> Value {
    let n = book_notes::read(text_or_null(input, "text"));
    let book = book_of(text(input, "book"));
    let graded: Vec<Option<bool>> = n.marks.iter().flat_map(|m| (0..3).map(|hand| m.mark.graded(hand))).collect();
    json!({
        "version": n.version,
        "marks": n.marks.iter().map(|m| &m.mark.block).collect::<Vec<_>>(),
        "unread": n.unread.len(),
        "readable": n.review_storage_readable(),
        "reviews": n.reviews.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        "unreadReviews": n.unread_reviews.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        "scope": n.review_scope,
        "written": written(&n),
        "again": thrown(book_notes::write(&n).map(|t| json!(book_notes::read(Some(&t)) == n))),
        "words": book_notes::words(&n, &book, None),
        "chapter": book_notes::words(&n, &book, Some("c2")),
        "orphans": n.orphans(&book).iter().map(|m| &m.block).collect::<Vec<_>>(),
        "onExport": n.on_export(&book),
        "onExportAsked": written(&n.clone().for_export(true)),
        "onExportUnasked": n.clone().for_export(false) == BookNotes::default(),
        "graded": graded,
    })
}

fn record(v: &Value) -> ReviewRecord {
    let element = json::parse_strict(&v.to_string()).expect("JSON");
    ReviewRecord::read(&element, &Config::DEFAULT).expect("a decision")
}

fn keep(records: &mut Vec<(String, ReviewRecord)>, key: &str, record: ReviewRecord) {
    match records.iter_mut().find(|(k, _)| k == key) {
        Some((_, held)) => *held = record,
        None => records.push((key.to_string(), record)),
    }
}

fn scoped(mut n: BookNotes, scope: &str) -> BookNotes {
    n.review_scope = scope.to_string();
    n
}

fn step(n: &BookNotes, s: &Value) -> BookNotes {
    let at = |i: usize| &s[i];
    let words = |i: usize| s[i].as_str().expect("text");
    let block = words(1);
    match words(0) {
        "highlight" => n.highlight(block, at(2) == &json!(true), long(at(3))),
        "note" => n.note(block, words(2), long(at(3))),
        "tick" => n.tick(block, int(at(2)), at(3) == &json!(true), long(at(4))),
        "grade" => n.grade(block, int(at(2)), at(3).as_bool(), long(at(4))),
        "remove" => n.remove(block),
        "scope" => scoped(n.clone(), block),
        _ => {
            let mut next = n.clone();
            keep(&mut next.reviews, block, record(at(2)));
            next
        }
    }
}

fn steps(input: &Value) -> Value {
    let mut n = book_notes::read(text_or_null(input, "text"));
    let each = field(input, "steps").as_array().expect("steps").iter().map(|s| {
        n = step(&n, s);
        written(&n)
    });
    Value::Array(each.collect())
}

/// A deck by its three zones, or none.
fn deck_of(against: &Value) -> Option<Deck> {
    let zones = field(against, "deck").as_array()?;
    let zone =
        |i: usize| -> Vec<CardId> { zones[i].as_array().expect("a zone").iter().map(|v| CardId(int(v))).collect() };
    Some(Deck { main: zone(0), extra: zone(1), side: zone(2) })
}

fn scan(book: &GuideBook, n: &BookNotes, print: &str, deck: Option<&Deck>, teaching: Option<&str>) -> Vec<ReviewItem> {
    let against = Against { deck_print: print, deck, teaching_hash: teaching, now: NOW };
    guide_review::scan(book, n, against).expect("a finite book")
}

/// The decisions a case makes, each at the revision its passage has now unless it names its own.
fn decided(input: &Value, scan: impl Fn(&BookNotes) -> Vec<ReviewItem>) -> BookNotes {
    let mut n = scoped(BookNotes::default(), text(input, "scope"));
    let items = scan(&n);
    for d in field(input, "decisions").as_array().expect("decisions") {
        let key = d[0].as_str().expect("a key");
        let mut r = record(&d[1]);
        if r.revision == "@" {
            r.revision = items.iter().rev().find(|i| i.key == key).map(|i| i.revision.clone()).unwrap_or_default();
        }
        keep(&mut n.reviews, key, r);
    }
    n
}

fn row(i: &ReviewItem) -> Value {
    json!([
        i.key,
        i.location,
        i.text,
        i.signals.join("|"),
        i.status.serial_name(),
        i.revision,
        i.chapter_id,
        i.section_id,
        i.blocker,
        i.block_id,
        i.stale,
        i.complete,
        i.needs_second,
        i.release
    ])
}

fn scanned(input: &Value) -> Value {
    let book = book_of(text(input, "book"));
    let against = field(input, "against");
    let deck = deck_of(against);
    let print = text_or_null(against, "print").unwrap_or(&book.deck_print);
    let find = |n: &BookNotes| scan(&book, n, print, deck.as_ref(), text_or_null(against, "teaching"));
    let n = decided(input, find);
    let items = find(&n);
    let problems: Vec<Option<String>> =
        items.iter().filter_map(|i| n.review(&i.key).map(|r| guide_review::problem(i, r, NOW))).collect();
    json!({
        "items": items.iter().map(row).collect::<Vec<_>>(),
        "problems": problems,
        "csv": guide_review::csv(&items, &n),
    })
}

fn triaged(file: &str, original: &str, items: &[ReviewItem], n: &BookNotes) -> Value {
    match guide_review::triage(file, original, items, n, 41) {
        Ok(found) => found
            .iter()
            .map(|(k, r)| (k.clone(), json!(kotlinx::encode(r, &Config::DEFAULT).expect("a decision"))))
            .collect::<Map<_, _>>()
            .into(),
        // What a decoder says of a file that is no JSON is its own.
        Err(_) if unreadable(file) => json!("not json"),
        Err(why) => json!({ "refused": why }),
    }
}

fn unreadable(file: &str) -> bool {
    kotlin::length(file) <= 500_000 && json::parse_strict(kotlin::trim(file).trim_start_matches('\u{feff}')).is_err()
}

fn triage(input: &Value) -> Value {
    let original = text(input, "book");
    let book = book_of(original);
    let n = book_notes::read(Some(text(input, "notes")));
    let items = scan(&book, &n, &book.deck_print, None, None);
    let sha = hex_text(original);
    let mut out: Vec<Value> =
        list(input, "inputs").iter().map(|i| triaged(&i.replace("@sha", &sha), original, &items, &n)).collect();
    out.push(triaged(&" ".repeat(500_001), original, &items, &n));
    Value::Array(out)
}

fn queue(input: &Value) -> Value {
    let book = book_of(text(input, "book"));
    let against = field(input, "against");
    let deck = deck_of(against);
    let print = text(against, "print");
    let teaching = text_or_null(against, "teaching");
    // As the tool scans: a blank print is the book's own.
    let own = if kotlin::is_blank(print) { &book.deck_print } else { print };
    let n = decided(input, |n| scan(&book, n, own, deck.as_ref(), teaching));
    let ctx = Context {
        known: &|_| None,
        deck: None,
        now: NOW,
        deck_print: print,
        notes_hash: teaching.unwrap_or_default(),
        extra: None,
        stats: &|_| None,
        app_version: "",
        review_deck: deck.as_ref(),
        sided: None,
        ruled: None,
    };
    let ask = |i: &str, notes: Option<&BookNotes>| {
        let proofs = Proofs { review_notes: notes, ..Proofs::default() };
        let r = reader_guide_tool::run(&book, &object_of(i), &ctx, &proofs).expect("an answer");
        assert!(r.book.same(&book), "a queue read changed the book");
        json!([r.message, r.ok])
    };
    let all = r#"{"action":"review_queue"}"#;
    let mut out: Vec<Value> = list(input, "inputs").iter().map(|i| ask(i, Some(&n))).collect();
    out.push(ask(all, None));
    out.push(ask(all, Some(&book_notes::read(Some(r#"{"reviews":[]}"#)))));
    Value::Array(out)
}

pub fn guide_review(input: &Value) -> Value {
    match text(input, "op") {
        "notes" => held(input),
        "steps" => steps(input),
        "paths" => json!(list(input, "ids").iter().map(|id| book_notes::path(id)).collect::<Vec<_>>()),
        "scan" => scanned(input),
        "triage" => triage(input),
        "queue" => queue(input),
        other => panic!("no such question: {other}"),
    }
}
