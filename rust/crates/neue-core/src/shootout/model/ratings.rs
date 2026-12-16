//! `core/shootout/model/Ratings.kt`: a reported number with its range ([`Estimate`]), a card's and a pair's ratings,
//! what the trials say per stratum ([`Ratings`]), and a number read out of the model with its gradient
//! ([`Contrast`], of a [`Target`]).
//!
//! Parity lane: `shootout-report`.

use crate::kotlin;
use crate::shootout::at_least;
use crate::shootout::math::logistic::Normal;

use super::fitter::Fit;
use super::model_spec::CardPair;
use super::trial::Stratum;

/// `Estimate`: a reported number in points of win chance, with its Laplace standard deviation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// The number.
    pub value: f64,
    /// Its standard deviation.
    pub sd: f64,
}

impl Estimate {
    /// `range80`: the estimate ± [`Normal::Z80`] standard deviations.
    pub fn range80(&self) -> (f64, f64) {
        (self.value - Normal::Z80 * self.sd, self.value + Normal::Z80 * self.sd)
    }

    /// `range95`: the estimate ± [`Normal::Z95`] standard deviations.
    pub fn range95(&self) -> (f64, f64) {
        (self.value - Normal::Z95 * self.sd, self.value + Normal::Z95 * self.sd)
    }

    /// `halfWidth95`: half the 95 % range.
    pub fn half_width95(&self) -> f64 {
        Normal::Z95 * self.sd
    }

    /// `excludesZero`: whether the 95 % range lies wholly on one side of zero.
    pub fn excludes_zero(&self) -> bool {
        let (start, end) = self.range95();
        start > 0.0 || end < 0.0
    }

    /// `toString`: `12.3 ± 4.5`, each rounded to a tenth, half to even, and written as Kotlin writes a double.
    pub fn to_text(&self) -> String {
        format!("{} \u{b1} {}", tenth(self.value), tenth(self.half_width95()))
    }
}

/// `fmt`: `round(x * 10) / 10`, Kotlin's `round` taking a half to the even neighbour.
fn tenth(x: f64) -> String {
    kotlin::double_to_string((x * 10.0).round_ties_even() / 10.0)
}

/// `CardRating`: one card's rating in one stratum, and the chance it is in an opening hand at all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardRating {
    /// The card.
    pub card: usize,
    /// The stratum.
    pub stratum: Stratum,
    /// The change in win chance from one more copy, against the card the deck would have dealt instead.
    pub estimate: Estimate,
    /// The chance it is in an opening hand (or, as the turn's draw, the chance it is the draw).
    pub draw_share: f64,
}

/// `PairRating`: one pair's extra win chance from holding both, and how many trials showed a hand holding both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairRating {
    /// The pair.
    pub pair: CardPair,
    /// The stratum.
    pub stratum: Stratum,
    /// The extra win chance.
    pub estimate: Estimate,
    /// How many trials showed a hand holding both.
    pub backed_by: usize,
}

impl PairRating {
    /// `shown`: only once its 95 % range excludes zero.
    pub fn shown(&self) -> bool {
        self.estimate.excludes_zero()
    }
}

/// `Ratings`: what the trials say, per stratum.
#[derive(Debug, Clone, PartialEq)]
pub struct Ratings {
    /// The cards in the opening five, stratum by stratum.
    pub cards: Vec<CardRating>,
    /// The pairs.
    pub pairs: Vec<PairRating>,
    /// The hands' real-world win rate, in the strata's order.
    pub win_rates: Vec<(Stratum, Estimate)>,
    /// Each card as the turn's draw, going second.
    pub drawn: Vec<CardRating>,
}

impl Ratings {
    /// `cards(stratum)`: the cards' ratings in `stratum`, by card.
    pub fn cards_in(&self, stratum: Stratum) -> Vec<CardRating> {
        self.cards.iter().filter(|it| it.stratum == stratum).copied().collect()
    }

    /// `drawn(stratum)`: the cards' ratings as the turn's draw in `stratum`; empty going first.
    pub fn drawn_in(&self, stratum: Stratum) -> Vec<CardRating> {
        self.drawn.iter().filter(|it| it.stratum == stratum).copied().collect()
    }

    /// `shownPairs`: the pairs worth showing.
    pub fn shown_pairs(&self) -> Vec<PairRating> {
        self.pairs.iter().filter(|it| it.shown()).copied().collect()
    }
}

/// `Target`: what a [`Contrast`] is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Card `card` in the opening five.
    Card {
        /// The card.
        card: usize,
        /// The stratum.
        stratum: Stratum,
    },
    /// Card `card` as the turn's draw, going second.
    Drawn {
        /// The card.
        card: usize,
        /// The stratum.
        stratum: Stratum,
    },
    /// Pair number `pair`.
    Pair {
        /// The pair's number.
        pair: usize,
        /// The stratum.
        stratum: Stratum,
    },
    /// The stratum's win rate.
    WinRate {
        /// The stratum.
        stratum: Stratum,
    },
    /// One more copy of card `card` in the deck, in a random other card's place.
    Next {
        /// The card.
        card: usize,
        /// The stratum.
        stratum: Stratum,
    },
    /// One copy of `from` made a copy of `to`, none being any other card alike.
    Variant {
        /// The card given up.
        from: Option<usize>,
        /// The card it becomes.
        to: Option<usize>,
        /// The stratum.
        stratum: Stratum,
    },
}

impl Target {
    /// `stratum`.
    pub fn stratum(&self) -> Stratum {
        match self {
            Self::Card { stratum, .. }
            | Self::Drawn { stratum, .. }
            | Self::Pair { stratum, .. }
            | Self::WinRate { stratum }
            | Self::Next { stratum, .. }
            | Self::Variant { stratum, .. } => *stratum,
        }
    }
}

/// `Contrast`: a number read out of the model with its gradient over the parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Contrast {
    /// What it is of.
    pub target: Target,
    /// The number, in points of win chance.
    pub value: f64,
    /// Its gradient, in points.
    pub gradient: Vec<f64>,
}

impl Contrast {
    /// `sd`: the number's standard deviation under `fit`, by the delta method.
    pub fn sd(&self, fit: &Fit) -> f64 {
        at_least(fit.covariance.quadratic(&self.gradient), 0.0).sqrt()
    }
}
