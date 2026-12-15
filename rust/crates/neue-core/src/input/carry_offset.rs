//! Where a carried card is drawn, and where it lands: ported from `core/input/CarryOffset.kt`.
//!
//! A mouse's card rides centred on the pointer, which is a pixel. A finger covers the card it carries, and the drop's
//! ink bar with it, so a finger's card is drawn [`LIFT_DP`] above the finger, at least [`MIN_WIDTH_DP`] wide, and the
//! drop resolves at the drawn card's centre: "a drop lands where the card is drawn".
//!
//! Lengths are in pixels; a density is pixels per dp.
//!
//! Parity lane: `carry-offset`.

use crate::input::max;

/// `LIFT_DP`: how far above the finger its card is drawn.
pub const LIFT_DP: f32 = 12.0;
/// `MIN_WIDTH_DP`: the least width a finger's card is drawn at.
pub const MIN_WIDTH_DP: f32 = 64.0;
/// `HYSTERESIS_DP`: how far a drop point must move past a boundary before the target changes.
pub const HYSTERESIS_DP: f32 = 12.0;
/// `PICKUP_DP`: how far a finger must travel on a deck card before it picks the card up, at least.
pub const PICKUP_DP: f32 = 12.0;

/// `CarryOffset.Drawn`: where the carried card is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    /// Its left edge.
    pub left: f32,
    /// Its top edge.
    pub top: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

impl Drawn {
    /// `centreX`.
    #[must_use]
    pub fn centre_x(&self) -> f32 {
        self.left + self.width / 2.0
    }

    /// `centreY`.
    #[must_use]
    pub fn centre_y(&self) -> f32 {
        self.top + self.height / 2.0
    }
}

/// `carried`: the card a mouse carries centred on the pointer; the one a finger carries above it, widened to the
/// least width with its height in proportion (unless it has no width to scale by).
#[must_use]
pub fn carried(pointer_x: f32, pointer_y: f32, card_width: f32, card_height: f32, finger: bool, density: f32) -> Drawn {
    if !finger {
        return Drawn {
            left: pointer_x - card_width / 2.0,
            top: pointer_y - card_height / 2.0,
            width: card_width,
            height: card_height,
        };
    }
    let width = max(card_width, MIN_WIDTH_DP * density);
    let height = if card_width > 0.0 { card_height * width / card_width } else { card_height };
    Drawn { left: pointer_x - width / 2.0, top: pointer_y - LIFT_DP * density - height, width, height }
}

/// `dropPoint`: where the drop resolves, the drawn card's centre, for either hand.
#[must_use]
pub fn drop_point(drawn: &Drawn) -> (f32, f32) {
    (drawn.centre_x(), drawn.centre_y())
}
