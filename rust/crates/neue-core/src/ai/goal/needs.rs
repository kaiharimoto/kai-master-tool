//! What of a deck is proven, and what it still needs, read off what the app keeps of it: what a night's goals are judged by
//! ([`super::judge`]).
//!
//! **Only what the app itself compared or ran is proven**: a run of the engine, the person's games, a ruling's own words. How sure Ai says
//! it is, whose words it says they are and what a check through its own scripts shows are none of it.

use super::chapters;
use super::judge::{self, Fact, Offered};
use super::record::{CHAPTER, ENTRY, LINE, PLAN, Wanted, Weight};
use crate::ai::brain::brain_items::BrainState;
use crate::ai::distinct;
use crate::ai::playbook::playbook::{Kind, Play};
use crate::ai::report::book::guide_book::Chapter;
use crate::ai::swarm::rate::parts::{self, Part};
use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::siding::deck_siding::{self, Matchup, Turn};

/// So many chapters are a guide begun.
const CHAPTERS: i32 = 3;

/// What an entry of the playbook proves, as `state` says it stands; none where nothing the app did stands behind it.
#[must_use]
pub fn entry(play: &Play, state: BrainState) -> Option<Fact> {
    if !matches!(state, BrainState::Checked | BrainState::Measured) {
        return None;
    }
    let own = match play.kind {
        Kind::Line => parts::LINES,
        Kind::Decision => parts::DECISIONS,
        Kind::Ruling => parts::RULINGS,
        Kind::Principle | Kind::Card | Kind::Matchup => parts::PLAN,
    };
    let of = if kotlin::is_blank(&play.against_id) {
        own.to_string()
    } else {
        format!("{}:{}", parts::MATCHUP, play.against_id)
    };
    let kind = if play.kind == Kind::Line { LINE } else { ENTRY };
    Some(Fact { play: Some(Fact::entry(play)), ..fact(&format!("entry:{}", play.id), kind, of, &play.title) })
}

/// The chapters of the guide that say something, in its order, and those that say again what the ones before them do: each of these by its key
/// and its title, for whoever wrote it is told that it counts for nothing.
#[must_use]
pub fn chapters<'a>(guide: impl Iterator<Item = &'a Chapter>) -> (Vec<Fact>, Vec<(String, String)>) {
    let (mut facts, mut again): (Vec<Fact>, Vec<_>) = (Vec::new(), Vec::new());
    for chapter in guide {
        let runs = chapters::runs(chapter);
        // One with no words of its own says nothing, new or old.
        if runs.is_empty() {
            continue;
        }
        let known: Vec<&str> = facts.iter().map(|f| f.runs.as_str()).collect();
        let key = format!("chapter:{}", chapter.id);
        if chapters::adds(&runs, &known) {
            facts.push(Fact { runs, ..fact(&key, CHAPTER, parts::GUIDE.to_string(), &chapter.title) });
        } else {
            again.push((key, chapter.title.clone()));
        }
    }
    (facts, again)
}

/// A deck's plans against one opponent, where cards move for a turn, and as many come in as go out into a deck that may be played.
#[must_use]
pub fn siding(deck: &Deck, matchup: &Matchup, is_extra: impl Fn(CardId) -> Option<bool>) -> Option<Fact> {
    let sided: Vec<_> =
        [Turn::First, Turn::Second].map(|t| matchup.plan(t)).into_iter().filter(|p| p.sided()).collect();
    let plays = |p: &&deck_siding::SidePlan| deck_siding::legal_after(deck, p, &is_extra).is_none();
    if sided.is_empty() || !sided.iter().all(plays) {
        return None;
    }
    // One against no deck of the web's goes by its name: made anew it is the same plan.
    let name = || format!("~{}", kotlin::lowercase(kotlin::trim(&matchup.name)));
    let of = matchup.deck_id.as_ref().map_or_else(|| parts::SIDING.to_string(), |id| format!("{}:{id}", parts::SIDING));
    let key = format!("{}:{}", parts::SIDING, matchup.deck_id.clone().unwrap_or_else(name));
    Some(fact(&key, PLAN, of, &format!("against {}", matchup.name)))
}

fn fact(key: &str, kind: &str, of: String, says: &str) -> Fact {
    Fact { key: key.to_string(), kind: kind.to_string(), of, says: says.to_string(), play: None, runs: String::new() }
}

/// The parts of a deck a proof may be asked of: each kind of them whole, and those the app knows of now.
#[must_use]
pub fn parts_of(offers: &[Offered]) -> Vec<String> {
    let whole =
        [parts::PLAN, parts::LINES, parts::DECISIONS, parts::MATCHUP, parts::SIDING, parts::RULINGS, parts::GUIDE];
    distinct(whole.into_iter().map(str::to_string).chain(offers.iter().map(|o| o.part.clone())))
}

/// What a run may turn to by itself: a deck's `parts`, each with why it matters and what would prove it, and its guide. How another deck
/// plays is no goal of its own: what comes of it is the matchup's.
#[must_use]
pub fn offers(parts: &[Part]) -> Vec<Offered> {
    let kinds = [parts::PLAN, parts::LINES, parts::DECISIONS, parts::MATCHUP, parts::SIDING, parts::RULINGS];
    let mut out: Vec<Offered> = parts
        .iter()
        .filter(|p| kinds.contains(&p.kind.as_str()))
        .map(|p| offered(&p.id, format!("Work out {}.", p.words), why(p), p.weight, judge::proves(&p.id)))
        .collect();
    let chapters = vec![Wanted { kind: CHAPTER.to_string(), of: parts::GUIDE.to_string(), count: CHAPTERS }];
    let why = "What is only in the playbook is not read before a round.".to_string();
    out.push(offered(parts::GUIDE, "Write what was learned into the guide.".to_string(), why, 1.0, chapters));
    out
}

fn offered(part: &str, words: String, why: String, often: f64, proves: Vec<Wanted>) -> Offered {
    let weight = Weight { often, share: 1.0, cost: 1.0, from: "how often the event turns on it".to_string() };
    Offered { part: part.to_string(), words, why, proves, weight: Some(weight) }
}

fn why(part: &Part) -> String {
    let share = format!("{} %", crate::ai::round_to_int(part.weight * 100.0));
    match part.kind.as_str() {
        parts::PLAN => "Every game is played by it.".to_string(),
        parts::LINES => "A game is lost where the hand's best line is not known.".to_string(),
        parts::DECISIONS => "A game between two known decks is won by the better choices.".to_string(),
        parts::MATCHUP => format!("{share} of the field plays it."),
        parts::SIDING => format!("{share} of the games are played against it after siding."),
        _ => "A ruling that is not known costs the game it comes up in.".to_string(),
    }
}
