//! `core/ai/seminar/SeminarListening.kt`: a seminar's sound written out, the arithmetic of it: the sound read in windows
//! cut at the quietest moment near their end, and each window's segments put on the seminar's clock.
//!
//! Parity lane: `seminars`.

use super::seminar::SpeechSegment;
use crate::ai::voice::command_clip;
use crate::kotlin;

/// `SeminarListening.RATE`.
pub const RATE: usize = 16_000;
/// `SeminarListening.FRAME_MS`: the unit quiet is measured in.
pub const FRAME_MS: usize = 100;
/// `SeminarListening.MIN_MS`: a window is at least this long.
pub const MIN_MS: usize = 20_000;
/// `SeminarListening.MAX_MS`: and at most this long.
pub const MAX_MS: usize = 28_000;
/// `SeminarListening.SILENT`: a window quieter than this throughout is skipped.
pub const SILENT: f64 = 0.004;

/// `SeminarListening.Raw`: one segment as the speech model gives it: hundredths of a second into the window it read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raw {
    /// From.
    pub t0: i64,
    /// To.
    pub t1: i64,
    /// The words.
    pub text: String,
}

/// `SeminarListening.levels(samples)`: each frame of the sound as its loudness, root mean square.
#[must_use]
pub fn levels(samples: &[f32]) -> Vec<f64> {
    samples
        .chunks(RATE * FRAME_MS / 1000)
        .map(|frame| {
            let sum = frame.iter().fold(0.0, |sum, s| sum + f64::from(*s) * f64::from(*s));
            (sum / f64::from(u32::try_from(frame.len()).unwrap_or(1))).sqrt()
        })
        .collect()
}

/// `SeminarListening.cut(levels, ended)`: where the window that begins at the start of `levels` ends, in frames: at the
/// quietest frame between its least and its most, the later of two as quiet; all of it when the sound ends sooner.
#[must_use]
pub fn cut(levels: &[f64], ended: bool) -> usize {
    let min = MIN_MS / FRAME_MS;
    let max = MAX_MS / FRAME_MS;
    if levels.len() <= max && ended {
        return levels.len();
    }
    let most = max.min(levels.len());
    let mut best = most;
    let mut quiet = f64::MAX;
    for (f, level) in levels.iter().enumerate().take(most).skip(min) {
        if *level <= quiet {
            quiet = *level;
            best = f;
        }
    }
    // The cut is the end of the quiet frame: its silence stays with the words before it.
    (best + 1).min(most).max(1)
}

/// `SeminarListening.heard(levels)`: whether a window holds anything to read.
#[must_use]
pub fn heard(levels: &[f64]) -> bool {
    levels.iter().any(|l| *l > SILENT)
}

/// Whether `text` is what the speech model writes over quiet, and no words of the person's: *Thanks for watching!*, once or
/// over and over, or one letter again and again. Kotlin reads them all.
#[must_use]
pub fn invented(text: &str) -> bool {
    // The list is of English words, and what holds other letters would be read as holding none.
    if text.chars().any(|c| !c.is_ascii() && c.is_alphabetic()) {
        return false;
    }
    let mut letters = text.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase());
    let one = letters.next().is_some_and(|first| {
        let more = letters.try_fold(1_usize, |n, c| (c == first).then_some(n + 1));
        first.is_ascii_alphabetic() && more.is_some_and(|n| n >= 3)
    });
    one || command_clip::is_nothing(&command_clip::unrepeat(text))
}

/// `SeminarListening.place(start, end, raw)`: a window's segments put on the seminar's clock, never past its end, never
/// backwards; a blank or a tag for what is not speech dropped.
#[must_use]
pub fn place(start: i64, end: i64, raw: &[Raw]) -> Vec<SpeechSegment> {
    let within = |t: i64, least: i64| start.wrapping_add(t.wrapping_mul(10)).max(least).min(end);
    raw.iter()
        .filter_map(|r| {
            let text = kotlin::trim(&r.text);
            if text.is_empty() || is_tag(text) {
                return None;
            }
            let from = within(r.t0, start);
            Some(SpeechSegment { from, to: within(r.t1, from), text: text.to_string() })
        })
        .collect()
}

fn sorted(mut segments: Vec<SpeechSegment>) -> Vec<SpeechSegment> {
    segments.sort_by_key(|s| s.from);
    segments
}

/// `SeminarListening.merge(kept, upTo, added)`: what was kept before `up_to`, then `added`, in time order.
#[must_use]
pub fn merge(kept: &[SpeechSegment], up_to: i64, added: &[SpeechSegment]) -> Vec<SpeechSegment> {
    let before = kept.iter().filter(|s| s.from < up_to);
    sorted(before.chain(added.iter().filter(|s| s.from >= up_to)).cloned().collect())
}

/// `SeminarListening.withTail(now, before, from)`: a reading again as far as `from`, then what the one before it held.
#[must_use]
pub fn with_tail(now: &[SpeechSegment], before: &[SpeechSegment], from: i64) -> Vec<SpeechSegment> {
    if before.is_empty() { now.to_vec() } else { merge(now, from, before) }
}

/// A whole segment in brackets, parentheses or stars is a tag for what is not speech.
fn is_tag(text: &str) -> bool {
    [('[', ']'), ('(', ')'), ('*', '*')].iter().any(|(open, close)| text.starts_with(*open) && text.ends_with(*close))
}
