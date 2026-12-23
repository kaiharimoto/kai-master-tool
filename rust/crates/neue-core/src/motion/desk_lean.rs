//! `core/motion/DeskLean.kt`: the deck leaning toward the pointer, a carried card leaning behind it, and the smoothing
//! both follow with, which Ai's avatar follows a caret with too. Everything is in card widths.
//!
//! Parity lanes: `desk-lean`, and `world-path` for `approach`.

use super::lean_pose::{LeanPose, MAX_DEGREES};
use crate::layout::{coerce, narrow};

/// `REACH`: how far the bump reaches, in card widths from the pointer.
pub const REACH: f32 = 1.6;
/// `HOVER_LIFT`: how far the card under the pointer comes up.
pub const HOVER_LIFT: f32 = 0.035;
/// `CARRY_LIFT`: how far a carried card comes up.
pub const CARRY_LIFT: f32 = 0.07;
/// `FLAT_DEGREES`: below this a lean is drawn flat.
pub const FLAT_DEGREES: f32 = 0.05;
/// `FLAT_LIFT`: a lift too small to see is none.
pub const FLAT_LIFT: f32 = 1e-4;
/// `CARRY_DEGREES`: the most a carried card leans behind the pointer.
pub const CARRY_DEGREES: f32 = 14.0;
/// `DREAM_REACH`: how much wider zen's bump is than the builder's.
pub const DREAM_REACH: f32 = 1.8;
/// `EDGE`: half a card's width, where the pointer leaves the card it is over.
const EDGE: f32 = 0.5;

/// `kotlin.math.exp` on a float: the double's, narrowed.
fn exp(x: f32) -> f32 {
    narrow(f64::from(x).exp())
}

/// `DeskLean.toward`: the lean of a card whose centre is `dx`, `dy` card widths from the pointer (pointer less centre),
/// `presence` from 0 to 1 fading the whole bump in and out.
#[must_use]
pub fn toward(dx: f32, dy: f32, presence: f32) -> LeanPose {
    if presence <= 0.0 || !dx.is_finite() || !dy.is_finite() {
        return LeanPose::REST;
    }
    let r = (dx * dx + dy * dy).sqrt();
    if r >= REACH * 2.5 {
        return LeanPose::REST;
    }
    // Flat with the pointer at the card's middle, full at its edge, and past that the side of a bump.
    let fall = |reach: f32| {
        let q = (r - EDGE) / reach;
        exp(-(q * q) * 2.0)
    };
    let shape = if r <= EDGE { r / EDGE } else { fall(REACH) };
    let leant = MAX_DEGREES * shape * presence;
    let degrees = if leant < FLAT_DEGREES { 0.0 } else { leant };
    let (ux, uy) = if r > 1e-4 { (dx / r, dy / r) } else { (0.0, 0.0) };
    let over = if r <= EDGE { 1.0 } else { fall(REACH * 0.5) };
    let lift = HOVER_LIFT * over * presence;
    if degrees == 0.0 {
        // Flat is 0, never -0, so a flat pose is the last one again.
        return if lift < FLAT_LIFT { LeanPose::REST } else { LeanPose { lift, ..LeanPose::REST } };
    }
    LeanPose { rotation_x: -uy * degrees, rotation_y: ux * degrees, lift, ..LeanPose::REST }
}

/// `DeskLean.dreamy`: zen's lean, the same bump spread wider and a little gentler.
#[must_use]
pub fn dreamy(dx: f32, dy: f32, presence: f32) -> LeanPose {
    let p = toward(dx / DREAM_REACH, dy / DREAM_REACH, presence);
    LeanPose { rotation_x: p.rotation_x * 0.9, rotation_y: p.rotation_y * 0.9, lift: p.lift * 0.6, ..p }
}

/// `DeskLean.carried`: a carried card that trails the pointer by `lag_x`, `lag_y` card widths, leaning back against the
/// motion, `raise` from 0 to 1 how far it has been lifted.
#[must_use]
pub fn carried(lag_x: f32, lag_y: f32, raise: f32) -> LeanPose {
    if !lag_x.is_finite() || !lag_y.is_finite() {
        return LeanPose { lift: CARRY_LIFT * raise, ..LeanPose::REST };
    }
    let soft = |v: f32| v / (1.0 + v.abs());
    LeanPose {
        rotation_x: -soft(lag_y * 3.0) * CARRY_DEGREES,
        rotation_y: soft(lag_x * 3.0) * CARRY_DEGREES,
        lift: CARRY_LIFT * coerce(raise, 0.0, 1.0),
        ..LeanPose::REST
    }
}

/// `DeskLean.approach(current, target, dtSeconds, halfLife)`: half the way there every `half_life`, whatever the frames.
#[must_use]
pub fn approach(current: f32, target: f32, dt_seconds: f32, half_life: f32) -> f32 {
    if dt_seconds <= 0.0 {
        return current;
    }
    if half_life <= 0.0 {
        return target;
    }
    // `Float.pow` goes through the double's.
    let k = narrow(0.5_f64.powf(f64::from(dt_seconds / half_life)));
    target + (current - target) * k
}

/// `LeanField`: the bump smoothed, where it is and how present it is. One loop steps it, and it says when it has settled.
#[derive(Debug, Clone, PartialEq)]
pub struct LeanField {
    follow: f32,
    fade_in: f32,
    fade_out: f32,
    /// Where it is across.
    pub x: f32,
    /// And down.
    pub y: f32,
    /// How present it is, from 0 to 1.
    pub presence: f32,
    target: (f32, f32),
    active: bool,
}

impl Default for LeanField {
    /// The builder's.
    fn default() -> Self {
        Self::with(0.045, 0.06, 0.12)
    }
}

impl LeanField {
    fn with(follow: f32, fade_in: f32, fade_out: f32) -> Self {
        Self { follow, fade_in, fade_out, x: 0.0, y: 0.0, presence: 0.0, target: (0.0, 0.0), active: false }
    }

    /// `LeanField.dreamy`: zen's, which follows over a quarter of a second and fades over most of one.
    #[must_use]
    pub fn dreamy() -> Self {
        Self::with(0.26, 0.4, 0.8)
    }

    /// `aim`: the pointer is there. A bump that was absent appears there rather than sliding in from the last place.
    pub fn aim(&mut self, x: f32, y: f32) {
        if self.presence < 0.01 {
            (self.x, self.y) = (x, y);
        }
        self.target = (x, y);
        self.active = true;
    }

    /// `release`: the pointer has left.
    pub fn release(&mut self) {
        self.active = false;
    }

    fn wanted(&self) -> f32 {
        if self.active { 1.0 } else { 0.0 }
    }

    /// `step`: `dt_seconds` later.
    pub fn step(&mut self, dt_seconds: f32) {
        self.x = approach(self.x, self.target.0, dt_seconds, self.follow);
        self.y = approach(self.y, self.target.1, dt_seconds, self.follow);
        let half = if self.active { self.fade_in } else { self.fade_out };
        self.presence = approach(self.presence, self.wanted(), dt_seconds, half);
        if self.settled() {
            (self.x, self.y) = self.target;
            self.presence = self.wanted();
        }
    }

    /// `settled`: another frame would move nothing a person could see.
    #[must_use]
    pub fn settled(&self) -> bool {
        (self.x - self.target.0).abs() < 0.25
            && (self.y - self.target.1).abs() < 0.25
            && (self.presence - self.wanted()).abs() < 0.004
    }
}
