//! The one thread every file of a crew's is written on (`Crews.files`, `Crews.writer`): what is handed over is done in the
//! order it was, one at a time, and nothing runs while nothing waits. Whatever is done there may not wait for it.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

type Job = Box<dyn FnOnce() + Send>;

/// The queue of what is to be written.
#[derive(Clone, Default)]
pub struct Keeper(Arc<Queue>);

#[derive(Default)]
struct Queue {
    held: Mutex<Held>,
    done: Condvar,
}

#[derive(Default)]
struct Held {
    jobs: VecDeque<Job>,
    at_work: bool,
    put: u64,
    done: u64,
}

impl std::fmt::Debug for Keeper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keeper").finish_non_exhaustive()
    }
}

impl Keeper {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Done behind all that was handed over before it.
    pub fn put(&self, job: impl FnOnce() + Send + 'static) {
        let mut held = self.held();
        held.jobs.push_back(Box::new(job));
        held.put += 1;
        if std::mem::replace(&mut held.at_work, true) {
            return;
        }
        drop(held);
        let keeper = self.clone();
        if thread::Builder::new().name("neue-crew-files".into()).spawn(move || keeper.all()).is_err() {
            // No thread to be had: it is written here and now, for a line is never lost for that.
            self.all();
        }
    }

    /// Done behind all that was handed over before it, and waited for.
    pub fn done(&self, job: impl FnOnce() + Send + 'static) {
        self.put(job);
        self.settle();
    }

    /// [`Self::settle`], for `most` at the longest. Whether all of it is done.
    pub fn settle_within(&self, most: Duration) -> bool {
        let held = self.held();
        let put = held.put;
        let waited = self.0.done.wait_timeout_while(held, most, |held| held.done < put);
        !waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }

    /// Until all that was handed over so far is done.
    pub fn settle(&self) {
        let mut held = self.held();
        let put = held.put;
        while held.done < put {
            held = self.0.done.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn all(&self) {
        /// Counts a job done however it ended: whoever waits is never left waiting for one that broke down.
        struct Done<'a>(&'a Keeper);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                self.0.held().done += 1;
                self.0.0.done.notify_all();
            }
        }
        loop {
            let mut held = self.held();
            let Some(job) = held.jobs.pop_front() else {
                held.at_work = false;
                return;
            };
            drop(held);
            let _done = Done(self);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
        }
    }
}
