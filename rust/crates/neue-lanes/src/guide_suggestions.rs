//! R6.2's `guide-suggestions` lane, in the shapes `ParityGuideSuggestions.kt` wrote Kotlin's answers: Editor Suggestions
//! kept, made by the person's controls, answered through the writer's tool, merged by sync, and the one-line rule.

use neue_core::ai::report::book::book_suggestions::{
    self, BookSuggestions, Signed, Target, change,
    editor::{self, Asked},
    writer::{self, Given},
};
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::report::book::suggestions_tool;
use neue_core::ai::web::one_line;
use neue_core::json::{self, Element};
use neue_core::kotlinx::{Config, Failure, Typed};
use neue_core::sync::sync_merges;
use serde_json::{Value, json};

use crate::guide::{field, int, list, object_of, text, text_or_null, thrown, words};
use crate::guide_writer::book_of;

fn long(v: &Value) -> i64 {
    v.as_i64().expect("a whole number")
}

fn typed<T: Typed>(v: &Value) -> T {
    T::read(&json::parse_strict(&v.to_string()).expect("JSON"), &Config::DEFAULT).expect("what a case says")
}

/// The document as Kotlin's own serializer writes it, what did not read left out as it leaves it.
fn compact(s: &BookSuggestions) -> Result<Value, Failure> {
    let list = |all: Vec<Result<Element, Failure>>| -> Result<String, Failure> {
        let all = all.into_iter().collect::<Result<Vec<_>, _>>()?;
        json::write(&Element::Array(all)).map_err(|e| Failure::new(e.to_string()))
    };
    let mut parts = Vec::new();
    if s.version != 1 {
        parts.push(format!("\"version\":{}", s.version));
    }
    if !s.passes.is_empty() {
        let passes = list(s.passes.iter().map(|p| p.write(&Config::DEFAULT)).collect())?;
        parts.push(format!("\"passes\":{passes}"));
    }
    if !s.items.is_empty() {
        let items = list(s.items.iter().map(|i| i.write(&Config::DEFAULT)).collect())?;
        parts.push(format!("\"items\":{items}"));
    }
    Ok(json!(format!("{{{}}}", parts.join(","))))
}

fn held(input: &Value) -> Value {
    let s = book_suggestions::read(text_or_null(input, "text"));
    let book = book_of(text(input, "book"));
    let ids = |all: Vec<&book_suggestions::Suggestion>| all.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
    let passes: Vec<Value> = s
        .passes
        .iter()
        .map(|p| {
            let id = &p.id;
            json!([id, p.touched(), ids(s.open(id)), ids(s.cleared_in(id)), ids(s.in_pass(id)), s.finished(id)])
        })
        .collect();
    let named = [None, Some(" "), Some("p1"), Some(" FIRST READ "), Some("a"), Some("A"), Some("b"), Some("nobody")];
    let items: Vec<Value> = s
        .items
        .iter()
        .map(|i| {
            let signed = |c: &book_suggestions::Comment| c.signed().map_or("-".to_string(), |s| s.words());
            json!([
                i.target.id(),
                i.target.level(),
                i.answer().map(|c| &c.text),
                i.declined(),
                i.new_for_writer().iter().map(|c| &c.text).collect::<Vec<_>>(),
                i.last().map(|c| &c.text),
                i.thread.iter().map(signed).collect::<Vec<_>>()
            ])
        })
        .collect();
    let written = book_suggestions::write(&s).expect("a finite document");
    json!({
        "version": s.version,
        "whole": s.whole(),
        "unread": s.unread.len(),
        "latest": s.latest().map(|p| &p.id),
        "orphans": ids(s.orphans(&book)),
        "passes": passes,
        "named": named.iter().map(|n| s.pass_named(*n).map(|p| &p.id)).collect::<Vec<_>>(),
        "items": items,
        "written": written,
        "again": book_suggestions::read(Some(&written)) == s,
    })
}

// ---- the steps ---------------------------------------------------------------------------------------------------------

fn suggest(s: &BookSuggestions, book: &GuideBook, x: &Value, at: i64) -> Result<BookSuggestions, Failure> {
    let f = |key: &str| x.get(key).and_then(Value::as_str).unwrap_or_default();
    let asked = Asked {
        id: f("id"),
        pass: f("pass"),
        kind: f("kind"),
        target: x.get("target").map(typed::<Target>).unwrap_or_default(),
        text: f("text"),
        title: f("title"),
        was: f("was"),
        order: x.get("order").map(words).unwrap_or_default(),
        at,
    };
    editor::suggest(s, book, &asked)
}

/// A step's document after it, and what the writer is told.
fn step(s: &BookSuggestions, book: &GuideBook, a: &Value) -> Result<(BookSuggestions, Value), Failure> {
    let t = |i: usize| a[i].as_str().expect("text");
    let told = |told: writer::Told| match told {
        Ok(next) => (next, Value::Null),
        Err(why) => (s.clone(), json!(why)),
    };
    let next = match t(0) {
        "pass" => editor::new_pass(s, t(1), t(2), long(&a[3])),
        "rename" => editor::rename(s, t(1), t(2), long(&a[3])),
        "save" => editor::save(s, t(1), long(&a[2])),
        "done" => editor::mark_done(s, t(1), a[2] == json!(true), long(&a[3])),
        "suggest" => suggest(s, book, &a[1], long(&a[2]))?,
        "edit" => {
            let order = a[4].is_array().then(|| words(&a[4]));
            editor::edit(s, t(1), a[2].as_str(), a[3].as_str(), order.as_deref(), long(&a[5]))
        }
        "remove" => editor::remove(s, t(1)),
        "comment" => editor::comment(s, t(1), t(2), long(&a[3])),
        "reopen" => editor::reopen(s, book, t(1), t(2), long(&a[3]))?,
        "withdraw" => editor::withdraw(s, t(1), t(2), long(&a[3])),
        "answer" => {
            let given = Given { id: t(1), kind: t(2), why: t(3), changed: t(4) };
            return writer::answer(s, book, given, &typed(&a[5])).map(told);
        }
        "say" => return Ok(told(writer::comment(s, t(1), t(2), &typed(&a[3])))),
        other => panic!("no such step: {other}"),
    };
    Ok((next, Value::Null))
}

fn steps(input: &Value) -> Value {
    let books: Vec<GuideBook> = list(input, "books").iter().map(|b| book_of(b)).collect();
    let (mut book, mut s) = (&books[0], BookSuggestions::default());
    let mut out = Vec::new();
    for a in field(input, "steps").as_array().expect("steps") {
        match a[0].as_str() {
            Some("book") => book = &books[usize::try_from(long(&a[1])).expect("a book")],
            Some("read") => s = book_suggestions::read(a[1].as_str()),
            _ => out.push(thrown(step(&s, book, a).and_then(|(next, said)| {
                let shown = if next == s { json!("same") } else { compact(&next)? };
                s = next;
                Ok(json!([shown, said]))
            }))),
        }
    }
    Value::Array(out)
}

fn parts(input: &Value) -> Value {
    let book = book_of(text(input, "book"));
    let part = |t: &String| -> Result<Value, Failure> {
        let target: Target = typed(&serde_json::from_str(t).expect("a target"));
        let mut row = book_suggestions::KINDS
            .iter()
            .map(|kind| change::basis(&book, kind, &target).map(|b| json!(b)))
            .collect::<Result<Vec<_>, _>>()?;
        row.push(json!(change::order(&book, &target)));
        row.push(json!(change::title(&book, &target)));
        row.push(json!(change::content(&book, &target)?));
        row.push(json!(change::present(&book, &target)?));
        Ok(Value::Array(row))
    };
    Value::Array(list(input, "targets").iter().map(|t| part(t).expect("a finite book")).collect())
}

fn tool(input: &Value) -> Value {
    let doc = book_suggestions::read(Some(text(input, "doc")));
    let book = book_of(text(input, "book"));
    let signed: Signed = typed(&serde_json::from_str(text(input, "signed")).expect("a signature"));
    let call = |i: &String| -> Result<Value, Failure> {
        let told = suggestions_tool::run(&doc, &book, &object_of(i), &signed)?;
        let after = if told.doc == doc { Value::Null } else { compact(&told.doc)? };
        let theirs = suggestions_tool::person_lines(&told.message);
        Ok(json!([told.message, told.ok, told.changed, after, theirs]))
    };
    Value::Array(list(input, "inputs").iter().map(|i| call(i).expect("a finite book")).collect())
}

fn merge(input: &Value) -> Value {
    let bytes = |key: &str| text_or_null(input, key).map(str::as_bytes);
    let (mine, theirs) = (bytes("mine").expect("mine"), bytes("theirs").expect("theirs"));
    let merged = sync_merges::suggestions(bytes("base"), mine, theirs).expect("a finite document");
    json!(merged.map(|b| String::from_utf8(b).expect("text")))
}

// ---- one line ------------------------------------------------------------------------------------------------------------

/// What each unit between two letters comes to, as runs; the surrogates, which text here cannot hold alone, are passed by.
fn units(punctuation: bool) -> String {
    let class = |code: u32| {
        let Some(c) = char::from_u32(code) else { return '-' };
        match one_line::of(&format!("a{c}b"), one_line::MAX, punctuation).as_str() {
            "ab" => 'd',
            "a b" => 's',
            kept if kept == format!("a{c}b") => 'k',
            _ => '?',
        }
    };
    let (mut last, mut out) = (class(0), format!("{}0", class(0)));
    for code in 1..0x1_0000 {
        let c = class(code);
        if c != last {
            out.push_str(&format!(" {c}{code:x}"));
            last = c;
        }
    }
    out
}

fn lines(input: &Value) -> Value {
    let maxes: Vec<usize> = field(input, "maxes")
        .as_array()
        .expect("sizes")
        .iter()
        .map(|m| usize::try_from(int(m)).expect("a size"))
        .collect();
    let texts = list(input, "texts");
    let each = texts.iter().flat_map(|t| maxes.iter().map(move |m| three(t, *m)));
    Value::Array(each.collect())
}

fn three(t: &str, max: usize) -> Value {
    json!([one_line::of(t, max, false), one_line::flat(t, max), one_line::quoted(t, max)])
}

pub fn guide_suggestions(input: &Value) -> Value {
    match text(input, "op") {
        "read" => held(input),
        "steps" => steps(input),
        "parts" => parts(input),
        "tool" => tool(input),
        "merge" => merge(input),
        "units" => json!(units(field(input, "punctuation") == &json!(true))),
        "lines" => lines(input),
        "usual" => three(text(input, "text"), one_line::MAX),
        "actions" => json!(suggestions_tool::ACTIONS),
        "paths" => json!(list(input, "ids").iter().map(|id| book_suggestions::path(id)).collect::<Vec<_>>()),
        other => panic!("no such question: {other}"),
    }
}
