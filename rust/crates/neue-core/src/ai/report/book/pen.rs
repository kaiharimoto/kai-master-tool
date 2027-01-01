//! `core/ai/report/book/Pen.kt`: words and cards set on an [`Ink`] on the guide's grid: words hang from a grid line by their
//! capital's height.
//!
//! Parity lane: `guide-ink`.

use std::rc::Rc;

use super::book_grid::{self, BookGrid, Type};
use super::book_marks::{self, BookMarks, MarkedLine, MarkedRun};
use super::ink::{Area, Drawing, Face, Ink, Op, Weight, drop_last, room_for};
use crate::ai::{text_of, units};
use crate::kotlin;
use crate::layout::art_frame::{self, ArtFrame};
use crate::layout::{coerce, float, max, min};
use crate::pdf::true_type::TrueType;

/// `Pen.CARD`: a card's height for its width.
pub const CARD: f32 = 1.4583;
/// `Pen.INK`.
pub const INK: f32 = 0.0;
/// `Pen.PAPER`.
pub const PAPER: f32 = 1.0;
/// `Pen.PLACEHOLDER`: the size a card with no picture writes its name at.
pub const PLACEHOLDER: f32 = 12.0;
const FADE_FROM: f32 = 0.40;
const FADE_TO: f32 = 0.75;

/// `BookType`: the book's one family, and the one that draws what it lacks.
#[derive(Debug, Clone)]
pub struct BookType {
    /// Regular.
    pub regular: Rc<TrueType>,
    /// Medium.
    pub medium: Rc<TrueType>,
    /// The bold slot.
    pub bold: Rc<TrueType>,
    /// Regular's fallback.
    pub fallback_regular: Option<Rc<TrueType>>,
    /// Medium's.
    pub fallback_medium: Option<Rc<TrueType>>,
}

/// `Faces`: each weight's face.
#[derive(Debug, Clone)]
pub struct Faces {
    /// Regular.
    pub regular: Face,
    /// Medium.
    pub medium: Face,
    /// The bold slot.
    pub bold: Face,
    /// The figures'.
    pub mono: Face,
}

impl Faces {
    /// `Faces.of(type)`.
    #[must_use]
    pub fn of(t: &BookType) -> Self {
        let face = |weight, metrics: &Rc<TrueType>, fallback: &Option<Rc<TrueType>>| Face {
            weight,
            metrics: Rc::clone(metrics),
            fallback: fallback.clone(),
        };
        Self {
            regular: face(Weight::Regular, &t.regular, &t.fallback_regular),
            medium: face(Weight::Medium, &t.medium, &t.fallback_medium),
            bold: face(Weight::Bold, &t.bold, &t.fallback_medium),
            mono: face(Weight::Mono, &t.regular, &t.fallback_regular),
        }
    }

    /// `byWeight[weight]`.
    #[must_use]
    pub fn by_weight(&self, weight: Weight) -> &Face {
        match weight {
            Weight::Regular => &self.regular,
            Weight::Medium => &self.medium,
            Weight::Bold => &self.bold,
            Weight::Mono => &self.mono,
        }
    }

    /// The face `**words**` take among words of `weight`.
    fn emphasis(&self, weight: Weight) -> &Face {
        if matches!(weight, Weight::Regular | Weight::Mono) { &self.medium } else { self.by_weight(weight) }
    }
}

/// How words are set, beside where: `Pen.set`'s last three parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// Their size and leading.
    pub kind: Type,
    /// Their face.
    pub weight: Weight,
    /// Their grey.
    pub gray: f32,
    /// The most lines.
    pub most: usize,
    /// Whether a word longer than its line is cut.
    pub cut: bool,
}

impl From<Type> for Setting {
    fn from(kind: Type) -> Self {
        Self { kind, weight: kind.weight, gray: INK, most: usize::MAX, cut: true }
    }
}

impl Setting {
    /// In another face.
    #[must_use]
    pub fn in_face(self, weight: Weight) -> Self {
        Self { weight, ..self }
    }

    /// No more than `most` lines.
    #[must_use]
    pub fn at_most(self, most: usize) -> Self {
        Self { most, ..self }
    }

    /// Its words whole, though one runs past its line: for the app's own words, which are known, and never for a writer's.
    #[must_use]
    pub fn uncut(self) -> Self {
        Self { cut: false, ..self }
    }
}

/// `Pen`.
#[derive(Clone)]
pub struct Pen<'a> {
    /// The faces.
    pub faces: &'a Faces,
    /// What it draws on.
    pub ink: Ink,
    /// The deck's own name.
    pub deck: &'a str,
    /// The grid.
    pub grid: BookGrid,
    /// Who the names in `[[…]]` are.
    pub marks: BookMarks<'a>,
}

impl<'a> Pen<'a> {
    /// `Pen(faces, ink, deck, grid)`, with no marks.
    #[must_use]
    pub fn new(faces: &'a Faces, deck: &'a str, grid: BookGrid) -> Self {
        Self { faces, ink: Ink::default(), deck, grid, marks: BookMarks::NONE }
    }

    /// `face(type)`.
    #[must_use]
    pub fn face(&self, kind: Type) -> &'a Face {
        self.faces.by_weight(kind.weight)
    }

    /// `baseline(lineTop, type, face)`.
    #[must_use]
    pub fn baseline(&self, line_top: f32, size: f32, weight: Weight) -> f32 {
        line_top + self.faces.by_weight(weight).cap_height(size)
    }

    /// `wrap(text, face, size, width, tracking)`.
    #[must_use]
    pub fn wrap(&self, text: &str, weight: Weight, size: f32, width: f32, tracking: f32) -> Vec<String> {
        let face = self.faces.by_weight(weight);
        wrap_with(&clean(text), &|t| face.width(t, size, tracking), width)
    }

    /// `tracking(type)`: a big line a hundredth of an em tighter.
    #[must_use]
    pub fn tracking(&self, kind: Type) -> f32 {
        if kind == self.grid.scale.big { kind.size * book_grid::BIG_TRACKING } else { 0.0 }
    }

    /// `set(text, x, lineTop, width, type, face, gray, max)`: the height it took.
    pub fn set(&mut self, text: &str, x: f32, line_top: f32, width: f32, how: impl Into<Setting>) -> f32 {
        let how = how.into();
        let lines = self.laid(text, width, how);
        let shown = lines.len().min(how.most);
        for (i, line) in lines[..shown].iter().enumerate() {
            let top = line_top + self.lead_of(how.kind) * count(i);
            self.line(line, x, top, how.kind, how.weight, how.gray);
        }
        self.height_of(whole(shown), how.kind)
    }

    /// `setHeight(text, width, type, face, max)`.
    #[must_use]
    pub fn set_height(&self, text: &str, width: f32, how: impl Into<Setting>) -> f32 {
        let how = how.into();
        self.height_of(whole(self.laid(text, width, how).len().min(how.most)), how.kind)
    }

    /// `lineCount(text, width, type, face)`.
    #[must_use]
    pub fn line_count(&self, text: &str, width: f32, how: impl Into<Setting>) -> i32 {
        let how = how.into();
        whole(self.laid(text, width, how).len())
    }

    /// `leadOf(type)`.
    #[must_use]
    pub fn lead_of(&self, kind: Type) -> f32 {
        if kind.weight == Weight::Medium && kind.size < 16.0 { kind.wrap_lead } else { kind.lead }
    }

    /// `heightOf(n, type)`.
    #[must_use]
    pub fn height_of(&self, n: i32, kind: Type) -> f32 {
        if n <= 0 {
            return 0.0;
        }
        let line = self.grid.line();
        float(self.grid.lines_of(self.lead_of(kind) * float(n - 1) + line)) * line
    }

    /// `layout(text, width, type, face)`.
    #[must_use]
    pub fn layout(&self, text: &str, width: f32, kind: Type, weight: Weight) -> Vec<MarkedLine> {
        self.laid(text, width, Setting::from(kind).in_face(weight))
    }

    fn laid(&self, text: &str, width: f32, Setting { kind, weight, cut, .. }: Setting) -> Vec<MarkedLine> {
        let faces = (self.faces.by_weight(weight), self.faces.emphasis(weight));
        text.split('\n')
            .filter(|p| !kotlin::is_blank(p))
            .flat_map(|p| book_marks::lines(p, &self.marks, faces, kind.size, (width, cut), self.tracking(kind)))
            .collect()
    }

    /// `line(l, x, lineTop, type, face, gray)`.
    pub fn line(&mut self, l: &MarkedLine, x: f32, line_top: f32, kind: Type, weight: Weight, gray: f32) {
        let base = self.baseline(line_top, kind.size, weight);
        let tracking = self.tracking(kind);
        for run in &l.runs {
            match run {
                MarkedRun::Words { x: at, text, medium, link } => {
                    let face = if *medium { self.faces.emphasis(weight) } else { self.faces.by_weight(weight) };
                    self.ink.text(face.weight, kind.size, (x + at, base), text, gray, tracking);
                    // A reference: a place a reader can touch that goes where it names.
                    if let Some(link) = link {
                        let area = Area::new(x + at, line_top, face.width(text, kind.size, tracking), self.grid.line());
                        self.ink.tag(&format!("link:{link}"), area);
                    }
                }
                MarkedRun::Mark { x: at, mark } => {
                    let cap = self.faces.by_weight(weight).cap_height(kind.size);
                    book_marks::draw(&mut self.ink, mark, x + at, base, cap);
                }
            }
        }
    }

    /// `right(text, right, lineTop, type)`: one line ending at `right`.
    pub fn right(&mut self, text: &str, right: f32, line_top: f32, how: impl Into<Setting>) {
        let how = how.into();
        let (text, tracking) = (clean(text), self.tracking(how.kind));
        let x = right - self.faces.by_weight(how.weight).width(&text, how.kind.size, tracking);
        let base = self.baseline(line_top, how.kind.size, how.weight);
        self.ink.text(how.weight, how.kind.size, (x, base), &text, how.gray, tracking);
    }

    /// `label(text, x, lineTop, width)`.
    pub fn label(&mut self, text: &str, x: f32, line_top: f32, width: f32) -> f32 {
        self.set(text, x, line_top, width, self.grid.scale.label)
    }

    /// `fit(text, face, size, width)`: cut to fit with an ellipsis.
    #[must_use]
    pub fn fit(&self, text: &str, weight: Weight, size: f32, width: f32) -> String {
        let face = self.faces.by_weight(weight);
        let mut held = units(text);
        let Some(room) = room_for(&held, &|t| face.width(t, size, 0.0), width) else { return text.to_string() };
        held.truncate(room);
        let mut t = text_of(&held);
        while !held.is_empty() && face.width(&format!("{t}\u{2026}"), size, 0.0) > width {
            t = drop_last(&mut held);
        }
        format!("{}\u{2026}", kotlin::trim_end(&t))
    }

    /// `printed(name, x, top, w, set)`: the printed card, faded into its back when it is set.
    pub fn printed(&mut self, name: &str, x: f32, top: f32, w: f32, set: bool) {
        let area = Area::new(x, top, w, w * CARD);
        self.ink.group("card", |ink| {
            ink.card(name, area);
            if set {
                set_fade(ink, area);
            }
        });
        self.ink.tag(&format!("card:{name}"), area);
    }

    /// `square(name, x, top, w)`: a card's square art alone.
    pub fn square(&mut self, name: &str, x: f32, top: f32, w: f32) {
        let area = Area::new(x, top, w, w);
        self.ink.group("card", |ink| ink.artwork(name, area));
        self.ink.tag(&format!("card:{name}"), area);
    }

    /// `short(name)`: a card's name short enough to sit under a small picture.
    #[must_use]
    pub fn short(&self, name: &str) -> String {
        let at = [" the ", " of "].iter().filter_map(|w| name.find(w)).filter(|i| *i > 0).min();
        let s = at.map_or(name, |i| &name[..i]);
        let words: Vec<&str> = s.split(' ').collect();
        let kept: Vec<&str> = words.iter().copied().filter(|w| !kotlin::equals_ignore_case(w, self.deck)).collect();
        if !kept.is_empty() && kept.len() < words.len() { kept.join(" ") } else { s.to_string() }
    }

    /// `record(width) { … }`: a picture drawn by itself, its height what drawing it returns.
    pub fn record(&self, width: f32, draw: impl FnOnce(&mut Self) -> f32) -> Drawing {
        let mut pen = Self { ink: Ink::default(), ..self.clone() };
        let height = draw(&mut pen);
        pen.ink.drawing(width, height)
    }

    /// `ink.group(kind) { … }`, drawn by the pen.
    pub fn group<T>(&mut self, kind: &str, draw: impl FnOnce(&mut Self) -> T) -> T {
        let held = self.ink.take();
        let out = draw(self);
        let ops = self.ink.take();
        self.ink.give(held, Op::Group { kind: kind.to_string(), ops });
        out
    }
}

pub(crate) fn whole(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

pub(crate) fn count(n: usize) -> f32 {
    float(whole(n))
}

/// `Pen.setFade(x, top, w, h)`: the card back faded in over a set card, in bands one point tall.
fn set_fade(ink: &mut Ink, card: Area) {
    let Area { x, top, w, h } = card;
    let (from, to) = (h * FADE_FROM, h * FADE_TO);
    let mut y = from;
    while y < to {
        let band = min(1.0, to - y);
        let a = fade((y + band / 2.0) / h);
        if a > 0.005 {
            ink.clip(Area::new(x, top + y, w, band), |ink| ink.faded(a, |ink| ink.back(card)));
        }
        y += band;
    }
    ink.clip(Area::new(x, top + to, w, h - to), |ink| ink.back(card));
}

/// `Pen.fade(t)`.
#[must_use]
pub fn fade(t: f32) -> f32 {
    let u = coerce((t - FADE_FROM) / (FADE_TO - FADE_FROM), 0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// `Pen.two(n)`.
#[must_use]
pub fn two(n: i32) -> String {
    format!("{:0>2}", n.to_string())
}

/// `Pen.clean(text)`: `[[Card]]` is the card's name, `**x**` is x.
pub(crate) fn clean(text: &str) -> String {
    text.replace("[[", "").replace("]]", "").replace("**", "")
}

/// `Pen.placeholder(name, measure, w, h)`: the lines a card with no picture writes, whole or not at all.
#[must_use]
pub fn placeholder(name: &str, measure: &dyn Fn(&str) -> f32, w: f32, h: f32) -> Vec<String> {
    let room = w - 6.0;
    if name.split(' ').any(|word| !word.is_empty() && measure(word) > room) {
        return Vec::new();
    }
    let lines = wrap_with(name, measure, room);
    if count(lines.len()) * 16.0 + 4.0 <= h { lines } else { Vec::new() }
}

/// A word longer than the line, cut into pieces that are not: the last goes on with what comes after it.
pub(super) fn cut(word: &str, measure: &dyn Fn(&str) -> f32, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = units(word);
    while let Some(room) = room_for(&rest, measure, width).filter(|_| rest.len() > 1) {
        let mut cut = room.min(rest.len() - 1);
        while cut > 1 && measure(&text_of(&rest[..cut])) > width {
            cut -= 1;
        }
        out.push(text_of(&rest[..cut]));
        rest.drain(..cut);
    }
    out.push(text_of(&rest));
    out
}

/// `Pen.wrapWith(text, measure, width)`: a word longer than the line is cut.
#[must_use]
pub fn wrap_with(text: &str, measure: &dyn Fn(&str) -> f32, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure(&trial) <= width {
                line = trial;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            out.extend(cut(word, measure, width));
            line = out.pop().unwrap_or_default();
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

/// `ArtWindow.of(ArtFrame.STANDARD)`, borrowed: the art's window, inside the bevel.
fn window() -> (f32, f32, f32, f32) {
    let ArtFrame { left, top, right, bottom, bevel, .. } = art_frame::STANDARD;
    let by = bevel * 813.0 / 1185.0;
    (left + bevel, top + by, right - bevel, bottom - by)
}

/// `Pen.coverArt(x, top, w, h)`: where a whole card is drawn so its art covers the box.
#[must_use]
pub fn cover_art(area: Area) -> Area {
    let Area { x, top, w, h } = area;
    let (left, up, right, bottom) = window();
    let (win_w, win_h) = (right - left, (bottom - up) * CARD);
    let card_w = max(w / win_w, h / win_h);
    let card_h = card_w * CARD;
    let at_x = x + w / 2.0 - (left + win_w / 2.0) * card_w;
    let at_y = top + h / 2.0 - (up + (bottom - up) / 2.0) * card_h;
    Area::new(at_x, at_y, card_w, card_h)
}
