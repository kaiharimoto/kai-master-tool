//! `core/duel/dice/Toss.kt`: one die or one coin thrown during the duel, as the log keeps it, and the throw made from
//! the corner when no hand made one ([`Toss::random_die`], [`Toss::random_coin`]).

use super::math::{Quat, V3};
use super::sim::{ACROSS, ARENA_D, INNER};
use super::throw::{DieStart, HELD, coerce_in, random_turn};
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
const CORNER: V3 = V3::of(1.2, ARENA_D - 1.2, HELD);

impl Toss {
    /// `rounded()`: the start rounded, and the reach held between the middle row and the far side, rounded too.
    pub(crate) fn rounded(&self) -> Self {
        let reach =
            self.reach.filter(|r| r.is_finite()).map(|r| V3::of(coerce_in(r, INNER, ACROSS), 0.0, 0.0).rounded().x);
        Self { start: self.start.rounded(), reach }
    }

    /// `valid`: every number finite.
    pub(crate) fn valid(&self) -> bool {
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
