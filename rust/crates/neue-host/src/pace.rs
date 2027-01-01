//! How often what moves on a page takes a step. A glide asks for its next frame at once. Android hands out the screen's own frames, and there
//! each of them is a step; none of the desk's systems holds a frame back until the screen is ready for it, and a glide was drawn there as
//! often as the processor could.

use std::time::{Duration, Instant};

/// When the steps are taken.
#[derive(Debug, Default)]
pub(crate) struct Pace {
    /// Whether a step waits for the screen.
    on: bool,
    /// When the last one was due.
    last: Option<Instant>,
}

impl Pace {
    /// From here on a step waits for the screen's next frame.
    pub fn keep(&mut self) {
        self.on = true;
    }

    /// When the next step may be taken on a screen that shows one each `frame`; none where it may be `now`.
    pub fn next(&self, frame: Duration, now: Instant) -> Option<Instant> {
        self.last.filter(|_| self.on).map(|last| last + frame).filter(|next| now < *next)
    }

    /// One is taken `now`. It counts from when it was due, where that is less than a frame ago: a system wakes a window a little after it asked,
    /// and counted from there each step would come later than the one before it, until the screen showed one of them twice.
    pub fn takes(&mut self, frame: Duration, now: Instant) {
        let due = self.last.map(|last| last + frame).filter(|due| *due <= now && now < *due + frame);
        self.last = Some(due.unwrap_or(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_keep_the_screen_s_beat_though_each_is_woken_late() {
        let (frame, late) = (Duration::from_millis(10), Duration::from_millis(3));
        let began = Instant::now();
        let mut pace = Pace::default();
        pace.takes(frame, began);
        assert_eq!(pace.next(frame, began), None, "nobody asked for it");
        pace.keep();
        let mut now = began;
        for n in 1..=20 {
            let next = pace.next(frame, now).expect("it waits");
            assert_eq!(next, began + frame * n);
            now = next + late;
            assert_eq!(pace.next(frame, now), None);
            pace.takes(frame, now);
        }
        // One woken by something else, and one after a while in which nothing moved, begin it anew.
        now += Duration::from_millis(4);
        pace.takes(frame, now);
        assert_eq!(pace.next(frame, now), Some(now + frame));
        now += frame * 7;
        pace.takes(frame, now);
        assert_eq!(pace.next(frame, now), Some(now + frame));
        // And another screen's is another.
        assert_eq!(pace.next(frame / 2, now), Some(now + frame / 2));
    }
}
