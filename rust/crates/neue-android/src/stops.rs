//! What the app keeps as it goes out of sight, waited for by Android's own thread (B1435).
//!
//! Android may end an app once its `onStop` has returned: one swiped away from the recent apps at once is ended there and then.
//! `GameActivity` returns from it when the app's thread has only heard of the stop, and what is kept is kept after that; Kotlin's
//! activity keeps all of it inside. So `NeueActivity.onStop` asks how many stops were done with, hands this one on, and waits here
//! until one more is.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// The longest Android's thread is kept waiting. It gives a stop some ten seconds before it goes on without.
pub const LONGEST: Duration = Duration::from_secs(5);

/// The stops the app's thread has done with.
pub static STOPS: Stops = Stops::new();

/// How many stops were done with, and who waits for the next.
pub struct Stops {
    done: Mutex<u64>,
    waits: Condvar,
}

impl Stops {
    /// None so far.
    #[must_use]
    pub const fn new() -> Self {
        Self { done: Mutex::new(0), waits: Condvar::new() }
    }

    /// How many were done with so far: asked before the next is handed on.
    #[must_use]
    pub fn done(&self) -> u64 {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One is done with: everything it keeps is kept.
    pub fn one_more(&self) {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.waits.notify_all();
    }

    /// Whether one more than `before` was done with, waited for as long as `longest`.
    #[must_use]
    pub fn follows(&self, before: u64, longest: Duration) -> bool {
        let done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = self.waits.wait_timeout_while(done, longest, |done| *done <= before);
        *waited.unwrap_or_else(PoisonError::into_inner).0 > before
    }
}

impl Default for Stops {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    /// The wait ends once what the stop keeps is kept, and not when it is only heard.
    #[test]
    fn a_stop_is_waited_for_until_it_is_done_with() {
        let (stops, kept) = (Arc::new(Stops::new()), Arc::new(AtomicBool::new(false)));
        let before = stops.done();
        let app = {
            let (stops, kept) = (Arc::clone(&stops), Arc::clone(&kept));
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(60));
                kept.store(true, Ordering::SeqCst);
                stops.one_more();
            })
        };
        let since = std::time::Instant::now();
        assert!(stops.follows(before, Duration::from_mins(3)));
        assert!(since.elapsed() < Duration::from_secs(150), "nobody woke it: Android would wait to the end each time");
        assert!(kept.load(Ordering::SeqCst), "Android was let go on before it was kept");
        app.join().expect("the app's thread");
    }

    /// One done with before it is asked after counts, and one of before does not.
    #[test]
    fn only_the_stop_handed_on_counts() {
        let stops = Stops::new();
        stops.one_more();
        let before = stops.done();
        assert!(!stops.follows(before, Duration::from_millis(1)), "an older stop was taken for this one");
        stops.one_more();
        assert!(stops.follows(before, Duration::ZERO));
    }
}
