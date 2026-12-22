//! R6.2's `guide-names` lane, in the shapes `ParityGuideNames.kt` wrote Kotlin's answers: a guide's own vocabulary found
//! in its words.

use neue_core::ai::report::book::guide_book::guide_name_key;
use neue_core::ai::report::book::guide_card_index::{self, GuideCardIndex, Zones};
use neue_core::kotlinx::Failure;
use serde_json::{Value, json};

use crate::guide::{field, int, list, list_or_null, text, thrown, words};
use crate::guide_writer::book_of;

fn answers(index: &GuideCardIndex, texts: &[String], asked: &[String]) -> Result<Value, Failure> {
    let matches = |t: &String| -> Vec<Value> {
        index.matches(t).iter().map(|m| json!([m.card_id, m.start, m.end, m.name])).collect()
    };
    let mentions: Vec<Value> = index
        .mentions()?
        .iter()
        .map(|m| json!([m.card_id, m.chapter_id, m.section_id, m.block_id, m.name, m.excerpt]))
        .collect();
    Ok(json!({
        "archetypes": index.archetypes().iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "ids": asked.iter().map(|n| index.id(n)).collect::<Vec<_>>(),
        "matches": texts.iter().map(matches).collect::<Vec<_>>(),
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
    thrown(index.and_then(|i| answers(&i, &list(input, "texts"), &list(input, "asked"))))
}
