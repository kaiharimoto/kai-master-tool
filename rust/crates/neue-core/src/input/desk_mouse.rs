//! The mouse of Neue Master Tool, as data: ported from `core/input/DeskMouse.kt`.
//!
//! The same contract as the keyboard's: one table ([`ALL`]) and one pure resolve, and the help dialog renders the
//! table, so it cannot describe a gesture that does nothing.
//!
//! kai's brief, as it settled in 1.0.10: a right-click is the quick edit in both places, in from the pool and out of
//! the deck; a held right button is one more copy; a held left button opens the card large, with everything that can
//! be done with it beside it. Shift is "the other way": Shift right-click sends a pool card to the side and puts
//! another copy of a deck card in. A right-click is read on release, since it cannot know it is not a hold until the
//! button comes up.
//!
//! Parity lane: `desk-mouse`.

kotlin_enum! {
    /// `MouseTarget`: what the pointer is over, with the heading the help lists its gestures under.
    pub enum MouseTarget {
        /// A card in the pool.
        Pool = "POOL",
        /// A card in the deck.
        Deck = "DECK",
    }
}

impl MouseTarget {
    /// `heading`: what the help lists the target's gestures under.
    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::Pool => "A card in the pool",
            Self::Deck => "A card in the deck",
        }
    }
}

kotlin_enum! {
    /// `MouseGesture`: what the hand does, with the help's word for it.
    pub enum MouseGesture {
        /// The pointer over the card.
        Hover = "HOVER",
        /// The left button, pressed and let go.
        Click = "CLICK",
        /// Two clicks close together on the same card.
        DoubleClick = "DOUBLE_CLICK",
        /// A double-click with Shift held.
        ShiftDoubleClick = "SHIFT_DOUBLE_CLICK",
        /// The left button held still.
        Hold = "HOLD",
        /// The right button, pressed and let go.
        RightClick = "RIGHT_CLICK",
        /// The right button held still.
        RightHold = "RIGHT_HOLD",
        /// A right-click with Shift held.
        ShiftRightClick = "SHIFT_RIGHT_CLICK",
        /// The left button held and moved.
        Drag = "DRAG",
    }
}

impl MouseGesture {
    /// `label`: the help's word for the gesture.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Hover => "Hover",
            Self::Click => "Click",
            Self::DoubleClick => "Double-click",
            Self::ShiftDoubleClick => "Shift double-click",
            Self::Hold => "Hold",
            Self::RightClick => "Right-click",
            Self::RightHold => "Hold right",
            Self::ShiftRightClick => "Shift right-click",
            Self::Drag => "Drag",
        }
    }
}

kotlin_enum! {
    /// `MouseAction`: what a gesture does to the card.
    pub enum MouseAction {
        /// The inspector shows it.
        Inspect = "INSPECT",
        /// Selected: the inspector keeps it and Delete acts on it.
        Select = "SELECT",
        /// Into the main deck, or the extra deck for a card that lives there.
        Add = "ADD",
        /// Into the side deck.
        AddToSide = "ADD_TO_SIDE",
        /// One more copy, into the main deck: beside it, for a card already there; at the end of the main deck for
        /// one in the side; beside it in the extra deck for a card the rules keep there.
        AddCopy = "ADD_COPY",
        /// This copy, out of the deck.
        Remove = "REMOVE",
        /// Opened large, in the middle of the window: the whole card, and everything that can be done with it.
        View = "VIEW",
        /// Lifted and carried, under the tablet's drop rules.
        PickUp = "PICK_UP",
    }
}

/// `MouseBinding`: one row of the table, a gesture on a target and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseBinding {
    /// What the pointer is over.
    pub target: MouseTarget,
    /// What the hand does.
    pub gesture: MouseGesture,
    /// What happens to the card.
    pub action: MouseAction,
    /// What the help says it does.
    pub description: &'static str,
}

/// `HOLD_MS`: how long a press must stay still to be a hold rather than a click, with either button.
pub const HOLD_MS: i64 = 450;

/// `DOUBLE_CLICK_MS`: two presses this close together, on the same card, are a double-click.
pub const DOUBLE_CLICK_MS: i64 = 350;

/// A row of the table.
const fn bind(
    target: MouseTarget,
    gesture: MouseGesture,
    action: MouseAction,
    description: &'static str,
) -> MouseBinding {
    MouseBinding { target, gesture, action, description }
}

/// `DeskMouse.all`: the table, in Kotlin's order, which is the order it is read in.
pub static ALL: &[MouseBinding] = &[
    bind(MouseTarget::Pool, MouseGesture::Hover, MouseAction::Inspect, "Read it in the inspector"),
    bind(MouseTarget::Pool, MouseGesture::Click, MouseAction::Select, "Select it"),
    bind(MouseTarget::Pool, MouseGesture::RightClick, MouseAction::Add, "Add it to the deck"),
    bind(MouseTarget::Pool, MouseGesture::ShiftRightClick, MouseAction::AddToSide, "Add it to the side deck"),
    bind(MouseTarget::Pool, MouseGesture::DoubleClick, MouseAction::Add, "Add it to the deck"),
    bind(MouseTarget::Pool, MouseGesture::ShiftDoubleClick, MouseAction::AddToSide, "Add it to the side deck"),
    bind(MouseTarget::Pool, MouseGesture::Hold, MouseAction::View, "Open it large, with everything else"),
    bind(MouseTarget::Pool, MouseGesture::RightHold, MouseAction::Add, "Add it to the deck"),
    bind(MouseTarget::Pool, MouseGesture::Drag, MouseAction::PickUp, "Pick it up and place it"),
    bind(MouseTarget::Deck, MouseGesture::Hover, MouseAction::Inspect, "Read it in the inspector"),
    bind(MouseTarget::Deck, MouseGesture::Click, MouseAction::Select, "Select it"),
    bind(MouseTarget::Deck, MouseGesture::RightClick, MouseAction::Remove, "Remove this copy"),
    bind(MouseTarget::Deck, MouseGesture::ShiftRightClick, MouseAction::AddCopy, "Add another copy to the deck"),
    bind(MouseTarget::Deck, MouseGesture::Hold, MouseAction::View, "Open it large, with everything else"),
    bind(MouseTarget::Deck, MouseGesture::RightHold, MouseAction::AddCopy, "Add another copy to the deck"),
    bind(MouseTarget::Deck, MouseGesture::Drag, MouseAction::PickUp, "Move it, or drop it on the pool to remove it"),
];

/// `resolve`: what `gesture` does on `target`, if anything: the first row for the two.
#[must_use]
pub fn resolve(target: MouseTarget, gesture: MouseGesture) -> Option<MouseAction> {
    ALL.iter().find(|row| row.target == target && row.gesture == gesture).map(|row| row.action)
}

/// `forPool`: what an add from the pool means with the pool's Side switch on (`side_first`). The two adds trade
/// places, so every gesture that adds sends the card to the side, and Shift, still "the other way", sends it to the
/// main deck. Every other action, and every action with the switch off, is itself.
#[must_use]
pub fn for_pool(action: MouseAction, side_first: bool) -> MouseAction {
    match action {
        _ if !side_first => action,
        MouseAction::Add => MouseAction::AddToSide,
        MouseAction::AddToSide => MouseAction::Add,
        _ => action,
    }
}

/// `gestureFor`: the gesture that does `action` on `target`, for a hint beside a menu row: the first row's.
#[must_use]
pub fn gesture_for(target: MouseTarget, action: MouseAction) -> Option<MouseGesture> {
    ALL.iter().find(|row| row.target == target && row.action == action).map(|row| row.gesture)
}
