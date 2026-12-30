//! `core/ai/brain/BrainChecks.kt`: what a check of the brain found, the app's readings and never the model's words. Each
//! record is about one item as its words stood, on one deck, kept on this device only in `ai/brain/<deck>.checks.json`
//! as a bare array.
//!
//! Parity lane: `ai-brain`.

use crate::ai::evidence::evidence::{LINE_REACH, Source};
use crate::ai::memory::ai_memory;
use crate::ai::playbook::playbook::{Play, Playbook, line_print};
use crate::ai::{double_to_int, first_max, round_to_int};
use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

use super::brain_items::BrainState;

kotlinx_class! {
    /// `BrainCheck`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BrainCheck {
        /// The brain item's id: `p:<id>` or `g:<hash>`.
        "item" => pub item: String,
        /// "line", "card", "matchup".
        "kind" => pub kind: String,
        /// The entry's `LinePrint` as it stood.
        "print" => pub print: String,
        /// The deck's print.
        "deck" => pub deck: String = String::new(),
        /// The state it reads as: a [`super::brain_items::BrainState`] word.
        "state" => pub state: String,
        /// Why.
        "why" => pub why: String,
        /// When.
        "at" => pub at: i64,
        /// The hands' seed.
        "seed" => pub seed: Option<i64> = None,
        /// A line's reach: the hands it followed in.
        "followed" => pub followed: Option<i32> = None,
        /// Of the hands that decided.
        "decided" => pub decided: Option<i32> = None,
        /// The effects library it ran on.
        "library" => pub library: String = String::new(),
        /// The cards its run played, by code.
        "cards" => pub cards: Vec<i32> = Vec::new(),
    }
}

/// `BrainChecks.FOLDER`.
pub const FOLDER: &str = "brain";

/// `BrainChecks.path(deckId)`: under `<data>/ai/`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("{FOLDER}/{}.checks.json", ai_memory::safe_id(deck_id))
}

/// `BrainChecks.JSON`.
const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `BrainChecks.read(text)`: a bare array, for good; one that cannot be read is none.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<BrainCheck> {
    read_or_none(text).unwrap_or_default()
}

/// `BrainChecks.readOrNull(text)`: the same, none for a file that does not read: for whoever writes it back.
#[must_use]
pub fn read_or_none(text: Option<&str>) -> Option<Vec<BrainCheck>> {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return Some(Vec::new()) };
    kotlinx::decode(text, &JSON).ok()
}

/// `BrainChecks.write(list)`.
#[must_use]
pub fn write(list: &[BrainCheck]) -> String {
    kotlinx::encode(&list.to_vec(), &JSON).unwrap_or_default()
}

/// `BrainChecks.put(list, c)`: `c` as its item's latest of its kind, one record an item and kind.
#[must_use]
pub fn put(list: &[BrainCheck], c: BrainCheck) -> Vec<BrainCheck> {
    let mut out: Vec<BrainCheck> = list.iter().filter(|x| !(x.item == c.item && x.kind == c.kind)).cloned().collect();
    out.push(c);
    out
}

/// `BrainChecks.standing(list, item, print, prints)`: the item's latest record that still stands: its words unchanged
/// and, when the deck's prints are known, on this deck.
#[must_use]
pub fn standing<'a>(list: &'a [BrainCheck], item: &str, print: &str, prints: &[String]) -> Option<&'a BrainCheck> {
    let stands = |c: &&BrainCheck| {
        let here = prints.is_empty() || kotlin::is_blank(&c.deck) || prints.contains(&c.deck);
        c.item == item && c.print == print && here
    };
    first_max(list.iter().filter(stands), |c| c.at)
}

/// `BrainChecks.unrefuted(book, list, prints)`: the playbook as Ai plays from it: without the entries a check contradicts on the
/// deck as it is (no prints: on any). A check on another version of the deck, or of other words, says nothing of the entry as
/// it stands.
#[must_use]
pub fn unrefuted(book: &Playbook, list: &[BrainCheck], prints: &[String]) -> Playbook {
    let refuted = |p: &Play| {
        let found = standing(list, &format!("p:{}", p.id), &line_print(p), prints);
        found.is_some_and(|c| c.state == BrainState::Contradicted.word())
    };
    let mut left = book.clone();
    left.entries.retain(|p| !refuted(p));
    left
}

/// `BrainChecks.sources(list, deck)`: the lines' measured rates as sources a guide write is judged against, on the deck
/// as it stands.
#[must_use]
#[allow(clippy::float_cmp)]
pub fn sources(list: &[BrainCheck], deck: &str) -> Vec<Source> {
    let source = |c: &BrainCheck| {
        let (n, k) = (c.decided.filter(|n| *n > 0)?, c.followed?);
        let pct = f64::from(round_to_int(f64::from(k) * 1000.0 / f64::from(n))) / 10.0;
        let whole = double_to_int(pct);
        let pct = if f64::from(whole) == pct { whole.to_string() } else { kotlin::double_to_string(pct) };
        let library = if c.library.is_empty() { String::new() } else { format!("\nlibrary {}", c.library) };
        Some(Source::new(
            LINE_REACH,
            &format!(r#"{{"item":"{}","hands":{n},"seed":{}}}"#, c.item, c.seed.unwrap_or(0)),
            &format!("{} followed in {k} of {n} hands: {pct} %{library}", c.item),
        ))
    };
    let of_deck = |c: &&BrainCheck| !deck.is_empty() && c.kind == "line" && c.deck == deck;
    list.iter().filter(of_deck).filter_map(source).collect()
}
