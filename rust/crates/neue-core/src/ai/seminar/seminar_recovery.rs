//! `core/ai/seminar/SeminarRecovery.kt`: a seminar the app closed on: its working copy set against the synced file.
//!
//! Parity lane: `seminars`.

use super::seminar::{PAUSE, Seminar, SeminarEvent};

/// `SeminarRecovery.CLOSED`.
pub const CLOSED: &str = "The app closed here";

/// `SeminarRecovery.promote(working, synced)`: the longer of the two, whatever was transcribed kept, ending with a pause
/// that says the app closed there, once.
#[must_use]
pub fn promote(working: &Seminar, synced: Option<&Seminar>) -> Seminar {
    let kept = synced.filter(|s| working.duration_ms < s.duration_ms).unwrap_or(working);
    let speech = synced.filter(|s| s.speech.len() > kept.speech.len()).unwrap_or(kept);
    let mut out = Seminar {
        speech: speech.speech.clone(),
        transcription: speech.transcription.clone(),
        unheard: speech.unheard.clone(),
        ..kept.clone()
    };
    if !interrupted(&out) {
        out.events.push(SeminarEvent::new(out.duration_ms, PAUSE, CLOSED, &[]));
    }
    out
}

/// `SeminarRecovery.interrupted(s)`: whether it ended with the app closing rather than a Stop.
#[must_use]
pub fn interrupted(s: &Seminar) -> bool {
    s.events.last().is_some_and(|e| e.kind == PAUSE && e.words == CLOSED)
}
