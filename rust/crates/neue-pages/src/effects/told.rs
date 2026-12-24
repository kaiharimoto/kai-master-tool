//! What the library says of itself (`Effects.outcome` and `describe`): a card's outcome in words, for its writer and `fx_check`,
//! and the library, a card or a deck as `fx_state` tells them.

use std::fmt::Write as _;

use neue_core::duel::effects::fx_library::{self, FxEntry, FxStatus, MOST_SCRIPTS};
use neue_core::duel::effects::fx_words;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;

use super::Shelf;

fn many(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn name(pool: &CardIndex, code: i32) -> String {
    pool.by_id(CardId(code)).map_or_else(|| code.to_string(), |c| c.name.clone())
}

/// A card's script in words, a line an effect, as they are listed.
pub(crate) fn listed(words: &[fx_words::Line]) -> String {
    words.iter().fold(String::new(), |out, line| out + &format!("\n- {} \u{2014} {}", line.head, line.text))
}

/// `outcome(e, index)`: what compiling a card came to.
pub(crate) fn outcome(e: &FxEntry, pool: &CardIndex) -> String {
    let own = e.script().map(|s| s.name.clone()).filter(|n| !kotlin::is_blank(n));
    let (name, card) = (own.unwrap_or_else(|| name(pool, e.card)), e.card);
    if e.newer() {
        return format!("{name} ({card}): written by a newer build, in words this one does not read; kept as it is.");
    }
    if let Some(why) = &e.compile_error {
        return format!("{name} ({card}) did not compile: {why}");
    }
    let Some(s) = e.script() else { return format!("{name} ({card}): no script. Write lib/effects/{card}.js.") };
    let effects = s.effects.len();
    let errors = e.report.as_ref().map_or(0, |r| r.errors().len());
    let open = e.open().len();
    let rules = if s.summon.is_some() { ", its summoning rules" } else { "" };
    let mut out = format!(
        "Compiled {name} ({card}): {effects} effect{}{rules}; {errors} error{}, {open} warning{} open. Status: {}.",
        many(effects),
        many(errors),
        many(open),
        e.status().words()
    );
    if let Some(r) = e.report.as_ref().filter(|r| !r.findings.is_empty()) {
        let accepted = e.review.as_ref().map(|r| r.keys()).unwrap_or_default();
        let _ = write!(out, "\n{}", r.words(&accepted));
    }
    out
}

fn counted(of: impl Iterator<Item = FxStatus> + Clone) -> String {
    let count = |status: FxStatus| of.clone().filter(|s| *s == status).count();
    let said = FxStatus::ENTRIES.iter().map(|s| (count(*s), s)).filter(|(n, _)| *n > 0);
    said.map(|(n, s)| format!("{n} {}", s.words())).collect::<Vec<_>>().join("; ")
}

/// Cards to repair named at most.
const TROUBLE: usize = 40;

/// `describe()`: the library's counts, and what of it is to be repaired.
pub(crate) fn library(shelf: &Shelf, pool: &CardIndex) -> String {
    let all: Vec<(i32, FxStatus)> = shelf.entries().iter().map(|(c, e)| (*c, e.status())).collect();
    if all.is_empty() {
        return "The library of written effects is empty. A card's effect is lib/effects/<passcode>.js in any world, written with fx.*; fx_check compiles and checks it.".into();
    }
    let mut out =
        format!("The library holds {} card{}: {}.", all.len(), many(all.len()), counted(all.iter().map(|(_, s)| *s)));
    if !shelf.over.is_empty() {
        let _ = write!(out, " {} more are past the cap of {MOST_SCRIPTS} and not read.", shelf.over.len());
    }
    let mut trouble =
        all.iter().filter(|(_, s)| matches!(s, FxStatus::Broken | FxStatus::Warned)).take(TROUBLE).peekable();
    if trouble.peek().is_some() {
        out += "\nTo repair:";
    }
    for (card, status) in trouble {
        let _ = write!(out, "\n- {} ({card}): {}", name(pool, *card), status.words());
    }
    out
}

/// `describe(card)`: its status, its script in words beside its printed text, and what the check found.
pub(crate) fn card(shelf: &Shelf, pool: &CardIndex, card: &Card) -> String {
    let code = card.id.0;
    let entry = shelf.entry(pool, code);
    let status = entry.map_or_else(|| fx_library::status_without(Some(card)), FxEntry::status);
    let mut out = format!("{} ({code}): {}.", card.name, status.words());
    let printings = card.passcodes();
    if printings.len() > 1 {
        let all: Vec<String> = printings.iter().map(|id| id.0.to_string()).collect();
        let _ = write!(out, " Every printing ({}) reads this one script.", all.join(", "));
    }
    let _ = write!(out, "\nPrinted text: {}", printed(card));
    let Some(entry) = entry else { return out + &format!("\nNo script yet: lib/effects/{code}.js.") };
    let words = shelf.words(pool, code);
    if !words.is_empty() {
        let _ = write!(out, "\nThe script in words:{}", listed(&words));
    }
    out + "\n" + &outcome(entry, pool)
}

/// A card's text, or that it has none.
pub(crate) fn printed(card: &Card) -> &str {
    if kotlin::is_blank(&card.description) { "(none)" } else { &card.description }
}

/// `describeDeck(name, codes)`: each card of a deck's Main and Extra Deck, once, with its status.
pub(crate) fn deck(shelf: &Shelf, pool: &CardIndex, called: &str, codes: &[i32]) -> String {
    let mut distinct: Vec<i32> = Vec::new();
    for code in codes {
        let card = pool.by_id(CardId(*code)).map_or(*code, |c| c.id.0);
        if !distinct.contains(&card) {
            distinct.push(card);
        }
    }
    let rows: Vec<(i32, FxStatus)> = distinct.into_iter().map(|c| (c, shelf.status(pool, c))).collect();
    let mut out = format!(
        "{called}: {} distinct cards in the Main and Extra Deck. {}.",
        rows.len(),
        counted(rows.iter().map(|(_, s)| *s))
    );
    for (card, status) in rows {
        let _ = write!(out, "\n- {} ({card}): {}", name(pool, card), status.words());
    }
    out
}
