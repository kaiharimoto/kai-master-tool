//! `core/ai/course/Transcript.kt`: what a video chapter said and when ([`Transcript`]), a player's captions read into
//! timed pieces ([`parse`], `CaptionCues`), and which frames of a video to keep ([`pick`], `KeyFrames`).
//!
//! Parity lane: `course-study`.

use std::sync::LazyLock;

use super::chapters;
use crate::ai::{double_to_long, long_to_double};
use crate::kotlin::{self, regex::Regex};

/// `Transcript.Line`: words, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// When, in ms.
    pub at_ms: i64,
    /// The words.
    pub text: String,
}

/// `Transcript`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    /// Its lines.
    pub lines: Vec<Line>,
}

/// `Transcript.clock(ms)`: `m:ss`, or `h:mm:ss` past an hour.
#[must_use]
pub fn clock(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));

impl Transcript {
    /// `render(title)`: the chapter's text: a line a stretch of words, its time first.
    #[must_use]
    pub fn render(&self, title: &str) -> String {
        let mut out = String::new();
        if !kotlin::is_blank(title) {
            out.push_str(&format!("# {title}\n\n"));
        }
        for l in &self.lines {
            out.push_str(&format!("[{}] {}\n", clock(l.at_ms), l.text));
        }
        out
    }

    /// `words`.
    #[must_use]
    pub fn words(&self) -> usize {
        self.lines.iter().map(|l| chapters::words(&l.text)).sum()
    }

    /// `Transcript.of(pieces, target)`: short pieces joined into lines of about `target` units, each keeping its first
    /// piece's time; what a rolled-up caption repeats is dropped.
    #[must_use]
    pub fn of(pieces: &[Line], target: usize) -> Self {
        let mut sorted: Vec<&Line> = pieces.iter().collect();
        sorted.sort_by_key(|p| p.at_ms);
        let mut lines = Vec::new();
        let mut at = -1;
        let mut text = String::new();
        let mut last = String::new();
        for p in sorted {
            let one = SPACES.replace(&p.text, " ");
            let t = kotlin::trim(&one).to_string();
            if t.is_empty() || t == last {
                continue;
            }
            // A caption that holds the one before it, and more: the more alone. Whole words of it, which Kotlin did not ask: "So" and then
            // "Some lamps" is no caption that grew.
            let more = t.strip_prefix(last.as_str()).filter(|more| {
                let letter = |unit: Option<u16>| unit.is_some_and(kotlin::is_letter_or_digit);
                let inside = letter(last.encode_utf16().last()) && letter(more.encode_utf16().next());
                !last.is_empty() && (!inside || chapters::is_unspaced(&last))
            });
            let fresh = kotlin::trim(more.unwrap_or(&t)).to_string();
            last = t;
            if fresh.is_empty() {
                continue;
            }
            if at < 0 {
                at = p.at_ms;
            }
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&fresh);
            let length = kotlin::length(&text);
            if length >= target || (fresh.ends_with('.') && length >= target / 2) {
                lines.push(Line { at_ms: at, text: std::mem::take(&mut text) });
                at = -1;
            }
        }
        if !text.is_empty() {
            lines.push(Line { at_ms: at.max(0), text });
        }
        Self { lines }
    }
}

static TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"((?:\d+:)?\d{1,2}:\d{2}[.,]\d{1,3})\s*-->\s*((?:\d+:)?\d{1,2}:\d{2}[.,]\d{1,3})", false)
});
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new("<[^>]*>", false));
static BETWEEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n", false));

/// `CaptionCues.parse(text)`: `WebVTT` or `SRT` captions as timed pieces: cue settings, tags and numbering dropped.
///
/// # Errors
///
/// An hour past what a `Long` holds, which Kotlin throws at.
pub fn parse(text: &str) -> Result<Vec<Line>, String> {
    let mut out = Vec::new();
    for b in BETWEEN.split(&text.replace("\r\n", "\n").replace('\r', "\n")) {
        let lines = kotlin::lines(&b);
        let Some((i, time)) = lines.iter().enumerate().find_map(|(i, l)| TIME.find(l).map(|m| (i, m))) else {
            continue;
        };
        let at_ms = ms(time.group(1))?;
        let joined =
            lines[i + 1..].iter().map(|l| kotlin::trim(&TAG.replace(l, "")).to_string()).collect::<Vec<_>>().join(" ");
        let read = joined.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ");
        let words = kotlin::trim(&read);
        if !words.is_empty() {
            out.push(Line { at_ms, text: words.to_string() });
        }
    }
    Ok(out)
}

/// `CaptionCues.ms(t)`: `hh:mm:ss.mmm`, `mm:ss.mmm` or SRT's comma, in milliseconds.
///
/// # Errors
///
/// A piece that is not a number, which Kotlin throws at.
pub fn ms(t: &str) -> Result<i64, String> {
    let dotted = t.replace(',', ".");
    let parts: Vec<&str> = kotlin::split(&dotted, ':').collect();
    let whole = |s: &str| kotlin::to_long_or_null(s).ok_or_else(|| format!("{s:?} is no whole number"));
    let last = parts.last().copied().unwrap_or("");
    let sec = kotlin::to_double_or_null(last).ok_or_else(|| format!("{last:?} is no number"))?;
    let min = if parts.len() >= 2 { whole(parts[parts.len() - 2])? } else { 0 };
    let hour = if parts.len() == 3 { whole(parts[0])? } else { 0 };
    let before = hour.wrapping_mul(3600).wrapping_add(min.wrapping_mul(60)).wrapping_mul(1000);
    Ok(double_to_long(long_to_double(before) + sec * 1000.0))
}

/// `KeyFrames.MIN_GAP_MS`.
pub const MIN_GAP_MS: i64 = 20_000;
/// `KeyFrames.MAX`.
pub const MAX: i32 = 40;

/// `KeyFrames.difference(a, b)`: how different two thumbnails of the same size are, 0 to 1.
#[must_use]
pub fn difference(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 1.0;
    }
    let sum: i64 = a.iter().zip(b).map(|(x, y)| i64::from(x.abs_diff(*y))).sum();
    long_to_double(sum) / (long_to_double(i64::try_from(a.len()).unwrap_or(i64::MAX)) * 255.0)
}

/// `KeyFrames.pick(frames, threshold, minGapMs, max)`: the frames to keep (time and thumbnail, in time order), by index:
/// a new scene each, no closer than the gap, and of too many, `max` spread over the video's time.
#[must_use]
pub fn pick(frames: &[(i64, Vec<u8>)], threshold: f64, min_gap_ms: i64, max: i32) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    for (i, (at, shot)) in frames.iter().enumerate() {
        let new = found.last().is_none_or(|last| {
            let (then, seen) = &frames[*last];
            at.wrapping_sub(*then) >= min_gap_ms && difference(seen, shot) >= threshold
        });
        if new {
            found.push(i);
        }
    }
    let Some(most) = usize::try_from(max).ok().filter(|m| *m > 0) else { return Vec::new() };
    if found.len() <= most {
        return found;
    }
    // One candidate nearest each of `max` times spread from the video's start to its end, never the same twice.
    let from = frames[0].0;
    let to = frames[frames.len() - 1].0;
    let mut kept = Vec::with_capacity(most);
    let mut lo = 0;
    for k in 0..most {
        let target = if most == 1 {
            from
        } else {
            let step = i64::try_from(k).unwrap_or(0);
            from.wrapping_add(to.wrapping_sub(from).wrapping_mul(step) / i64::from(max - 1))
        };
        let away = |j: usize| frames[found[j]].0.wrapping_sub(target).wrapping_abs();
        let hi = found.len() - (most - k);
        let mut best = lo;
        for j in lo..=hi {
            if away(j) < away(best) {
                best = j;
            }
        }
        kept.push(found[best]);
        lo = best + 1;
    }
    kept
}
