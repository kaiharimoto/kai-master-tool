//! Whether a piece of work moved a goal, and what comes next. **Code alone answers**, from what is proven in the app before the work and
//! after it ([`Fact`]); a plan ticked off, a report or a count of entries says nothing here.
//!
//! After each piece of work, four questions:
//! 1. Did it move the goal? Something the goal asks for, and does not have enough of, is proven that was not before ([`worked`]).
//! 2. Is it new? What says the same as something proven earlier is nothing.
//! 3. Does it win games? What hardly ever comes up is looked at once and left ([`rare`]); the rest is ordered by its worth.
//! 4. What next? Go on, look another way, or drop it with the reason written down ([`step`]); then the next goal ([`next`]).
//!
//! An empty list is never "done": a run ends when its time is up, or once [`next`] says that nothing is left and that is
//! written down.

use super::record::{
    self, APP, CHAPTER, DONE, DROPPED, ENTRY, Found, Goal, GoalBook, LINE, NothingLeft, OPEN, PLAN, Piece, Wanted,
    Weight,
};
use crate::ai::playbook::playbook::Play;
use crate::ai::swarm::rate::parts;
use crate::ai::swarm::rests;
use crate::kotlin;

/// So many pieces of work in a row that moved nothing drop a goal.
pub const UNMOVED: usize = 2;
/// What comes up in this share of all games or less is looked at once, noted and left: one in two hundred.
pub const RARE: f64 = 0.005;
/// Building the deck itself: the last of what a run turns to by itself.
pub const BUILDING: &str = "building";
/// What a run turns to by itself, in this order, by the kind of the part. What stands on one place goes by its worth.
pub const ORDER: &[&[&str]] = &[
    &[parts::PLAN],
    &[parts::LINES],
    &[parts::DECISIONS],
    &[parts::MATCHUP, parts::SIDING, parts::FIELD],
    &[parts::GUIDE],
    &[parts::RULINGS],
    &[BUILDING],
];

/// Something proven of a deck, as the app's stores say it now.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    /// Its own name, the same for as long as it stands: `line:<entry>`, `chapter:<id>`.
    pub key: String,
    /// One of [`record::PROOFS`].
    pub kind: String,
    /// The part it is about.
    pub of: String,
    /// What it says, for a person to read.
    pub says: String,
    /// The playbook's entry, where it is one: what tells a repetition in other words.
    pub play: Option<Play>,
}

impl Fact {
    /// Whether it says what `other` says.
    #[must_use]
    pub fn repeats(&self, other: &Self) -> bool {
        if self.key == other.key {
            return true;
        }
        match (&self.play, &other.play) {
            (Some(a), Some(b)) => rests::repeats(a, b),
            _ => {
                self.kind == other.kind
                    && self.of == other.of
                    && kotlin::equals_ignore_case(kotlin::trim(&self.says), kotlin::trim(&other.says))
            }
        }
    }
}

/// Whether what is proven is what is wanted. A kind of part asked for alone, "lines", takes any of its own, "lines:a"; and a line the
/// engine followed is a proven entry too.
fn fits(want: &Wanted, kind: &str, of: &str) -> bool {
    let its = || of.strip_prefix(want.of.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with(':'));
    (want.kind == kind || (want.kind == ENTRY && kind == LINE)) && (want.of.is_empty() || its())
}

/// How many of what `want` asks for `goal` has, and no more than it asks for.
#[must_use]
pub fn has(goal: &Goal, want: &Wanted) -> i32 {
    let its = goal.found.values().filter(|f| f.gone.is_none() && fits(want, &f.kind, &f.of)).count();
    i32::try_from(its).unwrap_or(i32::MAX).min(want.count)
}

/// How far a goal is: how much of what proves it is proven, of how much.
#[must_use]
pub fn progress(goal: &Goal) -> (i32, i32) {
    let sum = |of: &dyn Fn(&Wanted) -> i32| goal.proves.iter().fold(0_i32, |n, w| n.saturating_add(of(w)));
    (sum(&|w| has(goal, w)), sum(&|w| w.count))
}

/// Whether what proves `goal` is all there. With nothing that would prove it, never.
#[must_use]
pub fn proven(goal: &Goal) -> bool {
    !goal.proves.is_empty() && goal.proves.iter().all(|w| has(goal, w) >= w.count)
}

/// What stands no more marked so, and what stands again unmarked. What had fallen before the goal was taken up again is let go: proven
/// anew it is new work.
fn standing(goal: &mut Goal, facts: &[Fact], now: i64) {
    let again = goal.again_at;
    goal.found.retain(|_, f| f.gone.is_none_or(|at| at > again));
    for (key, f) in &mut goal.found {
        let there = facts.iter().any(|fact| fact.key == *key);
        f.gone = if there { None } else { f.gone.or(Some(now)) };
    }
}

fn found(fact: &Fact, now: i64, before: bool) -> Found {
    Found { kind: fact.kind.clone(), of: fact.of.clone(), says: fact.says.clone(), at: now, before, gone: None }
}

/// `goal` as its work begins, over all that is proven by then: what stands already counts towards it, and is nobody's work.
#[must_use]
pub fn begun(goal: &Goal, facts: &[Fact], now: i64) -> Goal {
    let mut out = goal.clone();
    standing(&mut out, facts, now);
    for fact in facts.iter().filter(|f| goal.proves.iter().any(|w| fits(w, &f.kind, &f.of))) {
        out.found.entry(fact.key.clone()).or_insert_with(|| found(fact, now, true));
    }
    out
}

/// `goal` after the piece of work `id`: `before` and `after` are what was proven as it began and as it ended. The piece's own `found` is
/// written here, whatever it says; what is in no way new, or more than the goal asks for, is none of it.
#[must_use]
pub fn worked(goal: &Goal, id: &str, piece: &Piece, (before, after): (&[Fact], &[Fact])) -> Goal {
    let mut out = goal.clone();
    standing(&mut out, after, piece.at);
    let mut new: Vec<&Fact> = Vec::new();
    for fact in after {
        let known = out.found.contains_key(&fact.key)
            || before.iter().any(|f| f.repeats(fact))
            || new.iter().any(|f| f.repeats(fact));
        let short = |w: &Wanted| fits(w, &fact.kind, &fact.of) && has(&out, w) < w.count;
        if !known && out.proves.iter().any(short) {
            out.found.insert(fact.key.clone(), found(fact, piece.at, false));
            new.push(fact);
        }
    }
    let found = new.iter().map(|f| f.key.clone()).collect();
    out.tried.insert(id.to_string(), Piece { found, ..piece.clone() });
    out
}

/// How many pieces of work in a row, the last ones since it was taken up, moved nothing.
#[must_use]
pub fn unmoved(goal: &Goal) -> usize {
    since(goal).iter().rev().take_while(|p| p.found.is_empty()).count()
}

/// What was tried since the goal was last taken up, the oldest first.
fn since(goal: &Goal) -> Vec<&Piece> {
    let mut all: Vec<(&String, &Piece)> = goal.tried.iter().filter(|(_, p)| p.at >= goal.again_at).collect();
    all.sort_by_key(|(id, p)| (p.at, *id));
    all.into_iter().map(|(_, p)| p).collect()
}

/// Whether what a goal is about hardly ever comes up. The person's own goals never are: they said what they want.
#[must_use]
pub fn rare(goal: &Goal) -> bool {
    goal.by == APP && goal.weight.as_ref().is_some_and(|w| comes_up(w) <= RARE)
}

/// The share of all games it comes up in.
fn comes_up(w: &Weight) -> f64 {
    part_of_one(w.often) * part_of_one(w.share)
}

fn part_of_one(x: f64) -> f64 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}

/// What a goal is worth: how often it comes up, times what a mistake there costs. None is worth the most: nobody has told yet.
#[must_use]
pub fn worth(weight: Option<&Weight>) -> f64 {
    weight.map_or(1.0, |w| comes_up(w) * part_of_one(w.cost))
}

/// What comes next for a goal somebody has worked on, or will.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// All that proves it is there.
    Done,
    /// Nothing says what would prove it: that is asked first, for else it could never be done.
    Ask,
    /// It moves, or was not worked on yet.
    GoOn,
    /// The last piece of work moved nothing: the next one goes another way.
    Deeper,
    /// It is dropped, and why.
    Drop(String),
}

/// Question four, for one goal.
#[must_use]
pub fn step(goal: &Goal) -> Step {
    if proven(goal) {
        return Step::Done;
    }
    let (tried, unmoved) = (since(goal).len(), unmoved(goal));
    if rare(goal) && tried > 0 {
        let often = goal.weight.as_ref().map_or(0.0, comes_up);
        return Step::Drop(format!("It was looked at once and left: it comes up in {}.", one_in(often)));
    }
    if unmoved >= UNMOVED && goal.proves.is_empty() {
        return Step::Drop(format!("{unmoved} pieces of work were done, and nothing says what would prove it."));
    }
    if unmoved >= UNMOVED {
        let (has, of) = progress(goal);
        return Step::Drop(format!("{UNMOVED} pieces of work in a row proved nothing new for it, at {has} of {of}."));
    }
    match () {
        () if goal.proves.is_empty() => Step::Ask,
        () if unmoved > 0 => Step::Deeper,
        () => Step::GoOn,
    }
}

fn one_in(share: f64) -> String {
    if share <= 0.0 {
        return "hardly any game".to_string();
    }
    format!("1 game in {}", crate::ai::round_to_int(1.0 / share))
}

/// `goal` with `step` taken: over where it is done or dropped, by the app, on the deck as `print` says it is.
#[must_use]
pub fn settled(goal: &Goal, step: &Step, print: &str, now: i64) -> Goal {
    match step {
        Step::Done => {
            let (_, of) = progress(goal);
            let why = format!("All that proves it is there: {of} of {of}.");
            record::ended(goal, DONE, APP, why, print, now)
        }
        Step::Drop(why) => record::ended(goal, DROPPED, APP, why.clone(), print, now),
        Step::Ask | Step::GoOn | Step::Deeper => goal.clone(),
    }
}

/// The book as the app finds it before it chooses: what is proven looked at again. What was done and no longer stands is taken up
/// again, and so is what the app dropped on another version of the deck. What the person put aside stays so.
#[must_use]
pub fn looked_at(book: &GoalBook, facts: &[Fact], print: &str, now: i64) -> GoalBook {
    let mut out = book.clone();
    for goal in out.goals.values_mut() {
        standing(goal, facts, now);
        let Some(end) = goal.ended.clone().filter(|_| goal.state != OPEN) else { continue };
        let another = !print.is_empty() && !end.print.is_empty() && end.print != print;
        let fell = goal.state == DONE && !proven(goal);
        if fell || (goal.state == DROPPED && end.by == APP && another) {
            *goal = record::again(goal, now);
        }
    }
    out
}

/// Something a deck needs, that a run may take for its next goal.
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    /// The part, which names the goal it becomes.
    pub part: String,
    /// The goal, in the app's words.
    pub words: String,
    /// Why it matters for winning.
    pub why: String,
    /// What proves it.
    pub proves: Vec<Wanted>,
    /// What it is worth.
    pub weight: Option<Weight>,
}

/// A part's kind; the round it is in (`lines/2`, [`deeper`]) is none of it.
fn kind_of(part: &str) -> &str {
    part.split([':', '/']).next().unwrap_or_default()
}

/// The place of a part's kind in [`ORDER`]; one that is not there comes last.
fn place(part: &str) -> usize {
    let kind = kind_of(part);
    ORDER.iter().position(|kinds| kinds.contains(&kind)).unwrap_or(ORDER.len())
}

/// What a run does next.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// Work on this goal of the book.
    Work(String),
    /// Take this up as a goal, and work on it: the app has written it into the book it is of.
    Take(Offered),
    /// Nothing says what the deck needs: that is asked, and is never "done".
    Ask,
    /// Nothing worthwhile is left, and why.
    Over(String),
}

/// The next goal: the person's own first, the oldest of them; then what is open; then what the deck needs and nobody has worked on,
/// in the order of [`ORDER`].
#[must_use]
pub fn next(book: &GoalBook, offered: &[Offered]) -> Next {
    let mut open: Vec<(&String, &Goal)> = book.goals.iter().filter(|(_, g)| g.state == OPEN).collect();
    open.sort_by(|(_, a), (_, b)| {
        let own = |g: &Goal| g.by == APP;
        let by_worth = || worth(b.weight.as_ref()).total_cmp(&worth(a.weight.as_ref()));
        own(a).cmp(&own(b)).then_with(|| {
            if own(a) { place(&a.part).cmp(&place(&b.part)).then_with(by_worth) } else { a.made_at.cmp(&b.made_at) }
        })
    });
    let mut left: Vec<&Offered> = offered.iter().filter(|o| !book.goals.contains_key(&o.part)).collect();
    left.sort_by(|a, b| {
        let by_worth = worth(b.weight.as_ref()).total_cmp(&worth(a.weight.as_ref()));
        place(&a.part).cmp(&place(&b.part)).then(by_worth)
    });
    match (open.first(), left.first()) {
        // What the app took up itself waits for something that comes before it.
        (Some((_, goal)), Some(o)) if goal.by == APP && place(&o.part) < place(&goal.part) => Next::Take((*o).clone()),
        (Some((id, _)), _) => Next::Work((*id).clone()),
        (None, Some(o)) => Next::Take((*o).clone()),
        (None, None) if offered.is_empty() => Next::Ask,
        (None, None) => {
            let of = |state: &str| book.goals.values().filter(|g| g.state == state).count();
            Next::Over(format!(
                "Nothing worthwhile is left on this version of the deck: {} done, {} dropped.",
                of(DONE),
                of(DROPPED)
            ))
        }
    }
}

/// `offered` written into the book as a goal of the app's, over what is proven already.
#[must_use]
pub fn taken(book: &GoalBook, offered: &Offered, facts: &[Fact], now: i64) -> GoalBook {
    let goal = Goal {
        proves: offered.proves.clone(),
        weight: offered.weight.clone(),
        ..record::goal(APP, &offered.words, &offered.why, &offered.part, now)
    };
    let mut out = book.clone();
    out.goals.insert(offered.part.clone(), begun(&goal, facts, now));
    out
}

/// The most times a part is gone into.
const ROUNDS: usize = 99;
/// So many more are asked for of a part each time it is gone into again.
const MORE: i32 = 3;

/// What a deck whose needs are all met is worked on next: a part that was finished gone into again, for more of what is proven of it. The
/// part gone into the fewest times comes first, then as [`next`] orders them. One that was dropped is left, and so is one that has no more
/// to prove: a siding plan for an opponent is one plan.
#[must_use]
pub fn deeper(book: &GoalBook, offered: &[Offered], facts: &[Fact]) -> Option<Offered> {
    let one = |o: &Offered| {
        let name = |round: usize| if round == 1 { o.part.clone() } else { format!("{}/{round}", o.part) };
        let round = (1..=ROUNDS).find(|n| !book.goals.contains_key(&name(*n)))?;
        if round == 1 || book.goals.get(&name(round - 1))?.state != DONE {
            return None;
        }
        let more = |w: &Wanted| {
            let stands = facts.iter().filter(|f| fits(w, &f.kind, &f.of)).count();
            let count = i32::try_from(stands).unwrap_or(i32::MAX).saturating_add(MORE);
            (w.kind == ENTRY || w.kind == LINE).then(|| Wanted { count, ..w.clone() })
        };
        let proves: Vec<Wanted> = o.proves.iter().filter_map(more).collect();
        let fine = !proves.is_empty() && proves.iter().all(|w| w.count <= record::COUNT_MAX);
        let words = format!("{} Go deeper than what stands.", o.words);
        fine.then(|| (round, Offered { part: name(round), words, proves, ..o.clone() }))
    };
    let mut all: Vec<(usize, Offered)> = offered.iter().filter_map(one).collect();
    all.sort_by(|(m, a), (n, b)| {
        let by_worth = || worth(b.weight.as_ref()).total_cmp(&worth(a.weight.as_ref()));
        m.cmp(n).then_with(|| place(&a.part).cmp(&place(&b.part))).then_with(by_worth)
    });
    all.into_iter().next().map(|(_, o)| o)
}

/// The book with it written down that nothing is left.
#[must_use]
pub fn nothing_left(book: &GoalBook, why: &str, print: &str, now: i64) -> GoalBook {
    let left = NothingLeft { at: now, why: why.to_string(), print: print.to_string() };
    GoalBook { nothing_left: Some(left), ..book.clone() }
}

/// What proves a part of a deck, where nobody said otherwise.
#[must_use]
pub fn proves(part: &str) -> Vec<Wanted> {
    let kind = part.split(':').next().unwrap_or_default();
    let want = |kind: &str, count: i32| Wanted { kind: kind.to_string(), of: part.to_string(), count };
    match kind {
        parts::LINES => vec![want(LINE, 1)],
        parts::SIDING => vec![want(PLAN, 1)],
        parts::GUIDE => vec![want(CHAPTER, 1)],
        parts::PLAN | parts::DECISIONS | parts::MATCHUP => vec![want(ENTRY, 3)],
        _ => vec![want(ENTRY, 1)],
    }
}

/// What whoever works on `goal` is told: the goal, why, what proves it and how far it is, what was tried, and what was refused, so that
/// it is not written again. Words from outside the app are left out ([`Goal::outside`]).
#[must_use]
pub fn brief(goal: &Goal) -> String {
    let theirs = |what: &str| goal.outside.iter().any(|w| w == what);
    let mut out = vec![format!("The goal: {}", goal.words)];
    if !goal.why.is_empty() && !theirs("why") {
        out.push(format!("Why it matters: {}", goal.why));
    }
    if goal.proves.is_empty() {
        out.push("What would prove it done is not set yet.".to_string());
    } else {
        let one = |w: &Wanted| {
            let about = if w.of.is_empty() { String::new() } else { format!(" on {}", w.of) };
            format!("{} of {} {}{about}", has(goal, w), w.count, word(&w.kind))
        };
        let all: Vec<String> = goal.proves.iter().map(one).collect();
        out.push(format!("What proves it done, as the app counts it: {}.", all.join("; ")));
    }
    if unmoved(goal) > 0 {
        out.push("The last piece of work proved nothing new: go another way than it did.".to_string());
    }
    if !goal.next.is_empty() && !theirs("next") {
        out.push(format!("Next, as it was left: {}", goal.next));
    }
    let ours: Vec<&Piece> = since(goal).into_iter().filter(|p| !p.outside).collect();
    let last =
        |of: Vec<String>, most: usize| of.iter().skip(of.len().saturating_sub(most)).cloned().collect::<Vec<_>>();
    let tried = ours.iter().filter(|p| !p.did.is_empty()).map(|p| {
        let came = if p.found.is_empty() { "nothing new" } else { "it moved the goal" };
        format!("- {}: {came}", p.did)
    });
    let refused = ours.iter().flat_map(|p| &p.refused).map(|r| format!("- {r}"));
    for (head, lines) in [("Tried already:", tried.collect()), ("Refused already, and why:", refused.collect())] {
        let lines = last(lines, TOLD);
        if !lines.is_empty() {
            out.push(format!("{head}\n{}", lines.join("\n")));
        }
    }
    out.join("\n")
}

/// How many of the last pieces and refusals a worker is told.
const TOLD: usize = 12;

/// A proof's kind, as a sentence names several.
#[must_use]
pub fn word(kind: &str) -> &'static str {
    match kind {
        record::LINE => "lines the engine followed",
        record::ENTRY => "playbook entries that are proven",
        record::CHAPTER => "chapters that passed the check",
        record::PLAN => "siding plans that can be played",
        record::QUESTION => "questions answered",
        record::WON => "comparisons won",
        _ => "proofs of a kind this version does not know",
    }
}
