//! `core/duel/text/PositionGlyphs.kt`: the position glyphs: three line drawings on a 24-unit grid, whose geometry every
//! painter draws, the words beside them and the keys that choose them.
//!
//! Parity lane: `duel-vocabulary`.

use crate::board::board_card::CardPosition;

/// `GRID`: the grid a glyph is drawn on.
pub const GRID: f32 = 24.0;
/// `STROKE`: its stroke, in grid units.
pub const STROKE: f32 = 1.5;
/// `SIZES`: the sizes the window draws them at.
pub const SIZES: [f32; 4] = [16.0, 20.0, 24.0, 30.0];

/// `PositionGlyphs.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A rectangle's outline, stroked.
    Outline,
    /// A filled rectangle: the card's back.
    Fill,
    /// A line from a point by a size.
    Rule,
}

/// `PositionGlyphs.Part`: one mark of a glyph, in grid units.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Part {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

const fn part(kind: Kind, x: f32, y: f32, w: f32, h: f32) -> Part {
    Part { kind, x, y, w, h }
}

const ATTACK: &[Part] = &[
    part(Kind::Outline, 6.75, 2.75, 10.5, 18.5),
    part(Kind::Outline, 9.0, 5.0, 6.0, 6.0),
    part(Kind::Rule, 9.0, 15.5, 6.0, 0.0),
];
const DEFENSE: &[Part] = &[
    part(Kind::Outline, 2.75, 6.75, 18.5, 10.5),
    part(Kind::Outline, 5.0, 9.0, 6.0, 6.0),
    part(Kind::Rule, 15.5, 9.0, 0.0, 6.0),
];
const SET: &[Part] = &[part(Kind::Outline, 2.75, 6.75, 18.5, 10.5), part(Kind::Fill, 5.0, 9.0, 14.0, 6.0)];
const DOWN_ATTACK: &[Part] = &[part(Kind::Outline, 6.75, 2.75, 10.5, 18.5), part(Kind::Fill, 9.0, 5.0, 6.0, 13.0)];

/// `of(pos)`: a position's marks.
#[must_use]
pub fn of(pos: CardPosition) -> &'static [Part] {
    match pos {
        CardPosition::FaceUpAtk => ATTACK,
        CardPosition::FaceUpDef => DEFENSE,
        CardPosition::FaceDownDef => SET,
        CardPosition::FaceDownAtk => DOWN_ATTACK,
    }
}

/// `word(pos)`: the word that stands beside its glyph.
#[must_use]
pub fn word(pos: CardPosition) -> &'static str {
    match pos {
        CardPosition::FaceUpAtk => "Attack",
        CardPosition::FaceUpDef => "Defense",
        CardPosition::FaceDownDef => "Set",
        CardPosition::FaceDownAtk => "Face-down",
    }
}

/// `key(pos)`: the key that chooses it in the Shortcut window.
#[must_use]
pub fn key(pos: CardPosition) -> &'static str {
    match pos {
        CardPosition::FaceUpAtk => "A",
        CardPosition::FaceUpDef => "D",
        CardPosition::FaceDownDef | CardPosition::FaceDownAtk => "E",
    }
}

/// `PositionGlyphs.Px`: a filled rectangle of ink, in pixels, its right and bottom edges outside it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Px {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

impl Px {
    /// `w`.
    #[must_use]
    pub fn w(&self) -> f32 {
        self.r - self.l
    }

    /// `h`.
    #[must_use]
    pub fn h(&self) -> f32 {
        self.b - self.t
    }
}

/// `stroke(px)`: the stroke at `px` pixels a glyph, whole pixels and never under one.
#[must_use]
pub fn stroke(px: f32) -> f32 {
    (STROKE * px / GRID).round_ties_even().max(1.0)
}

/// `pixels(pos, px)`: the glyph at `px` pixels square, as filled rectangles on whole pixels: each outline its four
/// edges, each rule a bar, each fill itself.
#[must_use]
pub fn pixels(pos: CardPosition, px: f32) -> Vec<Px> {
    let u = px / GRID;
    let s = stroke(px);
    let r = f32::round_ties_even;
    let rect = |l: f32, t: f32, r: f32, b: f32| Px { l, t, r, b };
    let mut out = Vec::new();
    for p in of(pos) {
        match p.kind {
            Kind::Fill => out.push(rect(r(p.x * u), r(p.y * u), r((p.x + p.w) * u), r((p.y + p.h) * u))),
            Kind::Outline => {
                // The outer edge of the ink, on the pixel; the stroke inward from it.
                let left = r(p.x * u - s / 2.0);
                let top = r(p.y * u - s / 2.0);
                let right = left + r(p.w * u) + s;
                let bottom = top + r(p.h * u) + s;
                out.push(rect(left, top, right, top + s));
                out.push(rect(left, bottom - s, right, bottom));
                out.push(rect(left, top, left + s, bottom));
                out.push(rect(right - s, top, right, bottom));
            }
            Kind::Rule => {
                // A square-capped line: as long as it is drawn, and half the stroke more at each end.
                let x0 = r(p.x * u - s / 2.0);
                let y0 = r(p.y * u - s / 2.0);
                out.push(rect(x0, y0, x0 + r(p.w * u) + s, y0 + r(p.h * u) + s));
            }
        }
    }
    out
}
