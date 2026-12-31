//! Two devices' goals made one. Whoever is asked first, and however often, the same comes of it.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::record::{Found, Goal, GoalBook, NothingLeft, Piece, Stamp};

/// Both sides' goals, each once by its id. What a goal says, why, what proves it and how it stands go each by its own stamp, in which the
/// person's hand comes before the clock, so that their words of today stand beside what a run found last night, and what they put aside
/// stays aside though a run wrote of it later. All that was tried and found stays.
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

/// The one whose stamp of a part is later, the person's hand first ([`super::record::Stamp`]); at a tie the one whose words come later, on
/// either device the same.
fn newer<'a>(a: &'a Goal, b: &'a Goal, at: fn(&Goal) -> Stamp, words: fn(&Goal) -> String) -> &'a Goal {
    if at(a).cmp(&at(b)).then_with(|| words(a).cmp(&words(b))).is_lt() { b } else { a }
}

/// Whether `what` of a goal's words, "why" or "next", came from outside the app.
fn marked(goal: &Goal, what: &str) -> bool {
    goal.outside.iter().any(|w| w == what)
}

/// Each part of a goal as it was last written: its words, why, what proves it, and how it stands.
fn one(a: &Goal, b: &Goal) -> Goal {
    let says = newer(a, b, |g| g.said, |g| format!("{:?}", (&g.words, &g.by, &g.part, &g.weight)));
    let reasons = newer(a, b, |g| g.reasoned, |g| format!("{:?}", (&g.why, &g.why_by, marked(g, "why"))));
    let measures = newer(a, b, |g| g.measured, |g| format!("{:?}", (&g.proves, &g.measure_by)));
    let state = |g: &Goal| format!("{:?}", (&g.state, &g.next, &g.ended, g.again_at, marked(g, "next")));
    let stands = newer(a, b, |g| g.stands, state);
    let marks = [("next", marked(stands, "next")), ("why", marked(reasons, "why"))];
    Goal {
        words: says.words.clone(),
        by: says.by.clone(),
        part: says.part.clone(),
        weight: says.weight.clone(),
        said: says.said,
        why: reasons.why.clone(),
        why_by: reasons.why_by.clone(),
        reasoned: reasons.reasoned,
        proves: measures.proves.clone(),
        measure_by: measures.measure_by.clone(),
        measured: measures.measured,
        state: stands.state.clone(),
        next: stands.next.clone(),
        outside: marks.into_iter().filter(|(_, on)| *on).map(|(what, _)| what.to_string()).collect(),
        ended: stands.ended.clone(),
        again_at: stands.again_at,
        stands: stands.stands,
        made_at: a.made_at.min(b.made_at),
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
    let key = |f: &Found| {
        (f.at, !f.before, f.kind.clone(), f.of.clone(), f.says.clone(), format!("{:?}", f.play), f.runs.clone())
    };
    let first = if key(b) < key(a) { b } else { a };
    Found { gone: a.gone.zip(b.gone).map(|(a, b)| a.max(b)), ..first.clone() }
}
