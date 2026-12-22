//! `core/shootout/bench/ShootoutTrust.kt`: the trust panel for a matchup, how much of the data is Ai's, how it leans and
//! what its answers moved.

use super::deck_bench::{AI, PERSON, SEEN};
use super::shootout_run::ShootoutRun;
use crate::shootout::math::logistic::Normal;
use crate::shootout::model::ratings::Estimate;
use crate::shootout::model::trial::Stratum;
use crate::shootout::teach::hand_kinds::HandKind;
use crate::shootout::teach::trust::{self, TrustState};
use crate::shootout::{Thrown, at_least, double_of, max_of};

/// `FLAG_POINTS`: the fewest points a change must be to be flagged.
pub const FLAG_POINTS: f64 = 2.0;

/// `Moved`: a card's worth with Ai's answers and without them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// The card.
    pub card: i32,
    /// The stratum.
    pub stratum: Stratum,
    /// With them.
    pub with: Estimate,
    /// Without.
    pub without: Estimate,
}

impl Moved {
    /// `change`: in points.
    #[must_use]
    pub fn change(&self) -> f64 {
        self.with.value - self.without.value
    }

    /// `flagged`: past the card's own 80 % range without Ai.
    #[must_use]
    pub fn flagged(&self) -> bool {
        self.change().abs() >= max_of(FLAG_POINTS, Normal::Z80 * self.without.sd)
    }
}

/// `TrustReport`.
#[derive(Debug, Clone, PartialEq)]
pub struct TrustReport {
    /// The kinds, the audits and the rest the trials alone decide.
    pub state: TrustState,
    /// Ai's answers of all the model reads.
    pub ai_share: f64,
    /// Weighted by how much each counts.
    pub ai_weighted: f64,
    /// One answer of Ai's against one of the person's.
    pub ai_weight: f64,
    /// Its lean, in points.
    pub ai_lean: f64,
    /// Its noise, in log-odds.
    pub ai_noise: f64,
    /// The person's answer after seeing Ai's against a blind one.
    pub seen_weight: Option<f64>,
    /// Its lean.
    pub seen_lean: Option<f64>,
    /// What Ai's answers moved, the most first.
    pub moved: Vec<Moved>,
}

impl TrustReport {
    /// `flagged`.
    #[must_use]
    pub fn flagged(&self) -> Vec<&Moved> {
        self.moved.iter().filter(|m| m.flagged()).collect()
    }
}

/// `read(run)`.
pub fn read(run: &ShootoutRun<'_, '_>) -> Result<TrustReport, Thrown> {
    let bench = run.bench;
    let log = run.log();
    let kind_of = |t: &_| bench.kind_of_trial(t).map(HandKind::key);
    let state = trust::read(&log.trials, log.trusted(), bench.alone(), Some(&bench.print), &kind_of);
    let [person, ai, seen] = [PERSON, AI, SEEN].map(|judge| run.answers_of(judge));
    let (w_ai, w_seen) = (run.weight_of(AI), run.weight_of(SEEN));
    let weight = double_of(person) + double_of(ai) * w_ai + double_of(seen) * w_seen;
    let mut moved = Vec::new();
    if ai > 0 {
        let without = ShootoutRun::new(bench, log.clone(), None, 7, false)?;
        let with = run.reporter()?.ratings(run.fit(), run.model_trials())?;
        let before = without.reporter()?.ratings(without.fit(), without.model_trials())?;
        for r in with.cards.iter().filter(|r| r.draw_share > 0.0) {
            if let Some(o) = before.cards.iter().find(|o| o.card == r.card && o.stratum == r.stratum) {
                let card = bench.own[r.card];
                moved.push(Moved { card, stratum: r.stratum, with: r.estimate, without: o.estimate });
            }
        }
        moved.sort_by(|a, b| b.change().abs().total_cmp(&a.change().abs()));
    }
    Ok(TrustReport {
        state,
        ai_share: double_of(ai) / double_of((ai + seen + person).max(1)),
        ai_weighted: if ai == 0 { 0.0 } else { double_of(ai) * w_ai / at_least(weight, 1e-9) },
        ai_weight: w_ai,
        ai_lean: run.lean_of(AI),
        ai_noise: run.noise_of(AI),
        seen_weight: (seen > 0).then_some(w_seen),
        seen_lean: (seen > 0).then(|| run.lean_of(SEEN)),
        moved,
    })
}
