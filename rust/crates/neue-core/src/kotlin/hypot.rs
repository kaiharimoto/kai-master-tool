//! `kotlin.math.hypot`: `Math.hypot`, which the JDK answers with `FdLibm`'s, the same on every machine. A platform's own
//! differs from it in the last place.
//!
//! The steps are Sun's fdlibm `e_hypot.c`, which its notice lets anyone use, copy and change; that is kept here:
//! "Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved. Developed at `SunSoft`, a Sun Microsystems, Inc.
//! business. Permission to use, copy, modify, and distribute this software is freely granted, provided that this notice is
//! preserved."
//!
//! Parity lane: `world-geometry`.

/// The top half of a double's bits, without its sign.
fn high(x: f64) -> i64 {
    i64::try_from((x.to_bits() >> 32) & 0x7fff_ffff).unwrap_or(0)
}

/// The double whose top half is `high` and whose other half is nought.
fn from_high(high: i64) -> f64 {
    f64::from_bits(u64::try_from(high).unwrap_or(0) << 32)
}

/// 2 to the power `k`, for a `k` between -1022 and 1023.
fn power(k: i64) -> f64 {
    from_high((1023 + k) << 20)
}

/// `hypot(x, y)`.
#[must_use]
#[allow(clippy::many_single_char_names)] // fdlibm's own names.
pub fn hypot(x: f64, y: f64) -> f64 {
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    let (mut a, mut b) = (x.abs(), y.abs());
    if high(b) > high(a) {
        (a, b) = (b, a);
    }
    let (mut ha, mut hb) = (high(a), high(b));
    if ha - hb > 0x03c0_0000 {
        // One is past 2^60 times the other.
        return a + b;
    }
    let mut k = 0;
    if ha > 0x5f30_0000 {
        ha -= 0x2580_0000;
        hb -= 0x2580_0000;
        k += 600;
        (a, b) = (a * power(-600), b * power(-600));
    }
    if hb < 0x20b0_0000 {
        if hb < 0x0010_0000 {
            if b == 0.0 {
                return a;
            }
            (a, b) = (a * power(1022), b * power(1022));
            (ha, hb) = (high(a), high(b));
            if hb > ha {
                (a, b) = (b, a);
                (ha, hb) = (hb, ha);
            }
            k -= 1022;
        } else {
            ha += 0x2580_0000;
            hb += 0x2580_0000;
            k -= 600;
            (a, b) = (a * power(600), b * power(600));
        }
    }
    let w = a - b;
    let root = if w > b {
        let t1 = from_high(ha);
        let t2 = a - t1;
        (t1 * t1 - (b * (-b) - t2 * (a + t1))).sqrt()
    } else {
        let a = a + a;
        let y1 = from_high(hb);
        let y2 = b - y1;
        let t1 = from_high(ha + 0x0010_0000);
        let t2 = a - t1;
        (t1 * y1 - (w * (-w) - (t1 * y2 + t2 * b))).sqrt()
    };
    if k == 0 { root } else { power(k) * root }
}
