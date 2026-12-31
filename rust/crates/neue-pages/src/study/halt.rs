//! How a study is stopped (`Job.cancel`): asked once, from any thread, and heard at once by whatever waits. What is asked is not
//! made to end: each wait, load and request ends itself, so nothing is left half written.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::tools::Ends;

#[derive(Default)]
struct Halting {
    over: Mutex<bool>,
    rung: Condvar,
    also: Mutex<Vec<(u64, Ends)>>,
    next: AtomicU64,
}

/// Whether some work is to stop, for everyone who does a part of it.
#[derive(Clone, Default)]
pub struct Halt(Arc<Halting>);

impl std::fmt::Debug for Halt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Halt").field(&self.stopped()).finish()
    }
}

/// Something a [`Halt`] ends too, until this is let go of.
pub struct Also(Halt, u64);

impl Drop for Also {
    fn drop(&mut self) {
        held(&self.0.0.also).retain(|(its, _)| *its != self.1);
    }
}

pub(crate) fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Halt {
    /// It is to stop.
    pub fn stop(&self) {
        *held(&self.0.over) = true;
        self.0.rung.notify_all();
        let also = std::mem::take(&mut *held(&self.0.also));
        for (_, ends) in also {
            ends();
        }
    }

    /// Whether it is.
    pub fn stopped(&self) -> bool {
        *held(&self.0.over)
    }

    /// `delay(ms)`: whether the whole of it was waited.
    pub fn rest(&self, ms: i64) -> bool {
        let until = Instant::now() + Duration::from_millis(u64::try_from(ms).unwrap_or(0));
        let mut over = held(&self.0.over);
        while !*over {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            over = self.0.rung.wait_timeout(over, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        false
    }

    /// `ends` called when it stops, at once when it has.
    #[must_use]
    pub fn also(&self, ends: Ends) -> Also {
        let its = self.0.next.fetch_add(1, Ordering::Relaxed);
        held(&self.0.also).push((its, ends));
        // Stopped as it was put there: whoever stopped may have looked already.
        if self.stopped() {
            let mine = {
                let mut also = held(&self.0.also);
                let at = also.iter().position(|(one, _)| *one == its);
                at.map(|at| also.remove(at))
            };
            if let Some((_, ends)) = mine {
                ends();
            }
        }
        Also(self.clone(), its)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Halt;
    use crate::quickly::quick;

    #[test]
    fn a_wait_ends_the_moment_it_is_asked_to() {
        quick(Duration::from_secs(5), || {
            let halt = Halt::default();
            assert!(halt.rest(5) && halt.rest(0) && halt.rest(-3));
            let stops = halt.clone();
            let asks = thread::spawn(move || {
                thread::sleep(Duration::from_millis(30));
                stops.stop();
            });
            let begun = Instant::now();
            assert!(!halt.rest(60_000));
            let took = begun.elapsed();
            asks.join().expect("asked");
            assert!(halt.stopped() && !halt.rest(0));
            took
        });
    }

    #[test]
    fn what_it_ends_is_ended_once_and_not_after_it_is_done_with() {
        let (halt, count) = (Halt::default(), Arc::new(AtomicUsize::new(0)));
        let counts = || {
            let count = Arc::clone(&count);
            Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            }) as Box<dyn FnOnce() + Send>
        };
        let kept = halt.also(counts());
        drop(halt.also(counts()));
        halt.stop();
        halt.stop();
        assert_eq!(count.load(Ordering::SeqCst), 1);
        drop(halt.also(counts()));
        assert_eq!(count.load(Ordering::SeqCst), 2, "one that comes too late is ended at once");
        drop(kept);
    }
}
