//! The library of written effects as a search reads it (`effects/Effects.kt`'s `readAll`, `readOne` and `trust`,
//! `goldfishKit`): `<data>/effects/`, each card's compiled script, what a person accepted of its warnings, and the marks of the
//! cards played by hand. It is read whole, on the thread that searches, and nothing here writes.
//!
//! Compiling a script is Ai World's, which is not here yet (R7.6): a card whose source has changed since it was compiled is
//! read as one that does not compile, so nothing plays by an effect it no longer has.

use std::rc::Rc;

use neue_core::backup::paths::{compiled_of, review_of, source_of};
use neue_core::duel::effects::fx_check;
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_library::{self, FOLDER, FxEntry, FxReview, PLAYED};
use neue_core::duel::effects::fx_trust::{FxPlayed, FxTrust};
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

const NOT_COMPILED: &str = "Its source has changed since it was compiled, which this version does not do yet.";

fn text(root: &DataRoot, name: &str) -> Option<String> {
    String::from_utf8(root.read(&format!("{FOLDER}/{name}")).ok()?).ok()
}

/// The cards the files of the folder are for, as many as a library holds.
pub fn listed(names: &[String]) -> Vec<i32> {
    let mut cards = Vec::new();
    for name in names {
        let card = source_of(name).or_else(|| compiled_of(name)).or_else(|| review_of(name));
        cards.extend(card.filter(|card| !cards.contains(card)));
    }
    fx_library::capped(&cards).0
}

/// `readOne`: a card as the library holds it, checked against the pool.
pub fn entry(
    root: &DataRoot,
    names: &[String],
    card: i32,
    pool: &CardIndex,
    canonical: &dyn Fn(i32) -> i32,
) -> FxEntry {
    let there = |name: String| if names.contains(&name) { text(root, &name) } else { None };
    let mut entry = FxEntry::new(card);
    entry.source_hash = there(fx_library::js(card)).map(|source| FxCodec::short(&source));
    let compiled = fx_library::json(card);
    entry.compiled = names.contains(&compiled).then(|| match text(root, &compiled) {
        Some(text) => FxCodec::read(&text),
        None => FxRead::Bad("Unreadable".to_string()),
    });
    if fx_library::needs_compile(entry.source_hash.as_deref(), entry.compiled.as_ref()) {
        entry.compile_error = Some(NOT_COMPILED.to_string());
    }
    entry.review = there(fx_library::review(card)).and_then(|text| FxReview::decode(Some(&text)));
    let find = |code: i32| pool.by_id(CardId(code));
    entry.report = entry.script().map(|script| {
        let name = |code: i32| find(code).map(|c| c.name.clone());
        fx_check::full(script, find(card), canonical, Some(card), Some(FxCodec::encode(script).len()), &name)
    });
    entry
}

/// `Effects.trust()`: what a search may play by, any printing of a card read as the card.
pub fn trust(root: Option<&DataRoot>, pool: &Rc<CardIndex>) -> FxTrust {
    let index = pool.clone();
    let canonical = move |code: i32| index.by_id(CardId(code)).map_or(code, |c| c.id.0);
    let names = root.and_then(|root| root.list(FOLDER).ok()).unwrap_or_default();
    let kept = listed(&names);
    let entries = root.map(|root| kept.iter().map(|c| (*c, entry(root, &names, *c, pool, &canonical))).collect());
    let played = root.and_then(|root| text(root, PLAYED));
    FxTrust::new(entries.unwrap_or_default(), FxPlayed::decode(played.as_deref()), Rc::new(canonical))
}

/// `goldfishKit()`: the library over a pool of cards, for one search.
pub fn kit(root: Option<&DataRoot>, cards: Vec<Card>) -> (GoldfishKit, Rc<CardIndex>) {
    let pool = Rc::new(CardIndex::build(cards));
    (GoldfishKit::over(trust(root, &pool), pool.cards()), pool)
}
