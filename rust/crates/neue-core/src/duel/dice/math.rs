//! `core/duel/dice/DiceMath.kt`: [`V3`] and [`Quat`], as much as stamping a throw needs. Only `+`, `-`, `*`, `/` and
//! `sqrt`, each correctly rounded, so a throw is the same number on every machine.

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
    /// `V3.ZERO`.
    pub(crate) const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };

    /// `V3.UP`.
    pub(crate) const UP: Self = Self { x: 0.0, y: 0.0, z: 1.0 };

    /// `V3(x, y, z)`.
    #[must_use]
    pub const fn of(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// `+`.
    #[must_use]
    pub fn plus(self, o: Self) -> Self {
        Self::of(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    /// `-`.
    #[must_use]
    pub fn minus(self, o: Self) -> Self {
        Self::of(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    /// `* k`.
    #[must_use]
    pub fn times(self, k: f64) -> Self {
        Self::of(self.x * k, self.y * k, self.z * k)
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

    pub(crate) fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// `normalized`.
    #[must_use]
    pub fn normalized(self) -> Self {
        let length = self.length();
        if length < 1e-12 { self } else { self.times(1.0 / length) }
    }

    /// `rounded(places = 4)`.
    pub(crate) fn rounded(self) -> Self {
        Self::of(round(self.x, 4), round(self.y, 4), round(self.z, 4))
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
    pub(crate) const IDENTITY: Self = Self { w: 1.0, x: 0.0, y: 0.0, z: 0.0 };

    /// `Quat(w, x, y, z)`.
    #[must_use]
    pub const fn of(w: f64, x: f64, y: f64, z: f64) -> Self {
        Self { w, x, y, z }
    }

    /// `times`: this turn after `o`.
    #[must_use]
    pub fn times(self, o: Self) -> Self {
        Self::of(
            self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
            self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
        )
    }

    /// `rotate`: `v` turned from the body's frame into the world's.
    #[must_use]
    pub fn rotate(self, v: V3) -> V3 {
        let q = V3::of(self.x, self.y, self.z);
        let t = q.cross(v).times(2.0);
        v.plus(t.times(self.w)).plus(q.cross(t))
    }

    /// `integrate`: one step of spin `omega` (world frame, radians a second) for `dt` seconds, renormalised.
    pub(crate) fn integrate(self, omega: V3, dt: f64) -> Self {
        let h = dt * 0.5;
        let dq = Self::of(0.0, omega.x, omega.y, omega.z).times(self);
        Self::of(self.w + dq.w * h, self.x + dq.x * h, self.y + dq.y * h, self.z + dq.z * h).normalized()
    }

    /// `Quat.nlerp`: `t` of the way from `a` to `b`, the short way round.
    pub(crate) fn nlerp(a: Self, b: Self, t: f64) -> Self {
        let s = if a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z < 0.0 { -1.0 } else { 1.0 };
        Self::of(
            a.w + (b.w * s - a.w) * t,
            a.x + (b.x * s - a.x) * t,
            a.y + (b.y * s - a.y) * t,
            a.z + (b.z * s - a.z) * t,
        )
        .normalized()
    }

    /// `normalized`.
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
