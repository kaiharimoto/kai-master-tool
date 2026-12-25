//! `core/duel/coach/Review.kt`: the document a replay's review is kept as, and its marks.
//!
//! Parity lane: `misplay-drills`.

use std::fmt::Write as _;

use crate::duel::log::DuelEntry;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;
use crate::sync::sha256;

/// `Review.FOLDER`: under `<data>/duel/`, beside the replays.
pub const FOLDER: &str = "coach";

/// `ReviewCodec.json`.
const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `Mark`: a drop in win chance of 5, 10 and 15 points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Five points.
    Inaccuracy,
    /// Ten.
    Mistake,
    /// Fifteen.
    Blunder,
}

impl Mark {
    /// `Mark.INACCURACY.points`.
    pub(crate) const NEAR: f64 = 5.0;

    /// The mark a review keeps by its name; none for another word.
    #[must_use]
    pub(crate) fn named(name: &str) -> Option<Self> {
        match name {
            "INACCURACY" => Some(Self::Inaccuracy),
            "MISTAKE" => Some(Self::Mistake),
            "BLUNDER" => Some(Self::Blunder),
            _ => None,
        }
    }

    /// `sign`.
    #[must_use]
    pub fn sign(self) -> &'static str {
        match self {
            Self::Inaccuracy => "?!",
            Self::Mistake => "?",
            Self::Blunder => "??",
        }
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Inaccuracy => "inaccuracy",
            Self::Mistake => "mistake",
            Self::Blunder => "blunder",
        }
    }
}

kotlinx_class! {
    /// `Way`: one way on, and the points of win chance it gives up against the best way found.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Way {
        /// `words`.
        "words" => pub words: String,
        /// `drop`.
        "drop" => pub drop: f64,
    }
}

kotlinx_class! {
    /// `Judged`: one decision judged, or why it was not.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Judged {
        /// `at`: the replay's step.
        "at" => pub at: i32,
        /// `seat`.
        "seat" => pub seat: i32,
        /// `by`: who made it.
        "by" => pub by: Option<String> = None,
        /// `played`.
        "played" => pub played: String = String::new(),
        /// `best`.
        "best" => pub best: String = String::new(),
        /// `line`.
        "line" => pub line: Vec<String> = Vec::new(),
        /// `drop`.
        "drop" => pub drop: f64 = 0.0,
        /// `regret`.
        "regret" => pub regret: f64 = 0.0,
        /// `mark`.
        "mark" => pub mark: Option<String> = None,
        /// `worlds`.
        "worlds" => pub worlds: i32 = 0,
        /// `complete`.
        "complete" => pub complete: bool = true,
        /// `why`: when it was not judged.
        "why" => pub why: Option<String> = None,
        /// `turn`.
        "turn" => pub turn: i32 = 0,
        /// `phase`.
        "phase" => pub phase: String = String::new(),
        /// `ways`.
        "ways" => pub ways: Vec<Way> = Vec::new(),
        /// `engine`.
        "engine" => pub engine: Option<String> = None,
        /// `knows`.
        "knows" => pub knows: Option<String> = None,
    }
}

kotlinx_class! {
    /// `ReviewBook`: a replay's review.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ReviewBook {
        /// `replay`.
        "replay" => pub replay: String,
        /// `duel`.
        "duel" => pub duel: String = String::new(),
        /// `version`.
        "version" => pub version: String = String::new(),
        /// `strength`.
        "strength" => pub strength: String = String::new(),
        /// `at`: when it was reviewed.
        "at" => pub at: i64 = 0,
        /// `played`: when the duel was.
        "played" => pub played: i64 = 0,
        /// `decisions`.
        "decisions" => pub decisions: Vec<Judged> = Vec::new(),
        /// `complete`.
        "complete" => pub complete: bool = true,
        /// `steps`: the replay's length then; 0 for one written before it was kept.
        "steps" => pub steps: i32 = 0,
        /// `prior`.
        "prior" => pub prior: String = String::new(),
        /// `priorPrint`.
        "priorPrint" => pub prior_print: String = String::new(),
        /// `priorDay`.
        "priorDay" => pub prior_day: Option<String> = None,
        /// `log`: the replay's steps as they were then ([`log_of`]): as many put in as taken out have moved them too (B206).
        "log" => pub log: String = String::new(),
    }
}

impl ReviewBook {
    /// `fits(entries, log)`: whether it still lines up with a replay of so many steps, whose own are `log`; empty when only their
    /// number is known.
    #[must_use]
    pub fn fits(&self, entries: i32, log: &str) -> bool {
        (self.steps == 0 || self.steps == entries) && (self.log.is_empty() || log.is_empty() || self.log == log)
    }
}

/// `ReviewBook.logOf(entries)`: a short print of a replay's steps, by when each was made and whose it was.
#[must_use]
pub fn log_of(entries: &[DuelEntry]) -> String {
    let mut text = String::new();
    for e in entries {
        let seat = e.seat.map_or_else(|| "null".to_string(), |seat| seat.to_string());
        let _ = write!(text, "{}:{seat};", e.at);
    }
    sha256::hex_text(&text).chars().take(12).collect()
}

/// `ReviewCodec.encode(b)`.
#[must_use]
pub fn encode(b: &ReviewBook) -> String {
    kotlinx::encode(b, &JSON).unwrap_or_default()
}

/// `ReviewCodec.decode(text)`: a file that does not read is no review.
#[must_use]
pub fn decode(text: &str) -> Option<ReviewBook> {
    kotlinx::decode(text, &JSON).ok()
}
