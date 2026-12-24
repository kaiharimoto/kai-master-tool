//! The holographic foil (`holo.sksl` in neue-pages, Kotlin's own) worked out on the processor. Skia runs a shader there by
//! interpreting it a few pixels at a time, some 400 nanoseconds a pixel, which is two or three milliseconds a card; this is the
//! same arithmetic compiled, eight pixels at a time. Every function is the shader's of the same name, in its words; where the
//! two part it is by a rounding, which neue-pages holds them to (`foil.rs`, `the_processor_s_foil_is_the_shader_s`).
//!
//! Nothing here knows Skia: it is handed the shader's uniforms, where a picture's pixels lie on the card, and which of them
//! are wanted.

use std::f32::consts::{LN_2, TAU};

/// How many pixels are worked out together.
const LANES: usize = 8;
type Lane = [f32; LANES];
/// One number a pixel for each of three colours, or three directions.
type Three = [Lane; 3];

/// The shader's uniforms, by its names for them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Uniforms {
    /// `uSize`: the card.
    pub size: [f32; 2],
    /// `uFeel`: the light across it, -1 to 1 each way.
    pub feel: [f32; 2],
    /// `uBand`.
    pub band: f32,
    /// `uGroove`.
    pub groove: f32,
    /// `uBevel`.
    pub bevel: f32,
    /// `uLine`.
    pub line: f32,
    /// `uArtMin` and `uArtMax`: left, top, right, bottom.
    pub art: [f32; 4],
    /// `uArtBevel`, nought for a card with no art frame.
    pub art_bevel: f32,
    /// `uLink`.
    pub link: bool,
    /// `uCorner`.
    pub corner: f32,
    /// `uEdge`.
    pub edge: f32,
    /// `uSheet`.
    pub sheet: bool,
}

/// A picture's pixels, a row after another: where its corner is on what is drawn on, and how wide it is.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// The first pixel's place.
    pub at: (i32, i32),
    /// Pixels a row.
    pub width: usize,
}

/// `foil` over the pixels of `place` that `wanted` has a number for, a byte a pixel, each as red, green, blue and alpha,
/// premultiplied; the others are clear. `back` takes a place on what is drawn on to one on the card, by rows, perspective and
/// all.
pub fn shade(foil: &Uniforms, back: &[f32; 9], place: Place, wanted: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; wanted.len() * 4];
    let mut batch = Batch::default();
    if place.width == 0 {
        return out;
    }
    for (row, line) in wanted.chunks(place.width).enumerate() {
        let y = (place.at.1 + row as i32) as f32 + 0.5;
        let start = [back[1] * y + back[2], back[4] * y + back[5], back[7] * y + back[8]];
        for (column, _) in line.iter().enumerate().filter(|(_, wanted)| **wanted > 0) {
            let x = (place.at.0 + column as i32) as f32 + 0.5;
            let whole = back[6] * x + start[2];
            let at = [(back[0] * x + start[0]) / whole, (back[3] * x + start[1]) / whole];
            let pixel = (row * place.width + column) * 4;
            match foil.at(at) {
                Pixel::Ink(alpha) => out[pixel + 3] = byte(alpha),
                Pixel::Foil(point) => {
                    batch.add(pixel, at, foil, point);
                    if batch.count == LANES {
                        batch.shade(foil, &mut out);
                    }
                }
            }
        }
    }
    batch.shade(foil, &mut out);
    out
}

fn byte(x: f32) -> u8 {
    (x * 255.0 + 0.5) as u8
}

/// What a point of the card is.
enum Pixel {
    /// Black, this much of it.
    Ink(f32),
    /// Foil.
    Foil(Point),
}

/// What the shader's `main` does to the foil at a point: so much of its light, then a grey over it.
#[derive(Clone, Copy)]
struct Point {
    dimmed: f32,
    rim: f32,
    over: f32,
}

const PLAIN: Point = Point { dimmed: 1.0, rim: 0.0, over: 0.0 };

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// `box`: how far a point is from a centred box of half this size, below nought inside.
fn boxed(p: [f32; 2], half: [f32; 2]) -> f32 {
    let q = [p[0].abs() - half[0], p[1].abs() - half[1]];
    let out = [q[0].max(0.0), q[1].max(0.0)];
    (out[0] * out[0] + out[1] * out[1]).sqrt() + q[0].max(q[1]).min(0.0)
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / length, v[1] / length, v[2] / length]
}

/// The key, upper left, and the weaker bounce from the lower right.
fn lights() -> [[f32; 3]; 2] {
    [unit([-0.55, -0.75, 0.95]), unit([0.65, 0.45, 0.9])]
}

impl Uniforms {
    /// `main`, all but the foil itself.
    fn at(&self, at: [f32; 2]) -> Pixel {
        if self.sheet {
            return Pixel::Foil(PLAIN);
        }
        let c = [self.size[0] * 0.5, self.size[1] * 0.5];
        let pc = [at[0] - c[0], at[1] - c[1]];
        let inner = [c[0] - self.band, c[1] - self.band];
        let d = boxed(pc, inner);
        if d >= 0.0 {
            return Pixel::Foil(if d < self.bevel { self.rim(pc, inner, d) } else { PLAIN });
        }
        if self.art_bevel > 0.0
            && let Some(pixel) = self.framed(pc, c)
        {
            return pixel;
        }
        Pixel::Ink(0.45 * (1.0 - smoothstep(self.line * 0.5, self.line, -d)))
    }

    /// The bevel at the border's inner edge, lit by the key.
    fn rim(&self, [x, y]: [f32; 2], inner: [f32; 2], d: f32) -> Point {
        let grad = [
            boxed([x + 0.5, y], inner) - boxed([x - 0.5, y], inner) + 1e-5,
            boxed([x, y + 0.5], inner) - boxed([x, y - 0.5], inner) + 1e-5,
        ];
        let length = (grad[0] * grad[0] + grad[1] * grad[1]).sqrt();
        let normal = unit([-grad[0] / length * 0.9, -grad[1] / length * 0.9, 0.45]);
        let key = lights()[0];
        let lit = (normal[0] * key[0] + normal[1] * key[1] + normal[2] * key[2]).clamp(0.0, 1.0);
        Point { dimmed: 1.0, rim: mix(0.35, 1.0, lit), over: 0.75 * (1.0 - smoothstep(0.0, self.bevel, d)) }
    }

    /// The frame round the artwork, and the hairlines at its edges; none where a point is neither.
    fn framed(&self, pc: [f32; 2], c: [f32; 2]) -> Option<Pixel> {
        let [left, top, right, bottom] = self.art;
        let h = [(right - left) * 0.5, (bottom - top) * 0.5];
        let pa = [pc[0] - ((left + right) * 0.5 - c[0]), pc[1] - ((top + bottom) * 0.5 - c[1])];
        let outer = boxed(pa, h);
        let art = boxed(pa, [h[0] - self.art_bevel, h[1] - self.art_bevel]);
        if self.socket(pa, h) {
            return None;
        }
        if outer <= 0.0 && art >= 0.0 {
            let k = smoothstep(0.0, (self.line * 1.5).min(self.art_bevel * 0.25), (-outer).min(art));
            return Some(Pixel::Foil(Point { dimmed: mix(0.55, 1.0, k), ..PLAIN }));
        }
        let edge = outer.abs().min(art.abs());
        (edge < self.line).then(|| Pixel::Ink(0.45 * (1.0 - smoothstep(self.line * 0.5, self.line, edge))))
    }

    /// Whether a link arrow's socket is printed over this point of the frame.
    fn socket(&self, pa: [f32; 2], h: [f32; 2]) -> bool {
        if !self.link {
            return false;
        }
        let q = [pa[0].abs(), pa[1].abs()];
        let corner = q[0] > h[0] - self.corner && q[1] > h[1] - self.corner;
        corner
            || (q[0] < self.edge && q[1] > h[1] - 2.0 * self.art_bevel)
            || (q[1] < self.edge && q[0] > h[0] - 2.0 * self.art_bevel)
    }
}

/// Points of the card that are foil, until there are enough to work out together.
#[derive(Default)]
struct Batch {
    count: usize,
    pixel: [usize; LANES],
    x: Lane,
    y: Lane,
    dimmed: Lane,
    rim: Lane,
    over: Lane,
}

impl Batch {
    fn add(&mut self, pixel: usize, at: [f32; 2], foil: &Uniforms, point: Point) {
        let i = self.count;
        self.pixel[i] = pixel;
        (self.x[i], self.y[i]) = (at[0] - foil.size[0] * 0.5, at[1] - foil.size[1] * 0.5);
        (self.dimmed[i], self.rim[i], self.over[i]) = (point.dimmed, point.rim, point.over);
        self.count += 1;
    }

    /// The points shaded into `out`, and none left.
    fn shade(&mut self, foil: &Uniforms, out: &mut [u8]) {
        if self.count == 0 {
            return;
        }
        let mut colour = foiled(&self.x, &self.y, foil);
        for channel in &mut colour {
            for i in 0..LANES {
                let light = channel[i] * self.dimmed[i];
                let light = light + (self.rim[i] - light) * self.over[i];
                // `finish`: a soft shoulder instead of a clip.
                let light = light / (1.0 + 0.3 * light);
                channel[i] = (light * 1.15).min(1.0) * 255.0 + 0.5;
            }
        }
        for (i, pixel) in self.pixel.iter().enumerate().take(self.count) {
            let to = &mut out[*pixel..*pixel + 4];
            to.copy_from_slice(&[colour[0][i] as u8, colour[1][i] as u8, colour[2][i] as u8, 255]);
        }
        self.count = 0;
    }
}

/// `foil`: silver, grating and grooves at each point, from the card's middle.
fn foiled(x: &Lane, y: &Lane, foil: &Uniforms) -> Three {
    let (mut across, mut down, mut groove): (Lane, Lane, Lane) = ([0.0; LANES], [0.0; LANES], [0.0; LANES]);
    let mut view: Three = [[0.0; LANES]; 3];
    let eye = [foil.feel[0] * 1.4, foil.feel[1] * 1.4];
    for i in 0..LANES {
        let r = (x[i] * x[i] + y[i] * y[i]).sqrt();
        let flat = r > 0.5;
        let by = if flat { r } else { 1.0 };
        across[i] = if flat { x[i] / by } else { 1.0 };
        down[i] = if flat { y[i] / by } else { 0.0 };
        groove[i] = sine(r / foil.groove);
        let v = [eye[0] - x[i] / foil.size[0], eye[1] - y[i] / foil.size[0], 2.0];
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        for (axis, v) in v.iter().enumerate() {
            view[axis][i] = v / length;
        }
    }
    let up = unit([-0.2, -0.6, 0.8]);
    let mut out: Three = [[0.0; LANES]; 3];
    let mut shine: Lane = [0.0; LANES];
    // The two lights, a tight streak and three orders of the rainbow each.
    for (light, (streaked, spread)) in lights().iter().zip([(1.25, 1.0), (0.45, 0.6)]) {
        let mut over: Lane = [0.0; LANES];
        for i in 0..LANES {
            let half = [light[0] + view[0][i], light[1] + view[1][i], light[2] + view[2][i]];
            let length = (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt();
            // `streak`: tight along the grooves, loose across them.
            let along = (half[1] * across[i] - half[0] * down[i]) / length / 0.05;
            let loose = (half[0] * across[i] + half[1] * down[i]) / length / 0.38;
            let upright = (half[2] / length).max(0.2);
            shine[i] += streaked * exponential(-(along * along + loose * loose) / (upright * upright));
            over[i] = (half[0] * across[i] + half[1] * down[i]).abs() + 0.012 * groove[i];
        }
        for (order, much) in [(1600.0, 1.0), (800.0, 0.45), (533.33, 0.2)] {
            spectrum(&over, order, 1.3 * spread * much, &mut out);
        }
    }
    for (channel, silver) in out.iter_mut().zip([0.50, 0.51, 0.54]) {
        for i in 0..LANES {
            let mirrored = view[2][i] * up[2] - view[0][i] * up[0] - view[1][i] * up[1];
            let light = silver * (0.55 + 0.30 * mirrored) + shine[i];
            channel[i] += light * (1.0 + 0.06 * groove[i]);
        }
    }
    out
}

/// `spectrum`, a wavelength's colour, `order` times `over` nanometres, added to `out` `much` times.
#[inline]
fn spectrum(over: &Lane, order: f32, much: f32, out: &mut Three) {
    const C1: [f32; 3] = [3.545_851, 2.932_252_6, 2.415_939_6];
    const X1: [f32; 3] = [0.695_490_7, 0.492_283_37, 0.276_998_8];
    const Y1: [f32; 3] = [0.023_126_39, 0.152_250_84, 0.526_079_54];
    const C2: [f32; 3] = [3.903_071_4, 3.211_829_7, 3.965_871_3];
    const X2: [f32; 3] = [0.117_486_27, 0.867_550_43, 0.660_778_6];
    const Y2: [f32; 3] = [0.848_971_3, 0.884_452_8, 0.739_494_5];
    let (mut x, mut edge): (Lane, Lane) = ([0.0; LANES], [0.0; LANES]);
    for i in 0..LANES {
        let w = order * over[i];
        x[i] = ((w - 400.0) / 300.0).max(0.0).min(1.0);
        let (a, b) = (((w - 380.0) / 40.0).max(0.0).min(1.0), ((w - 680.0) / 80.0).max(0.0).min(1.0));
        edge[i] = much * (a * a * (3.0 - 2.0 * a)) * (1.0 - b * b * (3.0 - 2.0 * b));
    }
    for (k, channel) in out.iter_mut().enumerate() {
        for i in 0..LANES {
            let (a, b) = (C1[k] * (x[i] - X1[k]), C2[k] * (x[i] - X2[k]));
            let one = (1.0 - a * a - Y1[k]).max(0.0).min(1.0);
            let two = (1.0 - b * b - Y2[k]).max(0.0).min(1.0);
            channel[i] += (one + two) * edge[i];
        }
    }
}

/// The sine of so many turns, `turns` no less than nought.
#[inline]
fn sine(turns: f32) -> f32 {
    let turns = turns - (turns as i32) as f32;
    // Half a turn either side of nought, folded to the quarter that rises.
    let turned = turns - 0.5;
    let near = 0.25 - (turned.abs() - 0.25).abs();
    let a = near * TAU;
    let s = a * a;
    let rise = a * (1.0 + s * (-1.0 / 6.0 + s * (1.0 / 120.0 + s * (-1.0 / 5040.0 + s / 362_880.0))));
    if turned < 0.0 { rise } else { -rise }
}

/// `exp(x)`, `x` no more than nought.
#[inline]
fn exponential(x: f32) -> f32 {
    let x = x.max(-80.0);
    let whole = (x / LN_2 - 0.5) as i32;
    let left = x - whole as f32 * LN_2;
    let s = left;
    let part = 1.0 + s * (1.0 + s * (0.5 + s * (1.0 / 6.0 + s * (1.0 / 24.0 + s * (1.0 / 120.0 + s / 720.0)))));
    part * f32::from_bits(((whole + 127) << 23) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sine_and_the_exponential_are_theirs() {
        for i in 0..4_000 {
            let turns = i as f32 / 97.0;
            assert!((sine(turns) - (turns * TAU).sin()).abs() < 2e-4, "{turns}");
            let x = -(i as f32) / 60.0;
            assert!((exponential(x) - x.exp()).abs() <= x.exp() * 1e-5 + 1e-30, "{x}");
        }
    }

    #[test]
    fn only_what_is_wanted_is_shaded() {
        let foil =
            Uniforms { size: [40.0, 58.0], band: 1.6, groove: 3.0, bevel: 1.5, line: 1.0, ..Uniforms::default() };
        let mut wanted = vec![0u8; 40 * 58];
        (wanted[0], wanted[41]) = (1, 255);
        let same = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let out = shade(&foil, &same, Place { at: (0, 0), width: 40 }, &wanted);
        let shaded: Vec<usize> = out.chunks(4).enumerate().filter(|(_, p)| p[3] > 0).map(|(i, _)| i).collect();
        assert_eq!(shaded, [0, 41]);
        assert!(shade(&foil, &same, Place { at: (0, 0), width: 0 }, &[]).is_empty());
    }
}
