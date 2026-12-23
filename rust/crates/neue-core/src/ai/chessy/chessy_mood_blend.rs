//! `core/ai/chessy/ChessyMoodBlend.kt`: Chessy going from one mood to the next without a pop: the parts cross-fade over
//! [`FADE`] ms, and her brows, ears and lids travel there on a spring a little under critical damping.
//!
//! Parity lane: `chessy-moods`.

use super::chessy_mood::ChessyMood;
use super::chessy_rig::{MAX_STEP, PIECE};
use crate::ai::avatar::expression::Expression;
use crate::kotlin::floats::{at_most, coerce, float, float_to_int};

/// `ChessyMoodBlend`: see the file. Reduced motion (`still`) changes at once.
#[derive(Debug, Clone, PartialEq)]
pub struct ChessyMoodBlend {
    still: bool,
    showing: Option<Expression>,
    from: ChessyMood,
    to: ChessyMood,
    mix: f32,
    at: [f32; 6],
    v: [f32; 6],
}

/// What travels on the spring: her brows' tilt, the lift of each, her ears, and how open each eye is.
fn goal(m: &ChessyMood) -> [f32; 6] {
    [m.brow_tilt, m.brow_lift_l, m.brow_lift_r, m.ears, m.open_l, m.open_r]
}

impl ChessyMoodBlend {
    /// `ChessyMoodBlend(still)`.
    #[must_use]
    pub fn new(still: bool) -> Self {
        let idle = ChessyMood::of(Expression::Idle);
        Self { still, showing: None, from: idle, to: idle, mix: 1.0, at: [0.0, 0.0, 0.0, 0.0, 1.0, 1.0], v: [0.0; 6] }
    }

    /// `showing`: the mood worn, none before the first.
    #[must_use]
    pub fn showing(&self) -> Option<Expression> {
        self.showing
    }

    /// `from`: the mood she leaves.
    #[must_use]
    pub fn from(&self) -> &ChessyMood {
        &self.from
    }

    /// `to`: the mood she goes to.
    #[must_use]
    pub fn to(&self) -> &ChessyMood {
        &self.to
    }

    /// `mix`: how far through the fade, 0 to 1.
    #[must_use]
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// `browTilt`, `browLiftL`, `browLiftR`, `ears`, `openL` and `openR` as they stand.
    #[must_use]
    pub fn stands(&self) -> [f32; 6] {
        self.at
    }

    /// `fromAlpha`: the old mood's parts' opacity.
    #[must_use]
    pub fn from_alpha(&self) -> f32 {
        coerce(2.0 * (1.0 - self.mix), 0.0, 1.0)
    }

    /// `toAlpha`: the new mood's parts' opacity.
    #[must_use]
    pub fn to_alpha(&self) -> f32 {
        coerce(2.0 * self.mix, 0.0, 1.0)
    }

    /// `busy`: whether it is still on its way: drawn every frame meanwhile.
    #[must_use]
    pub fn busy(&self) -> bool {
        let near = [0.05_f32, 0.05, 0.05, 0.05, 0.005, 0.005];
        let away = self.at.iter().zip(goal(&self.to)).zip(near).any(|((at, to), near)| (at - to).abs() > near);
        self.mix < 1.0 || away || self.v.iter().any(|v| v.abs() > 0.5)
    }

    /// `show`: wear `e` from now; the same mood again changes nothing.
    pub fn show(&mut self, e: Expression) {
        if self.showing == Some(e) {
            return;
        }
        let first = self.showing.is_none();
        self.showing = Some(e);
        let next = ChessyMood::of(e);
        if first || self.still {
            self.from = next;
            self.to = next;
            self.mix = 1.0;
            self.at = goal(&next);
            self.v = [0.0; 6];
            return;
        }
        // a change in the middle of a fade leaves from whichever of the two is showing more
        if self.mix >= 0.5 {
            self.from = self.to;
        }
        self.to = next;
        self.mix = 0.0;
    }

    /// `step`: one step, `dt` seconds after the last.
    pub fn step(&mut self, dt: f32) {
        if self.still {
            return;
        }
        let d = coerce(dt, 0.0, MAX_STEP / 1000.0);
        self.mix = at_most(self.mix + d * 1000.0 / FADE, 1.0);
        if self.mix >= 1.0 {
            self.from = self.to;
        }
        let pieces = float_to_int((d * 1000.0 / PIECE).ceil()).max(1);
        let h = d / float(pieces);
        let to = goal(&self.to);
        for _ in 0..pieces {
            for ((x, v), goal) in self.at.iter_mut().zip(&mut self.v).zip(to) {
                *v += (W * W * (goal - *x) - 2.0 * Z * W * *v) * h;
                *x += *v * h;
            }
        }
    }
}

/// The parts' cross-fade, in ms.
pub const FADE: f32 = 120.0;
/// The brows' and ears' spring: its natural frequency (rad/s).
pub const W: f32 = 18.0;
/// Its damping ratio.
pub const Z: f32 = 0.7;
