//! What of a seminar's sound holds a voice, and what is said of the rest (`docs/improve/a-seminar-that-heard-nothing.md`).
//! Not Kotlin's, which reads any window with one loud tenth of a second in it, and keeps whatever Whisper writes over
//! silence as the person's words.
//!
//! Nothing is ever left out unsaid: a stretch with no voice is kept in the seminar as one ([`Stretch`]), its sound stays
//! ([`sound_stays`]), and it can be written out anyway. Where there is doubt it is read: a sentence invented costs less than
//! one lost.

use super::seminar::{DONE, Seminar, SpeechSegment, Stretch};
use super::seminar_listening::{self, RATE};
use crate::ai::voice::hints;
use crate::kotlin;

/// The unit a voice is looked for in, in milliseconds.
const FRAME_MS: i64 = 40;
/// How far over the room's hum a voice stands, as while recording. One syllable is enough here, where the warning asks for more.
const OVER: f64 = 1.6;
/// Under this loudness nothing is a voice.
const LEAST: f64 = 0.001;
/// Frames in a row that make a syllable: 160 ms.
const SYLLABLE: usize = 4;
/// The fewest frames the room can be told from a voice in: 2 s.
const ENOUGH: usize = 50;
/// How far a voice is taken to reach either side of its syllables, in milliseconds: Whisper's times are loose.
const ROUND: i64 = 1_000;

/// Where `samples` hold a voice, in milliseconds from their start: each time the sound stands over the room's own hum for a
/// syllable or more. A hiss or a fan seldom does, and a knock is mostly over too soon. Less than [`ENOUGH`], as a seminar's last
/// window may be, is a voice whole if it sounds at all: its last word may be in it, and to read it costs next to nothing.
#[must_use]
pub fn voices(samples: &[f32]) -> Vec<Stretch> {
    let frame = RATE / 25;
    let levels: Vec<f64> = samples
        .chunks_exact(frame)
        .map(|f| (f.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / 640.0).sqrt())
        .collect();
    if levels.len() < ENOUGH {
        let sounds = seminar_listening::heard(&seminar_listening::levels(samples));
        let whole = Stretch { from: 0, to: ms(samples.len().div_ceil(frame)) };
        return if sounds { vec![whole] } else { Vec::new() };
    }
    let mut sorted = levels.clone();
    sorted.sort_by(f64::total_cmp);
    let hum = sorted.get(sorted.len() / 10).copied().unwrap_or(0.0);
    let over = |l: &f64| *l > LEAST.max(hum * OVER);
    let mut out = Vec::new();
    let mut from = 0;
    for run in levels.chunk_by(|a, b| over(a) == over(b)) {
        if over(&run[0]) && run.len() >= SYLLABLE {
            out.push(Stretch { from: ms(from), to: ms(from + run.len()) });
        }
        from += run.len();
    }
    out
}

fn ms(frames: usize) -> i64 {
    i64::try_from(frames).unwrap_or(i64::MAX / FRAME_MS) * FRAME_MS
}

/// `placed`, a window's segments on the seminar's clock, without what was written over silence, and the stretches that took.
/// A segment goes only when Whisper is known to write it for nothing, or it is one word over and over, **and** no voice is near
/// it among `voices`, on the same clock. Every other word is kept as it was written.
#[must_use]
pub fn sift(placed: &[SpeechSegment], voices: &[Stretch]) -> (Vec<SpeechSegment>, Vec<Stretch>) {
    let near = |s: &SpeechSegment| voices.iter().any(|v| v.from <= s.to + ROUND && s.from <= v.to + ROUND);
    let invented = |s: &SpeechSegment| (hints::is_nothing(&s.text) || over_and_over(&s.text)) && !near(s);
    let (gone, kept): (Vec<_>, Vec<_>) = placed.iter().cloned().partition(invented);
    (kept, gone.iter().map(|s| Stretch { from: s.from, to: s.to }).collect())
}

/// Whether a text is one word four times or more: "a a a a", the loop Whisper falls into over silence.
fn over_and_over(text: &str) -> bool {
    let low = kotlin::lowercase(text);
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    words.len() >= 4 && words.iter().all(|w| *w == words[0])
}

/// `unheard` with `more` in it, in time order, those that touch or nearly do as one.
#[must_use]
pub fn left_out(unheard: &[Stretch], more: &[Stretch]) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = unheard.iter().chain(more).filter(|s| s.to > s.from).cloned().collect();
    all.sort_by_key(|s| (s.from, s.to));
    let mut out: Vec<Stretch> = Vec::new();
    for s in all {
        match out.last_mut() {
            Some(last) if s.from <= last.to + ROUND => last.to = last.to.max(s.to),
            _ => out.push(s),
        }
    }
    out
}

/// `unheard` once `read` was written out anyway: what is left of it.
#[must_use]
pub fn written_anyway(unheard: &[Stretch], read: &Stretch) -> Vec<Stretch> {
    let rest = |s: &Stretch| {
        [Stretch { from: s.from, to: s.to.min(read.from) }, Stretch { from: s.from.max(read.to), to: s.to }]
    };
    unheard.iter().flat_map(rest).filter(|s| s.to > s.from).collect()
}

/// Whether a seminar's sound stays once it is written out: when the person keeps it, and whenever anything was left out, so
/// that it can still be heard.
#[must_use]
pub fn sound_stays(seminar: &Seminar, keep: bool) -> bool {
    keep || seminar.transcription.state != DONE || !seminar.unheard.is_empty()
}

/// How long someone was talking, in milliseconds: the time within a second of a voice.
#[must_use]
pub fn talking(voices: &[Stretch]) -> i64 {
    let round = |v: &Stretch| Stretch { from: (v.from - ROUND).max(0), to: v.to + ROUND };
    left_out(&[], &voices.iter().map(round).collect::<Vec<_>>()).iter().map(|s| s.to - s.from).sum()
}

/// What the page says of what was left out: `No voice heard in 2 min, not written out`; none when nothing was.
#[must_use]
pub fn left_out_words(seminar: &Seminar) -> Option<String> {
    let all: i64 = seminar.unheard.iter().map(|s| s.to - s.from).sum();
    let seconds = (all + 500) / 1_000;
    let long = if seconds < 90 { format!("{} s", seconds.max(1)) } else { format!("{} min", (seconds + 30) / 60) };
    (all > 0).then(|| format!("No voice heard in {long}, not written out"))
}

/// What the note says when a seminar ends: how long it is, and, when someone talked for less than a tenth of it, for how long.
#[must_use]
pub fn ended_words(length: i64, talking: i64) -> String {
    let clock = |ms: i64| format!("{}:{:02}", ms / 60_000, ms / 1_000 % 60);
    let kept = format!("Seminar kept: {}", clock(length));
    match talking {
        0 if length > 0 => format!("{kept}, no voice heard in it"),
        some if some.saturating_mul(10) < length => format!("{kept}, a voice heard in {} of it", clock(some)),
        _ => kept,
    }
}
