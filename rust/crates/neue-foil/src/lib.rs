//! The holographic foil (`holo.sksl` in neue-pages, Kotlin's own) worked out on the processor. Skia runs a shader there by
//! interpreting it a few pixels at a time, some 400 nanoseconds a pixel, which is two or three milliseconds a card; this is the
//! same arithmetic compiled, eight pixels at a time. Every function is the shader's of the same name, in its words; where the
//! two part it is by a rounding, which neue-pages holds them to (`foil.rs`, `the_processor_s_foil_is_the_shader_s`).
//!
//! Nothing here knows Skia: it is handed the shader's uniforms, and where a picture's pixels lie on the card.

use std::f32::consts::{LN_2, TAU};
use std::ops::Range;

mod helpers;
pub use helpers::Helpers;

/// How many pixels are worked out together.
const LANES: usize = 8;
type Lane = [f32; LANES];
/// How many columns of a leaning card's row are looked over at once ([`Near::bare`]).
const STRETCH: usize = 16;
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

/// A picture's pixels, a row after another: where its corner is on what is drawn on, and how wide and high it is.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// The first pixel's place.
    pub at: (i32, i32),
    /// Pixels a row, and rows.
    pub size: (usize, usize),
}

/// `foil` over the pixels of `place`, each as red, green, blue and alpha, premultiplied. The ones it does not come near are
/// clear: inside the print and the artwork, and beyond the card. `back` takes a place on what is drawn on to one on the card,
/// by rows, perspective and all.
pub fn shade(foil: &Uniforms, back: &[f32; 9], place: Place) -> Vec<u8> {
    helpers::shade(Sheet::new(foil, back, place))
}

/// The same of as much of `place` as holds foil, and which part that is ([`trimmed`]); none where there is none.
pub fn shade_what_there_is(foil: &Uniforms, back: &[f32; 9], place: Place) -> Option<(Place, Vec<u8>)> {
    let whole = Sheet::new(foil, back, place);
    let part = trimmed(&whole)?;
    // Past its edge the foil goes on for as far as it did.
    Some((part, helpers::shade(Sheet { place: part, ..whole })))
}

/// The part of a sheet's place that holds all the foil there is in it, with a clear row or column on every side that was cut; none where there is
/// no foil at all. A card larger than the screen is mostly artwork, and a sheet of that is long to clear and to look through.
fn trimmed(Sheet { back, place, near, .. }: &Sheet) -> Option<Place> {
    let Place { at, size: (width, height) } = *place;
    // The places with no foil that all four corners of these columns and rows lie in: none has a hollow, so all of them does.
    let bare = |columns: &Range<usize>, rows: &Range<usize>| {
        let mut all = u16::MAX;
        for (column, row) in
            [(columns.start, rows.start), (columns.end, rows.start), (columns.start, rows.end), (columns.end, rows.end)]
        {
            let (x, y) = ((at.0 + column as i32) as f32, (at.1 + row as i32) as f32);
            let whole = back[6] * x + back[7] * y + back[8];
            if whole <= 0.0 {
                return false;
            }
            let on = [(back[0] * x + back[1] * y + back[2]) / whole, (back[3] * x + back[4] * y + back[5]) / whole];
            all &= near.bare(on);
        }
        all != 0
    };
    if width == 0 || height == 0 || bare(&(0..width), &(0..height)) {
        return None;
    }
    // How many of `long` there is nothing in from an end, a stretch at a time: all but one of them are cut.
    let from_an_end = |long: usize, holds: &dyn Fn(Range<usize>) -> bool| {
        let clear = (0..long / STRETCH).take_while(|n| holds(n * STRETCH..(n + 1) * STRETCH)).count();
        (clear * STRETCH).saturating_sub(1)
    };
    let top = from_an_end(height, &|rows| bare(&(0..width), &rows));
    let bottom =
        height - from_an_end(height - top, &|rows| bare(&(0..width), &(height - rows.end..height - rows.start)));
    let rows = top..bottom;
    let left = from_an_end(width, &|columns| bare(&columns, &rows));
    let right =
        width - from_an_end(width - left, &|columns| bare(&(width - columns.end..width - columns.start), &rows));
    Some(Place { at: (at.0 + left as i32, at.1 + top as i32), size: (right - left, bottom - top) })
}

/// A foil to be shaded, whole or some of its rows.
struct Sheet {
    foil: Uniforms,
    back: [f32; 9],
    place: Place,
    near: Near,
    /// Whether the card's rows are the screen's: then where the foil is in one is where it is in most of the others.
    upright: bool,
}

impl Sheet {
    fn new(foil: &Uniforms, back: &[f32; 9], place: Place) -> Self {
        let upright = [1, 3, 6, 7].iter().all(|i| back[*i] == 0.0);
        Sheet { foil: *foil, back: *back, place, near: Near::of(foil, reach(back, place)), upright }
    }

    /// How many bytes `rows` take.
    fn bytes(&self, rows: &Range<usize>) -> usize {
        rows.len() * self.place.size.0 * 4
    }

    /// `rows` of it into `out`, which is theirs alone and clear.
    fn shade(&self, rows: &Range<usize>, out: &mut [u8]) {
        let Sheet { foil, back, place, near, upright } = self;
        let width = place.size.0;
        let mut batch = Batch::default();
        // The columns to look at, and for which rows they were found.
        let (mut spans, mut found) = (Vec::new(), None);
        for row in rows.clone() {
            let y = (place.at.1 + row as i32) as f32 + 0.5;
            let start = [back[1] * y + back[2], back[4] * y + back[5], back[7] * y + back[8]];
            let there = |column: usize| {
                let x = (place.at.0 + column as i32) as f32 + 0.5;
                let whole = back[6] * x + start[2];
                [(back[0] * x + start[0]) / whole, (back[3] * x + start[1]) / whole]
            };
            if *upright {
                let across = near.across(there(0)[1]);
                if found != Some(across) {
                    found = Some(across);
                    spans = runs(width, |column| near.holds(there(column)));
                }
            } else {
                // Whatever is behind the eye is not between its ends.
                let whole = |column: usize| back[6] * ((place.at.0 + column as i32) as f32 + 0.5) + start[2];
                let ahead = width > 0 && whole(0) > 0.0 && whole(width - 1) > 0.0;
                stretches(width, |from, to| ahead && near.bare(there(from)) & near.bare(there(to)) != 0, &mut spans);
            }
            for column in spans.iter().cloned().flatten() {
                let at = there(column);
                if !upright && !near.holds(at) {
                    continue;
                }
                let pixel = ((row - rows.start) * width + column) * 4;
                match foil.at(at) {
                    Pixel::Ink(alpha) => out[pixel + 3] = byte(alpha),
                    Pixel::Foil(point) => {
                        batch.add(pixel, at, foil, point);
                        if batch.count == LANES {
                            batch.shade(foil, out);
                        }
                    }
                }
            }
        }
        batch.shade(foil, out);
    }
}

/// The runs of `width` columns that `holds` says yes to.
fn runs(width: usize, holds: impl Fn(usize) -> bool) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for column in (0..width).filter(|column| holds(*column)) {
        match runs.last_mut() {
            Some(run) if run.end == column => run.end += 1,
            _ => runs.push(column..column + 1),
        }
    }
    runs
}

/// The stretches of `width` columns, one that joins the last one of them, but for those `bare` says have nothing from their first column
/// to the one after their last.
fn stretches(width: usize, bare: impl Fn(usize, usize) -> bool, into: &mut Vec<Range<usize>>) {
    into.clear();
    for from in (0..width).step_by(STRETCH) {
        let to = width.min(from + STRETCH);
        if bare(from, to.min(width - 1)) {
            continue;
        }
        match into.last_mut() {
            Some(run) if run.end == from => run.end = to,
            _ => into.push(from..to),
        }
    }
}

/// How far a pixel reaches across the card, either way: twice what an edge through it needs.
fn reach(back: &[f32; 9], place: Place) -> f32 {
    let on = |x: f32, y: f32| {
        let whole = back[6] * x + back[7] * y + back[8];
        [(back[0] * x + back[1] * y + back[2]) / whole, (back[3] * x + back[4] * y + back[5]) / whole]
    };
    let (left, top) = (place.at.0 as f32, place.at.1 as f32);
    let (right, bottom) = (left + place.size.0 as f32, top + place.size.1 as f32);
    let mut most = 0.0f32;
    for (x, y) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
        let here = on(x, y);
        for there in [on(x + 1.0, y + 1.0), on(x + 1.0, y - 1.0)] {
            most = most.max((there[0] - here[0]).abs()).max((there[1] - here[1]).abs());
        }
    }
    most
}

/// Where the foil is, and a pixel round it: rectangles one inside the other, left, top, right and bottom, foil between the
/// first two and the last two.
struct Near {
    card: [f32; 4],
    print: [f32; 4],
    frame: [f32; 4],
    art: [f32; 4],
}

const NOWHERE: [f32; 4] = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];

fn inside(at: [f32; 2], [left, top, right, bottom]: [f32; 4]) -> bool {
    at[0] > left && at[0] < right && at[1] > top && at[1] < bottom
}

impl Near {
    fn of(foil: &Uniforms, reach: f32) -> Near {
        let within = |[left, top, right, bottom]: [f32; 4], by: f32| [left + by, top + by, right - by, bottom - by];
        let card = [0.0, 0.0, foil.size[0], foil.size[1]];
        let near = Near { card: within(card, -reach), print: NOWHERE, frame: NOWHERE, art: NOWHERE };
        if foil.sheet {
            return near;
        }
        let near = Near { print: within(card, foil.band + foil.line + reach), ..near };
        if foil.art_bevel <= 0.0 {
            return near;
        }
        let frame = within(foil.art, -foil.line - reach);
        Near { frame, art: within(foil.art, foil.art_bevel + foil.line + reach), ..near }
    }

    /// Which of the rectangles a row at `y` goes through: two rows that go through the same ones hold the same columns.
    fn across(&self, y: f32) -> [bool; 4] {
        [self.card, self.print, self.frame, self.art].map(|[_, top, _, bottom]| y > top && y < bottom)
    }

    /// Which of the places with no foil a point is in, a bit each: beyond each of the card's edges, in the artwork, and in the print on each
    /// side of the frame. None has a hollow, so what lies between two points of one is in it too, and a row of the screen is a line on the
    /// card however it leans.
    fn bare(&self, at: [f32; 2]) -> u16 {
        let beyond =
            |[left, top, right, bottom]: [f32; 4]| [at[0] <= left, at[0] >= right, at[1] <= top, at[1] >= bottom];
        let print = inside(at, self.print);
        let sides = beyond(self.card).into_iter().chain(beyond(self.frame).map(|side| side && print));
        sides.chain([print && inside(at, self.art)]).fold(0, |bits, one| bits << 1 | u16::from(one))
    }

    fn holds(&self, at: [f32; 2]) -> bool {
        inside(at, self.card) && (!inside(at, self.print) || (inside(at, self.frame) && !inside(at, self.art)))
    }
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
            let points = self.dimmed.iter().zip(&self.rim).zip(&self.over);
            for (light, ((dimmed, rim), over)) in channel.iter_mut().zip(points) {
                let lit = *light * dimmed;
                let lit = lit + (rim - lit) * over;
                // `finish`: a soft shoulder instead of a clip.
                let lit = lit / (1.0 + 0.3 * lit);
                *light = (lit * 1.15).min(1.0) * 255.0 + 0.5;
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
        x[i] = ((w - 400.0) / 300.0).clamp(0.0, 1.0);
        let (a, b) = (((w - 380.0) / 40.0).clamp(0.0, 1.0), ((w - 680.0) / 80.0).clamp(0.0, 1.0));
        edge[i] = much * (a * a * (3.0 - 2.0 * a)) * (1.0 - b * b * (3.0 - 2.0 * b));
    }
    for (k, channel) in out.iter_mut().enumerate() {
        for i in 0..LANES {
            let (a, b) = (C1[k] * (x[i] - X1[k]), C2[k] * (x[i] - X2[k]));
            let one = (1.0 - a * a - Y1[k]).clamp(0.0, 1.0);
            let two = (1.0 - b * b - Y2[k]).clamp(0.0, 1.0);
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

    /// The foil worked out a pixel at a time, none of them left out.
    fn each(foil: &Uniforms, back: &[f32; 9], place: Place) -> Vec<u8> {
        let mut out = vec![0; place.size.0 * place.size.1 * 4];
        let mut batch = Batch::default();
        for pixel in 0..place.size.0 * place.size.1 {
            let across = (place.at.0 + (pixel % place.size.0) as i32) as f32 + 0.5;
            let down = (place.at.1 + (pixel / place.size.0) as i32) as f32 + 0.5;
            let start = [back[1] * down + back[2], back[4] * down + back[5], back[7] * down + back[8]];
            let whole = back[6] * across + start[2];
            let at = [(back[0] * across + start[0]) / whole, (back[3] * across + start[1]) / whole];
            if !inside(at, Near::of(foil, reach(back, place)).card) {
                continue;
            }
            match foil.at(at) {
                Pixel::Ink(alpha) => out[pixel * 4 + 3] = byte(alpha),
                Pixel::Foil(point) => batch.add(pixel * 4, at, foil, point),
            }
            batch.shade(foil, &mut out);
        }
        out
    }

    /// `place` shaded as it is cut to what holds foil, and laid where that is; a side that was cut is clear.
    fn cut(foil: &Uniforms, back: &[f32; 9], place: Place) -> (Vec<u8>, usize) {
        let mut out = vec![0; place.size.0 * place.size.1 * 4];
        let Some((part, own)) = shade_what_there_is(foil, back, place) else { return (out, 0) };
        let (left, top) = ((part.at.0 - place.at.0) as usize, (part.at.1 - place.at.1) as usize);
        let row = part.size.0 * 4;
        for (n, line) in own.chunks_exact(row).enumerate() {
            let from = ((top + n) * place.size.0 + left) * 4;
            out[from..from + row].copy_from_slice(line);
            let ends =
                [(left > 0).then_some(&line[..4]), (left + part.size.0 < place.size.0).then_some(&line[row - 4..])];
            assert!(ends.into_iter().flatten().flatten().all(|byte| *byte == 0));
        }
        let clear = |line: &[u8]| line.iter().all(|byte| *byte == 0);
        assert!(top == 0 || clear(&own[..row]));
        assert!(top + part.size.1 == place.size.1 || clear(&own[own.len() - row..]));
        (out, part.size.0 * part.size.1)
    }

    /// Cards leaning every way, at every size from a small mark to one that fills the screen.
    #[test]
    fn what_is_passed_over_on_a_leaning_card_has_no_foil() {
        let (mut state, mut none, mut less) = (7u32, 0, 0);
        let mut of = |from: f32, to: f32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            from + (to - from) * ((state >> 8) as f32 / 16_777_216.0)
        };
        for n in 0..400 {
            let w = of(20.0, 300.0);
            let h = w * 1.45;
            let (left, top) = (w * of(0.03, 0.2), h * of(0.1, 0.3));
            let foil = Uniforms {
                size: [w, h],
                feel: [of(-1.0, 1.0), of(-1.0, 1.0)],
                band: (w * 0.04).max(1.0),
                groove: 3.0,
                bevel: (w * 0.006).max(1.5),
                line: 1.0,
                art: [left, top, w - left, h * of(0.5, 0.9)],
                art_bevel: if n % 5 == 0 { 0.0 } else { (w * 0.02).max(1.0) },
                link: n % 3 == 0,
                corner: w * 0.08,
                edge: w * 0.1,
                sheet: n % 11 == 0,
            };
            // One in four so near the eye that a row of it may go behind.
            let near = if n % 4 == 0 { 4.0 } else { 0.5 };
            let (turn, eye) = (of(-0.4, 0.4), near / (w * 2.2));
            let (sin, cos) = turn.sin_cos();
            let off = [of(-4.0, 4.0), of(-4.0, 4.0)];
            let back = [cos, sin, off[0], -sin, cos, off[1], of(-eye, eye), of(-eye, eye), 1.0];
            let place =
                Place { at: (of(-60.0, 5.0) as i32, of(-60.0, 5.0) as i32), size: (w as usize + 60, h as usize + 60) };
            let one = each(&foil, &back, place);
            assert_eq!(shade(&foil, &back, place), one, "{foil:?} {back:?} {place:?}");
            // As much of it as a window of any size shows of a card larger than that, too.
            let part = Place {
                at: (of(0.0, w * 0.6) as i32, of(0.0, h * 0.6) as i32),
                size: (1 + of(0.0, w * 0.7) as usize, 1 + of(0.0, h * 0.7) as usize),
            };
            for (place, one) in [(place, one), (part, each(&foil, &back, part))] {
                let (out, looked) = cut(&foil, &back, place);
                assert_eq!(out, one, "{foil:?} {back:?} {place:?}");
                none += usize::from(looked == 0);
                less += usize::from(looked > 0 && looked < place.size.0 * place.size.1);
            }
        }
        assert!(none > 10 && less > 50, "{none} with no foil, {less} cut");
    }

    /// Every kind of foil, upright and leaning, at three densities: to the byte, whoever shades it and however many.
    #[test]
    fn many_shade_what_one_does() {
        let alone = Helpers::new(0);
        let many = [1, 2, 3, 7].map(Helpers::new);
        let mut foils = 0;
        for density in [1.0f32, 1.5, 2.0] {
            let [w, h] = [97.0 * density, 141.0 * density];
            let border = Uniforms {
                size: [w, h],
                feel: [0.3, -0.6],
                band: w * 0.04,
                groove: 2.0 * density,
                bevel: 1.5 * density,
                line: 1.0,
                ..Uniforms::default()
            };
            let art = [w * 0.1, h * 0.2, w * 0.9, h * 0.7];
            let framed = Uniforms { art, art_bevel: 2.0 * density, ..border };
            let link = Uniforms { link: true, corner: w * 0.08, edge: w * 0.1, ..framed };
            let sheet = Uniforms { sheet: true, ..border };
            for foil in [border, framed, link, sheet] {
                for back in [
                    [1.0, 0.0, 0.25, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    [0.98, 0.17, -3.0, -0.17, 0.98, 4.0, 0.0004, -0.0002, 1.0],
                    // Each that leans it alone.
                    [1.0, 0.0, 0.25, 0.0, 1.0, 0.0, 0.0, -0.0006, 1.0],
                    [0.98, 0.17, -3.0, -0.17, 0.98, 4.0, 0.0, 0.0, 1.0],
                    [1.0, 0.0, 0.25, 0.0, 1.0, 0.0, 0.0006, 0.0, 1.0],
                ] {
                    let whole = Place { at: (-3, -2), size: (w as usize + 7, h as usize + 5) };
                    // The one row and the few that an edge leaves, too.
                    for place in
                        [whole, Place { at: (3, 2), size: (whole.size.0, 1) }, Place { at: (3, 2), size: (5, 3) }]
                    {
                        let one = alone.shade(&foil, &back, place);
                        // Every pixel looked at, whatever its row, and every stretch of one.
                        let every = Sheet { upright: false, ..Sheet::new(&foil, &back, place) };
                        let mut looked = vec![0; one.len()];
                        every.shade(&(0..place.size.1), &mut looked);
                        assert_eq!(looked, one);
                        assert_eq!(each(&foil, &back, place), one);
                        assert!(many.iter().all(|many| many.shade(&foil, &back, place) == one));
                        assert_eq!(shade(&foil, &back, place), one);
                        foils += usize::from(one.iter().any(|byte| *byte != 0));
                    }
                }
            }
        }
        assert_eq!(foils, 180, "foil on each of them");
    }

    /// `cargo test --release -p neue-foil -- --ignored --nocapture`: from how large a foil it is worth asking the others.
    #[test]
    #[ignore = "a measurement"]
    fn how_long_a_foil_takes() {
        let (alone, two, three) = (Helpers::new(0), Helpers::new(1), Helpers::new(2));
        let same = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        for width in [40u16, 60, 80, 100, 140, 200, 300] {
            let [w, h] = [f32::from(width), (f32::from(width) * 1.45).round()];
            let art = [w * 0.1, h * 0.2, w * 0.9, h * 0.7];
            let card = Uniforms {
                size: [w, h],
                band: w * 0.04,
                groove: 2.0,
                bevel: 1.5,
                line: 1.0,
                art,
                ..Uniforms::default()
            };
            let card = Uniforms { art_bevel: w * 0.02, ..card };
            let place = Place { at: (0, 0), size: (w as usize, h as usize) };
            let lean = [0.99, 0.02, -2.0, -0.02, 0.99, 3.0, 0.0002, -0.0002, 1.0];
            let mut times: Vec<u128> = (0..400)
                .map(|_| {
                    let began = std::time::Instant::now();
                    std::hint::black_box(alone.shade(&card, &lean, place));
                    began.elapsed().as_micros()
                })
                .collect();
            times.sort_unstable();
            println!("{width} by {h}, leaning, alone: {} µs", times[200]);
            let took = |helpers: &Helpers| {
                let mut times: Vec<u128> = (0..400)
                    .map(|_| {
                        // As between two cards of a page, whose pictures are drawn meanwhile.
                        std::thread::sleep(std::time::Duration::from_micros(100));
                        let began = std::time::Instant::now();
                        std::hint::black_box(helpers.shade(&card, &same, place));
                        began.elapsed().as_micros()
                    })
                    .collect();
                times.sort_unstable();
                (times[200], times[380])
            };
            println!("{width} by {h}: alone {:?} µs, two {:?}, three {:?}", took(&alone), took(&two), took(&three));
        }
    }

    #[test]
    fn the_foil_is_the_border_and_the_frame_and_a_sheet_is_all_of_it() {
        let border =
            Uniforms { size: [40.0, 58.0], band: 1.6, groove: 3.0, bevel: 1.5, line: 1.0, ..Uniforms::default() };
        let framed = Uniforms { art: [8.0, 12.0, 32.0, 40.0], art_bevel: 2.0, ..border };
        let same = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let place = Place { at: (-2, 0), size: (44, 58) };
        let alphas = |foil: &Uniforms| {
            let out = shade(foil, &same, place);
            move |x: usize, y: usize| out[((y * 44) + x + 2) * 4 + 3]
        };
        let (bare, frame, sheet) = (alphas(&border), alphas(&framed), alphas(&Uniforms { sheet: true, ..border }));
        assert_eq!((bare(0, 0), bare(39, 57), bare(20, 30), bare(9, 20)), (255, 255, 0, 0));
        assert_eq!((frame(0, 0), frame(9, 20), frame(20, 30)), (255, 255, 0));
        assert_eq!((sheet(0, 0), sheet(20, 30)), (255, 255));
        // Beyond the card there is none.
        assert_eq!(shade(&border, &same, place)[3], 0);
        assert!(shade(&border, &same, Place { at: (0, 0), size: (0, 0) }).is_empty());
    }
}
