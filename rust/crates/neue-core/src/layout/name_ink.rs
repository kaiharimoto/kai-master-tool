//! `core/layout/NameInk.kt`: the printed name on a card's render, found in its pixels, so it can be stamped in foil as the
//! border is. The letters stand in one bar across the top, left of the attribute's icon, and which way round the ink is
//! follows the frame, never a guess from the pixels.
//!
//! Parity lane: `name-ink`.

use super::{coerce, float, float_to_int, min};
use crate::kotlin;

/// `LEFT`: the bar's left edge, as a fraction of the render's width.
pub const LEFT: f32 = 56.0 / 813.0;
/// `RIGHT`: its right edge.
pub const RIGHT: f32 = 676.0 / 813.0;
/// `TOP`: its top, as a fraction of the render's height.
pub const TOP: f32 = 62.0 / 1185.0;
/// `BOTTOM`: its bottom.
pub const BOTTOM: f32 = 124.0 / 1185.0;

/// `MIN_CONTRAST`: below this the bar has no letters to speak of, or the crop missed them.
const MIN_CONTRAST: i32 = 40;
const LOW: f32 = 0.35;
const HIGH: f32 = 0.8;

/// `lightText(frameType)`: whether a frame prints its name in white.
#[must_use]
pub fn light_text(frame_type: &str) -> bool {
    let kind = kotlin::lowercase(frame_type);
    kind.contains("xyz") || kind.contains("link") || kind.contains("spell") || kind.contains("trap") || kind == "skill"
}

/// `mask(pixels, width, height, light)`: how much of each pixel of a crop of the bar is letter, 0 to 1. `pixels` is ARGB,
/// a row at a time. The background is the crop's median luminance and the ink its 3rd or 97th hundredth, and a pixel is
/// letter by how far it has gone from one toward the other, so the letters keep their soft edges. `None` where the
/// pixels are not a picture of that size, which Kotlin throws at.
#[must_use]
pub fn mask(pixels: &[u32], width: usize, height: usize, light: bool) -> Option<Vec<f32>> {
    if pixels.len() != width * height {
        return None;
    }
    let lum: Vec<i32> = pixels.iter().map(|argb| luminance(*argb)).collect();
    let mut histogram = [0_usize; 256];
    for l in &lum {
        histogram[usize::try_from(*l).unwrap_or(0)] += 1;
    }
    let background = percentile(&histogram, lum.len(), 0.5);
    let ink = percentile(&histogram, lum.len(), if light { 0.97 } else { 0.03 });
    let span = if light { ink - background } else { background - ink };
    if span < MIN_CONTRAST {
        return Some(vec![0.0; pixels.len()]);
    }
    let gone = |l: i32| {
        let t = float(if light { l - background } else { background - l }) / float(span);
        smooth(coerce((t - LOW) / (HIGH - LOW), 0.0, 1.0))
    };
    Some(lum.into_iter().map(gone).collect())
}

/// `erode(mask, width, height, radius)`: the mask pulled in by `radius` pixels, a minimum over each square, so foil can fill
/// a letter and leave its printed edge standing round it.
#[must_use]
pub fn erode(mask: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || width == 0 || height == 0 {
        return mask.to_vec();
    }
    let least = |at: usize, most: usize, of: &dyn Fn(usize) -> f32| {
        // Past an edge Kotlin reads the edge's own pixel, which the square already holds.
        (at.saturating_sub(radius)..=(at + radius).min(most)).fold(1.0, |m, i| min(m, of(i)))
    };
    let mut rows = vec![0.0; mask.len()];
    for y in 0..height {
        for x in 0..width {
            rows[y * width + x] = least(x, width - 1, &|i| mask[y * width + i]);
        }
    }
    let mut out = vec![0.0; mask.len()];
    for y in 0..height {
        for x in 0..width {
            out[y * width + x] = least(y, height - 1, &|i| rows[i * width + x]);
        }
    }
    out
}

fn luminance(argb: u32) -> i32 {
    let [_, r, g, b] = argb.to_be_bytes().map(i32::from);
    (2126 * r + 7152 * g + 722 * b) / 10_000
}

fn percentile(histogram: &[usize; 256], total: usize, p: f32) -> i32 {
    let target = float_to_int(float(i32::try_from(total).unwrap_or(i32::MAX)) * p).max(1);
    let target = usize::try_from(target).unwrap_or(1);
    let mut seen = 0;
    for (v, n) in (0_i32..).zip(histogram) {
        seen += n;
        if seen >= target {
            return v;
        }
    }
    255
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}
