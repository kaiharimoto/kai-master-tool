//! `core/ai/feedback/Feedback.kt`: the person's good, not good or not now on what the loop made, `ai/feedback.jsonl`, a
//! line a tap, append-only. Ground truth the loop is graded by, so it is the person's alone: no tool, action or operator
//! path writes it, and nothing here does more than keep what a tap says.
//!
//! Parity lane: `ai-predict`.

use crate::ai::{distinct_by, first_max};
use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

/// `Feedback.FILE`.
pub const FILE: &str = "feedback.jsonl";
/// `Feedback.GOOD`.
pub const GOOD: &str = "good";
/// `Feedback.NOT_GOOD`.
pub const NOT_GOOD: &str = "not_good";
/// `Feedback.NOT_NOW`.
pub const NOT_NOW: &str = "not_now";
/// `Feedback.KINDS`.
pub const KINDS: &[&str] = &[GOOD, NOT_GOOD, NOT_NOW];
/// `Feedback.DESK`: where a tap at the desk was given.
pub const DESK: &str = "desk";
/// `Feedback.QUIET_DAYS`: with no tap for this many days, the loop is held to fixes and measurement.
pub const QUIET_DAYS: i64 = 7;

const DAY_MS: i64 = 24 * 3_600_000;

/// `Feedback.json`.
const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// `Tap`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Tap {
        /// `id`: the device's id, the time and a counter.
        "id" => pub id: String,
        /// `at`.
        "at" => pub at: i64,
        /// `target`: what it is on ([`crew`], [`swarm`]).
        "target" => pub target: String,
        /// `kind`: one of [`KINDS`].
        "kind" => pub kind: String,
        /// `via`: where it was given.
        "via" => pub via: String = DESK.to_string(),
    }
}

/// `Feedback.crew(conversation, n)`: a crew's write.
#[must_use]
pub fn crew(conversation: &str, n: i32) -> String {
    format!("crew:{conversation}/{n}")
}

/// `Feedback.swarm(campaign, n)`: a Heavy Swarm decision.
#[must_use]
pub fn swarm(campaign: &str, n: i32) -> String {
    format!("swarm:{campaign}/{n}")
}

/// `Feedback.known(target)`: whether it names something a tap may be on.
#[must_use]
pub fn known(target: &str) -> bool {
    let n = target.rsplit_once('/').map_or(target, |(_, n)| n);
    ["crew:", "swarm:"].iter().any(|p| target.starts_with(p))
        && kotlin::to_int_or_null(n).is_some_and(|n| n > 0)
        && kotlin::length(target) <= 300
        && !target.contains(['\n', '\r'])
}

/// `Feedback.line(t)`.
#[must_use]
pub fn line(t: &Tap) -> String {
    kotlinx::encode(t, &JSON).unwrap_or_default()
}

/// `Feedback.read(text)`: every tap the text holds; a line that cannot be read, or of a kind or target not known here,
/// is passed by.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<Tap> {
    kotlin::lines(text.unwrap_or_default())
        .into_iter()
        .filter(|l| !kotlin::is_blank(l))
        .filter_map(|l| kotlinx::decode::<Tap>(l, &JSON).ok())
        .filter(|t| KINDS.contains(&t.kind.as_str()) && known(&t.target))
        .collect()
}

/// `Feedback.passedBy(text)`: the lines [`read`] passes by, as they stand: a newer app's, or one cut off. Whoever writes the file
/// again keeps them.
#[must_use]
pub fn passed_by(text: Option<&str>) -> Vec<String> {
    let lines = kotlin::lines(text.unwrap_or_default()).into_iter();
    lines.filter(|l| !kotlin::is_blank(l) && read(Some(l)).is_empty()).map(ToString::to_string).collect()
}

/// `Feedback.merge(mine, theirs)`: both sides' taps, each once by id, oldest first.
#[must_use]
pub fn merge(mine: &[Tap], theirs: &[Tap]) -> Vec<Tap> {
    let mut all = distinct_by(mine.iter().chain(theirs).cloned(), |t| t.id.clone());
    all.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| kotlin::compare(&a.id, &b.id)));
    all
}

/// `Feedback.write(taps)`: a line each.
#[must_use]
pub fn write(taps: &[Tap]) -> String {
    taps.iter().map(|t| line(t) + "\n").collect()
}

/// `Feedback.latest(taps)`: the person's word on each target, the newest tap there.
#[must_use]
pub fn latest(taps: &[Tap]) -> Vec<(String, Tap)> {
    let mut by: Vec<(String, Tap)> = Vec::new();
    for t in taps {
        match by.iter_mut().find(|(target, _)| *target == t.target) {
            Some((_, held)) => {
                if held.at.cmp(&t.at).then_with(|| kotlin::compare(&held.id, &t.id)).is_lt() {
                    *held = t.clone();
                }
            }
            None => by.push((t.target.clone(), t.clone())),
        }
    }
    by
}

/// `Feedback.quietDays(taps, now)`: whole days since the newest tap; none when there has never been one.
#[must_use]
pub fn quiet_days(taps: &[Tap], now: i64) -> Option<i64> {
    first_max(taps, |t| t.at).map(|t| now.wrapping_sub(t.at).max(0) / DAY_MS)
}

/// `Feedback.held(taps, now)`: whether the loop is held to fixes and measurement.
#[must_use]
pub fn held(taps: &[Tap], now: i64) -> bool {
    quiet_days(taps, now).is_none_or(|d| d >= QUIET_DAYS)
}

/// `Feedback.digest(taps, from, to)`: the digest's line.
#[must_use]
pub fn digest(taps: &[Tap], from: i64, to: i64) -> String {
    let window: Vec<&Tap> = taps.iter().filter(|t| (from..=to).contains(&t.at)).collect();
    let mut out = "Feedback: ".to_string();
    if window.is_empty() {
        out += "no tap in the window";
    } else {
        let of = |kind: &str| window.iter().filter(|t| t.kind == kind).count();
        let (n, s) = (window.len(), if window.len() == 1 { "" } else { "s" });
        let (good, not_good, not_now) = (of(GOOD), of(NOT_GOOD), of(NOT_NOW));
        out += &format!("{n} tap{s} (good {good}, not good {not_good}, not now {not_now})");
    }
    if held(taps, to) {
        let hold = "hold the loop to fixes and measurement, no new directions (AUTONOMY A14)";
        out += &match quiet_days(taps, to) {
            None => format!(". The owner has never tapped feedback: {hold}"),
            Some(quiet) => format!(". No word from the owner for {quiet} days: {hold}"),
        };
    }
    out + ". [ai/feedback.jsonl]"
}

/// `Feedback.report(taps, now, day, most)`: the person's word on each target, newest first.
#[must_use]
pub fn report(taps: &[Tap], now: i64, day: impl Fn(i64) -> String, most: usize) -> String {
    let month = digest(taps, now - 30 * DAY_MS, now);
    let mut out = format!("The last 30 days: {}\n", month.strip_prefix("Feedback: ").unwrap_or(&month));
    let mut latest = latest(taps);
    latest.sort_by_key(|(_, t)| std::cmp::Reverse(t.at));
    for (_, t) in latest.iter().take(most) {
        let word = match t.kind.as_str() {
            GOOD => "good",
            NOT_GOOD => "not good",
            NOT_NOW => "not now",
            _ => "null",
        };
        out += &format!("- {}: {word} ({}, {})\n", t.target, day(t.at), t.via);
    }
    kotlin::trim_end(&out).to_string()
}
