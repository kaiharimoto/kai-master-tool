//! `core/ai/report/book/Ink.kt`: what a guide's pictures are drawn with: rectangles, lines, shapes, words and card art, in
//! points from the top left, 0 ink to 1 paper.
//!
//! Kotlin draws on an `Ink` that either paints at once or records. Here a picture is always recorded ([`Ink`], Kotlin's
//! `RecordingInk`) and each painter is handed the record ([`Drawing::paint`], [`Painter`]): what is painted is the same, for
//! recording changes nothing a painter would see (empty words are dropped by both, and a normalised text normalises to
//! itself).
//!
//! Parity lane: `guide-ink`.

use std::rc::Rc;

use crate::ai::text_of;
use crate::layout::float;
use crate::pdf::true_type::{TrueType, code_points};

/// `Weight`: the family at three weights, and the figures' role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    /// `REGULAR`.
    Regular,
    /// `MEDIUM`.
    Medium,
    /// `BOLD`.
    Bold,
    /// `MONO`: the figures, in the family's regular face.
    Mono,
}

impl Weight {
    /// Its name in Kotlin.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Regular => "REGULAR",
            Self::Medium => "MEDIUM",
            Self::Bold => "BOLD",
            Self::Mono => "MONO",
        }
    }
}

/// `Face`: a font, and the one that draws what it lacks.
#[derive(Debug, Clone)]
pub struct Face {
    /// Its weight.
    pub weight: Weight,
    /// The family's file.
    pub metrics: Rc<TrueType>,
    /// The fallback's.
    pub fallback: Option<Rc<TrueType>>,
}

/// The accents a letter may be written with apart, as a Mac's file names have it, each with its letters: the bare one and the whole.
/// Those of the languages written most, one accent to a letter: a letter with two, as in Vietnamese, and Romanian's comma below stay as they came.
const ACCENTS: [(char, &str); 13] = [
    ('\u{300}', "AÀEÈIÌNǸOÒUÙaàeèiìnǹoòuù"),
    ('\u{301}', "AÁCĆEÉGǴIÍLĹNŃOÓRŔSŚUÚYÝZŹaácćeégǵiílĺnńoórŕsśuúyýzź"),
    ('\u{302}', "AÂCĈEÊGĜHĤIÎJĴOÔSŜUÛWŴYŶaâcĉeêgĝhĥiîjĵoôsŝuûwŵyŷ"),
    ('\u{303}', "AÃIĨNÑOÕUŨaãiĩnñoõuũ"),
    ('\u{304}', "AĀEĒIĪOŌUŪYȲaāeēiīoōuūyȳ"),
    ('\u{306}', "AĂEĔGĞIĬOŎUŬaăeĕgğiĭoŏuŭ"),
    ('\u{307}', "AȦCĊEĖGĠIİOȮZŻaȧcċeėgġoȯzż"),
    ('\u{308}', "AÄEËIÏOÖUÜYŸaäeëiïoöuüyÿ"),
    ('\u{30a}', "AÅUŮaåuů"),
    ('\u{30b}', "OŐUŰoőuű"),
    ('\u{30c}', "AǍCČDĎEĚGǦHȞIǏKǨLĽNŇOǑRŘSŠTŤUǓZŽaǎcčdďeěgǧhȟiǐjǰkǩlľnňoǒrřsštťuǔzž"),
    ('\u{327}', "CÇEȨGĢKĶLĻNŅRŖSŞTŢcçeȩgģkķlļnņrŗsştţ"),
    ('\u{328}', "AĄEĘIĮOǪUŲaąeęiįoǫuų"),
];

/// `Face.normal(text)`: a character no face has, written as one they do. A letter and its accent written apart are one: neither these
/// faces nor a print set one over the other.
#[must_use]
pub fn normal(text: &str) -> String {
    let text = text.replace('\u{30fb}', "\u{b7}");
    if !text.contains(|c| matches!(c, '\u{300}'..='\u{36f}')) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let whole = |letter: char| {
            let (_, letters) = ACCENTS.iter().find(|(accent, _)| *accent == c)?;
            letters
                .chars()
                .step_by(2)
                .zip(letters.chars().skip(1).step_by(2))
                .find(|(bare, _)| *bare == letter)
                .map(|p| p.1)
        };
        if let Some(one) = out.chars().next_back().and_then(whole) {
            out.pop();
            out.push(one);
        } else {
            out.push(c);
        }
    }
    out
}

/// A run of one font: its words, and whether the fallback draws them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The words.
    pub text: String,
    /// Whether they are the fallback's.
    pub fallback: bool,
}

impl Face {
    /// `runs(text)`.
    #[must_use]
    pub fn runs(&self, text: &str) -> Vec<Run> {
        let text = normal(text);
        let Some(fallback) = &self.fallback else { return vec![Run { text, fallback: false }] };
        let mut out: Vec<Run> = Vec::new();
        for c in text.chars() {
            let cp = i32::try_from(u32::from(c)).unwrap_or(0);
            let other = self.metrics.glyph(cp) == 0 && fallback.glyph(cp) != 0;
            match out.last_mut() {
                Some(run) if run.fallback == other => run.text.push(c),
                _ => out.push(Run { text: c.to_string(), fallback: other }),
            }
        }
        out
    }

    /// The font a run is set in.
    #[must_use]
    pub fn font(&self, run: &Run) -> &TrueType {
        self.fallback.as_deref().filter(|_| run.fallback).unwrap_or(&self.metrics)
    }

    /// `width(text, size, tracking)`.
    #[must_use]
    pub fn width(&self, text: &str, size: f32, tracking: f32) -> f32 {
        let set = self.runs(text).iter().fold(0.0, |w, run| w + self.font(run).width(&run.text, size));
        set + if tracking == 0.0 { 0.0 } else { tracking * characters(text) }
    }

    /// `capHeight(size)`.
    #[must_use]
    pub fn cap_height(&self, size: f32) -> f32 {
        crate::pdf::pdf_document::cap_height(&self.metrics, size)
    }
}

/// How many characters a text has, as a float.
pub(crate) fn characters(text: &str) -> f32 {
    float(i32::try_from(code_points(text).count()).unwrap_or(i32::MAX))
}

/// `Shape.Seg`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    /// `Move(x, y)`.
    Move(f32, f32),
    /// `To(x, y)`.
    To(f32, f32),
    /// `Curve(…)`: two handles, then the end.
    Curve([f32; 6]),
    /// `Close`.
    Close,
}

/// `Shape`: moves, lines and curves.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape {
    /// `segs`.
    pub segs: Vec<Seg>,
}

impl Shape {
    /// An open line through some points.
    #[must_use]
    pub fn open(points: &[(f32, f32)]) -> Self {
        let mut s = Self::default();
        for (i, (x, y)) in points.iter().enumerate() {
            s.segs.push(if i == 0 { Seg::Move(*x, *y) } else { Seg::To(*x, *y) });
        }
        s
    }

    /// `polygon(points)`.
    #[must_use]
    pub fn polygon(points: &[(f32, f32)]) -> Self {
        let mut s = Self::open(points);
        s.segs.push(Seg::Close);
        s
    }

    /// `circle(cx, cy, r)`.
    #[must_use]
    pub fn circle(x: f32, y: f32, r: f32) -> Self {
        let k = 0.5523 * r;
        Self {
            segs: vec![
                Seg::Move(x + r, y),
                Seg::Curve([x + r, y + k, x + k, y + r, x, y + r]),
                Seg::Curve([x - k, y + r, x - r, y + k, x - r, y]),
                Seg::Curve([x - r, y - k, x - k, y - r, x, y - r]),
                Seg::Curve([x + k, y - r, x + r, y - k, x + r, y]),
                Seg::Close,
            ],
        }
    }

    /// `moved(dx, dy)`.
    #[must_use]
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    pub fn moved(&self, dx: f32, dy: f32) -> Self {
        let each = |g: &Seg| match *g {
            Seg::Move(x, y) => Seg::Move(x + dx, y + dy),
            Seg::To(x, y) => Seg::To(x + dx, y + dy),
            Seg::Curve([a, b, c, d, e, f]) => Seg::Curve([a + dx, b + dy, c + dx, d + dy, e + dx, f + dy]),
            Seg::Close => Seg::Close,
        };
        Self { segs: self.segs.iter().map(each).collect() }
    }
}

/// A box: its left, its top, its width and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// Left.
    pub x: f32,
    /// Top.
    pub top: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Area {
    /// A box.
    #[must_use]
    pub fn new(x: f32, top: f32, w: f32, h: f32) -> Self {
        Self { x, top, w, h }
    }

    fn moved(self, dx: f32, dy: f32) -> Self {
        Self { x: self.x + dx, top: self.top + dy, ..self }
    }
}

/// `Drawing.Text`: one line of words.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    /// Its face.
    pub weight: Weight,
    /// Its size.
    pub size: f32,
    /// Where it begins.
    pub x: f32,
    /// Its baseline.
    pub baseline: f32,
    /// The words.
    pub text: String,
    /// Their grey.
    pub gray: f32,
    /// The room after each character.
    pub tracking: f32,
}

/// `Drawing.Op`: one thing drawn.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)] // Each is Kotlin's of the same name, its fields the ones it says.
pub enum Op {
    /// `FillRect`.
    FillRect { area: Area, gray: f32 },
    /// `StrokeRect`.
    StrokeRect { area: Area, gray: f32, line: f32, dash: Option<f32> },
    /// `Line`.
    Line { from: (f32, f32), to: (f32, f32), gray: f32, width: f32, dash: Option<f32> },
    /// `Fill`.
    Fill { shape: Shape, gray: f32 },
    /// `Stroke`.
    Stroke { shape: Shape, gray: f32, width: f32, dash: Option<f32>, round: bool },
    /// `Text`.
    Text(Words),
    /// `Card`: a whole print.
    Card { name: String, area: Area },
    /// `Artwork`: a card's art alone.
    Artwork { name: String, area: Area },
    /// `Back`: the card back.
    Back(Area),
    /// `FillRgb`: a thumbnail's band.
    FillRgb { area: Area, rgb: i32 },
    /// `Paint`: a visual's palette role.
    Paint { area: Area, role: String },
    /// `Group`: what one thing of a kind drew.
    Group { kind: String, ops: Vec<Op> },
    /// `Clip`.
    Clip { area: Area, ops: Vec<Op> },
    /// `Faded`.
    Faded { alpha: f32, ops: Vec<Op> },
    /// `Tag`: a place a reader can touch.
    Tag { tag: String, area: Area },
}

impl Op {
    /// The ops inside it.
    fn inner(&self) -> &[Self] {
        match self {
            Self::Group { ops, .. } | Self::Clip { ops, .. } | Self::Faded { ops, .. } => ops,
            _ => &[],
        }
    }
}

/// `Drawing`: a picture laid out once.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// What it holds.
    pub ops: Vec<Op>,
}

/// What a painter does with each thing drawn (`Ink`, as a painter implements it).
pub trait Painter {
    /// One op with nothing inside it, already where it goes. A [`Op::Group`], [`Op::Clip`] or [`Op::Faded`] comes to
    /// [`Painter::open`] and [`Painter::close`] instead.
    fn paint(&mut self, op: Op);
    /// A group, a clip or a fade begins.
    fn open(&mut self, op: &Op, area: Option<Area>);
    /// The last one opened ends.
    fn close(&mut self, op: &Op);
}

fn moved(op: &Op, dx: f32, dy: f32) -> Op {
    let mut op = op.clone();
    match &mut op {
        Op::FillRect { area, .. }
        | Op::StrokeRect { area, .. }
        | Op::Card { area, .. }
        | Op::Artwork { area, .. }
        | Op::Back(area)
        | Op::FillRgb { area, .. }
        | Op::Paint { area, .. }
        | Op::Tag { area, .. } => *area = area.moved(dx, dy),
        Op::Line { from, to, .. } => {
            *from = (from.0 + dx, from.1 + dy);
            *to = (to.0 + dx, to.1 + dy);
        }
        Op::Fill { shape, .. } | Op::Stroke { shape, .. } => *shape = shape.moved(dx, dy),
        Op::Text(t) => {
            t.x += dx;
            t.baseline += dy;
        }
        Op::Group { .. } | Op::Clip { .. } | Op::Faded { .. } => {}
    }
    op
}

impl Drawing {
    /// `cards()`: every whole print, with where.
    #[must_use]
    pub fn cards(&self) -> Vec<(&str, Area)> {
        self.flat()
            .into_iter()
            .filter_map(|op| match op {
                Op::Card { name, area } => Some((name.as_str(), *area)),
                _ => None,
            })
            .collect()
    }

    /// `tags()`.
    #[must_use]
    pub fn tags(&self) -> Vec<(&str, Area)> {
        self.flat()
            .into_iter()
            .filter_map(|op| match op {
                Op::Tag { tag, area } => Some((tag.as_str(), *area)),
                _ => None,
            })
            .collect()
    }

    /// `flat()`: every op, those with others inside opened after themselves.
    #[must_use]
    pub fn flat(&self) -> Vec<&Op> {
        fn go<'a>(ops: &'a [Op], out: &mut Vec<&'a Op>) {
            for op in ops {
                out.push(op);
                go(op.inner(), out);
            }
        }
        let mut out = Vec::new();
        go(&self.ops, &mut out);
        out
    }

    /// `paint(ink, faces, dx, dy)`.
    pub fn paint(&self, painter: &mut dyn Painter, dx: f32, dy: f32) {
        fn go(ops: &[Op], painter: &mut dyn Painter, dx: f32, dy: f32) {
            for op in ops {
                match op {
                    Op::Group { ops, .. } | Op::Faded { ops, .. } => {
                        painter.open(op, None);
                        go(ops, painter, dx, dy);
                        painter.close(op);
                    }
                    Op::Clip { area, ops } => {
                        painter.open(op, Some(area.moved(dx, dy)));
                        go(ops, painter, dx, dy);
                        painter.close(op);
                    }
                    _ => painter.paint(moved(op, dx, dy)),
                }
            }
        }
        go(&self.ops, painter, dx, dy);
    }
}

/// `RecordingInk`: what a picture is drawn on.
#[derive(Debug, Clone, Default)]
pub struct Ink {
    ops: Vec<Op>,
}

impl Ink {
    /// `drawing(width, height)`.
    #[must_use]
    pub fn drawing(self, width: f32, height: f32) -> Drawing {
        Drawing { width, height, ops: self.ops }
    }

    /// Another drawing's marks put down here, moved: `drawing.paint(ink, …)` on a recording ink.
    pub fn replay(&mut self, d: &Drawing, dx: f32, dy: f32) {
        fn go(ops: &[Op], dx: f32, dy: f32) -> Vec<Op> {
            ops.iter()
                .map(|op| match op {
                    Op::Group { kind, ops } => Op::Group { kind: kind.clone(), ops: go(ops, dx, dy) },
                    Op::Faded { alpha, ops } => Op::Faded { alpha: *alpha, ops: go(ops, dx, dy) },
                    Op::Clip { area, ops } => Op::Clip { area: area.moved(dx, dy), ops: go(ops, dx, dy) },
                    other => moved(other, dx, dy),
                })
                .collect()
        }
        self.ops.extend(go(&d.ops, dx, dy));
    }

    /// `fillRect`.
    pub fn fill_rect(&mut self, x: f32, top: f32, w: f32, h: f32, gray: f32) {
        self.ops.push(Op::FillRect { area: Area::new(x, top, w, h), gray });
    }

    /// `strokeRect`.
    pub fn stroke_rect(&mut self, area: Area, gray: f32, line: f32, dash: Option<f32>) {
        self.ops.push(Op::StrokeRect { area, gray, line, dash });
    }

    /// `line`.
    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), gray: f32, width: f32) {
        self.ops.push(Op::Line { from, to, gray, width, dash: None });
    }

    /// `line` with a dash.
    pub fn dashed_line(&mut self, from: (f32, f32), to: (f32, f32), gray: f32, width: f32, dash: f32) {
        self.ops.push(Op::Line { from, to, gray, width, dash: Some(dash) });
    }

    /// `fill`.
    pub fn fill(&mut self, shape: Shape, gray: f32) {
        self.ops.push(Op::Fill { shape, gray });
    }

    /// `stroke`.
    pub fn stroke(&mut self, shape: Shape, gray: f32, width: f32, dash: Option<f32>, round: bool) {
        self.ops.push(Op::Stroke { shape, gray, width, dash, round });
    }

    /// `text`.
    pub fn text(&mut self, weight: Weight, size: f32, at: (f32, f32), text: &str, gray: f32, tracking: f32) {
        if !text.is_empty() {
            let (x, baseline) = at;
            self.ops.push(Op::Text(Words { weight, size, x, baseline, text: normal(text), gray, tracking }));
        }
    }

    /// `card`.
    pub fn card(&mut self, name: &str, area: Area) {
        self.ops.push(Op::Card { name: name.to_string(), area });
    }

    /// `artwork`.
    pub fn artwork(&mut self, name: &str, area: Area) {
        self.ops.push(Op::Artwork { name: name.to_string(), area });
    }

    /// `back`.
    pub fn back(&mut self, area: Area) {
        self.ops.push(Op::Back(area));
    }

    /// `fillRgb`.
    pub fn fill_rgb(&mut self, area: Area, rgb: i32) {
        self.ops.push(Op::FillRgb { area, rgb });
    }

    /// `paint`: a box in a palette role.
    pub fn paint(&mut self, area: Area, role: &str) {
        self.ops.push(Op::Paint { area, role: role.to_string() });
    }

    /// `tag`.
    pub fn tag(&mut self, tag: &str, area: Area) {
        self.ops.push(Op::Tag { tag: tag.to_string(), area });
    }

    fn inside(draw: impl FnOnce(&mut Self)) -> Vec<Op> {
        let mut inner = Self::default();
        draw(&mut inner);
        inner.ops
    }

    /// `group(kind) { … }`.
    pub fn group(&mut self, kind: &str, draw: impl FnOnce(&mut Self)) {
        let ops = Self::inside(draw);
        self.ops.push(Op::Group { kind: kind.to_string(), ops });
    }

    /// `clip(…) { … }`.
    pub fn clip(&mut self, area: Area, draw: impl FnOnce(&mut Self)) {
        let ops = Self::inside(draw);
        self.ops.push(Op::Clip { area, ops });
    }

    /// `faded(alpha) { … }`.
    pub fn faded(&mut self, alpha: f32, draw: impl FnOnce(&mut Self)) {
        let ops = Self::inside(draw);
        self.ops.push(Op::Faded { alpha, ops });
    }

    /// Takes what was drawn since, for a group a pen draws into.
    pub(crate) fn take(&mut self) -> Vec<Op> {
        std::mem::take(&mut self.ops)
    }

    /// Puts back what [`Ink::take`] took, then `op`.
    pub(crate) fn give(&mut self, held: Vec<Op>, op: Op) {
        self.ops = held;
        self.ops.push(op);
    }
}

/// How many units of `text` are worth measuring for a line of `width`: from so many on, all are wider, for a word never
/// grows narrower by more words after it. A word of a hundred thousand letters is never measured whole for every line it
/// makes, nor for every letter it loses. None where the whole of it fits.
pub(crate) fn room_for(text: &[u16], measure: &dyn Fn(&str) -> f32, width: f32) -> Option<usize> {
    let mut long = 64;
    while long < text.len() {
        if measure(&text_of(&text[..long])) > width {
            // Twice as many: the last letter alone may have been cut from the mark that makes it narrower.
            return Some((2 * long).min(text.len()));
        }
        long *= 2;
    }
    (measure(&text_of(text)) > width).then_some(text.len())
}

/// `text.dropLast(1)`, by the unit.
pub(crate) fn drop_last(units: &mut Vec<u16>) -> String {
    units.pop();
    text_of(units)
}
