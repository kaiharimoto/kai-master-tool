//! `core/present/edit/Transform.kt`: moving, sizing and turning a box: eight handles, the opposite edge held still, a
//! turned box sized along its own axes.
//!
//! Parity lane: `present-shapes`.

use std::f32::consts::PI;

use crate::layout::{float, max, narrow};
use crate::present::round;
use crate::present::stage::webcam_layout::Box;

/// `MIN`: the smallest a box is sized to.
pub const MIN: f32 = 12.0;

/// `Handle`: which edges it moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// `TOP_LEFT`.
    TopLeft,
    /// `TOP`.
    Top,
    /// `TOP_RIGHT`.
    TopRight,
    /// `LEFT`.
    Left,
    /// `RIGHT`.
    Right,
    /// `BOTTOM_LEFT`.
    BottomLeft,
    /// `BOTTOM`.
    Bottom,
    /// `BOTTOM_RIGHT`.
    BottomRight,
}

impl Handle {
    /// `entries`, in Kotlin's order.
    pub const ENTRIES: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Left,
        Handle::Right,
        Handle::BottomLeft,
        Handle::Bottom,
        Handle::BottomRight,
    ];

    /// `hx`: the left edge -1, the right 1, neither 0.
    #[must_use]
    pub fn hx(self) -> i32 {
        match self {
            Handle::TopLeft | Handle::Left | Handle::BottomLeft => -1,
            Handle::Top | Handle::Bottom => 0,
            Handle::TopRight | Handle::Right | Handle::BottomRight => 1,
        }
    }

    /// `hy`: the top -1, the bottom 1, neither 0.
    #[must_use]
    pub fn hy(self) -> i32 {
        match self {
            Handle::TopLeft | Handle::Top | Handle::TopRight => -1,
            Handle::Left | Handle::Right => 0,
            Handle::BottomLeft | Handle::Bottom | Handle::BottomRight => 1,
        }
    }
}

/// `cos` and `sin` of a turn in degrees: the doubles', narrowed.
fn turn(degrees: f32) -> (f32, f32) {
    let r = f64::from(degrees * PI / 180.0);
    (narrow(r.cos()), narrow(r.sin()))
}

/// `move(b, dx, dy)`.
#[must_use]
pub fn moved(b: &Box, dx: f32, dy: f32) -> Box {
    Box { x: b.x + dx, y: b.y + dy, ..b.clone() }
}

/// A drag of a handle: how far on the canvas, whether the shape is kept (Shift) and whether the opposite edge moves too
/// (Alt).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Drag {
    /// How far right.
    pub dx: f32,
    /// How far down.
    pub dy: f32,
    /// `keepAspect`.
    pub keep_aspect: bool,
    /// `fromCentre`.
    pub from_centre: bool,
}

/// `resize(b, rotation, handle, dx, dy, keepAspect, fromCentre)`.
#[must_use]
pub fn resize(b: &Box, rotation: f32, handle: Handle, drag: Drag) -> Box {
    let (c, s) = turn(rotation);
    let (hx, hy) = (float(handle.hx()), float(handle.hy()));
    // The drag in the box's own axes.
    let lx = drag.dx * c + drag.dy * s;
    let ly = -drag.dx * s + drag.dy * c;
    let k = if drag.from_centre { 2.0 } else { 1.0 };
    let mut w = b.w + hx * lx * k;
    let mut h = b.h + hy * ly * k;
    if drag.keep_aspect && b.w > 0.0 && b.h > 0.0 {
        let aspect = b.w / b.h;
        if handle.hx() != 0 && (handle.hy() == 0 || (w / b.w).abs() > (h / b.h).abs()) {
            h = w / aspect;
        } else {
            w = h * aspect;
        }
    }
    w = max(MIN, w);
    h = max(MIN, h);
    if drag.from_centre {
        return Box::new(b.cx() - w / 2.0, b.cy() - h / 2.0, w, h);
    }
    // The fixed point, the opposite handle in the box's axes from its centre: where it is on the canvas now, and where
    // the new centre must be to keep it there.
    let (ox, oy) = (float(-handle.hx()), float(-handle.hy()));
    let (fx, fy) = (ox * b.w / 2.0, oy * b.h / 2.0);
    let fixed_x = b.cx() + fx * c - fy * s;
    let fixed_y = b.cy() + fx * s + fy * c;
    let (nfx, nfy) = (ox * w / 2.0, oy * h / 2.0);
    let ncx = fixed_x - (nfx * c - nfy * s);
    let ncy = fixed_y - (nfx * s + nfy * c);
    Box::new(ncx - w / 2.0, ncy - h / 2.0, w, h)
}

/// `rotation(b, px, py, snap)`: the turn that points a box's top at a place, to the nearest 15 degrees when it snaps.
#[must_use]
pub fn rotation(b: &Box, px: f32, py: f32, snap: bool) -> f32 {
    let turned = narrow(f64::from(py - b.cy()).atan2(f64::from(px - b.cx())));
    let a = turned * 180.0 / PI + 90.0;
    let deg = ((a % 360.0) + 360.0) % 360.0;
    if snap { (float(round(deg / 15.0)) * 15.0) % 360.0 } else { deg }
}

/// `hit(b, rotation, px, py, slop)`: whether a place falls in a turned box.
#[must_use]
pub fn hit(b: &Box, rotation: f32, px: f32, py: f32, slop: f32) -> bool {
    let (c, s) = turn(-rotation);
    let (dx, dy) = (px - b.cx(), py - b.cy());
    let (lx, ly) = (dx * c - dy * s, dx * s + dy * c);
    lx.abs() <= b.w / 2.0 + slop && ly.abs() <= b.h / 2.0 + slop
}

/// `bounds(b, rotation)`: the upright box round a turned one.
#[must_use]
pub fn bounds(b: &Box, rotation: f32) -> Box {
    if rotation % 360.0 == 0.0 {
        return b.clone();
    }
    let (c, s) = turn(rotation);
    let (c, s) = (c.abs(), s.abs());
    let (w, h) = (b.w * c + b.h * s, b.w * s + b.h * c);
    Box::new(b.cx() - w / 2.0, b.cy() - h / 2.0, w, h)
}

/// `handlePoint(b, rotation, handle)`: where a handle stands on the canvas.
#[must_use]
pub fn handle_point(b: &Box, rotation: f32, handle: Handle) -> (f32, f32) {
    let (c, s) = turn(rotation);
    let lx = float(handle.hx()) * b.w / 2.0;
    let ly = float(handle.hy()) * b.h / 2.0;
    (b.cx() + lx * c - ly * s, b.cy() + lx * s + ly * c)
}

/// `scaleGroup(boxes, from, to)`: every box scaled with its group's.
#[must_use]
pub fn scale_group(boxes: &[Box], from: &Box, to: &Box) -> Vec<Box> {
    let sx = if from.w > 0.0 { to.w / from.w } else { 1.0 };
    let sy = if from.h > 0.0 { to.h / from.h } else { 1.0 };
    let scaled = |b: &Box| Box::new(to.x + (b.x - from.x) * sx, to.y + (b.y - from.y) * sy, b.w * sx, b.h * sy);
    boxes.iter().map(scaled).collect()
}
