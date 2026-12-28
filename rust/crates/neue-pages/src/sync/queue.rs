//! When a sync runs (`SyncQueue.kt`): one at a time and at most one more waiting, and how long to leave a place alone after it
//! failed.

use std::collections::HashMap;

/// `SyncQueue.Request`: what a sync is for, the more pressing later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Request {
    /// To see whether another device changed something.
    Check,
    /// Something was saved here.
    Save,
    /// The person asked.
    Manual,
}

/// `SyncQueue`: a look with nothing to do can wait; a save during a sync cannot.
#[derive(Debug, Default)]
pub(super) struct Queue {
    active: bool,
    pending: Option<Request>,
}

impl Queue {
    /// `offer(request)`: true only for whoever is to begin.
    pub fn offer(&mut self, request: Request) -> bool {
        if self.active && request == Request::Check {
            return false;
        }
        self.pending = self.pending.max(Some(request));
        !std::mem::replace(&mut self.active, true)
    }

    /// `next()`: what to do now; with nothing, the queue is at rest.
    pub fn next(&mut self) -> Option<Request> {
        let next = self.pending.take();
        self.active = next.is_some();
        next
    }
}

/// A full pass at least this often.
pub(super) const FULL_MS: i64 = 180_000;

/// `SyncChecks`: between full passes Google Drive can cheaply tell of another device's edits.
#[derive(Debug, Default)]
pub(super) struct Checks {
    stamps: Option<HashMap<String, String>>,
    next_full: i64,
    failures: u32,
    retry_at: i64,
}

impl Checks {
    /// `ready(now)`.
    pub fn ready(&self, now: i64) -> bool {
        // No further off than it was put, but where the clock was set back since: then it is due (B1329).
        now >= self.retry_at || self.retry_at - now > FULL_MS
    }

    /// The stamps to compare what is there with, while they will do.
    pub fn known(&self, now: i64) -> Option<&HashMap<String, String>> {
        self.stamps.as_ref().filter(|_| (1..=FULL_MS).contains(&(self.next_full - now)))
    }

    /// `complete(now, current)`.
    pub fn complete(&mut self, now: i64, current: Option<HashMap<String, String>>) {
        *self = Checks { stamps: current, next_full: now + FULL_MS, failures: 0, retry_at: 0 };
    }

    /// `failed(now, asked)`: left alone for ten seconds, and for twice as long after each failure more, to three minutes; for as long
    /// as the server asked where that is longer, and no more than those.
    pub fn failed(&mut self, now: i64, asked: Option<i64>) {
        self.stamps = None;
        self.retry_at = now + FULL_MS.min(asked.unwrap_or(0).max(10_000 << self.failures));
        self.failures = (self.failures + 1).min(5);
    }
}

#[cfg(test)]
mod tests {
    //! `SyncQueueTest`, transcribed.

    use super::*;

    #[test]
    fn edits_during_an_upload_are_one_and_what_the_person_asked_wins() {
        let mut q = Queue::default();
        assert!(q.offer(Request::Check));
        assert_eq!(q.next(), Some(Request::Check));
        assert!(!q.offer(Request::Check));
        (0..50).for_each(|_| assert!(!q.offer(Request::Save)));
        assert_eq!(q.next(), Some(Request::Save));
        assert!(!q.offer(Request::Save) && !q.offer(Request::Manual) && !q.offer(Request::Save));
        assert_eq!((q.next(), q.next()), (Some(Request::Manual), None));
        assert!(q.offer(Request::Save));
        assert_eq!((q.next(), q.next()), (Some(Request::Save), None));
    }

    #[test]
    fn changed_missing_or_old_stamps_ask_for_a_full_pass_and_a_failure_is_left_alone_longer() {
        let mut checks = Checks::default();
        let known = HashMap::from([("peer".to_string(), "a".to_string())]);
        assert!(checks.known(0).is_none());
        checks.complete(0, Some(known.clone()));
        assert_eq!(checks.known(10_000), Some(&known));
        assert_eq!((checks.known(179_999).is_some(), checks.known(180_000)), (true, None));
        checks.failed(200_000, None);
        assert!(checks.known(1_000).is_none(), "what was known before it failed is not gone by");
        assert!(!checks.ready(209_999) && checks.ready(210_000));
        checks.failed(210_000, None);
        assert!(!checks.ready(229_999) && checks.ready(230_000) && checks.known(230_000).is_none());
        for _ in 0..9 {
            checks.failed(0, None);
        }
        assert!(!checks.ready(179_999) && checks.ready(180_000));
        checks.complete(230_000, Some(known));
        assert!(checks.ready(230_001));
    }

    /// B1329: a clock set back an hour while the app is open stopped the looks for that hour.
    #[test]
    fn a_clock_set_back_holds_no_look_up() {
        const HOUR: i64 = 3_600_000;
        let mut checks = Checks::default();
        checks.failed(HOUR, None);
        assert!(!checks.ready(HOUR + 9_999) && checks.ready(0));
        checks.complete(HOUR, Some(HashMap::new()));
        assert!(checks.known(HOUR).is_some() && checks.known(0).is_none(), "a full pass is due");
    }

    /// B1167: a server that says how long to wait is left alone for so long, three minutes at most, and never for less than it would be.
    #[test]
    fn a_server_that_says_how_long_to_wait_is_left_alone_for_so_long() {
        for (asked, waits) in
            [(Some(60_000), 60_000), (Some(1_000), 10_000), (Some(3_600_000), 180_000), (None, 10_000)]
        {
            let mut checks = Checks::default();
            checks.failed(0, asked);
            assert!(!checks.ready(waits - 1) && checks.ready(waits), "{asked:?}");
        }
    }
}
