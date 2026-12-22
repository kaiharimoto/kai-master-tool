//! `core/present/record/TakeClock.kt`: a take's own clock, which a pause stops, so a take has no gaps.
//!
//! Held by `tests/take_clock.rs`, not by a lane, and pinned in `neue-lanes/tests/present_pins.rs`: the exporter may
//! not name it.

/// `TakeClock`: `now` is the machine's clock, in ms.
#[derive(Debug, Clone)]
pub struct TakeClock<F: Fn() -> i64> {
    now: F,
    started_at: i64,
    paused_at: i64,
    paused_for: i64,
}

impl<F: Fn() -> i64> TakeClock<F> {
    /// `TakeClock(now)`.
    #[must_use]
    pub fn new(now: F) -> Self {
        Self { now, started_at: -1, paused_at: -1, paused_for: 0 }
    }

    /// `started`.
    #[must_use]
    pub fn started(&self) -> bool {
        self.started_at >= 0
    }

    /// `paused`.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused_at >= 0
    }

    /// `running`.
    #[must_use]
    pub fn running(&self) -> bool {
        self.started() && !self.paused()
    }

    /// `start()`: once.
    pub fn start(&mut self) {
        if !self.started() {
            self.started_at = (self.now)();
        }
    }

    /// `pause()`.
    pub fn pause(&mut self) {
        if self.running() {
            self.paused_at = (self.now)();
        }
    }

    /// `resume()`.
    pub fn resume(&mut self) {
        if self.paused() {
            self.paused_for += (self.now)() - self.paused_at;
            self.paused_at = -1;
        }
    }

    /// `elapsed`: ms of take so far, held still while it is paused.
    #[must_use]
    pub fn elapsed(&self) -> i64 {
        if !self.started() {
            return 0;
        }
        let end = if self.paused() { self.paused_at } else { (self.now)() };
        (end - self.started_at - self.paused_for).max(0)
    }
}
