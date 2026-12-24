//! `core/duel/dice/DiceMath.kt`: [`V3`] and [`Quat`]. Only `+`, `-`, `*`, `/` and `sqrt`, each correctly rounded, so a
//! throw is the same number on every machine and plays out to the same frames there. A product is never fused with a sum
//! (`mul_add`): that is another number.
//!
//! Parity lanes: `duel-dice`, `duel-die-faces`, `duel-dice-stage`, `duel-toss`.

use crate::kotlinx_class;

kotlinx_class! {
    /// `V3`: a point or a direction in the dice's world; one unit is a die's edge.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct V3 {
        /// `x`.
        "x" => pub x: f64 = 0.0,
        /// `y`.
        "y" => pub y: f64 = 0.0,
        /// `z`.
        "z" => pub z: f64 = 0.0,
    }
}

impl V3 {
    /// `V3.UP`.
    pub const UP: Self = Self { x: 0.0, y: 0.0, z: 1.0 };
    /// `V3.ZERO`.
    pub(crate) const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };

    /// A point or a direction by its three numbers.
    #[must_use]
    pub const fn of(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// `plus`.
    #[must_use]
    pub fn plus(self, o: Self) -> Self {
        Self::of(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    /// `minus`.
    #[must_use]
    pub fn minus(self, o: Self) -> Self {
        Self::of(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    /// `times`.
    #[must_use]
    pub fn times(self, k: f64) -> Self {
        Self::of(self.x * k, self.y * k, self.z * k)
    }

    /// `unaryMinus`: a nought becomes a minus nought, as Kotlin's does.
    pub(crate) fn neg(self) -> Self {
        Self::of(-self.x, -self.y, -self.z)
    }

    /// `dot`.
    #[must_use]
    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    /// `cross`, written as Kotlin writes it so a signed zero comes out the same.
    #[must_use]
    pub fn cross(self, o: Self) -> Self {
        Self::of(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }

    /// `length`.
    #[must_use]
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// `normalized()`: as it is when it has no length to speak of.
    #[must_use]
    pub fn normalized(self) -> Self {
        let length = self.length();
        if length < 1e-12 { self } else { self.times(1.0 / length) }
    }

    /// `rounded(places = 4)`.
    pub(crate) fn rounded(self) -> Self {
        self.rounded_to(4)
    }

    /// `rounded(places)`.
    pub(crate) fn rounded_to(self, places: i32) -> Self {
        Self::of(round(self.x, places), round(self.y, places), round(self.z, places))
    }
}

/// `V3.round`: half away from zero by `floor(n + 0.5)`, which is not Rust's `round` at every double.
pub(crate) fn round(v: f64, places: i32) -> f64 {
    let mut k = 1.0;
    for _ in 0..places {
        k *= 10.0;
    }
    let n = v * k;
    let r = if n >= 0.0 { (n + 0.5).floor() } else { -(-n + 0.5).floor() };
    r / k
}

kotlinx_class! {
    /// `Quat`: an orientation, a unit quaternion.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Quat {
        /// `w`.
        "w" => pub w: f64 = 1.0,
        /// `x`.
        "x" => pub x: f64 = 0.0,
        /// `y`.
        "y" => pub y: f64 = 0.0,
        /// `z`.
        "z" => pub z: f64 = 0.0,
    }
}

impl Quat {
    /// `Quat.IDENTITY`.
    pub const IDENTITY: Self = Self { w: 1.0, x: 0.0, y: 0.0, z: 0.0 };

    /// A turn by its four numbers.
    #[must_use]
    pub const fn of(w: f64, x: f64, y: f64, z: f64) -> Self {
        Self { w, x, y, z }
    }

    /// `times`: `o`'s turn, then this one.
    #[must_use]
    pub fn times(self, o: Self) -> Self {
        let Self { w, x, y, z } = self;
        Self {
            w: w * o.w - x * o.x - y * o.y - z * o.z,
            x: w * o.x + x * o.w + y * o.z - z * o.y,
            y: w * o.y - x * o.z + y * o.w + z * o.x,
            z: w * o.z + x * o.y - y * o.x + z * o.w,
        }
    }

    /// `rotate(v)`: `v` turned from the body's frame into the world's.
    #[must_use]
    pub fn rotate(self, v: V3) -> V3 {
        let q = V3::of(self.x, self.y, self.z);
        let t = q.cross(v).times(2.0);
        v.plus(t.times(self.w)).plus(q.cross(t))
    }

    /// `unrotate(v)`: `v` turned from the world's frame into the body's.
    pub(crate) fn unrotate(self, v: V3) -> V3 {
        Self { w: self.w, x: -self.x, y: -self.y, z: -self.z }.rotate(v)
    }

    /// `integrate(omega, dt)`: one step of spin in the world's frame, made a unit again.
    #[must_use]
    pub fn integrate(self, omega: V3, dt: f64) -> Self {
        let h = dt * 0.5;
        let dq = Self { w: 0.0, x: omega.x, y: omega.y, z: omega.z }.times(self);
        Self { w: self.w + dq.w * h, x: self.x + dq.x * h, y: self.y + dq.y * h, z: self.z + dq.z * h }.normalized()
    }

    /// `between(from, to)`: the shortest turn taking one direction onto another, both units.
    #[must_use]
    pub fn between(from: V3, to: V3) -> Self {
        let d = from.dot(to);
        if d < -0.999_999 {
            // Half a turn, about any axis square to `from`.
            let any = if from.x.abs() < 0.9 { V3::of(1.0, 0.0, 0.0) } else { V3::of(0.0, 1.0, 0.0) };
            let axis = any.cross(from).normalized();
            return Self { w: 0.0, x: axis.x, y: axis.y, z: axis.z };
        }
        let c = from.cross(to);
        Self { w: 1.0 + d, x: c.x, y: c.y, z: c.z }.normalized()
    }

    /// `nlerp(a, b, t)`: a blend close enough between two frames a sixtieth of a second apart.
    pub(crate) fn nlerp(a: Self, b: Self, t: f64) -> Self {
        let s = if a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z < 0.0 { -1.0 } else { 1.0 };
        Self {
            w: a.w + (b.w * s - a.w) * t,
            x: a.x + (b.x * s - a.x) * t,
            y: a.y + (b.y * s - a.y) * t,
            z: a.z + (b.z * s - a.z) * t,
        }
        .normalized()
    }

    /// `normalized()`: no turn at all for a turn of no length.
    #[must_use]
    pub fn normalized(self) -> Self {
        let n = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if n < 1e-12 { Self::IDENTITY } else { Self { w: self.w / n, x: self.x / n, y: self.y / n, z: self.z / n } }
    }

    /// `rounded(places = 5)`: each part rounded, then normalised again.
    pub(crate) fn rounded(self) -> Self {
        Self { w: round(self.w, 5), x: round(self.x, 5), y: round(self.y, 5), z: round(self.z, 5) }.normalized()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::float_cmp)]
    fn round_is_floor_of_a_half_more() {
        assert_eq!(round(1.234_56, 4), 1.2346);
        assert_eq!(round(-1.234_56, 4), -1.2346);
        assert_eq!(round(0.0, 4), 0.0);
        assert!(round(-0.000_01, 4).is_sign_negative(), "a small negative rounds to -0.0");
    }
}
