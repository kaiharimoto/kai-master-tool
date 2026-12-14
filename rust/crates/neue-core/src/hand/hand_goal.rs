//! `core/hand/HandGoal.kt`: a question about the opening hand, kept with the deck.

/// `Ask`: what a goal asks of one group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Anything.
    Any,
    /// At least one.
    AtLeast1,
    /// At least two.
    AtLeast2,
    /// At most one.
    AtMost1,
    /// None.
    None,
}

impl Ask {
    /// Every ask, in Kotlin's order.
    pub(crate) const ENTRIES: [Self; 5] = [Self::Any, Self::AtLeast1, Self::AtLeast2, Self::AtMost1, Self::None];

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "ANY",
            Self::AtLeast1 => "AT_LEAST_1",
            Self::AtLeast2 => "AT_LEAST_2",
            Self::AtMost1 => "AT_MOST_1",
            Self::None => "NONE",
        }
    }
}

/// `LensOdds.DEFAULT_HAND`: five, going first.
pub const DEFAULT_HAND: i32 = 5;

/// `HandGoal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandGoal {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Five going first, six going second.
    pub hand_size: i32,
    /// Each group's ask, in the order given; a group not here is not asked.
    pub asks: Vec<(String, Ask)>,
    /// When it applies, in words.
    pub condition: String,
}
