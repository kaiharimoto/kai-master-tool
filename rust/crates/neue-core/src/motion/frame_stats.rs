//! `core/motion/FrameStats.kt`: the frame meter's arithmetic: the last frame intervals and what they say, frames a second,
//! the typical frame, the slow one in twenty and the worst.
//!
//! Parity lane: `frame-stats`.

use crate::ai::double_to_long;
use crate::present::long_to_float;

/// `GAP_NS`: a gap longer than this (the window hidden, the app asleep) begins the count again rather than reading as one
/// dreadful frame.
pub const GAP_NS: i64 = 1_000_000_000;
/// The intervals kept unless told otherwise.
const SIZE: usize = 240;

/// `FrameStats`, fed the frame clock's nanoseconds.
#[derive(Debug, Clone)]
pub struct FrameStats {
    size: usize,
    intervals: Vec<i64>,
    next: usize,
    last: i64,
}

/// `Reading`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// Frames a second.
    pub fps: f32,
    /// The typical frame, in milliseconds.
    pub median_ms: f32,
    /// The slow one in twenty.
    pub p95_ms: f32,
    /// The worst.
    pub worst_ms: f32,
    /// How many were read.
    pub frames: usize,
}

impl Default for FrameStats {
    fn default() -> Self {
        Self::new(SIZE)
    }
}

impl FrameStats {
    /// The last `size` intervals kept.
    #[must_use]
    pub fn new(size: usize) -> Self {
        Self { size, intervals: Vec::new(), next: 0, last: 0 }
    }

    /// `feed(frameNanos)`: a frame at that time.
    pub fn feed(&mut self, frame: i64) {
        let previous = std::mem::replace(&mut self.last, frame);
        let interval = frame.wrapping_sub(previous);
        if previous == 0 || interval <= 0 {
            return;
        }
        if interval > GAP_NS {
            self.intervals.clear();
            self.next = 0;
            return;
        }
        if self.intervals.len() < self.size {
            self.intervals.push(interval);
        } else {
            self.intervals[self.next] = interval;
        }
        self.next = (self.next + 1) % self.size;
    }

    /// `reading()`: none before there is an interval.
    #[must_use]
    pub fn reading(&self) -> Option<Reading> {
        let mut sorted = self.intervals.clone();
        sorted.sort_unstable();
        let count = sorted.len();
        let worst = *sorted.last()?;
        let ms = |ns: i64| long_to_float(ns) / 1_000_000.0;
        let frames = i64::try_from(count).unwrap_or(i64::MAX);
        let slow = double_to_long((crate::ai::long_to_double(frames) * 0.95).ceil()) - 1;
        let slow = usize::try_from(slow).unwrap_or(0).min(count - 1);
        Some(Reading {
            fps: long_to_float(frames) * 1e9 / long_to_float(sorted.iter().sum()),
            median_ms: ms(sorted[(count - 1) / 2]),
            p95_ms: ms(sorted[slow]),
            worst_ms: ms(worst),
            frames: count,
        })
    }
}
