//! A crash that keeps coming back, read off the journal (`docs/improve/a-crash-that-repeats.md`). Not Kotlin's, which
//! keeps every crash and says a pattern to nobody.
//!
//! What is counted is a run, one launch of the app, never an entry: one launch can leave two. A run's place in time is its
//! own start, since the entry of an end the app could not catch is written by the launch after it.

use std::cmp::Reverse;

use crate::kotlin;

use super::crash_entry::{CAUGHT, CrashEntry, GUARD, NATIVE, UNCLEAN};

/// How many runs that ended alike, within [`WITHIN`] of now, are told.
pub const RUNS: usize = 3;
/// A day, in milliseconds: what [`RUNS`] are counted in, how far apart two runs of one stretch may be written down, and how
/// long a pattern told is left alone.
pub const WITHIN: i64 = 24 * HOUR;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

/// `yyyy-MM-dd HH:mm:ss`, as a run's start and every line of its log begin.
const STAMP: usize = 19;

/// One launch that ended in a crash.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The entry that says most about it.
    pub entry: CrashEntry,
    /// When it started, when its stamp reads.
    pub started: Option<i64>,
    /// How long it ran, by the last line of its log.
    pub lasted: Option<i64>,
}

/// A fingerprint's runs, the oldest first. Never empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    runs: Vec<Run>,
}

/// The patterns in a journal's `entries`, the one seen last first. `began` reads a stamp of the log as milliseconds.
#[must_use]
pub fn patterns(entries: &[CrashEntry], began: impl Fn(&str) -> Option<i64>) -> Vec<Pattern> {
    // An end the app could not catch says least: a native report of the same run says where it ended.
    let says = |kind: &str| [CAUGHT, NATIVE, UNCLEAN].iter().position(|k| *k == kind).unwrap_or(usize::MAX);
    let mut kept: Vec<&CrashEntry> = Vec::new();
    for entry in entries.iter().filter(|e| e.kind != GUARD) {
        let same = |k: &&mut &CrashEntry| !kotlin::is_blank(&entry.session) && k.session == entry.session;
        match kept.iter_mut().find(same) {
            Some(k) if says(&entry.kind) < says(&k.kind) => *k = entry,
            Some(_) => {}
            None => kept.push(entry),
        }
    }
    kept.sort_by_key(|e| e.at);
    let mut out: Vec<Pattern> = Vec::new();
    for entry in kept {
        let started = began(&entry.session);
        let stamp = |line: &String| line.get(..STAMP).and_then(&began);
        let ended = entry.log.iter().rev().find_map(stamp);
        let lasted = started.zip(ended).map(|(from, to)| to - from).filter(|ran| *ran >= 0);
        let run = Run { entry: entry.clone(), started, lasted };
        match out.iter_mut().find(|p| p.id() == entry.id) {
            Some(pattern) => pattern.runs.push(run),
            None => out.push(Pattern { runs: vec![run] }),
        }
    }
    out.sort_by_key(|p| Reverse(p.newest().entry.at));
    out
}

/// The first of `patterns` to be told now: [`RUNS`] of its runs were written down within a day of `now`, and it was not
/// told within the last one. `told` holds when each fingerprint last was. Its newest run must be of `version`, the one
/// running now: a crash of the version before may be what this one mends.
#[must_use]
pub fn due<'a>(patterns: &'a [Pattern], told: &[(String, i64)], version: &str, now: i64) -> Option<&'a Pattern> {
    // A clock set back leaves times ahead of now: what was told in the future was not told.
    let quiet =
        |p: &Pattern| told.iter().any(|(id, at)| id == p.id() && (0..WITHIN).contains(&now.saturating_sub(*at)));
    let recent =
        |p: &Pattern| p.runs.iter().filter(|r| now.saturating_sub(r.entry.at).saturating_abs() < WITHIN).count();
    patterns.iter().find(|p| recent(p) >= RUNS && p.newest().entry.version == version && !quiet(p))
}

impl Pattern {
    /// Its fingerprint's id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.newest().entry.id
    }

    /// Its last run.
    ///
    /// # Panics
    ///
    /// Never: a pattern is made of a run.
    #[must_use]
    pub fn newest(&self) -> &Run {
        self.runs.last().expect("a run")
    }

    /// The runs it is in now: back from the newest, until one was written down a day or more after the one before it.
    #[must_use]
    pub fn stretch(&self) -> &[Run] {
        let apart = |w: &[Run]| w[1].entry.at.saturating_sub(w[0].entry.at) >= WITHIN;
        let from = self.runs.windows(2).rposition(apart).map_or(0, |i| i + 1);
        &self.runs[from..]
    }

    /// `17 times in 43 h, about every 2 h 30 min`: this stretch in words. How often is the middle gap between two starts,
    /// so a night the app was closed does not count.
    #[must_use]
    pub fn often(&self) -> String {
        let runs = self.stretch();
        let mut said = if runs.len() == 1 { "once".to_string() } else { format!("{} times", runs.len()) };
        let starts: Vec<i64> = runs.iter().filter_map(|r| r.started).collect();
        // Without every start, a gap would be two.
        if starts.len() < runs.len() || starts.len() < 2 {
            return said;
        }
        let end = starts[starts.len() - 1] + self.newest().lasted.unwrap_or(0);
        said.push_str(&format!(" in {}", span(end - starts[0])));
        let mut gaps: Vec<i64> = starts.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.sort_unstable();
        if gaps.len() > 1 {
            said.push_str(&format!(", about every {}", span(gaps[gaps.len() / 2])));
        }
        said
    }

    /// What the desk says of it at opening.
    #[must_use]
    pub fn words(&self) -> String {
        let (often, id) = (self.often(), self.id());
        match self.newest().entry.kind.as_str() {
            // One fingerprint covers every such end, the PC switched off with the app open among them.
            UNCLEAN => format!(
                "Neue has ended without closing {often}. If you did not switch the computer off, something is ending it. To have it looked at, press Report an issue in Settings and give it this number alone, since that page is public: {id}."
            ),
            _ => format!(
                "Neue has crashed the same way {often}. To have it looked at, press Report an issue in Settings and give it this number alone, since that page is public: {id}."
            ),
        }
    }

    /// Its runs a line each, the newest first: when it started, how long it ran, the version, the page and what ran.
    #[must_use]
    pub fn table(&self) -> Vec<String> {
        let line = |r: &Run| {
            let e = &r.entry;
            let or = |text: &str, none: &str| if kotlin::is_blank(text) { none.to_string() } else { text.to_string() };
            let ran = r.lasted.map_or_else(|| "ran for an unknown time".to_string(), |ms| format!("ran {}", span(ms)));
            let running = if e.running.is_empty() { "nothing noted".to_string() } else { e.running.join("; ") };
            [or(&e.session, "start unknown"), ran, format!("v{}", e.version), or(&e.page, "page unknown"), running]
                .join(" \u{b7} ")
        };
        self.runs.iter().rev().map(line).collect()
    }
}

/// A length of time as a person says it: `40 min`, `2 h 30 min`, `43 h`, `5 days`.
fn span(ms: i64) -> String {
    let minutes = (ms.max(0) + MINUTE / 2) / MINUTE;
    let hours = (minutes + 30) / 60;
    match minutes {
        0 => "under a minute".to_string(),
        1..60 => format!("{minutes} min"),
        // To ten minutes, which is as close as anyone reads "about".
        60..600 => match (minutes + 5) / 10 * 10 {
            m if m % 60 == 0 => format!("{} h", m / 60),
            m => format!("{} h {} min", m / 60, m % 60),
        },
        600..4_320 => format!("{hours} h"),
        _ => format!("{} days", (hours + 12) / 24),
    }
}
