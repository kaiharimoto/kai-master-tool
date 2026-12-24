//! `core/perf/RestGiveBackPlan.kt`: what the desktop app tells its Java runtime at rest, so that it gives memory back, and in
//! what order. The Rust app has no such runtime; this is held for the reference.
//!
//! Parity lane: `operator-updates`.

use crate::ai::long_to_double;
use crate::kotlin::double_to_string;

/// `Flags`: the three settings, 0 for no periodic collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags {
    /// The least of the heap kept free, in %.
    pub min_free: i32,
    /// The most.
    pub max_free: i32,
    /// How often it collects with nothing else collecting.
    pub periodic_ms: i64,
}

/// `AT_REST`.
pub const AT_REST: Flags = Flags { min_free: 10, max_free: 30, periodic_ms: 300_000 };
/// `JDK_DEFAULTS`.
pub const JDK_DEFAULTS: Flags = Flags { min_free: 40, max_free: 70, periodic_ms: 0 };
/// `HOLD_MS`: rest lasts this long before anything is given back.
pub const HOLD_MS: i64 = 120_000;
/// `MIN_FREE`.
pub const MIN_FREE: &str = "MinHeapFreeRatio";
/// `MAX_FREE`.
pub const MAX_FREE: &str = "MaxHeapFreeRatio";
/// `PERIODIC`.
pub const PERIODIC: &str = "G1PeriodicGCInterval";

/// `steps(from, to)`: the settings in an order that keeps the least under the most at every step.
///
/// # Errors
///
/// Where Kotlin throws: a least above its most.
pub fn steps(from: Flags, to: Flags) -> Result<Vec<(&'static str, String)>, String> {
    if to.min_free > to.max_free {
        return Err(format!("{MIN_FREE} {} is above {MAX_FREE} {}", to.min_free, to.max_free));
    }
    let mut out = vec![(MIN_FREE, to.min_free.to_string()), (MAX_FREE, to.max_free.to_string())];
    if to.min_free > from.max_free {
        out.reverse();
    }
    out.push((PERIODIC, to.periodic_ms.to_string()));
    Ok(out)
}

/// `words(f)`: what the log says of them.
#[must_use]
pub fn words(f: Flags) -> String {
    let every = if f.periodic_ms > 0 {
        let minutes = double_to_string(long_to_double(f.periodic_ms) / 60_000.0);
        format!("a collection every {minutes} min with none other")
    } else {
        "no periodic collection".to_string()
    };
    format!("heap kept {}–{} % free, {every}", f.min_free, f.max_free)
}
