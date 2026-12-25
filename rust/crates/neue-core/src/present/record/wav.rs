//! `core/present/record/Wav.kt`: a take's sound as a WAV file: its header, and the header read back. A take cut short has
//! a header that says nothing was written, and its samples are counted from the file's own length.
//!
//! Parity lane: `take-media`.

use crate::present::low_int;

/// `HEADER`: how many bytes it takes.
pub const HEADER: usize = 44;

/// `header(rate, channels, dataBytes)`: of 16-bit sound.
#[must_use]
pub fn header(rate: i32, channels: i32, data_bytes: i64) -> [u8; HEADER] {
    let mut b = [0; HEADER];
    let mut put = |at: usize, bytes: &[u8]| b[at..at + bytes.len()].copy_from_slice(bytes);
    let four = |v: i64| low_int(v).to_le_bytes();
    let two = |v: i32| [v.to_le_bytes()[0], v.to_le_bytes()[1]];
    let data = data_bytes.clamp(0, 0xffff_ffff - 36);
    let frame = channels.wrapping_mul(2);
    put(0, b"RIFF");
    put(4, &four(36 + data));
    put(8, b"WAVEfmt ");
    put(16, &four(16));
    put(20, &two(1));
    put(22, &two(channels));
    put(24, &four(i64::from(rate)));
    put(28, &four(i64::from(rate) * i64::from(channels) * 2));
    put(32, &two(frame));
    put(34, &two(16));
    put(36, b"data");
    put(40, &four(data));
    b
}

/// `Info`: what a header says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// Samples a second.
    pub rate: i32,
    /// How many channels.
    pub channels: i32,
    /// Where the samples begin.
    pub data_start: i32,
    /// How many bytes of them there are.
    pub data_bytes: i64,
}

impl Info {
    /// `frames`: samples a channel.
    #[must_use]
    pub fn frames(&self) -> i64 {
        self.data_bytes / (2 * i64::from(self.channels.max(1)))
    }

    /// `durationMs`.
    #[must_use]
    pub fn duration_ms(&self) -> i64 {
        if self.rate <= 0 { 0 } else { self.frames() * 1000 / i64::from(self.rate) }
    }
}

/// `read(head, fileLength)`: the header of a 16-bit WAV by its first bytes and the file's length; none when it is not
/// one. A length of nothing, or past the file's end, is read as to the file's end.
#[must_use]
pub fn read(head: &[u8], file_length: i64) -> Option<Info> {
    if head.len() < HEADER {
        return None;
    }
    let bytes = |at: usize, n: usize| &head[at..at + n];
    let long = |at: usize| bytes(at, 4).iter().rev().fold(0_i64, |v, b| (v << 8) | i64::from(*b));
    let short = |at: usize| i32::from(head[at]) | (i32::from(head[at + 1]) << 8);
    if bytes(0, 4) != b"RIFF" || bytes(8, 4) != b"WAVE" {
        return None;
    }
    // The chunks walked: "fmt ", then "data", anything between skipped.
    let (mut rate, mut channels, mut bits) = (0, 0, 0);
    let mut at = 12;
    while at + 8 <= head.len() {
        let size = long(at + 4);
        if bytes(at, 4) == b"fmt " && at + 24 <= head.len() {
            if short(at + 8) != 1 {
                return None;
            }
            channels = short(at + 10);
            rate = low_int(long(at + 12));
            bits = short(at + 22);
        } else if bytes(at, 4) == b"data" {
            if bits != 16 || channels <= 0 || rate <= 0 {
                return None;
            }
            let data_start = crate::present::size(at + 8);
            let left = (file_length - i64::from(data_start)).max(0);
            let sound = if size <= 0 || size > left { left } else { size };
            let data_bytes = sound - sound % (2 * i64::from(channels));
            return Some(Info { rate, channels, data_start, data_bytes });
        }
        // Past what a head holds, a place too far for a machine's word among them, it is over (B55).
        at = usize::try_from(size + (size & 1)).ok()?.checked_add(at + 8)?;
    }
    None
}
