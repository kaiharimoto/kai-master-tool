//! `core/ai/course/HumanPace.kt`: how fast the study may load pages, as a person reads and never faster.
//!
//! Parity lane: `course-guard`.

use super::course::Course;
use crate::ai::{double_to_long, long_to_double};

/// `HumanPace.MIN_GAP_MS`.
pub const MIN_GAP_MS: i64 = 12_000;
/// `HumanPace.JITTER_MS`.
pub const JITTER_MS: i64 = 18_000;
/// `HumanPace.DAILY`: the pages a day.
pub const DAILY: i32 = 150;
const DAY_MS: i64 = 86_400_000;

/// `HumanPace.wait(last, now, roll)`: how long to wait before the next page; `last` 0 when none was loaded yet.
#[must_use]
pub fn wait(last: i64, now: i64, roll: f64) -> i64 {
    if last <= 0 {
        return 0;
    }
    // `coerceIn` hands a NaN back as it is, as `clamp` does, and `toLong` makes it 0.
    let rolled = roll.clamp(0.0, 1.0);
    let gap = MIN_GAP_MS + double_to_long(long_to_double(JITTER_MS) * rolled);
    // No longer than the gap: with the clock set back it would be as long as it was set back (B1329).
    last.wrapping_add(gap).wrapping_sub(now).max(0).min(gap)
}

/// `HumanPace.loaded(course, now)`: one more page loaded, the count starting again on a new day.
#[must_use]
pub fn loaded(course: &Course, now: i64) -> Course {
    let day = now / DAY_MS;
    if counts(course.loads_day, day) {
        Course { loads: course.loads.wrapping_add(1), ..course.clone() }
    } else {
        Course { loads_day: day, loads: 1, ..course.clone() }
    }
}

/// `HumanPace.spent(course, now)`: whether today's pages are spent.
#[must_use]
pub fn spent(course: &Course, now: i64) -> bool {
    spent_on(course.loads_day, course.loads, now)
}

/// `HumanPace.spent(kept, loads, now)`: the same of `loads` pages counted on the day `kept`.
#[must_use]
pub fn spent_on(kept: i64, loads: i32, now: i64) -> bool {
    counts(kept, now / DAY_MS) && loads >= DAILY
}

/// `HumanPace.counts(kept, day)`: whether pages counted on the day `kept` still count on `day`: where the clock is set back over
/// midnight too (B1306).
#[must_use]
pub fn counts(kept: i64, day: i64) -> bool {
    (0..=1).contains(&kept.wrapping_sub(day))
}

/// `HumanPace.untilTomorrow(now)`: how long until the next day begins.
#[must_use]
pub fn until_tomorrow(now: i64) -> i64 {
    DAY_MS - now % DAY_MS
}
