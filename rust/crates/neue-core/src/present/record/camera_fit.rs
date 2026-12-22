//! `core/present/record/CameraFit.kt`: the camera's picture cropped to fill its zone, never stretched and never boxed in.
//!
//! Parity lane: `take-media`.

use crate::layout::float;
use crate::present::round;

/// `cover(srcW, srcH, dstW, dstH)`: the part of the picture that fills the zone: x, y, width, height.
#[must_use]
pub fn cover(src_w: i32, src_h: i32, dst_w: f32, dst_h: f32) -> [i32; 4] {
    if src_w <= 0 || src_h <= 0 || dst_w <= 0.0 || dst_h <= 0.0 {
        return [0, 0, src_w.max(0), src_h.max(0)];
    }
    let zone = dst_w / dst_h;
    let picture = float(src_w) / float(src_h);
    if picture > zone {
        // Wider than the zone: the sides go.
        let w = round(float(src_h) * zone).clamp(1, src_w);
        [(src_w - w) / 2, 0, w, src_h]
    } else {
        let h = round(float(src_w) / zone).clamp(1, src_h);
        [0, (src_h - h) / 2, src_w, h]
    }
}
