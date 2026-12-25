//! Whoever waits for a first start's copy, or for a way back: how far it has come, and whether it is to stop
//! ([`crate::start::begin_watched`]). The window that shows it knows nothing else of the data.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use crate::adopt::Stops;

#[derive(Debug, Default)]
struct Inner {
    done: AtomicUsize,
    of: AtomicUsize,
    back: AtomicBool,
    stop: AtomicBool,
    /// How many more times it is asked before a test's person closes the window; none for never.
    #[cfg(test)]
    asks: std::sync::Mutex<Option<usize>>,
    /// The disk is a slow one: no file is waited for.
    #[cfg(test)]
    slow: bool,
}

/// How far a copy has come, told from the thread that makes it to the one that waits.
#[derive(Debug, Clone, Default)]
pub struct Watch(Arc<Inner>);

/// The copy as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Far {
    /// The files copied and read back.
    pub done: usize,
    /// Of how many; none until they were counted.
    pub of: usize,
    /// What was kept is being put back, and not the first copy made.
    pub back: bool,
}

impl Watch {
    /// How far it is.
    #[must_use]
    pub fn far(&self) -> Far {
        let Inner { done, of, back, .. } = &*self.0;
        Far { done: done.load(Ordering::Relaxed), of: of.load(Ordering::Relaxed), back: back.load(Ordering::Relaxed) }
    }

    /// It is to stop: at the next file, with nothing of the person's changed and nothing half made left ([`Stops::Asked`]). One that is
    /// past its last file, or is putting files in their places by now, goes on to its end.
    pub fn stop(&self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }

    /// Whether it was told to.
    #[must_use]
    pub fn stopping(&self) -> bool {
        self.0.stop.load(Ordering::Relaxed)
    }

    /// Nothing, or the stop that was asked for.
    pub(crate) fn goes_on(&self) -> Result<(), Stops> {
        #[cfg(test)]
        if let Some(left) = self.0.asks.lock().expect("one test").as_mut() {
            match left.checked_sub(1) {
                Some(fewer) => *left = fewer,
                None => self.stop(),
            }
        }
        if self.stopping() { Err(Stops::Asked) } else { Ok(()) }
    }

    /// One closed the time after it was asked `asks` times.
    #[cfg(test)]
    pub(crate) fn closed_after(asks: usize) -> Self {
        Watch(Arc::new(Inner { asks: std::sync::Mutex::new(Some(asks)), ..Inner::default() }))
    }

    /// A copy on a disk so slow that nobody waits for its files.
    #[cfg(test)]
    pub(crate) fn on_a_slow_disk() -> Self {
        Watch(Arc::new(Inner { slow: true, ..Inner::default() }))
    }

    /// How long the files of a copy are waited for, where `long` is what they are given.
    #[cfg_attr(not(test), allow(clippy::unused_self))]
    pub(crate) fn waits(&self, long: Duration) -> Duration {
        #[cfg(test)]
        if self.0.slow {
            return Duration::ZERO;
        }
        long
    }

    pub(crate) fn puts_back(&self) {
        self.0.back.store(true, Ordering::Relaxed);
    }

    pub(crate) fn counted(&self, files: usize) {
        self.0.of.fetch_add(files, Ordering::Relaxed);
    }

    pub(crate) fn copied(&self) {
        self.0.done.fetch_add(1, Ordering::Relaxed);
    }
}
