//! `core/model/CardIdentity.kt`: one card, whatever its printing.
//!
//! A deck holds passcodes, and an alternate artwork has its own. Counted by passcode, two of each printing read as
//! two and two, and four copies passed. A card is its canonical passcode, the one the pool resolves any printing to;
//! everything that counts copies goes through here. A passcode the pool does not know stands for itself.

use super::card::{Card, CardId};
use super::deck::Deck;

/// `canonical`: the card's own passcode for any printing of it.
pub fn canonical<'a>(id: CardId, cards: impl Fn(CardId) -> Option<&'a Card>) -> CardId {
    cards(id).map_or(id, |card| card.id)
}

/// `counts`: copies of each card, by canonical passcode, in first-seen order.
pub fn counts<'a>(ids: &[CardId], cards: impl Fn(CardId) -> Option<&'a Card>) -> Vec<(CardId, usize)> {
    let mut out: Vec<(CardId, usize)> = Vec::new();
    for id in ids {
        let card = canonical(*id, &cards);
        match out.iter_mut().find(|(seen, _)| *seen == card) {
            Some((_, n)) => *n += 1,
            None => out.push((card, 1)),
        }
    }
    out
}

/// The same, each card under the printing of it that stands first: what a list a person or Ai reads is made of, so that a card in two
/// artworks is one line of it (B1789).
pub fn listed<'a>(ids: &[CardId], cards: impl Fn(CardId) -> Option<&'a Card>) -> Vec<(CardId, usize)> {
    let first = |card: CardId| ids.iter().copied().find(|id| canonical(*id, &cards) == card).unwrap_or(card);
    counts(ids, &cards).into_iter().map(|(card, n)| (first(card), n)).collect()
}

/// `distinct`: the distinct cards, as canonical passcodes, in first-seen order.
pub fn distinct<'a>(ids: &[CardId], cards: impl Fn(CardId) -> Option<&'a Card>) -> Vec<CardId> {
    counts(ids, cards).into_iter().map(|(id, _)| id).collect()
}

/// `canonicalised`: every printing replaced by its card's passcode, order and length kept.
pub fn canonicalised<'a>(ids: &[CardId], cards: impl Fn(CardId) -> Option<&'a Card>) -> Vec<CardId> {
    ids.iter().map(|id| canonical(*id, &cards)).collect()
}

/// `copiesOf(deck, card)`: copies of `card` across every section, whichever printing each is.
#[must_use]
pub fn copies_of_card(deck: &Deck, card: &Card) -> usize {
    let names = card.passcodes();
    deck.main.iter().chain(&deck.extra).chain(&deck.side).filter(|id| names.contains(id)).count()
}

/// `copiesOf(deck, id, cards)`: copies of the card `id` names; an unknown passcode counts itself.
pub fn copies_of<'a>(deck: &Deck, id: CardId, cards: impl Fn(CardId) -> Option<&'a Card>) -> usize {
    match cards(id) {
        Some(card) => copies_of_card(deck, card),
        None => deck.main.iter().chain(&deck.extra).chain(&deck.side).filter(|each| **each == id).count(),
    }
}

/// `same`: whether two passcodes are one card.
pub fn same<'a>(a: CardId, b: CardId, cards: impl Fn(CardId) -> Option<&'a Card>) -> bool {
    a == b || canonical(a, &cards) == canonical(b, &cards)
}
