//! The fingers of Neue Master Tool on a tablet or a phone, as data beside the mouse's: ported from
//! `core/input/DeskTouch.kt`.
//!
//! A finger has one button and no hover, so the mouse's grammar is said again in what a finger can say, keeping every
//! meaning. A tap reads: it selects the card, and the inspector follows the selection. A double-tap is the
//! right-click, the quick edit. Press and hold opens the card large with every action beside it, where the held
//! right button's extra copy and the side deck are too. A drag moves the card; in the pool, which scrolls, only a
//! drag across it picks a card up.
//!
//! Its times are Kotlin's `Long`s, which wrap where they overflow, and its distances `Float`s.
//!
//! Parity lane: `desk-touch`.

use crate::input::desk_menu_bar;
use crate::input::desk_mouse::{MouseAction, MouseTarget};
use crate::input::desk_shortcuts::{DeskAction, DeskContext};

kotlin_enum! {
    /// `TouchGesture`: what a finger, or the pen, does, with the help's words for it.
    pub enum TouchGesture {
        /// One finger, down and up.
        Tap = "TAP",
        /// Two taps close together on the same card.
        DoubleTap = "DOUBLE_TAP",
        /// A finger held still.
        LongPress = "LONG_PRESS",
        /// A finger moved.
        Drag = "DRAG",
        /// Two fingers down and up together: undo, wherever its key would ([`window_action`]).
        TwoFingerTap = "TWO_FINGER_TAP",
        /// Three: redo.
        ThreeFingerTap = "THREE_FINGER_TAP",
        /// The pen's side button held while the pen taps: the right-click.
        PenButtonTap = "PEN_BUTTON_TAP",
    }
}

impl TouchGesture {
    /// `label`: the help's words for the gesture.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Tap => "Tap",
            Self::DoubleTap => "Double-tap",
            Self::LongPress => "Press and hold",
            Self::Drag => "Drag",
            Self::TwoFingerTap => "Two-finger tap",
            Self::ThreeFingerTap => "Three-finger tap",
            Self::PenButtonTap => "Pen button tap",
        }
    }
}

/// `WindowTouch`: a gesture that belongs to the window rather than to a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowTouch {
    /// What the fingers do.
    pub gesture: TouchGesture,
    /// The desk's action it runs.
    pub action: DeskAction,
    /// What the help says it does.
    pub description: &'static str,
}

/// `TouchBinding`: one row of the table, a gesture on a target and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchBinding {
    /// What the finger is on.
    pub target: MouseTarget,
    /// What the finger does.
    pub gesture: TouchGesture,
    /// What happens to the card.
    pub action: MouseAction,
    /// What the help says it does.
    pub description: &'static str,
}

/// `DOUBLE_TAP_MS`: two taps this close together, on the same card, are a double-tap.
pub const DOUBLE_TAP_MS: i64 = 300;

/// `CHIP_DELAY_MS`: how long a card must have been selected before a finger's art chip appears on it. Past the
/// double-tap's window, so a double-tap's second tap lands on the card and never on a chip that appeared under it.
pub const CHIP_DELAY_MS: i64 = DOUBLE_TAP_MS + 20;

/// `LABEL_LINGER_MS`: how long a control's name stays after the finger that held it lifts.
pub const LABEL_LINGER_MS: i64 = 1500;

/// `CHIP_MIN_CARD_DP`: the chip only on cards drawn at least this wide, in dp; below it, it covers what a finger
/// aims at.
pub const CHIP_MIN_CARD_DP: f32 = 48.0;

/// `PRESS_ECHO_MS`: how long a pressed control keeps its pressed look after a quick tap, so the tap is seen.
pub const PRESS_ECHO_MS: i64 = 100;

/// `PHONE_VIEW_MS`: on a phone a tap on a card opens it large, after this long: past the double-tap's window, so a
/// double-tap still adds or removes and never opens the viewer under its own second tap.
pub const PHONE_VIEW_MS: i64 = DOUBLE_TAP_MS + 20;

/// `PHONE_TAP`: what a tap says it does, where the tap is a phone's.
pub const PHONE_TAP: &str = "Open it large, with everything else";

/// `REVEAL_MS`: how long a card a finger just added or dropped is ringed where it landed.
pub const REVEAL_MS: i64 = 700;

/// `MIN_HOLD_MS`: the shortest hold a finger is asked for: the system's long-press delay, but never under this.
pub const MIN_HOLD_MS: i64 = 400;

/// `PICK_UP_RATIO`: a finger picks a pool card up when it runs at least this much across for its run along, about
/// a 55 degree cone, since a finger's drag is rarely level. A steeper one is the pool scrolling.
pub const PICK_UP_RATIO: f32 = 0.7;

/// A row of the table.
const fn bind(
    target: MouseTarget,
    gesture: TouchGesture,
    action: MouseAction,
    description: &'static str,
) -> TouchBinding {
    TouchBinding { target, gesture, action, description }
}

/// `DeskTouch.all`: the table, in Kotlin's order, which is the order it is read in.
pub static ALL: &[TouchBinding] = &[
    bind(MouseTarget::Pool, TouchGesture::Tap, MouseAction::Select, "Select it, and read it in the inspector"),
    bind(MouseTarget::Pool, TouchGesture::DoubleTap, MouseAction::Add, "Add it to the deck"),
    bind(MouseTarget::Pool, TouchGesture::LongPress, MouseAction::View, "Open it large, with everything else"),
    bind(
        MouseTarget::Pool,
        TouchGesture::Drag,
        MouseAction::PickUp,
        "Drag it across onto the deck; up and down scrolls the pool",
    ),
    bind(MouseTarget::Pool, TouchGesture::PenButtonTap, MouseAction::Add, "With the pen, its button held: add it"),
    bind(MouseTarget::Deck, TouchGesture::Tap, MouseAction::Select, "Select it, and read it in the inspector"),
    bind(MouseTarget::Deck, TouchGesture::DoubleTap, MouseAction::Remove, "Remove this copy"),
    bind(MouseTarget::Deck, TouchGesture::LongPress, MouseAction::View, "Open it large, with everything else"),
    bind(MouseTarget::Deck, TouchGesture::Drag, MouseAction::PickUp, "Move it, or drop it on the pool to remove it"),
    bind(
        MouseTarget::Deck,
        TouchGesture::PenButtonTap,
        MouseAction::Remove,
        "With the pen, its button held: remove this copy",
    ),
];

/// `DeskTouch.window`: the window's own gestures, undo and redo, which the help renders too.
pub static WINDOW: &[WindowTouch] = &[
    WindowTouch { gesture: TouchGesture::TwoFingerTap, action: DeskAction::Undo, description: "Undo" },
    WindowTouch { gesture: TouchGesture::ThreeFingerTap, action: DeskAction::Redo, description: "Redo" },
];

/// `windowAction`: what `gesture` does to what is on screen in `context`: its action where the action's key would work, and
/// nothing under a dialog or on a page with nothing to undo, where the deck changed out of sight. A field that has the keys keeps
/// them from the key, never from the fingers.
#[must_use]
pub fn window_action(gesture: TouchGesture, context: &DeskContext) -> Option<DeskAction> {
    let action = WINDOW.iter().find(|row| row.gesture == gesture)?.action;
    let context = DeskContext { text_input_focused: false, search_focused: false, ..*context };
    desk_menu_bar::enabled(action, &context).then_some(action)
}

/// `holdMs`: a finger's hold, from the system's long-press delay: the platform's feel, never under [`MIN_HOLD_MS`].
#[must_use]
pub fn hold_ms(system_long_press_ms: i64) -> i64 {
    MIN_HOLD_MS.max(system_long_press_ms)
}

/// `isTap`: whether a finger's press and lift were a tap. Lifted within the hold and a little more, and not travelled
/// past the slop: a longer press is a resting thumb, and the chrome under it hears nothing.
///
/// Kotlin's `Long` arithmetic, so the time between the two and the hold's allowance wrap past either end.
#[must_use]
pub fn is_tap(down_ms: i64, up_ms: i64, travel: f32, slop: f32, hold_ms: i64) -> bool {
    up_ms.wrapping_sub(down_ms) <= hold_ms.wrapping_add(150) && travel <= slop
}

/// `resolve(target, gesture, drafting)`: what `gesture` on `target` does, if anything. While a group is being drawn
/// up (`drafting`) the deck is being chosen from, not edited, and a tap there is a vote: a quick second vote is two
/// votes, never the double-tap's removal, and nor is the pen's.
#[must_use]
pub fn resolve(target: MouseTarget, gesture: TouchGesture, drafting: bool) -> Option<MouseAction> {
    let removes = gesture == TouchGesture::DoubleTap || gesture == TouchGesture::PenButtonTap;
    if drafting && target == MouseTarget::Deck && removes {
        return Some(MouseAction::Select);
    }
    ALL.iter().find(|row| row.target == target && row.gesture == gesture).map(|row| row.action)
}

/// `picksUp(target, dx, dy, finger, scrolls)`: whether a drag that has crossed the slop by (`dx`, `dy`) picks a card
/// up on `target`. In the deck always, unless it `scrolls` (a phone's deck lying down); in the pool, or a deck that
/// scrolls, only when it runs more across than along: by [`PICK_UP_RATIO`] for a `finger`, level for a mouse.
#[must_use]
pub fn picks_up(target: MouseTarget, dx: f32, dy: f32, finger: bool, scrolls: bool) -> bool {
    (target != MouseTarget::Pool && !scrolls) || dx.abs() >= (if finger { PICK_UP_RATIO } else { 1.0 }) * dy.abs()
}
