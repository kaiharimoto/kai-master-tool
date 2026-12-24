//! Material's time (`MaterialCadence.kt`, `MATERIAL.md` §4.1, §5): one clock that does not run while the ground rests, cut into
//! fifteen steps a second; and how many of them are taken on a machine that is slow at them (`MaterialLadder.kt`, §4.4).
//!
//! Parity lane: `material-time`.

use super::tables::whole;
use crate::stored::generated::MaterialSettings;

/// `MaterialTables.STEPS`: the steps a second.
pub const STEPS: f64 = 15.0;

/// A step's length, in nanoseconds.
pub const PERIOD: i64 = 1_000_000_000 / 15;

/// The clock and its steps. Wall times are any monotonic nanoseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MaterialCadence {
    started: bool,
    rested: i64,
    rest_from: Option<i64>,
    last_step: i64,
    due: i64,
    woke: i64,
}

impl MaterialCadence {
    /// Whether it rests.
    #[must_use]
    pub fn resting(&self) -> bool {
        self.rest_from.is_some()
    }

    /// Awake nanoseconds at `wall`: everything but the rests; one under way counts up to its start.
    #[must_use]
    pub fn awake(&self, wall: i64) -> i64 {
        self.rest_from.unwrap_or(wall) - self.rested
    }

    /// Awake milliseconds, which the ground's pointer and ease read.
    #[must_use]
    pub fn now_ms(&self, wall: i64) -> f64 {
        whole(self.awake(wall)) / 1e6
    }

    /// Awake milliseconds of an input that came at `wall`: one from before the last wake, which woke it, enters at the wake.
    #[must_use]
    pub fn now_ms_at(&self, wall: i64) -> f64 {
        self.now_ms(wall.max(self.woke))
    }

    /// The first step's moment.
    pub fn start(&mut self, wall: i64) {
        *self = MaterialCadence { started: true, rested: wall, rest_from: None, last_step: 0, due: PERIOD, woke: wall };
    }

    /// It rests from `wall`, unless it does already.
    pub fn rest(&mut self, wall: i64) {
        self.rest_from.get_or_insert(wall);
    }

    /// It goes on from `wall`: the first step comes a period later and spans one.
    pub fn wake(&mut self, wall: i64) {
        let Some(from) = self.rest_from.take() else { return };
        self.rested += wall - from;
        self.woke = wall;
        self.last_step = self.awake(wall);
        self.due = self.last_step + PERIOD;
    }

    /// Nanoseconds of wall time to the next step, 0 when it is due; none while it rests or was not started.
    #[must_use]
    pub fn due_in(&self, wall: i64) -> Option<i64> {
        (self.started && self.rest_from.is_none()).then(|| (self.due - self.awake(wall)).max(0))
    }

    /// The step due at `wall`, if one is: how many steps of time it spans, at most four. One that is late is not made up twice.
    pub fn take(&mut self, wall: i64) -> Option<f64> {
        if self.due_in(wall)? > 0 {
            return None;
        }
        let awake = self.awake(wall);
        let span = (awake - self.last_step).min(4 * PERIOD);
        self.last_step = awake;
        self.due += PERIOD;
        if self.due <= awake {
            self.due = awake + PERIOD;
        }
        Some(whole(span) / whole(PERIOD))
    }
}

/// `groundDt`: seconds of ground time a step of `steps` spans, at `rate` of the settings' speed.
#[must_use]
pub fn ground_dt(settings: &MaterialSettings, rate: f64, steps: f64) -> f64 {
    settings.speed * rate * steps / STEPS
}

/// `awakeDt`: seconds of awake time a step of `steps` spans.
#[must_use]
pub fn awake_dt(steps: f64) -> f64 {
    steps / STEPS
}

/// `MaterialLadder.WINDOW`: the steps whose cost is read.
const WINDOW: usize = 30;
/// `HOLD_NS`: how long a rung is held at least.
const HOLD: i64 = 10_000_000_000;
/// `BUDGET`: the share of a core the ground may have.
const BUDGET: f64 = 0.10;

/// Which of the steps are taken, by what the last thirty cost: 1, every one; 2, every second; 3, every third; 4, those with the
/// tile at twice its pixel. The ground is never slower for it, only coarser in time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialLadder {
    changed: i64,
    hold: i64,
    costs: [i64; WINDOW],
    n: usize,
    /// The rung, 1 to 4.
    pub rung: i32,
}

impl MaterialLadder {
    /// On the first rung since `changed`, each held `hold` nanoseconds.
    #[must_use]
    pub fn new(changed: i64, hold: i64) -> Self {
        MaterialLadder { changed, hold, costs: [0; WINDOW], n: 0, rung: 1 }
    }

    /// The same, held as long as a window holds one.
    #[must_use]
    pub fn begun(at: i64) -> Self {
        Self::new(at, HOLD)
    }

    /// Every how many-th step is taken.
    #[must_use]
    pub fn every(&self) -> i32 {
        self.rung.min(3)
    }

    /// Whether the tile is at twice its pixel while it moves.
    #[must_use]
    pub fn coarse(&self) -> bool {
        self.rung == 4
    }

    /// A step that cost `cost` nanoseconds, as it would have at its own pixel, taken at `wall`.
    pub fn record(&mut self, cost: i64, wall: i64) {
        self.costs[self.n % WINDOW] = cost;
        self.n += 1;
        if self.n < WINDOW || wall - self.changed < self.hold {
            return;
        }
        let mut sorted = self.costs;
        sorted.sort_unstable();
        let median = sorted[WINDOW / 2];
        let rate = if median <= 0 { f64::MAX } else { BUDGET / (whole(median) / 1e9) };
        let next = match rate {
            rate if rate >= 15.0 => 1,
            rate if rate >= 7.5 => 2,
            rate if rate >= 5.0 => 3,
            _ => 4,
        };
        if next != self.rung {
            (self.rung, self.changed) = (next, wall);
        }
    }
}
