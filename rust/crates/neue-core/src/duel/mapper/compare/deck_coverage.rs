//! `core/duel/mapper/compare/DeckCoverage.kt`: what the engine can play of a deck, its distinct cards, those it plays and
//! those it plays as inert.
//!
//! Parity lane: `mapper-compare`.

use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::kit::{BLANK, GoldfishKit};

/// `DeckCoverage`: the deck's distinct cards, those that play, those inert (most copies first), and each one's copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckCoverage {
    /// `cards`.
    pub cards: Vec<i32>,
    /// `playing`.
    pub playing: Vec<i32>,
    /// `inert`.
    pub inert: Vec<i32>,
    /// `copies`, in the order first met.
    pub copies: Vec<(i32, i32)>,
}

impl DeckCoverage {
    fn copies_of(&self, c: i32) -> i32 {
        self.copies.iter().find(|(k, _)| *k == c).map_or(0, |e| e.1)
    }

    /// `words`: "24 of 30 cards play".
    #[must_use]
    pub fn words(&self) -> String {
        if self.inert.is_empty() {
            "Every card of the deck plays".to_string()
        } else {
            format!("{} of {} cards play", self.playing.len(), self.cards.len())
        }
    }

    /// `inertCopies`.
    #[must_use]
    pub fn inert_copies(&self) -> i32 {
        let mut sum: i32 = 0;
        for c in &self.inert {
            sum = sum.wrapping_add(self.copies_of(*c));
        }
        sum
    }

    /// `DeckCoverage.of(deck, kit)`.
    #[must_use]
    pub fn of(deck: &GoldfishDeck, kit: &GoldfishKit) -> Self {
        let mut copies: Vec<(i32, i32)> = Vec::new();
        for c in deck.main.iter().chain(deck.extra.iter()).map(|c| kit.canonical(*c)).filter(|c| *c != BLANK) {
            match copies.iter_mut().find(|(k, _)| *k == c) {
                Some(e) => e.1 += 1,
                None => copies.push((c, 1)),
            }
        }
        let mut cards: Vec<i32> = copies.iter().map(|e| e.0).collect();
        cards.sort_unstable();
        let playing: Vec<i32> = cards.iter().copied().filter(|c| kit.known(*c)).collect();
        let mut inert: Vec<i32> = cards.iter().copied().filter(|c| !kit.known(*c)).collect();
        let of = |c: i32| copies.iter().find(|(k, _)| *k == c).map_or(0, |e| e.1);
        inert.sort_by(|a, b| of(*b).cmp(&of(*a)).then(a.cmp(b)));
        Self { cards, playing, inert, copies }
    }
}
