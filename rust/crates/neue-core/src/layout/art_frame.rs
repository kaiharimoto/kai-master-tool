//! `core/layout/ArtFrame.kt`: where the frame round a card's artwork is printed, as fractions of the card's own width and
//! height, measured off YGOPRODeck's renders (813 × 1185): the foil's art frame is drawn on it.
//!
//! Parity lane: `art-frame`.

use crate::kotlin;

/// `ArtFrame`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArtFrame {
    /// Its left edge.
    pub left: f32,
    /// Its top edge.
    pub top: f32,
    /// Its right edge.
    pub right: f32,
    /// Its bottom edge.
    pub bottom: f32,
    /// The bevel's width, as a fraction of the card's width.
    pub bevel: f32,
    /// Whether the link arrows' sockets interrupt it.
    pub interrupted: bool,
}

/// The render's width and height, in pixels.
const W: f32 = 813.0;
const H: f32 = 1185.0;

/// `LINK_CORNER`: how much of both edges a corner's socket covers, as a fraction of the card's width.
pub const LINK_CORNER: f32 = 60.0 / W;

/// `LINK_EDGE_HALF`: how far either side of an edge's middle an arrow's socket reaches, as a fraction of the card's width.
pub const LINK_EDGE_HALF: f32 = 70.0 / W;

/// `STANDARD`: every monster, Spell, Trap and token.
pub const STANDARD: ArtFrame = ArtFrame {
    left: 86.0 / W,
    top: 205.0 / H,
    right: 729.0 / W,
    bottom: 847.0 / H,
    bevel: 10.0 / W,
    interrupted: false,
};

/// `PENDULUM`: wider, and taller than the picture.
pub const PENDULUM: ArtFrame = ArtFrame {
    left: 44.0 / W,
    top: 204.0 / H,
    right: 769.0 / W,
    bottom: 887.0 / H,
    bevel: 8.0 / W,
    interrupted: false,
};

/// `LINK`: the standard square with the arrows' sockets over it.
pub const LINK: ArtFrame = ArtFrame { interrupted: true, ..STANDARD };

impl ArtFrame {
    /// `width`.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    /// `height`.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// `of`: the template a YGOPRODeck `frameType` prints with; none for a Skill card, which has no art box.
    #[must_use]
    pub fn of(frame_type: &str) -> Option<ArtFrame> {
        let kind = kotlin::lowercase(frame_type);
        if kind == "skill" {
            None
        } else if kind.contains("pendulum") {
            Some(PENDULUM)
        } else if kind == "link" {
            Some(LINK)
        } else {
            Some(STANDARD)
        }
    }
}
