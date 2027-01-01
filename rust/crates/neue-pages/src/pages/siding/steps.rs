//! What was done on the page, a step each, for Ctrl Z and Ctrl Shift Z (B1564): a card marked out or in, a why, a note, an
//! opponent. The deck itself is not on the page, so none of its own steps is taken here, where nobody would see it go.
//!
//! A step is of the matchups it changed and of nothing else: another device's plans, and Ai's, may have come since (B333).

use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::{DeckSiding, Matchup, SidePlan, Turn};

use super::{LOOSE, read, save};
use crate::shell::{App, nothing_to_step};
use crate::webs::Webs;

/// How many are kept.
const MOST: usize = 100;

/// One matchup as it was and as it was left, and where it stood; none where it was not there.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    at: usize,
    was: Option<Matchup>,
    is: Option<Matchup>,
}

impl Change {
    fn id(&self) -> &str {
        self.was.as_ref().or(self.is.as_ref()).map_or("", |m| m.id.as_str())
    }

    fn back(self) -> Self {
        Change { was: self.is, is: self.was, ..self }
    }
}

/// One thing done to a deck's plans.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    deck: String,
    changes: Vec<Change>,
}

/// What can be taken back, and what was and can be done again.
#[derive(Default)]
pub(crate) struct Steps {
    done: Vec<Step>,
    undone: Vec<Step>,
}

impl Steps {
    /// `deck`'s plans went from `was` to `is` by the person's hand on the page. Letters written one after another in the same place are
    /// one thing done.
    pub(super) fn made(&mut self, deck: &str, was: &DeckSiding, is: &DeckSiding) {
        let step = Step { deck: deck.to_string(), changes: changes(was, is) };
        if step.changes.is_empty() {
            return;
        }
        self.undone.clear();
        if let Some(last) = self.done.last_mut().filter(|last| goes_on(last, &step)) {
            last.changes[0].is.clone_from(&step.changes[0].is);
            return;
        }
        self.done.push(step);
        let over = self.done.len().saturating_sub(MOST);
        self.done.drain(..over);
    }

    /// The taking away of the matchup `id` was undone by its own note, and is nothing to take back any more.
    pub(super) fn forget(&mut self, id: &str) {
        self.done.pop_if(|step| matches!(&step.changes[..], [only] if only.is.is_none() && only.id() == id));
    }
}

/// Every matchup that is another in `is` than in `was`.
fn changes(was: &DeckSiding, is: &DeckSiding) -> Vec<Change> {
    let gone = was.matchups.iter().enumerate().filter_map(|(at, m)| {
        let now = is.by_id(Some(&m.id));
        (now != Some(m)).then(|| Change { at, was: Some(m.clone()), is: now.cloned() })
    });
    let new = is.matchups.iter().enumerate().filter(|(_, m)| was.by_id(Some(&m.id)).is_none());
    gone.chain(new.map(|(at, m)| Change { at, was: None, is: Some(m.clone()) })).collect()
}

/// Whether `next` writes on in the words that `last` wrote in.
fn goes_on(last: &Step, next: &Step) -> bool {
    let ([before], [after]) = (&last.changes[..], &next.changes[..]) else { return false };
    let same = last.deck == next.deck && before.is == after.was && before.was.is_some();
    same && wrote(before).is_some_and(|place| wrote(after) == Some(place))
}

/// What a person writes of a matchup.
#[derive(PartialEq)]
enum Words {
    Note,
    Why(Turn),
}

/// Which of its words a change is of, where it is of nothing else.
fn wrote(change: &Change) -> Option<Words> {
    let (was, is) = (change.was.as_ref()?, change.is.as_ref()?);
    let with_why = |turn: Turn| {
        let plan = SidePlan { note: is.plan(turn).note.clone(), ..was.plan(turn).clone() };
        was.clone().with_plan(turn, plan)
    };
    if was.note != is.note && (Matchup { note: is.note.clone(), ..was.clone() }) == *is {
        return Some(Words::Note);
    }
    Turn::ENTRIES
        .into_iter()
        .find(|turn| was.plan(*turn).note != is.plan(*turn).note && with_why(*turn) == *is)
        .map(Words::Why)
}

/// What a step was, in words: of one card by its name, else of the plan or the opponent.
fn said(app: &App, step: &Step) -> String {
    let none = SidePlan::default();
    let [change] = &step.changes[..] else { return "the plans of several matchups".into() };
    let (was, is) = match (&change.was, &change.is) {
        (Some(was), Some(is)) => (was, is),
        (None, Some(is)) if !is.started() => return format!("{} added", is.name),
        // Its first change makes it: what was done is the change.
        (None, Some(is)) => {
            (&Matchup { first: none.clone(), second: none.clone(), note: String::new(), ..is.clone() }, is)
        }
        (Some(was), None) => return format!("{} removed", was.name),
        (None, None) => return String::new(),
    };
    if let Some(turn) = Turn::ENTRIES.into_iter().find(|turn| was.plan(*turn) != is.plan(*turn)) {
        return moved(app, was.plan(turn), is.plan(turn), turn);
    }
    if was.note != is.note {
        return format!("the note on {}", is.name);
    }
    match (&was.deck_id, &is.deck_id) {
        (Some(_), None) => format!("{}\u{2019}s decklist unlinked", is.name),
        (from, Some(_)) if from != &is.deck_id => format!("{}\u{2019}s decklist linked", is.name),
        _ => format!("{} changed", is.name),
    }
}

fn moved(app: &App, was: &SidePlan, is: &SidePlan, turn: Turn) -> String {
    // The one card there is more of in `more`.
    let one = |more: &[CardId], less: &[CardId]| {
        let mut left = more.to_vec();
        for card in less {
            left.iter().position(|id| id == card).map(|at| left.remove(at));
        }
        (left.len() == 1 && more.len() == less.len() + 1).then(|| left[0])
    };
    let named =
        |card: CardId| app.builder.cards.by_id(card).map_or_else(|| card.0.to_string(), |card| card.name.clone());
    let same = (was.out == is.out, was.into == is.into, was.note == is.note);
    let words = match same {
        (false, true, true) => one(&is.out, &was.out)
            .map(|card| format!("{} out", named(card)))
            .or_else(|| one(&was.out, &is.out).map(|card| format!("{} not out", named(card)))),
        (true, false, true) => one(&is.into, &was.into)
            .map(|card| format!("{} in", named(card)))
            .or_else(|| one(&was.into, &is.into).map(|card| format!("{} not in", named(card)))),
        (true, true, false) => Some("the why".into()),
        _ => None,
    };
    format!("{}, {}", words.unwrap_or_else(|| "the plan".into()), turn.words())
}

/// The last thing done on the page taken back, or, with `again`, the last taken back done once more; said, and turned to.
pub(super) fn step(app: &mut App, again: bool) {
    super::fresh(app);
    let Some((deck, now)) = read(app, |m| Some((m.me.entry.id.clone(), m.siding.clone()))) else {
        nothing_to_step(app, again);
        return;
    };
    let taken = app.with(|webs: &mut Webs, _| {
        let steps = &mut webs.steps;
        let of = if again { &mut steps.undone } else { &mut steps.done };
        // Another deck's steps wait for it.
        let at = of.iter().rposition(|step| step.deck == deck)?;
        Some(of.remove(at))
    });
    let Some(step) = taken else {
        nothing_to_step(app, again);
        return;
    };
    let words = said(app, &step);
    // As it is to be: what was, or what was done.
    let ways: Vec<Change> =
        step.changes.iter().cloned().map(|change| if again { change.back() } else { change }).collect();
    if ways.iter().any(|change| now.by_id(Some(change.id())) != change.is.as_ref()) {
        return app.note(format!("Changed since, so it stays: {words}"));
    }
    let mut next = now;
    for change in &ways {
        next.matchups.retain(|m| m.id != change.id());
        if let Some(was) = &change.was {
            next.matchups.insert(change.at.min(next.matchups.len()), was.clone());
        }
    }
    if !save(app, &deck, &next) {
        return;
    }
    turned(app, &ways);
    app.with(|webs: &mut Webs, _| {
        let steps = &mut webs.steps;
        if again { &mut steps.done } else { &mut steps.undone }.push(step);
    });
    app.note(format!("{} {words}", if again { "Done again:" } else { "Taken back:" }));
}

/// The page on the matchup and the turn that changed, where they are still there.
fn turned(app: &mut App, ways: &[Change]) {
    let [change] = ways else { return };
    let Some(there) = change.was.as_ref() else { return };
    let turn = change.is.as_ref().and_then(|is| Turn::ENTRIES.into_iter().find(|t| is.plan(*t) != there.plan(*t)));
    app.with(|webs: &mut Webs, _| {
        let linked = there.deck_id.clone().filter(|id| webs.deck(id).is_some());
        webs.editor.selected = Some(linked.unwrap_or_else(|| format!("{LOOSE}{}", there.id)));
        if let Some(turn) = turn {
            webs.editor.turn = turn;
        }
    });
}
