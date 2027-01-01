//! A crash that keeps coming back (improvements 24 and 27): how often, when the person is told of it, and what its entries say side by side.
//! Kotlin keeps each crash and says nothing of the many. Computed from the journal, never stored.

use std::fmt::Write as _;

use super::crash_entry::{CrashEntry, GUARD};
use crate::kotlin;

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
/// How long back a crash is counted with the others of its kind, and how long the person is not told of that kind again.
const SPAN_MS: i64 = 24 * HOUR_MS;
/// So many within that time are a crash that keeps coming back.
const TIMES: usize = 3;
/// The most entries that [`side_by_side`] sets out.
pub const ROWS: usize = 20;

/// A crash that came back, to be told of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Again {
    /// How often within [`SPAN_MS`], the last one with them.
    pub times: usize,
    /// When the first of those was.
    pub since: i64,
}

/// `2 h 30 m`, `40 m`, `6 days`.
fn span(ms: i64) -> String {
    let minutes = ms.max(0) / MINUTE_MS;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} m"),
        (h, _) if h >= 96 => format!("{} days", h / 24),
        (h, 0) => format!("{h} h"),
        (h, m) if h < 10 => format!("{h} h {m} m"),
        (h, _) => format!("{h} h"),
    }
}

/// How often a crash came that came at `times`, in any order: "17 in 43 h, about every 2 h 41 m". None for fewer than [`TIMES`].
#[must_use]
pub fn pattern(times: &[i64]) -> Option<String> {
    if times.len() < TIMES {
        return None;
    }
    let whole = times.iter().max()?.saturating_sub(*times.iter().min()?);
    let gaps = i64::try_from(times.len() - 1).ok()?;
    Some(format!("{} in {}, about every {}", times.len(), span(whole), span(whole / gaps)))
}

/// Whether the person is to be told, as the app starts after the run that began at `session`, that its crash keeps coming back: the last
/// [`TIMES`] of its kind or more within [`SPAN_MS`], and none of that kind told of within that time. That is read off the journal as well,
/// for every crash is followed by a start.
#[must_use]
pub fn again(entries: &[CrashEntry], session: &str) -> Option<Again> {
    let crashes = || entries.iter().filter(|e| e.kind != GUARD);
    // Of two of one moment either may be the last: the one of that run is, whatever order the folder gives them in.
    let last = crashes().filter(|e| e.session == session).max_by_key(|e| e.at)?;
    if crashes().any(|e| e.at > last.at) {
        return None;
    }
    let mut times: Vec<i64> = crashes().filter(|e| e.id == last.id).map(|e| e.at).collect();
    times.sort_unstable();
    let mut told: Option<i64> = None;
    let mut found = None;
    for (n, at) in times.iter().enumerate() {
        let within: Vec<i64> = times[..=n].iter().copied().filter(|t| at.saturating_sub(*t) < SPAN_MS).collect();
        let due = within.len() >= TIMES && told.is_none_or(|told| at.saturating_sub(told) >= SPAN_MS);
        found = due.then(|| Again { times: within.len(), since: within[0] });
        if due {
            told = Some(*at);
        }
    }
    found
}

/// The entries of one kind of crash side by side, the newest first: when, the version, how long the app had run, its memory in the log's last
/// minute, the page and what ran. `began` reads a stamp that an entry holds, its session or what a line of its log begins with, and `when`
/// says a moment.
#[must_use]
pub fn side_by_side(
    entries: &[&CrashEntry],
    began: impl Fn(&CrashEntry, &str) -> Option<i64>,
    when: impl Fn(i64) -> String,
) -> String {
    let mut out = String::new();
    for e in entries.iter().take(ROWS) {
        let stamp = |line: &str| line.get(..19).and_then(|stamp| began(e, stamp));
        let end = e.log.iter().rev().find_map(|line| stamp(line)).unwrap_or(e.at);
        let ran = began(e, &e.session).map_or_else(|| "?".to_string(), |from| span(end.saturating_sub(from)));
        let minute = e.log.iter().rev().find_map(|line| line.split_once("process ")).map(|(_, said)| said);
        let memory = minute.and_then(|said| said.split(" \u{b7} ").next()).unwrap_or("memory not said");
        let page = minute.and_then(|said| said.split(" \u{b7} ").find_map(|part| part.strip_prefix("page: ")));
        let page = if kotlin::is_blank(&e.page) { page.unwrap_or("?") } else { &e.page };
        let _ =
            write!(out, "- {} \u{b7} v{} \u{b7} up {ran} \u{b7} {memory} \u{b7} page {page}", when(e.at), e.version);
        if !e.running.is_empty() {
            let _ = write!(out, " \u{b7} ran: {}", e.running.join("; "));
        }
        out.push('\n');
    }
    if entries.len() > ROWS {
        let _ = writeln!(out, "(and {} older)", entries.len() - ROWS);
    }
    out
}
