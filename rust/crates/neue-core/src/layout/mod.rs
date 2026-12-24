//! How the builder lays the deck out, ported from `core/layout/`: the deck fitted to its column ([`deck_fit`],
//! [`deck_labels`], [`deck_box`]), broken into pieces by its groups ([`group_pieces`]), as Fitted's bands of group
//! blocks ([`group_bands`]) or Separate's rows ([`group_rows`]), reordered by drag ([`deck_reorder`]), the wheel's
//! zoom ([`deck_zoom`]) and the decklist picture's arithmetic ([`deck_list`]); the grid the builder's drops and arrow
//! keys run on ([`grid_fit`], [`grid_step`], [`grid_region`], [`grid_drop_resolver`]); the window's folded bars
//! ([`edge_reveal`]); how the page is shared between the panes ([`pane_budget`], [`form_factor`]); and a phone's pool dock
//! and card sizes ([`pool_dock`], [`phone_deck`]). Where a card's art is framed ([`art_frame`]) stands beside them, as in
//! Kotlin.
//!
//! The duel's table is here too: where everything stands ([`duel_layout`]), where every card is drawn ([`duel_frames`]) and
//! what the arrow keys walk ([`duel_focus`]); and a window is placed clear of what lies on it ([`clear_of`]).
//!
//! Every number here is Kotlin's: a `Float` is an `f32` and a `Double` an `f64`, each operation in the width Kotlin
//! does it in, an `Int` that can overflow wraps, and the few conversions and comparisons Rust spells differently are
//! the functions below, written out, since the crate takes no `as`.
//!
//! Parity lanes: `art-frame`, `clear-of`, `deck-fit`, `deck-reorder`, `duel-focus`, `duel-frames`, `duel-layout`, `grid`,
//! `group-bands`, `group-pieces`, `name-ink`, `panes`, `phone-deck`, `pool-dock` and `showcase`.

use std::cmp::Ordering;

pub mod art_crop;
pub mod art_frame;
pub mod clear_of;
pub mod deck_box;
pub mod deck_fit;
pub mod deck_labels;
pub mod deck_list;
pub mod deck_reorder;
pub mod deck_zoom;
pub mod duel_focus;
pub mod duel_frames;
pub mod duel_layout;
pub mod edge_reveal;
pub mod follow_scroll;
pub mod form_factor;
pub mod grid_drop_resolver;
pub mod grid_fit;
pub mod grid_region;
pub mod grid_step;
pub mod group_bands;
pub mod group_pieces;
pub mod group_rows;
pub mod name_ink;
pub mod pane_budget;
pub mod phone_deck;
pub mod pool_dock;
pub mod showcase;
pub mod slot;
pub mod text_first;
pub mod tool_fold;

/// What Kotlin throws where a layout function returns this instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thrown {
    /// `ArithmeticException`: an `Int` divided by zero.
    Arithmetic,
    /// `IndexOutOfBoundsException`: a position past a list's end.
    IndexOutOfBounds,
}

impl Thrown {
    /// The exception's simple name, as a lane records what Kotlin threw.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Thrown::Arithmetic => "ArithmeticException",
            Thrown::IndexOutOfBounds => "IndexOutOfBoundsException",
        }
    }
}

/// `Int.toFloat()`, and an `Int` met by a `Float` in Kotlin's arithmetic: the nearest float, a tie to the even one
/// (the JVM's `i2f`).
///
/// `n` is `high · 2^16 + low`, `low` from 0 to 65,535; both halves and `high · 2^16` are floats exactly, so their sum
/// is rounded once, as `i2f` rounds.
pub(crate) fn float(n: i32) -> f32 {
    let high = i16::try_from(n >> 16).unwrap_or_default();
    let low = u16::try_from(n & 0xffff).unwrap_or_default();
    f32::from(high) * 65_536.0 + f32::from(low)
}

/// `Double.toFloat()`: the nearest float, a tie to the even one, past the largest float an infinity (the JVM's
/// `d2f`). Read off the double's bits.
pub(crate) fn narrow(x: f64) -> f32 {
    if x.is_nan() {
        return f32::NAN;
    }
    let bits = x.to_bits();
    let sign = if bits >> 63 == 1 { 0x8000_0000 } else { 0 };
    let exponent = i64::try_from((bits >> 52) & 0x7ff).unwrap_or_default();
    let magnitude: u64 = if exponent == 0x7ff {
        0x7f80_0000
    } else if exponent == 0 {
        // A subnormal double is far below half the least float.
        0
    } else {
        let unbiased = exponent - 1023;
        if unbiased > 127 {
            0x7f80_0000
        } else {
            // The double's 53 bits, cut to the float's 24 (fewer where the float is subnormal), rounded.
            let mantissa = (bits & ((1 << 52) - 1)) | (1 << 52);
            let shift = if unbiased >= -126 { 29 } else { 29 + (-126 - unbiased) };
            let kept = if shift >= 64 {
                0
            } else {
                let shift = u32::try_from(shift).unwrap_or(63);
                let whole = mantissa >> shift;
                let rest = mantissa & ((1 << shift) - 1);
                let half = 1 << (shift - 1);
                if rest > half || (rest == half && whole & 1 == 1) { whole + 1 } else { whole }
            };
            if unbiased >= -126 {
                // The kept bits carry the float's leading one: a carry out of them steps the exponent, to infinity
                // past the largest float.
                (u64::try_from(unbiased + 126).unwrap_or_default() << 23) + kept
            } else {
                kept
            }
        }
    };
    f32::from_bits(u32::try_from(magnitude).unwrap_or(0x7f80_0000) | sign)
}

/// `Double.toInt()`: toward zero, a NaN 0, past either end the end (the JVM's `d2i`).
pub(crate) fn double_to_int(x: f64) -> i32 {
    if x.is_nan() {
        return 0;
    }
    if x >= 2_147_483_647.0 {
        return i32::MAX;
    }
    if x <= -2_147_483_648.0 {
        return i32::MIN;
    }
    // Under 2^31 either way: the whole part, read off its bits.
    let bits = x.trunc().to_bits();
    let exponent = i64::try_from((bits >> 52) & 0x7ff).unwrap_or_default() - 1023;
    if exponent < 0 {
        return 0;
    }
    let mantissa = (bits & ((1 << 52) - 1)) | (1 << 52);
    let whole = i64::try_from(mantissa >> u32::try_from(52 - exponent).unwrap_or(52)).unwrap_or_default();
    i32::try_from(if x < 0.0 { -whole } else { whole }).unwrap_or_default()
}

/// `Float.toInt()`: [`double_to_int`] of the same value, which a float widens to exactly (the JVM's `f2i`).
pub(crate) fn float_to_int(x: f32) -> i32 {
    double_to_int(f64::from(x))
}

/// `minOf` and `kotlin.math.min` on two floats: `Math.min`, a NaN if either is, and -0.0 below 0.0. Not `f32::min`,
/// which drops a NaN.
pub(crate) fn min(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if b.is_nan() {
        b
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { a } else { b }
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `maxOf` and `kotlin.math.max` on two floats: `Math.max`, a NaN if either is, and 0.0 above -0.0.
pub(crate) fn max(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if b.is_nan() {
        b
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { b } else { a }
    } else if a >= b {
        a
    } else {
        b
    }
}

/// `Float.coerceAtLeast(least)`: a plain comparison, so a NaN stays one. Not `f32::max`.
pub(crate) fn at_least(value: f32, least: f32) -> f32 {
    if value < least { least } else { value }
}

/// `Float.coerceAtMost(most)`.
pub(crate) fn at_most(value: f32, most: f32) -> f32 {
    if value > most { most } else { value }
}

/// `Float.coerceIn(least, most)`. Kotlin throws where `least > most`; no caller in the layout can give such a range
/// (each is a pair of constants, or a value and the least of it and something), so the comparisons alone are kept.
pub(crate) fn coerce(value: f32, least: f32, most: f32) -> f32 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}

/// `Float.compareTo`, which `sortedBy`, `compareBy`, `minBy` and `maxWithOrNull` order floats by: `Float.compare`,
/// -0.0 below 0.0 and every NaN equal and above everything.
pub(crate) fn compare(a: f32, b: f32) -> Ordering {
    if a < b {
        return Ordering::Less;
    }
    if a > b {
        return Ordering::Greater;
    }
    let bits = |x: f32| -> i32 {
        let raw = if x.is_nan() { 0x7fc0_0000 } else { x.to_bits() };
        i32::from_ne_bytes(raw.to_ne_bytes())
    };
    bits(a).cmp(&bits(b))
}

/// `kotlin.math.ln` on a float: the double's logarithm, narrowed.
pub(crate) fn ln(x: f32) -> f32 {
    narrow(f64::from(x).ln())
}

/// `kotlin.math.exp` on a float: the double's exponential, narrowed.
pub(crate) fn exp(x: f32) -> f32 {
    narrow(f64::from(x).exp())
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // Each answer is held to one float exactly; a zero's sign is held by its bits.
mod tests {
    use super::*;

    #[test]
    fn an_int_becomes_the_nearest_float() {
        assert_eq!(float(0).to_bits(), 0.0_f32.to_bits());
        assert_eq!(float(-1), -1.0);
        assert_eq!(float(16_777_216), 16_777_216.0);
        // 2^24 + 1 is a tie between 2^24 and 2^24 + 2: to the even one.
        assert_eq!(float(16_777_217), 16_777_216.0);
        assert_eq!(float(16_777_219), 16_777_220.0);
        assert_eq!(float(i32::MAX), 2_147_483_648.0);
        assert_eq!(float(i32::MIN), -2_147_483_648.0);
        assert_eq!(float(-16_777_217), -16_777_216.0);
    }

    #[test]
    fn a_double_narrows_to_the_nearest_float() {
        let one = 1.0_f32;
        assert_eq!(narrow(1.0), one);
        assert_eq!(narrow(0.1), 0.1_f32);
        // Exactly between 1 and the float after it: to the even one, 1.
        assert_eq!(narrow(1.0 + 2.0_f64.powi(-24)), one);
        assert_eq!(narrow(1.0 + 3.0 * 2.0_f64.powi(-24)), 1.0 + 2.0_f32.powi(-22));
        assert_eq!(narrow(1.0 + 2.0_f64.powi(-24) + 2.0_f64.powi(-40)), 1.0 + 2.0_f32.powi(-23));
        assert_eq!(narrow(f64::from(f32::MAX)), f32::MAX);
        assert_eq!(narrow(f64::from(f32::MAX) * (1.0 + 2.0_f64.powi(-25))), f32::MAX);
        assert_eq!(narrow(f64::from(f32::MAX) * (1.0 + 2.0_f64.powi(-24))), f32::INFINITY);
        assert_eq!(narrow(1e300), f32::INFINITY);
        assert_eq!(narrow(-1e300), f32::NEG_INFINITY);
        assert_eq!(narrow(f64::NEG_INFINITY), f32::NEG_INFINITY);
        assert!(narrow(f64::NAN).is_nan());
        assert_eq!(narrow(-0.0).to_bits(), (-0.0_f32).to_bits());
        // Subnormal floats, and half the least of them, a tie to the even zero.
        assert_eq!(narrow(2.0_f64.powi(-149)).to_bits(), 1);
        assert_eq!(narrow(2.0_f64.powi(-150)).to_bits(), 0);
        assert_eq!(narrow(3.0 * 2.0_f64.powi(-150)).to_bits(), 2);
        assert_eq!(narrow(2.0_f64.powi(-150) * 1.000_001).to_bits(), 1);
        assert_eq!(narrow(f64::from(f32::MIN_POSITIVE)), f32::MIN_POSITIVE);
        assert_eq!(narrow(f64::from(f32::MIN_POSITIVE) * (1.0 - 2.0_f64.powi(-30))), f32::MIN_POSITIVE);
        assert_eq!(narrow(1e-320).to_bits(), 0);
    }

    #[test]
    fn a_double_cuts_toward_zero_and_saturates() {
        assert_eq!(double_to_int(f64::NAN), 0);
        assert_eq!(double_to_int(2.9), 2);
        assert_eq!(double_to_int(-2.9), -2);
        assert_eq!(double_to_int(-0.5), 0);
        assert_eq!(double_to_int(1e10), i32::MAX);
        assert_eq!(double_to_int(2_147_483_647.5), i32::MAX);
        assert_eq!(double_to_int(-2_147_483_648.5), i32::MIN);
        assert_eq!(double_to_int(-2_147_483_647.5), -2_147_483_647);
        assert_eq!(double_to_int(f64::NEG_INFINITY), i32::MIN);
        assert_eq!(double_to_int(1_073_741_824.0), 1_073_741_824);
        assert_eq!(float_to_int(5.7), 5);
        assert_eq!(float_to_int(f32::INFINITY), i32::MAX);
    }

    #[test]
    fn min_and_max_are_javas() {
        assert!(min(f32::NAN, 1.0).is_nan() && min(1.0, f32::NAN).is_nan());
        assert!(max(f32::NAN, 1.0).is_nan() && max(1.0, f32::NAN).is_nan());
        assert!(min(0.0, -0.0).is_sign_negative() && min(-0.0, 0.0).is_sign_negative());
        assert!(max(0.0, -0.0).is_sign_positive() && max(-0.0, 0.0).is_sign_positive());
        assert_eq!(min(2.0, 3.0), 2.0);
        assert_eq!(max(2.0, 3.0), 3.0);
        assert_eq!(compare(-0.0, 0.0), Ordering::Less);
        assert_eq!(compare(f32::NAN, f32::INFINITY), Ordering::Greater);
        assert_eq!(compare(-f32::NAN, f32::NAN), Ordering::Equal);
        assert_eq!(compare(1.0, 1.0), Ordering::Equal);
        assert!(at_least(f32::NAN, 0.0).is_nan());
        assert!(coerce(f32::NAN, 0.0, 1.0).is_nan());
    }
}
