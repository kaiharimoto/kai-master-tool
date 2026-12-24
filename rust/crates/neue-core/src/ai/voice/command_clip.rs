//! `core/ai/voice/Voice.kt`'s `CommandClip`: a push-to-talk clip made fit to write out. The key's own click is cut off at each
//! end, too little voice is refused before the transcriber is asked, and the words it writes for nothing are refused after.
//!
//! Parity lane: `voice`.

use std::sync::LazyLock;

use super::pcm::{self, RATE};
use super::{hints, speech_gate};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// Samples cut from the start, the key going down: `CommandClip.HEAD`, 0.15 s.
pub const HEAD: usize = RATE * 15 / 100;
/// Samples cut from the end, the key coming up: `CommandClip.TAIL`, 0.10 s.
pub const TAIL: usize = RATE / 10;
/// `CommandClip.VOICED_LEAST`: the least voice worth writing out, in seconds.
pub const VOICED_LEAST: f64 = 0.2;
/// `CommandClip.ECHO_UNDER`: a transcript that is one of the priming's names, from less voice than this, is the priming
/// echoed.
pub const ECHO_UNDER: f64 = 0.5;

/// 20 ms.
const FRAME: usize = RATE / 50;

const INVENTED: [&str; 18] = [
    "thanks for watching",
    "thank you for watching",
    "thank you so much for watching",
    "thanks for watching bye",
    "please subscribe",
    "subscribe",
    "like and subscribe",
    "bye",
    "bye bye",
    "goodbye",
    "you",
    "thank you",
    "thanks",
    "so",
    "um",
    "uh",
    "hmm",
    "oh",
];

const INVENTED_STARTS: [&str; 5] = ["subtitles by", "transcribed by", "transcript by", "captions by", "translated by"];

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));

/// `trim(samples)`: without the key's clicks; a clip too short to cut is kept whole.
#[must_use]
pub fn trim(samples: &[f32]) -> &[f32] {
    if samples.len() <= HEAD + TAIL + FRAME { samples } else { &samples[HEAD..samples.len() - TAIL] }
}

/// `voiced(samples)`: seconds louder than the gate's floor, in 20 ms frames.
#[must_use]
#[allow(clippy::as_conversions)] // A count of frames, far under what a double holds.
pub fn voiced(samples: &[f32]) -> f64 {
    let frames = samples.chunks_exact(FRAME).filter(|frame| pcm::rms(frame) > speech_gate::FLOOR).count();
    frames as f64 * FRAME as f64 / RATE as f64
}

/// `isNothing(text)`: what a transcriber writes for a clip with no command in it.
#[must_use]
pub fn is_nothing(text: &str) -> bool {
    if hints::is_nothing(text) {
        return true;
    }
    let t = norm(text);
    t.is_empty() || INVENTED.contains(&t.as_str()) || INVENTED_STARTS.iter().any(|s| t.starts_with(s))
}

/// `echoes(text, hints, voiced, words)`: whether `text` is only one of the names in `hints`, of two words or more, from too
/// little voice to have said it. Never one of `words`, which are said that quickly.
#[must_use]
pub fn echoes(text: &str, hints: &str, voiced: f64, words: &[&str]) -> bool {
    if voiced >= ECHO_UNDER {
        return false;
    }
    let t = norm(text);
    !t.is_empty()
        && !words.iter().any(|w| norm(w) == t)
        && hints.split(", ").any(|h| kotlin::trim(h).contains(' ') && norm(h) == t)
}

/// `unrepeat(text)`: said once, when the transcriber wrote it over and over. Only a whole repeat is folded, the last perhaps
/// cut short.
#[must_use]
pub fn unrepeat(text: &str) -> String {
    let whole = kotlin::trim(text);
    let spaced = SPACES.replace(whole, " ");
    let words: Vec<&str> = spaced.split(' ').filter(|w| !w.is_empty()).collect();
    let keys: Vec<String> = words.iter().map(|w| norm(w)).collect();
    let n = keys.len();
    for p in 1..=n / 2 {
        if keys[..p].iter().all(String::is_empty) {
            continue;
        }
        let repeats = |i: usize| {
            let (key, first) = (&keys[i], &keys[i % p]);
            key == first || (i == n - 1 && !key.is_empty() && first.starts_with(key.as_str()))
        };
        if (0..n).all(repeats) {
            return words[..p].join(" ").trim_end_matches([',', '.', ';', ' ', '\u{2026}']).to_string();
        }
    }
    whole.to_string()
}

/// Lower case, with every run of anything but a letter a-z or a digit one space, and none at the ends.
fn norm(text: &str) -> String {
    let low = kotlin::lowercase(text);
    let words: Vec<&str> =
        low.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|w| !w.is_empty()).collect();
    words.join(" ")
}
