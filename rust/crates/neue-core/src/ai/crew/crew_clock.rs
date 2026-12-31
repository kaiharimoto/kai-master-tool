//! `core/ai/crew/CrewClock.kt`: a crew's working time, folded from its log: the clock a minutes budget counts. It runs
//! while the root answers or a task works; not while the app is closed, the crew is parked on the budget's question, or a
//! task waits on the person.
//!
//! Parity lane: `crew-log`.

use std::collections::BTreeMap;

use super::crew_log::{self, CrewEntry, ROOT};

/// `CrewClock.CLOSED`: the words of a mark closing what the app left open.
pub const CLOSED: &str = "The app closed here.";
/// `CrewClock.CLOSED_BEFORE`: a task cancelled as the crew was opened again, never begun.
pub const CLOSED_BEFORE: &str = "The app closed before it began.";

/// `CrewClock.LEAPT`: the words of a mark that the computer's clock went by more than time did since the entry before it.
pub const LEAPT: &str = "The clock leapt: the computer slept, or its clock was set.";
/// `CrewClock.LEAP_MS`: how long without a look the computer was asleep, as the Lounge's door reads it.
pub const LEAP_MS: i64 = 30_000;

/// From a millisecond, up to and not including another.
type Span = (i64, i64);

/// Spans under way, and those that are over, by who.
#[derive(Default)]
struct Spans<'a> {
    open: BTreeMap<&'a str, i64>,
    over: BTreeMap<&'a str, Vec<Span>>,
}

impl<'a> Spans<'a> {
    fn begin(&mut self, id: &'a str, at: i64) {
        self.open.entry(id).or_insert(at);
    }

    /// The open span ends at `end` of its beginning.
    fn end(&mut self, id: &'a str, end: impl Fn(i64) -> i64) {
        if let Some(from) = self.open.remove(id) {
            let to = end(from);
            if to > from {
                self.over.entry(id).or_default().push((from, to));
            }
        }
    }
}

/// `CrewClock.worked(entries, now, live)`: the milliseconds worked. A span left open ends now when the crew is live, else
/// at the log's last sign of life.
#[must_use]
pub fn worked(entries: &[CrewEntry], now: i64, live: bool) -> i64 {
    if !entries.iter().any(leapt) {
        return counted(entries, now, live);
    }
    // From each leap on, every time is told as the clock would have gone without it.
    let mut even = entries.to_vec();
    let mut by = 0_i64;
    for (i, e) in even.iter_mut().enumerate() {
        if leapt(&entries[i])
            && let Some(before) = i.checked_sub(1)
        {
            by = by.wrapping_add(entries[i].at.wrapping_sub(entries[before].at));
        }
        e.at = e.at.wrapping_sub(by);
    }
    counted(&even, now.wrapping_sub(by), live)
}

/// `CrewClock.leapt(e)`: a mark that the computer slept, or its clock was set. That much is taken off every time after it.
#[must_use]
pub fn leapt(e: &CrewEntry) -> bool {
    e.kind == crew_log::ALIVE && e.text == LEAPT
}

fn counted(entries: &[CrewEntry], now: i64, live: bool) -> i64 {
    let mut works = Spans::default();
    let mut waits = Spans::default();
    let mut parks = Spans::default();
    // The log's last sign of life so far: a mark made on reopening, with a span still open, means the app closed after it.
    let mut alive = 0_i64;
    for e in entries {
        let closing = closes(e);
        let last = |from: i64| from.max(alive);
        // A mark made as the crew was opened again closes at the last sign of life, not at the mark.
        let end = |from: i64| if closing { from.max(alive) } else { e.at };
        let from = e.from.as_str();
        match e.kind.as_str() {
            crew_log::STARTED => works.begin(from, e.at),
            crew_log::RESUMED => {
                works.end(from, last);
                waits.end(from, last);
                works.begin(from, e.at);
            }
            crew_log::ENDED => {
                works.end(from, end);
                waits.end(from, end);
            }
            crew_log::WAITING => waits.begin(from, e.at),
            // Written by the person or the app for the task named in `to`.
            crew_log::ANSWERED => waits.end(if e.to.is_empty() { from } else { &e.to }, |_| e.at),
            // The root counts as a task does: its turns, less the time it waits on its agents.
            crew_log::ROOT_BUSY => {
                works.end(ROOT, last);
                waits.end(ROOT, last);
                works.begin(ROOT, e.at);
            }
            crew_log::ROOT_IDLE => {
                works.end(ROOT, end);
                waits.end(ROOT, end);
            }
            crew_log::ROOT_WAITING => waits.begin(ROOT, e.at),
            crew_log::ROOT_WOKE => waits.end(ROOT, |_| e.at),
            crew_log::BUDGET if e.state.as_deref() == Some(crew_log::ASKED) => parks.begin(ROOT, e.at),
            // A question is over only after it was asked, even when its answer's mark closes it earlier.
            crew_log::BUDGET => parks.end(ROOT, |from| if e.at > from { end(from) } else { from }),
            _ => {}
        }
        if !closing && e.kind != crew_log::RESUMED {
            alive = alive.max(e.at);
        }
    }
    let end = if live { now } else { alive };
    for spans in [&mut works, &mut waits, &mut parks] {
        for id in spans.open.keys().copied().collect::<Vec<_>>() {
            spans.end(id, |_| end);
        }
    }
    let working =
        works.over.iter().flat_map(|(id, spans)| minus(spans.clone(), waits.over.get(id).cloned().unwrap_or_default()));
    let parked = parks.over.into_values().flatten().collect();
    minus(union(working.collect()), parked).iter().map(|(from, to)| to.wrapping_sub(*from)).fold(0, i64::wrapping_add)
}

/// `CrewClock.closes(e)`: a mark written when the crew was opened again, and no sign of life.
#[must_use]
pub fn closes(e: &CrewEntry) -> bool {
    e.text == CLOSED
        || e.text == CLOSED_BEFORE
        || (e.kind == crew_log::ENDED && e.state.as_deref() == Some(crew_log::STOPPED))
}

/// When a log that was left last gave a sign of life. The last in its order and not the latest: a clock that was set back is so
/// never read as time worked.
pub(super) fn last_alive(entries: &[CrewEntry]) -> Option<i64> {
    entries.iter().rev().find(|e| !closes(e) && e.kind != crew_log::RESUMED).map(|e| e.at)
}

fn union(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|(from, _)| *from);
    let mut out: Vec<Span> = Vec::new();
    for (from, to) in spans {
        match out.last_mut() {
            Some((_, last)) if from <= *last => *last = to.max(*last),
            _ => out.push((from, to)),
        }
    }
    out
}

fn minus(spans: Vec<Span>, cut: Vec<Span>) -> Vec<Span> {
    union(cut).into_iter().fold(spans, |left, (from, to)| {
        left.into_iter().flat_map(|(a, b)| [(a, b.min(from)), (a.max(to), b)]).filter(|(a, b)| a < b).collect()
    })
}
