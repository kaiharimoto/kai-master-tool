//! `core/present/record/TakeClock.kt`: milliseconds of recording, which a pause stops. Each call is handed the
//! machine's time, where Kotlin's clock asks for it.
//!
//! Parity lane: `seminars`.

/// `TakeClock`.
#[derive(Debug, Clone)]
pub struct TakeClock {
    started_at: i64,
    paused_at: i64,
    paused_for: i64,
}

impl Default for TakeClock {
    fn default() -> Self {
        Self { started_at: -1, paused_at: -1, paused_for: 0 }
    }
}

impl TakeClock {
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

    /// `running`: started and not paused.
    #[must_use]
    pub fn running(&self) -> bool {
        self.started() && !self.paused()
    }

    /// `start()`.
    pub fn start(&mut self, now: i64) {
        if !self.started() {
            self.started_at = now;
        }
    }

    /// `pause()`.
    pub fn pause(&mut self, now: i64) {
        if self.running() {
            self.paused_at = now;
        }
    }

    /// `resume()`.
    pub fn resume(&mut self, now: i64) {
        if self.paused() {
            self.paused_for = self.paused_for.wrapping_add(now.wrapping_sub(self.paused_at));
            self.paused_at = -1;
        }
    }

    /// `elapsed`: milliseconds of take so far: 0 before it starts, held still while paused.
    #[must_use]
    pub fn elapsed(&self, now: i64) -> i64 {
        if !self.started() {
            return 0;
        }
        let end = if self.paused() { self.paused_at } else { now };
        end.wrapping_sub(self.started_at).wrapping_sub(self.paused_for).max(0)
    }
}
