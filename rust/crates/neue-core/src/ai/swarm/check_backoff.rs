//! `core/ai/swarm/CheckBackoff.kt`: a line whose check keeps failing waits before it is checked again: half an hour, doubling,
//! half a day at most.
//!
//! Parity lane: `swarm-campaign`.

/// `CheckBackoff.BASE_MS`.
pub const BASE_MS: i64 = 30 * 60_000;
/// `CheckBackoff.MOST_MS`.
pub const MOST_MS: i64 = 12 * 60 * 60_000;

/// `CheckBackoff.waitMs(fails)`.
#[must_use]
pub fn wait_ms(fails: i32) -> i64 {
    match u32::try_from(fails) {
        Err(_) | Ok(0) => 0,
        Ok(n) => (BASE_MS << (n - 1).min(10)).min(MOST_MS),
    }
}

/// `CheckBackoff.due(fails, lastAt, now)`.
#[must_use]
pub fn due(fails: i32, last_at: i64, now: i64) -> bool {
    now.wrapping_sub(last_at) >= wait_ms(fails)
}
