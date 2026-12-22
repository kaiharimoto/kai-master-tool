//! `core/model/CardArt.kt`: a card's alternate artworks: which picture to draw. The deck, the rules and the banlist never
//! see it.
//!
//! Parity lane: `card-art`.

use super::card::{Card, CardId};

const FULL: &str = "https://images.ygoprodeck.com/images/cards/";
const SMALL: &str = "https://images.ygoprodeck.com/images/cards_small/";

/// `arts(card)`: every artwork of it, its own first.
#[must_use]
pub fn arts(card: &Card) -> Vec<CardId> {
    let mut out = vec![card.id];
    for id in &card.alternate_ids {
        if !out.contains(id) {
            out.push(*id);
        }
    }
    out
}

/// `step(card, current, steps)`: the artwork that many along, wrapping at either end. One that is not the card's counts
/// from its own.
#[must_use]
pub fn step(card: &Card, current: Option<CardId>, steps: i32) -> CardId {
    let all = arts(card);
    let at = all.iter().position(|id| *id == current.unwrap_or(card.id)).unwrap_or(0);
    let size = i32::try_from(all.len()).unwrap_or(i32::MAX);
    let along = i32::try_from(at).unwrap_or(0).wrapping_add(steps).rem_euclid(size);
    all[usize::try_from(along).unwrap_or(0)]
}

/// `show(card, art)`: the card as drawn with that artwork: the same card with its passcode and its picture's addresses;
/// the card itself when the artwork is its own, or not one of its.
#[must_use]
pub fn show(card: &Card, art: Option<CardId>) -> Card {
    let Some(art) = art.filter(|a| *a != card.id && card.alternate_ids.contains(a)) else { return card.clone() };
    Card {
        id: art,
        image_url: Some(swap(card.image_url.as_deref(), card.id, art, FULL)),
        image_url_small: Some(swap(card.image_url_small.as_deref(), card.id, art, SMALL)),
        ..card.clone()
    }
}

/// `swap(url, from, to, fallback)`: the address with one passcode in its last segment made the other; `YGOPRODeck`'s own
/// when it has none.
#[must_use]
pub fn swap(url: Option<&str>, from: CardId, to: CardId, fallback: &str) -> String {
    if let Some(url) = url {
        let (folder, name) = url.split_at(url.rfind('/').map_or(0, |at| at + 1));
        let (stem, ext) = name.split_once('.').unwrap_or((name, "jpg"));
        if stem == from.0.to_string() {
            return format!("{folder}{}.{ext}", to.0);
        }
    }
    format!("{fallback}{}.jpg", to.0)
}
