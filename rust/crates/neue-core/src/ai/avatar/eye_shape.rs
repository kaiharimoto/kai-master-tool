//! `core/ai/avatar/EyeShape.kt`: every eye is 64 points, so any face melts into any other point by point.
//!
//! Parity lane: `avatar-faces`.

use std::f64::consts::PI as PI64;
use std::sync::LazyLock;

use super::avatar_rig::K;
use crate::kotlin::floats::{PI, coerce, cos, float, max, min, narrow, pow, sign, sin};
use crate::kotlin::hypot::hypot;

/// `Oval`: an oval in reference pixels, turned `tilt` degrees about its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Oval {
    pub cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
    pub tilt: f32,
}

/// `EyeBase`: one eye as fitted: its oval, its tilt in degrees and its superellipse exponent `n` (2 is an ellipse).
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct EyeBase {
    pub cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
    pub tilt: f32,
    pub n: f32,
}

/// `Vein`: one line of the net: a cubic path, stroked `width` reference pixels wide.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Vein {
    pub name: &'static str,
    pub path: &'static [f32],
    pub width: f32,
    pub closed: bool,
}

/// `EyeGlyph`: the face an expression draws instead of the oval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum EyeGlyph {
    ChevronRight,
    ChevronLeft,
    T,
    Heart,
}

/// `EyePose`: what one eye is doing, in rig units. `rx` 13 and `ry` 20 are the fitted size, `dx` and `dy` move it in units
/// of [`K`] reference pixels, and the lids cut the oval; a `glyph` replaces it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct EyePose {
    pub rx: f32,
    pub ry: f32,
    pub n: f32,
    pub tilt: f32,
    pub lid_top: f32,
    pub slant: f32,
    pub tcurve: f32,
    pub lid_bot: f32,
    pub curve: f32,
    pub dx: f32,
    pub dy: f32,
    pub glyph: Option<EyeGlyph>,
}

impl Default for EyePose {
    /// `reset`.
    fn default() -> Self {
        Self {
            rx: 13.0,
            ry: 20.0,
            n: 2.0,
            tilt: 0.0,
            lid_top: 0.0,
            slant: 0.0,
            tcurve: 0.0,
            lid_bot: 0.0,
            curve: 0.0,
            dx: 0.0,
            dy: 0.0,
            glyph: None,
        }
    }
}

impl EyePose {
    /// `ease`: every number `a` of the way toward `o`; the glyph switches at once.
    pub fn ease(&mut self, o: &Self, a: f32) {
        for (now, to) in [
            (&mut self.rx, o.rx),
            (&mut self.ry, o.ry),
            (&mut self.n, o.n),
            (&mut self.tilt, o.tilt),
            (&mut self.lid_top, o.lid_top),
            (&mut self.slant, o.slant),
            (&mut self.tcurve, o.tcurve),
            (&mut self.lid_bot, o.lid_bot),
            (&mut self.curve, o.curve),
            (&mut self.dx, o.dx),
            (&mut self.dy, o.dy),
        ] {
            *now += (to - *now) * a;
        }
        self.glyph = o.glyph;
    }
}

/// `POINTS`: how many points an eye's outline has.
pub const POINTS: usize = 64;

/// An eye's outline: `x0, y0, x1, y1…`.
pub type Outline = [f32; 2 * POINTS];

/// `Placed`: where an outline sits (its tilt in radians) and how open it is: 1 wide open, 0 shut to a line.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Placed {
    pub cx: f32,
    pub cy: f32,
    pub tilt: f32,
    pub open: f32,
}

impl Default for Placed {
    fn default() -> Self {
        Self { cx: 0.0, cy: 0.0, tilt: 0.0, open: 1.0 }
    }
}

const CHEVRON_RIGHT: [(f64, f64); 6] =
    [(-0.8, -0.95), (-0.3, -0.95), (0.85, 0.0), (-0.3, 0.95), (-0.8, 0.95), (0.3, 0.0)];
const CHEVRON_LEFT: [(f64, f64); 6] = [(0.8, -0.95), (0.3, -0.95), (-0.85, 0.0), (0.3, 0.95), (0.8, 0.95), (-0.3, 0.0)];
const T: [(f64, f64); 8] = [
    (-0.95, -0.9),
    (0.95, -0.9),
    (0.95, -0.5),
    (0.24, -0.5),
    (0.24, 0.95),
    (-0.24, 0.95),
    (-0.24, -0.5),
    (-0.95, -0.5),
];

static GLYPHS: LazyLock<[Outline; 4]> =
    LazyLock::new(|| [resample(&CHEVRON_RIGHT), resample(&CHEVRON_LEFT), resample(&T), resample(&heart())]);

/// `glyphs`: a glyph as an outline in the eye's own unit box (±1 across, ±1 down), resampled to [`POINTS`].
#[must_use]
pub fn glyph(g: EyeGlyph) -> &'static Outline {
    let [right, left, t, heart] = &*GLYPHS;
    match g {
        EyeGlyph::ChevronRight => right,
        EyeGlyph::ChevronLeft => left,
        EyeGlyph::T => t,
        EyeGlyph::Heart => heart,
    }
}

/// The heart curve, fitted to the unit box.
fn heart() -> Vec<(f64, f64)> {
    let p: Vec<(f64, f64)> = (0..48)
        .map(|i| {
            let t = f64::from(i) / 48.0 * 2.0 * PI64;
            let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            (16.0 * t.sin().powf(3.0), -y)
        })
        .collect();
    let mx = p.iter().map(|q| q.0.abs()).fold(f64::NEG_INFINITY, f64::max);
    let y0 = p.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
    let y1 = p.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max);
    p.iter().map(|(x, y)| (x / mx, (y - f64::midpoint(y0, y1)) / ((y1 - y0) / 2.0))).collect()
}

/// `resample`: a closed polygon as [`POINTS`] points by arc length, clockwise on screen, from its rightmost point.
#[must_use]
pub fn resample(src: &[(f64, f64)]) -> Outline {
    let mut p = src.to_vec();
    let n = p.len();
    let area: f64 = (0..n).fold(0.0, |area, i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        area + (a.0 * b.1 - b.0 * a.1)
    });
    // Positive area with y down is clockwise on screen.
    if area < 0.0 {
        p.reverse();
    }
    let mut len = vec![0.0_f64; n + 1];
    for i in 1..=n {
        len[i] = len[i - 1] + hypot(p[i % n].0 - p[i - 1].0, p[i % n].1 - p[i - 1].1);
    }
    let mut s0 = 0;
    for (i, q) in p.iter().enumerate() {
        let best = p[s0];
        if q.0 > best.0 + 1e-9 || ((q.0 - best.0).abs() < 1e-9 && q.1.abs() < best.1.abs()) {
            s0 = i;
        }
    }
    let total = len[n];
    let mut out: Outline = [0.0; 2 * POINTS];
    for (k, at) in out.chunks_exact_mut(2).enumerate() {
        let share = f64::from(u8::try_from(k).unwrap_or_default()) / 64.0;
        let d = (len[s0] + share * total) % total;
        let mut i = 0;
        while len[i + 1] < d {
            i += 1;
        }
        let span = len[i + 1] - len[i];
        let u = if span == 0.0 { 0.0 } else { (d - len[i]) / span };
        let (a, b) = (p[i], p[(i + 1) % n]);
        at[0] = narrow(a.0 + (b.0 - a.0) * u);
        at[1] = narrow(a.1 + (b.1 - a.1) * u);
    }
    out
}

/// `target`: the outline `e` asks of the eye fitted as `base`, in reference pixels, `scale` times its size, with where it
/// sits and how open it is.
#[must_use]
pub fn target(e: &EyePose, base: &EyeBase, scale: f32) -> (Outline, Placed) {
    let ry = max(0.05, base.ry * e.ry / 20.0 * scale);
    let rx = max(0.5, base.rx * e.rx / 13.0 * scale);
    let cx = base.cx + K * e.dx;
    let cy = base.cy + K * e.dy;
    let tilt = narrow(f64::from(base.tilt + e.tilt) * PI64 / 180.0);
    let ca = cos(tilt);
    let sa = sin(tilt);
    let mut out: Outline = [0.0; 2 * POINTS];
    if let Some(g) = e.glyph {
        for (at, p) in out.chunks_exact_mut(2).zip(glyph(g).chunks_exact(2)) {
            let x = p[0] * rx;
            let y = p[1] * ry;
            at[0] = cx + x * ca - y * sa;
            at[1] = cy + x * sa + y * ca;
        }
        return (out, Placed { cx, cy, tilt, open: 1.0 });
    }
    let ex = 2.0 / max(0.3, base.n + (e.n - 2.0));
    let bow = |x: f32| 1.0 - (x / rx) * (x / rx);
    let top = |x: f32| -ry + e.lid_top * 2.0 * ry + e.slant * (x / rx) * ry * 0.6 + e.tcurve * bow(x) * ry;
    let bot = |x: f32| ry - e.lid_bot * 2.0 * ry - e.curve * bow(x) * ry;
    for (i, at) in out.chunks_exact_mut(2).enumerate() {
        let th = float(i32::try_from(i).unwrap_or_default()) / 64.0 * 2.0 * PI;
        let c = cos(th);
        let s = sin(th);
        let x = rx * sign(c) * pow(c.abs(), ex);
        let y = ry * sign(s) * pow(s.abs(), ex);
        let a = top(x);
        let b = bot(x);
        let y = if a > b { (a + b) / 2.0 } else { coerce(y, a, b) };
        at[0] = cx + x * ca - y * sa;
        at[1] = cy + x * sa + y * ca;
    }
    let open = coerce((min(bot(0.0), ry) - max(top(0.0), -ry)) / (2.0 * ry), 0.0, 1.0);
    (out, Placed { cx, cy, tilt, open })
}
