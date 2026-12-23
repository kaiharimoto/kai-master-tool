//! `core/ai/vision/PictureFit.kt`: how big a picture is sent to a model, and as what.
//!
//! Parity lane: `ai-pictures`.

use crate::ai::{double_to_int, round_to_int};
use crate::kotlin;

/// `PictureFit.LONG_SIDE`, in pixels.
pub const LONG_SIDE: i32 = 1568;
/// `PictureFit.PIXELS`: the most of them.
pub const PIXELS: i32 = 1_150_000;
/// `PictureFit.MOST`: the most pictures one message may carry.
pub const MOST: usize = 5;
/// `PictureFit.PNG_BYTES`: a PNG larger than this is sent as a JPEG instead.
pub const PNG_BYTES: i32 = 1_500_000;
/// `PictureFit.JPEG_QUALITY`.
pub const JPEG_QUALITY: i32 = 88;

/// `PictureFit.size(width, height)`: the size it is sent at, never larger than it was, its shape kept.
#[must_use]
pub fn size(width: i32, height: i32) -> (i32, i32) {
    if width <= 0 || height <= 0 {
        return (width, height);
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let by_side = f64::from(LONG_SIDE) / w.max(h);
    let by_area = (f64::from(PIXELS) / (w * h)).sqrt();
    let scale = by_side.min(by_area).min(1.0);
    if scale >= 1.0 {
        return (width, height);
    }
    let fit = |side: f64| double_to_int((side * scale).floor()).max(1);
    (fit(w), fit(h))
}

/// `PictureFit.keepsPng(wasPng, pngBytes)`: whether it goes as a PNG.
#[must_use]
pub fn keeps_png(was_png: bool, png_bytes: Option<i32>) -> bool {
    was_png && png_bytes.is_some_and(|n| n <= PNG_BYTES)
}

/// `PictureFit.mime(name, bytes)`: a picture's type, from its first bytes or its file's name.
#[must_use]
pub fn mime(name: &str, bytes: &[u8]) -> &'static str {
    let ends = |ending: &str| {
        let units: Vec<u16> = name.encode_utf16().collect();
        let from = units.len().checked_sub(ending.len());
        from.is_some_and(|at| kotlin::equals_ignore_case(&String::from_utf16_lossy(&units[at..]), ending))
    };
    match bytes {
        [0x89, b'P', _, _, ..] => "image/png",
        [0xFF, 0xD8, _, ..] => "image/jpeg",
        _ if ends(".png") => "image/png",
        _ if ends(".webp") => "image/webp",
        _ => "image/jpeg",
    }
}

/// `PictureFit.tokens(width, height)`: what a picture of this size costs a Claude model to read.
#[must_use]
pub fn tokens(width: i32, height: i32) -> i32 {
    round_to_int(f64::from(width) * f64::from(height) / 750.0)
}
