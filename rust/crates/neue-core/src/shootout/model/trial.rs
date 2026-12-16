//! `core/shootout/model/Trial.kt`: the ways a game is started that the shootout keeps apart ([`Stratum`]), the five
//! answers ([`Answer`]), and one answered trial ([`Trial`]).
//!
//! Parity lanes: `shootout-hands` (the strata and answers), `shootout-fit` (trials, read by the fit).

use super::hand::Hand;

/// `Stratum`: the deck on its own, first or second; and per matchup, game one or sided, first or second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stratum {
    /// The deck alone, going first.
    AloneFirst,
    /// The deck alone, going second.
    AloneSecond,
    /// Game one of a matchup, going first.
    G1First,
    /// Game one of a matchup, going second.
    G1Second,
    /// A sided game of a matchup, going first.
    SidedFirst,
    /// A sided game of a matchup, going second.
    SidedSecond,
}

impl Stratum {
    /// `entries`, in Kotlin's order.
    pub const ENTRIES: [Self; 6] =
        [Self::AloneFirst, Self::AloneSecond, Self::G1First, Self::G1Second, Self::SidedFirst, Self::SidedSecond];

    /// `ordinal`.
    pub fn ordinal(self) -> usize {
        match self {
            Self::AloneFirst => 0,
            Self::AloneSecond => 1,
            Self::G1First => 2,
            Self::G1Second => 3,
            Self::SidedFirst => 4,
            Self::SidedSecond => 5,
        }
    }

    /// `name`.
    pub fn name(self) -> &'static str {
        match self {
            Self::AloneFirst => "ALONE_FIRST",
            Self::AloneSecond => "ALONE_SECOND",
            Self::G1First => "G1_FIRST",
            Self::G1Second => "G1_SECOND",
            Self::SidedFirst => "SIDED_FIRST",
            Self::SidedSecond => "SIDED_SECOND",
        }
    }

    /// `goingFirst`.
    pub fn going_first(self) -> bool {
        matches!(self, Self::AloneFirst | Self::G1First | Self::SidedFirst)
    }

    /// `sided`.
    pub fn sided(self) -> bool {
        matches!(self, Self::SidedFirst | Self::SidedSecond)
    }

    /// `alone`.
    pub fn alone(self) -> bool {
        matches!(self, Self::AloneFirst | Self::AloneSecond)
    }

    /// `handSize`: the player going first opens five; the player going second has six by their first turn.
    pub fn hand_size(self) -> usize {
        if self.going_first() { 5 } else { 6 }
    }

    /// `opponentHandSize`: six when you go first, five when they do.
    pub fn opponent_hand_size(self) -> usize {
        if self.going_first() { 6 } else { 5 }
    }
}

/// `Answer`: the five-point answer to a trial, from worst to best so its order is the value's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Answer {
    /// A clear loss.
    ClearLoss,
    /// Leaning to a loss.
    LeanLoss,
    /// A coin flip.
    CoinFlip,
    /// Leaning to a win.
    LeanWin,
    /// A clear win.
    ClearWin,
}

impl Answer {
    /// `entries`, worst to best.
    pub const ENTRIES: [Self; 5] = [Self::ClearLoss, Self::LeanLoss, Self::CoinFlip, Self::LeanWin, Self::ClearWin];

    /// `ordinal`: 0 (a clear loss) to 4 (a clear win).
    pub fn ordinal(self) -> usize {
        match self {
            Self::ClearLoss => 0,
            Self::LeanLoss => 1,
            Self::CoinFlip => 2,
            Self::LeanWin => 3,
            Self::ClearWin => 4,
        }
    }

    /// `name`.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClearLoss => "CLEAR_LOSS",
            Self::LeanLoss => "LEAN_LOSS",
            Self::CoinFlip => "COIN_FLIP",
            Self::LeanWin => "LEAN_WIN",
            Self::ClearWin => "CLEAR_WIN",
        }
    }

    /// `score`: the band of win chance's middle.
    pub fn score(self) -> f64 {
        match self {
            Self::ClearLoss => 0.1,
            Self::LeanLoss => 0.3,
            Self::CoinFlip => 0.5,
            Self::LeanWin => 0.7,
            Self::ClearWin => 0.9,
        }
    }
}

/// `Rated`: a hand (and, in a matchup, the opponent's) answered on the five-point scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Rated {
    /// Your hand.
    pub hand: Hand,
    /// The opponent's, in a matchup.
    pub opponent: Option<Hand>,
    /// How the game was started.
    pub stratum: Stratum,
    /// The answer.
    pub answer: Answer,
    /// Who answered: 0 the person blind.
    pub judge: i32,
    /// A hand dealt as a plain shuffle rather than chosen.
    pub plain: bool,
    /// The older siding plan it was dealt under; -1 is the plan as it stands.
    pub plan: i32,
}

/// `Compared`: two of your hands against the same opponent hand and turn, and which the judge would rather open.
#[derive(Debug, Clone, PartialEq)]
pub struct Compared {
    /// The left hand.
    pub left: Hand,
    /// The right hand.
    pub right: Hand,
    /// The opponent's, in a matchup.
    pub opponent: Option<Hand>,
    /// How the game was started.
    pub stratum: Stratum,
    /// Whether the left hand is the one preferred.
    pub left_preferred: bool,
    /// Who answered: 0 the person blind.
    pub judge: i32,
    /// The older siding plan it was dealt under; -1 is the plan as it stands.
    pub plan: i32,
}

/// `Trial`: one answered trial.
#[derive(Debug, Clone, PartialEq)]
pub enum Trial {
    /// A hand rated on the five-point scale.
    Rated(Rated),
    /// Two hands compared.
    Compared(Compared),
}

impl Trial {
    /// `stratum`.
    pub fn stratum(&self) -> Stratum {
        match self {
            Self::Rated(t) => t.stratum,
            Self::Compared(t) => t.stratum,
        }
    }

    /// `opponent`.
    pub fn opponent(&self) -> Option<&Hand> {
        match self {
            Self::Rated(t) => t.opponent.as_ref(),
            Self::Compared(t) => t.opponent.as_ref(),
        }
    }

    /// `judge`.
    pub fn judge(&self) -> i32 {
        match self {
            Self::Rated(t) => t.judge,
            Self::Compared(t) => t.judge,
        }
    }

    /// `plan`.
    pub fn plan(&self) -> i32 {
        match self {
            Self::Rated(t) => t.plan,
            Self::Compared(t) => t.plan,
        }
    }
}
