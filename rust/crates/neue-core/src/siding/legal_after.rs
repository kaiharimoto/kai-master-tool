//! `SidingMath.legalAfter`, and the one rule it asks, the Lounge's `LoungeMatch.check` (`core/duel/lounge`, whose rooms
//! are R7.3b's).
//!
//! Parity lane: `prep-day`.

use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::siding::deck_siding::{SidePlan, post_side};

/// `SidingMath.legalAfter(deck, plan, isExtra)`: what is wrong with the deck the plan leaves, or none.
pub fn legal_after(deck: &Deck, plan: &SidePlan, is_extra: impl Fn(CardId) -> Option<bool>) -> Option<String> {
    check(deck, &post_side(deck, plan, |id| is_extra(id) == Some(true)), is_extra)
}

/// `LoungeMatch.check(kept, proposed, isExtra)`: whether `proposed` is a legal siding of `kept`, the problem in words.
/// `is_extra` answers none for a card not known, which is not judged.
pub fn check(kept: &Deck, proposed: &Deck, is_extra: impl Fn(CardId) -> Option<bool>) -> Option<String> {
    let all = |deck: &Deck| {
        let mut ids = [&deck.main[..], &deck.extra[..], &deck.side[..]].concat();
        ids.sort_unstable();
        ids
    };
    if all(kept) != all(proposed) {
        return Some("Siding moves cards between your decks: none may come in or go out".to_string());
    }
    if proposed.side.len() != kept.side.len() {
        return Some(format!("Side card for card: your Side Deck stays at {}", kept.side.len()));
    }
    let least = kept.main.len().min(40);
    if proposed.main.len() < least {
        return Some(format!("Your Main Deck needs at least {least} cards"));
    }
    if proposed.main.len() > 60 {
        return Some("Your Main Deck holds at most 60 cards".to_string());
    }
    if proposed.extra.len() > 15 {
        return Some("Your Extra Deck holds at most 15 cards".to_string());
    }
    if proposed.main.iter().any(|id| is_extra(*id) == Some(true)) {
        return Some("An Extra Deck card cannot go in the Main Deck".to_string());
    }
    if proposed.extra.iter().any(|id| is_extra(*id) == Some(false)) {
        return Some("Only Extra Deck cards go in the Extra Deck".to_string());
    }
    None
}
