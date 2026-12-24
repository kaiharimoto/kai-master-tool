//! What a finger feels on a phone or a tablet (`core/haptics/DeskFeel.kt`): a small tap as a card is lifted, passes a place,
//! lands or snaps.
//!
//! Only for what the hand did, and only when it worked: a tap that only selects, an add the deck refused and a drop that went
//! nowhere are felt as nothing, so nothing felt always means "not in the deck". Whatever Ai, a key, a mouse or the app does is
//! never felt: only the hands of a finger call [`felt`].

use std::cell::Cell;

/// What a tap is like, in the words the phone's system is asked for it by (`Haptic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Haptic {
    /// A card comes off the table.
    Lift,
    /// It is put down.
    Land,
    /// It meets another.
    Stack,
    /// It slides away.
    Slide,
    /// A place or an end is passed.
    Detent,
    /// It is turned over.
    Flip,
    /// One more is dealt.
    Deal,
    /// One is held up to be read.
    Peek,
}

impl Haptic {
    /// Its name, as `NeueActivity.feel` knows it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Haptic::Lift => "LIFT",
            Haptic::Land => "LAND",
            Haptic::Stack => "STACK",
            Haptic::Slide => "SLIDE",
            Haptic::Detent => "DETENT",
            Haptic::Flip => "FLIP",
            Haptic::Deal => "DEAL",
            Haptic::Peek => "PEEK",
        }
    }
}

/// What a finger did (`DeskEvent`). What is felt as nothing is not named here: a card selected, an add or a drop refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Held on a card, which opened large.
    HoldOpened,
    /// A card picked up.
    PickedUp,
    /// The place it would land is another.
    SlotChanged,
    /// Put down in the deck.
    Dropped,
    /// Added from the pool.
    Added,
    /// Taken out of the deck.
    Removed,
    /// Another artwork stepped to, on the card itself: in Kotlin's table, though no card has shown the way to it since 1.0.89.
    ArtStepped,
    /// The deck is as small as it goes.
    ZoomLimit,
    /// In zen, cards let go against a block that they joined.
    Snapped,
}

/// `DeskFeel.of`.
#[must_use]
pub fn of(event: Event) -> Haptic {
    match event {
        Event::HoldOpened => Haptic::Peek,
        Event::PickedUp => Haptic::Lift,
        Event::SlotChanged | Event::ZoomLimit => Haptic::Detent,
        Event::Dropped => Haptic::Land,
        Event::Added => Haptic::Deal,
        Event::Removed => Haptic::Slide,
        Event::ArtStepped => Haptic::Flip,
        Event::Snapped => Haptic::Stack,
    }
}

thread_local! {
    /// The window's way to a tap; none on a desk. The window's own thread is the only one with hands.
    static PLAYS: Cell<fn(Haptic)> = const { Cell::new(|_| {}) };
}

/// Each tap is given by `plays` from now on (`rememberFeel`).
pub fn played_by(plays: fn(Haptic)) {
    PLAYS.set(plays);
}

/// A finger did `event`.
pub(crate) fn felt(event: Event) {
    PLAYS.get()(of(event));
}
