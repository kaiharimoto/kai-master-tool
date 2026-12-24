//! Waiting, for a while and no longer.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long anything here waits before it looks up.
pub const LOOK_UP: Duration = Duration::from_millis(10);

/// Something that comes to pass once, and can be waited for.
#[derive(Debug, Clone, Default)]
pub struct Once(Arc<(Mutex<bool>, Condvar)>);

impl Once {
    /// It has come to pass.
    pub fn done(&self) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.1.notify_all();
    }

    /// Whether it has.
    pub fn is_done(&self) -> bool {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for it, `most` at the most, and says whether it has.
    pub fn wait(&self, most: Duration) -> bool {
        let until = Instant::now() + most;
        let mut done = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        while !*done {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            done = self.0.1.wait_timeout(done, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }
}
