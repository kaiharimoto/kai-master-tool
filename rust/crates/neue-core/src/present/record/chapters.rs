//! `core/present/record/Chapters.kt`: a video's chapters read off when each slide came up, in the shape `YouTube` takes:
//! the first at 0:00, at least three, each at least ten seconds.
//!
//! Parity lane: `take-log`.

use crate::kotlin;
use crate::present::play::present_show::section_starts;
use crate::present::present_model::Presentation;
use crate::present::record::take::{self, TakeEvent};
use crate::present::{at, not_blank, slide_layouts};

/// `MIN_MS`: the shortest a chapter runs.
pub const MIN_MS: i64 = 10_000;
/// `MIN_COUNT`: the fewest there are.
pub const MIN_COUNT: usize = 3;

/// `Chapter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    /// When it begins.
    pub at_ms: i64,
    /// Its title.
    pub title: String,
}

/// `of(p, events, durationMs)`: none when the take cannot make three.
#[must_use]
pub fn of(p: &Presentation, events: &[TakeEvent], duration_ms: i64) -> Vec<Chapter> {
    // A profile has its own parts: the one a take is in is its chapter, entered halfway or not, and only once in a row.
    let sections = if p.profile.is_some() { section_starts(p) } else { Vec::new() };
    let mut last = None;
    let titled = |(at_ms, i): (i64, i32)| {
        let s = p.slides.get(at(i))?;
        let section = sections.iter().rfind(|start| **start <= i).copied();
        if section.is_some() && last == section {
            return None;
        }
        last = section;
        let part = section.and_then(|start| p.slides.get(at(start))).and_then(|s| s.section.as_ref());
        let own = not_blank(part.or(s.section.as_ref()).unwrap_or(&s.title)).map(kotlin::trim);
        let title = own.or((s.layout == slide_layouts::END_CARD).then_some("Outro"))?;
        Some(Chapter { at_ms, title: title.to_string() })
    };
    let mark = |e: &TakeEvent| {
        let title = not_blank(&e.text).filter(|_| e.kind == TakeEvent::MARK)?;
        Some(Chapter { at_ms: e.at, title: kotlin::trim(title).to_string() })
    };
    let mut out: Vec<Chapter> =
        take::slides(events, 0).into_iter().filter_map(titled).chain(events.iter().filter_map(mark)).collect();
    out.sort_by_key(|c| c.at_ms);
    // A slide on screen again does not start a second chapter of the same name in a row.
    out.dedup_by(|next, last| next.title == last.title);
    let Some(first) = out.first_mut() else { return out };
    if first.at_ms > 0 {
        if first.at_ms < MIN_MS {
            first.at_ms = 0;
        } else {
            out.insert(0, Chapter { at_ms: 0, title: "Intro".to_string() });
        }
    }
    // One under ten seconds goes, and the one after takes its place; the first stays and swallows the one after it.
    let mut i = 0;
    while i + 1 < out.len() {
        if out[i + 1].at_ms.wrapping_sub(out[i].at_ms) < MIN_MS {
            out.remove(if i == 0 { 1 } else { i });
            i = i.saturating_sub(1);
        } else if out[i + 1].title == out[i].title {
            out.remove(i + 1);
        } else {
            i += 1;
        }
    }
    while out.len() > 1 && out.last().is_some_and(|last| duration_ms - last.at_ms < MIN_MS) {
        out.pop();
    }
    if out.len() >= MIN_COUNT { out } else { Vec::new() }
}

/// `stamp(ms, long)`: `m:ss`, or `h:mm:ss` when it is long.
#[must_use]
pub fn stamp(ms: i64, long: bool) -> String {
    let s = ms / 1000;
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if long { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

/// `text(chapters)`: the lines to paste into a description.
#[must_use]
pub fn text(chapters: &[Chapter]) -> String {
    let long = chapters.iter().map(|c| c.at_ms).max().unwrap_or(0) >= 3_600_000;
    chapters.iter().map(|c| format!("{} {}", stamp(c.at_ms, long), c.title)).collect::<Vec<_>>().join("\n")
}
