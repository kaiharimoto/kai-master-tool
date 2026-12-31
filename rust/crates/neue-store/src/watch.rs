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
    again: AtomicBool,
    stop: AtomicBool,
    /// How many files a copy takes at once, where a measure asks for another number than the app's; none for the app's.
    at_once: Option<usize>,
    /// How many more times it is asked before a test's person closes the window; none for never.
    #[cfg(test)]
    asks: std::sync::Mutex<Option<usize>>,
    /// The disk is a slow one: no file is waited for.
    #[cfg(test)]
    slow: bool,
    /// The disk is so slow that one file is looked at in a start and no more.
    #[cfg(test)]
    one: bool,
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
    /// A copy that was made is being looked at again.
    pub again: bool,
}

impl Watch {
    /// How far it is.
    #[must_use]
    pub fn far(&self) -> Far {
        let Inner { done, of, back, again, .. } = &*self.0;
        let is = |one: &AtomicBool| one.load(Ordering::Relaxed);
        Far { done: done.load(Ordering::Relaxed), of: of.load(Ordering::Relaxed), back: is(back), again: is(again) }
    }

    /// It is to stop: at the next file, with nothing of the person's changed and nothing half made left ([`Stops::Asked`]). One that is
    /// past its last file, or is putting files in their places by now, goes on to its end.
    pub fn stop(&self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }

    /// A copy of `files` at once, to be timed beside the app's own number (`tests/first_start.rs`). The app asks for none.
    #[doc(hidden)]
    #[must_use]
    pub fn at_once(files: usize) -> Self {
        Watch(Arc::new(Inner { at_once: Some(files.max(1)), ..Inner::default() }))
    }

    /// How many files are copied at once, where the app takes `most`.
    pub(crate) fn takes(&self, most: usize) -> usize {
        self.0.at_once.unwrap_or(most)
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

    /// A disk so slow that one file of a copy is looked at again in a start.
    #[cfg(test)]
    pub(crate) fn one_file_at_a_start() -> Self {
        Watch(Arc::new(Inner { one: true, ..Inner::default() }))
    }

    /// How long a copy is looked at again, where `long` is what it is given.
    #[cfg_attr(not(test), allow(clippy::unused_self))]
    pub(crate) fn looks(&self, long: Duration) -> Duration {
        #[cfg(test)]
        if self.0.one {
            return Duration::ZERO;
        }
        long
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

    /// A copy is looked at again, or no longer: what follows is counted from the beginning.
    pub(crate) fn looks_again(&self, on: bool) {
        self.0.again.store(on, Ordering::Relaxed);
        self.0.done.store(0, Ordering::Relaxed);
        self.0.of.store(0, Ordering::Relaxed);
    }

    pub(crate) fn counted(&self, files: usize) {
        self.0.of.fetch_add(files, Ordering::Relaxed);
    }

    pub(crate) fn copied(&self) {
        self.0.done.fetch_add(1, Ordering::Relaxed);
    }
}
