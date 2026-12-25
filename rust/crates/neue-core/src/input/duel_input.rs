//! The mouse and the finger on the duel table, as data: ported from `core/input/DuelInput.kt`. A table pair beside
//! [`super::desk_mouse`] and [`super::desk_touch`], because a card on a duel table has verbs a deck's card does not
//! (summon, set, activate, target) and places a deck has no word for (a zone, a pile, the chain). The help dialog
//! renders both.
//!
//! Parity lane: `page-gestures`.

kotlin_enum! {
    /// `DuelTarget`: what the press is on, with the heading the help lists it under.
    pub enum DuelTarget {
        /// Your card, in the hand or on the field.
        MyCard = "MY_CARD",
        /// Their card.
        TheirCard = "THEIR_CARD",
        /// A deck, graveyard, banished pile or Extra Deck.
        Pile = "PILE",
        /// A card in an open pile.
        StripCard = "STRIP_CARD",
        /// The chain.
        Chain = "CHAIN",
        /// A player's name and life points.
        Seat = "SEAT",
        /// While attacking.
        Attacking = "ATTACKING",
        /// The phases.
        Phase = "PHASE",
        /// The table around them.
        Table = "TABLE",
        /// The microphone beside the command line.
        Mic = "MIC",
        /// Your dice, before turn 1.
        Dice = "DICE",
        /// Your die and coin, by your Extra Deck.
        Chance = "CHANCE",
    }
}

impl DuelTarget {
    /// `heading`: what the help lists the target's gestures under.
    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::MyCard => "Your card, in the hand or on the field",
            Self::TheirCard => "Their card",
            Self::Pile => "A deck, graveyard, banished pile or Extra Deck",
            Self::StripCard => "A card in an open pile",
            Self::Chain => "The chain",
            Self::Seat => "A player's name and life points",
            Self::Attacking => "While attacking",
            Self::Phase => "The phases",
            Self::Table => "The table around them",
            Self::Mic => "The microphone beside the command line",
            Self::Dice => "Your dice, before turn 1",
            Self::Chance => "Your die and coin, by your Extra Deck",
        }
    }
}

kotlin_enum! {
    /// `DuelInputAction`: what a gesture does.
    pub enum DuelInputAction {
        /// Read it.
        Inspect = "INSPECT",
        /// What the card would do by itself.
        DefaultVerb = "DEFAULT_VERB",
        /// Everything it can do, beside it.
        Verbs = "VERBS",
        /// Carried and put down.
        Move = "MOVE",
        /// In the selection, or out of it.
        AddToSelection = "ADD_TO_SELECTION",
        /// Pointed at for the other player.
        Ping = "PING",
        /// The pile laid open.
        OpenPile = "OPEN_PILE",
        /// The newest link resolves.
        Resolve = "RESOLVE",
        /// The chain cleared.
        ClearChain = "CLEAR_CHAIN",
        /// The life points' pad.
        LpPad = "LP_PAD",
        /// To that phase.
        GoPhase = "GO_PHASE",
        /// A box round several.
        Marquee = "MARQUEE",
        /// The command line.
        Command = "COMMAND",
        /// Nothing selected.
        ClearSelection = "CLEAR_SELECTION",
        /// Declare the attack waiting: on their monster, or directly on their life points or hand (1.0.86).
        Attack = "ATTACK",
        /// Put the waiting attack away.
        CancelAttack = "CANCEL_ATTACK",
        /// Listen while held, and send what was said when let go (1.0.87, as holding M).
        Speak = "SPEAK",
        /// Throw the opening roll's dice onto the field (1.0.87).
        Throw = "THROW",
        /// Put the die or the coin back beside the Extra Deck (1.1.9).
        Stow = "STOW",
    }
}

/// `DuelBinding`: one row of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuelBinding {
    /// What the press is on.
    pub target: DuelTarget,
    /// The words of the gesture, as the help prints them.
    pub gesture: &'static str,
    /// What it does.
    pub action: DuelInputAction,
    /// What the help says it does.
    pub description: &'static str,
}

/// A row of a table.
const fn bind(
    target: DuelTarget,
    gesture: &'static str,
    action: DuelInputAction,
    description: &'static str,
) -> DuelBinding {
    DuelBinding { target, gesture, action, description }
}

/// `DuelMouse.all`: the mouse's table, in Kotlin's order.
pub static MOUSE: &[DuelBinding] = &[
    bind(
        DuelTarget::MyCard,
        "Click",
        DuelInputAction::Inspect,
        "Select it: what it can do stands beside it, and the inspector reads it",
    ),
    bind(
        DuelTarget::MyCard,
        "Right-click",
        DuelInputAction::DefaultVerb,
        "The default action: summon, activate, set, flip summon; in the Battle Phase, attack with it",
    ),
    bind(DuelTarget::MyCard, "Double-click", DuelInputAction::DefaultVerb, "The default action, as a right-click"),
    bind(
        DuelTarget::MyCard,
        "Drag",
        DuelInputAction::Move,
        "Put it anywhere; onto a monster attaches it — in the Battle Phase onto theirs attacks it, onto their hand or life points attacks directly; a Trap from your hand onto the Spell & Trap row is Set, and Alt sets any card; Shift puts it under a pile",
    ),
    bind(DuelTarget::MyCard, "Hold", DuelInputAction::Verbs, "Every verb for it, beside it"),
    bind(
        DuelTarget::MyCard,
        "Ctrl click",
        DuelInputAction::AddToSelection,
        "Put it in the selection, or take it out: each card gets its number, and one key, verb or drag then moves them all, as one undo",
    ),
    bind(
        DuelTarget::MyCard,
        "Shift click",
        DuelInputAction::AddToSelection,
        "Select a run: every card from the last one picked to this one, in one hand, pile or row",
    ),
    bind(DuelTarget::MyCard, "Alt click", DuelInputAction::Ping, "Point at it for the other player"),
    bind(DuelTarget::TheirCard, "Click", DuelInputAction::Inspect, "Select it and read it; Target stands beside it"),
    bind(DuelTarget::TheirCard, "Right-click", DuelInputAction::DefaultVerb, "Target it: an arrow both players see"),
    bind(DuelTarget::TheirCard, "Drag", DuelInputAction::Move, "Take control of it, or send it somewhere"),
    bind(DuelTarget::TheirCard, "Hold", DuelInputAction::Verbs, "Every verb for it"),
    bind(DuelTarget::TheirCard, "Alt click", DuelInputAction::Ping, "Point at it"),
    bind(
        DuelTarget::TheirCard,
        "Ctrl click",
        DuelInputAction::AddToSelection,
        "Put it in the selection with others: target each, or send them all away at once",
    ),
    bind(
        DuelTarget::Pile,
        "Click",
        DuelInputAction::OpenPile,
        "Open it over the field, in rows; a press outside closes it",
    ),
    bind(DuelTarget::Pile, "Right-click", DuelInputAction::DefaultVerb, "The deck draws a card; any other pile opens"),
    bind(DuelTarget::Pile, "Drag", DuelInputAction::Move, "Take its top card"),
    bind(DuelTarget::Pile, "Alt click", DuelInputAction::Ping, "Point at it"),
    bind(DuelTarget::StripCard, "Click", DuelInputAction::Inspect, "Read it"),
    bind(
        DuelTarget::StripCard,
        "Right-click",
        DuelInputAction::DefaultVerb,
        "From the deck to the hand; from your GY, activate; from theirs, target it",
    ),
    bind(
        DuelTarget::StripCard,
        "Drag",
        DuelInputAction::Move,
        "Take it out of the pile: the pile steps aside and closes",
    ),
    bind(DuelTarget::StripCard, "Hold", DuelInputAction::Verbs, "Every verb for it"),
    bind(
        DuelTarget::StripCard,
        "Ctrl click",
        DuelInputAction::AddToSelection,
        "Select it with others — open the GY, pick, open the banished pile, pick: the selection keeps them all",
    ),
    bind(
        DuelTarget::StripCard,
        "Shift click",
        DuelInputAction::AddToSelection,
        "Select a run of the pile, from the last one picked",
    ),
    bind(DuelTarget::Chain, "Click", DuelInputAction::Resolve, "Resolve the newest link"),
    bind(DuelTarget::Chain, "Right-click", DuelInputAction::ClearChain, "Clear the chain"),
    bind(DuelTarget::Seat, "Click", DuelInputAction::LpPad, "Change life points"),
    bind(
        DuelTarget::Phase,
        "Click",
        DuelInputAction::GoPhase,
        "Go to that phase, or end the turn; where the column is short, Next phase, and the phase's name lists them all",
    ),
    bind(DuelTarget::Table, "Click", DuelInputAction::ClearSelection, "Select nothing"),
    bind(DuelTarget::Table, "Drag", DuelInputAction::Marquee, "Select every card the box touches"),
    bind(DuelTarget::Table, "Right-click", DuelInputAction::Command, "The command line"),
    bind(
        DuelTarget::Attacking,
        "Click",
        DuelInputAction::Attack,
        "Their monster: attack it; their life points or hand: attack directly",
    ),
    bind(
        DuelTarget::Attacking,
        "Right-click",
        DuelInputAction::CancelAttack,
        "Stop attacking; so do Esc and any other verb",
    ),
    bind(
        DuelTarget::Mic,
        "Hold",
        DuelInputAction::Speak,
        "Speak a command while held; let go to see it, then Enter makes it — as holding M",
    ),
    bind(
        DuelTarget::Dice,
        "Drag",
        DuelInputAction::Throw,
        "Pick both up and throw them onto your field: let go while moving and they fly as fast as your hand",
    ),
    bind(DuelTarget::Dice, "Click", DuelInputAction::Throw, "Toss them onto the field with a fling of their own"),
    bind(
        DuelTarget::Chance,
        "Drag",
        DuelInputAction::Throw,
        "Pick it up and throw it: the die rolls, the coin flips, as fast as your hand let go",
    ),
    bind(
        DuelTarget::Chance,
        "Click",
        DuelInputAction::Throw,
        "Roll the die or flip the coin onto the field; one lying out is thrown again from where it lies",
    ),
    bind(
        DuelTarget::Chance,
        "Double-click",
        DuelInputAction::Stow,
        "One lying out: put it back beside your Extra Deck",
    ),
    bind(
        DuelTarget::Chance,
        "Drag onto its home",
        DuelInputAction::Stow,
        "Carry it back onto its marks beside your Extra Deck: it goes home, thrown or not",
    ),
];

/// `DuelTouch.all`: the finger's table, in Kotlin's order.
pub static TOUCH: &[DuelBinding] = &[
    bind(
        DuelTarget::MyCard,
        "Tap",
        DuelInputAction::Inspect,
        "Select it: what it can do stands beside it, and the inspector reads it",
    ),
    bind(
        DuelTarget::MyCard,
        "Double-tap",
        DuelInputAction::DefaultVerb,
        "The default action: summon, activate, set, flip summon; in the Battle Phase, attack with it",
    ),
    bind(
        DuelTarget::MyCard,
        "Drag",
        DuelInputAction::Move,
        "Put it anywhere; onto a monster attaches it — in the Battle Phase onto theirs attacks it, onto their hand or life points attacks directly; a Trap from your hand onto the Spell & Trap row is Set",
    ),
    bind(
        DuelTarget::MyCard,
        "Press and hold",
        DuelInputAction::Verbs,
        "Every verb for it, beside it, Point among them — and select mode: each tap after it adds a card",
    ),
    bind(
        DuelTarget::MyCard,
        "Tap, after a press and hold",
        DuelInputAction::AddToSelection,
        "Put it in the selection, or take it out; the bar over your hand then moves them all",
    ),
    bind(DuelTarget::MyCard, "Hold, then Point", DuelInputAction::Ping, "Point at it for the other player"),
    bind(DuelTarget::TheirCard, "Tap", DuelInputAction::Inspect, "Read it in the inspector"),
    bind(DuelTarget::TheirCard, "Double-tap", DuelInputAction::DefaultVerb, "Target it"),
    bind(DuelTarget::TheirCard, "Drag", DuelInputAction::Move, "Take control of it, or send it somewhere"),
    bind(DuelTarget::TheirCard, "Press and hold", DuelInputAction::Verbs, "Every verb for it"),
    bind(DuelTarget::TheirCard, "Hold, then Point", DuelInputAction::Ping, "Point at it"),
    bind(
        DuelTarget::TheirCard,
        "Tap, after a press and hold",
        DuelInputAction::AddToSelection,
        "Put it in the selection with others",
    ),
    bind(DuelTarget::Pile, "Tap", DuelInputAction::OpenPile, "Open it over the field; a tap outside closes it"),
    bind(DuelTarget::Pile, "Double-tap", DuelInputAction::DefaultVerb, "The deck draws a card; any other pile opens"),
    bind(DuelTarget::Pile, "Drag", DuelInputAction::Move, "Take its top card"),
    bind(DuelTarget::Pile, "Press and hold", DuelInputAction::Ping, "Point at it"),
    bind(DuelTarget::StripCard, "Tap", DuelInputAction::Inspect, "Read it"),
    bind(
        DuelTarget::StripCard,
        "Double-tap",
        DuelInputAction::DefaultVerb,
        "From the deck to the hand; from your GY, activate; from theirs, target it",
    ),
    bind(
        DuelTarget::StripCard,
        "Drag",
        DuelInputAction::Move,
        "Take it out of the pile: the pile steps aside and closes",
    ),
    bind(DuelTarget::StripCard, "Press and hold", DuelInputAction::Verbs, "Every verb for it"),
    bind(
        DuelTarget::StripCard,
        "Tap, after a press and hold",
        DuelInputAction::AddToSelection,
        "Select it with others, across piles",
    ),
    bind(DuelTarget::Chain, "Tap", DuelInputAction::Resolve, "Resolve the newest link"),
    bind(DuelTarget::Chain, "Press and hold", DuelInputAction::ClearChain, "Clear the chain"),
    bind(DuelTarget::Seat, "Tap", DuelInputAction::LpPad, "Change life points"),
    bind(
        DuelTarget::Phase,
        "Tap",
        DuelInputAction::GoPhase,
        "Go to that phase, or end the turn; where the column is short, Next phase, and the phase's name lists them all",
    ),
    bind(DuelTarget::Table, "Tap", DuelInputAction::ClearSelection, "Select nothing"),
    bind(DuelTarget::Table, "Drag", DuelInputAction::Marquee, "Select every card the box touches"),
    bind(DuelTarget::Table, "Press and hold", DuelInputAction::Command, "The command line"),
    bind(
        DuelTarget::Attacking,
        "Tap",
        DuelInputAction::Attack,
        "Their monster: attack it; their life points or hand: attack directly",
    ),
    bind(
        DuelTarget::Attacking,
        "Tap Cancel, or Back",
        DuelInputAction::CancelAttack,
        "Stop attacking; so does any other verb",
    ),
    bind(
        DuelTarget::Mic,
        "Press and hold",
        DuelInputAction::Speak,
        "Speak a command while held; lift to see it, then confirm it",
    ),
    bind(
        DuelTarget::Dice,
        "Drag",
        DuelInputAction::Throw,
        "Pick both up and throw them onto your field: lift while moving and they fly as fast as your finger",
    ),
    bind(DuelTarget::Dice, "Tap", DuelInputAction::Throw, "Toss them onto the field with a fling of their own"),
    bind(
        DuelTarget::Chance,
        "Drag",
        DuelInputAction::Throw,
        "Pick it up and throw it: the die rolls, the coin flips, as fast as your finger let go",
    ),
    bind(
        DuelTarget::Chance,
        "Tap",
        DuelInputAction::Throw,
        "Roll the die or flip the coin onto the field; one lying out is thrown again from where it lies",
    ),
    bind(DuelTarget::Chance, "Double-tap", DuelInputAction::Stow, "One lying out: put it back beside your Extra Deck"),
    bind(
        DuelTarget::Chance,
        "Drag onto its home",
        DuelInputAction::Stow,
        "Carry it back onto its marks beside your Extra Deck: it goes home, thrown or not",
    ),
];
