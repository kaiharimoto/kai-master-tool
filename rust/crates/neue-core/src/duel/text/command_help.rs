//! What the help says of Command mode, the duel played by typing and by voice: ported from `core/duel/text/CommandHelp.kt`.
//!
//! Kotlin reads its letters, its examples and its phrases off the tables that do the work (`DuelLetters`, `DuelCommand`,
//! `DuelSpeech`), which come with the duel; until they do these are those tables' rows, held to Kotlin's by the lane.
//!
//! Parity lane: `command-help`.

use crate::input::desk_shortcuts::{self, DeskAction, DeskShortcut};

/// `CommandHelp.Row`: what to type or press on the left, what it means on the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// What to type or press.
    pub left: &'static str,
    /// What it means.
    pub right: &'static str,
}

const fn row(left: &'static str, right: &'static str) -> Row {
    Row { left, right }
}

/// `notation`: the coordinates, from the viewer's side.
pub static NOTATION: &[Row] = &[
    row("h1 h2 …", "Your hand, left to right"),
    row("m1 – m5", "Your Monster Zones"),
    row("s1 – s5", "Your Spell & Trap Zones"),
    row("e1 e2", "The Extra Monster Zones, left and right"),
    row("fz", "Your Field Zone"),
    row("gy ban ex dk", "Your GY, banished cards, Extra Deck and Deck"),
    row("gy3", "The third card from the top of your GY"),
    row("om3 os2 oh4 ogy", "Theirs: the same with an o in front"),
];

/// `letters`: the verb keys' letters, which are the line's verbs before a coordinate.
pub static LETTERS: &[Row] = &[
    row("a", "Activate"),
    row("b", "Banish"),
    row("c", "Add a counter"),
    row("e", "Set"),
    row("f", "Flip"),
    row("g", "Send to GY"),
    row("h", "To hand"),
    row("k", "To top of Deck"),
    row("m", "Move"),
    row("o", "Attach as material"),
    row("p", "Change position"),
    row("r", "Reveal"),
    row("s", "Summon"),
    row("t", "Target"),
    row("u", "Shortcut"),
    row("x", "To Extra Deck"),
    row("bd", "Banish face-down"),
    row("cd", "Remove a counter"),
    row("kb", "To bottom of Deck"),
    row("ks", "Shuffle into Deck"),
];

/// `examples`: lines to type.
pub static EXAMPLES: &[Row] = &[
    row("s h2 m3", "Summon the second card in your hand to Monster Zone 3"),
    row("e h4 s2", "Set the fourth card in your hand in Spell & Trap Zone 2"),
    row("a s1", "Activate the card in Spell & Trap Zone 1"),
    row("a m3 om1", "Your M3 attacks their M1 (in the Battle Phase)"),
    row("attack m3 direct", "A direct attack"),
    row("g om3", "Send their M3 to the GY"),
    row("b gy2", "Banish the second card of your GY"),
    row("o h4 m3", "Attach h4 to your M3 as material"),
    row("t om2", "Target their M2"),
    row("target om2 with s1", "Target their M2 with your S1"),
    row("counter m3 +2", "Two counters on your M3"),
    row("detach m3", "Detach a material from your M3"),
    row("s h2 m3; bp", "Two moves, made in order"),
    row("open ogy", "Lay their GY open"),
    row("close", "Close the open pile"),
    row("read om2", "Read their M2 in the inspector"),
    row("?m3", "Ask what is in M3"),
    row("hand", "Ask what is in your hand"),
    row("field", "Ask what is on your field"),
    row("their field", "Ask what is on theirs"),
    row("gy", "Ask what is in your GY"),
    row("lp", "Ask the life points"),
    row("chain", "Ask what is on the chain"),
    row("no response", "Tell Ai you do not respond"),
    row("your move", "Hand Ai the move"),
    row("pass", "Let the chain resolve"),
    row("swap", "Sit at the other seat"),
    row("undo", "Take the last move back"),
    row("discard random", "Discard a card from your hand at random"),
    row("random oh to gy", "Send a card of their hand to the GY at random"),
    row("banish random ex down", "Banish a card of your Extra Deck face-down at random"),
    row("random h2 h4 kb", "Those cards to the bottom of the Deck in a random order"),
    row("ks h1", "Shuffle h1 into the Deck (Alt K)"),
    row("resolve all", "Resolve the whole chain, newest link first (Shift Q)"),
    row("negate 2", "Negate Chain Link 2: it stays, and an activated Spell or Trap goes to the GY"),
    row("g gy1 h2 ban1", "One verb, several cards: all three to the GY, one undo"),
    row("k gy1 gy3", "On top of the Deck, top first: gy1 the new top card, gy3 under it"),
    row("kb gy1 gy3", "On the bottom, top first: gy3 the bottom card, gy1 just above it"),
    row("t om1 om2", "An arrow to each of their cards"),
    row("u h2", "Shortcut: the card's written effect does its moves, asking each choice (U)"),
    row("u h2 e2", "Its second effect, by id; or by its short name, “u h2 search”"),
    row("u h2 search", "The effect called Search"),
    row("u gy1 e2 target=om1", "With the choice given: target their M1 (also pick=, zone=, option=, declare=)"),
    row("resolve by shortcut", "The newest chain link resolves as written"),
    row("resolve all by shortcut", "The whole chain: the written links as written, the rest by hand"),
];

/// `spoken`: phrases to say, holding M, and the line each becomes.
pub static SPOKEN: &[Row] = &[
    row("“Summon h2 to m3”", "summon h2 to m3"),
    row("“Summon Ash Blossom to monster three”", "summon ash blossom to m3"),
    row("“Set hand four to spell two”", "set h4 to s2"),
    row("“Go to battle”", "bp"),
    row("“My monster three attacks their monster one”", "m3 attacks om1"),
    row("“Attack directly with monster two”", "attack direct with m2"),
    row("“Yes”", "yes"),
    row("“Scratch that”", "scratch that"),
    row("“No response”", "no response"),
    row("“What's on their field”", "their field"),
    row("“Life points”", "lp"),
    row("“End turn”", "end"),
];

/// `keys`: the Spotlight's own keys, while it is open.
pub static KEYS: &[Row] = &[
    row("↑ ↓", "Choose a row; on an empty box, the lines made before"),
    row("Enter", "Make it, and close the box"),
    row("Shift Enter", "Make it, and keep typing"),
    row("Tab", "Take the chosen row into the line"),
    row("1 2 3", "Pick a “did you mean”"),
    row("Ctrl Enter", "Say the words in the chat instead"),
    row("Esc", "Close the box"),
];

/// `opening`: the window's keys that open the box or listen, from the table itself.
pub fn opening() -> impl Iterator<Item = &'static DeskShortcut> {
    desk_shortcuts::ALL.iter().filter(|row| matches!(row.action, DeskAction::DuelCommand | DeskAction::DuelVoice))
}
