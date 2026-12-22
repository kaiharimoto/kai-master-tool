//! `core/shootout/versus/VersusRun.kt`: a session of card against card, its hands from two decks about half each, both
//! read by one model over one numbering.

use super::versus_results::{self, VersusResults};
use crate::kotlin::random::Random;
use crate::shootout::Thrown;
use crate::shootout::bench::deck_bench::{Bench, Given, Swap};
use crate::shootout::bench::shootout_pin;
use crate::shootout::bench::shootout_run::fit;
use crate::shootout::model::fitter::Fit;
use crate::shootout::model::trial::{Answer, Stratum, Trial};
use crate::shootout::select::proposal::{Rate, Reason};
use crate::shootout::store::shootout_log::{ShootoutLog, StoredTrial};

/// `FOCUS`: hands dealt holding the card being compared; the rest are plain shuffles of its deck.
pub const FOCUS: f64 = 0.8;
/// `BALANCE`: how far the two cards, or the strata, may drift apart in hands.
pub const BALANCE: usize = 3;
/// `MAX_TRIES`: shuffles tried for a hand holding the card.
pub const MAX_TRIES: usize = 2000;
/// `SESSION_MS`.
pub const SESSION_MS: i64 = 600_000;

/// `VersusDeal`: a hand, dealt from the deck as built or from the one with the substitute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersusDeal {
    /// The hand.
    pub proposal: Rate,
    /// From the deck with the substitute.
    pub substituted: bool,
}

/// `VersusRun`.
pub struct VersusRun<'b, 'c> {
    /// The bench, which has a swap.
    pub bench: &'b Bench<'c>,
    /// `pinned`: the pin carried onto what the model can deal.
    pub pinned: Option<Stratum>,
    /// `strata`: those this session deals in, a pin as it was asked.
    pub strata: Vec<Stratum>,
    swap: &'b Swap,
    focus: f64,
    log: ShootoutLog,
    model: Vec<Trial>,
    fit: Fit,
    random: Random,
}

impl<'b, 'c> VersusRun<'b, 'c> {
    /// `VersusRun(bench, log, pinned, seed, focus)`. Kotlin's default seed is 7, its focus [`FOCUS`].
    pub fn new(
        bench: &'b Bench<'c>,
        log: ShootoutLog,
        pinned: Option<Stratum>,
        seed: i64,
        focus: f64,
    ) -> Result<Self, Thrown> {
        let swap =
            bench.swap.as_ref().ok_or_else(|| Thrown::argument("card against card needs a bench with a swap"))?;
        // Kotlin's initialiser of `strata` reads the constructor's `pinned`, not the property carried beside it: a pin
        // the decks cannot deal stays what the session deals in, and fails at its first hand.
        let strata = pinned.map_or_else(|| bench.spec.strata.clone(), |s| vec![s]);
        let (pinned, _) = shootout_pin::carry(pinned, &bench.spec.strata, &[]);
        let model: Vec<Trial> = log.trials.iter().filter_map(|t| bench.trial(t)).collect();
        let fit = fit(&bench.spec, &model, None)?;
        Ok(Self { bench, pinned, strata, swap, focus, log, model, fit, random: Random::new(seed) })
    }

    /// `log`.
    #[must_use]
    pub fn log(&self) -> &ShootoutLog {
        &self.log
    }

    /// `fit`.
    #[must_use]
    pub fn fit(&self) -> &Fit {
        &self.fit
    }

    /// `fitted`: how many answers the model reads.
    #[must_use]
    pub fn fitted(&self) -> usize {
        self.model.len()
    }

    /// `held()`: hands answered that held the card, and the substitute, in the strata dealt now.
    #[must_use]
    pub fn held(&self) -> (usize, usize) {
        versus_results::held(&self.model, &self.strata, self.swap)
    }

    /// `next()`: a stratum, a deck, then a shuffle of it, most of the time one that holds that deck's card.
    pub fn next_deal(&mut self) -> Result<VersusDeal, Thrown> {
        let stratum = self.lagging_stratum();
        let (cards, substitutes) = self.held();
        let the_other = if substitutes + BALANCE < cards {
            true
        } else if cards + BALANCE < substitutes {
            false
        } else {
            self.random.next_boolean()
        };
        let (decks, mine) =
            if the_other { (&self.swap.decks, self.swap.substitute) } else { (&self.bench.decks, self.swap.card) };
        let focused = self.random.next_double() < self.focus;
        let (mut hand, mut opponent) = decks.deal(stratum, &mut self.random)?;
        if focused {
            for _ in 0..MAX_TRIES {
                if hand.has(mine) {
                    break;
                }
                (hand, opponent) = decks.deal(stratum, &mut self.random)?;
            }
        }
        let reason = if focused { Reason::Chosen } else { Reason::Plain };
        Ok(VersusDeal { proposal: Rate { hand, opponent, stratum, reason }, substituted: the_other })
    }

    fn lagging_stratum(&mut self) -> Stratum {
        if let [only] = self.strata[..] {
            return only;
        }
        let count = |s: &Stratum| self.model.iter().filter(|t| t.stratum() == *s).count();
        let counts: Vec<usize> = self.strata.iter().map(count).collect();
        let least = counts.iter().copied().min().unwrap_or(0);
        let most = counts.iter().copied().max().unwrap_or(0);
        let mut among = self.strata.clone();
        if most - least > BALANCE {
            among = self.strata.iter().zip(&counts).filter(|(_, n)| **n == least).map(|(s, _)| *s).collect();
        }
        let at = self.random.next_int_until(i32::try_from(among.len()).expect("a few strata"));
        among[usize::try_from(at).expect("from 0")]
    }

    /// `answer(deal, answer, …)`: kept and fitted; the kept trial.
    pub fn answer(&mut self, deal: &VersusDeal, answer: Answer, given: &Given<'_>) -> Result<StoredTrial, Thrown> {
        let trial = self.bench.rated(&deal.proposal, answer, given, None);
        self.record(trial.clone())?;
        Ok(trial)
    }

    /// `record(trial)`.
    pub fn record(&mut self, trial: StoredTrial) -> Result<(), Thrown> {
        let read = self.bench.trial(&trial);
        self.log.trials.push(trial);
        if let Some(read) = read {
            self.model.push(read);
            self.fit = fit(&self.bench.spec, &self.model, Some(&self.fit.theta))?;
        }
        Ok(())
    }

    /// `rewrite(change)`: its trials changed, the fit read again from the start.
    pub fn rewrite(&mut self, change: impl FnOnce(ShootoutLog) -> ShootoutLog) -> Result<(), Thrown> {
        self.log = change(self.log.clone());
        self.model = self.log.trials.iter().filter_map(|t| self.bench.trial(t)).collect();
        self.fit = fit(&self.bench.spec, &self.model, None)?;
        Ok(())
    }

    /// `results(pool)`: Kotlin's default pool is [`versus_results::POOL`].
    pub fn results(&self, pool: usize) -> Result<VersusResults, Thrown> {
        versus_results::read(self.bench, &self.fit, &self.model, &self.strata, pool)
    }

    /// `progress()`: read over fewer hands than the results.
    pub fn progress(&self) -> Result<VersusResults, Thrown> {
        self.results(versus_results::QUICK_POOL)
    }
}
