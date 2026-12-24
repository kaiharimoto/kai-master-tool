//! `core/ai/avatar/AvatarPlay.kt`: how the face answers a hand: a tap, a double tap, poking, petting, holding it down and
//! being looked at. Each answer is a face, how long it is worn and a short line. Time is seconds on any clock.
//!
//! Parity lane: `avatar-mood`.

use super::expression::Expression;
use crate::kotlin::floats::sign;

/// `Reaction`: a face, how long it is worn, and a short line for the composer beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Reaction {
    pub face: Expression,
    pub seconds: f64,
    pub line: &'static str,
}

const fn say(face: Expression, seconds: f64, line: &'static str) -> Reaction {
    Reaction { face, seconds, line }
}

/// `AvatarPlay`: see the file.
#[derive(Debug, Clone, PartialEq)]
pub struct AvatarPlay {
    taps: Vec<f64>,
    tap_turn: usize,
    last_sign: f32,
    travel: f32,
    turns: i32,
    last_stroke: f64,
    petted: i32,
    pet_at: f64,
    annoyed_at: f64,
}

impl Default for AvatarPlay {
    fn default() -> Self {
        Self {
            taps: Vec::new(),
            tap_turn: 0,
            last_sign: 0.0,
            travel: 0.0,
            turns: 0,
            last_stroke: 0.0,
            petted: 0,
            pet_at: -100.0,
            annoyed_at: -100.0,
        }
    }
}

impl AvatarPlay {
    /// `tap`: a single tap, `asleep` when the face was sleeping.
    pub fn tap(&mut self, now: f64, asleep: bool) -> Reaction {
        self.taps.retain(|t| now - t <= POKE_WINDOW);
        self.taps.push(now);
        if asleep {
            self.taps.clear();
            return say(Expression::Waking, 3.0, "Mm… I'm awake.");
        }
        if self.taps.len() >= POKES {
            self.taps.clear();
            self.annoyed_at = now;
            return say(Expression::Angry, 2.2, "Hey. That tickles.");
        }
        // Just annoyed, a gentle tap makes up.
        if now - self.annoyed_at < 6.0 {
            self.annoyed_at = -100.0;
            return say(Expression::Shy, 2.2, "…Fine. You're forgiven.");
        }
        let answer = TAPS[self.tap_turn % TAPS.len()];
        self.tap_turn += 1;
        answer
    }

    /// `doubleTap`: two taps together.
    pub fn double_tap(&mut self) -> Reaction {
        self.taps.clear();
        say(Expression::Love, 2.6, "(♡▽♡)")
    }

    /// `hold`: pressed and held past [`HOLD`]; `longer` once it has been held a while more.
    #[must_use]
    pub fn hold(&self, longer: bool) -> Reaction {
        if longer { say(Expression::Shy, 2.5, "You can let go now…") } else { say(Expression::Surprised, 1.6, "Oh.") }
    }

    /// `stroke`: the pointer moved `dx` across the face at `now`: back and forth enough, it is being petted. None until it
    /// is; then the answer, once per stroke, warmer the longer it goes on.
    pub fn stroke(&mut self, dx: f32, now: f64, asleep: bool) -> Option<Reaction> {
        if now - self.last_stroke > STROKE_GAP {
            self.travel = 0.0;
            self.turns = 0;
            self.last_sign = 0.0;
            self.petted = 0;
        }
        self.last_stroke = now;
        self.travel += dx.abs();
        let s = sign(dx);
        if s != 0.0 && self.last_sign != 0.0 && s != self.last_sign {
            self.turns += 1;
        }
        if s != 0.0 {
            self.last_sign = s;
        }
        if self.turns < PET_TURNS || self.travel < PET_TRAVEL || now - self.pet_at < PET_EVERY {
            return None;
        }
        self.turns = 0;
        self.travel = 0.0;
        self.pet_at = now;
        self.petted += 1;
        Some(if asleep {
            say(Expression::Sleeping, 3.0, "(－ω－)zzZ… mm.")
        } else if self.petted >= 3 {
            say(Expression::Love, 3.0, "I could get used to this.")
        } else if self.petted == 2 {
            say(Expression::Delighted, 2.5, "Mm, that's nice.")
        } else {
            say(Expression::Shy, 2.2, "Oh — hello.")
        })
    }

    /// `dwell`: the pointer has rested on the face `seconds` without a click.
    #[must_use]
    pub fn dwell(&self, seconds: f64) -> Option<Reaction> {
        (seconds >= DWELL).then(|| say(Expression::Shy, 2.0, "…You're staring."))
    }
}

/// Taps this near each other are poking.
pub const POKES: usize = 5;
/// Seconds poking is counted over.
pub const POKE_WINDOW: f64 = 2.2;
/// Seconds pressed before it is a hold.
pub const HOLD: f64 = 0.6;
/// Seconds before it is a long one.
pub const HOLD_LONGER: f64 = 2.0;
/// Seconds without a move that end a stroke.
pub const STROKE_GAP: f64 = 0.6;
/// Turns of the hand before it is petting.
pub const PET_TURNS: i32 = 3;
/// How far the hand goes before it is petting.
pub const PET_TRAVEL: f32 = 60.0;
/// Petting is answered at most this often, so a long stroke is a warming, not a chatter.
pub const PET_EVERY: f64 = 1.2;
/// Seconds of being looked at before it says so.
pub const DWELL: f64 = 4.0;

/// `TAPS`: taps, in turn: never the same answer twice running.
pub const TAPS: [Reaction; 4] = [
    say(Expression::Surprised, 1.4, "Hm?"),
    say(Expression::Wink, 1.8, "(＾_−)☆"),
    say(Expression::Delighted, 1.8, "Hi there."),
    say(Expression::Listening, 1.8, "I'm listening."),
];
