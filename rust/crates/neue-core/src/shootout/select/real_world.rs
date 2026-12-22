//! `core/shootout/select/RealWorld.kt`: the model's rate checked against the plain shuffled hands, on the answers' own
//! scale.

use crate::shootout::model::fitter::Fit;
use crate::shootout::model::hand::Hand;
use crate::shootout::model::hand_value::HandValue;
use crate::shootout::model::likelihood::Likelihood;
use crate::shootout::model::model_spec::ModelSpec;
use crate::shootout::model::reporter::Reporter;
use crate::shootout::model::trial::{Answer, Stratum, Trial};
use crate::shootout::{Thrown, double_of};

/// `Check`: one stratum's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Check {
    /// The stratum.
    pub stratum: Stratum,
    /// The model's expected answer over real hands, in points.
    pub model_score: f64,
    /// The plain hands' answers less the model's.
    pub residual: f64,
    /// Its standard deviation, NaN under two hands.
    pub residual_sd: f64,
    /// Plain hands read.
    pub plain_trials: usize,
}

impl Check {
    /// `corrected`.
    #[must_use]
    pub fn corrected(&self) -> f64 {
        self.model_score + self.residual
    }
}

/// `check(spec, fit, reporter, trials)`: every stratum's, only the reference judge's plain ratings correcting it.
pub fn check(spec: &ModelSpec, fit: &Fit, reporter: &Reporter<'_>, trials: &[Trial]) -> Result<Vec<Check>, Thrown> {
    let value = HandValue::new(spec);
    let l = spec.layout();
    let cuts = l.cuts(&fit.theta, 0);
    let precision = fit.theta[l.precision(0)];
    let expected = |s: usize, hand: &Hand, opponent: Option<&Hand>| {
        let p = Likelihood::answer_chances(value.of(&fit.theta, s, hand, opponent), &cuts, precision);
        let sum = p
            .iter()
            .zip(Answer::ENTRIES)
            .fold(0.0, |sum, (p, answer)| sum + ((1.0 - spec.lapse) * p + spec.lapse / 5.0) * answer.score());
        100.0 * sum
    };
    let mut out = Vec::new();
    for (s, stratum) in spec.strata.iter().enumerate() {
        let (_, pool) = reporter
            .pools()
            .iter()
            .find(|(of, _)| of == stratum)
            .ok_or_else(|| Thrown::no_such_element(format!("Key {} is missing in the map.", stratum.name())))?;
        let model = pool
            .hands
            .iter()
            .zip(&pool.opponents)
            .fold(0.0, |sum, (hand, opponent)| sum + expected(s, hand, opponent.as_ref()));
        let residuals: Vec<f64> = trials
            .iter()
            .filter_map(|t| match t {
                Trial::Rated(r) if r.plain && r.stratum == *stratum && r.judge == 0 => {
                    Some(100.0 * r.answer.score() - expected(s, &r.hand, r.opponent.as_ref()))
                }
                _ => None,
            })
            .collect();
        let n = double_of(residuals.len());
        let mean = if residuals.is_empty() { 0.0 } else { residuals.iter().fold(0.0, |s, r| s + r) / n };
        let residual_sd = if residuals.len() < 2 {
            f64::NAN
        } else {
            (residuals.iter().fold(0.0, |s, r| s + (r - mean) * (r - mean)) / (n - 1.0) / n).sqrt()
        };
        out.push(Check {
            stratum: *stratum,
            model_score: model / double_of(pool.size()),
            residual: mean,
            residual_sd,
            plain_trials: residuals.len(),
        });
    }
    Ok(out)
}
