//! `AwakeClock` (B1305): the time a recording goes by, without what this computer slept through and without what its clock was set on or
//! back meanwhile. The lid shut for an hour in a seminar put all that was done after it an hour past the sound of the same moment.
//!
//! Whoever records looks at least every few seconds, paused or not: thirty seconds without a look is sleep, as for a crew. On Windows a
//! steady clock runs on while the machine sleeps, so a take goes by this too.

use std::sync::{Mutex, PoisonError};

/// `ASLEEP_MS`.
const ASLEEP_MS: i64 = 30_000;
/// Back by less is two looks that crossed.
const A_SECOND_MS: i64 = 1_000;

/// When it was last looked at, and what was left out by then.
#[derive(Debug, Default)]
pub(crate) struct AwakeClock(Mutex<Option<(i64, i64)>>);

impl AwakeClock {
    /// `read()`, where the machine's own clock says `at`.
    pub fn of(&self, at: i64) -> i64 {
        let mut looked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (seen, left) = looked.unwrap_or((at, 0));
        let step = at.saturating_sub(seen);
        if (-A_SECOND_MS..0).contains(&step) {
            return seen - left;
        }
        let left = if (0..ASLEEP_MS).contains(&step) { left } else { left.saturating_add(step) };
        *looked = Some((at, left));
        at - left
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use neue_core::ai::seminar::seminar::MARK;
    use neue_core::ai::seminar::seminar_recorder::SeminarRecorder;

    use super::AwakeClock;

    #[test]
    fn a_seminar_goes_on_where_it_was_after_the_lid_was_shut_and_the_clock_set() {
        const HOUR: i64 = 3_600_000;
        const BEGAN: i64 = 1_800_000_000_000;
        let (wall, awake) = (Cell::new(BEGAN), AwakeClock::default());
        let look = || awake.of(wall.get());
        let works = |seconds: i64| {
            for _ in 0..seconds {
                wall.set(wall.get() + 1_000);
                look();
            }
        };
        let set = |by: i64| {
            wall.set(wall.get() + by);
            look();
        };
        let mut r = SeminarRecorder::new("s", "d", "Lantern", "p", Box::new(look));
        r.start();
        works(60);
        r.mark(None);
        set(8 * HOUR);
        works(10);
        r.mark(None);
        set(-HOUR);
        works(10);
        r.mark(None);
        set(2 * HOUR);
        works(10);
        r.pause();
        works(600);
        r.resume();
        works(5);
        r.mark(None);
        let kept = r.finish(Vec::new());
        let marks: Vec<i64> = kept.events.iter().filter(|e| e.kind == MARK).map(|e| e.at).collect();
        assert_eq!(marks, [60_000, 70_000, 80_000, 95_000]);
        assert_eq!((kept.pauses[0].for_ms, kept.started_at, kept.duration_ms), (600_000, BEGAN, 95_000));
    }

    #[test]
    fn two_looks_that_cross_cost_nothing() {
        let awake = AwakeClock::default();
        let mut last = 0;
        for i in 0..1_000 {
            last = awake.of(i * 40).max(awake.of(i * 40 - 5));
        }
        assert_eq!(last, 999 * 40);
    }
}
