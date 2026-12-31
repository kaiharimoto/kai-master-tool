//! `core/duel/effects/FxLibrary.kt`: the library of written effects: its files' names, the warnings a person accepted,
//! and what each card's script comes to. Which files travel is [`crate::backup::paths::fx_syncs`]. `FxHost`, the door
//! a card's script reads the pool through, is `neue-pages`' (`effects/compile.rs`).
//!
//! Parity lane: `fx-library`.

use std::rc::Rc;

use crate::ai::take;
use crate::backup::paths::{compiled_of, helper, source_of};
use crate::kotlin;
use crate::kotlinx::{self, Config, Set};
use crate::kotlinx_class;
use crate::kotlinx_enum;
use crate::model::card::Card;

use super::card_script::{CardScript, CardType, Kind, Where};
use super::fx_check::{FxFinding, FxReport};
use super::fx_codec::{FxCodec, FxRead};
use super::fx_facts::FxFacts;
use super::script_book::ScriptBook;

/// `FxPaths.FOLDER`.
pub const FOLDER: &str = "effects";
/// `FxPaths.CACHE`.
pub const CACHE: &str = "fxcache";
/// `FxPaths.MOUNT`.
pub const MOUNT: &str = "lib/effects/";
/// `FxPaths.MOST_SCRIPTS`.
pub const MOST_SCRIPTS: usize = 2_000;
/// `FxPaths.ASKED`.
pub const ASKED: &str = "asked.json";
/// `FxPaths.PLAYED`.
pub const PLAYED: &str = "played.json";
/// `FxPaths.GOLDFISH`.
pub const GOLDFISH: &str = "goldfish";

/// `FxPaths.js(card)`.
#[must_use]
pub fn js(card: i32) -> String {
    format!("{card}.js")
}

/// `FxPaths.json(card)`.
#[must_use]
pub fn json(card: i32) -> String {
    format!("{card}.json")
}

/// `FxPaths.review(card)`.
#[must_use]
pub fn review(card: i32) -> String {
    format!("{card}.review.json")
}

/// `FxPaths.writable(rel)`: a script's source or a helper, in the folder itself.
#[must_use]
pub fn writable(rel: &str) -> bool {
    !rel.contains('/') && (source_of(rel).is_some() || helper(rel))
}

/// `FxPaths.readable(rel)`: those, and a compiled script.
#[must_use]
pub fn readable(rel: &str) -> bool {
    writable(rel) || (!rel.contains('/') && compiled_of(rel).is_some())
}

/// `FxPaths.mounted(path)`: a World path's place in the library.
#[must_use]
pub fn mounted(path: &str) -> Option<&str> {
    path.strip_prefix(MOUNT).filter(|p| !p.is_empty())
}

kotlinx_class! {
    /// `FxReview.Accepted`: a warning a person accepted, and why.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Accepted {
        /// The finding's key.
        "key" => pub key: String,
        /// Why.
        "why" => pub why: String,
        /// When.
        "at" => pub at: i64 = 0,
    }
}

kotlinx_class! {
    /// `FxReview`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FxReview {
        /// The format's.
        "version" => pub version: i32 = FxReview::VERSION,
        /// The card.
        "card" => pub card: i32,
        /// What was accepted.
        "accepted" => pub accepted: Vec<Accepted> = Vec::new(),
    }
}

/// The JSON the library's own documents are written in: unknown keys skipped, defaults and nulls left out.
pub const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: false,
    explicit_nulls: false,
    is_lenient: false,
    coerce_input_values: false,
    pretty_print: false,
    class_discriminator: "type",
    special_floats: false,
    tree: false,
};

/// `FxReviews.PERSON`.
pub const PERSON: &str = "person";
/// `FxReviews.AI`.
pub const AI: &str = "ai";

impl FxReview {
    /// `VERSION`.
    pub const VERSION: i32 = 1;

    /// `FxReview(card = card)`.
    #[must_use]
    pub fn new(card: i32) -> Self {
        Self { version: Self::VERSION, card, accepted: Vec::new() }
    }

    /// `keys`.
    #[must_use]
    pub fn keys(&self) -> Vec<&str> {
        self.accepted.iter().map(|a| a.key.as_str()).collect()
    }

    /// `FxReviews.encode(r)`.
    ///
    /// # Panics
    ///
    /// Never: a review holds no number that is not finite.
    #[must_use]
    pub fn encode(&self) -> String {
        kotlinx::encode(self, &JSON).expect("a review writes")
    }

    /// `FxReviews.decode(text)`.
    #[must_use]
    pub fn decode(text: Option<&str>) -> Option<Self> {
        kotlinx::decode(text?, &JSON).ok()
    }

    /// `FxReviews.accept(r, key, why, by, at)`: only the person accepts, with a reason.
    #[must_use]
    pub fn accept(&self, key: &str, why: &str, by: &str, at: i64) -> Option<Self> {
        if by != PERSON || kotlin::is_blank(why) || kotlin::is_blank(key) {
            return None;
        }
        let mut next = self.withdraw(key);
        next.accepted.push(Accepted { key: key.to_string(), why: take(kotlin::trim(why), 500), at });
        Some(next)
    }

    /// `FxReviews.withdraw(r, key)`.
    #[must_use]
    pub fn withdraw(&self, key: &str) -> Self {
        let accepted = self.accepted.iter().filter(|a| a.key != key).cloned().collect();
        Self { accepted, ..self.clone() }
    }
}

kotlinx_enum! {
    /// `FxStatus`: what a card's effect comes to.
    pub enum FxStatus {
        /// Its tests passed.
        Verified = "VERIFIED",
        /// Written, nothing against it.
        Untested = "UNTESTED",
        /// Its tests failed.
        Failing = "FAILING",
        /// A warning stands open.
        Warned = "WARNED",
        /// It does not compile or check.
        Broken = "BROKEN",
        /// Nothing in it can be played yet.
        Unsupported = "UNSUPPORTED",
        /// None written.
        Missing = "MISSING",
        /// A Normal Monster.
        None = "NONE",
    }
}

impl FxStatus {
    /// `usable`.
    #[must_use]
    pub fn usable(self) -> bool {
        !matches!(self, Self::Broken | Self::Missing | Self::None)
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Untested => "written, not yet tested",
            Self::Failing => "failing its tests",
            Self::Warned => "written, with warnings open",
            Self::Broken => "broken: it does not compile or check",
            Self::Unsupported => "written, but nothing in it can be played yet",
            Self::Missing => "no effect written",
            Self::None => "a Normal Monster: no effect to write",
        }
    }
}

/// `FxEntry`: a card's place in the library.
#[derive(Debug, Clone, PartialEq)]
pub struct FxEntry {
    /// The card.
    pub card: i32,
    /// Its source's hash.
    pub source_hash: Option<String>,
    /// Its compiled script, as it read.
    pub compiled: Option<FxRead>,
    /// Why it did not compile.
    pub compile_error: Option<String>,
    /// What the check found.
    pub report: Option<FxReport>,
    /// What was accepted.
    pub review: Option<FxReview>,
}

impl FxEntry {
    /// `FxEntry(card)`.
    #[must_use]
    pub fn new(card: i32) -> Self {
        Self { card, source_hash: None, compiled: None, compile_error: None, report: None, review: None }
    }

    /// `script`.
    #[must_use]
    pub fn script(&self) -> Option<&CardScript> {
        if let Some(FxRead::Script(s)) = &self.compiled { Some(s) } else { None }
    }

    /// `newer`.
    #[must_use]
    pub fn newer(&self) -> bool {
        matches!(self.compiled, Some(FxRead::Newer { .. }))
    }

    /// `open`: the warnings nobody accepted.
    #[must_use]
    pub fn open(&self) -> Vec<FxFinding> {
        let accepted = self.review.as_ref().map(FxReview::keys).unwrap_or_default();
        self.report.as_ref().map(|r| r.open(&accepted)).unwrap_or_default()
    }

    /// `status`, `FxShelf.status(e)`.
    #[must_use]
    pub fn status(&self) -> FxStatus {
        if self.compiled.is_none() && self.source_hash.is_none() {
            return FxStatus::Missing;
        }
        let Some(s) = self.script().filter(|_| self.compile_error.is_none()) else { return FxStatus::Broken };
        if self.report.as_ref().is_some_and(FxReport::broken) {
            return FxStatus::Broken;
        }
        let procs = s.summon.as_ref().is_some_and(|r| !r.procs.is_empty());
        if s.effects.is_empty() && !procs && !s.unsupported.is_empty() {
            FxStatus::Unsupported
        } else if self.open().is_empty() {
            FxStatus::Untested
        } else {
            FxStatus::Warned
        }
    }
}

/// `FxShelf.needsCompile(sourceHash, compiled)`: a newer build's script is left as it is.
#[must_use]
pub fn needs_compile(source_hash: Option<&str>, compiled: Option<&FxRead>) -> bool {
    match (source_hash, compiled) {
        (None, _) | (_, Some(FxRead::Newer { .. })) => false,
        (_, None | Some(FxRead::Bad(_))) => true,
        (Some(hash), Some(FxRead::Script(s))) => s.source != hash,
    }
}

/// `FxShelf.statusWithout(card)`: a card with nothing in the library.
#[must_use]
pub fn status_without(card: Option<&Card>) -> FxStatus {
    if card.is_some_and(|c| FxFacts::of_card(c).normal()) { FxStatus::None } else { FxStatus::Missing }
}

/// `FxShelf.book(entries, canonical)`: every script that is not broken.
#[must_use]
pub fn book(entries: &[FxEntry], canonical: Rc<dyn Fn(i32) -> i32>) -> ScriptBook {
    let scripts: Vec<CardScript> =
        entries.iter().filter(|e| e.status() != FxStatus::Broken).filter_map(|e| e.script().cloned()).collect();
    ScriptBook::all(&scripts, canonical)
}

/// `FxShelf.capped(cards)`: the cards a library holds, in order, and those past the most it does.
#[must_use]
pub fn capped(cards: &[i32]) -> (Vec<i32>, Vec<i32>) {
    let mut sorted = cards.to_vec();
    sorted.sort_unstable();
    let rest = sorted.split_off(sorted.len().min(MOST_SCRIPTS));
    (sorted, rest)
}

/// `FxShelf.fill(script, card, source)`: what the compiler fills in: the card's name and text, its source's hash, and
/// where a Spell's or Trap's activation is used from when the script says nothing.
#[must_use]
pub fn fill(script: &CardScript, card: Option<&Card>, source: &str) -> CardScript {
    let mut out = script.clone();
    if let Some(facts) = card.map(FxFacts::of_card) {
        let from: &[Where] = match facts.type_ {
            CardType::Trap => &[Where::SpellZone],
            CardType::Spell if facts.is_spell_sub("Field") => &[Where::Hand, Where::FieldZone],
            CardType::Spell => &[Where::Hand, Where::SpellZone],
            CardType::Monster => &[],
        };
        for e in out.effects.iter_mut().filter(|e| e.kind == Kind::Activation && e.from.0.is_empty()) {
            e.from = Set(from.to_vec());
        }
    }
    if kotlin::is_blank(&out.name) {
        out.name = card.map(|c| c.name.clone()).unwrap_or_default();
    }
    if let Some(c) = card {
        out.text = FxCodec::text_of(&c.description);
    }
    out.source = FxCodec::short(source);
    out
}
