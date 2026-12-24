//! `core/perf/MemoryGuard.kt`: what the app does when its own memory has grown past what it ever needs: it says so, and starts
//! again when nobody is using it, before the computer suffers ([`decide`]); and memory that keeps rising as a leak does
//! ([`MemoryRise`]).
//!
//! Parity lane: `operator-updates`.

use std::collections::VecDeque;

/// `Limits`: the thresholds, in MB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Written down past this.
    pub warn_mb: i64,
    /// Started again past this, when nobody is there.
    pub restart_mb: i64,
    /// And past this whoever is.
    pub ceiling_mb: i64,
}

/// `limits(physicalMb, commitLimitMb)`: for a computer of so much memory, and so much it can commit when that is known.
#[must_use]
pub fn limits(physical_mb: i64, commit_limit_mb: Option<i64>) -> Limits {
    let restart_mb = RESTART_FLOOR_MB.max(physical_mb / 2);
    let commit = commit_limit_mb.unwrap_or_else(|| physical_mb.wrapping_mul(2));
    Limits {
        warn_mb: WARN_FLOOR_MB.max(physical_mb / 4),
        restart_mb,
        // The last stop before the computer itself suffers: three quarters of what it can commit.
        ceiling_mb: restart_mb.wrapping_mul(2).max(commit.wrapping_mul(3) / 4),
    }
}

/// `Scene`: what is going on in the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scene {
    /// Nobody has touched it for [`IDLE_MS`].
    pub idle: bool,
    /// Something runs that must not be cut short.
    pub busy: bool,
}

/// `Act`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Nothing.
    None,
    /// Written down, once.
    Warn,
    /// The person is told, with a button to start again.
    Note,
    /// Everything is saved and the app starts again.
    Restart,
}

/// `Memory`: what the guard remembers between minutes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Memory {
    /// It warned.
    pub warned: bool,
    /// When it last told the person.
    pub noted_at: Option<i64>,
    /// When it started the app again before, the newest last.
    pub restarts: Vec<i64>,
}

/// `decide(privateMb, limits, scene, memory, now, commitFreeMb)`.
#[must_use]
pub fn decide(
    private_mb: i64,
    limits: Limits,
    scene: Scene,
    memory: &Memory,
    now: i64,
    commit_free_mb: Option<i64>,
) -> Act {
    let lately = memory.restarts.iter().filter(|at| now.wrapping_sub(**at) < LOOP_WINDOW_MS).count();
    let over = private_mb >= limits.restart_mb;
    let alone = over && scene.idle && !scene.busy;
    if lately < LOOP_MAX && (past_ceiling(private_mb, limits, commit_free_mb) || alone) {
        Act::Restart
    } else if over && memory.noted_at.is_none_or(|at| now.wrapping_sub(at) >= NOTE_EVERY_MS) {
        Act::Note
    } else if private_mb >= limits.warn_mb && !memory.warned {
        Act::Warn
    } else {
        Act::None
    }
}

/// `after(memory, act, now)`.
#[must_use]
pub fn after(memory: &Memory, act: Act, now: i64) -> Memory {
    let mut next = memory.clone();
    next.warned |= act != Act::None;
    match act {
        Act::None | Act::Warn => {}
        Act::Note => next.noted_at = Some(now),
        Act::Restart => next.restarts.push(now),
    }
    next
}

/// `pastCeiling(privateMb, limits, commitFreeMb)`: over the restart line with little left to commit is as good as the ceiling,
/// since other programs hold the rest.
#[must_use]
pub fn past_ceiling(private_mb: i64, limits: Limits, commit_free_mb: Option<i64>) -> bool {
    let little_left = commit_free_mb.is_some_and(|free| free < COMMIT_FLOOR_MB);
    private_mb >= limits.ceiling_mb || (private_mb >= limits.restart_mb && little_left)
}

/// `COMMIT_FLOOR_MB`.
pub const COMMIT_FLOOR_MB: i64 = 3_072;
/// `WARN_FLOOR_MB`.
pub const WARN_FLOOR_MB: i64 = 4_096;
/// `RESTART_FLOOR_MB`.
pub const RESTART_FLOOR_MB: i64 = 8_192;
/// `IDLE_MS`.
pub const IDLE_MS: i64 = 10 * 60_000;
/// `NOTE_EVERY_MS`.
pub const NOTE_EVERY_MS: i64 = 60 * 60_000;
/// `LOOP_MAX`: restarts in [`LOOP_WINDOW_MS`] at most: a fast leak never makes a loop of them.
pub const LOOP_MAX: usize = 2;
/// `LOOP_WINDOW_MS`.
pub const LOOP_WINDOW_MS: i64 = 6 * 60 * 60_000;

/// `MemoryRise`: a reading a minute; rising when the process grew every minute for [`Self::MINUTES`] of them while its heap
/// stood still.
#[derive(Debug, Clone, Default)]
pub struct MemoryRise {
    process: VecDeque<i64>,
    heap: VecDeque<i64>,
}

impl MemoryRise {
    /// `MINUTES`.
    pub const MINUTES: usize = 10;
    /// `RISE_MB_PER_MIN`.
    pub const RISE_MB_PER_MIN: i64 = 30;
    /// `HEAP_FLAT_MB`.
    pub const HEAP_FLAT_MB: i64 = 256;

    /// `add(processMb, heapMb)`: true when the minutes held rose as a leak does.
    pub fn add(&mut self, process_mb: i64, heap_mb: i64) -> bool {
        self.process.push_back(process_mb);
        self.heap.push_back(heap_mb);
        if self.process.len() > Self::MINUTES + 1 {
            self.process.pop_front();
            self.heap.pop_front();
        }
        let steps = self.process.iter().zip(self.process.iter().skip(1));
        let steady = steps.clone().all(|(a, b)| b.wrapping_sub(*a) >= Self::RISE_MB_PER_MIN);
        let (most, least) = (self.heap.iter().max(), self.heap.iter().min());
        let flat = most.zip(least).is_some_and(|(m, l)| m.wrapping_sub(*l) <= Self::HEAP_FLAT_MB);
        steps.count() == Self::MINUTES && steady && flat
    }

    /// `perMinute()`: MB a minute over the readings held.
    #[must_use]
    pub fn per_minute(&self) -> i64 {
        let steps = i64::try_from(self.process.len()).unwrap_or(0) - 1;
        match (self.process.front(), self.process.back()) {
            (Some(first), Some(last)) if steps > 0 => last.wrapping_sub(*first) / steps,
            _ => 0,
        }
    }
}
