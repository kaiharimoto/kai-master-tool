//! What is to be over within a moment, measured. One measure says as much of the computer as of the app: one that stands still for a
//! second makes the best of apps late. So it is taken again, five times at most, and what is late every time is the app's doing.

use std::time::Duration;

/// `once`, the whole of what is tried, says how long the part that is to be quick took.
pub fn quick(bound: Duration, once: impl Fn() -> Duration) {
    let mut took = Vec::new();
    while took.len() < 5 {
        let this = once();
        if this < bound {
            return;
        }
        took.push(this);
    }
    panic!("not within {bound:?} once in {}: {took:?}", took.len());
}
