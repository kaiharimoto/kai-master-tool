//! What a plan's app that was stopped had still read (B1621). Its lines come to us a moment after it has printed them, and a Stop may come
//! between: the program had taken up what it was written, and nothing here knew. So a run that is stopped hears its program out, which ends
//! in a moment, and the next one of the same conversation waits for that before it says what is still to be told.
//!
//! By the program's own name for a conversation, for as long as the app runs.

use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_net::live::Stop;

/// How long a stopped program is heard out: it has half a second to end by itself, and is ended then.
pub const HEARD_OUT: Duration = Duration::from_secs(2);

/// One conversation's.
#[derive(Default)]
struct Its {
    /// Its programs at work, or being heard out.
    at_work: usize,
    /// What they had read by their end and the conversation does not say, the oldest first.
    read: Vec<String>,
}

static ENDS: Mutex<BTreeMap<String, Its>> = Mutex::new(BTreeMap::new());
/// One is over, or whoever waits is stopped.
static BELL: Condvar = Condvar::new();

fn held() -> MutexGuard<'static, BTreeMap<String, Its>> {
    ENDS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A program at work on a conversation, until it is let go of.
#[derive(Debug)]
pub struct AtWork(String);

impl AtWork {
    /// On the conversation it calls `id`.
    #[must_use]
    pub fn on(id: &str) -> Self {
        held().entry(id.to_string()).or_default().at_work += 1;
        Self(id.to_string())
    }

    /// It had read these too, and whoever wrote them is gone.
    pub fn had_read(&self, words: Vec<String>) {
        held().entry(self.0.clone()).or_default().read.extend(words);
    }
}

impl Drop for AtWork {
    fn drop(&mut self) {
        let mut all = held();
        if let Some(its) = all.get_mut(&self.0) {
            its.at_work = its.at_work.saturating_sub(1);
            if its.at_work == 0 && its.read.is_empty() {
                all.remove(&self.0);
            }
        }
        drop(all);
        BELL.notify_all();
    }
}

/// What the programs of the conversation `id` had read that it does not say, once none is at work on it any more. One that does not end
/// is waited for no longer than it is heard out, and nobody waits past `stop`.
#[must_use]
pub fn of(id: &str, stop: &Stop) -> Vec<String> {
    let _woken = stop.also(|| {
        drop(held());
        BELL.notify_all();
    });
    let until = Instant::now() + HEARD_OUT;
    let mut all = held();
    while all.get(id).is_some_and(|its| its.at_work > 0) && !stop.stopped() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        all = BELL.wait_timeout(all, left).unwrap_or_else(PoisonError::into_inner).0;
    }
    all.get(id).map(|its| its.read.clone()).unwrap_or_default()
}

/// The conversation says it now.
pub fn told(id: &str) {
    if let Some(its) = held().get_mut(id) {
        its.read.clear();
    }
}
