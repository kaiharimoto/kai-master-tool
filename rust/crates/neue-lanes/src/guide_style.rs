//! R6.2's `guide-style` lane, in the shapes `ParityGuideStyle.kt` wrote Kotlin's answers: how prose measures, the
//! author's private style, the glossary, the formula language, references and the prose pass.

use neue_core::ai::report::book::book_math::{self, Node};
use neue_core::ai::report::book::book_refs::{self, BookRefs};
use neue_core::ai::report::book::guide_book::{self, Block, Chapter, GuideBook, Term};
use neue_core::ai::report::book::{book_glossary, book_prose, book_style};
use neue_core::ai::style::writing_style;
use neue_core::kotlinx;
use neue_parity::double_bits;
use serde_json::{Map, Value, json};

use crate::guide::{field, int, list, said, text, thrown, words};

fn measure(input: &Value) -> Value {
    let prose = list(input, "prose");
    json!({
        "measures": book_style::measure(&prose).iter().map(|(n, v)| json!([n, double_bits(*v)])).collect::<Vec<_>>(),
        "stock": writing_style::measure(&prose).stock,
        "report": book_style::report(&prose, &list(input, "after")),
    })
}

fn private_style(input: &Value) -> Value {
    let mut book = GuideBook::new("T");
    book.writing_style = text(input, "style").to_string();
    let rooms = field(input, "rooms").as_array().expect("rooms");
    json!({
        "whole": book_style::preference(&book),
        "prose": said(&book_style::for_prose(&book)),
        "tool": rooms.iter().map(|r| book_style::tool_preference(&book, int(r))).collect::<Vec<_>>(),
    })
}

fn node(n: &Node) -> Value {
    let named = |name: &str, parts: &[&Node]| json!({ name: parts.iter().map(|p| node(p)).collect::<Vec<_>>() });
    match n {
        Node::Words(text) => json!(text),
        Node::Row(items) => named("row", &items.iter().collect::<Vec<_>>()),
        Node::Frac(a, b) => named("frac", &[a, b]),
        Node::Binom(a, b) => named("binom", &[a, b]),
        Node::Sum(a, b, c) => named("sum", &[a, b, c]),
        Node::Sub(a, b) => named("sub", &[a, b]),
    }
}

fn math(t: &str) -> Value {
    let mut out = Map::new();
    out.insert("check".to_string(), json!(book_math::check(t)));
    out.insert("plain".to_string(), json!(book_math::plain(t)));
    out.insert("symbols".to_string(), json!(book_math::symbols(t)));
    match book_math::parse(t) {
        Ok(tree) => out.insert("tree".to_string(), node(&tree)),
        Err(fault) => out.insert("at".to_string(), json!(fault.at)),
    };
    Value::Object(out)
}

fn refs(input: &Value) -> Value {
    let book = guide_book::read(Some(text(input, "book"))).expect("a book");
    let named = field(input, "named").as_bool().expect("a flag");
    let blocks: Vec<&Block> = book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0).collect();
    thrown(BookRefs::new(&book, named).map(|r| {
        let link = |l: &String| thrown(r.link(l).map(|to| to.map_or(Value::Null, |(a, b)| json!([a, b]))));
        let texts: Vec<String> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Text(t) => Some(r.text(t)),
                _ => None,
            })
            .collect();
        json!({
            "labels": r.labels,
            "captions": r.captions,
            "equations": r.equations,
            "notes": r.notes,
            "anchors": r.anchors,
            "terms": r.terms.iter().map(|t| &t.term).collect::<Vec<_>>(),
            "glossary": r.has_glossary(),
            "resolved": list(input, "words").iter().map(|w| r.resolve(w)).collect::<Vec<_>>(),
            "links": list(input, "links").iter().map(link).collect::<Vec<_>>(),
            "texts": texts,
            "tables": blocks.iter().map(|b| book_refs::is_table(b)).collect::<Vec<_>>(),
        })
    }))
}

fn pass(input: &Value) -> Value {
    let chapter = |key: &str| kotlinx::decode::<Chapter>(text(input, key), &guide_book::JSON).expect("a chapter");
    let (was, now) = (chapter("before"), chapter("after"));
    json!({
        "check": book_prose::check(&was, &now).expect("a finite chapter"),
        "back": book_prose::check(&now, &was).expect("a finite chapter"),
        "kept": kotlinx::encode(&book_prose::kept(&was, &now), &guide_book::JSON).expect("a finite chapter"),
        "paragraphs": book_prose::paragraphs(&now).expect("a finite chapter"),
    })
}

/// `guide-style`: the words of the guide.
pub fn guide_style(input: &Value) -> Value {
    let each = |f: &dyn Fn(&str) -> Value| Value::Array(list(input, "texts").iter().map(|t| f(t)).collect());
    match text(input, "op") {
        "measure" => measure(input),
        "lists" => json!({
            "stock": writing_style::STOCK,
            "summing": writing_style::SUMMING,
            "filler": writing_style::FILLER,
            "full": said(&writing_style::full()),
            "version": writing_style::VERSION,
        }),
        "private" => private_style(input),
        "glossary" => json!(
            book_glossary::TERMS
                .iter()
                .map(|t| json!({
                    "id": t.id,
                    "kind": format!("{:?}", t.kind).to_uppercase(),
                    "names": t.names,
                    "definition": t.definition,
                }))
                .collect::<Vec<_>>()
        ),
        "find" => each(&|t| json!(book_glossary::find(t).map(|t| t.id))),
        "marked" => each(&|t| json!(book_glossary::marked(t))),
        "math" => each(&math),
        "refs" => refs(input),
        "superscripts" => {
            let numbers = field(input, "numbers").as_array().expect("numbers");
            json!(numbers.iter().map(|n| book_refs::superscript(int(n))).collect::<Vec<_>>())
        }
        "termNames" => json!(book_refs::names(&Term {
            term: text(input, "term").to_string(),
            definition: "d".to_string(),
            also: list(input, "also"),
            id: String::new(),
        })),
        "prose" => Value::Array(
            field(input, "pairs")
                .as_array()
                .expect("pairs")
                .iter()
                .map(words)
                .map(|p| {
                    json!({
                        "why": book_prose::prose("here", &p[0], &p[1]),
                        "numbers": book_prose::numbers(&p[0]),
                        "names": book_prose::names(&p[0]),
                        "quotes": book_prose::quotes(&p[0]),
                    })
                })
                .collect(),
        ),
        "pass" => pass(input),
        "proseFields" => json!(book_prose::PROSE),
        other => panic!("no op {other:?}"),
    }
}
