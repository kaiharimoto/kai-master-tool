//! `core/world/desk/SnapZones.kt`: where a window let go near an edge or a corner snaps.
//!
//! Parity lane: `world-geometry`.

use crate::kotlinx_enum;

use super::geometry::{DeskPoint, DeskRect};

kotlinx_enum! {
    /// `Snap`. `Top` is maximised: the reducer turns it into a mode of its own.
    pub enum Snap {
        /// The left half.
        Left = "left",
        /// The right half.
        Right = "right",
        /// Maximised.
        Top = "top",
        /// The top left quarter.
        TopLeft = "top-left",
        /// The top right quarter.
        TopRight = "top-right",
        /// The bottom left quarter.
        BottomLeft = "bottom-left",
        /// The bottom right quarter.
        BottomRight = "bottom-right",
    }
}

/// `SnapZones.BAND`.
pub const BAND: f64 = 8.0;

/// `zone(pointer, full)`: a corner over an edge, the top edge over the sides.
#[must_use]
pub fn zone(pointer: DeskPoint, full: &DeskRect) -> Option<Snap> {
    let left = pointer.x <= full.x + BAND;
    let right = pointer.x >= full.right() - BAND;
    let top = pointer.y <= full.y + BAND;
    let bottom = pointer.y >= full.bottom() - BAND;
    if top && left {
        Some(Snap::TopLeft)
    } else if top && right {
        Some(Snap::TopRight)
    } else if bottom && left {
        Some(Snap::BottomLeft)
    } else if bottom && right {
        Some(Snap::BottomRight)
    } else if top {
        Some(Snap::Top)
    } else if left {
        Some(Snap::Left)
    } else if right {
        Some(Snap::Right)
    } else {
        None
    }
}

/// `frame(snap, full)`: where a window snapped there stands.
#[must_use]
pub fn frame(snap: Snap, full: &DeskRect) -> DeskRect {
    let (hw, hh) = (full.w / 2.0, full.h / 2.0);
    let (x, y) = (full.x, full.y);
    match snap {
        Snap::Left => DeskRect::new(x, y, hw, full.h),
        Snap::Right => DeskRect::new(x + hw, y, full.w - hw, full.h),
        Snap::Top => *full,
        Snap::TopLeft => DeskRect::new(x, y, hw, hh),
        Snap::TopRight => DeskRect::new(x + hw, y, full.w - hw, hh),
        Snap::BottomLeft => DeskRect::new(x, y + hh, hw, full.h - hh),
        Snap::BottomRight => DeskRect::new(x + hw, y + hh, full.w - hw, full.h - hh),
    }
}
