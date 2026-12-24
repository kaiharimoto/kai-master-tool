//! `MaterialTables`: the constants, the noise and the small arithmetic of `material.js`, in its order.

use std::f64::consts::PI;
use std::sync::LazyLock;

use crate::input::double_to_float as narrow;

/// The colour table's steps of mix between the two inks.
pub(super) const LUT_M: usize = 48;
/// The colour table's steps of lightness.
pub(super) const LUT_L: usize = 160;
/// The least lightness offset in the table.
pub(super) const LUT_LO: f64 = -0.14;
/// The most.
pub(super) const LUT_HI: f64 = 0.18;
/// Radians a degree.
pub(super) const DEG: f64 = PI / 180.0;

/// The Weather ambient's row.
pub(super) const W_SPEED: f64 = 1.4;
pub(super) const W_WASH: f64 = 1.6;
pub(super) const W_GROW: f64 = 0.25;
pub(super) const W_BRIGHT: f64 = 1.2;
pub(super) const W_SHEAR: f64 = 0.5;
pub(super) const W_BREATH: f64 = 0.06;
pub(super) const W_GUST: f64 = 0.6;

/// Each layer's speed and heading at rest (far, middle, near), the literals `material.js` gives.
pub(super) const SPEED0: [f64; 3] = [0.743_303_437_365_925_2, 0.465_725_240_887_800_7, 0.380_788_655_293_195_4];
pub(super) const HEAD0: [f64; 3] = [0.343_023_940_420_703_4, 2.880_990_261_842_452_3, -1.165_904_540_509_813_2];
pub(super) const WANDER_P: [f64; 3] = [420.0, 660.0, 780.0];
pub(super) const PART_DEPTH: [f64; 3] = [3.0, 8.0, 16.0];

/// `Double.toInt()`, the JVM's `d2i`: toward zero, a NaN 0, past either end the end.
#[allow(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "`as` saturates and answers 0 for a NaN, as the JVM does, and this runs once a pixel"
)]
pub(super) fn int(x: f64) -> i32 {
    x as i32
}

/// `int` where the value is a place in an array: below 0 is 0.
pub(super) fn place(x: f64) -> usize {
    index(int(x))
}

/// An `Int` that is a place in an array: below 0 is 0.
pub(super) fn index(x: i32) -> usize {
    usize::try_from(x).unwrap_or(0)
}

/// A count as an `Int`; every one here is far below its end.
pub(super) fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// A count as a `Double`.
pub(super) fn real(n: usize) -> f64 {
    f64::from(count(n))
}

/// Nanoseconds as a double: `Long.toDouble()`.
#[allow(clippy::as_conversions, clippy::cast_precision_loss)]
pub(super) fn whole(n: i64) -> f64 {
    n as f64
}

/// JavaScript's `Math.round`: the nearest integer, ties toward +∞.
#[must_use]
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `clamp`, two plain comparisons.
pub(super) fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

/// `clamp` of an `Int`, the low end asked first.
pub(super) fn clamp_int(v: i32, a: i32, b: i32) -> i32 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

/// The tables made once.
pub(super) struct Tables {
    /// Linear to sRGB bytes, 4096 steps.
    enc: Vec<u8>,
    /// sRGB bytes to linear.
    pub dec: Vec<f32>,
    perm: Vec<u8>,
    gx: Vec<f32>,
    gy: Vec<f32>,
}

pub(super) static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let enc = (0..4096)
        .map(|i| {
            let c = f64::from(i) / 4095.0;
            let v = 255.0 * (if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 });
            u8::try_from(int(js_round(v)).clamp(0, 255)).unwrap_or_default()
        })
        .collect();
    let dec = (0..256)
        .map(|i| {
            let c = f64::from(i) / 255.0;
            narrow(if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) })
        })
        .collect();
    let mut s = 1337_u64;
    let mut rnd = || {
        s = (s * 1_664_525 + 1_013_904_223) & 0xffff_ffff;
        f64::from(u32::try_from(s).unwrap_or_default()) / 4_294_967_296.0
    };
    let mut p: Vec<u8> = (0..=255).collect();
    for i in (1..256).rev() {
        let j = place(rnd() * real(i + 1));
        p.swap(i, j);
    }
    let mut gx = Vec::with_capacity(256);
    let mut gy = Vec::with_capacity(256);
    for _ in 0..256 {
        let a = rnd() * PI * 2.0;
        gx.push(narrow(a.cos()));
        gy.push(narrow(a.sin()));
    }
    let perm = p.iter().chain(&p).copied().collect();
    Tables { enc, dec, perm, gx, gy }
});

impl Tables {
    /// A linear channel as its sRGB byte.
    pub(super) fn enc(&self, v: f64) -> u8 {
        self.enc[if v <= 0.0 {
            0
        } else if v >= 1.0 {
            4095
        } else {
            place(v * 4095.0)
        }]
    }

    fn perlin(&self, x: f64, y: f64) -> f64 {
        let (xi, yi) = (x.floor(), y.floor());
        let (xf, yf) = (x - xi, y - yi);
        let (bx, by) = (index(int(xi) & 255), index(int(yi) & 255));
        let u = xf * xf * xf * (xf * (xf * 6.0 - 15.0) + 10.0);
        let v = yf * yf * yf * (yf * (yf * 6.0 - 15.0) + 10.0);
        let perm = |i: usize| usize::from(self.perm[i]);
        let a = perm(bx + perm(by));
        let b = perm(bx + 1 + perm(by));
        let c = perm(bx + perm(by + 1));
        let d = perm(bx + 1 + perm(by + 1));
        let grad = |i: usize, x: f64, y: f64| f64::from(self.gx[i]) * x + f64::from(self.gy[i]) * y;
        let n00 = grad(a, xf, yf);
        let n10 = grad(b, xf - 1.0, yf);
        let n01 = grad(c, xf, yf - 1.0);
        let n11 = grad(d, xf - 1.0, yf - 1.0);
        let x1 = n00 + u * (n10 - n00);
        let x2 = n01 + u * (n11 - n01);
        1.41 * (x1 + v * (x2 - x1))
    }

    /// Two sheets of noise a unit of `z` apart, and what lies between them.
    pub(super) fn n3(&self, x: f64, y: f64, z: f64) -> f64 {
        let zi = z.floor();
        let f = z - zi;
        let s = f * f * (3.0 - 2.0 * f);
        let a = self.perlin(x + zi * 17.13, y + zi * 31.71);
        let b = self.perlin(x + (zi + 1.0) * 17.13, y + (zi + 1.0) * 31.71);
        a + s * (b - a)
    }
}

/// V8's `Math.hypot` of two: normalised to the larger, summed with Kahan's compensation.
#[must_use]
pub fn hypot(x: f64, y: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax.is_nan() || ay.is_nan() {
        return f64::NAN;
    }
    let mut max = 0.0;
    if ax > max {
        max = ax;
    }
    if ay > max {
        max = ay;
    }
    if max.is_infinite() {
        return f64::INFINITY;
    }
    if max == 0.0 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut compensation = 0.0;
    for v in [ax, ay] {
        let n = v / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// The specks' hash: an unsigned 32-bit value over 2³².
#[must_use]
pub fn ih(x: i32, y: i32, s: i32) -> f64 {
    let sum = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263));
    let mut h = sum.wrapping_add(s.wrapping_mul(2_147_483_647)).cast_unsigned();
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    f64::from(h ^ (h >> 16)) / 4_294_967_296.0
}

/// A colour as `material.js` packs it: little-endian RGBA in a 32-bit word, alpha 255.
pub(super) fn pack(r: u8, g: u8, b: u8) -> u32 {
    u32::from_le_bytes([r, g, b, 255])
}

/// FNV-1a 32 over the words' little-endian bytes, as eight hex digits (`material.js`'s `fnv`).
#[must_use]
pub fn fnv(words: &[u32]) -> String {
    let h = words
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .fold(0x811c_9dc5_u32, |h, byte| (h ^ u32::from(byte)).wrapping_mul(16_777_619));
    format!("{h:08x}")
}
