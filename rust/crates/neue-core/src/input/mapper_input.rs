//! The mouse and the finger on Gameplay Mapper, as data: ported from `core/input/MapperInput.kt`. A table pair
//! beside [`super::desk_mouse`] and [`super::desk_touch`], because a board is read and replayed, never moved. The
//! help dialog renders both.
//!
//! Parity lane: `page-gestures`.

kotlin_enum! {
    /// `MapperTarget`: what the press is on, with the heading the help lists it under.
    pub enum MapperTarget {
        /// A board in the library.
        Board = "BOARD",
        /// A line to a board.
        Line = "LINE",
        /// A starter in the table.
        Starter = "STARTER",
        /// A trait's weight.
        Weight = "WEIGHT",
        /// A share of hands.
        Share = "SHARE",
        /// A card on a board.
        Card = "CARD",
        /// A network on the training ladder.
        Version = "VERSION",
    }
}

impl MapperTarget {
    /// `heading`: what the help lists the target's gestures under.
    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::Board => "A board in the library",
            Self::Line => "A line to a board",
            Self::Starter => "A starter in the table",
            Self::Weight => "A trait's weight",
            Self::Share => "A share of hands",
            Self::Card => "A card on a board",
            Self::Version => "A network on the training ladder",
        }
    }
}

kotlin_enum! {
    /// `MapperAction`: what a gesture does.
    pub enum MapperAction {
        /// The board, or the starter, in the inspector.
        Inspect = "INSPECT",
        /// The line played again on the Duel page.
        Replay = "REPLAY",
        /// The weight set: more is better, less is better, or nothing.
        Weigh = "WEIGH",
        /// A filter from it: at least this much.
        Filter = "FILTER",
        /// The starter's boards listed in the library.
        ShowBoards = "SHOW_BOARDS",
        /// Only the boards with the card, or only the ones without it.
        CardRule = "CARD_RULE",
    }
}

/// `MapperBinding`: one row of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapperBinding {
    /// What the press is on.
    pub target: MapperTarget,
    /// The words of the gesture, as the help prints them.
    pub gesture: &'static str,
    /// What it does.
    pub action: MapperAction,
    /// What the help says it does.
    pub description: &'static str,
}

/// A row of a table.
const fn bind(
    target: MapperTarget,
    gesture: &'static str,
    action: MapperAction,
    description: &'static str,
) -> MapperBinding {
    MapperBinding { target, gesture, action, description }
}

/// `MapperMouse.all`: the mouse's table, in Kotlin's order.
pub static MOUSE: &[MapperBinding] = &[
    bind(
        MapperTarget::Board,
        "Click",
        MapperAction::Inspect,
        "Read it in the inspector: its cards, every trait, its lines",
    ),
    bind(MapperTarget::Board, "Double-click", MapperAction::Replay, "Play its cheapest line on the Duel page"),
    bind(MapperTarget::Line, "Click Play", MapperAction::Replay, "Play the line on the Duel page, step by step"),
    bind(
        MapperTarget::Starter,
        "Click",
        MapperAction::Inspect,
        "Read it: its boards, its odds, what it makes with a partner",
    ),
    bind(MapperTarget::Starter, "Double-click", MapperAction::ShowBoards, "Its boards in the library"),
    bind(MapperTarget::Weight, "Drag", MapperAction::Weigh, "More is better to the right, less to the left"),
    bind(MapperTarget::Share, "Click", MapperAction::Filter, "Boards with at least this much"),
    bind(MapperTarget::Card, "Right-click", MapperAction::CardRule, "Only boards with it, or only boards without it"),
    bind(MapperTarget::Version, "Click", MapperAction::Inspect, "Its gate verdict, with every number the gate read"),
];

/// `MapperTouch.all`: the finger's table, in Kotlin's order.
pub static TOUCH: &[MapperBinding] = &[
    bind(
        MapperTarget::Board,
        "Tap",
        MapperAction::Inspect,
        "Read it in the inspector: its cards, every trait, its lines",
    ),
    bind(MapperTarget::Board, "Double-tap", MapperAction::Replay, "Play its cheapest line on the Duel page"),
    bind(MapperTarget::Line, "Tap Play", MapperAction::Replay, "Play the line on the Duel page, step by step"),
    bind(
        MapperTarget::Starter,
        "Tap",
        MapperAction::Inspect,
        "Read it: its boards, its odds, what it makes with a partner",
    ),
    bind(MapperTarget::Starter, "Double-tap", MapperAction::ShowBoards, "Its boards in the library"),
    bind(MapperTarget::Weight, "Drag", MapperAction::Weigh, "More is better to the right, less to the left"),
    bind(MapperTarget::Share, "Tap", MapperAction::Filter, "Boards with at least this much"),
    bind(MapperTarget::Card, "Hold", MapperAction::CardRule, "Only boards with it, or only boards without it"),
    bind(MapperTarget::Version, "Tap", MapperAction::Inspect, "Its gate verdict, with every number the gate read"),
];
