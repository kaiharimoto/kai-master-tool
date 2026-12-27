//! `core/duel/text/DuelCommand.kt`: the duel's command line, in the words a player already says across a table. A slash
//! in front is allowed and ignored; table coordinates name a card by where it is, before any name; the duel's verb keys
//! are verbs before a coordinate; moves join with `;`; questions answer in words; and a name matches loosely, but only
//! among cards the player acting can see ([`super::lookup`]).
//!
//! What one move means is [`super::reader`]'s. A hidden card is reachable only by its coordinate, and only by the verbs
//! that do not need to know what it is.
//!
//! Parity lanes: `duel-command`, `duel-vocabulary`.

use std::rc::Rc;
use std::sync::LazyLock;

use crate::duel::Thrown;
use crate::duel::action::{DuelAction, Place};
use crate::duel::ai::cue::AiCue;
use crate::duel::rules;
use crate::duel::state::{CardInst, DuelState, PileKind};
use crate::duel::verbs::{DuelCatalog, DuelVerb};
use crate::duel::view::DuelSight;
use crate::kotlin::{self, regex::Regex};

use super::reader::Reader;
use super::shortcut_line::ShortcutAsk;
use super::{after, before, distinct, letters, lookup::past, pile_words};

/// `Parsed.Actions`: moves to commit as one group. `named` are the cards the line named by name, which the preview may
/// name though the table hides them; `whole` that `said` is the whole preview.
#[derive(Debug, Clone, Default)]
#[allow(missing_docs)]
pub struct Moves {
    pub actions: Vec<DuelAction>,
    pub said: String,
    pub named: Vec<i32>,
    pub whole: bool,
}

/// `DuelCommand.NO_CARD`: what a line that names a card nobody finds is refused with, before whose.
pub const NO_CARD: &str = "No card ";

/// `Parsed.Problem`: why not. `choices` are "Did you mean" names or coordinates, never a card the seat cannot see, and
/// `query` the words they replace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Problem {
    pub text: String,
    pub choices: Vec<String>,
    pub query: Option<String>,
}

/// `Parsed.Query`: a question about the table, answered through the asker's eyes; nothing moves.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Query {
    pub kind: QueryKind,
    pub theirs: bool,
    pub arg: String,
    pub uid: Option<i32>,
}

/// `Parsed.Ui`: something the table's chrome does rather than the table.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Ui {
    pub kind: UiKind,
    pub arg: String,
    pub cue: Option<AiCue>,
    pub uid: Option<i32>,
    pub seat: Option<i32>,
    pub pile: Option<PileKind>,
}

impl Ui {
    /// `Parsed.Ui(kind, arg)`.
    #[must_use]
    pub fn new(kind: UiKind, arg: &str) -> Self {
        Self { kind, arg: arg.to_string(), cue: None, uid: None, seat: None, pile: None }
    }
}

/// `DuelCommand.Parsed`: what a line asks of the table.
#[derive(Debug, Clone)]
pub enum Parsed {
    /// Moves to commit as one group.
    Actions(Moves),
    /// Why not.
    Problem(Problem),
    /// A house ruling to keep. Not an action on the table.
    Ruling {
        /// `code`: the card's passcode.
        code: Option<i32>,
        /// `card`: its name.
        card: Option<String>,
        /// `text`.
        text: String,
    },
    /// Several moves joined with `;`, each its own group, its cards bound when the line was read.
    Many {
        /// `parts`.
        parts: Vec<Moves>,
        /// `lines`.
        lines: Vec<String>,
    },
    /// A Shortcut: the engine makes it, so the caller runs it with its own chooser.
    Shortcut {
        /// `ask`.
        ask: ShortcutAsk,
        /// `said`.
        said: String,
    },
    /// A question.
    Query(Query),
    /// The table's chrome.
    Ui(Ui),
}

impl Parsed {
    /// `Parsed.Problem(text)`.
    #[must_use]
    pub fn problem(text: impl Into<String>) -> Self {
        Self::Problem(Problem { text: text.into(), ..Problem::default() })
    }
}

/// `DuelCommand.QueryKind`: what a question asks about. `Board` is both fields at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum QueryKind {
    Hand,
    Field,
    Board,
    Gy,
    Banished,
    Extra,
    Deck,
    Lp,
    Chain,
    Card,
    Turn,
}

/// `DuelCommand.UiKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum UiKind {
    Open,
    Close,
    Read,
    Cue,
    Swap,
    Undo,
    Redo,
}

/// `CUE_CATCH_UP`: a cue that is no [`AiCue`].
pub const CUE_CATCH_UP: &str = "catch up";
/// `CUE_RESPOND`.
pub const CUE_RESPOND: &str = "respond";

/// `EXAMPLES`: one example per thing the line can do. Kotlin's own, the nicknames of real cards among them.
pub const EXAMPLES: &[&str] = &[
    "draw",
    "draw 2",
    "mill 3",
    "shuffle",
    "ash to hand",
    "summon droll to m3",
    "set called by",
    "activate pot",
    "chain ash",
    "banish ash",
    "gy ash",
    "ash to deck bottom",
    "attach ash to zeus",
    "lp -1000",
    "lp opp /2",
    "lp =4000",
    "bp",
    "m2",
    "ep",
    "next",
    "end",
    "coin",
    "dice",
    "token",
    "look 3",
    "excavate 3",
    "resolve",
    "think",
    "say ok?",
    "place angelechy in s2",
    "move zeus to m4",
    "token atk 6500 def 8500 def",
    "resolve keep",
    "lock synchro only",
    "unlock 1",
    "ruling e4: no free zone, can't activate",
    "zeus attacks arias",
    "zeus attacks directly",
    "s h2 m3",
    "e h4 s2",
    "a s1",
    "a m3 om1",
    "attack m3 direct",
    "g om3",
    "b gy2",
    "o h4 m3",
    "t om2",
    "target om2 with s1",
    "counter m3 +2",
    "detach m3",
    "s h2 m3; bp",
    "open ogy",
    "close",
    "read om2",
    "?m3",
    "hand",
    "field",
    "their field",
    "gy",
    "lp",
    "chain",
    "no response",
    "your move",
    "pass",
    "swap",
    "undo",
    "discard random",
    "random oh to gy",
    "banish random ex down",
    "random h2 h4 kb",
    "ks h1",
    "resolve all",
    "negate 2",
    "g gy1 h2 ban1",
    "k gy1 gy3",
    "kb gy1 gy3",
    "t om1 om2",
    "u h2",
    "u h2 e2",
    "u h2 search",
    "u gy1 e2 target=om1",
    "resolve by shortcut",
    "resolve all by shortcut",
];

/// Heads whose words are free text: a `;` in them is theirs, not a join.
const FREE_TEXT: [&str; 6] = ["say", "chat", "note", "ruling", "rule", "lock"];

/// `verbWords` without the letters: every verb word the line knows.
const VERBS: &[(&str, DuelVerb)] = &[
    ("summon", DuelVerb::Summon),
    ("ns", DuelVerb::Summon),
    ("normal", DuelVerb::Summon),
    ("ss", DuelVerb::Special),
    ("special", DuelVerb::Special),
    ("set", DuelVerb::Set),
    ("mset", DuelVerb::Set),
    ("activate", DuelVerb::Activate),
    ("act", DuelVerb::Activate),
    ("chain", DuelVerb::Activate),
    ("use", DuelVerb::Activate),
    ("play", DuelVerb::Activate),
    ("flip", DuelVerb::Flip),
    ("pos", DuelVerb::Position),
    ("position", DuelVerb::Position),
    ("def", DuelVerb::Position),
    ("atk", DuelVerb::Position),
    ("gy", DuelVerb::Grave),
    ("grave", DuelVerb::Grave),
    ("send", DuelVerb::Grave),
    ("discard", DuelVerb::Grave),
    ("destroy", DuelVerb::Grave),
    ("tribute", DuelVerb::Grave),
    ("kill", DuelVerb::Grave),
    ("banish", DuelVerb::Banish),
    ("remove", DuelVerb::Banish),
    ("bfd", DuelVerb::BanishDown),
    ("add", DuelVerb::Hand),
    ("search", DuelVerb::Hand),
    ("bounce", DuelVerb::Hand),
    ("hand", DuelVerb::Hand),
    ("spin", DuelVerb::DeckShuffle),
    ("top", DuelVerb::DeckTop),
    ("bottom", DuelVerb::DeckBottom),
    ("extra", DuelVerb::Extra),
    ("attach", DuelVerb::Attach),
    ("overlay", DuelVerb::Attach),
    ("detach", DuelVerb::Detach),
    ("reveal", DuelVerb::Reveal),
    ("show", DuelVerb::Reveal),
    ("target", DuelVerb::Target),
    ("point", DuelVerb::Target),
    ("counter", DuelVerb::CounterUp),
    ("uncounter", DuelVerb::CounterDown),
    ("place", DuelVerb::Place),
    ("put", DuelVerb::Place),
    ("move", DuelVerb::Move),
    ("do", DuelVerb::Default),
    ("shortcut", DuelVerb::Shortcut),
];

/// `VERB_WORDS[word]`: the verb a word is; a verb key's letter is one too.
#[must_use]
pub fn verb_word(word: &str) -> Option<DuelVerb> {
    letters::verb(word).or_else(|| VERBS.iter().find(|(w, _)| *w == word).map(|(_, v)| *v))
}

/// `VERB_WORDS`: every verb word the line knows, then the letters, for completion.
#[must_use]
pub fn verb_words() -> Vec<(&'static str, DuelVerb)> {
    VERBS.iter().copied().chain(letters::ROWS.iter().map(|r| (r.letter, r.verb))).collect()
}

/// The heads that are no verb word.
const OTHER_HEADS: &[&str] = &[
    "draw",
    "d",
    "dr",
    "mill",
    "dump",
    "shuffle",
    "lp",
    "life",
    "dp",
    "draw-phase",
    "sp",
    "standby",
    "m1",
    "mp1",
    "main1",
    "bp",
    "battle",
    "m2",
    "mp2",
    "main2",
    "ep",
    "next",
    "np",
    "end",
    "pass",
    "et",
    "accept",
    "yes",
    "decline",
    "no",
    "lock",
    "unlock",
    "ruling",
    "rule",
    "coin",
    "flip-coin",
    "dice",
    "roll",
    "throw",
    "die",
    "stow",
    "first",
    "second",
    "go",
    "resolve",
    "res",
    "negate",
    "neg",
    "think",
    "thinking",
    "wait",
    "ready",
    "concede",
    "surrender",
    "say",
    "chat",
    "note",
    "look",
    "peek",
    "top",
    "excavate",
    "token",
    "tokens",
    "clear",
    "link",
    "effect",
    "attack",
    "at",
    "target",
    "t",
    "point",
    "counter",
    "counters",
    "c",
    "detach",
    "a",
    "open",
    "browse",
    "read",
    "inspect",
    "close",
    "swap",
    "undo",
    "redo",
    "?",
    "random",
    "randomly",
];

/// `HEADS`: the words the line reads as a head, for whoever needs to know a line is the line's.
#[must_use]
pub fn heads() -> Vec<&'static str> {
    distinct(verb_words().into_iter().map(|(w, _)| w).chain(OTHER_HEADS.iter().copied()))
}

/// `word in HEADS`.
#[must_use]
pub fn is_head(word: &str) -> bool {
    verb_word(word).is_some() || OTHER_HEADS.contains(&word)
}

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));
/// Kotlin's `(?i)` here is Java's own, the ASCII letters alone.
static APART: LazyLock<Regex> = LazyLock::new(|| {
    let kinds = "[hH]|[mM]|[sS]|[eE]|[gG][yY]|[bB][aA][nN]|[eE][xX]|[dD][kK]";
    Regex::new(&format!(r"\b([oO]?)({kinds}) (\d{{1,2}})\b"), false)
});

/// `clean(text)`: the words the line tidies before reading: trailing marks, a slash, `m 3` for `m3`.
#[must_use]
pub fn clean(text: &str) -> String {
    let t = kotlin::trim(text);
    let t = kotlin::trim(t.strip_prefix('/').unwrap_or(t));
    let mut t = t.trim_end_matches(['.', '!', ',', ' ']);
    if kotlin::length(t) > 1 && !t.starts_with('?') {
        t = t.strip_suffix('?').map_or(t, kotlin::trim_end);
    }
    APART.replace(&SPACES.replace(t, " "), "$1$2$3")
}

const NOTHING: &str = "Type a command, like \u{201c}ash to hand\u{201d}";

/// `parse(text, s, seat, catalog, secret, anyCopy)`: what the line asks of the table. `secret` is the duel's, for the
/// order of the other hand. `any_copy`: copies of one name on the field are interchangeable to the caller, a saved
/// combo; a person at the table is asked which.
pub fn parse(
    text: &str,
    s: &Rc<DuelState>,
    seat: i32,
    catalog: &dyn DuelCatalog,
    secret: i64,
    any_copy: bool,
) -> Result<Parsed, Thrown> {
    parse_over(text, s, seat, catalog, secret, any_copy, !any_copy)
}

/// [`parse`] with `over`: whether a Field Spell goes over the seat's own (B1192), as it does for a person's line.
pub(crate) fn parse_over(
    text: &str,
    s: &Rc<DuelState>,
    seat: i32,
    catalog: &dyn DuelCatalog,
    secret: i64,
    any_copy: bool,
    over: bool,
) -> Result<Parsed, Thrown> {
    let line = clean(text);
    if line.is_empty() {
        return Ok(Parsed::problem(NOTHING));
    }
    let reader = Reader { s, seat, catalog, secret, any_copy, over };
    let head = kotlin::lowercase(before(&line, " "));
    if !line.contains(';') || FREE_TEXT.contains(&head.as_str()) {
        return reader.read(&line);
    }
    let lines: Vec<String> = line.split(';').map(clean).filter(|l| !l.is_empty()).collect();
    match lines.as_slice() {
        [] => Ok(Parsed::problem(NOTHING)),
        [one] => reader.read(one),
        _ => many(lines, &reader),
    }
}

/// Several moves on one line, each read on the table the ones before it leave.
///
/// A later move may touch only cards the seat could see at the start (or its own Deck or Extra Deck, until a shuffle or a
/// draw earlier in the line moves them), and one that cannot be read says nothing about why.
fn many(lines: Vec<String>, first: &Reader<'_>) -> Result<Parsed, Thrown> {
    let start = first.s;
    let seat = first.seat;
    let mut state = start.clone();
    let mut parts: Vec<Moves> = Vec::new();
    let mut rolled = false;
    // A card taken from the seat's own Deck by its place: from here on the Deck's cards have no names, or which of them is gone
    // would tell what it was.
    let mut blind = false;
    let mut named: Vec<i32> = Vec::new();
    let in_own_deck = |at: &DuelState, uid: i32| {
        start.card(uid).is_some_and(|c| c.owner == seat)
            && matches!(at.place_of(uid), Some(Place::Pile(p)) if p.kind == PileKind::Deck)
    };
    // What the seat could see at the start, or named by name since; a token made earlier in the line is no card of the start's.
    let seen = |uid: i32, named: &[i32]| {
        start.card(uid).is_none() || named.contains(&uid) || DuelSight::sees(start, uid, Some(seat))
    };
    for (i, l) in lines.iter().enumerate() {
        let ahead = || {
            let n = i + 1;
            Parsed::problem(format!(
                "Move {n} (\u{201c}{l}\u{201d}) depends on the moves before it: make those first, then type it."
            ))
        };
        // The table as the seat may read it: a card it could not know keeps its place and loses its name.
        let mut readable = Rc::clone(&state);
        if i > 0 {
            let cards = state.cards.each(|c| {
                let known = seen(c.uid, &named) || (!blind && !rolled && in_own_deck(&state, c.uid));
                (!known).then(|| CardInst { code: NOBODY, ..c.clone() })
            });
            readable = Rc::new(DuelState { cards: Rc::new(cards), ..(*state).clone() });
        }
        let p = match (Reader { s: &readable, ..*first }).read(l)? {
            Parsed::Actions(p) => p,
            Parsed::Problem(p) if i == 0 => {
                return Ok(Parsed::Problem(Problem { text: format!("Move 1 (\u{201c}{l}\u{201d}): {}", p.text), ..p }));
            }
            Parsed::Problem(_) => return Ok(ahead()),
            _ => {
                return Ok(Parsed::problem(format!("\u{201c}{l}\u{201d} is not a move: only moves join with ;")));
            }
        };
        let touched = touched_by(&p.actions);
        let known = |uid: i32| {
            let unseen = || !rolled && in_own_deck(&state, uid) && !DuelSight::sees(&state, uid, Some(seat));
            seen(uid, &named) || unseen()
        };
        if i > 0 && touched.iter().any(|u| !known(*u)) {
            return Ok(ahead());
        }
        named.extend(&p.named);
        blind = blind || touched.iter().any(|u| !seen(*u, &named));
        match rules::apply_all(&state, &p.actions, Some(seat))? {
            Ok(next) => state = next,
            Err(why) if i == 0 => return Ok(Parsed::problem(format!("Move 1 (\u{201c}{l}\u{201d}): {why}"))),
            Err(_) => return Ok(ahead()),
        }
        rolled = rolled || p.actions.iter().any(|a| matches!(a, DuelAction::Shuffle(_) | DuelAction::Draw(_)));
        parts.push(p);
    }
    Ok(Parsed::Many { parts, lines })
}

/// `NOBODY`: the passcode of a card whose name a line may not read: no card has it.
const NOBODY: i32 = 0;

/// `touchedBy(actions)`: every card they name, each once.
#[must_use]
pub fn touched_by(actions: &[DuelAction]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for a in actions {
        match a {
            DuelAction::Move(a) => {
                out.push(a.uid);
                if let Place::Under(u) = a.to {
                    out.push(u.host);
                }
            }
            DuelAction::Position(a) => out.push(a.uid),
            DuelAction::Counter(a) => out.push(a.uid),
            DuelAction::ChainAdd(a) => {
                out.extend(a.uid);
                out.extend(&a.targets);
            }
            DuelAction::Target(a) => {
                out.extend(a.from);
                out.extend(&a.to);
            }
            DuelAction::Reveal(a) => out.extend(&a.uids),
            DuelAction::Attack(a) => {
                out.push(a.attacker);
                out.extend(a.target);
            }
            DuelAction::Keep(a) => out.push(a.uid),
            _ => {}
        }
    }
    distinct(out)
}

static WHOSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(their|theirs|opp|opponent's|opponents|opponent|the opponent's)\s+", false));
static OWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(my|mine|own|your)\s+", false));

/// `queryOf(text)`: the words that ask rather than act: `hand`, `their field`, `ogy`, `lp`, `chain`, `turn`.
#[must_use]
pub fn query_of(text: &str) -> Option<Query> {
    let lower = kotlin::lowercase(kotlin::trim(text));
    let t = kotlin::trim(lower.trim_end_matches(['?', '.', '!']));
    let mut t = kotlin::trim(t.strip_prefix("the ").unwrap_or(t)).to_string();
    let mut theirs = false;
    if let Some(rest) = past(&WHOSE, &t) {
        theirs = true;
        t = rest;
    }
    if let Some(rest) = past(&OWN, &t) {
        t = rest;
    }
    if !theirs && t.strip_prefix('o').is_some_and(pile_words::query_theirs) {
        theirs = true;
        t = after(&t, "o").to_string();
    }
    let kind = pile_words::query(&t).or(match t.as_str() {
        "field" | "side" | "side of the field" => Some(QueryKind::Field),
        _ if theirs => None,
        "board" | "table" | "both fields" => Some(QueryKind::Board),
        "lp" | "life" | "life points" | "lps" => Some(QueryKind::Lp),
        "chain" => Some(QueryKind::Chain),
        "turn" | "phase" | "whose turn" => Some(QueryKind::Turn),
        _ => None,
    })?;
    Some(Query { kind, theirs, arg: String::new(), uid: None })
}
