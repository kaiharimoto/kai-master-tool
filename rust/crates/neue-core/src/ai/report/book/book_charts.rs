//! `core/ai/report/book/BookCharts.kt`: the book's charts, ink on the grid: the data are the marks, and every value is written
//! in words where it is read.
//!
//! Parity lane: `guide-drawings`.

use super::book_grid::{LINE, Type};
use super::guide_book::Chart;
use super::guide_facts;
use super::ink::{Area, Shape as Outline};
use super::pen::{INK, PAPER, Pen, count, whole as int};
use crate::ai::double_to_long;
use crate::kotlin;
use crate::layout::{double_to_int, float, max, narrow};

/// `BookCharts.MAX_BARS`.
pub(crate) const MAX_BARS: usize = 12;
/// `BookCharts.MAX_SERIES`.
pub(crate) const MAX_SERIES: usize = 4;
/// `BookCharts.MAX_POINTS`.
pub(crate) const MAX_POINTS: usize = 12;

/// `BookCharts.Shape`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// `COLUMNS`.
    Columns,
    /// `ROWS`.
    Rows,
    /// `LINE`.
    Line,
}

/// `BookCharts.Series`: a value a category, 0 to 1, none where it has none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Series {
    /// Its name.
    pub name: String,
    /// Its values.
    pub values: Vec<Option<f64>>,
    /// Drawn hollow.
    pub outlined: bool,
    /// Each value's low end.
    pub low: Vec<Option<f64>>,
    /// Each value's high end.
    pub high: Vec<Option<f64>>,
}

/// `BookCharts.Model`: what a chart draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// How.
    pub shape: Shape,
    /// Its title.
    pub title: String,
    /// What stands along it.
    pub categories: Vec<String>,
    /// Its series.
    pub series: Vec<Series>,
    /// Its proof's word.
    pub proof: String,
    /// The category marked.
    pub marked: Option<usize>,
    /// With this word.
    pub mark_word: String,
    /// For a line, each category's place.
    pub xs: Vec<f64>,
    /// What the categories are.
    pub x_name: String,
}

impl Model {
    fn new(shape: Shape, title: String, categories: Vec<String>, series: Vec<Series>, proof: &str) -> Self {
        Self {
            shape,
            title,
            categories,
            series,
            proof: proof.to_string(),
            marked: None,
            mark_word: String::new(),
            xs: Vec::new(),
            x_name: String::new(),
        }
    }
}

fn series(name: &str, range: &[i32], outlined: bool, value: impl Fn(i32) -> f64) -> Series {
    let values = range.iter().map(|n| Some(value(*n))).collect();
    Series { name: name.to_string(), values, outlined, ..Series::default() }
}

/// `share(unit)`: a percentage's 62 is 0.62; a share stays.
fn share(unit: &str, v: f64) -> f64 {
    if kotlin::trim(unit) == "%" { v / 100.0 } else { v }
}

fn or(title: &str, otherwise: String) -> String {
    if kotlin::is_blank(title) { otherwise } else { title.to_string() }
}

/// `model(b, deck, count, name, most)`: none when there is nothing to draw.
#[must_use]
pub fn model(b: &Chart, deck: i32, held: i32, name: &str, most: i32) -> Option<Model> {
    let lower = if kotlin::is_blank(name) { "the cards" } else { name };
    let known = deck > 0 && held > 0;
    let words = |range: &[i32]| range.iter().map(ToString::to_string).collect::<Vec<_>>();
    let at_least = |of: i32, hand: i32| guide_facts::at_least(1, of, deck, hand).p();
    match b.kind.as_str() {
        "copies" if known => {
            // Never more copies than a deck may run, never more columns than the grid has.
            let top = deck.min(most);
            let from = b.from.unwrap_or_else(|| (held - 2).max(1)).clamp(0, top);
            let to = b.to.unwrap_or(from + 5).clamp(from, top.min(from + 5));
            let range: Vec<i32> = (from..=to).collect();
            let title = or(&b.title, format!("At least one {lower}, by copies run (%)"));
            let two = vec![
                series("Five cards, going first", &range, false, |n| at_least(n, 5)),
                series("Six cards, going second", &range, true, |n| at_least(n, 6)),
            ];
            let mut m = Model::new(Shape::Columns, title, words(&range), two, "Computed");
            m.marked = range.iter().position(|n| *n == held);
            m.mark_word = "Now".to_string();
            m.x_name = "Copies".to_string();
            Some(m)
        }
        "distribution" if known => {
            let range: Vec<i32> = (0..=held.min(5)).collect();
            let title = or(&b.title, format!("How many {lower} a hand holds (%)"));
            let exactly = |k: i32, hand: i32| guide_facts::exactly(k, held, deck, hand).p();
            let two = vec![
                series("Five cards", &range, false, |k| exactly(k, 5)),
                series("Six cards", &range, true, |k| exactly(k, 6)),
            ];
            let mut m = Model::new(Shape::Columns, title, words(&range), two, "Computed");
            m.x_name = "In the hand".to_string();
            Some(m)
        }
        "hand" if known => {
            let from = b.from.unwrap_or(5).clamp(1, deck);
            let to = b.to.unwrap_or(from + 5).clamp(from, deck.min(from + 5));
            let range: Vec<i32> = (from..=to).collect();
            let title = or(&b.title, format!("At least one {lower}, by cards seen (%)"));
            let one = vec![series("At least one", &range, false, |n| at_least(held, n))];
            let mut m = Model::new(Shape::Columns, title, words(&range), one, "Computed");
            m.x_name = "Cards seen".to_string();
            Some(m)
        }
        "bars" if !b.bars.is_empty() => {
            let of = |v: Option<f64>| v.map(|v| share(&b.unit, v));
            let one = Series {
                values: b.bars.iter().map(|x| of(Some(x.value))).collect(),
                low: b.bars.iter().map(|x| of(x.low)).collect(),
                high: b.bars.iter().map(|x| of(x.high)).collect(),
                ..Series::default()
            };
            let labels = b.bars.iter().map(|x| x.label.clone()).collect();
            Some(Model::new(Shape::Rows, b.title.clone(), labels, vec![one], &b.source))
        }
        "line" => line_model(b),
        _ => None,
    }
}

fn line_model(b: &Chart) -> Option<Model> {
    let drawn: Vec<_> = b.series.iter().filter(|s| !s.points.is_empty()).take(MAX_SERIES).collect();
    if drawn.is_empty() {
        return None;
    }
    let mut xs: Vec<f64> = Vec::new();
    for x in drawn.iter().flat_map(|s| s.points.iter().filter_map(|p| p.first())) {
        if !xs.iter().any(|held| held.to_bits() == x.to_bits()) {
            xs.push(*x);
        }
    }
    xs.sort_by(f64::total_cmp);
    let each = drawn.iter().enumerate().map(|(i, s)| {
        // Of a place given twice, the last.
        let at = |x: f64| {
            let point = s.points.iter().rev().find(|p| p.len() > 1 && p[0].to_bits() == x.to_bits());
            point.map(|p| share(&b.unit, p[1]))
        };
        let values = xs.iter().map(|x| at(*x)).collect();
        Series { name: s.name.clone(), values, outlined: i % 2 == 1, ..Series::default() }
    });
    let labels = xs.iter().map(|x| place(*x)).collect();
    let mut m = Model::new(Shape::Line, b.title.clone(), labels, each.collect(), &b.source);
    m.xs = xs;
    m.x_name.clone_from(&b.x);
    Some(m)
}

/// `BookCharts.whole(p)`: a share as the whole percentage it is, without its sign.
#[must_use]
pub fn whole(p: f64) -> String {
    double_to_int((p * 100.0).round_ties_even()).to_string()
}

fn place(x: f64) -> String {
    #[allow(clippy::float_cmp)] // Kotlin's own comparison.
    let same = x == x.floor();
    if same { double_to_long(x).to_string() } else { kotlin::double_to_string(x) }
}

/// `draw(pen, m, top, width)`: the height it took.
pub fn draw(pen: &mut Pen, m: &Model, top: f32, width: f32) -> f32 {
    let two = pen.grid.col(2);
    let mut y = top;
    if !kotlin::is_blank(&m.title) {
        y += pen.label(&m.title, two, y, width - two);
    }
    y = match m.shape {
        Shape::Columns => columns(pen, m, y),
        Shape::Rows => rows(pen, m, y, width),
        Shape::Line => line(pen, m, y, width),
    };
    if !kotlin::is_blank(&m.proof) {
        pen.right(&m.proof, width, y, pen.grid.scale.label);
        y += LINE;
    }
    y - top
}

/// `capAbove(pen, type, above)`: the capital's top for words standing just above a place, on the grid of eights.
fn cap_above(pen: &Pen, kind: Type, above: f32) -> f32 {
    ((above - 3.0 - pen.face(kind).cap_height(kind.size)) / 8.0).floor() * 8.0
}

fn text(pen: &mut Pen, words: &str, x: f32, cap_top: f32, kind: Type) {
    let base = cap_top + pen.face(kind).cap_height(kind.size);
    let tracking = pen.tracking(kind);
    pen.ink.text(kind.weight, kind.size, (x, base), words, INK, tracking);
}

/// `(v.coerceIn(0.0, 1.0) * length).toFloat()`.
fn along(v: f64, length: f32) -> f32 {
    #[allow(clippy::manual_clamp)] // `coerceIn`, a branch each side.
    let v = if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    };
    narrow(v * f64::from(length))
}

fn bar(pen: &mut Pen, x: f32, top: f32, w: f32, h: f32, outlined: bool) {
    // One too low to have a hollow is its outline alone, and that is ink: a box less than nothing high is refused by a browser.
    if outlined && h > 1.5 {
        pen.ink.stroke_rect(Area::new(x + 0.75, top + 0.75, w - 1.5, h - 1.5), INK, 1.5, None);
    } else {
        pen.ink.fill_rect(x, top, w, h, INK);
    }
}

/// Columns: a category a grid column, each series a bar, the value over it, the category under it.
#[allow(clippy::many_single_char_names)] // Kotlin's own short names.
fn columns(pen: &mut Pen, m: &Model, from: f32) -> f32 {
    let g = pen.grid;
    let label = g.scale.label;
    let n = int(m.categories.len()).min(g.columns);
    let start = if n >= g.columns { 1 } else { 2 };
    let h = float(g.field_lines) * LINE;
    let base = from + LINE + h;
    let k = int(m.series.len());
    let bw = if k <= 1 { g.column / 2.0 } else { (g.column - 4.0 * float(k - 1)) / float(k) };
    pen.group("figure", |pen| {
        for (i, category) in (0..n).zip(&m.categories) {
            let cx = g.col(start + i);
            let at = usize::try_from(i).unwrap_or(0);
            for (s, series) in m.series.iter().enumerate() {
                let Some(v) = series.values.get(at).copied().flatten() else { continue };
                let bx = cx + count(s) * (bw + 4.0);
                let bh = along(v, h);
                if bh >= 0.5 {
                    bar(pen, bx, base - bh, bw, bh, series.outlined);
                }
                let cap = cap_above(pen, label, base - bh);
                text(pen, &whole(v), bx, cap, label);
            }
            text(pen, category, cx, base + 8.0, label);
            if m.marked == Some(at) && !kotlin::is_blank(&m.mark_word) {
                text(pen, &m.mark_word, cx, base + 24.0, label);
            }
        }
    });
    let mut y = base + LINE + if m.marked.is_some() { LINE } else { 0.0 };
    if !kotlin::is_blank(&m.x_name) {
        pen.group("figure", |pen| text(pen, &m.x_name, g.col(start), y + 8.0, label));
        y += LINE;
    }
    legend(pen, m, y)
}

/// The series named under a chart with more than one, each beside a mark drawn as its bars are.
fn legend(pen: &mut Pen, m: &Model, from: f32) -> f32 {
    if m.series.len() < 2 {
        return from;
    }
    let label = pen.grid.scale.label;
    let x = pen.grid.col(2);
    let cap = pen.face(label).cap_height(label.size);
    pen.group("figure", |pen| {
        for (i, s) in m.series.iter().enumerate() {
            let top = from + 8.0 + 16.0 * count(i);
            bar(pen, x, top, cap, cap, s.outlined);
            text(pen, &s.name, x + cap + 6.0, top, label);
        }
    });
    let used = 8.0 + 16.0 * count(m.series.len() - 1) + 12.0;
    from + (used / LINE).ceil() * LINE
}

/// Rows: a bar a row, its label in words, its value right, a range under it and as a whisker through the bar's end.
#[allow(clippy::many_single_char_names)] // Kotlin's own short names.
fn rows(pen: &mut Pen, m: &Model, from: f32, width: f32) -> f32 {
    let g = pen.grid;
    let (body, label) = (g.scale.body, g.scale.label);
    let Some(s) = m.series.first() else { return from };
    let (bar_x, bar_w) = (g.col(4), g.span(2));
    let mut y = from;
    for (i, name) in m.categories.iter().take(MAX_BARS).enumerate() {
        let mut h = max(pen.set(name, g.col(2), y, g.span(2), body), LINE);
        if let Some(v) = s.values.get(i).copied().flatten() {
            let mid = y + 12.0;
            let range = s.low.get(i).copied().flatten().zip(s.high.get(i).copied().flatten());
            pen.group("figure", |pen| {
                let bw = along(v, bar_w);
                if bw >= 0.5 {
                    pen.ink.fill_rect(bar_x, mid - 5.0, bw, 10.0, INK);
                }
                if let Some((low, high)) = range {
                    let (x1, x2) = (bar_x + along(low, bar_w), bar_x + along(high, bar_w));
                    pen.ink.line((x1, mid), (x2, mid), INK, 1.0);
                    pen.ink.line((x1, mid - 5.0), (x1, mid + 5.0), INK, 1.0);
                    pen.ink.line((x2, mid - 5.0), (x2, mid + 5.0), INK, 1.0);
                }
            });
            pen.right(&format!("{}%", whole(v)), width, y, body);
            if let Some((low, high)) = range {
                pen.right(&format!("{}\u{2013}{}%", whole(low), whole(high)), width, y + LINE, label);
                h = max(h, 2.0 * LINE);
            }
        }
        y += h;
    }
    y
}

/// A line: each series' dots at its values, joined; each x under its place; each series named with its first and last value.
#[allow(clippy::many_single_char_names)] // Kotlin's own short names.
fn line(pen: &mut Pen, m: &Model, from: f32, width: f32) -> f32 {
    let g = pen.grid;
    let label = g.scale.label;
    let (left, right) = (g.col(2) + 4.0, width - 4.0);
    let h = float(g.field_lines) * LINE;
    let base = from + LINE + h;
    let xs = &m.xs[..m.xs.len().min(MAX_POINTS)];
    let (lo, hi) = (xs.first().copied().unwrap_or(0.0), xs.last().copied().unwrap_or(1.0));
    #[allow(clippy::float_cmp)] // Kotlin's own comparison.
    let one = hi == lo;
    let px = |x: f64| {
        if one { f32::midpoint(left, right) } else { left + narrow((x - lo) / (hi - lo) * f64::from(right - left)) }
    };
    pen.group("figure", |pen| {
        for s in &m.series {
            let points: Vec<(f32, f32)> =
                xs.iter().zip(&s.values).filter_map(|(x, v)| v.map(|v| (px(*x), base - along(v, h)))).collect();
            if points.len() > 1 {
                pen.ink.stroke(Outline::open(&points), INK, 1.5, s.outlined.then_some(4.0), false);
            }
            for (x, y) in points {
                let dot = Outline::circle(x, y, 3.0);
                if s.outlined {
                    pen.ink.fill(dot.clone(), PAPER);
                    pen.ink.stroke(dot, INK, 1.2, None, false);
                } else {
                    pen.ink.fill(dot, INK);
                }
            }
        }
        // One that would run into the last is left out.
        let mut free = -1.0;
        for (x, name) in xs.iter().zip(&m.categories) {
            let at = px(*x) - 3.0;
            let w = pen.face(label).width(name, label.size, 0.0);
            if at >= free && at + w <= width {
                text(pen, name, at, base + 8.0, label);
                free = at + w + 8.0;
            }
        }
    });
    let mut y = base + LINE;
    if !kotlin::is_blank(&m.x_name) {
        pen.group("figure", |pen| text(pen, &m.x_name, g.col(2), y + 8.0, label));
        y += LINE;
    }
    for s in &m.series {
        let said: Vec<(usize, f64)> = s.values.iter().enumerate().filter_map(|(i, v)| v.map(|v| (i, v))).collect();
        let (Some((first, a)), Some((last, b))) = (said.first(), said.last()) else { continue };
        let name = or(&s.name, "The values".to_string());
        let end = if last == first { ".".to_string() } else { format!(", {}% at {}.", whole(*b), m.categories[*last]) };
        let words = format!("{name}: {}% at {}{end}", whole(*a), m.categories[*first]);
        y += pen.set(&words, g.col(2), y, width - g.col(2), g.scale.body);
    }
    y
}
