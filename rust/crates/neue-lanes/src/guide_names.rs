//! R6.2's `guide-names` lane, in the shapes `ParityGuideNames.kt` wrote Kotlin's answers: a guide's own vocabulary found
//! in its words.

use neue_core::ai::report::book::guide_book::guide_name_key;
use neue_core::ai::report::book::guide_card_index::{self, GuideCardIndex, GuideCardMatch, Zones};
use neue_core::kotlinx::Failure;
use serde_json::{Value, json};

use crate::guide::{field, int, list, list_or_null, text, thrown, words};
use crate::guide_writer::book_of;

fn answers(index: GuideCardIndex, texts: &[String], asked: &[String]) -> Result<Value, Failure> {
    let mentions: Vec<Value> = index
        .mentions()?
        .iter()
        .map(|m| json!([m.card_id, m.chapter_id, m.section_id, m.block_id, m.name, m.excerpt]))
        .collect();
    // The ids and the first texts of the index, the rest of the texts of the names it hands to a page that keeps them.
    let ids: Vec<Option<i32>> = asked.iter().map(|n| index.id(n)).collect();
    let archetypes: Vec<Value> = index.archetypes().iter().map(|(k, v)| json!([k, v])).collect();
    let shown = |m: Vec<GuideCardMatch>| -> Vec<Value> {
        m.iter().map(|m| json!([m.card_id, m.start, m.end, m.name])).collect()
    };
    let (first, rest) = texts.split_at(texts.len() / 2);
    let mut matches: Vec<Vec<Value>> = first.iter().map(|t| shown(index.matches(t))).collect();
    let names = index.into_names();
    matches.extend(rest.iter().map(|t| shown(names.matches(t))));
    Ok(json!({
        "archetypes": archetypes,
        "ids": ids,
        "matches": matches,
        "mentions": mentions,
    }))
}

pub fn guide_names(input: &Value) -> Value {
    let book = book_of(text(input, "book"));
    let cards = field(input, "cards");
    let resolve = |name: &str| cards.get(guide_name_key(name)).map(int);
    let zones: Vec<Option<Vec<String>>> = field(input, "zones")
        .as_array()
        .map(|z| z.iter().map(|cards| cards.is_array().then(|| words(cards))).collect())
        .unwrap_or_default();
    let index = if let Some(others) = list_or_null(input, "others") {
        guide_card_index::build(&book, &others, &resolve)
    } else {
        let shown = Zones { main: zones[0].as_deref(), extra: zones[1].as_deref(), side: zones[2].as_deref() };
        guide_card_index::build_shown(&book, shown, &resolve)
    };
    thrown(index.and_then(|i| answers(i, &list(input, "texts"), &list(input, "asked"))))
}
