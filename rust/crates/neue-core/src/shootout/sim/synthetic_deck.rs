//! `core/shootout/sim/SyntheticDeck.kt`: forty cards, twenty-four of them different, in four roles, whose true worth is
//! drawn from a seed.

use crate::shootout::math::everywhere::{cos, ln};
use std::f64::consts::PI;

use crate::kotlin::random::Random;
use crate::shootout::math::logistic::Logistic;
use crate::shootout::model::decks::{Decks, Pool};
use crate::shootout::model::hand::DeckList;
use crate::shootout::model::hand_value::HandValue;
use crate::shootout::model::model_spec::{CardPair, ModelSpec, Priors, SpecParts};
use crate::shootout::model::trial::Stratum;
use crate::shootout::{Thrown, at_least, double_of};

/// `COPIES`: six three-ofs, four two-ofs, fourteen one-ofs.
pub const COPIES: [i32; 24] = [3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
/// `ROLES`: 0 starter, 1 extender, 2 hand trap, 3 brick.
pub const ROLES: [usize; 24] = [0, 0, 0, 2, 2, 1, 0, 2, 1, 3, 0, 0, 2, 2, 2, 1, 1, 1, 1, 1, 3, 3, 3, 3];
/// `ROLE_MEANS`: which the model must find for itself.
pub const ROLE_MEANS: [f64; 4] = [0.9, 0.3, 0.4, -0.5];
/// `OPPONENT_COPIES`: ten three-ofs, three two-ofs, four one-ofs.
pub const OPPONENT_COPIES: [i32; 17] = [3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2, 2, 1, 1, 1, 1];
/// `PAIRS`: twelve named, the first three real.
pub const PAIRS: [(i32, i32); 12] =
    [(0, 5), (1, 8), (0, 1), (2, 5), (3, 4), (0, 3), (1, 2), (2, 9), (4, 6), (5, 7), (1, 3), (6, 8)];
/// `PAIR_EFFECTS`: two combos and a redundancy.
pub const PAIR_EFFECTS: [f64; 3] = [0.9, 0.7, -0.6];

/// `SyntheticDeck`.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticDeck {
    /// The model.
    pub spec: ModelSpec,
    /// The two decks.
    pub decks: Decks,
    /// The true parameters, in the model's own layout.
    pub truth: Vec<f64>,
}

/// `matchup`'s settings; Kotlin's defaults are [`Matchup::default`].
#[derive(Debug, Clone, PartialEq)]
pub struct Matchup {
    /// The priors the truth is drawn from.
    pub priors: Priors,
    /// The strata.
    pub strata: Vec<Stratum>,
    /// How often the average real hand wins.
    pub win_rate: f64,
    /// The model's lapse.
    pub lapse: f64,
    /// How many judges the model fits.
    pub judges: i32,
}

impl Default for Matchup {
    fn default() -> Self {
        Self {
            priors: Priors::default(),
            strata: vec![Stratum::G1First, Stratum::G1Second],
            win_rate: 0.55,
            lapse: 0.0,
            judges: 1,
        }
    }
}

impl SyntheticDeck {
    /// `matchup(seed, …)`.
    pub fn matchup(seed: i64, how: Matchup) -> Result<Self, Thrown> {
        let Matchup { priors, strata, win_rate, lapse, judges } = how;
        let pairs = PAIRS.iter().map(|(a, b)| CardPair::new(*a, *b)).collect::<Result<Vec<_>, _>>()?;
        let spec = ModelSpec::new(SpecParts {
            roles: Some(ROLES.iter().map(|r| i32::try_from(*r).expect("four roles")).collect()),
            opponent_cards: 17,
            pairs,
            judges,
            priors: priors.clone(),
            lapse,
            ..SpecParts::of(24, strata.clone())
        })?;
        let decks = Decks::matchup(&DeckList::new(&COPIES), &DeckList::new(&OPPONENT_COPIES), None, None);
        let mut random = Random::new(seed);
        let l = spec.layout();
        let mut t = vec![0.0; l.size];
        for (r, mean) in ROLE_MEANS.iter().enumerate() {
            t[l.role(r)] = *mean;
        }
        for c in 0..COPIES.len() {
            t[l.card(c)] = ROLE_MEANS[ROLES[c]] + priors.card_sd * gaussian(&mut random);
            for s in 0..l.deviations_per_card {
                t[l.deviation(c, s)] = priors.deviation_sd * gaussian(&mut random);
            }
        }
        for (i, effect) in PAIR_EFFECTS.iter().enumerate() {
            t[l.pair(i)] = *effect;
        }
        t[l.opponent_mean] = 0.25;
        for o in 0..OPPONENT_COPIES.len() {
            t[l.opponent(o)] = 0.25 + 0.4 * gaussian(&mut random);
        }
        // A card drawn for the turn is worth what it is in the five.
        for (r, mean) in ROLE_MEANS.iter().enumerate() {
            if let Some(at) = l.drawn_role(r) {
                t[at] = *mean;
            }
        }
        for c in 0..COPIES.len() {
            if let Some(at) = l.drawn(c) {
                t[at] = t[l.card(c)];
            }
        }
        for j in 0..usize::try_from(judges).expect("one or more") {
            t[l.precision(j)] = ln(1.0 / 0.6);
            t[l.compare_precision(j)] = ln(1.0 / (0.6 * 2.0_f64.sqrt()));
        }
        // Each stratum's starting point puts its average real hand at the chosen win rate.
        for (s, stratum) in strata.iter().enumerate() {
            let place = i64::try_from(s).expect("a few strata");
            let pool = Pool::deal(&decks, *stratum, 2000, seed.wrapping_mul(13).wrapping_add(place))?;
            let value = HandValue::new(&spec);
            let sum = pool
                .hands
                .iter()
                .zip(&pool.opponents)
                .fold(0.0, |sum, (hand, opponent)| sum + value.of(&t, s, hand, opponent.as_ref()));
            t[l.intercept(s)] = Logistic::logit(win_rate) - sum / double_of(pool.size());
        }
        Ok(Self { spec, decks, truth: t })
    }
}

/// `gaussian(random)`: a standard normal draw, Box and Muller's.
fn gaussian(random: &mut Random) -> f64 {
    let u = at_least(random.next_double(), 1e-300);
    let v = random.next_double();
    (-2.0 * ln(u)).sqrt() * cos(2.0 * PI * v)
}
