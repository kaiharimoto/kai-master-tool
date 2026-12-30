//! A deck's goals: each in the person's words, why it matters for winning, what proves it done, what was tried, what is next, and
//! why it was dropped.
//!
//! **Who writes what.** The person's words are the person's: nothing of Ai's changes, ends or drops them by saying so.
//! Ai may say why, what is next and, once and while there is none, what would prove it ([`suggest`]). Whether a goal moved, is done or is
//! dropped is written by code ([`super::judge`]).

use std::collections::BTreeMap;

use crate::ai::memory::ai_memory;
use crate::ai::take;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// The shape's version. One written by a later app is read by nobody here, and never written over.
pub const VERSION: i32 = 1;
/// The folder under `<data>/ai/`.
pub const FOLDER: &str = "goals";

/// Written by the person's own hand.
pub const PERSON: &str = "person";
/// Taken by the app from what a deck needs.
pub const APP: &str = "app";
/// Set by Claude at the desk, for the person.
pub const CLAUDE: &str = "claude";

/// Being worked towards, or waiting for its turn.
pub const OPEN: &str = "open";
/// What proves it stands.
pub const DONE: &str = "done";
/// Left, and [`Ending::why`] says why.
pub const DROPPED: &str = "dropped";

/// A line of the playbook the engine followed to its board.
pub const LINE: &str = "line";
/// Any other entry of the playbook that a run or a source the app compared proves.
pub const ENTRY: &str = "entry";
/// A chapter of the guide that passed the check.
pub const CHAPTER: &str = "chapter";
/// A siding plan that is legal, even and playable with the deck.
pub const PLAN: &str = "siding";
/// A question the person answered.
pub const QUESTION: &str = "question";
/// Simulated matches that both versions played on the same hands, and the newer won.
pub const WON: &str = "won";
/// What may prove a goal. All of it is told by code.
pub const PROOFS: &[&str] = &[LINE, ENTRY, CHAPTER, PLAN, QUESTION, WON];

/// How long a goal's words may be, and each other thing that is said of it.
pub const WORDS_MAX: usize = 400;
/// How many proofs a goal may ask for, and how many of one kind.
pub const PROOFS_MAX: usize = 12;
/// See [`PROOFS_MAX`].
pub const COUNT_MAX: i32 = 50;

/// How long a part's name may be.
const OF_MAX: usize = 120;

kotlinx_class! {
    /// What would prove a goal, or a part of it: so many of a kind, about one thing.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Wanted {
        /// One of [`PROOFS`].
        "kind" => pub kind: String,
        /// The part of the deck it is about, as [`crate::ai::swarm::rate::parts`] names them; empty for any.
        "of" => pub of: String = String::new(),
        /// How many.
        "count" => pub count: i32 = 1,
    }
}

kotlinx_class! {
    /// What a goal is worth to whoever wants to win: how often it comes up, in what share of the field, and what a mistake there costs.
    /// Each from 0 to 1, computed by the app.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Weight {
        /// The share of games it comes up in.
        "often" => pub often: f64 = 1.0,
        /// The share of the field it is about.
        "share" => pub share: f64 = 1.0,
        /// The chance of winning a mistake there costs.
        "cost" => pub cost: f64 = 1.0,
        /// Where the three come from, in words.
        "from" => pub from: String = String::new(),
    }
}

kotlinx_class! {
    /// A piece of work done for a goal, and what came of it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Piece {
        /// When it ended.
        "at" => pub at: i64,
        /// The conversation or campaign it was done in.
        "run" => pub run: String = String::new(),
        /// What it set out to do.
        "did" => pub did: String = String::new(),
        /// The keys of what it proved that was new ([`Goal::found`]). Written by code.
        "found" => pub found: Vec<String> = Vec::new(),
        /// What of it was refused, and why, so that nobody writes it again.
        "refused" => pub refused: Vec<String> = Vec::new(),
        /// It read from outside the app: its words are for the person, and no other work is told them.
        "outside" => pub outside: bool = false,
    }
}

kotlinx_class! {
    /// A proof found for a goal.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Found {
        /// One of [`PROOFS`].
        "kind" => pub kind: String,
        /// The part it is about.
        "of" => pub of: String = String::new(),
        /// What it says, for a person to read.
        "says" => pub says: String = String::new(),
        /// When it was found; for what stood before the goal, when the goal began.
        "at" => pub at: i64 = 0,
        /// It stood before any work was done for the goal: it counts towards it, and moved nothing.
        "before" => pub before: bool = false,
        /// It no longer stands, since then: the deck changed, or it was disproved, or undone.
        "gone" => pub gone: Option<i64> = None,
    }
}

kotlinx_class! {
    /// Why a goal is over.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Ending {
        /// When.
        "at" => pub at: i64,
        /// Why, in words.
        "why" => pub why: String,
        /// Who ended it: [`APP`], [`PERSON`] or [`CLAUDE`].
        "by" => pub by: String = APP.to_string(),
        /// The deck as it was: another version may bring a dropped goal back.
        "print" => pub print: String = String::new(),
    }
}

kotlinx_class! {
    /// One goal.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Goal {
        /// What it is, in the words of whoever set it.
        "words" => pub words: String,
        /// Who: [`PERSON`], [`APP`] or [`CLAUDE`].
        "by" => pub by: String = APP.to_string(),
        /// Why it matters for winning.
        "why" => pub why: String = String::new(),
        /// The part of the deck it is about, as [`crate::ai::swarm::rate::parts`] names them; empty where it is about none.
        "part" => pub part: String = String::new(),
        /// What proves it done. With none it is never done.
        "proves" => pub proves: Vec<Wanted> = Vec::new(),
        /// What it is worth; none where the app cannot tell.
        "weight" => pub weight: Option<Weight> = None,
        /// When the above last changed.
        "saidAt" => pub said_at: i64 = 0,
        /// [`OPEN`], [`DONE`] or [`DROPPED`].
        "state" => pub state: String = OPEN.to_string(),
        /// What comes next for it.
        "next" => pub next: String = String::new(),
        /// Which of Ai's own words here, "why" and "next", come from work that read from outside the app. They are for the person, and
        /// no other work is told them: it would take a page's words for the app's.
        "outside" => pub outside: Vec<String> = Vec::new(),
        /// Why it is over.
        "ended" => pub ended: Option<Ending> = None,
        /// When its state or what is next last changed.
        "changedAt" => pub changed_at: i64 = 0,
        /// When it was set.
        "madeAt" => pub made_at: i64 = 0,
        /// When it was last taken up again; what was tried before that is told, and counts no more against it.
        "againAt" => pub again_at: i64 = 0,
        /// What was tried, by an id of its own.
        "tried" => pub tried: BTreeMap<String, Piece> = BTreeMap::new(),
        /// What was proven for it, by the proof's key.
        "found" => pub found: BTreeMap<String, Found> = BTreeMap::new(),
    }
}

kotlinx_class! {
    /// A run that found nothing worthwhile left to do, written down: the only way but its time that a run may end.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NothingLeft {
        /// When.
        "at" => pub at: i64,
        /// Why, in words.
        "why" => pub why: String,
        /// The deck as it was.
        "print" => pub print: String = String::new(),
    }
}

kotlinx_class! {
    /// A deck's goals, by their ids.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GoalBook {
        /// The deck.
        "deckId" => pub deck_id: String,
        /// [`VERSION`].
        "version" => pub version: i32 = VERSION,
        /// Each goal. One the app took is named by its part, so that two devices that take the same one have one.
        "goals" => pub goals: BTreeMap<String, Goal> = BTreeMap::new(),
        /// When a run last found nothing left.
        "nothingLeft" => pub nothing_left: Option<NothingLeft> = None,
    }
}

impl GoalBook {
    /// No goals yet, for `deck`.
    #[must_use]
    pub fn new(deck: &str) -> Self {
        Self { deck_id: deck.to_string(), version: VERSION, goals: BTreeMap::new(), nothing_left: None }
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

/// `ai/goals/<deck>.json`, under `<data>/ai/`.
#[must_use]
pub fn path(deck: &str) -> String {
    let safe = ai_memory::safe_id(deck);
    format!("{FOLDER}/{}.json", if kotlin::is_blank(&safe) { "deck" } else { &safe })
}

/// The goals `text` holds. None where it does not read, or a later app wrote it: such a file is left as it is and said, never taken for
/// an empty one.
#[must_use]
pub fn read(text: &str) -> Option<GoalBook> {
    kotlinx::decode::<GoalBook>(text, &JSON).ok().filter(|book| book.version <= VERSION)
}

/// The text to keep.
///
/// # Errors
///
/// A weight is no number.
pub fn write(book: &GoalBook) -> Result<String, Failure> {
    kotlinx::encode(book, &JSON)
}

/// A goal set by `by` in `words`: the person's own ([`PERSON`]) or, for them, Claude's.
#[must_use]
pub fn goal(by: &str, words: &str, why: &str, part: &str, now: i64) -> Goal {
    Goal {
        words: said(words),
        by: by.to_string(),
        why: said(why),
        part: part.to_string(),
        proves: Vec::new(),
        weight: None,
        said_at: now,
        state: OPEN.to_string(),
        next: String::new(),
        outside: Vec::new(),
        ended: None,
        changed_at: now,
        made_at: now,
        again_at: now,
        tried: BTreeMap::new(),
        found: BTreeMap::new(),
    }
}

/// Words as they are kept: as they were said, less the blanks around them, and no longer than a goal's may be.
fn said(words: &str) -> String {
    take(kotlin::trim(words), WORDS_MAX)
}

/// What Ai says of a goal; what is none is left as it was.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Suggested {
    /// Why it matters for winning.
    pub why: Option<String>,
    /// What comes next.
    pub next: Option<String>,
    /// What would prove it done.
    pub proves: Option<Vec<Wanted>>,
    /// The work that says it read from outside the app.
    pub outside: bool,
}

/// What Ai says of a goal, taken into it. The person's own why stands, and what proves a goal is said once: whoever does the work
/// does not lower what it is measured by.
///
/// # Errors
///
/// Why nothing of it was taken, in words for the model.
pub fn suggest(goal: &Goal, says: &Suggested, now: i64) -> Result<Goal, String> {
    let mut out = goal.clone();
    if goal.state != OPEN {
        return Err(format!("This goal is {}: only the person takes it up again.", goal.state));
    }
    if let Some(why) = says.why.as_deref().map(said).filter(|w| !w.is_empty() && *w != goal.why) {
        if goal.by == PERSON && !goal.why.is_empty() {
            return Err("Why this goal matters is in the person's own words, and stays as it is.".to_string());
        }
        out.why = why;
        came(&mut out, "why", says.outside);
        out.said_at = now;
    }
    if let Some(proves) = &says.proves {
        if !goal.proves.is_empty() && *proves != goal.proves {
            return Err(
                "What proves this goal is set already, and only the person changes it: whoever does the work does not lower its measure."
                    .to_string(),
            );
        }
        let proves = wanted(proves)?;
        if goal.proves.is_empty() {
            out.proves = proves;
            out.said_at = now;
        }
    }
    if let Some(next) = says.next.as_deref().map(|n| one_line::flat(n, WORDS_MAX)).filter(|n| *n != goal.next) {
        out.next = next;
        came(&mut out, "next", says.outside);
        out.changed_at = now;
    }
    Ok(out)
}

/// Whether `what` of a goal's words came from outside the app.
fn came(goal: &mut Goal, what: &str, outside: bool) {
    goal.outside.retain(|w| w != what);
    if outside {
        goal.outside.push(what.to_string());
        goal.outside.sort();
    }
}

/// The person's own edit of a goal, or Claude's for them: its words, why, and what proves it, as they now stand. Whoever's it was, it is
/// theirs from here on.
///
/// # Errors
///
/// What proves it may not be set so, or there are no words.
pub fn reworded(goal: &Goal, by: &str, words: &str, why: &str, proves: &[Wanted], now: i64) -> Result<Goal, String> {
    let words = said(words);
    if words.is_empty() {
        return Err("A goal needs words.".to_string());
    }
    let proves = if proves.is_empty() { Vec::new() } else { wanted(proves)? };
    let mut out = Goal { words, why: said(why), by: by.to_string(), proves, said_at: now, ..goal.clone() };
    came(&mut out, "why", false);
    Ok(out)
}

/// What proves a goal, as it may be set.
///
/// # Errors
///
/// Why not, in words for whoever sets it.
pub fn wanted(proves: &[Wanted]) -> Result<Vec<Wanted>, String> {
    if proves.is_empty() || proves.len() > PROOFS_MAX {
        return Err(format!("Say what proves it: 1 to {PROOFS_MAX} kinds of proof."));
    }
    if let Some(w) = proves.iter().find(|w| !PROOFS.contains(&w.kind.as_str())) {
        let kind = one_line::quoted(&w.kind, 40);
        return Err(format!("{kind} is no kind of proof the app can tell. It can tell {}.", PROOFS.join(", ")));
    }
    if proves.iter().any(|w| !(1..=COUNT_MAX).contains(&w.count)) {
        return Err(format!("Each proof is asked for 1 to {COUNT_MAX} times."));
    }
    let mut out: Vec<Wanted> = Vec::new();
    for w in proves {
        let of = one_line::flat(&w.of, OF_MAX);
        if out.iter().any(|o| o.kind == w.kind && o.of == of) {
            return Err(format!("{} is asked for twice: say one count for it.", w.kind));
        }
        out.push(Wanted { kind: w.kind.clone(), of, count: w.count });
    }
    Ok(out)
}

/// `goal` ended by a person's word, or Claude's for them: `why` is what they said, if anything.
#[must_use]
pub fn dropped_by(goal: &Goal, by: &str, why: &str, print: &str, now: i64) -> Goal {
    let why = Some(said(why)).filter(|w| !w.is_empty()).unwrap_or_else(|| "It was put aside by hand.".to_string());
    ended(goal, DROPPED, by, why, print, now)
}

/// `goal` taken up again: what was tried stays, and counts no more against it.
#[must_use]
pub fn again(goal: &Goal, now: i64) -> Goal {
    Goal { state: OPEN.to_string(), ended: None, changed_at: now, again_at: now, ..goal.clone() }
}

pub(super) fn ended(goal: &Goal, state: &str, by: &str, why: String, print: &str, now: i64) -> Goal {
    let ended = Some(Ending { at: now, why, by: by.to_string(), print: print.to_string() });
    Goal { state: state.to_string(), next: String::new(), ended, changed_at: now, ..goal.clone() }
}
