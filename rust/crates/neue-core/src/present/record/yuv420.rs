//! `core/present/record/Yuv420.kt`: a frame's pixels as a phone's encoder takes them: Y at full size, U and V at half each
//! way, in BT.709's limited range, by fixed-point arithmetic.
//!
//! Parity lane: `take-media`.

use crate::present::Thrown;

/// `MATRIX`: what the encoder is told the planes are in.
pub const MATRIX: &str = "BT.709 limited";

// BT.709, limited range, times 65,536: red, green and blue.
const Y: [i32; 3] = [11_966, 40_254, 4_064];
const U: [i32; 3] = [-6_596, -22_189, 28_785];
const V: [i32; 3] = [28_785, -26_145, -2_640];

/// `chromaWidth(width)`: half, rounded up.
#[must_use]
pub fn chroma_width(width: usize) -> usize {
    width.div_ceil(2)
}

/// `chromaHeight(height)`.
#[must_use]
pub fn chroma_height(height: usize) -> usize {
    height.div_ceil(2)
}

fn rgb(c: u32) -> [i32; 3] {
    let [b, g, r, _] = c.to_le_bytes();
    [i32::from(r), i32::from(g), i32::from(b)]
}

fn weighed(by: [i32; 3], c: [i32; 3]) -> i32 {
    by[0] * c[0] + by[1] * c[1] + by[2] * c[2]
}

fn byte(v: i32) -> u8 {
    u8::try_from(v).unwrap_or_default()
}

/// `luma(argb)`: one pixel's Y, 16 black to 235 white.
#[must_use]
pub fn luma(argb: u32) -> u8 {
    byte((16 + ((weighed(Y, rgb(argb)) + (1 << 15)) >> 16)).clamp(16, 235))
}

/// Four pixels summed, so two more bits to shift away; half of what is shifted away rounds.
fn chroma(by: [i32; 3], sum: [i32; 3]) -> u8 {
    byte((128 + ((weighed(by, sum) + (1 << 17)) >> 18)).clamp(16, 240))
}

/// `convert(argb, width, height, y, u, v)`: alpha ignored, each U and V the mean of its four pixels; an odd last row or
/// column repeats its edge.
///
/// # Errors
///
/// The picture or a plane is smaller than it is said to be.
pub fn convert(
    argb: &[u32],
    (width, height): (usize, usize),
    y: &mut [u8],
    u: &mut [u8],
    v: &mut [u8],
) -> Result<(), Thrown> {
    let (whole, cw) = (width * height, chroma_width(width));
    let quarter = cw * chroma_height(height);
    if argb.len() < whole || y.len() < whole || u.len() < quarter || v.len() < quarter {
        return Err(Thrown::IllegalArgument);
    }
    for (to, from) in y.iter_mut().zip(&argb[..whole]) {
        *to = luma(*from);
    }
    for i in 0..quarter {
        let (cx, cy) = (i % cw, i / cw);
        let mut sum = [0; 3];
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x, y) = ((cx * 2 + dx).min(width - 1), (cy * 2 + dy).min(height - 1));
            for (s, c) in sum.iter_mut().zip(rgb(argb[y * width + x])) {
                *s += c;
            }
        }
        u[i] = chroma(U, sum);
        v[i] = chroma(V, sum);
    }
    Ok(())
}
