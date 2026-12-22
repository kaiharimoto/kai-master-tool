//! `core/layout/BoardLayout.kt`'s `Slot`, which the duel's windows are placed by. The board's own layout is a later slice.
//!
//! Parity lane: `duel-shortcut-window`.

/// `Slot`: a rectangle on the table, in pixels from the surface's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Slot {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Slot {
    /// `right`.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.left + self.width
    }

    /// `bottom`.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }

    /// `centerX`.
    #[must_use]
    pub fn center_x(&self) -> f32 {
        self.left + self.width / 2.0
    }
}
