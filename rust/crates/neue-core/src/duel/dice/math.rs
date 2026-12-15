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
    /// `V3.UP`.
    pub(crate) const UP: Self = Self { x: 0.0, y: 0.0, z: 1.0 };

    pub(crate) const fn of(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub(crate) fn plus(self, o: Self) -> Self {
        Self::of(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    pub(crate) fn minus(self, o: Self) -> Self {
        Self::of(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    pub(crate) fn times(self, k: f64) -> Self {
        Self::of(self.x * k, self.y * k, self.z * k)
    }

    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    /// `cross`, written as Kotlin writes it so a signed zero comes out the same.
    pub(crate) fn cross(self, o: Self) -> Self {
        Self::of(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }

    pub(crate) fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub(crate) fn normalized(self) -> Self {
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

    pub(crate) fn normalized(self) -> Self {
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
