//! `core/shootout`: the shootout's fit (Phase S §2), ported in R4. Hands judged one at a time, and every card rated
//! with its range from those answers.
//!
//! - [`math`]: the logistic curve, the normal quantiles of the ranges, and the small dense matrices and Cholesky
//!   factor the fit's Newton steps and Laplace ranges are made of.
//! - [`model`]: the decks hands are dealt from, the hands, the trials, the model's parameters and priors, the
//!   likelihood of each answer, the fit, and the numbers a person is shown.
//!
//! The bench, the picker, the simulation, the stores, teaching and card against card (`bench`, `select`, `sim`,
//! `store`, `teach`, `versus`) are not ported here.
//!
//! Values that pass through `exp`, `ln` or `pow` can differ from Kotlin's in the last place on another system, so
//! their lanes hold them within a stated tolerance (`docs/rust/R4.md`); everything decided from them is exact.
//!
//! Where Kotlin throws (a `require` or an `error`), the port returns [`Thrown`], naming the exception's class.
//!
//! Parity lanes: `shootout-math`, `shootout-hands`, `shootout-fit` and `shootout-report`.

// The ports keep Kotlin's loops index for index and its one-letter names, so every sum runs in Kotlin's order and the
// two read side by side.
#![allow(clippy::needless_range_loop, clippy::many_single_char_names)]

pub mod bench;
pub mod math;
pub mod model;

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
