//! `core/present/record/Wav.kt`: a take's sound as a WAV file: its header, and the header read back. A take cut short has
//! a header that says nothing was written, and its samples are counted from the file's own length.
//!
//! Parity lane: `take-media`.

use crate::present::{Thrown, low_int};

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
///
/// # Errors
///
/// A chunk so long that Kotlin's place in the file passes an `Int` and turns negative.
pub fn read(head: &[u8], file_length: i64) -> Result<Option<Info>, Thrown> {
    if head.len() < HEADER {
        return Ok(None);
    }
    let bytes = |at: usize, n: usize| &head[at..at + n];
    let long = |at: usize| bytes(at, 4).iter().rev().fold(0_i64, |v, b| (v << 8) | i64::from(*b));
    let short = |at: usize| i32::from(head[at]) | (i32::from(head[at + 1]) << 8);
    if bytes(0, 4) != b"RIFF" || bytes(8, 4) != b"WAVE" {
        return Ok(None);
    }
    // The chunks walked: "fmt ", then "data", anything between skipped.
    let end = crate::present::size(head.len());
    let (mut rate, mut channels, mut bits) = (0, 0, 0);
    let mut place = 12_i32;
    while place.wrapping_add(8) <= end {
        let at = usize::try_from(place).map_err(|_| Thrown::IndexOutOfBounds)?;
        let size = long(at + 4);
        if bytes(at, 4) == b"fmt " && place.wrapping_add(24) <= end {
            if short(at + 8) != 1 {
                return Ok(None);
            }
            channels = short(at + 10);
            rate = low_int(long(at + 12));
            bits = short(at + 22);
        } else if bytes(at, 4) == b"data" {
            if bits != 16 || channels <= 0 || rate <= 0 {
                return Ok(None);
            }
            let data_start = place + 8;
            let left = (file_length - i64::from(data_start)).max(0);
            let sound = if size <= 0 || size > left { left } else { size };
            let data_bytes = sound - sound % (2 * i64::from(channels));
            return Ok(Some(Info { rate, channels, data_start, data_bytes }));
        }
        let size = low_int(size);
        place = place.wrapping_add(8).wrapping_add(size.max(0)).wrapping_add(size & 1);
    }
    Ok(None)
}
