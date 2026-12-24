//! `core/duel/dice/Toss.kt`: one die or one coin thrown during the duel, as the log keeps it: let go by a hand
//! ([`Toss::die`], [`Toss::coin`]), or thrown from the corner when no hand made it ([`Toss::random_die`],
//! [`Toss::random_coin`]).
//!
//! Parity lane: `duel-toss`.

use super::math::{Quat, V3};
use super::sim::{ACROSS, ARENA_D, ARENA_W, COIN_R, INNER};
use super::throw::{DieStart, HELD, coerce_in, random_turn, slowed};
use crate::kotlin::random::Random;
use crate::kotlinx_class;

kotlinx_class! {
    /// `Toss`: where the throw leaves from, and how far past the thrower's field its far wall stands (`reach`, null
    /// before 1.1.9: the middle row).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Toss {
        /// `start`.
        "start" => pub start: DieStart = DieStart::default(),
        /// `reach`.
        "reach" => pub reach: Option<f64> = None,
    }
}

/// `CORNER`: where a throw with no hand behind it leaves from, over the Extra Deck's corner.
pub const CORNER: V3 = V3::of(1.2, ARENA_D - 1.2, HELD);

impl Toss {
    /// `rounded()`: the start rounded, and the reach held between the middle row and the far side, rounded too.
    #[must_use]
    pub fn rounded(&self) -> Self {
        let reach =
            self.reach.filter(|r| r.is_finite()).map(|r| V3::of(coerce_in(r, INNER, ACROSS), 0.0, 0.0).rounded().x);
        Self { start: self.start.rounded(), reach }
    }

    /// `far`: the far wall this throw meets.
    #[must_use]
    pub fn far(&self) -> f64 {
        self.reach.filter(|r| r.is_finite()).map_or(INNER, |r| coerce_in(r, INNER, ACROSS))
    }

    /// `fromCorner`: thrown from the corner by the Extra Deck (a click, a typed `roll`, Ai) rather than let go by a hand.
    #[must_use]
    pub fn from_corner(&self) -> bool {
        self.start.p == CORNER
    }

    /// `die(at, held, velocity, wobble, reach)`: the die let go by a hand at `at`, turned `held`: it rolls forward from the
    /// release's speed, twisted by how the drag curved.
    #[must_use]
    pub fn die(at: V3, held: Quat, velocity: V3, wobble: f64, reach: f64) -> Self {
        let v = slowed(velocity);
        let heading = if v.length() > 1e-6 { v.normalized() } else { V3::of(0.0, -1.0, 0.0) };
        let side = V3::UP.cross(heading);
        let roll = V3::UP.cross(v).times(1.7);
        let twist = heading.times(wobble + 4.0);
        let start = DieStart {
            p: clamp_into(V3::of(at.x, at.y, HELD), 0.9, reach),
            q: held,
            v: V3::of(v.x, v.y, 3.0),
            w: roll.plus(twist).plus(side.times(2.5)),
        };
        Self { start, reach: Some(reach) }.rounded()
    }

    /// `coin(at, held, velocity, wobble, reach)`: the coin let go by a hand: it goes up as it leaves, flipping end over end
    /// about the line square to the throw, faster the harder it is thrown.
    #[must_use]
    pub fn coin(at: V3, held: Quat, velocity: V3, wobble: f64, reach: f64) -> Self {
        let v = slowed(velocity).times(0.7);
        let speed = v.length();
        let heading = if speed > 1e-6 { v.normalized() } else { V3::of(0.0, -1.0, 0.0) };
        let side = V3::UP.cross(heading);
        let flip = side.times(22.0 + speed * 0.6);
        let twist = heading.times(wobble * 0.5).plus(V3::UP.times(wobble * 0.3));
        let start = DieStart {
            p: clamp_into(V3::of(at.x, at.y, HELD), COIN_R + 0.1, reach),
            q: held,
            v: V3::of(v.x, v.y, 14.0 + speed * 0.2),
            w: flip.plus(twist),
        };
        Self { start, reach: Some(reach) }.rounded()
    }

    /// `valid`: every number finite.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.start.numbers().iter().all(|n| n.is_finite()) && self.reach.is_none_or(f64::is_finite)
    }

    /// `randomDie(r)`: the die thrown from the corner toward the field's middle.
    pub(crate) fn random_die(r: &mut Random) -> Self {
        let vx = 9.0 + r.next_double() * 7.0;
        let vy = -(5.0 + r.next_double() * 5.0);
        let v = V3::of(vx, vy, 0.0);
        let q = random_turn(r);
        let w = V3::UP.cross(v).times(1.7).plus(V3::of(0.0, 0.0, (r.next_double() - 0.5) * 12.0));
        let toss = Self { start: DieStart { p: CORNER, q, v: V3::of(v.x, v.y, 3.0), w }, reach: None }.rounded();
        Self { start: DieStart { p: CORNER, ..toss.start }, ..toss }
    }

    /// `randomCoin(r)`: the coin flipped from the corner toward the field's middle.
    pub(crate) fn random_coin(r: &mut Random) -> Self {
        let vx = 5.0 + r.next_double() * 4.0;
        let vy = -(3.0 + r.next_double() * 3.0);
        let v = V3::of(vx, vy, 0.0);
        let side = V3::UP.cross(v).normalized();
        let flip = side.times(24.0 + r.next_double() * 10.0).plus(V3::UP.times((r.next_double() - 0.5) * 4.0));
        let vz = 15.0 + r.next_double() * 3.0;
        let toss =
            Self { start: DieStart { p: CORNER, q: Quat::IDENTITY, v: V3::of(v.x, v.y, vz), w: flip }, reach: None }
                .rounded();
        Self { start: DieStart { p: CORNER, ..toss.start }, ..toss }
    }
}

/// `clampInto(p, m, reach)`: held inside the walls the throw will meet.
fn clamp_into(p: V3, m: f64, reach: f64) -> V3 {
    let far = if reach.is_finite() { coerce_in(reach, INNER, ACROSS) } else { INNER };
    V3::of(coerce_in(p.x, m, ARENA_W - m), coerce_in(p.y, -far + m, ARENA_D - m), p.z)
}
