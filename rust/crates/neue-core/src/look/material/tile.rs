//! `MaterialTile`: Material's ground on the processor, `material.js`'s `Ground`. One [`MaterialTile::step`] writes its
//! picture: columns × rows of little-endian RGBA, each [`MaterialTile::pp`] device pixels wide.

use std::collections::VecDeque;
use std::f64::consts::{LN_2, PI, SQRT_2};

use super::field::MaterialField;
use super::tables::{
    DEG, HEAD0, LUT_HI, LUT_L, LUT_LO, LUT_M, PART_DEPTH, SPEED0, TABLES, W_BREATH, W_BRIGHT, W_GROW, W_GUST, W_SHEAR,
    W_SPEED, W_WASH, WANDER_P, clamp, clamp_int, count, hypot, ih, index, int, js_round, pack, place, real,
};
use crate::input::double_to_float as narrow;
use crate::stored::generated::MaterialSettings;

const BIAS: f64 = 840.0 * 10_000.0;
/// The specks' three strengths.
const SPK: [f64; 3] = [0.35, 0.6, 0.9];
/// The most points of the wake's trail.
const TRAIL: usize = 40;

/// A held rect, in dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    /// Its left.
    pub x: f64,
    /// Its top.
    pub y: f64,
    /// Its width.
    pub w: f64,
    /// Its height.
    pub h: f64,
}

/// The window a tile is of: its size in dp, device pixels a dp, and its canvas in device pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// Its width, dp.
    pub w: f64,
    /// Its height, dp.
    pub h: f64,
    /// Device pixels a dp.
    pub k: f64,
    /// The canvas's width, device pixels.
    pub cw: i32,
    /// Its height.
    pub ch: i32,
}

impl Window {
    /// A window `cw` × `ch` device pixels, `k` of them a dp.
    #[must_use]
    pub fn of(cw: i32, ch: i32, k: f64) -> Self {
        Window { w: f64::from(cw) / k, h: f64::from(ch) / k, k, cw, ch }
    }
}

/// The ground's own clock (`MATERIAL.md` §5): it stops while the ground rests.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Clock {
    /// Seconds of ground time.
    pub t: f64,
    /// Seconds of the field's.
    pub field: f64,
    /// Each layer's drift, across and down.
    pub off: [f64; 6],
}

/// The pointer's state: eased, aged, and kept through a rest.
#[derive(Debug, Clone, PartialEq)]
struct Pointer {
    at: (f64, f64),
    /// Across the window, −1 to 1, and the same eased.
    n: (f64, f64),
    eased: (f64, f64),
    env: f64,
    inside: bool,
    last_move: f64,
    /// Where it was, and when, in milliseconds of awake time.
    trail: VecDeque<(f64, f64, f64)>,
}

/// A step's parameters: the envelope, the pointer, ground time, the layers' offsets, the weighted trail.
#[derive(Debug, Clone, PartialEq)]
struct Params {
    env: f64,
    at: (f64, f64),
    t: f64,
    off: [f64; 6],
    trail: Vec<(f64, f64, f64)>,
}

/// The two inks and the amounts, set by the recede.
#[derive(Debug, Clone, Default)]
struct Look {
    dot: f64,
    q: f64,
    range: f64,
    spark: f64,
    /// Every colour by mix and lightness, and its luminance.
    lut: Vec<u32>,
    luminance: Vec<f32>,
}

/// What a pixel near each node can be.
#[derive(Debug, Clone)]
struct Nodes {
    /// Its far colour, and its far and dot offsets in lightness, for each of the two sides of the far screen.
    far: Vec<u32>,
    far_l: Vec<f32>,
    dot_l: Vec<f32>,
    /// Its row in the colour table.
    mix: Vec<usize>,
    /// Its specks' colours, three a side, and their chance.
    speck: Vec<u32>,
    chance: Vec<f32>,
    /// The far screen's threshold and lean.
    threshold: Vec<f32>,
    lean: Vec<f32>,
}

/// The tile.
#[derive(Debug, Clone)]
pub struct MaterialTile {
    window: Window,
    settings: MaterialSettings,
    /// Device pixels a pixel of the tile.
    pub pp: i32,
    /// Its columns.
    pub cols: usize,
    /// Its rows.
    pub rows: usize,
    /// Its picture, as the last step left it.
    pub tile: Vec<u32>,
    /// Nodes are 2^this tile pixels apart, about 16 dp.
    sh: usize,
    nc: usize,
    nr: usize,
    nodes: Nodes,
    /// Which side of the far screen each pixel is on.
    side: Vec<bool>,
    c4: usize,
    r4: usize,
    held: Vec<f32>,
    holds: Vec<Hold>,
    field: MaterialField,
    clock: Clock,
    pointer: Pointer,
    recede: f64,
    light_ink: bool,
    look: Look,
    /// The band of luminance the last step can draw.
    pub drawn: (f64, f64),
    /// The specks' top chance.
    chance: f64,
    /// The layers' offsets in tile pixels.
    pub off: [f64; 6],
}

/// Linear sRGB from `OKLab`, each narrowed to a float.
fn ok_lin(l0: f64, a: f64, b: f64) -> [f32; 3] {
    let long = l0 + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let medium = l0 - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let short = l0 - 0.089_484_177_5 * a - 1.291_485_548_0 * b;
    let l = long * long * long;
    let m = medium * medium * medium;
    let s = short * short * short;
    [
        narrow(4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s),
        narrow(-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s),
        narrow(-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_695_685_0 * s),
    ]
}

/// A colour of `OKLab` as the page packs it, and its luminance.
fn ok_pack(l0: f64, a: f64, b: f64) -> (u32, f64) {
    let [r, g, b] = ok_lin(l0, a, b).map(|v| TABLES.enc(f64::from(v)));
    let dec = |v: u8| f64::from(TABLES.dec[usize::from(v)]);
    (pack(r, g, b), 0.2126 * dec(r) + 0.7152 * dec(g) + 0.0722 * dec(b))
}

/// How far a reaction reaches at the square of a distance: 1 at its middle, 0 at its edge.
fn fall(d2: f64, r: f64) -> f64 {
    if r <= 0.0 || d2 >= r * r {
        return 0.0;
    }
    let u = 1.0 - d2 / (r * r);
    u * u
}

/// Lightness offsets to the colour table's columns.
const SC: f64 = 159.0 / (LUT_HI - LUT_LO);

/// The colour table's column for a lightness offset.
fn column(dl: f64) -> usize {
    index(int((dl - LUT_LO) * SC + 0.5).clamp(0, count(LUT_L) - 1))
}

impl Look {
    /// The colours of the pixels nearest node `n` in a row: for each side of the far screen, one for each of the `weights` a dot
    /// has there.
    fn near(&self, nodes: &Nodes, n: usize, weights: [f64; 2]) -> [[u32; 2]; 2] {
        [n * 2, n * 2 + 1].map(|at| {
            weights.map(|weight| {
                if weight <= 0.02 {
                    return nodes.far[at];
                }
                let far = f64::from(nodes.far_l[at]);
                let dl = far + (f64::from(nodes.dot_l[at]) - far) * weight;
                self.lut[nodes.mix[n] + column(dl)]
            })
        })
    }
}

impl MaterialTile {
    /// The tile of `window`, not stepped yet.
    #[must_use]
    pub fn new(window: Window, settings: MaterialSettings, holds: Vec<Hold>, recede: bool) -> Self {
        let pp = int(js_round(settings.pixel * window.k)).max(1);
        let across = |of: i32| place((f64::from(of) / f64::from(pp)).ceil());
        let (cols, rows) = (across(window.cw), across(window.ch));
        // Kotlin's `log2` is the logarithm over ln 2, not the platform's own.
        #[allow(clippy::suboptimal_flops)]
        let sh = index(int(js_round((16.0 * window.k / f64::from(pp)).ln() / LN_2)).clamp(1, 4));
        let (nc, nr) = ((cols >> sh) + 2, (rows >> sh) + 2);
        let nodes = nc * nr;
        let (c4, r4) = (place((window.w / 4.0).ceil()), place((window.h / 4.0).ceil()));
        let light_ink = ok_pack(settings.ground, 0.0, 0.0).1 < 0.18;
        let mut made = MaterialTile {
            window,
            settings,
            pp,
            cols,
            rows,
            tile: vec![0; cols * rows],
            sh,
            nc,
            nr,
            nodes: Nodes {
                far: vec![0; nodes * 2],
                far_l: vec![0.0; nodes * 2],
                dot_l: vec![0.0; nodes * 2],
                mix: vec![0; nodes],
                speck: vec![0; nodes * 6],
                chance: vec![0.0; nodes],
                threshold: vec![0.0; nodes],
                lean: vec![0.0; nodes],
            },
            side: vec![false; cols * rows],
            c4,
            r4,
            held: vec![0.0; c4 * r4],
            holds,
            field: MaterialField::new(window.w, window.h),
            clock: Clock::default(),
            pointer: Pointer {
                at: (-1e4, -1e4),
                n: (0.0, 0.0),
                eased: (0.0, 0.0),
                env: 0.0,
                inside: false,
                last_move: -1e9,
                trail: VecDeque::new(),
            },
            recede: 0.0,
            light_ink,
            look: Look::default(),
            drawn: (0.0, 0.0),
            chance: 0.0,
            off: [0.0; 6],
        };
        made.place_holds();
        made.set_recede(recede);
        made
    }

    /// The hold grid (4 dp cells): 1 inside a held rect, fading to 0 over 28 dp outside it, the most over the rects held.
    fn place_holds(&mut self) {
        self.held.fill(0.0);
        for r in &self.holds {
            for j in 0..self.r4 {
                let y = (real(j) + 0.5) * 4.0;
                let dy = (r.y - y).max(0.0).max(y - r.y - r.h);
                for i in 0..self.c4 {
                    let x = (real(i) + 0.5) * 4.0;
                    let dx = (r.x - x).max(0.0).max(x - r.x - r.w);
                    let cell = &mut self.held[j * self.c4 + i];
                    *cell = narrow(f64::from(*cell).max(clamp(1.0 - hypot(dx, dy) / 28.0, 0.0, 1.0)));
                }
            }
        }
    }

    /// The rects menus stand on now; the next step draws them.
    pub fn set_holds(&mut self, next: &[Hold]) {
        if next != self.holds {
            self.holds = next.to_vec();
            self.place_holds();
        }
    }

    /// How fast its time runs: slower under a dialog.
    #[must_use]
    pub fn rate(&self) -> f64 {
        if self.receded() { 0.4 } else { 1.0 }
    }

    /// The window it is of.
    #[must_use]
    pub fn window(&self) -> Window {
        self.window
    }

    /// `copyStateFrom`: everything that moves, from a tile of the same window at another pixel (§4.4's fourth rung): the clock,
    /// the field, the pointer, the holds and the recede, none of which the pixel is part of.
    pub fn take_after(&mut self, other: &MaterialTile) {
        self.clock = other.clock;
        self.pointer.clone_from(&other.pointer);
        self.field.clone_from(&other.field);
        self.set_holds(&other.holds);
        if other.receded() != self.receded() {
            self.set_recede(other.receded());
        }
    }

    /// Whether a dialog recedes it.
    #[must_use]
    pub fn receded(&self) -> bool {
        self.recede > 0.0
    }

    /// Colours and amounts; a dialog moves the ground 0.03 toward the ink's opposite and keeps 30 % of every layer.
    pub fn set_recede(&mut self, on: bool) {
        let st = &self.settings;
        let ink = |hue: f64, chroma: f64| (chroma * (hue * DEG).cos(), chroma * (hue * DEG).sin());
        let (a_a, b_a) = ink(st.ink_a.hue, st.ink_a.chroma);
        let (a_b, b_b) = ink(st.ink_b.hue, st.ink_b.chroma);
        self.recede = if on { 0.7 } else { 0.0 };
        let ground = st.ground + self.recede * (if self.light_ink { -0.03 } else { 0.025 });
        let dot = 0.025 + 0.10 * st.intensity;
        let cm = 0.45 + 0.6 * st.intensity;
        let far = 1.0_f64.max(1.0 + (2.0 * st.far_scale - 1.0) * st.boldness);
        let q = 2.0_f64.max(far * SQRT_2);
        let range = (0.15 + 0.85 * st.boldness) * (0.025 + 0.10 * st.intensity) / 0.075;
        let (mut lut, mut luminance) = (Vec::with_capacity(LUT_M * LUT_L), Vec::with_capacity(LUT_M * LUT_L));
        for mi in 0..LUT_M {
            let m = real(mi) / real(LUT_M - 1);
            let a = (a_a + (a_b - a_a) * m) * cm;
            let b = (b_a + (b_b - b_a) * m) * cm;
            for li in 0..LUT_L {
                let (colour, y) = ok_pack(ground + LUT_LO + (LUT_HI - LUT_LO) * real(li) / real(LUT_L - 1), a, b);
                lut.push(colour);
                luminance.push(narrow(y));
            }
        }
        self.look = Look { dot, q, range, spark: st.specks, lut, luminance };
    }

    /// `dt` seconds of ground time (awake time × speed × the dialog's 0.4) pass.
    fn advance(&mut self, dt: f64) {
        let c = &mut self.clock;
        c.t += dt;
        c.field += dt * W_WASH;
        for l in 0..3 {
            let heading = HEAD0[l] + 2.0 * PI * c.t / WANDER_P[l];
            let gust = 1.0 + W_GUST * 0.9 * (2.0 * PI * c.t / 37.0 + real(l)).cos();
            c.off[2 * l] += SPEED0[l] * heading.cos() * W_SPEED * gust * dt;
            c.off[2 * l + 1] += SPEED0[l] * heading.sin() * W_SPEED * gust * dt;
        }
    }

    /// The pointer at `at` dp, or gone from the window; `n` where it is across it, −1 to 1, or the phone's tilt; `now` in
    /// milliseconds of awake time.
    pub fn pointer(&mut self, at: (f64, f64), inside: bool, n: (f64, f64), now: f64) {
        let gap = 8.0_f64.max(self.settings.react.wake.r / 4.0);
        let p = &mut self.pointer;
        p.inside = inside;
        p.n = n;
        if !inside {
            return;
        }
        if p.trail.back().is_none_or(|last| hypot(at.0 - last.0, at.1 - last.1) > gap) {
            p.trail.push_back((at.0, at.1, now));
            if p.trail.len() > TRAIL {
                p.trail.pop_front();
            }
        }
        p.at = at;
        p.last_move = now;
    }

    /// The pointer left the window.
    pub fn leave(&mut self) {
        self.pointer.inside = false;
    }

    /// Part follows the phone's tilt (§12), −1 to 1 each way, in place of the pointer's place across the window.
    pub fn tilt(&mut self, n: (f64, f64)) {
        self.pointer.n = n;
    }

    /// Each step: the envelope and the parallax ease, the trail ages.
    pub fn ease(&mut self, dt: f64, now: f64) {
        let c = self.settings.character;
        let p = &mut self.pointer;
        let active = p.inside && now - p.last_move < 3000.0;
        let tau = 0.08 + 0.5 * c;
        let (toward, tau) = if active { (1.0, tau) } else { (0.0, tau * 3.0) };
        p.env += (toward - p.env) * (1.0 - (-dt / tau).exp());
        let part = 1.0 - (-dt / (0.12 + 0.5 * c)).exp();
        p.eased.0 += (p.n.0 - p.eased.0) * part;
        p.eased.1 += (p.n.1 - p.eased.1) * part;
        p.trail.retain(|point| now - point.2 < 1600.0);
    }

    /// A step: the field, the nodes, the rows, the specks; `dt` seconds of ground time, `now` milliseconds of awake time.
    pub fn step(&mut self, dt: f64, now: f64) -> &[u32] {
        if dt != 0.0 && !dt.is_nan() {
            self.advance(dt);
        }
        let full = !self.field.warm;
        self.field.step(&self.settings.band, self.clock.field, full);
        self.field.warm = true;
        let p = self.params(now);
        self.nodes(&p);
        self.offsets(&p);
        self.rows_of();
        self.specks();
        &self.tile
    }

    fn params(&self, now: f64) -> Params {
        let p = &self.pointer;
        let part = &self.settings.react.part;
        let mut off = self.clock.off;
        if part.on {
            for l in 0..3 {
                off[2 * l] += p.eased.0 * PART_DEPTH[l] * part.s * 1.6;
                off[2 * l + 1] += p.eased.1 * PART_DEPTH[l] * part.s * 1.6;
            }
        }
        let aged = |t: f64| 0.0_f64.max(1.0 - (now - t) / 1600.0);
        let trail = p.trail.iter().map(|&(x, y, t)| (x, y, aged(t))).collect();
        Params { env: p.env, at: p.at, t: self.clock.t, off, trail }
    }

    /// Every colour and amount a pixel can take near each node.
    fn nodes(&mut self, p: &Params) {
        let s = self.window.k / f64::from(self.pp);
        let half = real(1_usize << (self.sh - 1));
        let react = &self.settings.react;
        let look = &self.look;
        let k2 = look.q * look.q / PI;
        let live = p.env > 0.01;
        let reach = if live && react.light.on { react.light.r } else { 0.0 };
        let none = Vec::new();
        let trail = if react.wake.on { &p.trail } else { &none };
        let wake = react.wake.r;
        let mut around = (1e9, 1e9, -1e9, -1e9);
        for &(x, y, _) in trail {
            around = (x.min(around.0), y.min(around.1), x.max(around.2), y.max(around.3));
        }
        let around = (around.0 - wake, around.1 - wake, around.2 + wake, around.3 + wake);
        let (mut lo, mut hi) = (1.0_f64, 0.0_f64);
        let mut top_chance = 0.0;
        for j in 0..self.nr {
            for i in 0..self.nc {
                let at = j * self.nc + i;
                let x = self.window.w.min((real(i << self.sh) + half) / s);
                let y = self.window.h.min((real(j << self.sh) + half) / s);
                let f = self.field.sample(x, y);
                let ci4 = clamp_int(int(x / 4.0), 0, count(self.c4) - 1);
                let ri4 = clamp_int(int(y / 4.0), 0, count(self.r4) - 1);
                let g = 1.0 - f64::from(self.held[index(ri4) * self.c4 + index(ci4)]).max(self.recede);
                let (dx, dy) = (x - p.at.0, y - p.at.1);
                let d2 = dx * dx + dy * dy;
                let near = live && d2 < reach * reach && react.light.on;
                let mut dark =
                    0.42 - 0.7 * f.snc + (W_GROW * f.sb + W_BREATH * (2.0 * PI * p.t / 11.0 + 4.0 * f.snc).sin());
                if near {
                    dark -= react.light.s * 0.3 * fall(d2, react.light.r) * p.env;
                }
                if !trail.is_empty() && x > around.0 && x < around.2 && y > around.1 && y < around.3 {
                    let weight = trail.iter().fold(0.0, |sum, &(px, py, w)| {
                        let (ex, ey) = (x - px, y - py);
                        sum + fall(ex * ex + ey * ey, wake) * w
                    });
                    dark -= react.wake.s * 0.45 * 1.0_f64.min(weight);
                }
                self.nodes.threshold[at] = narrow(clamp(dark, 0.03, 0.8) * k2);
                self.nodes.lean[at] = narrow(0.0 + W_SHEAR * f.sb * look.q * 0.3);
                let mix = clamp(0.5 + 0.9 * f.sn + 0.45 * f.sb, 0.0, 1.0);
                let row = place(mix * real(LUT_M - 1) + 0.5).min(LUT_M - 1) * LUT_L;
                self.nodes.mix[at] = row;
                let dot = (look.dot * (0.7 * f.sn + 0.75 * f.sb * W_BRIGHT) + 0.024) * g;
                let spark = look.spark * g;
                let mut chance = (0.01 + 0.06 * f.sb + 0.025 * 0.0_f64.max(f.snf - 0.1))
                    * (0.5 + 0.9 * self.settings.intensity)
                    * 0.8
                    * g;
                if near {
                    chance *= 1.0 + 4.0 * react.light.s * fall(d2, react.light.r) * p.env;
                }
                self.nodes.chance[at] = narrow(chance);
                if chance > top_chance {
                    top_chance = chance;
                }
                let bright = |cell: usize| f64::from(look.luminance[cell]);
                for side in 0..2 {
                    let far = (if side == 0 { -0.055 } else { 0.0 }) * look.range * g;
                    let b = at * 2 + side;
                    self.nodes.far_l[b] = narrow(far);
                    self.nodes.dot_l[b] = narrow(0.41 * far + 0.59 * dot);
                    let cell = row + column(far);
                    self.nodes.far[b] = look.lut[cell];
                    lo = lo.min(bright(cell));
                    hi = hi.max(bright(cell)).max(bright(row + column(f64::from(self.nodes.dot_l[b]))));
                    for (level, strength) in SPK.iter().enumerate() {
                        let cell = row + column((1.0 - strength) * far + strength * spark);
                        self.nodes.speck[b * 3 + level] = look.lut[cell];
                        hi = hi.max(bright(cell));
                    }
                }
            }
        }
        self.drawn = (lo, hi);
        self.chance = top_chance;
    }

    /// The layers' offsets for the step, in tile pixels: the far and the middle layer in sixteenths of a pixel at character
    /// 1, the near in whole pixels.
    fn offsets(&mut self, p: &Params) {
        let s = self.window.k / f64::from(self.pp);
        let qz = 2.0_f64.powf(-4.0 * self.settings.character);
        let quantised = |v: f64| js_round(v / qz) * qz;
        self.off = [
            quantised(p.off[0] * s) + BIAS,
            quantised(p.off[1] * s) + BIAS,
            quantised(p.off[2] * s),
            quantised(p.off[3] * s),
            js_round(p.off[4] * s) + BIAS,
            js_round(p.off[5] * s) + BIAS,
        ];
    }

    /// The far layer (clusters on a 45° screen) and Drift's dots (one pixel in each 2 × 2, shared by area).
    fn rows_of(&mut self) {
        let half = 1_usize << (self.sh - 1);
        let qq = self.look.q;
        let hh = qq / 2.0 - 0.5;
        let [fx, fy, mx, my, ..] = self.off;
        let (mxi, myi) = (mx.floor(), my.floor());
        let (fxm, fym) = (mx - mxi, my - myi);
        let across = [0, 1].map(|u| if int(real(u) - mxi) & 1 == 0 { 1.0 - fxm } else { fxm });
        for v in 0..self.rows {
            let row = ((v + half) >> self.sh) * self.nc;
            let yy = real(v) + fy;
            let mut a = ((fx - yy) % qq + qq) % qq;
            let mut c = ((fx + yy) % qq + qq) % qq;
            let wy = if int(real(v) - myi) & 1 == 0 { 1.0 - fym } else { fym };
            let mut pixels = &mut self.tile[v * self.cols..(v + 1) * self.cols];
            let mut sides = &mut self.side[v * self.cols..(v + 1) * self.cols];
            // Along a row the pixels nearest one node are any of four colours: by their side of the far screen, and by whether
            // they are odd. The first node has half as many as the others.
            let (mut n, mut run, mut odd) = (row, half, 0);
            while !pixels.is_empty() {
                let colours = self.look.near(&self.nodes, n, across.map(|across| across * wy));
                let (threshold, lean) = (f64::from(self.nodes.threshold[n]), f64::from(self.nodes.lean[n]));
                let long = run.min(pixels.len());
                let (own, others) = pixels.split_at_mut(long);
                let (own_sides, other_sides) = sides.split_at_mut(long);
                (pixels, sides) = (others, other_sides);
                for (pixel, side) in own.iter_mut().zip(own_sides) {
                    // Turned back into the screen's cell by adding or taking nothing or a whole one, never by a branch: which it
                    // is changes every few pixels, and a processor cannot guess it.
                    let la = a + lean;
                    let turned = la - if la >= qq { qq } else { 0.0 } + if la < 0.0 { qq } else { 0.0 };
                    let da = turned - hh;
                    let dc = c - hh;
                    *side = da * da + dc * dc >= threshold;
                    *pixel = colours[usize::from(*side)][odd];
                    odd ^= 1;
                    a += 1.0;
                    a -= if a >= qq { qq } else { 0.0 };
                    c += 1.0;
                    c -= if c >= qq { qq } else { 0.0 };
                }
                (n, run) = (n + 1, half * 2);
            }
        }
    }

    /// Drift's specks, in front: at most one in each 2 × 2 cell, at one of three strengths by how far its chance is passed.
    fn specks(&mut self) {
        let half = 1_usize << (self.sh - 1);
        let (nx, ny) = (int(self.off[4]), int(self.off[5]));
        let (bx0, by0) = (nx >> 1, ny >> 1);
        let (ox, oy) = (nx & 1, ny & 1);
        let (cols, rows) = (count(self.cols), count(self.rows));
        let node = |at: i32| (index(at) + half) >> self.sh;
        for j in 0..(rows >> 1) + 2 {
            let row = node(clamp_int(j * 2 - oy, 0, rows - 1)) * self.nc;
            for i in 0..(cols >> 1) + 2 {
                let hash = |s: i32| ih(bx0 + i, by0 + j, s);
                let h = hash(3);
                let near = row + node(clamp_int(i * 2 - ox, 0, cols - 1));
                if h >= self.chance || h >= f64::from(self.nodes.chance[near]) * 1.25 {
                    continue;
                }
                let u = i * 2 + i32::from(hash(4) >= 0.5) - ox;
                let v = j * 2 + i32::from(hash(5) >= 0.5) - oy;
                if u < 0 || v < 0 || u >= cols || v >= rows {
                    continue;
                }
                let at = node(v) * self.nc + node(u);
                let chance = f64::from(self.nodes.chance[at]);
                if h < chance {
                    let passed = (chance - h) / 0.008;
                    let level = usize::from(passed >= 0.4) + usize::from(passed >= 0.75);
                    let cell = index(v) * self.cols + index(u);
                    self.tile[cell] = self.nodes.speck[(at * 2 + usize::from(self.side[cell])) * 3 + level];
                }
            }
        }
    }
}

/// The ground with no layer (§10's hold at full strength): the colour table at lightness offset 0, in the middle of the two
/// inks' mix, which is the flat fill the kit's paper is on Material. Little-endian RGBA, alpha 255.
#[must_use]
pub fn flat(settings: &MaterialSettings, recede: bool) -> u32 {
    let window = Window { w: 4.0, h: 4.0, k: 1.0, cw: 4, ch: 4 };
    let tile = MaterialTile::new(window, settings.clone(), Vec::new(), recede);
    let row = place(0.5 * real(LUT_M - 1) + 0.5);
    tile.look.lut[row * LUT_L + column(0.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stored::documents::default_preferences;

    impl MaterialTile {
        /// `material.js`'s own rows, each pixel worked out by itself.
        fn rows_plainly(&mut self) {
            let half = 1_usize << (self.sh - 1);
            let qq = self.look.q;
            let hh = qq / 2.0 - 0.5;
            let [fx, fy, mx, my, ..] = self.off;
            let (mxi, myi) = (mx.floor(), my.floor());
            let (fxm, fym) = (mx - mxi, my - myi);
            let nodes = &self.nodes;
            for v in 0..self.rows {
                let row = ((v + half) >> self.sh) * self.nc;
                let threshold = &nodes.threshold[row..row + self.nc];
                let lean = &nodes.lean[row..row + self.nc];
                let yy = real(v) + fy;
                let mut a = ((fx - yy) % qq + qq) % qq;
                let mut c = ((fx + yy) % qq + qq) % qq;
                let wy = if int(real(v) - myi) & 1 == 0 { 1.0 - fym } else { fym };
                let drawn = &mut self.tile[v * self.cols..(v + 1) * self.cols];
                let sides = &mut self.side[v * self.cols..(v + 1) * self.cols];
                for (u, (pixel, side)) in drawn.iter_mut().zip(sides).enumerate() {
                    let n = (u + half) >> self.sh;
                    let la = a + f64::from(lean[n]);
                    let turned = if la >= qq {
                        la - qq
                    } else if la < 0.0 {
                        la + qq
                    } else {
                        la
                    };
                    let da = turned - hh;
                    let dc = c - hh;
                    *side = da * da + dc * dc >= f64::from(threshold[n]);
                    let at = (row + n) * 2 + usize::from(*side);
                    let across = if int(real(u) - mxi) & 1 == 0 { 1.0 - fxm } else { fxm };
                    let weight = across * wy;
                    *pixel = if weight <= 0.02 {
                        nodes.far[at]
                    } else {
                        let far = f64::from(nodes.far_l[at]);
                        let dl = far + (f64::from(nodes.dot_l[at]) - far) * weight;
                        self.look.lut[nodes.mix[row + n] + column(dl)]
                    };
                    a += 1.0;
                    if a >= qq {
                        a -= qq;
                    }
                    c += 1.0;
                    if c >= qq {
                        c -= qq;
                    }
                }
            }
        }
    }

    #[test]
    fn a_row_worked_out_a_node_at_a_time_is_the_plain_one() {
        let kai = default_preferences().material;
        let mut seen = [false; 5];
        // Odd widths, a node of every size, and windows narrower than half a node.
        for (cw, ch, k) in
            [(331, 97, 1.0), (640, 203, 2.0), (211, 75, 1.25), (97, 61, 0.4), (3, 5, 1.0), (418, 90, 3.0)]
        {
            for (i, pixel) in [1.0, 2.0, 3.0, 7.0].into_iter().enumerate() {
                let (character, far_scale) = ([0.0, 0.35, 1.0, 0.7][i], [1.0, 2.5, 1.7, 4.0][i]);
                let settings = MaterialSettings { character, far_scale, pixel, ..kai.clone() };
                let held = vec![Hold { x: 40.0, y: 10.0, w: 60.0, h: 30.0 }];
                let mut tile = MaterialTile::new(Window::of(cw, ch, k), settings, held, i == 2);
                seen[tile.sh] = true;
                for step in 0..6 {
                    let now = real(step) * 66.0;
                    tile.pointer((9.0 * real(step), 20.0), true, (real(step) / 6.0, -0.4), now);
                    tile.ease(1.0 / 15.0, now);
                    tile.step(0.31, now);
                    tile.rows_of();
                    let quick = (tile.tile.clone(), tile.side.clone());
                    tile.rows_plainly();
                    assert!(quick == (tile.tile.clone(), tile.side.clone()), "{cw} by {ch} at {k}, pixel {pixel}");
                }
            }
        }
        assert_eq!(seen, [false, true, true, true, true]);
    }
}
