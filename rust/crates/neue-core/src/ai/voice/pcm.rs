//! `core/ai/voice/Voice.kt`'s `Pcm`: 16-bit little-endian sound, as a microphone gives it, into samples from -1 to 1, and how
//! loud they are.
//!
//! Parity lane: `voice`.

/// `Pcm.RATE`: samples a second.
pub const RATE: usize = 16_000;

/// `Pcm.samples(bytes, count)`: the first `count` bytes as samples; a byte left over is no sample.
#[must_use]
pub fn samples(bytes: &[u8], count: usize) -> Vec<f32> {
    bytes[..count / 2 * 2].chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0).collect()
}

/// `Pcm.rms(s, from, to)`: root mean square of a stretch of sound, 0 (silence) to 1.
#[must_use]
#[allow(clippy::as_conversions)] // Kotlin's own `toFloat`: the nearest float, which no `From` gives.
pub fn rms(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let sum = s.iter().fold(0.0, |sum, v| sum + f64::from(v * v));
    (sum / s.len() as f64).sqrt() as f32
}
