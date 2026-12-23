//! `core/duel/mapper/train/TrainLadder.kt`: every network trained for a deck, its rating, each gate's verdict, which one is
//! in use, and how many were tried since the last that passed. Version 0 is the hand-written order and is never a row. One
//! that fails stays a file and a row; the one in use changes only on a pass.
//!
//! Parity lanes: `train-gate`, `train-loop`.

use super::gate_set::{JSON, Measured};
use super::train_gate::{ALPHA, BASE, GateVerdict, Rated, rate};
use crate::ai;
use crate::kotlinx::{self, Failure, Map};
use crate::kotlinx_class;

kotlinx_class! {
    /// `NetVersion`: one network.
    #[derive(Debug, Clone, PartialEq)]
    pub struct NetVersion {
        /// Its number.
        "version" => pub version: i32,
        /// Its file, under the deck's `train/`.
        "file" => pub file: String = String::new(),
        /// The vocabulary it was trained on.
        "vocabHash" => pub vocab_hash: String = String::new(),
        /// Its value heads.
        "heads" => pub heads: Vec<String> = Vec::new(),
        /// Its size.
        "tier" => pub tier: String = String::new(),
        /// The round that trained it.
        "round" => pub round: i32 = 0,
        /// The records it was trained on.
        "records" => pub records: i32 = 0,
        /// Its rating, once judged.
        "rated" => pub rated: Option<Rated> = None,
        /// It passed.
        "promoted" => pub promoted: bool = false,
        /// The gate set it was judged on.
        "gateSet" => pub gate_set: String = String::new(),
        /// Its recall on each of that set's hands.
        "recall" => pub recall: Map<String, f64> = Map::default(),
        /// Each head's error on them.
        "valueError" => pub value_error: Map<String, f64> = Map::default(),
        /// When it was made.
        "at" => pub at: i64 = 0,
    }
}

kotlinx_class! {
    /// `GateRecord`: a gate's verdict as it is kept, never a hand of the gate.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GateRecord {
        /// The network judged.
        "candidate" => pub candidate: i32,
        /// What it was judged against.
        "against" => pub against: i32 = 0,
        /// It passed.
        "promote" => pub promote: bool = false,
        /// Hands better.
        "wins" => pub wins: i32 = 0,
        /// Hands worse.
        "losses" => pub losses: i32 = 0,
        /// Hands level.
        "ties" => pub ties: i32 = 0,
        /// The sign test's p.
        "p" => pub p: f64 = 1.0,
        /// What it had to be below.
        "bar" => pub bar: f64 = ALPHA,
        /// The score share.
        "score" => pub score: f64 = 0.5,
        /// Its range.
        "low" => pub low: f64 = 0.0,
        /// Its range.
        "high" => pub high: f64 = 1.0,
        /// The rating difference.
        "elo" => pub elo: f64 = 0.0,
        /// Its range.
        "eloLow" => pub elo_low: f64 = 0.0,
        /// Its range.
        "eloHigh" => pub elo_high: f64 = 0.0,
        /// Confirmed boards lost.
        "regressed" => pub regressed: i32 = 0,
        /// Heads predicted worse.
        "worseHeads" => pub worse_heads: Vec<String> = Vec::new(),
        /// Its mean recall.
        "recall" => pub recall: f64 = 0.0,
        /// The other's.
        "againstRecall" => pub against_recall: f64 = 0.0,
        /// Each head's error.
        "valueError" => pub value_error: Map<String, f64> = Map::default(),
        /// The other's.
        "againstError" => pub against_error: Map<String, f64> = Map::default(),
        /// The hands.
        "hands" => pub hands: i32 = 0,
        /// The budget.
        "budget" => pub budget: i32 = 0,
        /// Networks tried since the last that passed, this one among them.
        "attempts" => pub attempts: i32 = 1,
        /// Why, in words.
        "why" => pub why: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
    }
}

/// What a network was judged against.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Against {
    /// Its version.
    pub version: i32,
    /// Its recall on each hand.
    pub recall: Vec<(String, f64)>,
    /// Each head's error.
    pub error: Vec<(String, f64)>,
}

/// `GateRecord.of(…)`: every number finite, whatever the network said.
#[must_use]
pub fn record(
    candidate: i32,
    against: &Against,
    v: &GateVerdict,
    measured: &Measured,
    budget: i32,
    attempts: i32,
    at: i64,
) -> GateRecord {
    let finite = |x: f64, or: f64| if x.is_finite() { x } else { or };
    let kept = |of: &[(String, f64)]| Map(of.iter().filter(|(_, x)| x.is_finite()).cloned().collect());
    let mean = |of: &[(String, f64)]| {
        let of: Vec<f64> = of.iter().map(|(_, x)| *x).filter(|x| x.is_finite()).collect();
        if of.is_empty() { 0.0 } else { of.iter().fold(0.0, |sum, x| sum + x) / ai::count(of.len()) }
    };
    GateRecord {
        candidate,
        against: against.version,
        promote: v.promote,
        wins: v.wins,
        losses: v.losses,
        ties: v.ties,
        p: finite(v.p, 1.0),
        bar: finite(v.bar, 0.0),
        score: finite(v.score, 0.5),
        low: finite(v.low, 0.0),
        high: finite(v.high, 1.0),
        elo: finite(v.elo, 0.0),
        elo_low: finite(v.elo_low, 0.0),
        elo_high: finite(v.elo_high, 0.0),
        regressed: i32::try_from(v.regressed.len()).unwrap_or(i32::MAX),
        worse_heads: v.worse_heads.clone(),
        recall: mean(&measured.recall),
        against_recall: mean(&against.recall),
        value_error: kept(&measured.value_error),
        against_error: kept(&against.error),
        hands: v.wins.wrapping_add(v.losses).wrapping_add(v.ties),
        budget,
        attempts,
        why: v.why.clone(),
        at,
    }
}

kotlinx_class! {
    /// `TrainLadder`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TrainLadder {
        /// The shape's version.
        "version" always => pub version: i32 = VERSION,
        /// The deck.
        "deckId" => pub deck_id: String = String::new(),
        /// Every network, version 1 on.
        "versions" => pub versions: Vec<NetVersion> = Vec::new(),
        /// The one in use, 0 until one passes.
        "inUse" => pub in_use: i32 = 0,
        /// Networks judged since the last that passed.
        "attempts" => pub attempts: i32 = 0,
        /// Every verdict, the oldest first.
        "gates" => pub gates: Vec<GateRecord> = Vec::new(),
    }
}

/// `TrainLadder.VERSION`.
pub const VERSION: i32 = 1;

impl TrainLadder {
    /// `TrainLadder(deckId = …)`: nothing trained yet.
    #[must_use]
    pub fn new(deck_id: &str) -> Self {
        Self { deck_id: deck_id.to_string(), ..kotlinx::constant("{}") }
    }

    /// `byVersion(v)`.
    #[must_use]
    pub fn by_version(&self, v: i32) -> Option<&NetVersion> {
        self.versions.iter().find(|n| n.version == v)
    }

    /// `rated(v)`.
    #[must_use]
    pub fn rated(&self, v: i32) -> Option<Rated> {
        if v == 0 { Some(hand_written()) } else { self.by_version(v)?.rated.clone() }
    }

    /// `next()`: the number the next network takes.
    #[must_use]
    pub fn next(&self) -> i32 {
        self.versions.iter().map(|v| v.version).max().unwrap_or(0).wrapping_add(1)
    }

    /// `made(made)`: a network added, not yet judged.
    #[must_use]
    pub fn made(&self, made: NetVersion) -> Self {
        let mut out = self.clone();
        out.versions.retain(|v| v.version != made.version);
        out.versions.push(made);
        out
    }

    /// `judged(candidate, record, verdict)`: in use from now on only when it passed, and the count begins again then.
    #[must_use]
    pub fn judged(&self, candidate: &NetVersion, record: GateRecord, verdict: &GateVerdict) -> Self {
        let parent = self.rated(record.against).unwrap_or_else(hand_written);
        let rated = rate(&parent, candidate.version, verdict, record.hands, record.at);
        let mut out = self.made(NetVersion { rated: Some(rated), promoted: record.promote, ..candidate.clone() });
        if record.promote {
            out.in_use = candidate.version;
            out.attempts = 0;
        } else {
            out.attempts = out.attempts.wrapping_add(1);
        }
        out.gates.push(record);
        out
    }

    /// `lastGate`.
    #[must_use]
    pub fn last_gate(&self) -> Option<&GateRecord> {
        self.gates.last()
    }

    /// `encode()`.
    ///
    /// # Errors
    ///
    /// Never: a number that is not finite is written too.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }
}

fn hand_written() -> Rated {
    Rated { version: 0, elo: BASE, low: BASE, high: BASE, parent: None, hands: 0, at: 0 }
}

/// `TrainLadder.decode(text)`: none when it does not read, and then nothing is written over it.
#[must_use]
pub fn decode(text: &str) -> Option<TrainLadder> {
    kotlinx::decode(text, &JSON).ok()
}
