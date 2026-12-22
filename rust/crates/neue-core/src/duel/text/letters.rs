//! `core/duel/text/DuelLetters.kt`: the duel's verb letters, one list: a letter typed before a coordinate is a verb
//! (`s h2 m3`), and the same letter is that verb's key.
//!
//! Parity lane: `duel-vocabulary`.

use crate::duel::verbs::DuelVerb;
use crate::input::desk_shortcuts::DeskAction;

/// `DuelLetters.Letter`: the verb it types, the key that runs it (none for a letter typed only), and completion's words
/// for it as a key, given only for the keys' single letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Letter {
    pub letter: &'static str,
    pub verb: DuelVerb,
    pub key: Option<DeskAction>,
    pub hint: Option<&'static str>,
}

impl Letter {
    /// `twoLetter`: a Shift or Alt key spelled out.
    #[must_use]
    pub fn two_letter(&self) -> bool {
        self.letter.len() == 2
    }
}

const fn row(letter: &'static str, verb: DuelVerb, key: DeskAction, hint: &'static str) -> Letter {
    Letter { letter, verb, key: Some(key), hint: Some(hint) }
}

const fn shifted(letter: &'static str, verb: DuelVerb, key: DeskAction) -> Letter {
    Letter { letter, verb, key: Some(key), hint: None }
}

/// `ROWS`: every letter, in the order the line lists them. `m` is typed only: the key M is held to speak.
pub const ROWS: &[Letter] = &[
    row("a", DuelVerb::Activate, DeskAction::DuelActivate, "Activate"),
    row("s", DuelVerb::Summon, DeskAction::DuelSummon, "Summon"),
    row("e", DuelVerb::Set, DeskAction::DuelSet, "Set"),
    row("p", DuelVerb::Position, DeskAction::DuelPosition, "Position"),
    row("f", DuelVerb::Flip, DeskAction::DuelFlip, "Flip"),
    row("g", DuelVerb::Grave, DeskAction::DuelGrave, "Send to the GY"),
    row("b", DuelVerb::Banish, DeskAction::DuelBanish, "Banish"),
    row("h", DuelVerb::Hand, DeskAction::DuelHand, "To the hand"),
    row("k", DuelVerb::DeckTop, DeskAction::DuelDeckTop, "To the top of the Deck"),
    row("x", DuelVerb::Extra, DeskAction::DuelExtra, "To the Extra Deck"),
    row("o", DuelVerb::Attach, DeskAction::DuelAttach, "Attach"),
    row("r", DuelVerb::Reveal, DeskAction::DuelReveal, "Reveal"),
    row("c", DuelVerb::CounterUp, DeskAction::DuelCounterUp, "A counter"),
    row("t", DuelVerb::Target, DeskAction::DuelTarget, "Target"),
    // The word is `shortcut`, never `use`, which stays Activate.
    row("u", DuelVerb::Shortcut, DeskAction::DuelShortcut, "Shortcut"),
    Letter { letter: "m", verb: DuelVerb::Move, key: None, hint: None },
    shifted("bd", DuelVerb::BanishDown, DeskAction::DuelBanishDown),
    shifted("kb", DuelVerb::DeckBottom, DeskAction::DuelDeckBottom),
    shifted("ks", DuelVerb::DeckShuffle, DeskAction::DuelDeckShuffle),
    shifted("cd", DuelVerb::CounterDown, DeskAction::DuelCounterDown),
];

/// `WORDS[letter]`: the letter as the line's verb word.
#[must_use]
pub fn verb(letter: &str) -> Option<DuelVerb> {
    ROWS.iter().find(|r| r.letter == letter).map(|r| r.verb)
}

/// `letter in LETTERS`: a one- or two-letter verb, a verb only before a coordinate.
#[must_use]
pub fn is_letter(word: &str) -> bool {
    verb(word).is_some()
}

/// `KEY_HINTS`: completion's key letters with its own words: the single letters that are a key.
#[must_use]
pub fn key_hints() -> Vec<(&'static str, &'static str)> {
    let single = ROWS.iter().filter(|r| !r.two_letter() && r.key.is_some());
    single.filter_map(|r| r.hint.map(|h| (r.letter, h))).collect()
}

/// `KEYS`: every verb's key: the letters' keys, then the verbs that have a key and no letter, Shift S and Shift A.
#[must_use]
pub fn keys() -> Vec<(DuelVerb, DeskAction)> {
    let mut out: Vec<_> = ROWS.iter().filter_map(|r| r.key.map(|k| (r.verb, k))).collect();
    out.push((DuelVerb::Special, DeskAction::DuelSpecial));
    out.push((DuelVerb::Attack, DeskAction::DuelAttack));
    out
}
