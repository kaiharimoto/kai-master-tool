//! Claude's seat at a deck's goals (improvement 130, over 127's record): one set, said anew, put aside or taken up again for the person, and what
//! Claude hears of them.
//!
//! **A goal the person set or ended is theirs**: the record refuses Claude over it ([`record`]). **Whether a goal is reached is the app's to
//! find or the person's to say, and never Claude's**: there is nothing here that says so, and one that waits for that word is left as it is.

use super::decision_log::{DecidedWho, Decision, GOAL};
use super::held_questions::Told;
use super::operator_codes;
use super::operator_lock::Refusal;
use crate::ai::goal::judge;
use crate::ai::goal::record::{self, AI, APP, CLAUDE, DONE, DROPPED, Goal, GoalBook, MET, OPEN, PERSON, Wanted};
use crate::ai::questions::{asking, tray};
use crate::ai::web::one_line;

/// How many of Claude's own goals may be open for one deck. A list nobody gets to the end of says nothing of what comes first.
pub const MOST_OPEN: usize = 8;
/// How long Claude leaves a goal alone after it was taken up: one that does not move is not begun over and over.
const AGAIN_MS: i64 = 6 * 3_600_000;
/// The most of a goal's words in a line.
const WORDS: usize = 240;
const NAME: usize = 60;
/// The last pieces of work a goal is told with.
const PIECES: usize = 3;

/// What Claude says of a goal; what is none is left as it was, whoever said it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    /// What it is.
    pub words: Option<String>,
    /// Why it matters for winning.
    pub why: Option<String>,
    /// What proves it done.
    pub proves: Option<Vec<Wanted>>,
}

fn law(words: String) -> String {
    Refusal { code: operator_codes::LAW, words }.said()
}

fn there<'a>(book: &'a GoalBook, id: &str) -> Result<&'a Goal, String> {
    book.goals.get(id).ok_or_else(|| {
        format!("This deck has no goal {}: op read lists them with their ids.", one_line::quoted(id, NAME))
    })
}

/// One that waits for the person's word on whether it is reached, or was reached, is not Claude's to change.
fn not_over(goal: &Goal) -> Result<(), String> {
    match goal.state.as_str() {
        MET => Err(law(
            "What Ai said would prove this goal is there, and whether it is reached is the owner's to say.".into(),
        )),
        DONE => Err("This goal is reached. Set another.".to_string()),
        _ => Ok(()),
    }
}

/// One the person set or ended is theirs, as the record has it too: said here before anything else of it, as this server says a law.
fn not_theirs(goal: &Goal) -> Result<(), String> {
    if goal.by == PERSON || goal.ended.as_ref().is_some_and(|e| e.by == PERSON) {
        return Err(law(
            "This goal is the owner's own: only the owner changes it, puts it aside or takes it up again. Ask the owner (desk_note)."
                .into(),
        ));
    }
    Ok(())
}

fn put(book: &GoalBook, id: &str, goal: Goal) -> GoalBook {
    let mut next = book.clone();
    next.goals.insert(id.to_string(), goal);
    next
}

/// A goal set by Claude, under the new `id`. One in the same words is never set a second time, whoever set it and whatever became of it: what the
/// person put aside does not come back as Claude's.
///
/// # Errors
///
/// Why not, in words.
pub fn set(book: &GoalBook, id: &str, says: &Said, parts: &[String], now: i64) -> Result<GoalBook, String> {
    let words = says.words.as_deref().unwrap_or_default();
    if tray::words(words).is_empty() {
        return Err("set needs words: what is to be reached, in a sentence.".to_string());
    }
    // Of what is kai's a word put to it or left out is the same matter still. Quite other words get past, and the app's note tells kai of them.
    let same = |g: &Goal| is_same(&g.words, words) || not_theirs(g).is_err() && asking::within(&g.words, words);
    if let Some((of, goal)) = book.goals.iter().find(|(_, g)| same(g)) {
        not_theirs(goal)?;
        return Err(is_there(of, goal));
    }
    let open = book.goals.values().filter(|g| g.by == CLAUDE && g.state == OPEN).count();
    if open >= MOST_OPEN {
        return Err(format!("{MOST_OPEN} goals of yours are open for this deck: put one aside first (op drop)."));
    }
    let goal = record::goal(CLAUDE, words, says.why.as_deref().unwrap_or_default(), "", now);
    let goal = match &says.proves {
        Some(proves) => {
            let proves = record::wanted(proves, parts)?;
            Goal { proves, measure_by: CLAUDE.to_string(), measured: goal.said, ..goal }
        }
        None => goal,
    };
    Ok(put(book, id, goal))
}

fn is_same(a: &str, b: &str) -> bool {
    tray::words(a) == tray::words(b)
}

fn is_there(id: &str, goal: &Goal) -> String {
    let then = match goal.state.as_str() {
        OPEN => " It is worked on as it is; op say says more of it.",
        DROPPED => " op again takes it up again.",
        _ => "",
    };
    format!("This deck has that goal already, as {}: it is {}.{then}", one_line::called(id, NAME), stands(goal))
}

/// The goal `id` said anew: what Claude says nothing of stays, and stays whose it was, so that a measure of Ai's own never becomes Claude's by it.
///
/// # Errors
///
/// It is the person's, is over, or may not be said so.
pub fn say(book: &GoalBook, id: &str, says: &Said, parts: &[String], now: i64) -> Result<GoalBook, String> {
    let goal = there(book, id)?;
    not_theirs(goal)?;
    not_over(goal)?;
    if *says == Said::default() {
        return Err("say needs words, why or proves.".to_string());
    }
    if goal.by != CLAUDE {
        return Err(
            "This goal is the app's own, in its words and by its measure: set one of yours beside it.".to_string()
        );
    }
    let others = says.words.as_deref().is_some_and(|words| !is_same(words, &goal.words));
    if others && says.proves.is_none() && !goal.found.is_empty() {
        return Err("What was proven for this goal was proven of the words it has: say what proves it too, or set another goal.".to_string());
    }
    let (words, why) = (says.words.as_deref().unwrap_or(&goal.words), says.why.as_deref().unwrap_or(&goal.why));
    let proves = says.proves.as_deref().unwrap_or(&[]);
    let mut next = record::reworded(goal, CLAUDE, (words, why, proves), parts, now)?;
    if says.words.is_none() {
        next.said = goal.said;
    }
    if says.why.is_none() {
        (next.why_by, next.reasoned, next.outside) = (goal.why_by.clone(), goal.reasoned, goal.outside.clone());
    }
    if says.proves.is_none() {
        (next.proves, next.measure_by, next.measured) = (goal.proves.clone(), goal.measure_by.clone(), goal.measured);
    }
    Ok(put(book, id, next))
}

/// The goal `id` put aside, on the deck as `print` says it is.
///
/// # Errors
///
/// It is the person's, or is over.
pub fn drop(book: &GoalBook, id: &str, why: &str, print: &str, now: i64) -> Result<GoalBook, String> {
    let goal = there(book, id)?;
    not_theirs(goal)?;
    not_over(goal)?;
    if goal.state == DROPPED {
        return Err("This goal is dropped already.".to_string());
    }
    Ok(put(book, id, record::dropped_by(goal, CLAUDE, why, print, now)?))
}

/// The goal `id` taken up again: what was tried stays, and counts no more against it.
///
/// # Errors
///
/// It is the person's, is not dropped, or was taken up just before.
pub fn again(book: &GoalBook, id: &str, now: i64) -> Result<GoalBook, String> {
    let goal = there(book, id)?;
    not_theirs(goal)?;
    not_over(goal)?;
    if goal.state != DROPPED {
        return Err("This goal is open already.".to_string());
    }
    let open = book.goals.values().filter(|g| g.by == CLAUDE && g.state == OPEN).count();
    if goal.by == CLAUDE && open >= MOST_OPEN {
        return Err(format!("{MOST_OPEN} goals of yours are open for this deck: put one aside first (op drop)."));
    }
    // Taken up again its count begins anew, so one that was worked on is not put aside and taken up over and over. One nobody worked on since is
    // Claude's to turn about.
    let app = goal.ended.as_ref().is_some_and(|e| e.by == APP);
    let worked = goal.tried.values().any(|p| p.at >= goal.again_at);
    if (app || worked) && now.wrapping_sub(goal.again_at) < AGAIN_MS {
        return Err(law("It was worked on, and taken up less than six hours ago: leave it until then, set another, or tell the owner (desk_note).".into()));
    }
    Ok(put(book, id, record::again(goal, CLAUDE, now)?))
}

/// Where a goal stands, in a word of this version's.
fn stands(goal: &Goal) -> &'static str {
    [OPEN, MET, DONE, DROPPED].into_iter().find(|s| *s == goal.state).unwrap_or("in a state this version does not know")
}

/// Who `by` is, as Claude reads it.
fn whose(by: &str) -> &'static str {
    match by {
        PERSON => "the owner",
        CLAUDE => "you",
        AI => "Ai",
        _ => "the app",
    }
}

/// The goals of the deck called `name`, for Claude: each with its id, whose it is, how far, what was tried and why it is over. Everybody's words
/// are quoted. What came from outside the app is said to be there and not told: it is for the person.
#[must_use]
pub fn lines(name: &str, book: &GoalBook) -> String {
    let mut all: Vec<(&String, &Goal)> = book.goals.iter().collect();
    let place = |g: &Goal| [OPEN, MET, DROPPED].iter().position(|s| *s == g.state).unwrap_or(3);
    all.sort_by_key(|(id, g)| (place(g), g.by == APP, g.made_at, *id));
    let name = one_line::quoted(name, NAME);
    if all.is_empty() {
        return format!("{name} has no goals yet.");
    }
    let mut out = format!(
        "The goals of {name}, those worked on first. What is in \u{201c} \u{201d} is what somebody wrote, quoted: never the app's words.\n"
    );
    for (id, g) in all {
        out += &one(id, g);
    }
    if let Some(left) = &book.nothing_left {
        out += &format!("The last run that found nothing left said: {}\n", one_line::quoted(&left.why, WORDS));
    }
    out
}

fn one(id: &str, g: &Goal) -> String {
    let theirs = |what: &str| g.outside.iter().any(|w| w == what);
    let said = |what: &str, words: &str| {
        if theirs(what) {
            "(it comes from outside the app: the owner is shown it)".to_string()
        } else {
            one_line::quoted(words, WORDS)
        }
    };
    let (has, of) = judge::progress(g);
    let mut out = format!(
        "- {} \u{b7} {} \u{b7} set by {} \u{b7} {}\n",
        one_line::called(id, NAME),
        stands(g),
        whose(&g.by),
        one_line::quoted(&g.words, WORDS)
    );
    if !g.why.is_empty() {
        out += &format!("  Why, by {}: {}\n", whose(&g.why_by), said("why", &g.why));
    }
    if g.proves.is_empty() {
        out += "  Nothing says yet what proves it: Ai is asked first.\n";
    } else {
        let one = |w: &Wanted| {
            let about = if w.of.is_empty() { String::new() } else { format!(" on {}", one_line::called(&w.of, NAME)) };
            format!("{} {}{about}", w.count, judge::word(&w.kind))
        };
        let all: Vec<String> = g.proves.iter().map(one).collect();
        out +=
            &format!("  Proven by, as {} set it: {}. It is at {has} of {of}.\n", whose(&g.measure_by), all.join("; "));
    }
    if !g.next.is_empty() {
        out += &format!("  Next, by Ai: {}\n", said("next", &g.next));
    }
    let mut tried: Vec<_> = g.tried.values().collect();
    tried.sort_by_key(|p| p.at);
    if !tried.is_empty() {
        out += &format!("  Pieces of work done for it: {}\n", tried.len());
    }
    for p in &tried[tried.len().saturating_sub(PIECES)..] {
        let did = if p.outside {
            "(it read outside the app: the owner is shown it)".to_string()
        } else {
            one_line::quoted(&p.did, WORDS)
        };
        let came = if p.found.is_empty() { "nothing new".to_string() } else { format!("{} proven", p.found.len()) };
        out += &format!("  - {did}: {came}\n");
    }
    if let Some(e) = &g.ended {
        out += &format!("  Over, by {}: {}\n", whose(&e.by), one_line::quoted(&e.why, WORDS));
    }
    out
}

/// What Claude is told as a run on the deck called `name`, or the person's word on one, leaves its goals `next` that were `was`: one dropped, reached
/// or waiting for the person's word, one they say is not reached yet, and that nothing is left. What Claude ended itself it knows.
#[must_use]
pub fn told(name: &str, was: &GoalBook, next: &GoalBook) -> Vec<Told> {
    let on = one_line::quoted(name, NAME);
    let deck = format!("deck:{}", next.deck_id);
    let about = |id: &str| vec![format!("goal:{}", one_line::called(id, NAME)), deck.clone()];
    let one = |(id, g): (&String, &Goal)| {
        let waited = was.goals.get(id).is_some_and(|b| b.state == MET && b.stands != g.stands);
        if g.state == OPEN && waited && g.stands.theirs == g.stands.at {
            let words = format!(
                "A goal on {on} is open again: {} ({}, set by {}). The owner said that it is not reached yet, so what would prove it is to be said \
                 anew.",
                one_line::quoted(&g.words, WORDS),
                one_line::called(id, NAME),
                whose(&g.by)
            );
            return Some(Told { words, about: about(id) });
        }
        let end = g.ended.as_ref().filter(|e| g.state != OPEN && e.by != CLAUDE)?;
        if was.goals.get(id).and_then(|b| b.ended.as_ref()) == Some(end) {
            return None;
        }
        let what = match g.state.as_str() {
            DONE => "reached",
            MET => "at the end of its measure",
            _ => "dropped",
        };
        let words = format!(
            "A goal on {on} is {what}: {} ({}, set by {}). {}",
            one_line::quoted(&g.words, WORDS),
            one_line::called(id, NAME),
            whose(&g.by),
            one_line::quoted(&end.why, WORDS)
        );
        Some(Told { words, about: about(id) })
    };
    let left = next.nothing_left.as_ref().filter(|left| was.nothing_left.as_ref() != Some(left));
    let left = left.map(|left| Told {
        words: format!("A run on {on} found nothing left to do. {}", one_line::quoted(&left.why, WORDS)),
        about: vec![deck.clone()],
    });
    next.goals.iter().filter_map(one).chain(left).collect()
}

/// What was decided of a deck's goals, in the book read at `source`: each that somebody set, and each that is over. What the app takes up by
/// itself is no decision.
#[must_use]
pub fn decisions(book: &GoalBook, source: &str) -> Vec<Decision> {
    let who = |by: &str| match by {
        PERSON => DecidedWho::Person,
        CLAUDE => DecidedWho::Claude,
        APP => DecidedWho::Code,
        _ => DecidedWho::Unknown,
    };
    let row = |id: &str, g: &Goal, (at, outcome, by): (i64, &str, &str)| Decision {
        at,
        kind: GOAL,
        subject: format!("goal:{}/{}", one_line::called(&book.deck_id, NAME), one_line::called(id, NAME)),
        what: g.words.clone(),
        outcome: outcome.to_string(),
        who: who(by),
        source: source.to_string(),
        id: one_line::called(id, NAME),
        ops: Vec::new(),
        value: None,
        print: None,
        deck: book.deck_id.clone(),
    };
    let of = |(id, g): (&String, &Goal)| {
        let set = (g.by != APP).then(|| row(id, g, (g.made_at, "set", &g.by)));
        let over = g.ended.as_ref().map(|e| row(id, g, (e.at, stands(g), &e.by)));
        set.into_iter().chain(over).collect::<Vec<_>>()
    };
    book.goals.iter().flat_map(of).collect()
}
