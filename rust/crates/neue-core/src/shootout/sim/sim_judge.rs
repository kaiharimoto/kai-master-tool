//! `core/shootout/sim/SimJudge.kt`: a simulated person answering trials, noisier than the model assumes, tiring and
//! slipping now and then.

use super::synthetic_deck::SyntheticDeck;
use crate::kotlin::random::Random;
use crate::shootout::math::everywhere::ln;
use crate::shootout::model::hand::Hand;
use crate::shootout::model::hand_value::HandValue;
use crate::shootout::model::model_spec::ModelSpec;
use crate::shootout::model::trial::{Answer, Compared, Rated, Trial};
use crate::shootout::select::proposal::{Proposal, Rate, Reason};
use crate::shootout::{double, double_of};

/// A judge's settings; Kotlin's defaults are [`Judging::default`].
#[derive(Debug, Clone, PartialEq)]
pub struct Judging {
    /// Misreading the situation, once a trial.
    pub context_noise: f64,
    /// Misreading a hand.
    pub hand_noise: f64,
    /// Answers pressed at random.
    pub slips: f64,
    /// How the noise grows over [`Self::fatigue_over`] trials.
    pub fatigue: f64,
    /// How the cut-offs drift over them.
    pub lean: f64,
    /// See [`Self::fatigue`].
    pub fatigue_over: i32,
    /// A steady lean added to every reading.
    pub offset: f64,
    /// Cards it rates wrongly, by log-odds a copy.
    pub favour: Vec<(usize, f64)>,
    /// Its number in the model.
    pub judge: i32,
}

impl Default for Judging {
    fn default() -> Self {
        Self {
            context_noise: 0.45,
            hand_noise: 0.4,
            slips: 0.03,
            fatigue: 0.3,
            lean: 0.1,
            fatigue_over: 300,
            offset: 0.0,
            favour: Vec::new(),
            judge: 0,
        }
    }
}

/// `SimJudge`.
#[derive(Debug, Clone)]
pub struct SimJudge<'w> {
    world: &'w SyntheticDeck,
    value: HandValue<'w>,
    how: Judging,
    random: Random,
    last_read: f64,
}

/// How tired it is at a trial: the noise's growth, and the cut-offs' drift.
struct Tired {
    grow: f64,
    drift: f64,
}

impl<'w> SimJudge<'w> {
    /// `SimJudge(world, seed, …)`.
    #[must_use]
    pub fn new(world: &'w SyntheticDeck, seed: i64, how: Judging) -> Self {
        Self { world, value: HandValue::new(&world.spec), how, random: Random::new(seed), last_read: 0.0 }
    }

    /// `lastRead`: the reading behind the last answer, in log-odds.
    #[must_use]
    pub fn last_read(&self) -> f64 {
        self.last_read
    }

    fn tired(&self, index: usize) -> Tired {
        let over = double_of(index) / double(self.how.fatigue_over);
        let tired = if over > 1.5 { 1.5 } else { over };
        Tired { grow: 1.0 + self.how.fatigue * tired, drift: self.how.lean * tired }
    }

    /// `answer(proposal, index)`: shown as the `index`th trial of the session.
    pub fn answer(&mut self, p: &Proposal, index: usize) -> Trial {
        let c = match p {
            Proposal::Rate(r) => return Trial::Rated(self.rate(r, index)),
            Proposal::Compare(c) => c,
        };
        let Tired { grow, .. } = self.tired(index);
        // The situation's misreading is drawn, though two hands in one situation share it.
        let _ = self.logistic();
        let slipped = self.random.next_double() < self.how.slips;
        let mut read = |hand: &Hand| {
            let worth = self.worth(p, hand);
            worth + grow * self.how.hand_noise * self.logistic()
        };
        let (left, right) = (read(&c.left), read(&c.right));
        self.last_read = left - right;
        let left_preferred = if slipped { self.random.next_boolean() } else { left > right };
        Trial::Compared(Compared {
            left: c.left.clone(),
            right: c.right.clone(),
            opponent: c.opponent.clone(),
            stratum: c.stratum,
            left_preferred,
            judge: self.how.judge,
            plan: -1,
        })
    }

    /// [`Self::answer`] to a rating.
    pub fn rate(&mut self, r: &Rate, index: usize) -> Rated {
        let Tired { grow, drift } = self.tired(index);
        let context = grow * self.how.context_noise * self.logistic();
        let slipped = self.random.next_double() < self.how.slips;
        let s = self.world.spec.stratum_index(r.stratum).expect("a stratum of the world");
        let eta = self.value.of(&self.world.truth, s, &r.hand, r.opponent.as_ref())
            + self.how.offset
            + self.favoured(&r.hand);
        let read = eta + context + grow * self.how.hand_noise * self.logistic();
        self.last_read = read;
        let band = ModelSpec::nominal_cuts().iter().filter(|cut| read > **cut + drift).count();
        let answer = if slipped { usize::try_from(self.random.next_int_until(5)).expect("one of five") } else { band };
        Rated {
            hand: r.hand.clone(),
            opponent: r.opponent.clone(),
            stratum: r.stratum,
            answer: Answer::ENTRIES[answer],
            judge: self.how.judge,
            plain: r.reason == Reason::Plain,
            plan: -1,
        }
    }

    /// A comparison's hand by the truth, and by what the judge favours.
    fn worth(&self, p: &Proposal, hand: &Hand) -> f64 {
        let s = self.world.spec.stratum_index(p.stratum()).expect("a stratum of the world");
        self.value.of(&self.world.truth, s, hand, p.opponent()) + self.favoured(hand)
    }

    fn favoured(&self, hand: &Hand) -> f64 {
        let favour = |card: usize| self.how.favour.iter().find(|(c, _)| *c == card).map_or(0.0, |(_, by)| *by);
        hand.cards().iter().fold(0.0, |sum, c| sum + favour(*c) * double(hand.get(*c)))
    }

    /// A standard logistic draw.
    fn logistic(&mut self) -> f64 {
        let u = self.random.next_double().clamp(1e-12, 1.0 - 1e-12);
        ln(u / (1.0 - u))
    }
}
