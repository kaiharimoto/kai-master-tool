//! `core/ai/swarm/keep/KeeperCalibration.kt`: how far the person agrees with the advisor, read by code from the journal alone:
//! six classes, only entries the person looked at, the rate from the spot check alone, and a class paused when it falls
//! under the bar or two of its last ten were reversed. No threshold moves by itself.
//!
//! Parity lane: `swarm-journal`.

use std::collections::{HashMap, HashSet};

use super::draft::DraftKind;
use super::keep_journal::{self, JournalEntry, JournalOutcome};
use crate::ai::{distinct_by, first_max, fnv, round_to_int};
use crate::kotlin;
use crate::world::world_stats::wilson_of;

/// `KeeperCalibration.OWN_PLAY`.
pub const OWN_PLAY: &str = "own-play";
/// `KeeperCalibration.OWN_WORDS`.
pub const OWN_WORDS: &str = "own-words";
/// `KeeperCalibration.FIELD`.
pub const FIELD: &str = "field";

/// `KeeperCalibration.Cls`: a class of decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cls {
    /// [`OWN_PLAY`], [`OWN_WORDS`] or [`FIELD`].
    pub area: &'static str,
    /// Whether its drafts read outside the app.
    pub outside: bool,
}

impl Cls {
    /// `id`.
    #[must_use]
    pub fn id(self) -> String {
        format!("{}{}", self.area, if self.outside { "+outside" } else { "" })
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> String {
        let area = match self.area {
            OWN_PLAY => "the deck's own play",
            OWN_WORDS => "the guide's words",
            _ => "the field",
        };
        format!("{area}{}", if self.outside { ", read from outside" } else { "" })
    }
}

const fn class(area: &'static str, outside: bool) -> Cls {
    Cls { area, outside }
}

/// `KeeperCalibration.ALL`: every class, in the order the phone lists them.
pub const ALL: [Cls; 6] = [
    class(OWN_PLAY, false),
    class(OWN_PLAY, true),
    class(OWN_WORDS, false),
    class(OWN_WORDS, true),
    class(FIELD, false),
    class(FIELD, true),
];

/// `KeeperCalibration.of(e)`: a decision's class.
#[must_use]
pub fn of(e: &JournalEntry) -> Cls {
    let kind = DraftKind::of(&e.kind);
    let area = if !kotlin::is_blank(&e.against) || kind == Some(DraftKind::Matchup) {
        FIELD
    } else if matches!(kind, Some(DraftKind::Line | DraftKind::Decision | DraftKind::Card | DraftKind::Ruling)) {
        OWN_PLAY
    } else {
        OWN_WORDS
    };
    class(area, e.outside_sourced())
}

/// `KeeperCalibration.of(id)`.
#[must_use]
pub fn of_id(id: &str) -> Option<Cls> {
    ALL.into_iter().find(|c| c.id() == id)
}

/// `KeeperCalibration.Reading`: how one class reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The class.
    pub cls: Cls,
    /// Agreed among the sampled.
    pub agreed: usize,
    /// How many were sampled.
    pub sampled: usize,
    /// The low end of its range.
    pub low: f64,
    /// The high end.
    pub high: f64,
    /// Of its last ten reviewed, how many were reversed.
    pub reversed_of_ten: usize,
    /// Whether it is paused.
    pub paused: bool,
    /// Why.
    pub why: String,
}

fn pct(x: f64) -> String {
    format!("{} %", round_to_int(x * 100.0))
}

impl Reading {
    /// `words`.
    #[must_use]
    pub fn words(&self) -> String {
        let paused = if self.paused { format!(" — paused: {}", self.why) } else { String::new() };
        let cls = self.cls.words();
        if self.sampled == 0 {
            return format!("{cls}: none checked yet{paused}");
        }
        let range = format!("{}–{}", pct(self.low), pct(self.high));
        format!("{cls}: you agreed with {} of {} checked ({range}){paused}", self.agreed, self.sampled)
    }
}

/// `KeeperCalibration.MIN_SAMPLED`.
pub const MIN_SAMPLED: usize = 10;
/// `KeeperCalibration.LAST`.
pub const LAST: usize = 10;
/// `KeeperCalibration.REVERSALS`.
pub const REVERSALS: usize = 2;
/// `KeeperCalibration.RESUME_RUN`.
pub const RESUME_RUN: usize = 10;
const Z80: f64 = 1.2816;

/// `KeeperCalibration.Review`: what the person did with a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Review {
    /// Agreed, or reversed.
    pub agreed: bool,
    /// Whether it was in a spot check.
    pub sampled: bool,
}

type Reviewed<'a> = (&'a JournalEntry, Review);

/// `KeeperCalibration.read(all, bar, resumed)`: every class against the bar; `resumed` are those the person resumed, each with
/// the journal number it was resumed at.
#[must_use]
pub fn read(all: &[JournalEntry], bar: f64, resumed: &[(String, i32)]) -> Vec<Reading> {
    let every = reviews(all);
    let one = |cls: Cls| {
        let since = resumed.iter().find(|(id, _)| *id == cls.id()).map_or(0, |(_, n)| *n);
        let here = |e: &JournalEntry| e.n > since && of(e) == cls;
        let mine: Vec<Reviewed<'_>> = every.iter().filter(|(e, _)| judges(e) && here(e)).copied().collect();
        let sampled = mine.iter().filter(|(_, r)| r.sampled).count();
        let agreed = mine.iter().filter(|(_, r)| r.sampled && r.agreed).count();
        let (low, high) = wilson_of(agreed, sampled, Z80);
        let mut last = mine.clone();
        last.sort_by_key(|(e, _)| e.n);
        let reversed = last.iter().rev().take(LAST).filter(|(_, r)| !r.agreed).count();
        let holds = every.iter().filter(|(e, _)| e.outcome == JournalOutcome::Held && here(e)).copied();
        let held_run = run_of_agreed_holds(holds.chain(mine));
        let by_rate = sampled >= MIN_SAMPLED && low < bar;
        let paused = (by_rate || reversed >= REVERSALS) && held_run < RESUME_RUN;
        let why = if !paused {
            String::new()
        } else if by_rate {
            format!("fewer than {} of the checked ones agreed", pct(bar))
        } else {
            format!("you reversed {reversed} of its last {LAST}")
        };
        Reading { cls, agreed, sampled, low, high, reversed_of_ten: reversed, paused, why }
    };
    ALL.into_iter().map(one).collect()
}

fn judges(e: &JournalEntry) -> bool {
    by_advisor(e) && e.outcome != JournalOutcome::Held
}

/// `KeeperCalibration.advisorReviews(all)`: the reviews of what a keeper itself kept or undid. A hold asks the person, so
/// deciding one disagrees with nothing.
#[must_use]
pub fn advisor_reviews(all: &[JournalEntry]) -> Vec<(&JournalEntry, Review)> {
    let mut out = reviews(all);
    out.retain(|(e, _)| judges(e));
    out
}

/// `KeeperCalibration.byAdvisor(e)`: a keeper's own decision, neither a reversal nor a wait.
#[must_use]
pub fn by_advisor(e: &JournalEntry) -> bool {
    !e.by.keepers.is_empty()
        && kotlin::is_blank(&e.by.person)
        && e.reverses.is_none()
        && e.agrees.is_none()
        && e.outcome != JournalOutcome::Waiting
}

/// Whether Claude at the desk decided it: for the person, and never their own word on the advisor (B1842).
fn by_claude(e: &JournalEntry) -> bool {
    e.by.person == keep_journal::OPERATOR
}

/// `KeeperCalibration.reviews(all)`: each decision the person looked at, with their final word on it, read down its reversals.
#[must_use]
pub fn reviews(all: &[JournalEntry]) -> Vec<(&JournalEntry, Review)> {
    let mut next: HashMap<i32, &JournalEntry> = HashMap::new();
    let mut agreed: HashMap<i32, bool> = HashMap::new();
    for e in all {
        if let Some(of) = e.reverses {
            let last = next.entry(of).or_insert(e);
            if e.n > last.n {
                *last = e;
            }
        }
        if let Some(of) = e.agrees.filter(|_| !by_claude(e)) {
            *agreed.entry(of).or_insert(false) |= e.sampled;
        }
    }
    let mut ordered: Vec<&JournalEntry> = all.iter().collect();
    ordered.sort_by_key(|e| e.n);
    ordered.retain(|e| e.reverses.is_none() && e.agrees.is_none() && e.outcome != JournalOutcome::Waiting);
    let mut out = Vec::new();
    for e in ordered {
        let agreement = agreed.get(&e.n);
        let mut touched = agreement.is_some();
        let mut sampled = agreement.copied().unwrap_or(false);
        let (mut last, mut word) = (e, e);
        let mut seen = HashSet::new();
        while seen.insert(last.n)
            && let Some(by) = next.get(&last.n)
        {
            last = by;
            if !by_claude(by) {
                touched = true;
                sampled |= by.sampled;
                word = by;
            }
        }
        if touched {
            out.push((e, Review { agreed: word.outcome == e.outcome, sampled }));
        }
    }
    out
}

/// How many held drafts in a row, the newest last, the person agreed should be held: what lifts a pause.
fn run_of_agreed_holds<'a>(reviewed: impl Iterator<Item = Reviewed<'a>>) -> usize {
    let mut reviewed: Vec<Reviewed<'_>> = distinct_by(reviewed, |(e, _)| e.n);
    reviewed.sort_by_key(|(e, _)| e.n);
    let held = |(e, r): &&Reviewed<'_>| e.outcome == JournalOutcome::Held && r.agreed;
    reviewed.iter().rev().take_while(held).count()
}

/// Splitmix's finaliser: the same number for the same input on every device.
fn mix(x: u64) -> u64 {
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn bits(n: i64) -> u64 {
    u64::from_ne_bytes(n.to_ne_bytes())
}

/// `KeeperCalibration.sample(all, campaign, day, k, looked)`: the day's spot check: `k` of the advisor's own decisions, drawn
/// from a seed of the campaign and the day, those judged by the model that wrote them first.
#[must_use]
pub fn sample<'a>(
    all: &'a [JournalEntry],
    campaign: &str,
    day: &str,
    k: usize,
    looked: &[i32],
) -> Vec<&'a JournalEntry> {
    let seed = match fnv(&format!("{campaign}|{day}")) {
        0 => 1,
        h => bits(h),
    };
    let rank = |e: &JournalEntry| {
        let mixed = mix(seed ^ bits(i64::from(e.n)).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        i64::from_ne_bytes(mixed.to_ne_bytes())
    };
    let open = |e: &&JournalEntry| {
        !looked.contains(&e.n) && by_advisor(e) && matches!(e.outcome, JournalOutcome::Kept | JournalOutcome::Undone)
    };
    let mut out: Vec<&JournalEntry> = all.iter().filter(open).collect();
    out.sort_by_key(|e| (!e.same_model, rank(e)));
    out.truncate(k);
    out
}

/// `KeeperCalibration.precedents(all, cls)`: the person's reasons when they reversed decisions of a class.
#[must_use]
pub fn precedents(all: &[JournalEntry], cls: Cls) -> Vec<String> {
    let by_n: HashMap<i32, &JournalEntry> = all.iter().map(|e| (e.n, e)).collect();
    let reverses = |e: &&JournalEntry| e.reverses.and_then(|n| by_n.get(&n)).is_some_and(|r| of(r) == cls);
    all.iter().filter(|e| !kotlin::is_blank(&e.why) && !by_claude(e)).filter(reverses).map(|e| e.why.clone()).collect()
}

/// `KeeperCalibration.heldUp(all, cls, contradicted)`: of the drafts the advisor kept in a class, how many no check has
/// contradicted since, and how many it kept.
#[must_use]
pub fn held_up(all: &[JournalEntry], cls: Cls, contradicted: &[String]) -> (usize, usize) {
    let kept: Vec<&JournalEntry> = keep_journal::standing(all)
        .into_iter()
        .filter(|e| e.outcome == JournalOutcome::Kept && !e.by.keepers.is_empty() && of(e) == cls)
        .collect();
    let stands = |e: &&&JournalEntry| !e.items.iter().any(|i| contradicted.contains(i));
    (kept.iter().filter(stands).count(), kept.len())
}

/// `KeeperCalibration.heldUpAt(all, cls)`: when that last changed: the advisor's keeps of the class, and the person's reversals
/// and agreements of them.
#[must_use]
pub fn held_up_at(all: &[JournalEntry], cls: Cls) -> i64 {
    let decided = keep_journal::decisions(all).filter(|e| !e.by.keepers.is_empty() && of(e) == cls);
    let mine: HashSet<i32> = decided.map(|e| e.n).collect();
    let about = |e: &&JournalEntry| [Some(e.n), e.reverses, e.agrees].into_iter().flatten().any(|n| mine.contains(&n));
    first_max(all.iter().filter(about).map(|e| e.at), |at| *at).unwrap_or(0)
}
