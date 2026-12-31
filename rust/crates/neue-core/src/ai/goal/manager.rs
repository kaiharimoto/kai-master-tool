//! A run that goes from goal to goal (`docs/IMPROVEMENTS.md` 127): after each piece of its work, which is one answer of its orchestrator's
//! with all that its agents did for it, the app looks at what is proven, writes down what came of it, and says what is next. It is
//! the orchestrator's supervisor in a night's run on one deck; the budget, Stop and the switch that ends Ai stand over it as over any run.

use std::collections::BTreeMap;

pub use super::judge::Fact;
use super::judge::Held;
use super::judge::{self, Next, Offered, Step};
use super::record::{self, APP, Goal, GoalBook, OPEN, Piece};
use crate::ai::chat::{ChatTurn, Role};
use crate::ai::crew::run_profile::{NONE, RunProfile};
use crate::ai::crew::{crew_carry_on, crew_log};
use crate::ai::distinct;
use crate::ai::memory::ai_memory;
use crate::ai::tool_tiers::OFF;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

/// How long the words of a piece of work and of a refusal may be.
const DID_MAX: usize = 160;
/// How many refusals of a piece are kept.
const REFUSED_MOST: usize = 8;

/// So many pieces of work are a run's most, whatever they move and however long its time is: a second bound beside the budget.
pub const PIECES: i32 = 120;

kotlinx_class! {
    /// What a swarm is about, kept beside its crew's log: the app may close under it. On this device alone.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct GoalRun {
        /// The deck, whichever is opened meanwhile.
        "deck" => pub deck: String,
        /// Whether it works on that deck's goals.
        "works" => pub works: bool = false,
        /// The goal it was begun with, by its id in the deck's book.
        "first" => pub first: String = String::new(),
        /// The words that asked for it.
        "asked" => pub asked: String = String::new(),
        /// The goal it works on now.
        "goal" => pub goal: String = String::new(),
        /// All that was proven until the piece of work under way began, what is gone since too.
        "known" => pub known: Vec<Fact> = Vec::new(),
        /// How many turns the conversation had then.
        "turns" => pub turns: i32 = 0,
        /// How many pieces this run has done.
        "pieces" => pub pieces: i32 = 0,
        /// The chapters that said again what others do, by their keys: it was told of each once.
        "again" => pub again: Vec<String> = Vec::new(),
        /// The goals in somebody's words that are worked on here, as this device left them, by their ids.
        "held" => pub held: BTreeMap<String, Held> = BTreeMap::new(),
        /// The connection the swarm began on, by its id: nothing carries it on by itself on another.
        "on" => pub on: String = String::new(),
    }
}

impl GoalRun {
    /// A swarm about `deck` that works on no goals.
    #[must_use]
    pub fn about(deck: &str) -> Self {
        Self { deck: deck.to_string(), ..Self::default() }
    }

    /// All that is proven by now counts for no work done from here on.
    #[must_use]
    pub fn from_here(&self, facts: &[Fact]) -> Self {
        let mut known = self.known.clone();
        for fact in facts {
            match known.iter_mut().find(|f| f.key == fact.key) {
                Some(was) => was.clone_from(fact),
                None => known.push(fact.clone()),
            }
        }
        Self { known, ..self.clone() }
    }

    /// The run once what proves the goal it works on was said, and that is `goal` now: what is proven by then counts for nothing, and the measure
    /// is this device's to keep.
    #[must_use]
    pub fn measured(&self, goal: &Goal, facts: &[Fact], now: i64) -> Self {
        let mut run = self.from_here(facts);
        if goal.by != APP {
            run.held.insert(self.goal.clone(), Held::of(goal, now));
        }
        run
    }

    /// The run once the goal `id` was said anew at this desk, `was` before and `goal` now: it is held in those words, and by that measure where
    /// the measure is what was said. What a file from elsewhere made of the measure meanwhile is not taken over with the words.
    #[must_use]
    pub fn said_here(&self, id: &str, was: &Goal, goal: &Goal, now: i64) -> Self {
        let mut run = self.clone();
        if let Some(own) = run.held.get_mut(id).filter(|own| own.words == was.words) {
            own.words.clone_from(&goal.words);
            if goal.measured != was.measured {
                own.proves.clone_from(&goal.proves);
                own.measure_by.clone_from(&goal.measure_by);
                own.measured = goal.measured;
            }
            own.at = now;
        }
        run
    }

    /// The next piece of work, on `goal`.
    fn on(&self, goal: &str, look: &Look, turns: i32) -> Self {
        let again = look.again.iter().map(|(key, _)| key.clone()).collect();
        Self {
            goal: goal.to_string(),
            turns,
            again,
            pieces: self.pieces.saturating_add(1),
            ..self.from_here(&look.facts)
        }
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// Where a run of `conversation` keeps it, under Ai's folder: with its crew's log, and gone with it.
#[must_use]
pub fn path(conversation: &str) -> String {
    format!("{}/{}/goal.json", crew_log::FOLDER, ai_memory::safe_id(conversation))
}

/// `text` read; none where it does not: the run then begins its piece of work anew.
#[must_use]
pub fn read(text: &str) -> Option<GoalRun> {
    kotlinx::decode(text, &JSON).ok()
}

/// The text to keep.
#[must_use]
pub fn write(run: &GoalRun) -> String {
    kotlinx::encode(run, &JSON).unwrap_or_default()
}

/// A deck as the app looks at it between two pieces of work.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Look {
    /// All that is proven of it.
    pub facts: Vec<Fact>,
    /// What it needs, for goals nobody has set.
    pub offers: Vec<Offered>,
    /// Its version, by its print; empty where it cannot be read.
    pub print: String,
    /// The goals that were asked for on this device, by their ids, each in the words of then.
    pub asked: BTreeMap<String, String>,
    /// And as this device last left each of them.
    pub held: BTreeMap<String, Held>,
    /// The guide's chapters that say again what others before them do, by their keys, with their titles: none of them is proven work.
    pub again: Vec<(String, String)>,
}

/// What the orchestrator is told next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turn {
    /// To go on, with these words.
    Cue(String),
    /// The run is over, and why.
    Over(String),
    /// The app cannot say what the deck needs: the orchestrator's own plan is all there is to go by.
    Unknown,
}

/// What of the conversation's turns since the piece began the record keeps: what it did, in the first line of its answer, and what was
/// refused of what it wrote.
#[must_use]
pub fn piece(turns: &[ChatTurn], from: i32, run: &str, outside: bool, now: i64) -> Piece {
    let since = turns.get(usize::try_from(from).unwrap_or(0)..).unwrap_or_default();
    let said = since.iter().rev().find(|t| t.role == Role::Assistant).map(ChatTurn::text).unwrap_or_default();
    let refused = since.iter().flat_map(ChatTurn::tool_results).filter(|r| r.is_error);
    let refused = refused.map(|r| one_line::flat(&format!("{}: {}", r.name, r.content), DID_MAX));
    Piece {
        at: now,
        run: run.to_string(),
        did: one_line::flat(&said, DID_MAX),
        found: Vec::new(),
        refused: distinct(refused).into_iter().take(REFUSED_MOST).collect(),
        outside,
    }
}

/// The deck a swarm under `profile` is about: the one deck its scope names, or where it may change everything the one that was `open` as it
/// began; none where that is not one deck.
#[must_use]
pub fn is_about(profile: &RunProfile, open: Option<&str>) -> Option<String> {
    let scope = profile.sanitised().scope;
    if scope.iter().any(|s| s == "*") {
        return open.map(str::to_string);
    }
    let mut decks = scope.iter().filter_map(|s| s.strip_prefix("deck:"));
    let one = decks.next().filter(|_| decks.next().is_none())?;
    Some(one.to_string())
}

/// Whether a run under `profile` works on that deck's goals: one that goes on by itself until its budget is used, and may write.
#[must_use]
pub fn works(profile: &RunProfile) -> bool {
    let sane = profile.sanitised();
    sane.resume && !sane.asks_near_end() && sane.tiers.write != OFF && sane.budget.kind != NONE
}

/// Whether the turns since the piece began answer words that are not the app's: the person's, or Claude's, said as the run went on. The
/// words it began with are its goal.
#[must_use]
pub fn answers(turns: &[ChatTurn], from: i32) -> bool {
    let since = turns.get(usize::try_from(from).unwrap_or(0)..).unwrap_or_default();
    from > 0 && since.iter().any(|t| t.role == Role::User && t.tool_results().is_empty() && t.by != crew_carry_on::BY)
}

/// The book as this device has it before anything in it is chosen, judged or told: the app's goals as this app says them, and what stands
/// looked at by that.
#[must_use]
pub fn here(book: &GoalBook, look: &Look, now: i64) -> GoalBook {
    let book = judge::as_held(&judge::as_offered(book, &look.offers, now), &look.held);
    judge::looked_at(&book, &look.facts, &look.print, now)
}

/// The run with what it works on in somebody's words held as `book` has it, which this device just worked out.
fn holding(run: GoalRun, book: &GoalBook, look: &Look, now: i64) -> GoalRun {
    let asked = asked(&run, look);
    let ours = book.goals.iter().filter(|(id, g)| g.by != APP && asked.get(*id) == Some(&g.words));
    GoalRun { held: ours.map(|(id, g)| (id.clone(), Held::of(g, now))).collect(), ..run }
}

/// The goals of `book` that `run` may be told of: what it was begun with, what was asked for on this device, and what this app finds the deck
/// needs. Another that a sync brought is the person's to read, and no words for a run.
#[must_use]
pub fn told_of(book: &GoalBook, run: &GoalRun, look: &Look) -> GoalBook {
    let (mut out, asked) = (book.clone(), asked(run, look));
    out.goals.retain(|id, goal| judge::is_ours(id, goal, &look.offers, &asked));
    out
}

fn asked(run: &GoalRun, look: &Look) -> BTreeMap<String, String> {
    let mut asked = look.asked.clone();
    asked.insert(run.first.clone(), run.asked.clone());
    asked
}

/// A night begun on the look's deck with what the person asked for, or Claude for them (`by`). It is the goal `id`, or the one asked for in
/// the same words before, taken up again with all that was tried for it. One the person put aside only they take up.
#[must_use]
pub fn begun(book: &GoalBook, id: &str, (by, words): (&str, &str), look: &Look, now: i64) -> (GoalBook, GoalRun) {
    let mut book = here(book, look, now);
    let new = record::goal(by, words, "", "", now);
    let same = |g: &Goal| g.by == by && g.part.is_empty() && kotlin::equals_ignore_case(&g.words, &new.words);
    let again = book.goals.iter().filter(|(_, g)| same(g)).max_by_key(|(id, g)| (g.made_at, *id));
    let again = again.and_then(|(id, g)| {
        let goal = record::again(g, by, now).ok()?;
        // What Ai said would prove it was there, and it is asked for once more: that measure has been met.
        let met = g.state == record::MET;
        Some((id.clone(), if met { record::unmeasured(&goal, by, now) } else { goal }))
    });
    let (id, goal) = again.unwrap_or_else(|| (id.to_string(), new));
    let goal = judge::begun(&goal, &look.facts, now);
    let run = GoalRun { works: true, first: id.clone(), asked: goal.words.clone(), ..GoalRun::about(&book.deck_id) };
    let run = GoalRun { pieces: 0, ..run.on(&id, look, 0) };
    book.goals.insert(id, goal);
    let run = holding(run, &book, look, now);
    (book, run)
}

/// The run after a piece of work: what came of it in the book, what it works on now, and what its orchestrator is told. `turns` is how many
/// the conversation has by now, and `answers` whether what ended was an answer to words the app did not say ([`answers`]).
#[must_use]
pub fn after(
    book: &GoalBook,
    run: &GoalRun,
    piece: &Piece,
    look: &Look,
    turns: (i32, bool),
) -> (GoalBook, GoalRun, Turn) {
    let (book, next, turn) = judged(book, run, piece, look, turns);
    let next = holding(next, &book, look, piece.at);
    (book, next, turn)
}

fn judged(
    book: &GoalBook,
    run: &GoalRun,
    piece: &Piece,
    look: &Look,
    (turns, answers): (i32, bool),
) -> (GoalBook, GoalRun, Turn) {
    let now = piece.at;
    // A goal under way is judged by what this device measures it by, though a sync wrote over the file meanwhile.
    let mut held = look.held.clone();
    held.extend(run.held.clone());
    let mut book = judge::as_held(&judge::as_offered(book, &look.offers, now), &held);
    let asked = asked(run, look);
    let mut told = String::new();
    let last = run.pieces.saturating_add(1) >= PIECES;
    let over = |book: GoalBook| {
        let why = format!("It has done {PIECES} pieces of work, the most of one run. What is open waits for the next.");
        (book, run.on("", look, turns), Turn::Over(why))
    };
    // What the person did to it meanwhile stands: one they put aside is judged no more.
    let ours = |g: &Goal| judge::is_ours(&run.goal, g, &look.offers, &asked);
    let again = said_again(run, piece, look);
    let open = book.goals.get(&run.goal).filter(|g| g.state == OPEN);
    if open.is_some_and(|g| !ours(g)) {
        told = joined(&[LEFT, &again]);
    } else if let Some(goal) = open {
        let id = format!("{}/{}", piece.run, run.pieces + 1);
        let worked = judge::worked(goal, &id, piece, (&run.known, &look.facts));
        // One written down as the app closed is not judged again, and an answer to somebody else's words is no work that came to nothing.
        let moved = worked.tried.get(&id).is_some_and(|p| !p.found.is_empty());
        // One in somebody's words has lost what that piece found, for this device had not yet written down that it did.
        let counts = if goal.tried.contains_key(&id) {
            moved && goal.by != APP
        } else {
            turns != run.turns && (moved || !answers)
        };
        let goal = if counts { worked } else { goal.clone() };
        let step = judge::step(&goal);
        let settled = judge::settled(&goal, &step, &look.print, now);
        let ended = matches!(step, Step::Done | Step::Met | Step::Drop(_));
        let what = if counts || ended { came(&settled, &step) } else { String::new() };
        told = joined(&[&what, &again]);
        book.goals.insert(run.goal.clone(), settled);
        if last {
            return over(book);
        }
        if !ended {
            let next = run.on(&run.goal, look, turns);
            let words = goes_on(&run.deck, &book.goals[&run.goal], &step, &told);
            return (book, next, Turn::Cue(words));
        }
    }
    if last {
        return over(book);
    }
    book = judge::looked_at(&book, &look.facts, &look.print, now);
    // What the look takes up again, or the deck needs, may stand already: it is over with no work done for it.
    loop {
        let id = match judge::next(&book, &look.offers, &asked) {
            Next::Work(id) => id,
            Next::Take(offered) => {
                book = judge::taken(&book, &offered, &look.facts, now);
                offered.part
            }
            Next::Ask => return (book, run.on("", look, turns), Turn::Unknown),
            Next::Over(why) => {
                if let Some(more) = judge::deeper(&book, &look.offers, &look.facts) {
                    book = judge::taken(&book, &more, &look.facts, now);
                    continue;
                }
                book = judge::nothing_left(&book, &why, &look.print, now);
                return (book, run.on("", look, turns), Turn::Over(why));
            }
        };
        let goal = judge::begun(&book.goals[&id], &look.facts, now);
        let step = judge::step(&goal);
        if matches!(step, Step::Done | Step::Met) {
            book.goals.insert(id, judge::settled(&goal, &step, &look.print, now));
            continue;
        }
        let words = takes_up(&run.deck, &goal, &told);
        book.goals.insert(id.clone(), goal);
        return (book, run.on(&id, look, turns), Turn::Cue(words));
    }
}

/// What is said of a goal under way that says something else than it was begun with, or that the deck needs no more.
const LEFT: &str = "The goal you worked on was changed meanwhile, on another device or by a change of the deck's field: leave it. It waits for a run begun on it here.";

/// So many titles are told at the most.
const TITLES: usize = 3;

/// What is said of the chapters written since that say again what the guide says already: nobody refused them, and they count for nothing. Their
/// titles are the writer's own words, and are not told on where that had read outside.
fn said_again(run: &GoalRun, piece: &Piece, look: &Look) -> String {
    let new: Vec<&str> =
        look.again.iter().filter(|(key, _)| !run.again.contains(key)).map(|(_, title)| title.as_str()).collect();
    if new.is_empty() {
        return String::new();
    }
    let titles: Vec<String> = new.iter().take(TITLES).map(|title| one_line::quoted(title, DID_MAX)).collect();
    let which = if piece.outside || new.len() > TITLES { String::new() } else { format!(" ({})", titles.join(", ")) };
    let (many, says) = if new.len() == 1 { ("chapter", "says") } else { ("chapters", "say") };
    format!(
        "{} {many}{which} {says} again what the guide says already, so that counts for nothing: a chapter counts by what it says that no other does, whatever its title.",
        new.len()
    )
}

/// What came of the goal, for whoever worked on it.
fn came(goal: &Goal, step: &Step) -> String {
    let (has, of) = judge::progress(goal);
    match step {
        Step::Done => "The goal is reached: all that proves it is there.".to_string(),
        Step::Met => {
            "What you said would prove the goal is there. Whether it is reached the person will say.".to_string()
        }
        Step::Drop(why) => format!("The goal is dropped. {why}"),
        Step::Deeper => format!("That work proved nothing new for the goal: it is at {has} of {of}."),
        Step::GoOn => format!("That work moved the goal: it is at {has} of {of}."),
        Step::Ask => String::new(),
    }
}

/// What proves a goal is said with the tool, in the kinds the app can tell.
const SAY: &str = "First say what would prove it done, with the goal tool (action suggest, proves): until then nothing can count towards it, and what is proven before you say so never will.";

fn goes_on(deck: &str, goal: &Goal, step: &Step, told: &str) -> String {
    let then = match step {
        Step::Ask => SAY,
        Step::Deeper => {
            "Go another way: another line, another source in the app, a harder question. A second piece of work that proves nothing drops it."
        }
        _ => "Go on with it.",
    };
    joined(&[told, then, &judge::brief(goal), &on_deck(deck)])
}

fn takes_up(deck: &str, goal: &Goal, told: &str) -> String {
    let next = match goal.by.as_str() {
        APP => "The next goal, which the app takes from what the deck still needs:",
        _ => "The next goal:",
    };
    let say = if goal.proves.is_empty() { SAY } else { "" };
    joined(&[told, next, &judge::brief(goal), say, &on_deck(deck)])
}

/// Which deck is meant, whatever the person has open by then.
#[must_use]
pub fn on_deck(deck: &str) -> String {
    format!("The deck is the one with the deck_id {}: name it so in every call.", one_line::quoted(deck, DID_MAX))
}

fn joined(words: &[&str]) -> String {
    let said: Vec<&str> = words.iter().copied().filter(|w| !w.is_empty()).collect();
    said.join("\n")
}

/// What the orchestrator of a night on goals is told as it begins, after the person's words.
pub const OPENING: &str = "This is kept as a goal of the deck's, and the app judges it: say first, before any work, with the goal tool (action suggest), why it matters for winning and what would prove it done: only what is proven after that counts. After each of your answers the app looks at what is newly proven, not at your plan: it has you go on, go another way or drop the goal, and gives you the next one until your time is up. Set out each piece of work with todo_write, prove what you write (playbook_check for a line, brain_check for any other entry, a siding plan that can be played, a chapter that says what no other does), and look up what hardly ever comes up once at most.";
