//! `core/present/edit/Snap.kt`'s smart guides: a box being moved catches the edges and middles of the others.
//!
//! Parity lane: `present-shapes`.

use crate::layout::{max, min};
use crate::present::stage::webcam_layout::Box;

/// `Guide`: a line drawn while snapping, at an x when it is vertical or else at a y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guide {
    /// Down the canvas, or across it.
    pub vertical: bool,
    /// Where it stands.
    pub at: f32,
    /// Where it begins.
    pub from: f32,
    /// Where it ends.
    pub to: f32,
}

/// `Snapped`: how much further to go, and the guides that caught it.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapped {
    /// Further right.
    pub dx: f32,
    /// Further down.
    pub dy: f32,
    /// The guides.
    pub guides: Vec<Guide>,
}

fn across(b: &Box) -> [f32; 3] {
    [b.x, b.cx(), b.right()]
}

fn down(b: &Box) -> [f32; 3] {
    [b.y, b.cy(), b.bottom()]
}

/// The nearest line within reach, and how far to it; the first met of those as near.
fn nearest(moving: [f32; 3], targets: &[Box], lines: fn(&Box) -> [f32; 3], threshold: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for line in targets.iter().flat_map(lines) {
        for edge in moving {
            let d = line - edge;
            if d.abs() <= threshold && best.is_none_or(|(b, _)| d.abs() < b.abs()) {
                best = Some((d, line));
            }
        }
    }
    best
}

/// `Snap.move(moving, targets, threshold)`.
#[must_use]
pub fn moving(moving: &Box, targets: &[Box], threshold: f32) -> Snapped {
    let best_x = nearest(across(moving), targets, across, threshold);
    let best_y = nearest(down(moving), targets, down, threshold);
    let (dx, dy) = (best_x.map_or(0.0, |b| b.0), best_y.map_or(0.0, |b| b.0));
    let moved = Box { x: moving.x + dx, y: moving.y + dy, ..moving.clone() };
    // A guide runs from the first to the last of the boxes on its line.
    let guide = |vertical: bool, line: f32| {
        let along = |b: &Box| if vertical { down(b) } else { across(b) };
        let on = |b: &Box| if vertical { across(b) } else { down(b) };
        let ends = targets.iter().filter(|t| on(t).iter().any(|it| (it - line).abs() < 0.5)).chain([&moved]);
        let (from, to) =
            ends.map(|b| (along(b)[0], along(b)[2])).reduce(|a, b| (min(a.0, b.0), max(a.1, b.1))).unwrap_or_default();
        Guide { vertical, at: line, from, to }
    };
    let guides = [(true, best_x), (false, best_y)];
    Snapped { dx, dy, guides: guides.iter().filter_map(|(v, b)| b.map(|b| guide(*v, b.1))).collect() }
}
