//! `core/layout/BoardLayout.kt`'s `Slot`, which the duel's table and its windows are placed by. The board's own layout is a
//! later slice.
//!
//! Parity lanes: `duel-shortcut-window`, `duel-layout`, `duel-frames`.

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

    /// `centerY`.
    #[must_use]
    pub fn center_y(&self) -> f32 {
        self.top + self.height / 2.0
    }

    /// `contains(x, y)`: its own edges included.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.left..=self.right()).contains(&x) && (self.top..=self.bottom()).contains(&y)
    }

    /// `inflated(by)`: the same rectangle grown on every side.
    #[must_use]
    pub fn inflated(&self, by: f32) -> Self {
        Self { left: self.left - by, top: self.top - by, width: self.width + by * 2.0, height: self.height + by * 2.0 }
    }
}
