//! `core/duel/text/DuelCoverage.kt`: everything a mouse does on the duel's table, and the words that do it. A new gesture
//! is not done until it can be typed.
//!
//! Parity lane: `duel-vocabulary`.

use crate::duel::verbs::DuelVerb;

/// `DuelCoverage.Row`: what the mouse does, the words, the verb or the drop it covers, and what the table must hold for
/// the words to apply (nothing: a two-seat table in the turn player's Battle Phase).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Row {
    pub gesture: &'static str,
    pub typed: &'static str,
    pub verb: Option<DuelVerb>,
    pub intent: Option<&'static str>,
    pub needs: &'static str,
}

/// `NEEDS_CHAIN`.
pub const NEEDS_CHAIN: &str = "chain";
/// `NEEDS_PROPOSAL`.
pub const NEEDS_PROPOSAL: &str = "proposal";
/// `NEEDS_OPENING`: before turn 1, the opening roll to throw.
pub const NEEDS_OPENING: &str = "opening";
/// `NEEDS_CHOICE`: before turn 1, the roll won by the seat typing.
pub const NEEDS_CHOICE: &str = "choice";
/// `NEEDS_CHANCE`: the seat's die out on the table.
pub const NEEDS_CHANCE: &str = "chance";

/// `INTENTS`: the drop intents, by the kind of place then what a drop does there.
pub const INTENTS: [&str; 19] = [
    "zone.place",
    "zone.set",
    "zone.set-trap",
    "zone.move",
    "zone.attack",
    "zone.attach",
    "pile.gy",
    "pile.banish",
    "pile.banish-down",
    "pile.deck-top",
    "pile.deck-bottom",
    "pile.extra",
    "pile.hand",
    "hand.to",
    "hand.reorder",
    "hand.draw",
    "hand.direct",
    "chain",
    "score",
];

const fn row(gesture: &'static str, typed: &'static str) -> Row {
    Row { gesture, typed, verb: None, intent: None, needs: "" }
}

const fn verb(gesture: &'static str, typed: &'static str, verb: DuelVerb) -> Row {
    Row { verb: Some(verb), ..row(gesture, typed) }
}

const fn drop(gesture: &'static str, typed: &'static str, intent: &'static str) -> Row {
    Row { intent: Some(intent), ..row(gesture, typed) }
}

const fn when(gesture: &'static str, typed: &'static str, needs: &'static str) -> Row {
    Row { needs, ..row(gesture, typed) }
}

/// `ROWS`.
pub const ROWS: &[Row] = &[
    // the verbs: a right-click's menu, the verb strip, a key on the card.
    verb("Space / double-click: the default action", "do h1", DuelVerb::Default),
    verb("A: activate", "a s1", DuelVerb::Activate),
    verb("S: summon", "s h1 m3", DuelVerb::Summon),
    verb("Shift S: Special Summon", "ss gy1 m4", DuelVerb::Special),
    verb("E: set", "e h3 s3", DuelVerb::Set),
    verb("P: change position", "p m1", DuelVerb::Position),
    verb("F: flip", "f m1", DuelVerb::Flip),
    verb("G: send to the GY", "g om1", DuelVerb::Grave),
    verb("B: banish", "b gy1", DuelVerb::Banish),
    verb("Shift B: banish face-down", "bd h1", DuelVerb::BanishDown),
    verb("H: to the hand", "h gy1", DuelVerb::Hand),
    verb("K: to the top of the Deck", "k h1", DuelVerb::DeckTop),
    verb("Shift K: to the bottom of the Deck", "kb h1", DuelVerb::DeckBottom),
    verb("Alt K: shuffled into the Deck", "ks h1", DuelVerb::DeckShuffle),
    verb("X: to the Extra Deck", "x e1", DuelVerb::Extra),
    verb("O, then a click on the host: attach", "o h1 m1", DuelVerb::Attach),
    verb("A material's Detach", "detach m1", DuelVerb::Detach),
    verb("R: reveal", "r h1", DuelVerb::Reveal),
    verb("C: a counter", "c m1", DuelVerb::CounterUp),
    verb("Shift C: a counter off", "cd m1", DuelVerb::CounterDown),
    verb("T: target", "t om1", DuelVerb::Target),
    verb("Place (as a Continuous Spell)", "place h3 in s4", DuelVerb::Place),
    verb("Drag from zone to zone", "move m1 to m5", DuelVerb::Move),
    verb("Shift A, then a click on their monster: attack", "a m1 om1", DuelVerb::Attack),
    verb("U: Shortcut, the written effect does its moves", "u h1", DuelVerb::Shortcut),
    // the Shortcut window (Phase D §5¾.10): each of its gestures, typed as the line gives the same answers.
    row("Shortcut window: a row of Which Shortcut, a click or its digit", "u h1 e2"),
    row("Shortcut window: a lit card clicked, or its digit, or Space on it", "u h1 pick=gy1"),
    row("Shortcut window: a target clicked on the field, in a GY or banished", "u h1 target=om1,ogy1"),
    row("Shortcut window: a lit zone clicked, or its number key", "u h1 zone=m3"),
    row("Shortcut window: a position chip, or A, D or E", "u h1 zone=m3 pos=def"),
    row("Shortcut window: Yes or No, or Y or N", "u h1 option=yes"),
    row("Shortcut window: an option's row, or its digit", "u h1 option=2"),
    row("Shortcut window: the waiting triggers' order, dragged or by Alt \u{2191}\u{2193}", "u h1 order=2,1"),
    row("Shortcut window: a name declared, from the search", "u h1 declare=Gatekeeper Vell"),
    // drops: where a carried card is let go.
    drop("Drop on an empty Monster Zone", "h1 to m3", "zone.place"),
    drop("Alt-drop on an empty zone: set", "e h1 m3", "zone.set"),
    drop("Drop a Trap from the hand on the Spell & Trap row: set", "e h3 s3", "zone.set-trap"),
    drop("Drop a card on the field into another zone", "m m1 m4", "zone.move"),
    drop("Battle Phase: drop on their monster", "m1 attacks om1", "zone.attack"),
    drop("Drop on a monster: attach", "attach h1 to m1", "zone.attach"),
    drop("Drop on the GY", "h1 to gy", "pile.gy"),
    drop("Drop on the banished pile", "h1 to ban", "pile.banish"),
    drop("Alt-drop on the banished pile", "bfd h1", "pile.banish-down"),
    drop("Drop on the Deck", "h1 to dk", "pile.deck-top"),
    drop("Shift-drop on the Deck: its bottom", "h1 to deck bottom", "pile.deck-bottom"),
    drop("Drop on the Extra Deck", "e1 to ex", "pile.extra"),
    drop("Drop on the hand's pile", "gy1 to hand", "pile.hand"),
    drop("Drop into the hand", "om1 to hand", "hand.to"),
    drop("Drag within the hand", "move h2 to h1", "hand.reorder"),
    drop("Drag the Deck's top card to the hand: draw", "draw", "hand.draw"),
    drop("Battle Phase: drop on their hand", "m1 attacks directly", "hand.direct"),
    drop("Drop on the chain well: activate", "chain h4", "chain"),
    drop("Battle Phase: drop on their life points", "a m1 direct", "score"),
    // the rest of the table.
    when("A press on the chain well: resolve", "resolve", NEEDS_CHAIN),
    when("A right-click on the chain well: clear", "clear chain", NEEDS_CHAIN),
    when("Resolve, keeping the card on the field", "resolve keep", NEEDS_CHAIN),
    // the chain by keys (1.0.90).
    when("Shift Q: resolve the whole chain", "resolve all", NEEDS_CHAIN),
    when("Enter on a link in the chain well: Negate", "negate 1", NEEDS_CHAIN),
    when("Y with no Ai at the table: No response", "pass", NEEDS_CHAIN),
    // Shortcut's chain (Phase D §5½).
    when("Enter on a link: Resolve as written", "resolve by shortcut", NEEDS_CHAIN),
    when("Shift Q, then U: the whole chain as written", "resolve all by shortcut", NEEDS_CHAIN),
    // several cards, one move (1.0.90).
    row("Ctrl-click several, then G", "g h1 h2"),
    row("Ctrl-click across the GY and the hand, then B", "b gy1 h3"),
    row("Several onto the Deck in the order chosen, top first", "k h1 h2"),
    row("Several to the bottom of the Deck, in order", "kb h1 h2"),
    row("Several onto the Deck in a random order", "random h1 h2 kb"),
    row("Several shuffled into the Deck", "ks h1 h2"),
    row("Ctrl-click their cards, then T: an arrow to each", "t om1 os1"),
    row("An effect where it stands: a link", "link m1"),
    row("The LP pad", "lp o -1000"),
    row("Your life points", "lp -500"),
    row("Open a pile", "open ogy"),
    row("Close the open pile", "close"),
    row("The phase column", "m2"),
    row("Next phase", "next"),
    row("End the turn", "end"),
    when("Accept their ask", "accept", NEEDS_PROPOSAL),
    when("Decline their ask", "decline", NEEDS_PROPOSAL),
    row("Ai: No response", "no response"),
    row("Ai: Over to you", "over to you"),
    row("Ai: Your move", "your move"),
    row("Ai: Done responding", "done"),
    row("Ai: Don't wait", "don't wait"),
    row("Ai: Catch up", "catch up"),
    row("Ai: Respond", "respond"),
    row("Sit at the other seat", "swap"),
    row("Undo", "undo"),
    row("Redo", "redo"),
    row("Counters by the handful", "counter m1 +2"),
    row("An arrow from a card", "target om1 with s1"),
    row("Read a card in the inspector", "read om1"),
    row("A card's words", "?m1"),
    row("Draw a card", "d"),
    row("Shuffle", "shuffle"),
    row("Click or throw your coin, by your Extra Deck", "coin"),
    row("Click or throw your die, by your Extra Deck", "dice"),
    when("Drag your die or coin onto its home, or double-click it: put it back (Alt R, both)", "stow", NEEDS_CHANCE),
    row("A token", "token m5"),
    row("Thinking", "think"),
    row("Say", "say ok?"),
    row("Several moves", "s h1 m3; t om1"),
    // the opening roll (1.0.87).
    when("Drag your dice and throw them onto the field", "roll", NEEDS_OPENING),
    when("The winner's Go first", "go first", NEEDS_CHOICE),
    when("The winner's Go second", "second", NEEDS_CHOICE),
];

/// `forVerb(verb)`: the first row that covers it.
#[must_use]
pub fn for_verb(verb: DuelVerb) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.verb == Some(verb))
}

/// `forIntent(intent)`: the first row that covers it.
#[must_use]
pub fn for_intent(intent: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.intent == Some(intent))
}
