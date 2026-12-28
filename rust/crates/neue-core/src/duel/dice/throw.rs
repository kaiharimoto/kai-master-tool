//! `core/duel/dice/DiceThrow.kt`: [`DieStart`] and the opening roll's [`DiceThrow`], with the throw made from stamped
//! randomness when no hand made one ([`DiceThrow::random`]) and the one a hand lets go ([`DiceThrow::from_drag`]).
//!
//! Parity lane: `duel-toss`.

use std::f64::consts::PI;

use super::math::{Quat, V3};
use super::sim::{ARENA_D, ARENA_W};
use crate::everywhere::{cos, sin};
use crate::kotlin::random::Random;
use crate::kotlinx_class;

kotlinx_class! {
    /// `DieStart`: one die as it leaves the hand, in the seat's arena.
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct DieStart {
        /// `p`.
        "p" => pub p: V3 = V3::default(),
        /// `q`.
        "q" => pub q: Quat = Quat::default(),
        /// `v`.
        "v" => pub v: V3 = V3::default(),
        /// `w`.
        "w" => pub w: V3 = V3::default(),
    }
}

impl Default for V3 {
    fn default() -> Self {
        Self::of(0.0, 0.0, 0.0)
    }
}

impl Default for Quat {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl DieStart {
    /// Every number of it rounded: positions and speeds to four places, the turn to five.
    pub(crate) fn rounded(self) -> Self {
        Self { p: self.p.rounded(), q: self.q.rounded(), v: self.v.rounded(), w: self.w.rounded() }
    }

    /// Its thirteen numbers, in Kotlin's order.
    pub(crate) fn numbers(&self) -> [f64; 13] {
        let Self { p, q, v, w } = *self;
        [p.x, p.y, p.z, q.w, q.x, q.y, q.z, v.x, v.y, v.z, w.x, w.y, w.z]
    }
}

kotlinx_class! {
    /// `DiceThrow`: a throw of the opening roll's two dice.
    #[derive(Debug, Clone, PartialEq)]
    pub struct DiceThrow {
        /// `dice`.
        "dice" => pub dice: Vec<DieStart> = Vec::new(),
    }
}

/// `HELD`: how high the dice are held over the table.
pub const HELD: f64 = 1.6;
/// `SPREAD`: how far apart the two dice sit in the hand.
pub const SPREAD: f64 = 1.3;
/// `MAX_SPEED`: the fastest a fling throws.
const MAX_SPEED: f64 = 42.0;

/// `coerceIn` for a double, as Kotlin's: the bounds checked in order, so NaN stays NaN.
pub(crate) fn coerce_in(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

impl DiceThrow {
    /// `rounded()`: every number rounded, so the throw read back from the log is the throw simulated.
    #[must_use]
    pub fn rounded(&self) -> Self {
        Self { dice: self.dice.iter().map(|d| d.rounded()).collect() }
    }

    /// `valid`: two dice, every number finite.
    pub(crate) fn valid(&self) -> bool {
        self.dice.len() == 2 && self.dice.iter().all(|d| d.numbers().iter().all(|n| n.is_finite()))
    }

    /// `fromDrag`: the dice let go at `at`, turned `held`, at `velocity`, twisted by `wobble`.
    #[must_use]
    pub fn from_drag(at: V3, held: &[Quat], velocity: V3, wobble: f64) -> Self {
        let v = slowed(velocity);
        let heading = if v.length() > 1e-6 { v.normalized() } else { V3::of(0.0, -1.0, 0.0) };
        let side = V3::UP.cross(heading);
        let dice: Vec<DieStart> = [0.0_f64, 1.0]
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                let first = i == 0;
                let offset = side.times(if first { -SPREAD / 2.0 } else { SPREAD / 2.0 });
                let p = clamp_into(V3::of(at.x, at.y, HELD).plus(offset));
                let roll = V3::UP.cross(v).times(1.6 + 0.25 * k);
                let twist =
                    heading.times(wobble * (if first { 1.0 } else { -0.8 }) + 4.0 * (if first { 1.0 } else { -1.0 }));
                let spin = side.times(2.5 * (if first { 1.0 } else { -1.0 }));
                DieStart {
                    p,
                    q: held.get(i).copied().unwrap_or(Quat::IDENTITY),
                    v: V3::of(v.x * (1.0 - 0.06 * k), v.y * (1.0 + 0.05 * k), 3.0 + 0.8 * k),
                    w: roll.plus(twist).plus(spin),
                }
            })
            .collect();
        let gap = dice[0].p.minus(dice[1].p).length();
        let parted = if gap >= SPREAD * 0.95 {
            dice
        } else {
            let mid = dice[0].p.plus(dice[1].p).times(0.5);
            let m = 0.9 + SPREAD / 2.0;
            let cx = coerce_in(mid.x, m, ARENA_W - m);
            vec![
                DieStart { p: V3::of(cx - SPREAD / 2.0, mid.y, HELD), ..dice[0] },
                DieStart { p: V3::of(cx + SPREAD / 2.0, mid.y, HELD), ..dice[1] },
            ]
        };
        Self { dice: parted }.rounded()
    }

    /// `random(r)`: a throw with no hand behind it, from the near edge toward the far one.
    pub(crate) fn random(r: &mut Random) -> Self {
        let x = ARENA_W / 2.0 + (r.next_double() - 0.5) * 6.0;
        let y = ARENA_D - 1.2;
        let vx = (r.next_double() - 0.5) * 16.0;
        let vy = -(10.0 + r.next_double() * 7.0);
        let v = V3::of(vx, vy, 0.0);
        let held = [random_turn(r), random_turn(r)];
        let wobble = (r.next_double() - 0.5) * 16.0;
        Self::from_drag(V3::of(x, y, 0.0), &held, v, wobble)
    }
}

/// `capped`: a release's speed along the table, no faster than [`MAX_SPEED`].
pub(crate) fn slowed(velocity: V3) -> V3 {
    let v = V3::of(velocity.x, velocity.y, 0.0);
    let speed = v.length();
    if speed > MAX_SPEED { v.times(MAX_SPEED / speed) } else { v }
}

/// `randomTurn(r)`: a turn chosen evenly among all turns (Shoemake's).
///
/// Its `sin` and `cos` are the same on every system, and may differ from Kotlin's in the last place; the turn is rounded to
/// five places before it is written, so that reaches the log only at a rounding edge.
pub(crate) fn random_turn(r: &mut Random) -> Quat {
    let u1 = r.next_double();
    let u2 = r.next_double() * 2.0 * PI;
    let u3 = r.next_double() * 2.0 * PI;
    let a = (1.0 - u1).sqrt();
    let b = u1.sqrt();
    Quat { w: a * sin(u2), x: a * cos(u2), y: b * sin(u3), z: b * cos(u3) }.normalized()
}

fn clamp_into(p: V3) -> V3 {
    let m = 0.9;
    V3::of(coerce_in(p.x, m, ARENA_W - m), coerce_in(p.y, m, ARENA_D - m), p.z)
}
