//! `MaterialField`: a slow octave of noise on a 48 dp grid, a fine one on a 16 dp grid (half its rows a step, by its
//! phase), their wash, and the band that crosses the window. The phase and the fine octave's rows are state.

use super::tables::{DEG, TABLES, clamp, count, int, real};
use crate::input::double_to_float as narrow;
use crate::stored::generated::MaterialSettingsBand;

/// The fine grid's pitch, dp.
const G: f64 = 16.0;
/// The slow grid's.
const GC: f64 = 48.0;

/// The field of one window.
#[derive(Debug, Clone)]
pub(super) struct MaterialField {
    w: f64,
    h: f64,
    /// Columns and rows of the fine grid.
    pub fc: usize,
    /// See [`Self::fc`].
    pub fr: usize,
    cc: usize,
    cr: usize,
    slow: Vec<f32>,
    fine: Vec<f32>,
    wash: Vec<f32>,
    sx: f64,
    sy: f64,
    s: f64,
    bw: f64,
    bs: f64,
    phase: i32,
    /// Whether it has been stepped once, and every row is this field's own.
    pub warm: bool,
}

/// What [`MaterialField::sample`] reads at one point: the wash, its fine octave, its slow one, the band.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Sample {
    /// The wash.
    pub sn: f64,
    /// Its fine octave.
    pub snf: f64,
    /// Its slow one.
    pub snc: f64,
    /// The band.
    pub sb: f64,
}

impl MaterialField {
    /// The field of a window `w` × `h` dp, not stepped yet.
    pub(super) fn new(w: f64, h: f64) -> Self {
        let cells = |of: f64, pitch: f64| super::tables::place((of / pitch).ceil()) + 3;
        let (fc, fr, cc, cr) = (cells(w, G), cells(h, G), cells(w, GC), cells(h, GC));
        MaterialField {
            w,
            h,
            fc,
            fr,
            cc,
            cr,
            slow: vec![0.0; cc * cr],
            fine: vec![0.0; fc * fr],
            wash: vec![0.0; fc * fr],
            sx: 0.0,
            sy: 1.0,
            s: 0.0,
            bw: 1.0,
            bs: 1.0,
            phase: 0,
            warm: false,
        }
    }

    /// One step at field time `time`: every row of the fine octave when `full`, else the rows of the step's parity.
    pub(super) fn step(&mut self, band: &MaterialSettingsBand, time: f64, full: bool) {
        let noise = &*TABLES;
        self.phase = self.phase.wrapping_add(1);
        let half = self.phase & 1;
        for j in 0..self.cr {
            let y = ((real(j) - 1.0) * GC) / 300.0 - time * 0.010;
            for i in 0..self.cc {
                let x = ((real(i) - 1.0) * GC) / 300.0;
                self.slow[j * self.cc + i] = narrow(noise.n3(x, y, time * 0.022));
            }
        }
        for j in 0..self.fr {
            let y = (real(j) - 1.0) * G;
            let cy = y / GC + 1.0;
            let cj = int(cy.floor()).max(0).min(count(self.cr) - 2);
            let ty = cy - f64::from(cj);
            for i in 0..self.fc {
                let k = j * self.fc + i;
                let x = (real(i) - 1.0) * G;
                if full || (count(j) & 1) == half {
                    self.fine[k] = narrow(noise.n3(x / 80.0 + time * 0.025, y / 80.0, time * 0.06 + 2.0));
                }
                let cx = x / GC + 1.0;
                let ci = int(cx.floor()).max(0).min(count(self.cc) - 2);
                let tx = cx - f64::from(ci);
                let q = super::tables::index(cj) * self.cc + super::tables::index(ci);
                let at = |q: usize| f64::from(self.slow[q]);
                let slow = (at(q) * (1.0 - tx) + at(q + 1) * tx) * (1.0 - ty)
                    + (at(q + self.cc) * (1.0 - tx) + at(q + self.cc + 1) * tx) * ty;
                self.wash[k] = narrow(0.62 * slow + 0.38 * f64::from(self.fine[k]));
            }
        }
        let a = band.angle * DEG;
        self.sx = a.sin();
        self.sy = a.cos();
        let (p1, p2) = (self.w * self.sx, self.h * self.sy);
        let p3 = self.w * self.sx + self.h * self.sy;
        let p0 = 0.0_f64.min(p1).min(p2.min(p3));
        let span = 0.0_f64.max(p1).max(p2.max(p3)) - p0;
        self.bw = 40.0_f64.max(band.width * span * 0.5);
        self.s = p0 - 1.6 * self.bw + (((time / band.every) % 1.0 + 1.0) % 1.0) * (span + 3.2 * self.bw);
        self.bs = band.strength;
    }

    /// The field at a point.
    pub(super) fn sample(&self, x: f64, y: f64) -> Sample {
        let (fx, fy) = (x / G + 1.0, y / G + 1.0);
        let i = int(fx).max(0).min(count(self.fc) - 2);
        let j = int(fy).max(0).min(count(self.fr) - 2);
        let tx = clamp(fx - f64::from(i), 0.0, 1.0);
        let ty = clamp(fy - f64::from(j), 0.0, 1.0);
        let k = super::tables::index(j) * self.fc + super::tables::index(i);
        let weights = [(1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty];
        let of = |grid: &[f32]| {
            f64::from(grid[k]) * weights[0]
                + f64::from(grid[k + 1]) * weights[1]
                + f64::from(grid[k + self.fc]) * weights[2]
                + f64::from(grid[k + self.fc + 1]) * weights[3]
        };
        let (sn, snf) = (of(&self.wash), of(&self.fine));
        let d = (x * self.sx + y * self.sy - self.s) / self.bw;
        Sample { sn, snf, snc: (sn - 0.38 * snf) / 0.62, sb: self.bs * (-d * d).exp() }
    }
}
