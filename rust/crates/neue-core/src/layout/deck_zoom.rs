//! The wheel's size for the deck in the builder and how the drawn deck glides to it, ported from
//! `core/layout/DeckZoom.kt`: a notch scales the share by `e^(−0.05)`, and the drawn deck closes on the target
//! exponentially, never past it.
//!
//! Parity lane: `deck-fit`.

use crate::layout::{coerce, exp};

/// `DeckZoom.MIN`: the smallest share, `NeuePreferences.MIN_ZOOM`.
pub const MIN: f32 = 0.4;
/// `DeckZoom.PER_NOTCH`: how much one notch scales the share, as a natural log.
pub const PER_NOTCH: f32 = 0.05;
/// `DeckZoom.MAX_NOTCHES`: the most one scroll event may move, in notches.
pub const MAX_NOTCHES: f32 = 3.0;
/// `DeckZoom.SNAP_FULL`: growing past this share is the full size.
pub const SNAP_FULL: f32 = 0.97;
/// `DeckZoom.GLIDE_MS`: the glide's time constant.
pub const GLIDE_MS: f32 = 45.0;
/// `DeckZoom.SETTLED`: closer than this to the target is the target.
pub const SETTLED: f32 = 0.0015;

/// `DeckZoom.wheel`: the share after a scroll of `delta` from `zoom`, positive smaller and negative larger, in
/// proportion to the delta and at most [`MAX_NOTCHES`] at once.
#[must_use]
pub fn wheel(zoom: f32, delta: f32) -> f32 {
    let from = if zoom.is_finite() { coerce(zoom, MIN, 1.0) } else { 1.0 };
    if !delta.is_finite() || delta == 0.0 {
        return from;
    }
    let notches = coerce(delta, -MAX_NOTCHES, MAX_NOTCHES);
    let next = coerce(from * exp(-notches * PER_NOTCH), MIN, 1.0);
    if notches < 0.0 && next >= SNAP_FULL { 1.0 } else { next }
}

/// `DeckZoom.approach`: the share to draw `dt_ms` after `shown`, closing on `target`; exactly it once within
/// [`SETTLED`].
#[must_use]
pub fn approach(shown: f32, target: f32, dt_ms: f32) -> f32 {
    if !shown.is_finite() {
        return target;
    }
    let dt = if dt_ms.is_finite() { if dt_ms < 0.0 { 0.0 } else { dt_ms } } else { 0.0 };
    let next = target + (shown - target) * exp(-dt / GLIDE_MS);
    if (next - target).abs() < SETTLED { target } else { next }
}

/// `DeckZoom.centring`: how far down the column's spare height the deck stands at `zoom`, as a fraction of it.
#[must_use]
pub fn centring(zoom: f32) -> f32 {
    if !zoom.is_finite() {
        return 0.0;
    }
    coerce((1.0 - zoom) / (1.0 - SNAP_FULL), 0.0, 1.0) * 0.5
}
