//! `core/ai/chessy/TakeoverHorn.kt`: the takeover's alarm horn, as kai tuned it. Never change a number here without kai.
//!
//! Parity lane: `chessy-takeover`.

use crate::kotlin::floats::{max, min};

/// Its level.
pub const VOLUME: f32 = 0.07;
/// Its one pitch.
pub const PITCH_HZ: f32 = 55.0;
/// The pitch a blast starts at, as a share of [`PITCH_HZ`].
pub const SCOOP: f32 = 0.8;
/// Seconds it takes to rise to it.
pub const SCOOP_S: f32 = 0.055;
/// The pitch a blast falls to at its end, as a share.
pub const SAG: f32 = 0.88;
/// A blast's length.
pub const BLAST_S: f32 = 0.75;
/// The gap after one.
pub const GAP_S: f32 = 0.32;
/// In the chaos, blast and gap both times this.
pub const CHAOS: f32 = 0.82;
/// Seconds to its level.
pub const ATTACK_S: f32 = 0.035;
/// Seconds to let go.
pub const RELEASE_S: f32 = 0.25;
/// The tanh's drive: `tanh(x · DRIVE) / tanh(DRIVE)`.
pub const DRIVE: f32 = 4.0;
/// The three saw reeds detuned at −0.6, +0.5 and +1 times this, in cents.
pub const SPREAD_CENTS: f32 = 24.0;
/// The square reed's level beside the saws' 1.
pub const PULSE: f32 = 0.65;
/// A sine an octave down: none.
pub const SUB: f32 = 0.0;
/// Band-passed noise at 1.6 kHz into the drive.
pub const AIR: f32 = 0.18;
/// The low-pass over all of it.
pub const BRIGHT_HZ: f32 = 8300.0;
/// The low resonance.
pub const LOW_HZ: f32 = 160.0;
/// Its gain.
pub const LOW_DB: f32 = 15.0;
/// The middle resonance.
pub const MID_HZ: f32 = 1180.0;
/// Its gain.
pub const MID_DB: f32 = 1.5;
/// The high resonance.
pub const HIGH_HZ: f32 = 2500.0;
/// Its gain.
pub const HIGH_DB: f32 = 7.0;
/// The valve's flutter.
pub const FLUTTER_HZ: f32 = 23.0;
/// Its depth.
pub const FLUTTER_DEPTH: f32 = 0.14;
/// The echo's send.
pub const ECHO: f32 = 0.46;

/// `blasts`: when each blast starts and how long it is, from the alarm's start to the snap: steady, then quicker in the
/// chaos.
#[must_use]
pub fn blasts(from: f32, chaos_at: f32, until: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut t = from;
    while t < until {
        let k = if t < chaos_at { 1.0 } else { CHAOS };
        let blast = BLAST_S * k;
        out.push((t, min(blast, until + 0.1 - t)));
        t += max(0.1, blast + GAP_S * k);
    }
    out
}
