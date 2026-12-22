//! `core/present/edit/Snap.kt`'s `Align`: boxes lined up on an edge, or spaced evenly.
//!
//! Parity lane: `present-shapes`.

use crate::layout::{compare, float, narrow};
use crate::present::size;
use crate::present::stage::webcam_layout::Box;

/// `LEFT`.
pub const LEFT: &str = "LEFT";
/// `CENTER`.
pub const CENTER: &str = "CENTER";
/// `RIGHT`.
pub const RIGHT: &str = "RIGHT";
/// `TOP`.
pub const TOP: &str = "TOP";
/// `MIDDLE`.
pub const MIDDLE: &str = "MIDDLE";
/// `BOTTOM`.
pub const BOTTOM: &str = "BOTTOM";

/// `align(boxes, edge, to)`: lined up on an edge of `to`, or of their own bounds.
#[must_use]
pub fn align(boxes: &[Box], edge: &str, to: Option<&Box>) -> Vec<Box> {
    let Some(to) = to.cloned().or_else(|| Box::around(boxes)) else { return Vec::new() };
    let lined = |b: &Box| {
        let mut b = b.clone();
        match edge {
            LEFT => b.x = to.x,
            CENTER => b.x = to.cx() - b.w / 2.0,
            RIGHT => b.x = to.right() - b.w,
            TOP => b.y = to.y,
            MIDDLE => b.y = to.cy() - b.h / 2.0,
            BOTTOM => b.y = to.bottom() - b.h,
            _ => {}
        }
        b
    };
    boxes.iter().map(lined).collect()
}

/// `distribute(boxes, horizontal)`: spaced evenly, the outermost two held still.
#[must_use]
pub fn distribute(boxes: &[Box], horizontal: bool) -> Vec<Box> {
    let mut out = boxes.to_vec();
    if boxes.len() < 3 {
        return out;
    }
    let start = |b: &Box| if horizontal { b.x } else { b.y };
    let long = |b: &Box| if horizontal { b.w } else { b.h };
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|a, b| compare(start(&boxes[*a]), start(&boxes[*b])));
    let (first, last) = (&boxes[order[0]], &boxes[order[order.len() - 1]]);
    let end = if horizontal { last.right() } else { last.bottom() };
    let span = end - start(first);
    let sizes = narrow(boxes.iter().fold(0.0, |sum, b| sum + f64::from(long(b))));
    let gap = (span - sizes) / float(size(boxes.len()) - 1);
    let mut at = start(first);
    for i in order {
        if horizontal {
            out[i].x = at;
        } else {
            out[i].y = at;
        }
        at += long(&boxes[i]) + gap;
    }
    out
}
