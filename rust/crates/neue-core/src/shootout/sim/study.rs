//! `core/shootout/sim/Study.kt`: a simulated session, a picker and a judge and the fit after every answer, its error
//! against the truth read at checkpoints.

use super::sim_judge::SimJudge;
use super::synthetic_deck::{PAIR_EFFECTS, SyntheticDeck};
use crate::shootout::bench::shootout_run::fit;
use crate::shootout::math::everywhere::exp;
use crate::shootout::math::logistic::Normal;
use crate::shootout::model::fitter::Fit;
use crate::shootout::model::ratings::{Contrast, Target};
use crate::shootout::model::reporter::Reporter;
use crate::shootout::model::trial::{Stratum, Trial};
use crate::shootout::select::picker::Picker;
use crate::shootout::select::proposal::{PickerSettings, Proposal};
use crate::shootout::select::real_world;
use crate::shootout::{Thrown, double_of};

/// `Checkpoint`: how far the reported numbers were from the truth after some answers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Checkpoint {
    /// The answers.
    pub trials: usize,
    /// The cards' root mean square error, in points, weighted by how often each is drawn.
    pub card_error: f64,
    /// The share of cards whose 80 % range held the truth.
    pub covered80: f64,
    /// Whose 95 % range did.
    pub covered95: f64,
    /// The judge's fitted noise.
    pub noise: f64,
}

/// `Run`: a finished session.
pub struct Run<'w> {
    /// Its checkpoints.
    pub checkpoints: Vec<Checkpoint>,
    /// Its trials.
    pub trials: Vec<Trial>,
    /// Its last fit.
    pub fit: Fit,
    /// Every reported number.
    pub estimated: Vec<Contrast>,
    /// Against the truth.
    pub truth: Vec<Contrast>,
    /// The reporter.
    pub reporter: Reporter<'w>,
    /// What was shown.
    pub proposals: Vec<Proposal>,
    world: &'w SyntheticDeck,
}

/// `WinRateCall`: a stratum's win rate against the truth, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WinRateCall {
    /// Over real hands.
    pub truth: f64,
    /// The model's.
    pub model: f64,
    /// Its standard deviation.
    pub sd: f64,
    /// The answers' plain average.
    pub naive: f64,
    /// The plain hands' correction.
    pub residual: f64,
}

impl Run<'_> {
    /// `trialsTo(target)`: the first checkpoint at which the card error reached it.
    #[must_use]
    pub fn trials_to(&self, target: f64) -> Option<usize> {
        self.checkpoints.iter().find(|c| c.card_error <= target).map(|c| c.trials)
    }

    /// `pairCalls(realPairs)`: for each pair, whether it is real and whether it was shown.
    #[must_use]
    pub fn pair_calls(&self) -> Vec<(bool, bool)> {
        self.estimated
            .iter()
            .filter_map(|e| match e.target {
                Target::Pair { pair, .. } => {
                    Some((pair < PAIR_EFFECTS.len(), e.value.abs() > Normal::Z95 * e.sd(&self.fit)))
                }
                _ => None,
            })
            .collect()
    }

    /// `winRates()`.
    pub fn win_rates(&self) -> Result<Vec<WinRateCall>, Thrown> {
        let checks = real_world::check(&self.world.spec, &self.fit, &self.reporter, &self.trials)?;
        let mut out = Vec::new();
        for (e, t) in self.estimated.iter().zip(&self.truth) {
            let Target::WinRate { stratum } = e.target else { continue };
            let shown: Vec<f64> = self
                .trials
                .iter()
                .filter_map(|t| match t {
                    Trial::Rated(r) if r.stratum == stratum && r.judge == 0 => Some(r.answer.score()),
                    _ => None,
                })
                .collect();
            let residual = checks.iter().find(|c| c.stratum == stratum).map_or(f64::NAN, |c| c.residual);
            out.push(WinRateCall {
                truth: t.value,
                model: e.value,
                sd: e.sd(&self.fit),
                naive: 100.0 * (shown.iter().fold(0.0, |sum, s| sum + s) / double_of(shown.len())),
                residual,
            });
        }
        Ok(out)
    }
}

/// `PLAIN`: every trial a random opening hand.
#[must_use]
pub fn plain() -> PickerSettings {
    PickerSettings {
        plain_share: 1.0,
        repeat_share: 0.0,
        compare_share: 0.0,
        compare_candidates: 0,
        ..PickerSettings::default()
    }
}

/// `run(world, settings, trials, seed, checkEvery, judge, poolSize)`: Kotlin's judge by default is seeded `seed * 101 + 3`.
pub fn run<'w>(
    world: &'w SyntheticDeck,
    settings: PickerSettings,
    trials: usize,
    seed: i64,
    check_every: usize,
    judge: &mut SimJudge<'w>,
    pool_size: usize,
) -> Result<Run<'w>, Thrown> {
    let spec = &world.spec;
    let reporter = Reporter::new(spec, world.decks.clone(), pool_size, seed.wrapping_mul(7).wrapping_add(1))?;
    let mut picker = Picker::new(spec, &world.decks, settings, seed.wrapping_mul(17).wrapping_add(5))?;
    let truth = reporter.contrasts(&world.truth)?;
    let mut shares: Vec<(Stratum, Vec<f64>)> = Vec::new();
    for stratum in &spec.strata {
        shares.push((*stratum, reporter.draw_share(*stratum)?));
    }
    let mut log: Vec<Trial> = Vec::new();
    let mut proposals = Vec::new();
    let mut checkpoints = Vec::new();
    let mut last = fit(spec, &log, None)?;
    for t in 0..trials {
        let proposal = picker.next(&log, &last)?;
        log.push(judge.answer(&proposal, t));
        proposals.push(proposal);
        last = fit(spec, &log, Some(&last.theta))?;
        if (t + 1) % check_every == 0 || t + 1 == trials {
            checkpoints.push(checkpoint(world, t + 1, &last, &reporter.contrasts(&last.theta)?, &truth, &shares));
        }
    }
    let estimated = reporter.contrasts(&last.theta)?;
    Ok(Run { checkpoints, trials: log, fit: last, estimated, truth, reporter, proposals, world })
}

fn checkpoint(
    world: &SyntheticDeck,
    trials: usize,
    fit: &Fit,
    estimated: &[Contrast],
    truth: &[Contrast],
    shares: &[(Stratum, Vec<f64>)],
) -> Checkpoint {
    let (mut squares, mut weight) = (0.0, 0.0);
    let (mut in80, mut in95, mut cards) = (0, 0, 0);
    for (e, t) in estimated.iter().zip(truth) {
        let Target::Card { card, stratum } = e.target else { continue };
        let share = shares.iter().find(|(s, _)| *s == stratum).map_or(0.0, |(_, by)| by[card]);
        if share <= 0.0 {
            continue;
        }
        let error = e.value - t.value;
        squares += share * error * error;
        weight += share;
        let sd = e.sd(fit);
        in80 += usize::from(error.abs() <= Normal::Z80 * sd);
        in95 += usize::from(error.abs() <= Normal::Z95 * sd);
        cards += 1;
    }
    Checkpoint {
        trials,
        card_error: (squares / weight).sqrt(),
        covered80: double_of(in80) / double_of(cards),
        covered95: double_of(in95) / double_of(cards),
        noise: exp(-fit.theta[world.spec.layout().precision(0)]),
    }
}
