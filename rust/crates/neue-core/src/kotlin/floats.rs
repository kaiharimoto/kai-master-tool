//! `kotlin.math` on floats and doubles, for what moves by a clock (Ai's face, Chessy, her toys and her gifts).
//!
//! On the JVM a `Float` through `sin`, `cos`, `exp`, `pow` and their kind goes through the double's function and is cut
//! back to a float, so each is written that way here. The double's last place is the platform's own, and the cut takes it
//! off but for about one value in 2^29.

pub(crate) use crate::layout::{
    at_least, at_most, coerce, double_to_int, exp, float, float_to_int, ln, max, min, narrow,
};

/// `PI.toFloat()`.
pub(crate) const PI: f32 = std::f32::consts::PI;

/// `(2 * PI).toFloat()`.
pub(crate) const TAU: f32 = std::f32::consts::TAU;

/// `sin(Float)`.
pub(crate) fn sin(x: f32) -> f32 {
    narrow(f64::from(x).sin())
}

/// `cos(Float)`.
pub(crate) fn cos(x: f32) -> f32 {
    narrow(f64::from(x).cos())
}

/// `tanh(Double).toFloat()` of a float.
pub(crate) fn tanh(x: f32) -> f32 {
    narrow(f64::from(x).tanh())
}

/// `Float.pow`, by a float or by an `Int`.
pub(crate) fn pow(x: f32, n: f32) -> f32 {
    narrow(f64::from(x).powf(f64::from(n)))
}

/// `hypot` on two floats.
pub(crate) fn hypot(x: f32, y: f32) -> f32 {
    narrow(crate::kotlin::hypot::hypot(f64::from(x), f64::from(y)))
}

/// `sign(Float)`: -1, 1, or the zero or the NaN it is given. Not `f32::signum`, which has none of the last two.
pub(crate) fn sign(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// How far `x` is past the whole number below it.
pub(crate) fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// The ease every one of these files has its own copy of: 0 at `a`, 1 at `b`, level at both.
pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let u = coerce((x - a) / (b - a), 0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// `Float.roundToInt()`: a half up.
pub(crate) fn round_to_int(x: f32) -> i32 {
    crate::ai::round_to_int(f64::from(x))
}

/// `usize` as the `Int` it is in Kotlin, for a small count met by a float.
pub(crate) fn of(n: usize) -> f32 {
    float(i32::try_from(n).unwrap_or(i32::MAX))
}

/// `Double.coerceIn`.
pub(crate) fn coerce64(value: f64, least: f64, most: f64) -> f64 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_keeps_a_zero_and_a_nan() {
        assert_eq!(sign(3.5), 1.0);
        assert_eq!(sign(-0.1), -1.0);
        assert_eq!(sign(-0.0).to_bits(), (-0.0_f32).to_bits());
        assert_eq!(sign(0.0).to_bits(), 0.0_f32.to_bits());
        assert!(sign(f32::NAN).is_nan());
    }

    #[test]
    fn a_half_goes_up() {
        assert_eq!(round_to_int(2.5), 3);
        assert_eq!(round_to_int(-2.5), -2);
        assert_eq!(fract(-0.25), 0.75);
        assert_eq!(smooth(1.0, 3.0, 2.0), 0.5);
        assert_eq!(coerce64(2.0, 0.0, 1.0), 1.0);
        assert_eq!(coerce64(-2.0, 0.0, 1.0), 0.0);
    }
}
