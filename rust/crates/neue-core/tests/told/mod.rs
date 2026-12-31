//! The made-up guide with every kind of block, and what of its words a form of it leaves unsaid. The reader's own test asks it too
//! (`neue-pages/tests/guide_forms.rs`).

use neue_core::ai::report::book::ink;
use neue_core::json::{self, Element};

pub const BOOK: &str = include_str!("../../../../../fixtures/guide-forms/book.json");
/// What no form says: a block of a later app's, and a chapter not written yet.
const UNSAID: [&str; 3] = ["A kind this version does not know.", "Not written yet", "What comes next."];

/// What a reader is to find of the book: its words as they are written, no marks of a name's or of Medium's, and no codes.
fn phrases(of: &Element, out: &mut Vec<String>) {
    const CODES: [&str; 33] = [
        "roles",
        "id",
        "type",
        "ref",
        "kind",
        "compute",
        "of",
        "for",
        "url",
        "template",
        "role",
        "other",
        "unit",
        "card",
        "cards",
        "representativeCard",
        "cardAliases",
        "archetypes",
        "math",
        "equation",
        "part",
        "links",
        "captions",
        "stoppedBy",
        "endBoard",
        "endSet",
        "monsters",
        "backrow",
        "up",
        "down",
        "lit",
        "overview",
        "comparison",
    ];
    match of {
        Element::Object(o) => o.entries().filter(|(k, _)| !CODES.contains(k)).for_each(|(_, v)| phrases(v, out)),
        Element::Array(all) => all.iter().for_each(|v| phrases(v, out)),
        other => {
            let Some(text) = other.content().filter(|t| t.chars().any(char::is_alphabetic)) else { return };
            let plain = text.replace("**", "");
            // A reference is said as what it is of, and a note as its number.
            for part in plain.split("[[#").flat_map(|p| p.split("[[^")) {
                let said = part.split_once("]]").filter(|(code, _)| !code.contains(' ')).map_or(part, |(_, rest)| rest);
                out.push(said.replace("[[", "").replace("]]", ""));
            }
        }
    }
}

fn close(text: &str) -> String {
    text.chars().filter(|c| !neue_core::kotlin::is_whitespace_char(*c)).collect()
}

/// Every phrase of the book that `said` has not.
pub fn unsaid(said: &str) -> Vec<String> {
    let mut all = Vec::new();
    phrases(&json::parse(BOOK).expect("json"), &mut all);
    assert!(all.len() > 250, "{}", all.len());
    let said = close(&ink::normal(said));
    all.retain(|p| !UNSAID.contains(&p.as_str()) && !said.contains(&close(&ink::normal(p))));
    all
}
