//! `core/shootout`: hands judged one at a time, and every card rated with its range from those answers (Phase S). The
//! fit is R4's, the rest R7.4a's.
//!
//! - [`math`]: the logistic curve, the normal quantiles of the ranges, and the small dense matrices and Cholesky
//!   factor the fit's Newton steps and Laplace ranges are made of.
//! - [`model`]: the decks hands are dealt from, the hands, the trials, the model's parameters and priors, the
//!   likelihood of each answer, the fit, and the numbers a person is shown.
//!
//! - [`bench`]: a deck and its opponent as the model numbers them, a session, its results and their words.
//! - [`select`]: which hand to show next, when enough is known, and the check against plain hands.
//! - [`store`]: the logs, the priors and the paths they are kept under.
//! - [`teach`]: what Ai is handed with a hand, and when it may judge alone.
//! - [`versus`]: card against card. [`sim`]: the made-up matchup and judges all of it is proved on.
//!
//! `exp`, `ln`, `pow` and `cos` are `crate::everywhere`'s here and never the system's own, so every device deals and rates the
//! same. They can differ from Kotlin's in the last place, so their lanes hold them within a stated tolerance
//! (`docs/rust/R4.md`).
//!
//! Where Kotlin throws (a `require` or an `error`), the port returns [`Thrown`], naming the exception's class.
//!
//! Parity lanes: `shootout-math`, `shootout-hands`, `shootout-fit` and `shootout-report`; each part names its own.

// The ports keep Kotlin's loops index for index and its one-letter names, so every sum runs in Kotlin's order and the
// two read side by side.
#![allow(clippy::needless_range_loop, clippy::many_single_char_names)]

pub mod bench;
pub mod math;
pub mod model;
pub mod select;
pub mod sim;
pub mod store;
pub mod teach;
pub mod versus;

/// What Kotlin threw where the port returns an error: the exception's class, by its simple name as the lanes record
/// it, and Kotlin's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thrown {
    /// The class's simple name: `IllegalArgumentException` for a `require`, `IllegalStateException` for an `error`,
    /// `NoSuchElementException` for a map's `getValue`, `ArrayIndexOutOfBoundsException` for an index past an array.
    pub class: &'static str,
    /// Kotlin's words, for a person.
    pub message: String,
}

impl Thrown {
    /// `require(false) { message }`.
    pub(crate) fn argument(message: impl Into<String>) -> Self {
        Self { class: "IllegalArgumentException", message: message.into() }
    }

    /// `error(message)`.
    pub(crate) fn state(message: impl Into<String>) -> Self {
        Self { class: "IllegalStateException", message: message.into() }
    }

    /// `Map.getValue` on a key the map does not hold.
    pub(crate) fn no_such_element(message: impl Into<String>) -> Self {
        Self { class: "NoSuchElementException", message: message.into() }
    }

    /// An array read past its end, or before its start.
    pub(crate) fn index(message: impl Into<String>) -> Self {
        Self { class: "ArrayIndexOutOfBoundsException", message: message.into() }
    }
}

impl std::fmt::Display for Thrown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.class, self.message)
    }
}

impl std::error::Error for Thrown {}

/// `Math.max` on two doubles, as Kotlin's `maxOf` reads: a NaN if either is, and 0.0 above -0.0. Not `f64::max`.
pub(crate) fn max_of(a: f64, b: f64) -> f64 {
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

/// `Math.min` on two doubles, as Kotlin's `minOf` reads: a NaN if either is, and -0.0 below 0.0. Not `f64::min`.
pub(crate) fn min_of(a: f64, b: f64) -> f64 {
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

/// `Double.coerceAtLeast(least)`: a plain comparison, so a NaN stays one.
pub(crate) fn at_least(value: f64, least: f64) -> f64 {
    if value < least { least } else { value }
}

/// An `Int` as a `Double`, as Kotlin's `toDouble` reads it: exact.
pub(crate) fn double(value: i32) -> f64 {
    f64::from(value)
}

/// A count or an index as a `Double`. Every count here is an `Int` in Kotlin, so it fits one.
pub(crate) fn double_of(value: usize) -> f64 {
    f64::from(i32::try_from(value).expect("an Int in Kotlin"))
}

/// A 64-bit FNV-1a over a text's UTF-16 units, as Shootout names a deck, a rubric and a trial's shuffles.
pub(crate) fn fnv(text: &str) -> i64 {
    text.encode_utf16().fold(-0x340d_631b_7bdd_dcdb_i64, |h, unit| (h ^ i64::from(unit)).wrapping_mul(0x100_0000_01b3))
}

/// [`fnv`] as its first twelve hexadecimal digits.
pub(crate) fn fnv_name(text: &str) -> String {
    let hex = format!("{:016x}", fnv(text));
    hex[..12].to_string()
}

/// `round(x).toInt()`: a half to even.
pub(crate) fn whole(x: f64) -> i32 {
    crate::layout::double_to_int(x.round_ties_even())
}
