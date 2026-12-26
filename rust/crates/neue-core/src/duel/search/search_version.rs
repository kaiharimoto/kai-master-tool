//! `core/duel/search/SearchVersion.kt`: a version of the app's own search, what it values a turn's end by, the chance
//! it gives the other seat of keeping a live answer, and the version it was made from. v0 and v1 are built in; a
//! tuned or proposed version is a file. What a version is, its file and how the ladder picks one are here, with the
//! tuning's steps (`ValueTuning`); a way in words is [`super::search_words`]'s, and Ai's proposals (`ValueProposal`) are
//! [`super::value_proposal`]'s.
//!
//! Parity lanes: `search-versions`, `ladder-book`.

use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

use super::super::matches::match_table;
use super::turn_value::ValueWeights;
use super::worlds::HOLD_BACK;

kotlinx_class! {
    /// `GateRecord`: what the gate decided for a version against its parent.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GateRecord {
        /// `wins`.
        "wins" => pub wins: i32,
        /// `losses`.
        "losses" => pub losses: i32,
        /// `ties`.
        "ties" => pub ties: i32,
        /// `p`.
        "p" => pub p: f64,
        /// `bar`.
        "bar" => pub bar: f64,
        /// `pass`.
        "pass" => pub pass: bool,
        /// `bench`.
        "bench" => pub bench: String = String::new(),
        /// `at`.
        "at" => pub at: i64 = 0,
        /// Not Kotlin's: how the games it was won by were played (`match_table::PAIRING`); absent, before the mends of B1069's day.
        "pairing" => pub pairing: i32 = 2,
    }
}

impl GateRecord {
    /// Whether its games were played as games are now.
    #[must_use]
    pub fn current(&self) -> bool {
        self.pairing == match_table::PAIRING
    }
}

kotlinx_class! {
    /// `SearchVersion`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SearchVersion {
        /// `n`.
        "n" => pub n: i32,
        /// `weights`.
        "weights" => pub weights: ValueWeights = ValueWeights::default(),
        /// `hold`.
        "hold" => pub hold: f64 = HOLD_BACK,
        /// `chance`.
        "chance" => pub chance: bool = false,
        /// `parent`.
        "parent" => pub parent: Option<i32> = None,
        /// `source`.
        "source" => pub source: String = BUILT_IN.to_string(),
        /// `step`.
        "step" => pub step: Option<String> = None,
        /// `note`.
        "note" => pub note: String = String::new(),
        /// `verdict`.
        "verdict" => pub verdict: Option<GateRecord> = None,
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `ties`: how equal regrets are told apart.
        "ties" => pub ties: String = String::new(),
    }
}

/// `SearchVersions.json`.
const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `SearchVersions.FOLDER`: under the duel's own folder.
pub const FOLDER: &str = "search";

/// `SearchVersions.file(n)`.
#[must_use]
pub fn file(n: i32) -> String {
    format!("value-{n}.json")
}

/// `SearchVersions.encode(v)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn encode(v: &SearchVersion) -> Result<String, Failure> {
    kotlinx::encode(v, &JSON)
}

/// `SearchVersions.decode(text)`: a file that does not read is no version.
#[must_use]
pub fn decode(text: &str) -> Option<SearchVersion> {
    kotlinx::decode(text, &JSON).ok()
}

impl SearchVersion {
    /// `SearchVersion(n)`: every other field at its default.
    #[must_use]
    pub fn new(n: i32) -> Self {
        Self {
            n,
            weights: ValueWeights::default(),
            hold: HOLD_BACK,
            chance: false,
            parent: None,
            source: BUILT_IN.to_string(),
            step: None,
            note: String::new(),
            verdict: None,
            at: 0,
            ties: String::new(),
        }
    }

    /// Whether it passed its gate by games played under earlier rules: it stays in use, and is asked again once the ladder has
    /// played its deals anew.
    #[must_use]
    pub fn won_under_earlier_rules(&self) -> bool {
        self.verdict.as_ref().is_some_and(|v| v.pass && !v.current())
    }

    /// `name`: "search-v1".
    #[must_use]
    pub fn name(&self) -> String {
        super::search_player::name(self.n)
    }
}

/// `BUILT_IN`.
pub const BUILT_IN: &str = "built-in";
/// `TUNED`.
pub const TUNED: &str = "tuned";
/// `PROPOSED`.
pub const PROPOSED: &str = "proposed";
/// `CANONICAL`: ties broken by a canonical key.
pub const CANONICAL: &str = "canonical";

/// `SearchVersions.V0`: the weights as written, the other seat answering knowing everything.
#[must_use]
pub fn v0() -> SearchVersion {
    SearchVersion::new(0)
}

/// `SearchVersions.V1`: the other seat's answers as chance.
#[must_use]
pub fn v1() -> SearchVersion {
    SearchVersion {
        chance: true,
        parent: Some(0),
        note: "the other seat's answers as chance".to_string(),
        ..SearchVersion::new(1)
    }
}

/// `SearchVersions.builtIn`.
#[must_use]
pub fn built_in() -> Vec<SearchVersion> {
    vec![v0(), v1()]
}

/// `SearchVersions.all(files)`: the built-in ones, then the files by number, a file never replacing a built-in number.
#[must_use]
pub fn all(files: &[SearchVersion]) -> Vec<SearchVersion> {
    let mut out = built_in();
    let mut rest: Vec<SearchVersion> = Vec::new();
    for f in files {
        if out.iter().any(|b| b.n == f.n) || rest.iter().any(|r| r.n == f.n) {
            continue;
        }
        rest.push(f.clone());
    }
    rest.sort_by_key(|v| v.n);
    out.extend(rest);
    out
}

/// `SearchVersions.inUse(all)`: the newest that passed its gate, else v0.
#[must_use]
pub fn in_use(all: &[SearchVersion]) -> SearchVersion {
    let mut out: Option<&SearchVersion> = None;
    for v in all.iter().filter(|v| v.verdict.as_ref().is_some_and(|r| r.pass)) {
        if out.is_none_or(|o| v.n > o.n) {
            out = Some(v);
        }
    }
    out.cloned().unwrap_or_else(v0)
}

/// `SearchVersions.canonicalTies(from, n, at)`: `from` with Regret's ties broken by a canonical key.
#[must_use]
pub fn canonical_ties(from: &SearchVersion, n: i32, at: i64) -> SearchVersion {
    SearchVersion {
        weights: from.weights,
        hold: from.hold,
        chance: from.chance,
        parent: Some(from.n),
        source: PROPOSED.to_string(),
        note: "Regret's ties broken by a canonical key (W.5c)".to_string(),
        at,
        ties: CANONICAL.to_string(),
        ..SearchVersion::new(n)
    }
}

/// `SearchVersions.next(all)`: the number the next version takes.
#[must_use]
pub fn next(all: &[SearchVersion]) -> i32 {
    all.iter().map(|v| v.n).max().unwrap_or(0) + 1
}

/// `SearchVersions.attempts(v, all)`: how many candidates `v`'s gate shares its 5 % with.
#[must_use]
pub fn attempts(v: &SearchVersion, all: &[SearchVersion]) -> i32 {
    let last =
        all.iter().filter(|x| x.n < v.n && x.verdict.as_ref().is_some_and(|r| r.pass)).map(|x| x.n).max().unwrap_or(0);
    i32::try_from(all.iter().filter(|x| ((last + 1)..=v.n).contains(&x.n) && x.parent.is_some()).count())
        .expect("a few versions")
}

/// `ValueTuning.coordinates`: every value weight, then the hold, in the order they are tried.
pub const COORDINATES: [&str; 11] = [
    "interruptions",
    "negates",
    "bodies",
    "set",
    "hand",
    "handTraps",
    "damage",
    "taken",
    "theirBodies",
    "theirInterruptions",
    "hold",
];

/// `ValueTuning.UP`.
pub const UP: f64 = 1.5;
/// `ValueTuning.DOWN`.
pub const DOWN: f64 = 2.0 / 3.0;
/// `ValueTuning.HOLD_STEP`.
pub const HOLD_STEP: f64 = 0.1;

/// `ValueTuning.steps()`: each coordinate up, then down.
#[must_use]
pub fn steps() -> Vec<String> {
    COORDINATES.iter().flat_map(|c| [format!("{c} up"), format!("{c} down")]).collect()
}

/// `ValueTuning.next(all, at)`: the version in use with the first step not yet tried from it.
#[must_use]
pub fn tuning_next(all: &[SearchVersion], at: i64) -> Option<SearchVersion> {
    let from = in_use(all);
    let tried: Vec<String> =
        all.iter().filter(|v| v.parent == Some(from.n) && v.source == TUNED).filter_map(|v| v.step.clone()).collect();
    let step = steps().into_iter().find(|s| !tried.contains(s))?;
    Some(apply(&from, &step, next(all), at))
}

/// Kotlin's `Double.roundToInt()`: Java's `Math.round`, `floor(x + 1/2)` taken exactly, held to an `Int`.
pub(crate) fn round_to_int(x: f64) -> i32 {
    if x > f64::from(i32::MAX) {
        return i32::MAX;
    }
    if x < f64::from(i32::MIN) {
        return i32::MIN;
    }
    let bits = x.to_bits().cast_signed();
    let biased = (bits & 0x7ff0_0000_0000_0000) >> 52;
    let shift = 1074 - biased;
    if shift & -64 == 0 {
        let magnitude = (bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
        let signed = if bits < 0 { -magnitude } else { magnitude };
        return i32::try_from(((signed >> shift) + 1) >> 1).expect("within an Int");
    }
    // Under a 4096th: what Java leaves to `(long) x`.
    0
}

/// `ValueTuning.apply(from, step, n, at)`: `from` moved one step ("damage up"), as version `n`.
#[must_use]
pub fn apply(from: &SearchVersion, step: &str, n: i32, at: i64) -> SearchVersion {
    let mut parts = step.split(' ');
    let what = parts.next().unwrap_or("");
    let way = parts.next().unwrap_or("up");
    let f = if way == "up" { UP } else { DOWN };
    let r = |x: f64| f64::from(round_to_int(x * f * 1000.0)) / 1000.0;
    let mut w = from.weights;
    match what {
        "interruptions" => w.interruptions = r(w.interruptions),
        "negates" => w.negates = r(w.negates),
        "bodies" => w.bodies = r(w.bodies),
        "set" => w.set = r(w.set),
        "hand" => w.hand = r(w.hand),
        "handTraps" => w.hand_traps = r(w.hand_traps),
        "damage" => w.damage = r(w.damage),
        "taken" => w.taken = r(w.taken),
        "theirBodies" => w.their_bodies = r(w.their_bodies),
        "theirInterruptions" => w.their_interruptions = r(w.their_interruptions),
        _ => {}
    }
    w.version = n;
    let hold = if what == "hold" {
        (from.hold + if way == "up" { HOLD_STEP } else { -HOLD_STEP }).clamp(0.05, 0.95)
    } else {
        from.hold
    };
    SearchVersion {
        weights: w,
        hold: f64::from(round_to_int(hold * 1000.0)) / 1000.0,
        chance: from.chance,
        parent: Some(from.n),
        source: TUNED.to_string(),
        step: Some(step.to_string()),
        note: format!("v{} with {step}", from.n),
        at,
        ..SearchVersion::new(n)
    }
}
