//! `core/duel/effects/goldfish/GoldfishResult.kt`: a run's result, every hand it dealt and what came of it; a deck's
//! goldfish file, its targets and the runs kept with them; and `GoldfishCodec`, which reads and writes them, and reads a
//! target from what Ai was given.
//!
//! Parity lanes: `goldfish-store`, `goldfish-run`, `ai-code` (a target read).

use crate::ai::memory::ai_memory::safe_id;
use crate::ai::take;
use crate::duel::effects::fx_codec::FxCodec;
use crate::duel::effects::fx_library;
use crate::json::Element;
use crate::kotlin;
use crate::kotlinx::{self, Failure, Typed};
use crate::{kotlinx_class, kotlinx_enum};

use super::end_board::{BoardCond, EndBoard};

kotlinx_enum! {
    /// `HandEnd`: how a hand came out.
    pub enum HandEnd {
        /// `REACHED`: a line gets there.
        Reached = "REACHED",
        /// `NO_LINE`: every line within the bounds was tried.
        NoLine = "NO_LINE",
        /// `UNDECIDED`: the search was cut short.
        Undecided = "UNDECIDED",
    }
}

kotlinx_class! {
    /// `HandOutcome`: a dealt hand and what came of it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HandOutcome {
        /// `index`.
        "index" => pub index: i32,
        /// `hand`: as dealt.
        "hand" => pub hand: Vec<i32>,
        /// `reduced`: its engine part.
        "reduced" => pub reduced: Vec<i32> = Vec::new(),
        /// `end`.
        "end" => pub end: HandEnd,
        /// `line`: which of the run's lines got there.
        "line" => pub line: Option<i32> = None,
        /// `moves`.
        "moves" => pub moves: i32 = 0,
        /// `heldUnknown`: it held a card with no trusted effect.
        "heldUnknown" => pub held_unknown: bool = false,
        /// `touchedUnknown`: its line moves one.
        "touchedUnknown" => pub touched_unknown: bool = false,
    }
}

kotlinx_class! {
    /// `LineCount`: a line, and how many hands it got there.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LineCount {
        /// `skeleton`: its cards in order, in words.
        "skeleton" => pub skeleton: String,
        /// `count`.
        "count" => pub count: i32,
        /// `combo`: the recorded line's id.
        "combo" => pub combo: Option<String> = None,
        /// `touches`: cards played as inert that it moves.
        "touches" => pub touches: Vec<i32> = Vec::new(),
        /// `cards`.
        "cards" => pub cards: Vec<i32> = Vec::new(),
    }
}

kotlinx_class! {
    /// `NotComputable`: what a run could not work out, and why.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NotComputable {
        /// `what`.
        "what" => pub what: String,
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `cards`.
        "cards" => pub cards: Vec<i32> = Vec::new(),
        /// `why`.
        "why" => pub why: String = String::new(),
    }
}

kotlinx_class! {
    /// `GoldfishResult`: a run, whole.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GoldfishResult {
        /// `version`.
        "version" => pub version: i32 = VERSION,
        /// `deck`: the deck's print.
        "deck" => pub deck: String,
        /// `library`: the trusted scripts' print.
        "library" => pub library: String,
        /// `target`.
        "target" => pub target: EndBoard,
        /// `first`.
        "first" => pub first: bool,
        /// `hands`.
        "hands" => pub hands: i32,
        /// `seed`.
        "seed" => pub seed: i64,
        /// `budget`.
        "budget" => pub budget: i32,
        /// `reached`.
        "reached" => pub reached: i32,
        /// `noLine`.
        "noLine" => pub no_line: i32,
        /// `undecided`.
        "undecided" => pub undecided: i32,
        /// `unknown`: the deck's cards with no trusted effect.
        "unknown" => pub unknown: Vec<i32> = Vec::new(),
        /// `heldUnknown`: hands that held one.
        "heldUnknown" => pub held_unknown: i32 = 0,
        /// `touchedUnknown`: hands whose line moves one.
        "touchedUnknown" => pub touched_unknown: i32 = 0,
        /// `notComputable`.
        "notComputable" => pub not_computable: Vec<NotComputable> = Vec::new(),
        /// `lines`: the commonest first.
        "lines" => pub lines: Vec<LineCount> = Vec::new(),
        /// `outcomes`.
        "outcomes" => pub outcomes: Vec<HandOutcome> = Vec::new(),
        /// `ms`: how long it took, reported only.
        "ms" => pub ms: i64 = 0,
        /// `used`: the cards whose written effect a line used.
        "used" => pub used: Vec<i32> = Vec::new(),
        /// `warned`: and of those, the ones with a warning open.
        "warned" => pub warned: Vec<i32> = Vec::new(),
        /// `playedByYou`: and how many the person played.
        "playedByYou" => pub played_by_you: i32 = 0,
        /// `deckId`.
        "deckId" => pub deck_id: Option<String> = None,
        /// `combo`: the recorded line it played.
        "combo" => pub combo: Option<String> = None,
        /// `ordered`: every hand was searched on its own.
        "ordered" => pub ordered: bool = false,
        /// `depth`.
        "depth" => pub depth: i32 = 0,
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `engine`.
        "engine" => pub engine: i32 = 0,
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `deal`: how its hands were dealt; 1 where it does not say.
        "deal" => pub deal: i32 = 1,
    }
}

kotlinx_class! {
    /// `GoldfishDoc`: a deck's targets and the runs kept.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GoldfishDoc {
        /// `version`.
        "version" => pub version: i32 = VERSION,
        /// `deck`.
        "deck" => pub deck: String = String::new(),
        /// `targets`.
        "targets" => pub targets: Vec<EndBoard> = Vec::new(),
        /// `results`: oldest first.
        "results" => pub results: Vec<GoldfishResult> = Vec::new(),
    }
}

/// `GoldfishResult.VERSION` and `GoldfishDoc.VERSION`.
pub const VERSION: i32 = 1;
/// `GoldfishDoc.MOST_RESULTS`.
pub const MOST_RESULTS: usize = 20;
/// `GoldfishDoc.MOST_TARGETS`.
pub const MOST_TARGETS: usize = 40;

impl GoldfishResult {
    /// `rate`.
    #[must_use]
    pub fn rate(&self) -> f64 {
        if self.hands == 0 { 0.0 } else { f64::from(self.reached) / f64::from(self.hands) }
    }

    /// `GoldfishCodec.encodeResult(r)`.
    ///
    /// # Errors
    ///
    /// It holds a number that no document can hold.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &FxCodec::JSON)
    }

    /// `GoldfishCodec.decodeResult(text)`.
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        kotlinx::decode(text, &FxCodec::JSON).ok()
    }
}

impl Default for GoldfishDoc {
    fn default() -> Self {
        Self { version: VERSION, deck: String::new(), targets: Vec::new(), results: Vec::new() }
    }
}

/// The newest `most` of a list, its last.
fn newest<T>(mut all: Vec<T>, most: usize) -> Vec<T> {
    all.drain(..all.len().saturating_sub(most));
    all
}

impl GoldfishDoc {
    /// `target(id)`.
    #[must_use]
    pub fn target(&self, id: &str) -> Option<&EndBoard> {
        self.targets.iter().find(|t| t.id == id)
    }

    /// `GoldfishCodec.encode(d)`.
    ///
    /// # Errors
    ///
    /// It holds a number that no document can hold.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &FxCodec::JSON)
    }

    /// `GoldfishCodec.decode(text)`: an empty file of what does not read.
    #[must_use]
    pub fn decode(text: Option<&str>) -> Self {
        text.and_then(Self::read).unwrap_or_default()
    }

    /// The same, none of what does not read: so nothing is written over a file that is there.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        kotlinx::decode(text, &FxCodec::JSON).ok()
    }

    /// `GoldfishCodec.putTarget(d, target)`: in the place of the one with its id, last; the oldest past
    /// [`MOST_TARGETS`] let go.
    #[must_use]
    pub fn put_target(&self, target: &EndBoard) -> Self {
        let mut d = self.drop_target(&target.id);
        d.targets.push(target.clone());
        Self { targets: newest(d.targets, MOST_TARGETS), ..d }
    }

    /// `GoldfishCodec.dropTarget(d, id)`.
    #[must_use]
    pub fn drop_target(&self, id: &str) -> Self {
        let mut d = self.clone();
        d.targets.retain(|t| t.id != id);
        d
    }

    /// `GoldfishCodec.keep(d, r)`: the oldest past [`MOST_RESULTS`] let go.
    #[must_use]
    pub fn keep(&self, r: &GoldfishResult) -> Self {
        let mut d = self.clone();
        d.results.push(r.clone());
        Self { results: newest(d.results, MOST_RESULTS), ..d }
    }
}

/// `GoldfishCodec.path(deckId)`: a deck's goldfish file, under the effects.
#[must_use]
pub fn path(deck_id: &str) -> String {
    let id = safe_id(deck_id);
    format!("{}/{}.json", fx_library::GOLDFISH, if kotlin::is_blank(&id) { "deck" } else { &id })
}

/// `GoldfishCodec.decodeTarget(text)`.
#[must_use]
pub fn decode_target(text: &str) -> Option<EndBoard> {
    kotlinx::decode(text, &FxCodec::JSON).ok()
}

/// `GoldfishCodec.EXAMPLE`: how a target's conditions are written, for an error that teaches.
pub const EXAMPLE: &str = "[{\"t\": \"controls\", \"where\": {\"t\": \"name-has\", \"word\": \"Example\"}, \"n\": 2}, {\"t\": \"interruptions\", \"n\": 1}]";

/// `GoldfishCodec.MOST_CONDITIONS`.
pub const MOST_CONDITIONS: usize = 12;

/// `GoldfishCodec.encodeTarget(t)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn encode_target(t: &EndBoard) -> Result<String, Failure> {
    kotlinx::encode(t, &FxCodec::JSON)
}

/// `GoldfishCodec.target(id, name, deck, all, by, at)`.
///
/// # Errors
///
/// What is wrong with it, in words that show a call that works.
pub fn target(id: &str, name: &str, deck: &str, all: Option<&Element>, by: &str, at: i64) -> Result<EndBoard, String> {
    if kotlin::is_blank(name) {
        return Err("a target needs a name, like \"Two Example monsters + one negate\"".to_string());
    }
    let Some(Element::Array(list)) = all else {
        return Err(format!("all is a list of conditions, like {EXAMPLE}"));
    };
    if list.is_empty() {
        return Err(format!("all is empty: give at least one condition, like {EXAMPLE}"));
    }
    if list.len() > MOST_CONDITIONS {
        return Err(format!("at most {MOST_CONDITIONS} conditions a target ({} given)", list.len()));
    }
    let mut conditions = Vec::new();
    for (i, e) in list.iter().enumerate() {
        // Reading never fails: a condition this build cannot read is its `Unknown`.
        match BoardCond::read(e, &FxCodec::JSON) {
            Ok(c) if !matches!(c, BoardCond::Unknown(_)) => conditions.push(c),
            _ => {
                return Err(format!(
                    "condition {} is no condition this build knows: “t” is controls, set, holds, gy, banished, \
                     interruptions or any-of — like {EXAMPLE}",
                    i + 1
                ));
            }
        }
    }
    Ok(EndBoard {
        id: id.to_string(),
        name: take(kotlin::trim(name), 120),
        deck: deck.to_string(),
        all: conditions,
        by: by.to_string(),
        at,
    })
}
