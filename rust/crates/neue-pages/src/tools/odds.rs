//! `core/hand/CardSetOdds.kt`, and what searches what in a deck (`GoalCount.searchersIn`): the chance an opening hand holds at
//! least so many of one set of cards and so many of another, counted by card whatever its printing, exact where the sets share
//! cards. Its Kotlin file is pinned, and `hand_odds` in `fixtures/tools/` holds what it answers.

use neue_core::deck::ban_source::BanSource;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::world::card_text;
use neue_core::world::goals::NO_MAX;
use neue_core::world::hand_math::{Bound, HandCounter, TooBig};

/// `Need`: at least so many of these cards, any printing of each.
pub(super) struct Need<'a> {
    pub cards: &'a [CardId],
    pub at_least: i32,
}

/// `Answer`: the odds of five cards and of six, the copies of each need's cards, and those that are in more than one.
pub(super) struct Answer {
    pub first: f64,
    pub second: f64,
    pub copies: Vec<usize>,
    pub shared: usize,
}

/// `CardSetOdds.of(main, needs, cards)`.
pub(super) fn of(main: &[CardId], needs: &[Need<'_>], cards: &CardIndex) -> Result<Answer, String> {
    let by_id = |id: CardId| cards.by_id(id);
    let deck = card_identity::canonicalised(main, by_id);
    let sets: Vec<Vec<CardId>> = needs.iter().map(|n| card_identity::distinct(n.cards, by_id)).collect();
    let copies = sets.iter().map(|s| deck.iter().filter(|c| s.contains(c)).count()).collect();
    let shared = deck.iter().filter(|c| sets.iter().filter(|s| s.contains(c)).count() > 1).count();
    let words = |ids: &[CardId]| ids.iter().map(|id| id.0.to_string()).collect::<Vec<_>>();
    let counter = HandCounter::of(&words(&deck), &sets.iter().map(|s| words(s)).collect::<Vec<_>>());
    let bound = |(set, n): (usize, &Need<'_>)| Bound { set, min: n.at_least.max(0), max: NO_MAX };
    let goal = [needs.iter().enumerate().map(bound).collect::<Vec<_>>()];
    let at = |hand| counter.probability(&goal, hand).map_err(|TooBig| TooBig::WORDS.to_string());
    Ok(Answer { first: at(5)?, second: at(6)?, copies, shared })
}

/// `CardSetOdds.legalised(deck, cards, limits)`: the Main Deck with the copies a list does not allow taken out, its last ones
/// first, and each card's name with how many went. Copies in the Extra and Side Decks use a card's allowance before it.
pub(super) fn legalised(deck: &Deck, cards: &CardIndex, limits: &dyn BanSource) -> (Vec<CardId>, Vec<(String, usize)>) {
    let elsewhere: Vec<CardId> = deck.extra.iter().chain(&deck.side).copied().collect();
    let elsewhere = card_identity::counts(&elsewhere, |id| cards.by_id(id));
    let mut allowed: Vec<(CardId, usize)> = Vec::new();
    let (mut main, mut removed) = (Vec::new(), Vec::<(String, usize)>::new());
    for id in &deck.main {
        let Some(card) = cards.by_id(*id) else {
            main.push(*id);
            continue;
        };
        let at = allowed.iter().position(|(have, _)| *have == card.id).unwrap_or_else(|| {
            let used = elsewhere.iter().find(|(have, _)| *have == card.id).map_or(0, |(_, n)| *n);
            allowed.push((card.id, limits.status_of(card).max_copies().min(Deck::MAX_COPIES).saturating_sub(used)));
            allowed.len() - 1
        });
        if allowed[at].1 > 0 {
            allowed[at].1 -= 1;
            main.push(*id);
        } else if let Some((_, n)) = removed.iter_mut().find(|(name, _)| *name == card.name) {
            *n += 1;
        } else {
            removed.push((card.name.clone(), 1));
        }
    }
    (main, removed)
}

/// `GoalCount.searchersIn(deck, cards)`: the deck's cards whose text searches one of `targets`.
pub(super) fn searchers(main: &[CardId], cards: &CardIndex, targets: &[CardId]) -> Vec<CardId> {
    let wanted: Vec<&Card> = targets.iter().filter_map(|id| cards.by_id(*id)).collect();
    let mut out: Vec<CardId> = Vec::new();
    for id in main {
        let searches = |card: &Card| {
            let mut links = card_text::links(card).into_iter().filter(|l| l.verb == "searches" && l.filter.specific());
            links.any(|l| wanted.iter().any(|b| l.filter.matches(b)))
        };
        if !targets.contains(id) && !out.contains(id) && cards.by_id(*id).is_some_and(searches) {
            out.push(*id);
        }
    }
    out
}
