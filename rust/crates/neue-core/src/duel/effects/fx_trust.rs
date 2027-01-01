//! `core/duel/effects/FxTrust.kt`: what the goldfish trusts of the library, by its cards' statuses: untested, warned and
//! verified effects are played, the rest do nothing; and the marks a person's own plays leave on a script.
//!
//! Parity lane: `fx-library`.

use std::rc::Rc;

use crate::kotlin;
use crate::kotlinx;
use crate::kotlinx_class;
use crate::sync::sha256;

use super::card_script::{CardScript, FxTag, FxVocab};
use super::fx_check::FxFinding;
use super::fx_codec::FxCodec;
use super::fx_library::{FxEntry, FxStatus, JSON};
use super::script_book::ScriptBook;

kotlinx_class! {
    /// `FxPlayed.Mark`: a script the person played by hand.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Mark {
        /// The card.
        "card" => pub card: i32,
        /// The script's hash.
        "script" => pub script: String,
        /// How many times.
        "uses" => pub uses: i32 = 1,
        /// When last.
        "at" => pub at: i64 = 0,
        /// Which of its effects.
        "effects" => pub effects: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// `FxPlayed`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FxPlayed {
        /// The format's.
        "version" => pub version: i32 = FxPlayed::VERSION,
        /// The marks, by card, then script.
        "marks" => pub marks: Vec<Mark> = Vec::new(),
    }
}

impl Default for FxPlayed {
    fn default() -> Self {
        Self { version: Self::VERSION, marks: Vec::new() }
    }
}

/// `FxPlayedUse`: one use of a script's effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxPlayedUse {
    /// The card.
    pub card: i32,
    /// The script's hash.
    pub script: String,
    /// The effect, or [`FxTag::PROC`].
    pub effect: String,
}

impl FxPlayed {
    /// `VERSION`.
    pub const VERSION: i32 = 1;

    /// `of(card, script)`.
    #[must_use]
    pub fn of(&self, card: i32, script: &str) -> Option<&Mark> {
        self.marks.iter().find(|m| m.card == card && m.script == script && m.uses > 0)
    }

    /// `FxMarks.encode(p)`.
    ///
    /// # Panics
    ///
    /// Never: the marks hold no number that is not finite.
    #[must_use]
    pub fn encode(&self) -> String {
        kotlinx::encode(self, &JSON).expect("marks write")
    }

    /// `FxMarks.decode(text)`: no marks for a text that does not read.
    #[must_use]
    pub fn decode(text: Option<&str>) -> Self {
        text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
    }

    /// `FxMarks.mark(p, uses, at)`: a script used in one duel counts once, however many of its effects were.
    #[must_use]
    pub fn mark(&self, uses: &[FxPlayedUse], at: i64) -> Self {
        let mut marks = self.marks.clone();
        for (card, script) in scripts(uses) {
            if kotlin::is_blank(script) {
                continue;
            }
            let is = |m: &Mark| m.card == card && m.script == script;
            let old = marks.iter().find(|m| is(m));
            let mut effects = old.map(|m| m.effects.clone()).unwrap_or_default();
            let mine = uses.iter().filter(|u| u.card == card && u.script == script);
            effects.extend(mine.map(|u| u.effect.clone()));
            effects.sort_by(|a, b| kotlin::compare(a, b));
            effects.dedup();
            let uses = old.map_or(0, |m| m.uses).wrapping_add(1);
            marks.retain(|m| !is(m));
            marks.push(Mark { card, script: script.to_string(), uses, at, effects });
        }
        marks.sort_by(|a, b| a.card.cmp(&b.card).then_with(|| kotlin::compare(&a.script, &b.script)));
        Self { marks, ..self.clone() }
    }

    /// `FxMarks.unmark(p, uses)`: one use of each script taken back.
    #[must_use]
    pub fn unmark(&self, uses: &[FxPlayedUse]) -> Self {
        let mut marks = self.marks.clone();
        for (card, script) in scripts(uses) {
            for m in marks.iter_mut().filter(|m| m.card == card && m.script == script) {
                m.uses = m.uses.wrapping_sub(1);
            }
            marks.retain(|m| m.card != card || m.script != script || m.uses > 0);
        }
        Self { marks, ..self.clone() }
    }
}

/// Each card and script used, once, in the order first used.
fn scripts(uses: &[FxPlayedUse]) -> Vec<(i32, &str)> {
    let mut out: Vec<(i32, &str)> = Vec::new();
    for u in uses {
        if !out.contains(&(u.card, &u.script)) {
            out.push((u.card, &u.script));
        }
    }
    out
}

/// `FxMarks.uses(tags, code)`: what the engine's moves of a duel used: an activation's effect, or a procedure.
#[must_use]
pub fn uses<'t>(
    tags: impl IntoIterator<Item = Option<&'t FxTag>>,
    code: impl Fn(i32) -> Option<i32>,
) -> Vec<FxPlayedUse> {
    let mut out: Vec<FxPlayedUse> = Vec::new();
    for t in tags.into_iter().flatten() {
        let proc = t.part == *FxTag::PROC;
        if !proc && t.part != *FxTag::ACTIVATE {
            continue;
        }
        let Some(card) = code(t.uid) else { continue };
        let effect = if proc { FxTag::PROC.to_string() } else { t.effect.to_string() };
        let used = FxPlayedUse { card, script: t.script.to_string(), effect };
        if !out.contains(&used) {
            out.push(used);
        }
    }
    out
}

/// `FxTrust.USED`.
pub const USED: [FxStatus; 3] = [FxStatus::Untested, FxStatus::Warned, FxStatus::Verified];
/// `FxTrust.INERT`.
pub const INERT: [FxStatus; 4] = [FxStatus::Broken, FxStatus::Unsupported, FxStatus::Missing, FxStatus::Failing];

/// `FxTrust`: the library as the goldfish reads it. Each entry's status is worked out once, as it is made.
#[derive(Clone)]
pub struct FxTrust {
    /// The entries in their order, by the card each is kept under.
    entries: Vec<(i32, FxEntry, FxStatus)>,
    /// `played`.
    pub played: FxPlayed,
    canonical: Rc<dyn Fn(i32) -> i32>,
}

impl std::fmt::Debug for FxTrust {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FxTrust({} entries)", self.entries.len())
    }
}

/// Whether anything in `script` is the other player's to choose, however deep it stands. Before B57 its user chose that too, so
/// what was worked out with it then is stale though the script is the same.
fn they_choose(script: &CardScript) -> bool {
    FxCodec::encode(script).contains(r#""who":"THEM""#)
}

impl FxTrust {
    /// `FxTrust(entries, played, canonical)`: `entries` by the card each is kept under, each card once.
    #[must_use]
    pub fn new(entries: Vec<(i32, FxEntry)>, played: FxPlayed, canonical: Rc<dyn Fn(i32) -> i32>) -> Self {
        let read = |(card, e): (i32, FxEntry)| {
            let status = e.status();
            (card, e, status)
        };
        Self { entries: entries.into_iter().map(read).collect(), played, canonical }
    }

    fn entry(&self, code: i32) -> Option<&(i32, FxEntry, FxStatus)> {
        let card = (self.canonical)(code);
        self.entries.iter().find(|(c, ..)| *c == card)
    }

    fn trusted_entry(&self, code: i32) -> Option<&FxEntry> {
        self.entry(code).filter(|(_, _, status)| USED.contains(status)).map(|(_, e, _)| e)
    }

    /// `status(code)`: none for a card not in the library.
    #[must_use]
    pub fn status(&self, code: i32) -> Option<FxStatus> {
        self.entry(code).map(|(_, _, status)| *status)
    }

    /// `trusted(code)`.
    #[must_use]
    pub fn trusted(&self, code: i32) -> bool {
        self.trusted_entry(code).is_some()
    }

    /// `openWarnings(code)`: of a trusted card.
    #[must_use]
    pub fn open_warnings(&self, code: i32) -> Vec<FxFinding> {
        self.trusted_entry(code).map(FxEntry::open).unwrap_or_default()
    }

    /// `hash(code)`: a trusted script's.
    #[must_use]
    pub fn hash(&self, code: i32) -> Option<String> {
        self.trusted_entry(code).and_then(FxEntry::script).map(FxCodec::hash)
    }

    /// `playedByYou(code)`: the person played this very script.
    #[must_use]
    pub fn played_by_you(&self, code: i32) -> bool {
        self.hash(code).is_some_and(|h| self.played.of((self.canonical)(code), &h).is_some())
    }

    /// `playsItself(code)`: it needs no person beside it.
    #[must_use]
    pub fn plays_itself(&self, code: i32) -> bool {
        self.status(code) == Some(FxStatus::Verified)
            || (self.trusted(code) && self.open_warnings(code).is_empty() && self.played_by_you(code))
    }

    /// `cards`: the trusted cards, in the library's order.
    #[must_use]
    pub fn cards(&self) -> Vec<i32> {
        self.entries.iter().filter(|(_, _, status)| USED.contains(status)).map(|(c, ..)| *c).collect()
    }

    /// `book`: the trusted scripts, whole.
    #[must_use]
    pub fn book(&self) -> ScriptBook {
        let used = self.entries.iter().filter(|(_, _, status)| USED.contains(status));
        let scripts: Vec<CardScript> = used.filter_map(|(_, e, _)| e.script().cloned()).collect();
        ScriptBook::trusted(&scripts, self.canonical.clone())
    }

    /// `library(cards)`: the trusted scripts' print over `cards`, and how the engine plays them.
    #[must_use]
    pub fn library(&self, cards: &[i32]) -> String {
        let mut codes: Vec<i32> = cards.iter().map(|c| (self.canonical)(*c)).collect();
        codes.sort_unstable();
        codes.dedup();
        let part = |c: &i32| {
            let script = self.trusted_entry(*c).and_then(FxEntry::script)?;
            let asked = if they_choose(script) { ":asked" } else { "" };
            Some(format!("{c}:{}{asked}", FxCodec::hash(script)))
        };
        let parts: Vec<String> = codes.iter().filter_map(part).collect();
        let hex = sha256::hex_text(&format!("engine {}|{}", FxVocab::ENGINE, parts.join(",")));
        hex.chars().take(12).collect()
    }
}
