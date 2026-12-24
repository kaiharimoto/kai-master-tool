//! `core/layout/Showcase.kt`: where a card is drawn when it is shown full screen, the whole card with a margin round it or
//! its artwork alone, drawn so large that its window covers the screen and slides a little behind the glass.
//!
//! Parity lane: `showcase`.

use super::art_frame::ArtFrame;
use super::{at_least, coerce, max, min};

/// `CARD_FILL`: the whole card's share of the screen's shorter fit.
pub const CARD_FILL: f32 = 0.86;

/// `PARALLAX`: how far the artwork may slide, as a share of the screen, each way.
pub const PARALLAX: f32 = 0.05;

/// `Placement`: where the card is drawn, in the screen's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// Its left edge.
    pub left: f32,
    /// Its top edge.
    pub top: f32,
}

/// `card(screenWidth, screenHeight, aspect)`: the whole card, `aspect` its width over its height, in the middle.
#[must_use]
pub fn card(screen_width: f32, screen_height: f32, aspect: f32) -> Placement {
    let height = at_least(min(screen_height * CARD_FILL, screen_width * CARD_FILL / aspect), 0.0);
    let width = height * aspect;
    Placement { width, height, left: (screen_width - width) / 2.0, top: (screen_height - height) / 2.0 }
}

/// `art(frame, screenWidth, screenHeight, aspect, tiltX, tiltY)`: the card drawn so that `frame`, its art's window, covers the
/// screen at any tilt from -1 to 1, the picture's middle at the screen's when it is level.
#[must_use]
pub fn art(frame: &ArtFrame, screen: (f32, f32), aspect: f32, tilt: (f32, f32)) -> Placement {
    let spare = 1.0 + 2.0 * PARALLAX;
    let by_width = screen.0 * spare / at_least(frame.width(), 0.01);
    let by_height = screen.1 * spare * aspect / at_least(frame.height(), 0.01);
    let width = max(by_width, by_height);
    let height = width / aspect;
    let centre_x = (frame.left + frame.width() / 2.0) * width;
    let centre_y = (frame.top + frame.height() / 2.0) * height;
    Placement {
        width,
        height,
        left: screen.0 / 2.0 - centre_x - coerce(tilt.0, -1.0, 1.0) * PARALLAX * screen.0,
        top: screen.1 / 2.0 - centre_y - coerce(tilt.1, -1.0, 1.0) * PARALLAX * screen.1,
    }
}
