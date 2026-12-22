//! `core/ai/seminar/Resample16k.kt`: a microphone's mono 16-bit sound brought to 16 kHz, a block at a time.
//!
//! Parity lane: `seminars`.

use crate::ai::{double_to_long, long_to_double};

/// `Resample16k.RATE`.
pub const RATE: i32 = 16_000;

/// `Resample16k`.
#[derive(Debug, Clone)]
pub struct Resample16k {
    from_rate: i32,
    /// Input not yet used, carried to the next block.
    carry: Vec<i16>,
    /// Where the next output sample's window starts, in input samples, counted from the start of the carry.
    pos: f64,
}

/// `toInt()` of a place in the input.
fn place(x: f64) -> usize {
    usize::try_from(double_to_long(x)).unwrap_or(0)
}

/// The mean of some samples, cut towards nought.
fn mean(samples: &[i16]) -> i16 {
    let sum: i64 = samples.iter().map(|s| i64::from(*s)).sum();
    let n = i64::try_from(samples.len()).unwrap_or(i64::MAX).max(1);
    i16::try_from(sum / n).unwrap_or(0)
}

impl Resample16k {
    /// `Resample16k(fromRate)`; none for a rate under 16 kHz, which Kotlin refuses.
    #[must_use]
    pub fn new(from_rate: i32) -> Option<Self> {
        (from_rate >= RATE).then(|| Self { from_rate, carry: Vec::new(), pos: 0.0 })
    }

    /// `push(block)`: a block of any size; the samples it makes come back.
    pub fn push(&mut self, block: &[i16]) -> Vec<i16> {
        if self.from_rate == RATE {
            return block.to_vec();
        }
        let step = f64::from(self.from_rate) / f64::from(RATE);
        let mut input = std::mem::take(&mut self.carry);
        input.extend_from_slice(block);
        let mut out = Vec::new();
        loop {
            let (start, end) = (place(self.pos), place(self.pos + step));
            if end > input.len() || end <= start {
                break;
            }
            out.push(mean(&input[start..end]));
            self.pos += step;
        }
        let used = place(self.pos).min(input.len());
        self.carry = input.split_off(used);
        self.pos -= long_to_double(i64::try_from(used).unwrap_or(0));
        out
    }

    /// `flush()`: what is left, as one last sample when there is any.
    pub fn flush(&mut self) -> Vec<i16> {
        if self.from_rate == RATE || self.carry.is_empty() {
            return Vec::new();
        }
        self.pos = 0.0;
        vec![mean(&std::mem::take(&mut self.carry))]
    }
}
