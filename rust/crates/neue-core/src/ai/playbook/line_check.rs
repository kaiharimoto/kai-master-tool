//! `core/ai/playbook/LineCheck.kt`: what checking a playbook line on the effects engine found, in words, and what it does
//! to the entry: only a verified run sets [`Play::check`], and one that found the line does not follow lets an earlier
//! engine check go.
//!
//! The run itself (`LineCheck.run`) follows the line with `LineFollow`, which ends a turn by the goldfish's own search:
//! that search is not ported, so the run is left to the harness's slice (R6.6).
//!
//! Parity lane: `ai-line-check`.

use crate::ai::take;

use super::line_read;
use super::playbook::{Check, Confidence, ENGINE, Play, Playbook, line_print};

/// `LineCheck.MOST`: entries one call checks at most.
pub const MOST: i32 = 5;
/// `LineCheck.SECONDS`: and the seconds it may take.
pub const SECONDS: i32 = 60;
/// `LineCheck.SEEDS`: deck orders a line must follow on when a script reads the Deck's order.
pub const SEEDS: i32 = 3;

/// `Verdict.Verified`: every step followed in order, the board met, no script with an open warning used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    /// `seeds`.
    pub seeds: Vec<i64>,
    /// `first`.
    pub first: bool,
    /// `steps`.
    pub steps: i32,
    /// `used`: the cards whose scripts the line used.
    pub used: Vec<i32>,
    /// `untested`: and of those, the ones no test has checked.
    pub untested: Vec<i32>,
    /// `library`.
    pub library: String,
    /// `moves`.
    pub moves: i32,
    /// `spare`: cards besides its needs it spent where any card would do.
    pub spare: i32,
    /// `extra`: cards whose effects it used though no step names them.
    pub extra: Vec<i32>,
}

/// `Verdict`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// `Verified`.
    Verified(Verified),
    /// `Stopped`: every way was searched and none made step `at` (-1 the hand itself, the steps' count the board).
    Stopped {
        /// `at`.
        at: i32,
        /// `why`.
        why: String,
    },
    /// `Undecided`: the search was cut short: nothing is proven either way.
    Undecided {
        /// `at`: the furthest step.
        at: i32,
        /// `why`.
        why: String,
    },
    /// `NotDecidable`: cards the line needs that no trusted script plays.
    NotDecidable {
        /// `cards`.
        cards: Vec<i32>,
    },
    /// `Unread`: what the entry says that could not be read.
    Unread {
        /// `words`.
        words: Vec<String>,
    },
    /// `Warned`: it follows only through scripts with warnings the person has not accepted.
    Warned {
        /// `cards`.
        cards: Vec<i32>,
    },
    /// `Leans`: it follows only by spending a card besides its needs that an effect asks for by kind.
    Leans {
        /// `why`.
        why: String,
    },
}

/// A card's name by its code.
type Name<'a> = &'a dyn Fn(i32) -> String;

fn names(cards: &[i32], name: Name<'_>) -> String {
    cards.iter().map(|c| name(*c)).collect::<Vec<_>>().join(", ")
}

/// `LineCheck.note(v, name)`: what a verified check proves, in words: the check's note.
#[must_use]
pub fn note(v: &Verified, name: Name<'_>) -> String {
    let s = |n: i32| if n == 1 { "" } else { "s" };
    let order = match v.seeds.as_slice() {
        [one] => format!("seed {one})"),
        many => {
            let (from, to) = (many.first().unwrap_or(&0), many.last().unwrap_or(&0));
            format!("deck orders {from}–{to})")
        }
    };
    let mut out = format!(
        "Followed its {} step{} in order, card by card, on the written effects (going {}, {order}: the hand held its needs \
         and only cards that do nothing, and the turn ended on its board.",
        v.steps,
        s(v.steps),
        if v.first { "first" } else { "second" },
    );
    if v.spare > 0 {
        out += &format!(
            " It spent {} card{} besides its needs where any card would do (a cost such as “discard 1 card”).",
            v.spare,
            s(v.spare)
        );
    }
    if !v.extra.is_empty() {
        out += &format!(" It also used {}, which no step names (a trigger on the way).", names(&v.extra, name));
    }
    if !v.untested.is_empty() {
        out += &format!(
            " Untested scripts: {} — the line works as they are written; no test has checked them.",
            names(&v.untested, name)
        );
    }
    out
}

/// `LineCheck.check(play, v, deck, at, name)`: the check a verified run sets on `play`, `deck` the deck's print.
#[must_use]
pub fn check(play: &Play, v: &Verified, deck: &str, at: i64, name: Name<'_>) -> Check {
    Check {
        tool: ENGINE.to_string(),
        at,
        seed: v.seeds.first().copied(),
        note: note(v, name),
        entry: line_print(play),
        deck: deck.to_string(),
        library: v.library.clone(),
        first: Some(v.first),
        cards: crate::ai::distinct(v.used.iter().copied()),
    }
}

/// `LineCheck.words(play, v, name)`: a verdict in words, for the answer.
#[must_use]
pub fn words(play: &Play, v: &Verdict, name: Name<'_>) -> String {
    let head = format!("{} “{}”", play.id, take(&play.title, 80));
    let made = |at: i32| usize::try_from(at).is_ok_and(|at| at >= play.steps.len());
    let step = |at: i32| {
        let Some(s) = usize::try_from(at).ok().and_then(|i| play.steps.get(i)) else { return "the board".to_string() };
        let verb = line_read::verb(&s.action).map(|v| format!(", read as its {}", v.words())).unwrap_or_default();
        format!("step {} ({}: {}{verb})", at + 1, s.card, take(&s.action, 80))
    };
    match v {
        Verdict::Verified(v) => format!("{head}: verified. {}", note(v, name)),
        Verdict::Stopped { at, why } if *at < 0 => format!("{head}: not verified — {why}."),
        Verdict::Stopped { at, why } if made(*at) => {
            format!("{head}: not verified — {why}. The end board as read: {}.", take(&play.end_board, 200))
        }
        Verdict::Stopped { at, why } => format!(
            "{head}: not verified — it stops at {}: {why}. Every way was searched, with only its needs and cards that do \
             nothing in hand.",
            step(*at)
        ),
        Verdict::Undecided { at, why } => {
            let furthest = if made(*at) { "every step made".to_string() } else { step(*at) };
            format!("{head}: undecided — {why}; the furthest it had got was {furthest}. Nothing is proven either way.")
        }
        Verdict::NotDecidable { cards } => {
            let (have, play) = if cards.len() == 1 { ("has", "it plays") } else { ("have", "they play") };
            format!(
                "{head}: cannot be decided — {} {have} no written effect the engine trusts, so {play} as cards that do \
                 nothing. fx_request offers them to the person to have them written.",
                names(cards, name)
            )
        }
        Verdict::Unread { words } => format!(
            "{head}: not read — {}. Write the steps with card names as printed, and the end board as cards and where they \
             end, e.g. “Card A, Card B on the field; Card C in GY; set Card D; Card E in hand; Card F banished”.",
            words.join("; ")
        ),
        Verdict::Warned { cards } => format!(
            "{head}: it follows, but only through scripts with warnings the person has not accepted: {}. Not verified until \
             they accept or fix them in the Effects app.",
            names(cards, name)
        ),
        Verdict::Leans { why } => {
            format!("{head}: not verified — {why}. Name the card it spends in needs, then check it again.")
        }
    }
}

/// `LineCheck.Applied`: the playbook after, what to say, and whether it changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// `book`.
    pub book: Playbook,
    /// `words`.
    pub words: String,
    /// `changed`.
    pub changed: bool,
}

/// `LineCheck.apply(book, id, ran, verdict, check, now)`: a verdict kept on an entry, read again after the run: only when
/// its print is still `ran`. Verified sets `check`; a run that found it does not follow lets an earlier engine check go;
/// undecided changes nothing.
#[must_use]
pub fn apply(book: &Playbook, id: &str, ran: &str, verdict: &Verdict, check: Option<&Check>, now: i64) -> Applied {
    let kept = |words: String| Applied { book: book.clone(), words, changed: false };
    let Some(e) = book.entry(id) else { return kept(format!("{id} is gone: nothing kept.")) };
    if line_print(e) != ran {
        return kept(format!("{id} changed while it was checked: nothing kept — check it again."));
    }
    let by = e.check.as_ref().map(|c| c.tool.as_str());
    match verdict {
        Verdict::Verified(_) => {
            let Some(c) = check else { return kept(String::new()) };
            // A line the Mapper made and kept is proven by its own moves played again: that proof stays.
            if let Some(tool) = by.filter(|t| e.checked() && *t != ENGINE) {
                return kept(format!("{id} is already proven by the {tool}: its proof is kept."));
            }
            let proven = Play {
                check: Some(c.clone()),
                confidence: Confidence::Verified,
                updated_at: e.updated_at.max(now),
                ..e.clone()
            };
            Applied { book: book.with(&proven), words: format!("Kept on {id}: verified by the engine."), changed: true }
        }
        Verdict::Undecided { .. } => kept(String::new()),
        _ => match by {
            Some(ENGINE) => {
                let let_go = Play { check: None, updated_at: e.updated_at.max(now), ..e.clone() };
                let words =
                    format!("Its earlier engine check no longer stands and is removed: {id} is no longer verified.");
                Applied { book: book.with(&let_go), words, changed: true }
            }
            // The Mapper's proof is its own moves played again, not a reading of the entry's words: it stands.
            Some(tool) if e.checked() => kept(format!(
                "{id} stays proven by the {tool}, which played its own moves again; this check followed its words."
            )),
            _ => kept(String::new()),
        },
    }
}
