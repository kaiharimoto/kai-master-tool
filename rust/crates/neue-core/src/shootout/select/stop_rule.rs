//! `core/shootout/select/StopRule.kt`: what a session has settled.

use crate::layout::double_to_int;
use crate::shootout::double_of;
use crate::shootout::model::ratings::{CardRating, Ratings};
use crate::shootout::model::trial::Stratum;

/// `StopRule`: a card is known when its 95 % range is no wider than ± `half_width` in every stratum in play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StopRule {
    /// Points either way.
    pub half_width: f64,
    /// The share of the cards that must be known.
    pub share: f64,
}

impl Default for StopRule {
    fn default() -> Self {
        Self { half_width: 3.0, share: 0.875 }
    }
}

/// `Settled`: how many cards are known, of how many, and whether that is enough to suggest stopping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settled {
    /// Known.
    pub known: usize,
    /// Of.
    pub of: usize,
    /// The rule's width.
    pub half_width: f64,
    /// Enough to stop.
    pub enough: bool,
}

impl Settled {
    /// `toString()`: "21 of 24 cards known within ±3 points".
    #[must_use]
    pub fn to_text(&self) -> String {
        format!("{} of {} cards known within ±{} points", self.known, self.of, double_to_int(self.half_width))
    }
}

impl StopRule {
    /// `read(ratings, strata)`: a card no hand of a stratum can hold is left out of it.
    #[must_use]
    pub fn read(&self, ratings: &Ratings, strata: &[Stratum]) -> Settled {
        let mut by_card: Vec<(usize, bool)> = Vec::new();
        let dealt = |r: &&CardRating| strata.contains(&r.stratum) && r.draw_share > 0.0;
        for r in ratings.cards.iter().filter(dealt) {
            let tight = r.estimate.half_width95() <= self.half_width;
            match by_card.iter_mut().find(|(card, _)| *card == r.card) {
                Some((_, known)) => *known &= tight,
                None => by_card.push((r.card, tight)),
            }
        }
        let known = by_card.iter().filter(|(_, known)| *known).count();
        let of = by_card.len();
        let enough = of > 0 && double_of(known) >= self.share * double_of(of);
        Settled { known, of, half_width: self.half_width, enough }
    }
}
