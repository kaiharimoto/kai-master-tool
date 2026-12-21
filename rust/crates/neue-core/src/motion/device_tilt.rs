//! `core/motion/DeviceTilt.kt`: how far a phone is tipped, for a card's foil to follow. It reads gravity in the device's
//! axes, and answers the turn from a rest that follows the hand, so held still the light settles in the card's middle.
//!
//! Parity lane: `device-tilt`.

use crate::layout::{coerce, exp, narrow};

/// `Tilt`: across the screen, positive when its right edge dips, and down it, positive when it is stood more upright; each
/// -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tilt {
    /// Across the screen.
    pub x: f32,
    /// Down the screen.
    pub y: f32,
}

impl Tilt {
    /// `LEVEL`: not tipped.
    pub const LEVEL: Tilt = Tilt { x: 0.0, y: 0.0 };
}

/// `TiltFilter`: the rest and the light, kept from one reading to the next.
#[derive(Debug, Clone)]
pub struct TiltFilter {
    /// A turn this far from rest is the light at the card's edge.
    max_degrees: f32,
    /// How long the rest takes to catch up with how the phone is held.
    rest_seconds: f32,
    /// The light's own lag behind the hand.
    smooth_seconds: f32,
    /// The rest, in degrees across and down; none until the first reading.
    rest: Option<(f32, f32)>,
    /// The light as last shown.
    shown: (f32, f32),
}

/// `TiltFilter`'s defaults: the range, the rest's time and the light's.
pub const DEFAULTS: (f32, f32, f32) = (22.0, 2.5, 0.06);

impl Default for TiltFilter {
    fn default() -> Self {
        let (max_degrees, rest_seconds, smooth_seconds) = DEFAULTS;
        TiltFilter::new(max_degrees, rest_seconds, smooth_seconds)
    }
}

impl TiltFilter {
    /// A filter with a range and times of its own.
    #[must_use]
    pub fn new(max_degrees: f32, rest_seconds: f32, smooth_seconds: f32) -> Self {
        TiltFilter { max_degrees, rest_seconds, smooth_seconds, rest: None, shown: (0.0, 0.0) }
    }

    /// `feed`: one reading of gravity in the device's axes (x to the right of its natural orientation, y up it, z out of
    /// the screen), the display's `quarter_turns` from natural (Android's `Surface.ROTATION_*`), and `dt_seconds` since the
    /// last.
    pub fn feed(&mut self, gx: f32, gy: f32, gz: f32, quarter_turns: i32, dt_seconds: f32) -> Tilt {
        // Into the screen's axes as it is drawn, so "right" is the right of what is shown.
        let (sx, sy) = match quarter_turns.rem_euclid(4) {
            1 => (-gy, gx),
            2 => (-gx, -gy),
            3 => (gy, -gx),
            _ => (gx, gy),
        };
        // The screen's two tips, in degrees: about its vertical axis and about its horizontal one.
        let roll = degrees(atan2(-sx, (sy * sy + gz * gz).sqrt()));
        let pitch = degrees(atan2(sy, (sx * sx + gz * gz).sqrt()));
        let dt = coerce(dt_seconds, 0.0, 0.5);
        let held = self.rest.unwrap_or((roll, pitch));
        let settle = follow(dt, self.rest_seconds);
        let rest = (held.0 + (roll - held.0) * settle, held.1 + (pitch - held.1) * settle);
        self.rest = Some(rest);
        // `Vec2.div` answers nothing by nothing.
        let part = |off: f32| if self.max_degrees == 0.0 { 0.0 } else { off / self.max_degrees };
        let target = (coerce(part(roll - rest.0), -1.0, 1.0), coerce(part(pitch - rest.1), -1.0, 1.0));
        let smooth = follow(dt, self.smooth_seconds);
        self.shown.0 += (target.0 - self.shown.0) * smooth;
        self.shown.1 += (target.1 - self.shown.1) * smooth;
        Tilt { x: self.shown.0, y: self.shown.1 }
    }

    /// `reset`: the phone put down, or the screen turned: the rest is wherever it is next.
    pub fn reset(&mut self) {
        self.rest = None;
        self.shown = (0.0, 0.0);
    }
}

fn follow(dt: f32, seconds: f32) -> f32 {
    if seconds <= 0.0 { 1.0 } else { coerce(1.0 - exp(-dt / seconds), 0.0, 1.0) }
}

fn degrees(radians: f32) -> f32 {
    radians * 57.295_78
}

/// `kotlin.math.atan2` on floats: the doubles' arc tangent, narrowed.
fn atan2(y: f32, x: f32) -> f32 {
    narrow(f64::from(y).atan2(f64::from(x)))
}
