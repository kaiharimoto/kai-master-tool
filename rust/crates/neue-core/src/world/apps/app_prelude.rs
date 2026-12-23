//! `core/world/apps/AppPrelude.kt`: what an app's script sees beside `ygo.*`, the builders of its screen's widgets and
//! the seeded chance each call is given.
//!
//! Parity lane: `world-prelude`.

use crate::present::low_int;

/// `AppPrelude.MATH_FOR`: the global a call's seeded `Math` is made by.
pub const MATH_FOR: &str = "__mathFor";

/// `AppPrelude.JS`.
pub const JS: &str = include_str!("../prelude/app.js");

/// `seed(version, seq)`: the seed for a call, from the app's version and the event's number.
#[must_use]
pub fn seed(version: i32, seq: i64) -> i32 {
    let whole = i64::from(version.wrapping_mul(1_000_003)).wrapping_add(seq.wrapping_mul(7_919)).wrapping_add(1);
    low_int(whole)
}
