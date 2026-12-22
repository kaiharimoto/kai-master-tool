//! `core/shootout/select/Proposal.kt`: the next trial to show, and the picker's settings.

use crate::shootout::model::hand::Hand;
use crate::shootout::model::trial::Stratum;

/// `Reason`: why a trial was shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The picker's choice.
    Chosen,
    /// A plain shuffle, the honesty check.
    Plain,
    /// A hand shown before.
    Repeat,
}

impl Reason {
    /// `Bench.reasonWord`: as a kept trial says it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Chosen => "chosen",
            Self::Plain => "plain",
            Self::Repeat => "repeat",
        }
    }
}

/// `Proposal.Rate`: rate a hand on the five-point scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rate {
    /// The hand.
    pub hand: Hand,
    /// The opponent's, in a matchup.
    pub opponent: Option<Hand>,
    /// The stratum.
    pub stratum: Stratum,
    /// Why it is shown.
    pub reason: Reason,
}

/// `Proposal.Compare`: which of two hands would you rather open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compare {
    /// The left hand.
    pub left: Hand,
    /// The right hand.
    pub right: Hand,
    /// The opponent's, in a matchup.
    pub opponent: Option<Hand>,
    /// The stratum.
    pub stratum: Stratum,
    /// Why it is shown.
    pub reason: Reason,
}

/// `Proposal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proposal {
    /// A rating.
    Rate(Rate),
    /// A comparison.
    Compare(Compare),
}

impl Proposal {
    /// `stratum`.
    #[must_use]
    pub fn stratum(&self) -> Stratum {
        match self {
            Self::Rate(r) => r.stratum,
            Self::Compare(c) => c.stratum,
        }
    }

    /// `opponent`.
    #[must_use]
    pub fn opponent(&self) -> Option<&Hand> {
        match self {
            Self::Rate(r) => r.opponent.as_ref(),
            Self::Compare(c) => c.opponent.as_ref(),
        }
    }

    /// `reason`.
    #[must_use]
    pub fn reason(&self) -> Reason {
        match self {
            Self::Rate(r) => r.reason,
            Self::Compare(c) => c.reason,
        }
    }
}

/// `PickerSettings`: the defaults are the simulation's tuning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickerSettings {
    /// Plain shuffled hands, about one trial in six.
    pub plain_share: f64,
    /// Hands shown again unannounced.
    pub repeat_share: f64,
    /// Trials before a hand may come back.
    pub repeat_age: usize,
    /// Trials that are comparisons at least this often.
    pub compare_share: f64,
    /// Opening hands dealt a step as candidates.
    pub hand_candidates: usize,
    /// One-card variants of judged hands offered a step.
    pub compare_candidates: usize,
    /// Rounds of one-card improvements to the chosen hand.
    pub climb: usize,
    /// How much a pair's range counts beside a card's.
    pub pair_weight: f64,
    /// How much a card's worth as the turn's draw counts beside its worth in the five.
    pub drawn_weight: f64,
    /// How much the real-world win rate's range counts.
    pub win_rate_weight: f64,
    /// Hands the picker averages its targets over.
    pub target_pool: usize,
    /// A likeliest answer this sure, on a hand known this tightly, is not shown.
    pub skip_certainty: f64,
    /// See [`Self::skip_certainty`].
    pub skip_sd: f64,
    /// How far the strata may drift apart, with a tenth of the trials.
    pub balance_slack: usize,
    /// A session pinned to one stratum.
    pub pinned: Option<Stratum>,
}

impl Default for PickerSettings {
    fn default() -> Self {
        Self {
            plain_share: 1.0 / 6.0,
            repeat_share: 1.0 / 20.0,
            repeat_age: 8,
            compare_share: 1.0 / 20.0,
            hand_candidates: 240,
            compare_candidates: 40,
            climb: 6,
            pair_weight: 1.0,
            drawn_weight: 0.5,
            win_rate_weight: 0.5,
            target_pool: 120,
            skip_certainty: 0.9,
            skip_sd: 0.35,
            balance_slack: 2,
            pinned: None,
        }
    }
}
