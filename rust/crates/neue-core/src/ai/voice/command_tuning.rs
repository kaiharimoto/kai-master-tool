//! `core/ai/voice/Voice.kt`'s `CommandTuning`: how much of Whisper's window a spoken command is read with, so that a clip of a
//! second or three is written out as fast as it can be.
//!
//! Parity lane: `voice`.

/// `CommandTuning.FULL`: Whisper's whole window, in encoder frames: 30 seconds.
pub const FULL: i32 = 1500;
/// `CommandTuning.MARGIN`: frames past the clip's end, so the last word is not cut.
pub const MARGIN: i32 = 64;
/// `CommandTuning.FLOOR`: the fewest frames read, however short the clip: the shortest that never looped when measured.
pub const FLOOR: i32 = 768;

/// `audioCtx(seconds)`: the encoder frames to read for a clip of `seconds`.
#[must_use]
#[allow(clippy::as_conversions, reason = "the JVM's d2i saturates the same way")]
pub fn audio_ctx(seconds: f64) -> i32 {
    if seconds.is_nan() || seconds <= 0.0 {
        return FLOOR;
    }
    let frames = (f64::from(FULL) * seconds / 30.0).ceil() as i32;
    // Kotlin's sum wraps: a clip of years is read as none at all.
    frames.wrapping_add(MARGIN).clamp(FLOOR, FULL)
}
