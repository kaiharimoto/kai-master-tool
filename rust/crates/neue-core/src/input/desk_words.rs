//! The hints the builder writes into its own empty places, in the words of the hand in front of it: ported from
//! `core/input/DeskWords.kt`.
//!
//! Each is a function of whether the hand is a finger, so a finger is never told to click, point, hover or press a
//! key, and every gesture word is one the finger's table has.
//!
//! Parity lane: `desk-words`.

/// `TOUCH_INTRO`: the first-run note on a tablet, the three things a finger does to a card.
pub const TOUCH_INTRO: &str = "Tap reads a card. Double-tap adds it, or takes it out. Press and hold opens it large.";

/// `TOUCH_FOOTER`: what the help says of the rest: pinch, zen, and how to learn a button's name.
pub const TOUCH_FOOTER: &str = concat!(
    "Pinch in to see the whole deck smaller; pinch out to fit it again, and out once more ",
    "to hide the pool and the card's details. With the groups on, slide two fingers up or down to set the gaps ",
    "between them. In deep zen a pinch breaks the deck into its groups and sets their gaps. ",
    "Hold any button to read its name.",
);

/// `PHONE_POOL_DRAG`: the pool's drag on a phone upright.
pub const PHONE_POOL_DRAG: &str = "Hold, then drag up onto the deck";

/// `inspectorEmpty`: the empty inspector.
#[must_use]
pub fn inspector_empty(touch: bool) -> &'static str {
    if touch {
        "Tap a card to read it here. Press and hold one to open it large."
    } else {
        "Point at a card to read it. Click one to keep it here. Hold the button down on one to open it large."
    }
}

/// `emptySection`: an empty extra or side deck, and how a card gets there. `quick_add_lands_here` is whether the
/// pool's quick add lands here: the side deck with the pool's Side switch on, or the main and extra decks with it off.
#[must_use]
pub fn empty_section(touch: bool, quick_add_lands_here: bool) -> &'static str {
    match (touch, quick_add_lands_here) {
        (true, false) => "Press and hold a card in the pool for the side deck, or drag it here",
        (true, true) => "Double-tap a card in the pool, or drag it here",
        (false, false) => "Shift right-click a card in the pool, or drag it here",
        (false, true) => "Right-click a card in the pool, or drag it here",
    }
}

/// `groupsHelp`: the Groups panel's own line, how a group is looked at alone and where the rest is.
#[must_use]
pub fn groups_help(touch: bool) -> &'static str {
    if touch {
        "Tap a colour square to see that group alone. Press and hold a group for the rest."
    } else {
        "Click a colour square to see that group alone. Right-click a group for the rest."
    }
}

/// `poolDrag`: how a card goes from the pool to the deck by dragging. On a phone upright the deck stands over the pool
/// and the drag runs up; elsewhere it runs across.
#[must_use]
pub fn pool_drag(phone_upright: bool) -> &'static str {
    if phone_upright { PHONE_POOL_DRAG } else { "Drag it across onto the deck; up and down scrolls the pool" }
}

/// `touchSentences`: every sentence written for a finger, for the test that holds their words.
#[must_use]
pub fn touch_sentences() -> Vec<&'static str> {
    vec![
        TOUCH_INTRO,
        TOUCH_FOOTER,
        inspector_empty(true),
        empty_section(true, true),
        empty_section(true, false),
        groups_help(true),
        pool_drag(true),
        pool_drag(false),
    ]
}
