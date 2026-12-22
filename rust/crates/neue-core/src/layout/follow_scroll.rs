//! Whether a list scrolls itself to keep its highlighted row in view, ported from `core/layout/FollowScroll.kt`: the
//! command palette's. Only the keys move the list, and once a hand has scrolled it the list is the hand's until the palette
//! closes; a new one, made when it opens again, follows again.
//!
//! Parity lane: `follow-scroll`.

/// `FollowScroll`: a list that follows the keys' highlight until a hand scrolls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FollowScroll {
    released: bool,
}

impl FollowScroll {
    /// A list just opened, which follows.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `released`: whether a hand has scrolled the list since it opened.
    #[must_use]
    pub fn released(&self) -> bool {
        self.released
    }

    /// `scrolledByHand`: a wheel, a touchpad, a drag or the scrollbar moved the list.
    pub fn scrolled_by_hand(&mut self) {
        self.released = true;
    }

    /// `follows`: whether a highlight that just moved brings its row into view: the keys' moves, until a hand scrolls.
    #[must_use]
    pub fn follows(&self, by_keys: bool) -> bool {
        by_keys && !self.released
    }
}
