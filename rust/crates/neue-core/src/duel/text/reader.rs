//! `core/duel/text/DuelCommand.kt`'s `Reader`: what one move typed at the table means.
//!
//! In the order a line is read: a question, the chrome's words, chance, the table's own words (only as the whole line, so
//! a card whose name begins with one is still that card), a Shortcut, an attack, an arrow, counters, a coordinate alone,
//! several cards at once, and last a verb and a card.
//!
//! Parity lane: `duel-command`.

use std::rc::Rc;
use std::sync::LazyLock;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Pile, Place, Zone};
use crate::duel::ai::cue::AiCue;
use crate::duel::net::duel_mirror;
use crate::duel::rules::{self, Outcome};
use crate::duel::selection;
use crate::duel::state::{DuelState, PileKind, UNTIL_TURN, ZoneKind};
use crate::duel::verbs::{self, Cancels, CardKind, DuelCatalog, DuelVerb, With, name_of};
use crate::duel::view::DuelSight;
use crate::duel::word::Word;
use crate::kotlin::{self, regex::Regex};

use super::command::{
    CUE_CATCH_UP, CUE_RESPOND, Moves, Parsed, Problem, Query, QueryKind, Ui, UiKind, query_of, verb_word,
};
use super::lookup::{Lookup, Missing, Search, Want, lookup, named_as_typed, zone_of};
use super::shortcut_line::{ShortcutAnswers, ShortcutAsk};
use super::{after, capital, distinct, letters, name_score, notation, pile_words, unended, without, words};

/// What ends a reading early: the line's answer, or what Kotlin throws.
pub(super) enum Stop {
    Said(Box<Parsed>),
    Thrown(Thrown),
}

impl From<Thrown> for Stop {
    fn from(t: Thrown) -> Self {
        Self::Thrown(t)
    }
}

type Read<T> = Result<T, Stop>;

fn problem<T>(text: impl Into<String>) -> Read<T> {
    Err(Stop::Said(Box::new(Parsed::problem(text))))
}

fn none<T>(m: Missing) -> Read<T> {
    Err(Stop::Said(Box::new(Parsed::Problem(Problem { text: m.why, choices: m.choices, query: m.query }))))
}

fn many_words(q: &str, names: &[String]) -> String {
    let more = if names.len() > 5 { ", \u{2026}" } else { "" };
    let some = names[..names.len().min(5)].join(", ");
    format!("\u{201c}{q}\u{201d} could be {some}{more}. Say more of the name, or use its #number")
}

/// One of a coordinate's cards could be several: only ever a name's answer, kept as Kotlin says it.
fn which<T>(names: &[String]) -> Read<T> {
    problem(format!("Which {}?", names.first().map_or("", String::as_str)))
}

fn moves(actions: Vec<DuelAction>, said: impl Into<String>) -> Parsed {
    Parsed::Actions(Moves { actions, said: said.into(), ..Moves::default() })
}

fn one(action: DuelAction, said: impl Into<String>) -> Parsed {
    moves(vec![action], said)
}

fn moved(uid: i32, to: Place, how: &'static str) -> DuelAction {
    DuelAction::Move(action::Move { uid, to, pos: None, how: Some(Word::Known(how)), over: false })
}

const DIRECT: [&str; 6] = ["direct", "directly", "d", "dir", "lp", "face"];
const RESOLVE_ALL: [&str; 9] = [
    "all",
    "everything",
    "whole chain",
    "the whole chain",
    "the chain all",
    "chain all",
    "all links",
    "the lot",
    "it all",
];
const NO_CHAIN: &str = "There is no chain to resolve";
const NO_OTHER: &str = "There is no other player at this table";
const WHOSE_SHORTCUT: &str = "Which card's Shortcut? \u{201c}u h2\u{201d}, \u{201c}u h2 e2\u{201d}";

/// The word that gives a monster up for a Summon.
const TRIBUTE: &str = "tribute";

/// The verbs a line may give several cards at once.
const SEVERAL: [DuelVerb; 12] = [
    DuelVerb::Grave,
    DuelVerb::Banish,
    DuelVerb::BanishDown,
    DuelVerb::Hand,
    DuelVerb::DeckTop,
    DuelVerb::DeckBottom,
    DuelVerb::DeckShuffle,
    DuelVerb::Extra,
    DuelVerb::Target,
    DuelVerb::Reveal,
    DuelVerb::Flip,
    DuelVerb::Attach,
];

/// The verbs a hidden card takes: none of them needs to know what it is.
const BLIND: [DuelVerb; 15] = [
    DuelVerb::Target,
    DuelVerb::Attack,
    DuelVerb::Flip,
    DuelVerb::Grave,
    DuelVerb::Banish,
    DuelVerb::BanishDown,
    DuelVerb::Hand,
    DuelVerb::DeckTop,
    DuelVerb::DeckBottom,
    DuelVerb::DeckShuffle,
    DuelVerb::Attach,
    DuelVerb::Move,
    DuelVerb::Reveal,
    DuelVerb::CounterUp,
    DuelVerb::CounterDown,
];

const PLACING: [DuelVerb; 4] = [DuelVerb::Summon, DuelVerb::Special, DuelVerb::Set, DuelVerb::Activate];

static DELTA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[+-]?\d+$", false));
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^c?l(\d+)$", false));
static UNTIL: LazyLock<Regex> = LazyLock::new(|| {
    let whose = r"(?:the )?(?:end of (?:the )?)?(turn|chain|duel)";
    Regex::new(&format!(r"\s*\((?:until )?{whose}\)\s*$|\s+until {whose}\s*$"), true)
});
/// Words that only say a placed card lies face-up as a Spell: "as continuous", "as a Continuous Spell".
static AS_CONTINUOUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\s+(as\s+)?(an?\s+)?(face-?up\s+)?(continuous|face-?up)(\s+(spell|trap|card))?$", false)
});
static WHOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(their|my) \S+$", false));

/// "resolve by shortcut" (false), "resolve all by shortcut" (true), or neither: the answers after it aside.
fn by_shortcut(rest: &[String]) -> Option<bool> {
    let (body, _) = ShortcutAnswers::split(rest);
    let [head @ .., by, last] = body.as_slice() else { return None };
    if by != "by" || !matches!(last.as_str(), "shortcut" | "shortcuts") {
        return None;
    }
    if head.is_empty() {
        return Some(false);
    }
    RESOLVE_ALL.contains(&head.join(" ").as_str()).then_some(true)
}

/// "negate" alone is 0, the newest link; "2", "link 2", "chain link 2", "cl2" its number, the largest `i32` for one past it.
fn link_number(rest: &[String]) -> Option<i32> {
    if rest.is_empty() {
        return Some(0);
    }
    let all = rest.join(" ");
    let t = kotlin::trim(without(without(&all, "chain "), "link "));
    match (kotlin::to_int_or_null(t), LINK.find(t)) {
        (Some(n), _) => Some(n),
        (None, Some(m)) => Some(kotlin::to_int_or_null(m.group(1)).unwrap_or(i32::MAX)),
        (None, None) => None,
    }
}

fn tidied(words: &[String]) -> Vec<String> {
    super::spaced(&AS_CONTINUOUS.replace(&words.join(" "), ""))
}

fn is_coordinate(word: &str) -> bool {
    notation::parse(word).is_some()
}

fn last(words: &[String]) -> &str {
    words.last().map_or("", String::as_str)
}

/// `lower` within single spaces: whether it holds `word` as a word of its own.
fn holds(lower: &str, word: &str) -> bool {
    format!(" {lower} ").contains(word)
}

/// `Reader`: one seat's line at one table.
pub(super) struct Reader<'a> {
    pub s: &'a Rc<DuelState>,
    pub seat: i32,
    pub catalog: &'a dyn DuelCatalog,
    pub secret: i64,
    pub any_copy: bool,
    pub over: bool,
}

impl Reader<'_> {
    /// The line read whole.
    pub(super) fn read(&self, line: &str) -> Result<Parsed, Thrown> {
        match self.single(line) {
            Ok(p) => Ok(p),
            Err(Stop::Said(p)) => Ok(*p),
            Err(Stop::Thrown(t)) => Err(t),
        }
    }

    fn look(&self, q: &str, want: Want) -> Result<Lookup, Thrown> {
        self.search(q, want, None, false, false)
    }

    fn on_field(&self, q: &str, want: Want) -> Result<Lookup, Thrown> {
        self.search(q, want, None, true, false)
    }

    fn anywhere(&self, q: &str) -> Result<Lookup, Thrown> {
        self.search(q, Want::Any, None, false, true)
    }

    fn search(
        &self,
        q: &str,
        want: Want,
        from: Option<PileKind>,
        field_only: bool,
        everywhere: bool,
    ) -> Result<Lookup, Thrown> {
        let how = Search { want, from, field_only, everywhere, secret: self.secret, any_copy: self.any_copy };
        lookup(q, self.s, self.seat, self.catalog, &how)
    }

    /// The one card of a lookup, or the line's answer that there is none, or several.
    fn the(q: &str, l: Lookup) -> Read<i32> {
        match l {
            Lookup::One(uid) => Ok(uid),
            Lookup::Many(names) => problem(many_words(q, &names)),
            Lookup::None(m) => none(m),
        }
    }

    fn card_name(&self, uid: i32) -> String {
        self.s.card(uid).map_or_else(String::new, |c| name_of(self.catalog, c))
    }

    fn sees(&self, uid: i32) -> bool {
        DuelSight::sees(self.s, uid, Some(self.seat))
    }

    /// Whether `line`, whole, is a card's name the seat can reach: a system word at its head is then that card's.
    fn names_card(&self, line: &str) -> Result<bool, Thrown> {
        let how = Search { everywhere: true, secret: self.secret, any_copy: self.any_copy, ..Search::default() };
        // A name only near what was typed scores nothing below, so only a spelling is looked for.
        Ok(match named_as_typed(line, self.s, self.seat, self.catalog, &how)? {
            Lookup::One(uid) => name_score::of(line, &self.card_name(uid)) >= 70,
            _ => false,
        })
    }

    /// A card's words for the seat: its name when the seat can see it (or named it), else where it is.
    fn label(&self, uid: i32, named: bool) -> String {
        if self.s.card(uid).is_none() {
            return "a card".to_string();
        }
        if named || self.sees(uid) {
            return self.card_name(uid);
        }
        let c = notation::coord_of(self.s, uid, self.seat, self.secret);
        match (self.s.place_of(uid), c) {
            (Some(Place::Zone(_)), c) => format!("the face-down card in {}", c.as_deref().unwrap_or("that zone")),
            (_, Some(c)) => format!("the card at {c}"),
            (Some(Place::Pile(p)), None) if p.kind == PileKind::Deck => {
                format!("the top card of {} Deck", if p.seat == self.seat { "your" } else { "their" })
            }
            _ => "a hidden card".to_string(),
        }
    }

    /// `label`'s own: "3" of a pile of the seat's Deck, top first.
    fn top(&self, n: i32) -> Read<Vec<i32>> {
        let deck = &self.s.seat(self.seat)?.deck;
        let top = deck[..usize::try_from(n).unwrap_or(0).min(deck.len())].to_vec();
        if top.iter().any(|u| duel_mirror::name_of(*u).is_some()) {
            return problem(duel_mirror::OPEN);
        }
        Ok(top)
    }

    fn single(&self, line: &str) -> Read<Parsed> {
        let words = super::spaced(&kotlin::lowercase(line));
        let Some((head, rest)) = words.split_first() else { return Err(Thrown::NO_SUCH_ELEMENT.into()) };
        let lower = words.join(" ");
        if let Some(q) = lower.strip_prefix('?') {
            return self.card_query(kotlin::trim(q));
        }
        if let Some(q) = query_of(&lower) {
            return Ok(Parsed::Query(q));
        }
        if let Some(p) = self.chrome(&lower, head, rest)? {
            return Ok(p);
        }
        if words.iter().any(|w| w == "random" || w == "randomly") && !self.names_card(&lower)? {
            return self.random_line(&words);
        }
        if let Some(p) = self.table_word(line, &lower, head, rest)? {
            return Ok(p);
        }
        if matches!(head.as_str(), "shortcut" | "u") && !rest.is_empty() && !self.names_card(&lower)? {
            return self.shortcut(rest);
        }
        if (matches!(head.as_str(), "attack" | "at") || holds(&lower, " attacks ")) && !self.names_card(&lower)? {
            return self.attack(&lower);
        }
        // "a m3 om1", "a m3 direct": Activate's key letter attacks only with two monsters, or direct.
        if let (true, [x, y]) = (head == "a", rest)
            && self.attack_shape(x, y)?
        {
            return self.attack(&format!("attack {y} with {x}"));
        }
        if matches!(head.as_str(), "target" | "t" | "point") && holds(&lower, " with ") {
            return self.target_with(rest);
        }
        if matches!(head.as_str(), "counter" | "counters" | "c")
            && rest.len() >= 2
            && let Some(at) = rest.iter().position(|w| DELTA.matches(w))
        {
            return self.counter(rest, at);
        }
        if let (true, [at]) = (head == "detach", rest)
            && notation::parse(at).is_some_and(|c| c.kind.on_field())
        {
            return self.detach(at);
        }
        // A coordinate alone reads the card there; "m1" and "m2" alone stayed phases above.
        if rest.is_empty()
            && let Some(c) = notation::parse(head)
        {
            if c.index.is_none() && !c.kind.on_field() {
                return problem(format!("Which card of {}? {c}1, {c}2\u{2026}", notation::label(&c)));
            }
            let Some(uid) = notation::at(self.s, &c, self.seat, self.secret)? else {
                return problem(format!("Nothing is in {c}"));
            };
            return Ok(Parsed::Ui(Ui { uid: Some(uid), ..Ui::new(UiKind::Read, head) }));
        }
        if let Some(p) = self.several(&words)? {
            return Ok(p);
        }
        self.card_command(&words)
    }

    // ---- the table's own words ------------------------------------------------------------------------------------

    /// The table's own words, only as the whole line; none where the line is something else.
    #[allow(clippy::too_many_lines)] // One word after another, as Kotlin has them.
    fn table_word(&self, line: &str, lower: &str, head: &str, rest: &[String]) -> Read<Option<Parsed>> {
        let (s, seat) = (self.s, self.seat);
        let bare = rest.is_empty();
        let only = if let [w] = rest { Some(w.as_str()) } else { None };
        let n = only.and_then(kotlin::to_int_or_null);
        let counted = bare || n.is_some();
        // The words after the first space, as they were typed.
        let typed = kotlin::trim(line.split_once(' ').map_or("", |(_, tail)| tail));
        let phase = |p| Ok(bare.then(|| self.phase(p)));
        Ok(match head {
            "draw" | "d" | "dr" => {
                if counted {
                    let k = n.unwrap_or(1);
                    let said = if k == 1 { "Draw".to_string() } else { format!("Draw {k}") };
                    Some(one(DuelAction::Draw(action::Draw { seat, n: k }), said))
                } else if self.names_card(lower)? {
                    None
                } else {
                    return problem("Draw how many? \u{201c}draw 2\u{201d}");
                }
            }
            "mill" | "dump" => {
                if counted {
                    let k = n.unwrap_or(1).max(1);
                    let top = self.top(k)?;
                    if crate::duel::state::index_of(top.len()) < k {
                        return problem(format!("The deck holds only {}", top.len()));
                    }
                    let gy = Place::pile(seat, PileKind::Gy, None);
                    Some(moves(top.into_iter().map(|u| moved(u, gy, "send")).collect(), format!("Mill {k}")))
                } else if self.names_card(lower)? {
                    None
                } else {
                    return problem("Mill how many? \u{201c}mill 3\u{201d}");
                }
            }
            "shuffle" => {
                let pile = if bare { Some(PileKind::Deck) } else { only.and_then(pile_words::shuffle) };
                pile.map(|pile| {
                    let a = action::Shuffle { seat, pile, salt: 0 };
                    one(DuelAction::Shuffle(a), format!("Shuffle {}", pile.label()))
                })
            }
            "lp" | "life" => Some(self.lp(rest)?),
            "dp" | "draw-phase" => return phase(DuelPhase::Draw),
            "sp" | "standby" => return phase(DuelPhase::Standby),
            // m1 and m2 are phases only alone: "m1 gy", "m2 om3" are coordinates.
            "m1" | "mp1" | "main1" => return phase(DuelPhase::Main1),
            "bp" | "battle" => return phase(DuelPhase::Battle),
            "m2" | "mp2" | "main2" => return phase(DuelPhase::Main2),
            "ep" => return phase(DuelPhase::End),
            // From the End Phase, next is the other player's turn.
            "next" | "np" if bare => {
                Some(if s.phase == DuelPhase::End { self.end_turn() } else { self.phase(s.phase.next()) })
            }
            "end" | "pass" | "et" if bare || only == Some("turn") => Some(self.end_turn()),
            "accept" | "yes" if bare => {
                let Some(p) = &s.proposal else { return problem("Nothing was asked") };
                if seat == p.seat {
                    return problem("The other player answers that");
                }
                Some(if p.end {
                    one(DuelAction::EndTurn, "End turn")
                } else {
                    let to = p.phase.unwrap_or(s.phase);
                    let said = format!("{} Phase", p.phase.map_or("null", DuelPhase::label));
                    one(DuelAction::Phase(action::Phase { phase: to }), said)
                })
            }
            "decline" | "no" if bare && s.proposal.is_some() => {
                Some(one(DuelAction::Decline(action::Decline { seat }), "Not yet"))
            }
            "lock" if !self.names_card(lower)? => {
                let mut until = UNTIL_TURN.to_string();
                let mut text = typed.to_string();
                if let Some(m) = UNTIL.find(typed) {
                    let word = if kotlin::is_blank(m.group(1)) { m.group(2) } else { m.group(1) };
                    until = kotlin::lowercase(word);
                    let kept: String = typed.chars().take(m.start).collect();
                    text = kotlin::trim(&kept).to_string();
                }
                if text.is_empty() {
                    return problem("Lock what? \u{201c}lock Synchro Monsters only from the Extra Deck\u{201d}");
                }
                Some(one(DuelAction::Lock(action::Lock { seat, text, until, id: None }), "Lock"))
            }
            "unlock" if counted => {
                let Some(id) = n.or_else(|| s.locks.last().map(|l| l.id)) else {
                    return problem("No lock to lift");
                };
                Some(one(DuelAction::Unlock(action::Unlock { id }), "Unlock"))
            }
            "ruling" | "rule" => Some(self.ruling(typed)?),
            "coin" | "flip-coin" if bare => {
                Some(one(DuelAction::Coin(Box::new(action::Coin { seat, heads: true, toss: None })), "Coin"))
            }
            // Before turn 1, "roll" throws the opening roll's two dice; a die alone is "die" then.
            "dice" | "roll" | "throw"
                if bare && s.opening.as_ref().is_some_and(|o| !o.decided() && o.winner.is_none()) =>
            {
                let roll = action::OpeningRoll { seat, values: Vec::new(), toss: None };
                Some(one(DuelAction::OpeningRoll(roll), "Throw the dice"))
            }
            "dice" | "roll" | "die" if bare => {
                Some(one(DuelAction::Dice(Box::new(action::Dice { seat, value: 1, toss: None })), "Die"))
            }
            "stow" => Some(self.stow(rest)?),
            // The opening roll's winner chooses.
            "first" | "second" | "go" => {
                let pick = match (head, only) {
                    ("go", pick) => pick,
                    _ => bare.then_some(head),
                };
                let Some(first) = pick.and_then(|p| match p {
                    "first" => Some(true),
                    "second" => Some(false),
                    _ => None,
                }) else {
                    return Ok(None);
                };
                if s.opening.is_none() {
                    return problem("This duel has no opening roll");
                }
                let said = if first { "Go first" } else { "Go second" };
                Some(one(DuelAction::GoFirst(action::GoFirst { seat, first }), said))
            }
            "resolve" | "res" => self.resolve(rest)?,
            // A link negated: "negate" the newest, "negate 2", "negate link 2", "negate cl2"; else a card's name.
            "negate" | "neg" => {
                let Some(n) = link_number(rest) else { return Ok(None) };
                if s.chain.is_empty() {
                    return problem("There is no chain to negate in");
                }
                if n == i32::MAX {
                    return problem("There are not that many Chain Links");
                }
                let k = if n == 0 { crate::duel::state::index_of(s.chain.len()) } else { n };
                let r = verbs::negate(s, seat, k, self.catalog);
                if let Some(why) = r.problem {
                    return problem(why);
                }
                Some(moves(r.actions, format!("Negate Chain Link {k}")))
            }
            "think" | "thinking" | "wait" if bare => {
                Some(one(DuelAction::Thinking(action::Thinking { seat, on: true }), "Thinking"))
            }
            "ready" if bare => Some(one(DuelAction::Thinking(action::Thinking { seat, on: false }), "Ready")),
            "concede" | "surrender" if bare => Some(one(DuelAction::Concede(action::Concede { seat }), "Concede")),
            "say" | "chat" => {
                if typed.is_empty() {
                    return problem("Say what?");
                }
                Some(one(DuelAction::Chat(action::Chat { seat, text: typed.to_string() }), "Say"))
            }
            "note" => {
                if typed.is_empty() {
                    return problem("Note what?");
                }
                Some(one(DuelAction::Note(action::Note { text: typed.to_string(), seat: Some(seat) }), "Note"))
            }
            "look" | "peek" | "top" | "excavate" if counted => {
                let k = n.unwrap_or(1).max(1);
                let uids = self.top(k)?;
                if uids.is_empty() {
                    return problem("The deck is empty");
                }
                let to = (head != "excavate").then_some(seat);
                let said = format!("{} {k}", capital(head));
                Some(one(DuelAction::Reveal(action::Reveal { seat, uids, to }), said))
            }
            "token" | "tokens" if !self.names_card(lower)? => Some(self.token(rest)?),
            "clear" if bare || only == Some("chain") => Some(one(DuelAction::ChainClear, "Clear the chain")),
            // A chain link for a card where it stands, nothing moved; a card whose name begins with "effect" is
            // activated.
            "link" | "effect" if !bare => {
                if self.names_card(lower)? {
                    if head != "effect" {
                        return Ok(None);
                    }
                    let mut words = vec!["activate".to_string(), head.to_string()];
                    words.extend_from_slice(rest);
                    return self.card_command(&words).map(Some);
                }
                let q = rest.join(" ");
                let uid = Self::the(&q, self.look(&q, Want::Any)?)?;
                let add = action::ChainAdd { seat, uid: Some(uid), note: Word::default(), targets: Vec::new() };
                let said = format!("Effect: {}", self.label(uid, !is_coordinate(&q)));
                Some(one(DuelAction::ChainAdd(add), said))
            }
            _ => None,
        })
    }

    fn phase(&self, p: DuelPhase) -> Parsed {
        if !self.s.solo && self.seat != self.s.active {
            let ask = action::Propose { seat: self.seat, phase: Some(p), end: false };
            return one(DuelAction::Propose(ask), format!("Ask for the {} Phase", p.label()));
        }
        one(DuelAction::Phase(action::Phase { phase: p }), format!("{} Phase", p.label()))
    }

    fn end_turn(&self) -> Parsed {
        if !self.s.solo && self.seat != self.s.active {
            let ask = action::Propose { seat: self.seat, phase: None, end: true };
            return one(DuelAction::Propose(ask), "Ask to end the turn");
        }
        one(DuelAction::EndTurn, "End turn")
    }

    fn ruling(&self, body: &str) -> Read<Parsed> {
        let Some((q, text)) = body.split_once(':') else {
            if body.is_empty() {
                return problem("\u{201c}ruling <card>: what we agreed\u{201d}");
            }
            return Ok(Parsed::Ruling { code: None, card: None, text: body.to_string() });
        };
        let (q, text) = (kotlin::trim(q), kotlin::trim(text).to_string());
        if text.is_empty() {
            return problem("What did you agree?");
        }
        if q.is_empty() {
            return Ok(Parsed::Ruling { code: None, card: None, text });
        }
        Ok(match self.anywhere(q)? {
            Lookup::One(uid) => {
                let code = self.s.card(uid).map(|c| c.code).filter(|c| *c != 0);
                Parsed::Ruling { code, card: Some(self.card_name(uid)), text }
            }
            _ => Parsed::Ruling { code: None, card: Some(q.to_string()), text },
        })
    }

    /// The die and the coin back beside the Extra Deck: "stow", "stow die", "stow coin".
    fn stow(&self, rest: &[String]) -> Read<Parsed> {
        let filler = ["the", "my", "away", "back", "home", "and"];
        let what: Vec<&str> = rest.iter().map(String::as_str).filter(|w| !filler.contains(w)).collect();
        let every = |of: &[&str]| what.iter().all(|w| of.contains(w));
        let coin = if what.is_empty() || every(&["all", "both", "everything"]) {
            None
        } else if every(&["die", "dice"]) {
            Some(false)
        } else if every(&["coin"]) {
            Some(true)
        } else if every(&["die", "dice", "coin"]) {
            None
        } else {
            return problem("Stow what? \u{201c}stow\u{201d}, \u{201c}stow die\u{201d} or \u{201c}stow coin\u{201d}");
        };
        let said = match coin {
            None => "Put the die and the coin back",
            Some(true) => "Put the coin back",
            Some(false) => "Put the die back",
        };
        Ok(one(DuelAction::Stow(action::Stow { seat: self.seat, coin }), said))
    }

    /// The chain resolved: as written, whole, or its newest link; none where the words are something else.
    fn resolve(&self, rest: &[String]) -> Read<Option<Parsed>> {
        let s = self.s;
        let shortcut = by_shortcut(rest);
        let whole = RESOLVE_ALL.contains(&rest.join(" ").as_str());
        let only = if let [w] = rest { w.as_str() } else { "" };
        let link = rest.is_empty() || matches!(only, "keep" | "stay" | "stays" | "chain" | "it");
        if shortcut.is_none() && !whole && !link {
            return Ok(None);
        }
        if s.chain.is_empty() {
            return problem(NO_CHAIN);
        }
        let n = s.chain.len();
        if let Some(all) = shortcut {
            let (_, answers) = ShortcutAnswers::split(rest);
            let said = if all {
                "Resolve the whole chain by Shortcut".to_string()
            } else {
                format!("Resolve Chain Link {n} by Shortcut")
            };
            return Ok(Some(Parsed::Shortcut { ask: ShortcutAsk::Resolve { all, answers }, said }));
        }
        if whole {
            let links = if n == 1 { "link" } else { "links" };
            let said = format!("Resolve the whole chain ({n} {links})");
            return Ok(Some(moves(verbs::resolve_all(s, self.catalog)?, said)));
        }
        let keep = matches!(only, "keep" | "stay" | "stays");
        Ok(Some(moves(verbs::resolve(s, self.catalog, keep), "Resolve")))
    }

    fn lp(&self, rest: &[String]) -> Read<Parsed> {
        let asked = || Parsed::Query(Query { kind: QueryKind::Lp, theirs: false, arg: String::new(), uid: None });
        let (target, args) = match rest.split_first() {
            None => return Ok(asked()),
            Some((w, args)) => match w.as_str() {
                "opp" | "op" | "o" | "them" | "their" | "theirs" | "opponent" | "b" => (1 - self.seat, args),
                "me" | "my" | "mine" | "a" => (self.seat, args),
                _ => (self.seat, rest),
            },
        };
        if target != self.seat && self.s.solo {
            return problem(NO_OTHER);
        }
        let expr = args.concat();
        if expr.is_empty() {
            return Ok(asked());
        }
        let lp = self.s.seat(target)?.lp;
        let set = |n: i32| action::Lp { seat: target, delta: 0, set: Some(n) };
        let by = |delta: i32| action::Lp { seat: target, delta, set: None };
        let n = |mark: char| expr.strip_prefix(mark).map(kotlin::to_int_or_null);
        let action = if let Some(n) = n('/') {
            n.filter(|n| *n > 0).map(|n| set(lp / n))
        } else if let Some(n) = n('=') {
            n.map(set)
        } else if let Some(n) = n('+') {
            n.map(by)
        } else {
            n('-').unwrap_or_else(|| kotlin::to_int_or_null(&expr)).map(|n| by(n.wrapping_neg()))
        };
        // "lp 0" changes nothing, and is no line of the log.
        match action.filter(|a| a.set.is_some() || a.delta != 0) {
            Some(a) => Ok(one(DuelAction::Lp(a), "LP")),
            None => problem(format!("\u{201c}{expr}\u{201d} is not an LP change: try -1000, +500, =4000 or /2")),
        }
    }

    /// `token [n] [name] [atk N] [def N] [atk|def|def-pos] [their] [zone]`.
    fn token(&self, rest: &[String]) -> Read<Parsed> {
        let word = |i: usize| rest.get(i).map(String::as_str);
        let mut count = 1;
        let (mut atk, mut def) = (None, None);
        let mut pos = CardPosition::FaceUpDef;
        let mut side = self.seat;
        let mut to: Option<Zone> = None;
        let mut name: Vec<String> = Vec::new();
        let mut i = 0;
        while let Some(w) = word(i) {
            let next = word(i + 1).and_then(kotlin::to_int_or_null);
            let copies = kotlin::to_int_or_null(w).filter(|n| i == 0 && (1..=5).contains(n));
            match w {
                _ if copies.is_some() => count = copies.unwrap_or(1),
                "atk" | "attack" if next.is_some() => {
                    atk = next;
                    i += 1;
                }
                "def" | "defense" if next.is_some() => {
                    def = next;
                    i += 1;
                }
                "atk-pos" | "atkpos" | "atk" | "attack" | "attack-position" => pos = CardPosition::FaceUpAtk,
                "def-pos" | "defpos" | "def" | "defense" | "defense-position" => pos = CardPosition::FaceUpDef,
                "their" | "theirs" | "opp" | "opponent" | "opponents" | "opponent's" => side = 1 - self.seat,
                "to" | "in" | "into" if word(i + 1).is_some_and(|w| self.dest_zone(w).is_some()) => {}
                _ => match self.dest_zone(w) {
                    Some(z) => {
                        to = Some(z);
                        if notation::parse(w).is_some_and(|c| !c.mine) {
                            side = 1 - self.seat;
                        }
                    }
                    None => name.push(capital(w)),
                },
            }
            i += 1;
        }
        if side != self.seat && self.s.solo {
            return problem(NO_OTHER);
        }
        let name = if name.is_empty() { "Token".to_string() } else { name.join(" ") };
        let mut actions = Vec::new();
        let mut state = self.s.clone();
        for _ in 0..count {
            let zone = match to.filter(|_| count == 1) {
                Some(z) => Some(Zone { seat: side, ..z }),
                None => verbs::nearest_free(&state, side, ZoneKind::Monster, false)?,
            };
            let Some(zone) = zone else { return problem("No free Monster Zone") };
            let token =
                action::Token { seat: self.seat, to: zone, pos, code: 0, name: name.clone(), atk, def, uid: None };
            let a = DuelAction::Token(token);
            match rules::apply(&state, &a, None)? {
                Outcome::Ok(next) => state = next,
                Outcome::Refused(_) => return problem("That zone is taken"),
            }
            actions.push(a);
        }
        Ok(moves(actions, if count > 1 { format!("{count} tokens") } else { "Token".to_string() }))
    }

    // ---- chance ---------------------------------------------------------------------------------------------------

    /// A line with "random" in it. A pile word before "to" is where from, after it where to; a verb's word or letter is
    /// where to. Which cards is chance, stamped as the move is made.
    fn random_line(&self, words: &[String]) -> Read<Parsed> {
        const FILLER: [&str; 14] =
            ["random", "randomly", "at", "from", "of", "card", "cards", "a", "the", "in", "order", "my", "your", "and"];
        let seat = self.seat;
        let mut n: Option<i32> = None;
        let (mut down, mut their, mut to_said, mut discard) = (false, false, false, false);
        let mut src: Option<Pile> = None;
        let mut dest: Option<PileKind> = None;
        let mut at: Option<i32> = None;
        let mut how: Option<&'static str> = None;
        let mut among: Vec<i32> = Vec::new();
        for w in words.iter().map(String::as_str).filter(|w| !FILLER.contains(w)) {
            let number = kotlin::to_int_or_null(w).filter(|_| n.is_none() && among.is_empty());
            match (w, pile_words::random(w)) {
                _ if number.is_some() => n = number,
                ("their", _) => their = true,
                ("to" | "into" | "on" | "onto", _) => to_said = true,
                ("down" | "facedown" | "face-down", _) => down = true,
                ("discard" | "discards", _) => {
                    discard = true;
                    (dest, how) = (Some(PileKind::Gy), Some("send"));
                }
                ("send" | "g" | "mill", _) => (dest, how) = (Some(PileKind::Gy), Some("send")),
                ("banish" | "b", _) => (dest, how) = (Some(PileKind::Banished), Some("banish")),
                ("bd", _) => {
                    down = true;
                    (dest, how) = (Some(PileKind::Banished), Some("banish"));
                }
                ("bottom" | "kb", _) => {
                    at = Some(Place::BOTTOM);
                    (dest, how) = (Some(PileKind::Deck), Some("return"));
                }
                ("top" | "k" | "spin", _) => {
                    at = Some(Place::TOP);
                    (dest, how) = (Some(PileKind::Deck), Some("return"));
                }
                ("x", _) => (dest, how) = (Some(PileKind::Extra), Some("return")),
                (_, Some((other, kind))) if !to_said && src.is_none() && among.is_empty() => {
                    src = Some(Pile { seat: if other || their { 1 - seat } else { seat }, kind, at: None });
                    their = false;
                }
                (_, Some((_, kind))) => {
                    dest = Some(kind);
                    if kind == PileKind::Deck && at.is_none() {
                        at = Some(Place::TOP);
                    }
                    how = how.or(Some(match kind {
                        PileKind::Banished => "banish",
                        PileKind::Gy => "send",
                        _ => "return",
                    }));
                }
                _ if is_coordinate(w) => match self.look(w, Want::Any)? {
                    Lookup::One(uid) => among.push(uid),
                    Lookup::None(m) => return problem(m.why),
                    Lookup::Many(names) => return which(&names),
                },
                _ => {
                    return problem(format!(
                        "\u{201c}{w}\u{201d} is no place: say where from and where to, like \u{201c}random oh to \
                         gy\u{201d} or \u{201c}discard random\u{201d}"
                    ));
                }
            }
        }
        if src.is_none() && among.is_empty() {
            if !discard {
                return problem("From where? \u{201c}random hand to gy\u{201d}, \u{201c}banish random ex down\u{201d}");
            }
            src = Some(Pile { seat, kind: PileKind::Hand, at: None });
        }
        let Some(to) = dest else {
            return problem("Where to? \u{201c}random oh to gy\u{201d}, \u{201c}random h2 h4 kb\u{201d}");
        };
        let named = crate::duel::state::index_of(among.len());
        let k = n.unwrap_or(if named == 0 { 1 } else { named });
        let pos = (to == PileKind::Banished).then_some(if down {
            CardPosition::FaceDownDef
        } else {
            CardPosition::FaceUpAtk
        });
        let among = distinct(among);
        let ordered = named != 0 && k == crate::duel::state::index_of(among.len());
        let what = if ordered { "In a random order".to_string() } else { format!("{k} at random") };
        let said = format!("{what} to {}", pile_words::random_prose(to, at == Some(Place::BOTTOM), down));
        let end = if to == PileKind::Deck { Some(at.unwrap_or(Place::TOP)) } else { None };
        let pick = action::Pick {
            seat,
            to: Pile { seat, kind: to, at: end },
            from: if among.is_empty() { src } else { None },
            among,
            n: k,
            pos,
            how: how.map(Word::Known),
            salt: 0,
        };
        Ok(one(DuelAction::Pick(pick), said))
    }

    // ---- a Shortcut -----------------------------------------------------------------------------------------------

    /// A Shortcut line's card, its effect and the choices it gives. Whatever follows the card is the effect ("e2" there is
    /// an effect, never the Extra Monster Zone). Only a card the seat sees: a Shortcut reads what the card is.
    fn shortcut(&self, rest: &[String]) -> Read<Parsed> {
        let (body, answers) = ShortcutAnswers::split(rest);
        if body.is_empty() {
            return problem(WHOSE_SHORTCUT);
        }
        let Some((uid, used)) = self.shortcut_card(&body)? else {
            let q = body.join(" ");
            return match self.look(&q, Want::Any)? {
                Lookup::One(_) => problem(WHOSE_SHORTCUT),
                l => Self::the(&q, l).map(|_| Parsed::problem(WHOSE_SHORTCUT)),
            };
        };
        if !self.sees(uid) {
            return problem("You cannot see that card: a Shortcut reads what the card is");
        }
        let effect = Some(kotlin::trim(&body[used..].join(" ")).to_string()).filter(|e| !e.is_empty());
        let label = self.label(uid, !is_coordinate(&body[0]));
        let named = effect.as_ref().map(|e| format!(" \u{00b7} {e}")).unwrap_or_default();
        let said = format!("Shortcut: {label}{named}");
        Ok(Parsed::Shortcut { ask: ShortcutAsk::Use { uid, effect, answers }, said })
    }

    /// The card at the head of `body` and how many words named it: a coordinate is one word; a name is the longest run of
    /// words that is a card's name exactly, else the longest that names one card closely.
    fn shortcut_card(&self, body: &[String]) -> Result<Option<(i32, usize)>, Thrown> {
        if is_coordinate(&body[0]) {
            return Ok(match self.look(&body[0], Want::Any)? {
                Lookup::One(uid) => Some((uid, 1)),
                _ => None,
            });
        }
        for exact in [true, false] {
            for k in (1..=body.len()).rev() {
                let q = body[..k].join(" ");
                let Lookup::One(uid) = self.look(&q, Want::Any)? else { continue };
                let name = self.card_name(uid);
                if if exact { kotlin::equals_ignore_case(&name, &q) } else { name_score::of(&q, &name) >= 70 } {
                    return Ok(Some((uid, k)));
                }
            }
        }
        Ok(None)
    }

    // ---- several cards --------------------------------------------------------------------------------------------

    /// One verb, several cards by coordinate: one group, one undo. A verb with a place after its card is the one-card
    /// line; none then.
    fn several(&self, words: &[String]) -> Read<Option<Parsed>> {
        let Some(verb) = verb_word(&words[0]).filter(|v| SEVERAL.contains(v)) else { return Ok(None) };
        let coords: Option<Vec<notation::Coord>> =
            words[1..].iter().map(|w| notation::parse(w).filter(|c| c.index.is_some() || c.kind.on_field())).collect();
        let Some(coords) = coords.filter(|c| c.len() >= 2) else { return Ok(None) };
        let mut cards = &words[1..];
        let mut host = None;
        let last = coords[coords.len() - 1];
        if verb == DuelVerb::Attach {
            if !last.kind.on_field() || coords.len() < 3 {
                return Ok(None);
            }
            host = notation::at(self.s, &last, self.seat, self.secret)?;
            if host.is_none() {
                return problem(format!("Nothing is in {} to attach to", words[words.len() - 1]));
            }
            cards = &cards[..cards.len() - 1];
        } else {
            // "h gy1 h2": a pile coordinate the verb sends to is where the one card goes.
            let sends = match verb {
                DuelVerb::Hand => Some(PileKind::Hand),
                DuelVerb::Grave => Some(PileKind::Gy),
                DuelVerb::Banish | DuelVerb::BanishDown => Some(PileKind::Banished),
                DuelVerb::DeckTop | DuelVerb::DeckBottom | DuelVerb::DeckShuffle => Some(PileKind::Deck),
                DuelVerb::Extra => Some(PileKind::Extra),
                _ => None,
            };
            if coords.len() == 2 && sends.is_some() && last.kind.pile() == sends {
                return Ok(None);
            }
        }
        let mut uids: Vec<i32> = Vec::new();
        for w in cards {
            match self.look(w, Want::Any)? {
                Lookup::One(uid) => uids.push(uid),
                Lookup::None(m) => return none(m),
                Lookup::Many(names) => return which(&names),
            }
        }
        if rules::distinct(&uids).len() < uids.len() {
            return problem("A card is named twice");
        }
        // A hidden card takes only the verbs that need not know what it is, card by card.
        if uids.iter().any(|u| !self.sees(*u)) && !BLIND.contains(&verb) {
            return blind_problem(None);
        }
        let plan = selection::actions(self.s, &uids, verb, self.catalog, self.seat, &|_| self.seat, host, &|_| true)?;
        if let Some((u, why)) = plan.skipped.first() {
            return problem(format!("{}: {why}", capital(&self.label(*u, false))));
        }
        if !plan.ok() {
            return problem("Nothing to do");
        }
        let listed = uids.iter().enumerate().map(|(i, u)| {
            let coord = notation::coord_of(self.s, *u, self.seat, self.secret);
            format!("{} {} ({})", i + 1, self.label(*u, false), coord.as_deref().unwrap_or("?"))
        });
        let listed = listed.collect::<Vec<_>>().join(" \u{00b7} ");
        let whole = selection::ORDERED.contains(&verb);
        let (mut actions, tributes) = (plan.actions, words[0] == TRIBUTE);
        if tributes {
            self.tributed(&mut actions);
        }
        let head = match verb {
            _ if tributes => "Tribute",
            _ if whole => selection::order_head(verb == DuelVerb::DeckBottom),
            _ => verb.label(),
        };
        let said = format!("{head}: {listed}");
        Ok(Some(Parsed::Actions(Moves { actions, said, named: Vec::new(), whole })))
    }

    /// What leaves the Monster Zones by the word "tribute" is a Tribute in the log, where it was a card sent to the GY like any
    /// other (B1753).
    fn tributed(&self, actions: &mut [DuelAction]) {
        for a in actions {
            if let DuelAction::Move(m) = a
                && self.is_monster_zone(m.uid)
                && !matches!(m.to, Place::Zone(_))
                && m.how.as_deref() == Some("send")
            {
                m.how = Some(Word::Known(TRIBUTE));
            }
        }
    }

    // ---- questions and the chrome ---------------------------------------------------------------------------------

    fn card_query(&self, q: &str) -> Read<Parsed> {
        if q.is_empty() {
            return problem("Which card? \u{201c}?m3\u{201d}");
        }
        if let Some(q) = query_of(q) {
            return Ok(Parsed::Query(q));
        }
        let uid = Self::the(q, self.shown(q)?)?;
        Ok(Parsed::Query(Query { kind: QueryKind::Card, theirs: false, arg: q.to_string(), uid: Some(uid) }))
    }

    /// A coordinate's card, or a name of either seat's.
    fn shown(&self, q: &str) -> Result<Lookup, Thrown> {
        if is_coordinate(q) { self.look(q, Want::Any) } else { self.anywhere(q) }
    }

    /// Open a pile's strip, close it, read a card, cue Ai, swap seats, undo, redo.
    fn chrome(&self, lower: &str, head: &str, rest: &[String]) -> Read<Option<Parsed>> {
        let ui = |kind| Ok(Some(Parsed::Ui(Ui::new(kind, ""))));
        let cue = |cue| Ok(Some(Parsed::Ui(Ui { cue: Some(cue), ..Ui::new(UiKind::Cue, lower) })));
        match lower {
            "close" | "close it" | "close pile" | "close strip" => return ui(UiKind::Close),
            "swap" | "swap seats" | "switch seats" | "other seat" => return ui(UiKind::Swap),
            "undo" | "take back" | "take it back" => return ui(UiKind::Undo),
            "redo" => return ui(UiKind::Redo),
            "no response" | "no resp" | "nr" | "let it resolve" => return cue(AiCue::NoResponse),
            "over to you" | "pass priority" => return cue(AiCue::Pass),
            // With a chain open, "pass" passes priority; otherwise it ends the turn.
            "pass" if !self.s.chain.is_empty() => return cue(AiCue::Pass),
            "go" | "go ahead" | "your move" | "your turn" | "ai go" => return cue(AiCue::YourMove),
            "done" | "done responding" | "i'm done" => return cue(AiCue::Done),
            "don't wait" | "dont wait" | "go on" => return cue(AiCue::DontWait),
            "catch up" | "catchup" => return Ok(Some(Parsed::Ui(Ui::new(UiKind::Cue, CUE_CATCH_UP)))),
            "respond" | "i respond" | "hold on" => return Ok(Some(Parsed::Ui(Ui::new(UiKind::Cue, CUE_RESPOND)))),
            _ => {}
        }
        let Some(first) = rest.first() else { return Ok(None) };
        let all = rest.join(" ");
        if matches!(head, "read" | "inspect") {
            return self.read_card(&all).map(Some);
        }
        if !matches!(head, "open" | "look" | "browse") {
            return Ok(None);
        }
        let what = kotlin::trim(without(&all, "at "));
        let asked = query_of(what);
        let pile = asked.as_ref().and_then(|q| match q.kind {
            QueryKind::Gy => Some(PileKind::Gy),
            QueryKind::Banished => Some(PileKind::Banished),
            QueryKind::Extra => Some(PileKind::Extra),
            QueryKind::Deck => Some(PileKind::Deck),
            _ => None,
        });
        if let (Some(q), Some(pile)) = (&asked, pile) {
            if q.theirs && self.s.solo {
                return problem(NO_OTHER);
            }
            let seat = if q.theirs { 1 - self.seat } else { self.seat };
            return Ok(Some(Parsed::Ui(Ui { seat: Some(seat), pile: Some(pile), ..Ui::new(UiKind::Open, what) })));
        }
        if head == "look" && first == "at" {
            return self.read_card(what).map(Some);
        }
        if head == "open" {
            return problem("Open which pile? gy, ogy, ban, oban, ex, oex, dk");
        }
        Ok(None)
    }

    fn read_card(&self, what: &str) -> Read<Parsed> {
        if let Some(q) = query_of(what) {
            return Ok(Parsed::Query(q));
        }
        let uid = Self::the(what, self.shown(what)?)?;
        Ok(Parsed::Ui(Ui { uid: Some(uid), ..Ui::new(UiKind::Read, what) }))
    }

    // ---- attacks, arrows, counters, materials -----------------------------------------------------------------------

    fn is_monster_zone(&self, uid: i32) -> bool {
        matches!(self.s.place_of(uid), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz))
    }

    fn mine(&self, uid: i32) -> bool {
        self.s.card(uid).is_some_and(|c| c.controller == self.seat)
    }

    /// "a X Y" is an attack when X is your monster on the field and Y their monster, or direct.
    fn attack_shape(&self, x: &str, y: &str) -> Result<bool, Thrown> {
        let Lookup::One(by) = self.on_field(x, Want::Any)? else { return Ok(false) };
        if !self.is_monster_zone(by) || !self.mine(by) {
            return Ok(false);
        }
        if DIRECT.contains(&y) {
            return Ok(true);
        }
        // A zone of theirs with nothing in it is said to be empty: a monster never goes over to them for it.
        if let Some(there) =
            notation::parse(y).filter(|c| !c.mine && c.kind == notation::Kind::Monster && c.index.is_some())
            && notation::at(self.s, &there, self.seat, self.secret)?.is_none()
        {
            return Ok(true);
        }
        let Lookup::One(t) = self.on_field(y, Want::Target)? else { return Ok(false) };
        Ok(self.is_monster_zone(t) && !self.mine(t))
    }

    fn attack(&self, line: &str) -> Read<Parsed> {
        let (by, at) = if line.starts_with("attack ") || line.starts_with("at ") {
            let rest = kotlin::trim(after(line, " "));
            let parts: Vec<&str> = rest.split(' ').collect();
            if let Some(with) = rest.strip_prefix("with ") {
                let by: Vec<&str> = with.split(' ').filter(|w| !DIRECT.contains(w)).collect();
                (kotlin::trim(&by.join(" ")).to_string(), "directly".to_string())
            } else if let Some((at, by)) = rest.rsplit_once(" with ") {
                (kotlin::trim(by).to_string(), kotlin::trim(at).to_string())
            } else if let ([by @ .., _], true) =
                (&parts[..], parts.len() >= 2 && DIRECT.contains(&parts[parts.len() - 1]))
            {
                // "attack m3 om1", "attack m3 direct": the attacker first.
                (by.join(" "), "directly".to_string())
            } else if let [by, at] = parts[..] {
                (by.to_string(), at.to_string())
            } else {
                return problem(
                    "Attack with which monster? \u{201c}attack arias with zeus\u{201d}, \u{201c}a m3 om1\u{201d}, or \
                     \u{201c}zeus attacks directly\u{201d}",
                );
            }
        } else {
            let (by, at) = line.split_once(" attacks ").unwrap_or((line, line));
            (kotlin::trim(by).to_string(), kotlin::trim(at).to_string())
        };
        let on = |q: &str, want: Want, whose: &str| match self.on_field(q, want)? {
            Lookup::None(m) if !is_coordinate(q) && m.choices.is_empty() => {
                problem(format!("No monster of {whose} matches \u{201c}{q}\u{201d}"))
            }
            l => Self::the(q, l),
        };
        let attacker = on(&by, Want::Any, "yours on the field")?;
        if !self.mine(attacker) {
            return problem("Attack with a monster you control");
        }
        let direct = DIRECT.contains(&at.as_str()) || kotlin::is_blank(&at);
        let host = if direct { None } else { Some(on(&at, Want::Target, "theirs")?) };
        if host.is_some_and(|u| self.mine(u)) {
            return problem("Attack a monster the other player controls");
        }
        // Through the verb, so the Battle Phase and the turn player are checked as a click is.
        let how = With { host, direct, ..With::default() };
        Ok(moves(self.verb(attacker, DuelVerb::Attack, &how)?.actions, "Attack"))
    }

    /// `verb` on a card, its problem the line's.
    fn verb(&self, uid: i32, verb: DuelVerb, how: &With<'_>) -> Read<verbs::VerbResult> {
        let r = verbs::actions(self.s, self.seat, uid, verb, self.catalog, how, &mut Cancels)?;
        match r.problem {
            Some(why) => problem(why),
            None => Ok(r),
        }
    }

    fn target_with(&self, rest: &[String]) -> Read<Parsed> {
        let body = rest.join(" ");
        let (target, by) = body.rsplit_once(" with ").unwrap_or((&body, &body));
        let (target, by) = (kotlin::trim(target), kotlin::trim(by));
        let from = Self::the(by, self.look(by, Want::Any)?)?;
        let to = Self::the(target, self.look(target, Want::Target)?)?;
        let arrow = action::Target { seat: self.seat, from: Some(from), to: vec![to], on: true };
        let said = format!("Target {} with {}", self.label(to, false), self.label(from, false));
        Ok(one(DuelAction::Target(arrow), said))
    }

    fn counter(&self, rest: &[String], at: usize) -> Read<Parsed> {
        let q = rest[..at].join(" ");
        if kotlin::is_blank(&q) {
            return problem("Counters on which card? \u{201c}counter m3 +2\u{201d}");
        }
        let Some(delta) = kotlin::to_int_or_null(without(&rest[at], "+")) else {
            return problem("That is too many counters");
        };
        if delta == 0 {
            return problem("How many counters? \u{201c}counter m3 +2\u{201d} or \u{201c}counter m3 -1\u{201d}");
        }
        let words = rest[at + 1..].join(" ");
        let kind = kotlin::trim(unended(unended(&words, " counters"), " counter"));
        let uid = Self::the(&q, self.look(&q, Want::Away)?)?;
        let mut kind = kind.to_string();
        if kind.is_empty() && delta < 0 {
            // Taken off without a kind: the first the card holds.
            let held = self.s.card(uid).and_then(|c| c.counters.0.first());
            kind = held.map(|(k, _)| k.clone()).unwrap_or_default();
        }
        let sign = if delta > 0 { "+" } else { "" };
        let said = format!("Counter {sign}{delta}: {}", self.label(uid, false));
        Ok(one(DuelAction::Counter(action::Counter { uid, delta, kind }), said))
    }

    fn detach(&self, at: &str) -> Read<Parsed> {
        let Some(host) = notation::at_word(self.s, at, self.seat, self.secret)? else {
            return problem(format!("Nothing is in {at}"));
        };
        let label = self.label(host, false);
        let Some(material) = self.s.card(host).and_then(|c| c.under.first().copied()) else {
            return problem(format!("{label} has no materials"));
        };
        let r = self.verb(material, DuelVerb::Detach, &With::default())?;
        Ok(moves(r.actions, format!("Detach from {label}")))
    }

    // ---- a verb and a card ----------------------------------------------------------------------------------------

    /// A destination zone: the old words ("m3", "emz left", "p1") or a coordinate ("om1", "ofz").
    fn dest_zone(&self, word: &str) -> Option<Zone> {
        if let Some(c) = notation::parse(word).filter(|c| c.kind.on_field())
            && let Place::Zone(z) = notation::to_place(&c, self.seat)
        {
            return Some(z);
        }
        zone_of(word, self.seat)
    }

    /// Whether words after "to" are a place: a zone, a pile, the deck's ends, the field, a coordinate.
    fn is_place(&self, d: &[String]) -> bool {
        let w = d.join(" ");
        self.dest_zone(&d.concat()).is_some()
            || pile_words::line(&w).is_some()
            || matches!(
                w.as_str(),
                "field" | "deck" | "top" | "deck top" | "top of deck" | "bottom" | "deck bottom" | "bottom of deck"
            )
            || (d.len() == 1 && is_coordinate(&w))
    }

    fn attach_host(&self, d: &str) -> Result<Lookup, Thrown> {
        Ok(match self.on_field(d, Want::Any)? {
            Lookup::One(uid) if !matches!(self.s.place_of(uid), Some(Place::Zone(_))) => {
                Lookup::None(Missing::new("Materials go under a card on the field"))
            }
            l => l,
        })
    }

    /// The words of a line read as a verb, a card, where it is from and where it goes.
    fn shape(&self, words: &[String]) -> Result<Shape, Thrown> {
        let first = words[0].as_str();
        // A verb key's letter is a verb only before a coordinate: "g om3", never "g" and a name.
        let key = letters::is_letter(first);
        let verb = verb_word(first).filter(|_| !key || words.get(1).is_some_and(|w| is_coordinate(w)));
        let body = if verb.is_some() { &words[1..] } else { words };
        let (position, tribute) = (position_named(first), first == TRIBUTE);
        let mut out =
            Shape { verb, body: body.to_vec(), defense: first == "def", position, tribute, ..Shape::default() };
        // "… to <destination>": the last one whose rest is a place, so a name with "to" in it stays whole.
        let mut whole: Option<bool> = None;
        for i in (1..body.len()).rev() {
            if !matches!(body[i].as_str(), "to" | "in" | "into" | "on" | "onto") {
                continue;
            }
            let d = tidied(&body[i + 1..]);
            if d.is_empty() {
                continue;
            }
            // A name after "to" is a host only when no verb says otherwise and the whole is no card's name.
            let mut host = false;
            if body[i] == "to" && matches!(verb, None | Some(DuelVerb::Attach)) {
                let named = match whole {
                    Some(named) => named,
                    None => self.names_card(&body.join(" "))?,
                };
                whole = Some(named);
                host = !named && matches!(self.attach_host(&d.join(" "))?, Lookup::One(_));
            }
            if self.is_place(&d) || host {
                out.dest = d;
                out.body.truncate(i);
                break;
            }
        }
        // "s h2 m3", "move m3 m4": a verb, a card, then a coordinate is where it goes.
        // Not the pile it comes from: "bfd ash from gy" (B1078).
        let comes = out.body.len() >= 2 && out.body[out.body.len() - 2] == "from";
        if out.dest.is_empty() && verb.is_some() && out.body.len() >= 2 && !comes && is_coordinate(last(&out.body)) {
            out.dest.extend(out.body.pop());
        }
        // "… from <pile>": the last "from" followed by a pile.
        for i in (1..out.body.len()).rev() {
            if out.body[i] != "from" {
                continue;
            }
            // "from hand def", as the log's combos were written until B1078: the position stands after the pile.
            let said = &out.body[i + 1..];
            let up = said.len() > 1 && matches!(last(said), "def" | "defense");
            let w = said[..said.len() - usize::from(up)].join(" ");
            let pile = pile_words::line(&w).or_else(|| pile_words::line(without(&w, "the ")));
            if pile.is_some() || w == "field" {
                out.from = pile;
                out.from_field = w == "field";
                out.defense |= up;
                out.body.truncate(i);
                break;
            }
        }
        // A verb after the name, unless the whole of it names a card.
        let tail = verb_word(last(&out.body)).filter(|_| !letters::is_letter(last(&out.body)));
        if out.verb.is_none() && out.dest.is_empty() && out.body.len() >= 2 && tail.is_some() {
            let named = self.names_card(&out.body.join(" "))?;
            if !named {
                out.tribute = last(&out.body) == TRIBUTE;
                out.verb = tail;
                out.position = out.body.pop().and_then(|w| position_named(&w));
            }
        }
        // A trailing position or "as continuous".
        out.body = tidied(&out.body);
        if matches!(last(&out.body), "def" | "defense") {
            out.defense = true;
            out.position = Some(CardPosition::FaceUpDef);
            out.body.pop();
        }
        if matches!(last(&out.body), "atk" | "attack") {
            out.position = Some(CardPosition::FaceUpAtk);
            out.body.pop();
        }
        if matches!(last(&out.body), "facedown" | "fd") && out.verb == Some(DuelVerb::Banish) {
            out.verb = Some(DuelVerb::BanishDown);
            out.body.pop();
        }
        Ok(out)
    }

    #[allow(clippy::too_many_lines)] // One line's reading, as Kotlin has it.
    fn card_command(&self, words: &[String]) -> Read<Parsed> {
        let Shape { mut verb, body, dest, from, from_field, defense, position, tribute } = self.shape(words)?;
        let (s, seat) = (self.s, self.seat);
        // A space no keyboard has (an em space, pasted) is no part of a name.
        let query = kotlin::trim(&body.join(" ")).to_string();
        if query.is_empty() {
            return problem("Which card?");
        }
        // A pile coordinate as a destination is that pile ("to ogy": the card goes to its owner's GY anyway).
        let coord = notation::parse(&dest.join(" ")).filter(|c| !c.kind.on_field());
        let hand_at = coord.filter(|c| c.kind == notation::Kind::Hand).and_then(|c| c.index);
        let d = match coord.map(|c| c.kind) {
            None => dest.join(" "),
            Some(notation::Kind::Hand) => "hand".to_string(),
            Some(notation::Kind::Gy) => "gy".to_string(),
            Some(notation::Kind::Banished) => "banished".to_string(),
            Some(notation::Kind::Extra) => "extra".to_string(),
            Some(_) => "deck".to_string(),
        };
        let pile = pile_words::line(&d);
        let zone = if dest.is_empty() || pile.is_some() { None } else { self.dest_zone(&dest.concat()) };
        let by_coord = is_coordinate(&query) || (WHOSE.find(&query).is_some() && is_coordinate(after(&query, " ")));
        let want = want_of(verb, &d, zone.is_some());
        let uid = Self::the(&query, self.search(&query, want, from, from_field, false)?)?;
        // A card the seat cannot see is reachable only by its coordinate, and only by verbs that need not know it.
        let blind = by_coord && !self.sees(uid);
        let name = self.label(uid, !by_coord);
        let named = if by_coord { Vec::new() } else { vec![uid] };
        let place = s.place_of(uid);
        let hand = match place {
            Some(Place::Pile(p)) if p.kind == PileKind::Hand => Some(p.seat),
            _ => None,
        };
        let card = s.card_value(uid)?;
        let kind = if blind { None } else { Some(verbs::kind_of(card, self.catalog)) };
        let spellish = matches!(kind, Some(CardKind::Spell | CardKind::Trap | CardKind::FieldSpell));
        // The default verb where it puts the card on the field, else `or`.
        let played = |or: DuelVerb| {
            Some(verbs::default_verb(s, seat, uid, self.catalog)).filter(|v| PLACING.contains(v)).unwrap_or(or)
        };

        let mut host = None;
        let mut place_zone = zone;
        if let Some(z) = zone {
            if verb == Some(DuelVerb::Attach) {
                // A material goes under the card in the zone named.
                host = s.at(&z)?;
                if host.is_none() {
                    let at = notation::slot_coord(&Place::Zone(z), seat).unwrap_or_default();
                    return problem(format!("Nothing is in {at} to attach to"));
                }
                place_zone = None;
            } else if verb.is_none() {
                verb = Some(match z.kind {
                    _ if matches!(place, Some(Place::Zone(_))) => DuelVerb::Move,
                    _ if blind => return blind_problem(Some(&dest.join(" "))),
                    ZoneKind::Monster | ZoneKind::Emz if spellish => DuelVerb::Place,
                    ZoneKind::Monster | ZoneKind::Emz => played(DuelVerb::Special),
                    // A Spell or Trap from the hand to its zone is played as it would be; anything else is placed.
                    _ if hand.is_some() && spellish => played(DuelVerb::Activate),
                    _ => DuelVerb::Place,
                });
            }
        } else if !dest.is_empty() {
            match (d.as_str(), hand_at, hand) {
                // The hand at a place: "move h3 to h1".
                (_, Some(at), Some(of)) if of == card.owner => {
                    let last = crate::duel::state::index_of(s.seat(of)?.hand.len()) - 1;
                    let to = Place::pile(of, PileKind::Hand, Some(at.min(last)));
                    let actions = vec![moved(uid, to, "return")];
                    let said = format!("Move in the hand: {name}");
                    return Ok(Parsed::Actions(Moves { actions, said, named, whole: false }));
                }
                ("deck" | "top" | "deck top" | "top of deck", ..) => {
                    if matches!(verb, None | Some(DuelVerb::Default)) {
                        verb = Some(DuelVerb::DeckTop);
                    }
                }
                ("bottom" | "deck bottom" | "bottom of deck", ..) => verb = Some(DuelVerb::DeckBottom),
                ("deck shuffled" | "deck and shuffle" | "shuffled deck" | "shuffle", ..) => {
                    verb = Some(DuelVerb::DeckShuffle);
                }
                ("field", ..) => {
                    if blind {
                        return blind_problem(Some("field"));
                    }
                    let field_spell = kind == Some(CardKind::FieldSpell);
                    if verb == Some(DuelVerb::Place) || (verb.is_none() && field_spell) {
                        verb = Some(DuelVerb::Place);
                        if field_spell {
                            place_zone = Some(Zone { seat, kind: ZoneKind::Field, index: 0 });
                        }
                    } else if verb.is_none() {
                        verb = Some(played(DuelVerb::Special));
                    }
                }
                _ => {
                    if let Some(pile) = pile {
                        verb = Some(match pile {
                            PileKind::Hand => DuelVerb::Hand,
                            PileKind::Deck => DuelVerb::DeckTop,
                            PileKind::Extra => DuelVerb::Extra,
                            PileKind::Gy => DuelVerb::Grave,
                            PileKind::Banished if verb == Some(DuelVerb::BanishDown) => DuelVerb::BanishDown,
                            PileKind::Banished => DuelVerb::Banish,
                        });
                    } else {
                        host = Some(match self.attach_host(&d)? {
                            Lookup::None(_) => {
                                return problem(format!(
                                    "Where is \u{201c}{d}\u{201d}? Try hand, gy, deck, m3, s2, emz left, fz, or a \
                                     card on the field"
                                ));
                            }
                            l => Self::the(&d, l)?,
                        });
                        verb = Some(DuelVerb::Attach);
                    }
                }
            }
        }
        let verb = verb.unwrap_or(DuelVerb::Default);
        if blind && !BLIND.contains(&verb) {
            return blind_problem(None);
        }
        if verb == DuelVerb::Move && place_zone.is_none() {
            return problem(format!("Move {name} where? \u{201c}move {query} to m4\u{201d}"));
        }
        // A name and then "shortcut": the same Shortcut, its effect asked.
        if verb == DuelVerb::Shortcut {
            let ask = ShortcutAsk::Use { uid, effect: None, answers: ShortcutAnswers::default() };
            return Ok(Parsed::Shortcut { ask, said: format!("Shortcut: {name}") });
        }
        // The position named is the one it takes: never the other, because it stands in that one already.
        if verb == DuelVerb::Position && card.face_up() && position == Some(card.pos) {
            let at = if card.defense() { "Defense" } else { "Attack" };
            return problem(format!("{name} is in {at} Position already"));
        }
        if let Some(why) = place_zone
            .filter(|z| z.kind == ZoneKind::Field)
            .and_then(|_| verbs::field_zone((!blind).then_some(&**card), self.catalog))
        {
            return problem(why);
        }
        let how = With { zone: place_zone, host, over: self.over, ..With::default() };
        let r = verbs::actions(s, seat, uid, verb, self.catalog, &how, &mut Cancels)?;
        if r.needs_host {
            return problem(format!("Attach {name} to which card? \u{201c}attach {query} to <card>\u{201d}"));
        }
        if r.needs_target {
            return problem(format!(
                "Attack what with {name}? \u{201c}{query} attacks <card>\u{201d}, or \u{201c}{query} attacks \
                 directly\u{201d}"
            ));
        }
        if let Some(why) = r.problem {
            return problem(why);
        }
        let mut actions = r.actions;
        // A zone named outright is always where the card goes; a command that would move nothing there is refused.
        if let Some(z) = place_zone {
            let there = |a: &DuelAction| {
                matches!(a, DuelAction::Move(m)
                    if matches!(m.to, Place::Zone(to) if to.kind == z.kind && to.index == z.index))
            };
            if !actions.iter().any(there) {
                let zone = words::zone_name(&z, Some(s));
                return problem(format!(
                    "That would not put {name} in {zone}. Try \u{201c}place {query} in {}\u{201d}",
                    dest.join(" ")
                ));
            }
        }
        // "summon … def": the monster comes in face-up Defense.
        if defense {
            for a in &mut actions {
                if let DuelAction::Move(m) = a
                    && m.pos == Some(CardPosition::FaceUpAtk)
                    && matches!(m.to, Place::Zone(_))
                {
                    m.pos = Some(CardPosition::FaceUpDef);
                }
            }
        }
        if tribute {
            self.tributed(&mut actions);
        }
        let shown = if verb == DuelVerb::Default { verbs::default_verb(s, seat, uid, self.catalog) } else { verb };
        let given = actions.iter().any(|a| matches!(a, DuelAction::Move(m) if m.how.as_deref() == Some(TRIBUTE)));
        let said = format!("{}: {name}", if tribute && given { "Tribute" } else { shown.label() });
        Ok(Parsed::Actions(Moves { actions, said, named, whole: false }))
    }
}

/// A line read as a verb, a card, where it is from and where it goes.
#[derive(Default)]
struct Shape {
    verb: Option<DuelVerb>,
    body: Vec<String>,
    dest: Vec<String>,
    from: Option<PileKind>,
    from_field: bool,
    defense: bool,
    /// The Battle Position asked for by name: "p m3 atk", "def m3".
    position: Option<CardPosition>,
    /// Said by the word "tribute".
    tribute: bool,
}

/// "atk" or "def" as a Battle Position.
fn position_named(word: &str) -> Option<CardPosition> {
    match word {
        "atk" | "attack" => Some(CardPosition::FaceUpAtk),
        "def" | "defense" => Some(CardPosition::FaceUpDef),
        _ => None,
    }
}

fn blind_problem<T>(dest: Option<&str>) -> Read<T> {
    let to = dest.map(|d| format!(" (\u{201c}move \u{2026} to {d}\u{201d})")).unwrap_or_default();
    problem(format!(
        "You cannot see that card, so say what to do with it: target, attack, flip, gy, banish, hand, deck, move, \
         attach or counter{to}"
    ))
}

fn want_of(verb: Option<DuelVerb>, dest: &str, zone: bool) -> Want {
    match verb {
        Some(DuelVerb::Target) => Want::Target,
        Some(DuelVerb::Hand) => Want::Hand,
        _ if dest == "hand" => Want::Hand,
        Some(
            DuelVerb::Grave
            | DuelVerb::Banish
            | DuelVerb::BanishDown
            | DuelVerb::DeckTop
            | DuelVerb::DeckBottom
            | DuelVerb::DeckShuffle
            | DuelVerb::Extra
            | DuelVerb::Attach
            | DuelVerb::Flip
            | DuelVerb::Position
            | DuelVerb::Move,
        ) => Want::Away,
        _ if matches!(
            dest,
            "gy" | "grave" | "graveyard" | "banish" | "banished" | "deck" | "bottom" | "extra" | "ed"
        ) =>
        {
            Want::Away
        }
        Some(v) if PLACING.contains(&v) || v == DuelVerb::Place => Want::Play,
        _ if zone => Want::Play,
        _ => Want::Any,
    }
}
