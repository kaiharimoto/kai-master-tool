//! `core/motion/DeskLean.kt`'s `approach`, which Ai's avatar follows a caret with; the deck's lean is R7's.
//!
//! Parity lane: `world-path`.

use crate::layout::narrow;

/// `DeskLean.approach(current, target, dtSeconds, halfLife)`: half the way there every `half_life`, whatever the frames.
#[must_use]
pub fn approach(current: f32, target: f32, dt_seconds: f32, half_life: f32) -> f32 {
    if dt_seconds <= 0.0 {
        return current;
    }
    if half_life <= 0.0 {
        return target;
    }
    // `Float.pow` goes through the double's.
    let k = narrow(0.5_f64.powf(f64::from(dt_seconds / half_life)));
    target + (current - target) * k
}
