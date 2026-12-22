//! The symbols of `core/ai/report/book/BookGlossary.kt`: each term's small mark, lines and fills of ink in a square.
//!
//! Parity lane: `guide-ink`.

use super::ink::{Area, Ink, Seg, Shape};
use super::pen::{CARD, INK, PAPER};
use crate::layout::max;

/// `lw(s)`: a line's width in a square of side `s`.
fn lw(s: f32) -> f32 {
    max(1.0, s / 11.0)
}

/// `drawPhase(ink, letter, x, top, s, theirs)`: a boxed letter, outlined on your turn and solid on theirs, in strokes.
pub fn draw_phase(ink: &mut Ink, letter: char, x: f32, top: f32, s: f32, theirs: bool) {
    let l = lw(s);
    if theirs {
        ink.fill_rect(x, top, s, s, INK);
    } else {
        ink.stroke_rect(Area::new(x + l / 2.0, top + l / 2.0, s - l, s - l), INK, l, None);
    }
    let gray = if theirs { PAPER } else { INK };
    let width = l * 1.3;
    let (x0, x1) = (x + s * 0.3, x + s * 0.7);
    let (y0, y1, ym) = (top + s * 0.26, top + s * 0.74, top + s / 2.0);
    let shape = match letter {
        'M' => Shape::open(&[(x0, y1), (x0, y0), (x + s / 2.0, ym), (x1, y0), (x1, y1)]),
        'B' => {
            let (low, high) = (x1 - s * 0.08, x1 - s * 0.12);
            let (far, near) = (x1 + s * 0.06, x1 + s * 0.02);
            Shape {
                segs: vec![
                    Seg::Move(x0, y0),
                    Seg::To(x0, y1),
                    Seg::To(low, y1),
                    Seg::Curve([far, y1, far, ym, low, ym]),
                    Seg::To(x0, ym),
                    Seg::Move(x0, y0),
                    Seg::To(high, y0),
                    Seg::Curve([near, y0, near, ym, high, ym]),
                ],
            }
        }
        _ => {
            let mut e = Shape::open(&[(x1, y0), (x0, y0), (x0, y1), (x1, y1)]);
            e.segs.extend([Seg::Move(x0, ym), Seg::To(x1 - s * 0.06, ym)]);
            e
        }
    };
    ink.stroke(shape, gray, width, None, false);
}

fn triangle(x: f32, top: f32, s: f32) -> Shape {
    Shape::polygon(&[(x + s / 2.0, top + s * 0.1), (x + s * 0.92, top + s * 0.88), (x + s * 0.08, top + s * 0.88)])
}

/// A term's symbol in a square of side `s`, by the term's id.
#[allow(clippy::many_single_char_names)] // Kotlin's own short names.
pub fn draw(ink: &mut Ink, id: &str, x: f32, top: f32, s: f32) {
    let l = lw(s);
    match id {
        "main-phase" => draw_phase(ink, 'M', x, top, s, false),
        "battle-phase" => draw_phase(ink, 'B', x, top, s, false),
        "end-phase" => draw_phase(ink, 'E', x, top, s, false),
        "hand" => {
            let (w, h) = (s * 0.46, s * 0.66);
            for k in [-1.0_f32, 0.0, 1.0] {
                let at = (x + s / 2.0 - w / 2.0 + k * s * 0.2, top + s * 0.22 - k.abs() * -s * 0.06);
                small(ink, at, w, h, s);
            }
        }
        "deck" => {
            let (w, h) = (s * 0.56, s * 0.78);
            small(ink, (x + s * 0.3, top + s * 0.04), w, h, s);
            small(ink, (x + s * 0.14, top + s * 0.18), w, h, s);
        }
        "graveyard" => {
            let (w, h) = (s * 0.6, s * 0.86);
            let (left, up) = (x + (s - w) / 2.0, top + (s - h) / 2.0);
            small(ink, (left, up), w, h, s);
            let middle = left + w / 2.0;
            ink.line((middle, up + h * 0.2), (middle, up + h * 0.8), INK, l * 1.3);
            ink.line((left + w * 0.22, up + h * 0.4), (left + w * 0.78, up + h * 0.4), INK, l * 1.3);
        }
        "normal-summon" => ink.stroke(triangle(x, top, s), INK, l * 1.3, None, false),
        "special-summon" => ink.fill(triangle(x, top, s), INK),
        "set" => {
            let w = s / CARD;
            let card = Area::new(x + (s - w) / 2.0, top, w, s);
            ink.back(card);
            ink.stroke_rect(card, INK, l * 0.6, None);
        }
        "search" => {
            // An arrow down into a tray.
            let middle = x + s / 2.0;
            ink.line((middle, top + s * 0.06), (middle, top + s * 0.5), INK, l * 1.3);
            let head = [(middle, top + s * 0.66), (x + s * 0.3, top + s * 0.42), (x + s * 0.7, top + s * 0.42)];
            ink.fill(Shape::polygon(&head), INK);
            let (left, right) = (x + s * 0.1, x + s * 0.9);
            let (rim, floor) = (top + s * 0.62, top + s * 0.9);
            let tray = Shape::open(&[(left, rim), (left, floor), (right, floor), (right, rim)]);
            ink.stroke(tray, INK, l * 1.3, None, false);
        }
        "activate" => {
            let (middle, across) = (x + s / 2.0, top + s / 2.0);
            let points =
                [(middle, top + s * 0.06), (x + s * 0.94, across), (middle, top + s * 0.94), (x + s * 0.06, across)];
            ink.fill(Shape::polygon(&points), INK);
        }
        "negate" => {
            let r = s / 2.0 - l;
            let (cx, cy) = (x + s / 2.0, top + s / 2.0);
            ink.stroke(Shape::circle(cx, cy, r), INK, l * 1.3, None, false);
            ink.line((cx - r * 0.7, cy + r * 0.7), (cx + r * 0.7, cy - r * 0.7), INK, l * 1.3);
        }
        "starter" => {
            ink.stroke(Shape::circle(x + s / 2.0, top + s / 2.0, s / 2.0 - l), INK, l * 1.2, None, false);
            let play = [(x + s * 0.4, top + s * 0.3), (x + s * 0.72, top + s / 2.0), (x + s * 0.4, top + s * 0.7)];
            ink.fill(Shape::polygon(&play), INK);
        }
        "extender" => {
            let t = s * 0.2;
            ink.fill_rect(x + (s - t) / 2.0, top + s * 0.1, t, s * 0.8, INK);
            ink.fill_rect(x + s * 0.1, top + (s - t) / 2.0, s * 0.8, t, INK);
        }
        "hand-trap" => {
            let bolt = [(0.62, 0.0), (0.18, 0.56), (0.46, 0.56), (0.36, 1.0), (0.82, 0.42), (0.54, 0.42)];
            ink.fill(Shape::polygon(&bolt.map(|(a, b)| (x + s * a, top + s * b))), INK);
        }
        "brick" => {
            // Three courses, the joints staggered.
            let h = s * 0.8 / 3.0;
            let y0 = top + s * 0.1;
            ink.stroke_rect(Area::new(x + s * 0.05, y0, s * 0.9, 3.0 * h), INK, l, None);
            for k in [1.0, 2.0] {
                ink.line((x + s * 0.05, y0 + k * h), (x + s * 0.95, y0 + k * h), INK, l);
            }
            for (row, f) in [(0.0, 0.5), (1.0, 0.28), (1.0, 0.72), (2.0, 0.5)] {
                ink.line((x + s * f, y0 + row * h), (x + s * f, y0 + (row + 1.0) * h), INK, l);
            }
        }
        _ => {}
    }
}

/// `small(x, top, w, h, s)`: a small card, upright, outlined on paper.
fn small(ink: &mut Ink, at: (f32, f32), w: f32, h: f32, s: f32) {
    ink.fill_rect(at.0, at.1, w, h, PAPER);
    ink.stroke_rect(Area::new(at.0, at.1, w, h), INK, lw(s), None);
}
