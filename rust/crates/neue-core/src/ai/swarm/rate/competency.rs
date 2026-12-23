//! `core/ai/swarm/rate/Competency.kt`: a part's rating, combined from its readings by code, which rises only on a new reading,
//! and never on words. The sealed exam is no reading.
//!
//! Parity lane: `swarm-rate`.

use crate::ai::{first_max, long_to_double};
use crate::kotlinx_class;

kotlinx_class! {
    /// `Reading`: one measurement toward a part's rating.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Reading {
        /// What it measured.
        "what" => pub what: String,
        /// Its value, 0 to 1.
        "value" => pub value: f64,
        /// The low end of its range.
        "low" => pub low: f64,
        /// The high end.
        "high" => pub high: f64,
        /// How many things it rests on.
        "n" => pub n: i32,
        /// What resolves it.
        "source" => pub source: String,
        /// When.
        "at" => pub at: i64 = 0,
    }
}

/// `Reading.COVERAGE`.
pub const COVERAGE: &str = "coverage";
/// `Reading.CHECKED`.
pub const CHECKED: &str = "checked";
/// `Reading.SERIES`.
pub const SERIES: &str = "series";
/// `Reading.GAMES`.
pub const GAMES: &str = "games";
/// `Reading.MISPLAYS`.
pub const MISPLAYS: &str = "misplays";
/// `Reading.STRESS`.
pub const STRESS: &str = "stress";
/// `Reading.HELD_UP`.
pub const HELD_UP: &str = "held-up";
/// `Reading.TEACH_BACK`.
pub const TEACH_BACK: &str = "teach-back";
/// `Rating.MEASURED`.
pub const MEASURED: &str = "measured";
/// `Rating.ESTIMATE`: the planner's.
pub const ESTIMATE: &str = "estimate";

kotlinx_class! {
    /// `Rating`: a part's competency, a point with its 80 % range, and the readings behind it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Rating {
        /// The part's id.
        "part" => pub part: String,
        /// The low end.
        "low" => pub low: f64,
        /// The point.
        "point" => pub point: f64,
        /// The high end.
        "high" => pub high: f64,
        /// [`MEASURED`] or [`ESTIMATE`].
        "kind" => pub kind: String = ESTIMATE.to_string(),
        /// What it rests on.
        "readings" => pub readings: Vec<Reading> = Vec::new(),
        /// When.
        "at" => pub at: i64 = 0,
        /// The planner's words on it, which move nothing once it is measured.
        "note" => pub note: String = String::new(),
    }
}

/// `Competency.ESTIMATE_HALF`: an estimate's range is never narrower than this either side.
pub const ESTIMATE_HALF: f64 = 0.25;
/// `Competency.ESTIMATE_CAP`: nor its point above this.
pub const ESTIMATE_CAP: f64 = 0.5;

fn mean(readings: &[&Reading]) -> Option<f64> {
    if readings.is_empty() {
        return None;
    }
    let sum = readings.iter().fold(0.0, |s, r| s + r.value * f64::from(r.n));
    Some(sum / long_to_double(i64::from(readings.iter().fold(0_i32, |s, r| s.wrapping_add(r.n)))))
}

/// `Competency.combine(part, readings, now, estimate)`: the lower of coverage and the weighted mean of the rest, its range the
/// widest of what it rests on; the planner's estimate only where nothing is measured, capped and wide.
#[must_use]
pub fn combine(part: &str, readings: &[Reading], now: i64, estimate: Option<(f64, &str)>) -> Rating {
    let rated = |low: f64, point: f64, high: f64, kind: &str, readings: Vec<Reading>, note: &str| Rating {
        part: part.to_string(),
        low,
        point,
        high,
        kind: kind.to_string(),
        readings,
        at: now,
        note: note.to_string(),
    };
    let measured: Vec<Reading> = readings.iter().filter(|r| r.n > 0).cloned().collect();
    if measured.is_empty() {
        let Some((value, note)) = estimate else { return rated(0.0, 0.0, 1.0, ESTIMATE, measured, "") };
        let p = value.clamp(0.0, ESTIMATE_CAP);
        return rated((p - ESTIMATE_HALF).max(0.0), p, (p + ESTIMATE_HALF).min(1.0), ESTIMATE, measured, note);
    }
    let (coverage, rest): (Vec<&Reading>, Vec<&Reading>) = measured.iter().partition(|r| r.what == COVERAGE);
    let covered = first_max(coverage, |r| r.at).map(|r| r.value);
    let point = covered.into_iter().chain(mean(&rest)).reduce(f64::min).unwrap_or(0.0);
    let low = measured.iter().fold(point, |low, r| low.min(r.low));
    let high = measured.iter().fold(point, |high, r| high.max(r.high));
    let note = estimate.map_or("", |(_, note)| note);
    rated(low.clamp(0.0, 1.0), point.clamp(0.0, 1.0), high.clamp(0.0, 1.0), MEASURED, measured, note)
}

/// `Competency.next(prev, part, readings, now, estimate)`: with no reading newer than the last rating, never above it.
#[must_use]
pub fn next(
    prev: Option<&Rating>,
    part: &str,
    readings: &[Reading],
    now: i64,
    estimate: Option<(f64, &str)>,
) -> Rating {
    let r = combine(part, readings, now, estimate);
    let Some(prev) = prev else { return r };
    if readings.iter().any(|x| x.at > prev.at) || r.point <= prev.point {
        return r;
    }
    Rating { low: r.low.min(prev.low), point: prev.point, high: r.high.min(prev.high).max(prev.point), ..r }
}

/// `Competency.Readiness`: "can kai play it from the guide".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Readiness {
    /// Every target is in the guide.
    pub covered: bool,
    /// Every claim it cites is kept and checked.
    pub grounded: bool,
    /// A teach-back has passed.
    pub followable: bool,
}

impl Readiness {
    /// `ready`.
    #[must_use]
    pub fn ready(self) -> bool {
        self.covered && self.grounded && self.followable
    }

    /// `missing`.
    #[must_use]
    pub fn missing(self) -> Vec<&'static str> {
        [
            (self.covered, "not every target is in the guide"),
            (self.grounded, "not every claim it cites is kept and checked"),
            (self.followable, "a teach-back has not passed"),
        ]
        .into_iter()
        .filter(|(has, _)| !has)
        .map(|(_, why)| why)
        .collect()
    }
}

/// `Competency.readiness(r, covered, grounded, teachBackPassed)`: an estimate is never ready.
#[must_use]
pub fn readiness(r: &Rating, covered: bool, grounded: bool, teach_back_passed: bool) -> Readiness {
    let measured = r.kind != ESTIMATE;
    Readiness {
        covered: measured && covered,
        grounded: measured && grounded,
        followable: measured && teach_back_passed,
    }
}
