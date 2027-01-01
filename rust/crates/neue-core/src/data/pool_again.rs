//! When the card pool is asked for again by itself, while this device has no cards at all (B1748). It was asked for as the app opened and
//! by hand alone, so a laptop that found its network a minute later stood empty until the app was opened again.
//!
//! Where nobody answered, nothing was asked of the server: once a minute, and at once as somebody looks at the window again. Where it did
//! answer and no cards came of it, each time may be a whole download: twice as long is waited each time, up to an hour.
//! Times are in milliseconds, on a clock of the caller's that only goes forward.

/// Between two tries where nobody answers, and before the second where somebody does.
pub const MINUTE: i64 = 60_000;
/// The longest waited.
pub const LONGEST: i64 = 60 * MINUTE;
/// A window looked at again asks at once, but no sooner than this after a try: one may be looked at many times in a moment.
pub const LEAST: i64 = 5_000;

/// The last try that brought no cards, and how long is waited after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PoolAgain(Option<Missed>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Missed {
    at: i64,
    wait: i64,
    answered: bool,
}

impl PoolAgain {
    /// A try ended `at` with no cards here; whether the server `answered` anything.
    pub fn missed(&mut self, at: i64, answered: bool) {
        let before = self.0.filter(|was| was.answered).map(|was| was.wait.saturating_mul(2).min(LONGEST));
        let wait = before.filter(|_| answered).unwrap_or(MINUTE);
        self.0 = Some(Missed { at, wait, answered });
    }

    /// When it is next asked for; none where no try failed.
    #[must_use]
    pub fn due(&self) -> Option<i64> {
        self.0.map(|missed| missed.at.saturating_add(missed.wait))
    }

    /// Somebody looks at the window again: now, where nobody answered the last time.
    pub fn looked_at(&mut self, now: i64) {
        if let Some(missed) = self.0.as_mut().filter(|missed| !missed.answered) {
            missed.wait = missed.wait.min(now.saturating_sub(missed.at).max(LEAST));
        }
    }
}
