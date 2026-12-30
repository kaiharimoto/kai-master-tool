//! Two devices' goals made one. Whoever is asked first, and however often, the same comes of it.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::record::{Found, Goal, GoalBook, NothingLeft, Piece};

/// Both sides' goals, each once by its id. What a goal says goes by its newest edit, how it stands by its newest change, each apart, so
/// that the person's words of today stand beside what a run found last night. All that was tried and found stays.
#[must_use]
pub fn books(mine: &GoalBook, theirs: &GoalBook) -> GoalBook {
    let mut goals = mine.goals.clone();
    for (id, goal) in &theirs.goals {
        let both = goals.get(id).map_or_else(|| goal.clone(), |held| one(held, goal));
        goals.insert(id.clone(), both);
    }
    let nothing_left = [&mine.nothing_left, &theirs.nothing_left].into_iter().flatten().max_by(|a, b| left(a, b));
    let deck = if mine.deck_id.is_empty() { &theirs.deck_id } else { &mine.deck_id };
    GoalBook {
        deck_id: deck.clone(),
        version: mine.version.max(theirs.version),
        goals,
        nothing_left: nothing_left.cloned(),
    }
}

fn left(a: &NothingLeft, b: &NothingLeft) -> Ordering {
    (a.at, &a.why, &a.print).cmp(&(b.at, &b.why, &b.print))
}

/// The one with the newer stamp; at a tie the one whose words come later, on either device the same.
fn newer<'a>(a: &'a Goal, b: &'a Goal, at: fn(&Goal) -> i64, words: fn(&Goal) -> String) -> &'a Goal {
    if at(a).cmp(&at(b)).then_with(|| words(a).cmp(&words(b))).is_lt() { b } else { a }
}

/// Whether `what` of a goal's words, "why" or "next", came from outside the app.
fn marked(goal: &Goal, what: &str) -> bool {
    goal.outside.iter().any(|w| w == what)
}

fn one(a: &Goal, b: &Goal) -> Goal {
    let said = |g: &Goal| format!("{:?}", (&g.words, &g.by, &g.why, &g.part, &g.proves, &g.weight, marked(g, "why")));
    let state = |g: &Goal| format!("{:?}", (&g.state, &g.next, &g.ended, marked(g, "next")));
    let says = newer(a, b, |g| g.said_at, said);
    let stands = newer(a, b, |g| g.changed_at, state);
    let marks = [("next", marked(stands, "next")), ("why", marked(says, "why"))];
    Goal {
        words: says.words.clone(),
        by: says.by.clone(),
        why: says.why.clone(),
        part: says.part.clone(),
        proves: says.proves.clone(),
        weight: says.weight.clone(),
        said_at: says.said_at,
        state: stands.state.clone(),
        next: stands.next.clone(),
        outside: marks.into_iter().filter(|(_, on)| *on).map(|(what, _)| what.to_string()).collect(),
        ended: stands.ended.clone(),
        changed_at: stands.changed_at,
        made_at: a.made_at.min(b.made_at),
        again_at: a.again_at.max(b.again_at),
        tried: all(&a.tried, &b.tried, piece),
        found: all(&a.found, &b.found, found),
    }
}

fn all<T: Clone>(a: &BTreeMap<String, T>, b: &BTreeMap<String, T>, both: fn(&T, &T) -> T) -> BTreeMap<String, T> {
    let mut out = a.clone();
    for (key, theirs) in b {
        let joined = out.get(key).map_or_else(|| theirs.clone(), |mine| both(mine, theirs));
        out.insert(key.clone(), joined);
    }
    out
}

/// One piece of work under one id is the same piece: at a difference the later telling of it.
fn piece(a: &Piece, b: &Piece) -> Piece {
    let key = |p: &Piece| (p.at, p.found.clone(), p.refused.clone(), p.run.clone(), p.did.clone(), p.outside);
    if key(a) < key(b) { b.clone() } else { a.clone() }
}

/// Found by both: since the earlier of the two, and gone where neither has it. The app looks again whether it stands.
fn found(a: &Found, b: &Found) -> Found {
    let key = |f: &Found| (f.at, !f.before, f.kind.clone(), f.of.clone(), f.says.clone());
    let first = if key(b) < key(a) { b } else { a };
    Found { gone: a.gone.zip(b.gone).map(|(a, b)| a.max(b)), ..first.clone() }
}
