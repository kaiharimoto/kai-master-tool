//! `core/present/edit/SlideZoom.kt`: the editor's view of the slide, how much larger than fitted it is drawn and how far
//! it is moved.
//!
//! Parity lane: `present-shapes`.

use crate::layout::{at_least, coerce, float_to_int, max, min};
use crate::present::present_model::Presentation;

/// `MIN`: the whole slide in the window.
pub const MIN: f32 = 1.0;
/// `MAX`.
pub const MAX: f32 = 6.0;
/// `STEP`: one notch of the wheel or one press of a key.
pub const STEP: f32 = 1.25;
/// `ROOM`: room past the slide's edge a zoomed slide may be moved, in pixels.
pub const ROOM: f32 = 48.0;

/// `SlideZoom`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlideZoom {
    /// 1 is fitted.
    pub zoom: f32,
    /// How far right of centred, in pixels.
    pub pan_x: f32,
    /// How far down.
    pub pan_y: f32,
}

/// `fitted(width, height)`: the scale a canvas unit is drawn at when the whole slide is in the view.
#[must_use]
pub fn fitted(width: f32, height: f32) -> f32 {
    at_least(min(width / Presentation::WIDTH, height / Presentation::HEIGHT), 0.0001)
}

impl SlideZoom {
    /// `FIT`.
    pub const FIT: Self = Self { zoom: 1.0, pan_x: 0.0, pan_y: 0.0 };

    /// `scale(width, height)`.
    #[must_use]
    pub fn scale(&self, width: f32, height: f32) -> f32 {
        fitted(width, height) * self.zoom
    }

    /// `originX(width, height)`: where the slide's corner stands.
    #[must_use]
    pub fn origin_x(&self, width: f32, height: f32) -> f32 {
        (width - Presentation::WIDTH * self.scale(width, height)) / 2.0 + self.pan_x
    }

    /// `originY(width, height)`.
    #[must_use]
    pub fn origin_y(&self, width: f32, height: f32) -> f32 {
        (height - Presentation::HEIGHT * self.scale(width, height)) / 2.0 + self.pan_y
    }

    /// `zoomAround(factor, fx, fy, width, height)`: what is under the place stays under it.
    #[must_use]
    pub fn zoom_around(self, factor: f32, (fx, fy): (f32, f32), (width, height): (f32, f32)) -> Self {
        let next = coerce(self.zoom * factor, MIN, MAX);
        #[allow(clippy::float_cmp)] // Kotlin's own `next == zoom`.
        if next == self.zoom {
            return self;
        }
        let s0 = self.scale(width, height);
        let cx = (fx - self.origin_x(width, height)) / s0;
        let cy = (fy - self.origin_y(width, height)) / s0;
        let s1 = fitted(width, height) * next;
        let pan_x = fx - cx * s1 - (width - Presentation::WIDTH * s1) / 2.0;
        let pan_y = fy - cy * s1 - (height - Presentation::HEIGHT * s1) / 2.0;
        Self { zoom: next, pan_x, pan_y }.kept(width, height)
    }

    /// `panned(dx, dy, width, height)`.
    #[must_use]
    pub fn panned(self, dx: f32, dy: f32, width: f32, height: f32) -> Self {
        Self { pan_x: self.pan_x + dx, pan_y: self.pan_y + dy, ..self }.kept(width, height)
    }

    /// `kept(width, height)`: a slide no larger than the view centred, a larger one moved only until its edge meets the
    /// view's and a little room.
    #[must_use]
    pub fn kept(self, width: f32, height: f32) -> Self {
        let s = self.scale(width, height);
        let held = |pan: f32, whole: f32, view: f32| {
            let reach = max(0.0, (whole * s - view) / 2.0 + ROOM);
            if self.zoom <= 1.0 { 0.0 } else { coerce(pan, -reach, reach) }
        };
        let x = held(self.pan_x, Presentation::WIDTH, width);
        let y = held(self.pan_y, Presentation::HEIGHT, height);
        #[allow(clippy::float_cmp)] // Kotlin's own, which keeps a pan of -0.0 as it is.
        if x == self.pan_x && y == self.pan_y { self } else { Self { pan_x: x, pan_y: y, ..self } }
    }

    /// `toCanvasX(vx, width, height)`.
    #[must_use]
    pub fn to_canvas_x(&self, vx: f32, width: f32, height: f32) -> f32 {
        (vx - self.origin_x(width, height)) / self.scale(width, height)
    }

    /// `toCanvasY(vy, width, height)`.
    #[must_use]
    pub fn to_canvas_y(&self, vy: f32, width: f32, height: f32) -> f32 {
        (vy - self.origin_y(width, height)) / self.scale(width, height)
    }

    /// `percent`: of fitted.
    #[must_use]
    pub fn percent(&self) -> i32 {
        float_to_int(self.zoom * 100.0)
    }

    /// `isFitted`.
    #[must_use]
    pub fn is_fitted(&self) -> bool {
        *self == Self::FIT
    }
}
