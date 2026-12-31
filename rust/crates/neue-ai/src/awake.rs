//! `core/async/Awake.kt`: limits in time that this computer is awake (B1224). On Windows the clock every wait goes by runs on while the
//! machine sleeps, so a limit of ten minutes was over as the lid opened. Here a limit is so many beats, and a night is one of them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// `BEAT_MS`: no single wait is longer.
pub const BEAT: Duration = Duration::from_secs(15);
/// So many minutes.
#[must_use]
pub fn of_minutes(n: i32) -> Duration {
    Duration::from_mins(u64::try_from(n).unwrap_or(0))
}

/// What is left of a limit.
#[derive(Debug, Clone, Copy)]
pub struct Left(Duration);

impl Left {
    /// `limit` of it.
    #[must_use]
    pub fn of(limit: Duration) -> Self {
        Self(limit)
    }

    /// How long to wait now; none when nothing is left.
    #[must_use]
    pub fn next(&self) -> Option<Duration> {
        Some(self.0.min(BEAT)).filter(|beat| !beat.is_zero())
    }

    /// A wait of [`Self::next`] that began at `since` is over, or was ended early.
    pub fn waited(&mut self, since: Instant) {
        self.0 = self.0.saturating_sub(since.elapsed().min(BEAT));
    }
}

/// A limit that ends by itself, for work that cannot wait for it.
#[derive(Debug)]
pub struct Limit(Arc<AtomicBool>);

impl Limit {
    /// `limit` from now. With no thread to be had it is over at once, for one that never ended would be no limit.
    #[must_use]
    pub fn begin(limit: Duration) -> Self {
        let over = Arc::new(AtomicBool::new(limit.is_zero()));
        let (told, mut left) = (Arc::downgrade(&over), Left::of(limit));
        let begun = thread::Builder::new().name("neue-ai-limit".into()).spawn(move || {
            while let Some(beat) = left.next() {
                let since = Instant::now();
                // A second at a time, so that it is gone soon after whoever asked is.
                thread::sleep(beat.min(Duration::from_secs(1)));
                left.0 = left.0.saturating_sub(since.elapsed().min(Duration::from_secs(1)));
                if told.strong_count() == 0 {
                    return;
                }
            }
            if let Some(over) = told.upgrade() {
                over.store(true, Ordering::SeqCst);
            }
        });
        if begun.is_err() {
            over.store(true, Ordering::SeqCst);
        }
        Self(over)
    }

    /// Whether it is.
    #[must_use]
    pub fn over(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::{BEAT, Left, Limit};
    use std::time::{Duration, Instant};

    #[test]
    fn a_night_is_one_beat_of_a_limit() {
        let night = Duration::from_hours(8);
        let Some(before) = Instant::now().checked_sub(night) else { return };
        let mut left = Left::of(BEAT * 3);
        left.waited(before);
        assert_eq!(left.next(), Some(BEAT));
        left.waited(before);
        left.waited(before);
        assert_eq!(left.next(), None);
    }

    #[test]
    fn a_limit_ends_by_itself() {
        let (short, long) = (Limit::begin(Duration::from_millis(20)), Limit::begin(Duration::from_mins(5)));
        let since = Instant::now();
        while !short.over() && since.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(short.over() && !long.over());
    }
}
