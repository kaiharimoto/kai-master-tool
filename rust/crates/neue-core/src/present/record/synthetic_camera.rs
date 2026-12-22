//! `core/present/record/SyntheticCamera.kt`: a camera that is not there, its pictures made of arithmetic: soft bands, a
//! square that crosses every two seconds, and the frame's number in eight cells.
//!
//! Parity lane: `take-media`.

use crate::layout::{float, float_to_int};
use crate::present::Thrown;

/// `WIDTH`.
pub const WIDTH: i32 = 640;
/// `HEIGHT`.
pub const HEIGHT: i32 = 360;

fn channel(v: i32) -> u32 {
    u32::from(u8::try_from(v.clamp(0, 255)).unwrap_or_default())
}

/// `frame(n, fps, width, height)`: ARGB pixels, row by row.
///
/// # Errors
///
/// No frames a second.
pub fn frame(n: i32, fps: i32, width: i32, height: i32) -> Result<Vec<u32>, Thrown> {
    let cycle = fps.wrapping_mul(2);
    let phase = float(n.checked_rem(cycle).ok_or(Thrown::Arithmetic)?) / float(cycle);
    let side = height / 3;
    let sx = float_to_int(float(width - side) * phase);
    let sy = (height - side) / 2;
    let cell = width / 16;
    let mut px = Vec::with_capacity(usize::try_from(i64::from(width) * i64::from(height)).unwrap_or(0));
    for y in 0..height {
        let band = 0x30 + y * 0x50 / height;
        for x in 0..width {
            let (mut r, mut g, mut b) = (band, band + 0x10, band + 0x28);
            if (sx..sx + side).contains(&x) && (sy..sy + side).contains(&y) {
                (r, g, b) = (0xe8, 0xe8, 0xe0);
            }
            if y < cell && x < cell * 8 {
                let v = if (n >> (7 - x / cell)) & 1 == 1 { 0xf0 } else { 0x10 };
                (r, g, b) = (v, v, v);
            }
            px.push(0xff00_0000 | channel(r) << 16 | channel(g) << 8 | channel(b));
        }
    }
    Ok(px)
}

/// `bgra(argb)`: as bytes, blue first.
#[must_use]
pub fn bgra(argb: &[u32]) -> Vec<u8> {
    argb.iter().flat_map(|c| c.to_le_bytes()).collect()
}
