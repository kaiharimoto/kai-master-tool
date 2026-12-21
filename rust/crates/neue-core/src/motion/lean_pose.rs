//! `core/motion/DeskLean.kt`'s `LeanPose`: how a card leans, and the light its lean catches.
//!
//! Parity lane: `lean-pose`.

use crate::layout::coerce;

/// `DeskLean.MAX_DEGREES`: the most a card leans; its foil's light is at the card's edge there.
pub const MAX_DEGREES: f32 = 9.0;

/// `LeanPose`: degrees about each axis, how far the card has come up off the page, and how far it has drifted and turned.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LeanPose {
    /// Degrees about the horizontal axis; positive brings the top edge toward the viewer.
    pub rotation_x: f32,
    /// Degrees about the vertical axis; positive brings the right edge toward the viewer.
    pub rotation_y: f32,
    /// How much larger it is drawn: 0.03 is three per cent.
    pub lift: f32,
    /// How far it has drifted across, in card widths.
    pub dx: f32,
    /// How far it has drifted down, in card widths.
    pub dy: f32,
    /// Degrees it has turned in its own plane.
    pub spin: f32,
}

impl LeanPose {
    /// `REST`: flat on the page.
    pub const REST: LeanPose = LeanPose { rotation_x: 0.0, rotation_y: 0.0, lift: 0.0, dx: 0.0, dy: 0.0, spin: 0.0 };

    /// `plus`: two poses at once.
    #[must_use]
    pub fn plus(&self, other: &LeanPose) -> LeanPose {
        LeanPose {
            rotation_x: self.rotation_x + other.rotation_x,
            rotation_y: self.rotation_y + other.rotation_y,
            lift: self.lift + other.lift,
            dx: self.dx + other.dx,
            dy: self.dy + other.dy,
            spin: self.spin + other.spin,
        }
    }

    /// `times`: this pose, `amount` of the way from rest.
    #[must_use]
    pub fn times(&self, amount: f32) -> LeanPose {
        LeanPose {
            rotation_x: self.rotation_x * amount,
            rotation_y: self.rotation_y * amount,
            lift: self.lift * amount,
            dx: self.dx * amount,
            dy: self.dy * amount,
            spin: self.spin * amount,
        }
    }

    /// `light`: the lean as a direction for the foil's light, -1 to 1 across and down.
    #[must_use]
    pub fn light(&self, max_degrees: f32) -> (f32, f32) {
        (coerce(self.rotation_y / max_degrees, -1.0, 1.0), coerce(-self.rotation_x / max_degrees, -1.0, 1.0))
    }
}
