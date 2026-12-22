//! `core/ai/report/book/BookVisuals.kt`: the designer's composers: a visual is laid out from the deck when it is drawn, once a
//! composition, a phone's and a desk's. It paints boxes in a palette role and words in ink, every role named in type.
//!
//! Parity lane: `guide-drawings`.

use super::book_grid::Type;
use super::ink::{Area, Weight};
use super::lookups::{Cannons, Split};
use super::pen::{INK, Pen, count};
use crate::layout::{float, max, min};

/// `BookVisuals.CANNONS`.
pub const CANNONS: &str = "cannons.panels";
/// `BookVisuals.KNOWN`: the composers this build has.
pub(crate) const KNOWN: &[&str] = &[CANNONS];

/// `Palette.XYZ`.
pub const XYZ: &str = "xyz";
/// `Palette.FUSION`.
pub const FUSION: &str = "fusion";
/// `Palette.THEIRS`.
pub const THEIRS: &str = "theirs";
/// `Palette.ROLES`, each with its colour on white and on black.
pub const PALETTE: &[(&str, i32, i32)] =
    &[(XYZ, 0x26_2626, 0x61_6161), (FUSION, 0x9b_78d6, 0xa9_8bdb), (THEIRS, 0xa3_5e2b, 0xc8_834f)];

fn role(name: &str) -> Option<&'static (&'static str, i32, i32)> {
    PALETTE.iter().find(|(r, ..)| *r == name)
}

/// `Palette.light(role)`.
#[must_use]
pub fn light(name: &str) -> i32 {
    role(name).map_or(0, |(_, light, _)| *light)
}

/// `Palette.dark(role)`.
#[must_use]
pub fn dark(name: &str) -> i32 {
    role(name).map_or(0xff_ffff, |(.., dark)| *dark)
}

/// `Palette.hex(rgb)`.
#[must_use]
pub fn hex(rgb: i32) -> String {
    format!("#{:06x}", rgb & 0xff_ffff)
}

/// `phone(width)`: whether a composition this wide is the phone's.
#[must_use]
pub fn phone(width: f32) -> bool {
    width < 600.0
}

/// `targets(c, chosen)`: the writer's, or every Level or Rank this Extra Deck pays at some total.
#[must_use]
pub fn targets(c: &Cannons, chosen: &[i32]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for t in chosen.iter().filter(|t| (1..=13).contains(*t)) {
        if !out.contains(t) {
            out.push(*t);
        }
    }
    if out.is_empty() { (1..=13).filter(|t| !paid(c, *t).is_empty()).collect() } else { out }
}

/// `paid(c, t)`: the splits of a target this Extra Deck pays, the smallest total first.
#[must_use]
pub fn paid(c: &Cannons, t: i32) -> Vec<Split> {
    c.splits(t).into_iter().filter(|s| s.paid).collect()
}

const GAP: f32 = 4.0;

/// `cannons(c, chosen, width)`: one part, which a page may break after.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// The rule, the key and the table of totals.
    Head,
    /// A row of panels, each a target's.
    Panels(Vec<i32>),
    /// What else this Extra Deck pays.
    Foot,
}

/// The Cannons visual, ready to be drawn a part at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct CannonsVisual {
    cannons: Cannons,
    targets: Vec<i32>,
    width: f32,
    /// Its parts, in their order.
    pub parts: Vec<Part>,
}

/// One line of words: centred on its place, or from it.
#[derive(Clone, Copy)]
struct Line {
    kind: Type,
    weight: Weight,
    centre: bool,
}

fn word(pen: &mut Pen, text: &str, x: f32, line_top: f32, how: Line) {
    let Line { kind, weight, centre } = how;
    let tracking = pen.tracking(kind);
    let at = if centre { x - pen.faces.by_weight(weight).width(text, kind.size, tracking) / 2.0 } else { x };
    let base = pen.baseline(line_top, kind.size, weight);
    pen.ink.text(weight, kind.size, (at, base), text, INK, tracking);
}

impl CannonsVisual {
    /// `BookVisuals.cannons(c, chosen, width)`; no parts when nothing is paid.
    #[must_use]
    pub fn new(cannons: Cannons, chosen: &[i32], width: f32) -> Self {
        let targets = targets(&cannons, chosen);
        let mut parts = Vec::new();
        if !targets.is_empty() {
            let across = if phone(width) { 1 } else { 3 };
            parts.push(Part::Head);
            parts.extend(targets.chunks(across).map(|row| Part::Panels(row.to_vec())));
            parts.push(Part::Foot);
        }
        Self { cannons, targets, width, parts }
    }

    /// A part drawn inside the visual's group: the height it took.
    pub fn draw_part(&self, pen: &mut Pen, part: &Part) -> f32 {
        pen.group("visual", |pen| match part {
            Part::Head => self.head(pen),
            Part::Panels(row) => self.panels(pen, row),
            Part::Foot => self.foot(pen),
        })
    }

    fn panels(&self, pen: &mut Pen, row: &[i32]) -> f32 {
        let g = pen.grid;
        // One square size for every target, so a total is as long at one Level as at another.
        let longest = self.targets.iter().flat_map(|t| paid(&self.cannons, *t)).map(|s| s.n).max().unwrap_or(1);
        let wide = if phone(self.width) { self.width } else { 2.0 * g.column + g.gutter };
        let unit = min(24.0, (wide - 2.0 * GAP) / float(longest));
        let each = row.iter().enumerate().map(|(i, t)| self.panel(pen, *t, count(i) * (wide + g.gutter), wide, unit));
        each.reduce(max).unwrap_or(0.0)
    }

    fn head(&self, pen: &mut Pen) -> f32 {
        let (g, width) = (pen.grid, self.width);
        let (label, body) = (g.scale.label, g.scale.body);
        let said = |centre: bool| Line { kind: label, weight: label.weight, centre };
        let rule = concat!(
            "N is every card in both hands and on both fields as Cannons resolves; T is the Level or Rank of their monster. ",
            "Each total from T to 2T \u{2212} 1 has one split: two Xyz of Rank N \u{2212} T and a Fusion of Level 2T \u{2212} N, together N; one ",
            "Xyz and the Fusion come back for their monster, T. Drawn: the splits this Extra Deck pays."
        );
        let mut y = pen.label(rule, 0.0, 0.0, width) + 8.0;
        // The key: every role painted, named beside its colour.
        let mut x = 0.0;
        for (role, name) in [(XYZ, "Xyz Monster"), (FUSION, "Fusion Monster"), (THEIRS, "their monster")] {
            let medium = &pen.faces.medium;
            let need = 20.0 + medium.width(name, label.size, 0.0) + 24.0;
            let cap = medium.cap_height(label.size);
            if x > 0.0 && x + need > width {
                x = 0.0;
                y += 24.0;
            }
            pen.ink.paint(Area::new(x, y + cap - 12.0, 12.0, 12.0), role);
            word(pen, name, x + 20.0, y, said(false));
            x += need;
        }
        y += 24.0 + 16.0;
        // The table of totals by Level or Rank: a row is what a player memorises.
        y += pen.label("Their Level or Rank, by the total of cards", 0.0, y, width);
        let totals: Vec<i32> = self.targets.iter().flat_map(|t| paid(&self.cannons, *t)).map(|s| s.n).collect();
        let (Some(lo), Some(hi)) = (totals.iter().min(), totals.iter().max()) else {
            return y + pen.label("This Extra Deck pays none of them at any total.", 0.0, y, width);
        };
        let phone = phone(width);
        let left = if phone { 40.0 } else { g.column + g.gutter };
        let cell = (width - left) / float(hi - lo + 1);
        let size = if phone { 14.0 } else { 16.0 };
        for n in *lo..=*hi {
            word(pen, &n.to_string(), left + float(n - lo) * cell + size / 2.0, y, said(true));
        }
        y += 24.0;
        for t in &self.targets {
            word(pen, &t.to_string(), 0.0, y, Line { kind: body, weight: Weight::Medium, centre: false });
            let splits = paid(&self.cannons, *t);
            if splits.is_empty() {
                word(pen, "No total pays it.", left, y, said(false));
            }
            for s in splits {
                let x = left + float(s.n - lo) * cell;
                let half = (size - 2.0) / 2.0;
                pen.ink.paint(Area::new(x, y + 4.0, half, size), XYZ);
                pen.ink.paint(Area::new(x + half + 2.0, y + 4.0, half, size), FUSION);
                word(pen, &format!("{}\u{b7}{}", s.rank, s.level), x + size / 2.0, y + 24.0, said(true));
            }
            y += 48.0;
        }
        let key = "A mark at each total this Extra Deck pays; under it, its pieces: the Xyz's Rank \u{b7} the Fusion's Level.";
        y + pen.label(key, 0.0, y, width)
    }

    /// One target's panel: each total it pays, in numbers and as rods of a square a card, their monster's under them.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    fn panel(&self, pen: &mut Pen, t: i32, x0: f32, w: f32, unit: f32) -> f32 {
        let g = pen.grid;
        let body = g.scale.body;
        pen.set(&format!("Level or Rank {t}"), x0, 0.0, w, g.scale.big);
        let mut y = 40.0;
        let splits = paid(&self.cannons, t);
        if splits.is_empty() {
            let none = format!("No total pays a Level or Rank {t} with this Extra Deck.");
            return y + pen.label(&none, x0, y, w);
        }
        let tall = if phone(self.width) { 14.0 } else { 12.0 };
        let cell = unit - 2.0;
        // A rod of `k` squares, and where the next begins.
        let rod = |pen: &mut Pen, x: f32, y: f32, k: i32, role: &str| {
            for i in 0..k {
                pen.ink.paint(Area::new(x + float(i) * unit, y, cell, tall), role);
            }
        };
        for s in splits {
            word(pen, &s.n.to_string(), x0, y, Line { kind: body, weight: Weight::Medium, centre: false });
            let sum = format!("{} + {} + {}", s.rank, s.rank, s.level);
            word(pen, &sum, x0 + 32.0, y, Line { kind: body, weight: body.weight, centre: false });
            y += 24.0;
            let mut x = x0;
            for (k, role) in [(s.rank, XYZ), (s.rank, XYZ), (s.level, FUSION)] {
                rod(pen, x, y, k, role);
                x += float(k) * unit + if k > 0 { GAP } else { 0.0 };
            }
            let gap = if s.rank > 0 { GAP } else { 0.0 };
            let after = x0 + float(s.rank) * unit + gap;
            rod(pen, after, y + tall + 3.0, s.rank, THEIRS);
            rod(pen, after + float(s.rank) * unit + gap, y + tall + 3.0, s.level, THEIRS);
            y += 48.0;
        }
        // A line of paper before the next panel's title.
        y + 16.0
    }

    fn foot(&self, pen: &mut Pen) -> f32 {
        let mut y = 0.0;
        let rest: Vec<String> = (1..=13)
            .filter(|t| !self.targets.contains(t))
            .map(|t| (t, paid(&self.cannons, t)))
            .filter(|(_, splits)| !splits.is_empty())
            .map(|(t, splits)| {
                let totals: Vec<String> = splits.iter().map(|s| s.n.to_string()).collect();
                format!("{t} at {}", totals.join(", "))
            })
            .collect();
        if !rest.is_empty() {
            let also = format!("Any Level or Rank reads the same way. This Extra Deck also pays: {}.", rest.join("; "));
            y += pen.label(&also, 0.0, y, self.width);
        }
        let held = |by: &[(i32, Vec<(String, i32)>)]| {
            let mut all: Vec<i32> = by.iter().map(|(k, _)| *k).collect();
            all.sort_unstable();
            and(&all)
        };
        let (ranks, levels) = (held(&self.cannons.ranks), held(&self.cannons.levels));
        let words = format!("This Extra Deck: two Xyz at each of Ranks {ranks}; a Fusion at each of Levels {levels}.");
        y + pen.label(&words, 0.0, y, self.width)
    }
}

/// `and(xs)`: "2, 3 and 4".
fn and(xs: &[i32]) -> String {
    match xs {
        [] => "none".to_string(),
        [only] => only.to_string(),
        [others @ .., last] => {
            let others: Vec<String> = others.iter().map(ToString::to_string).collect();
            format!("{} and {last}", others.join(", "))
        }
    }
}
