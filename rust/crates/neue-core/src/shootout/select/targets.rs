//! `core/shootout/select/Targets.kt`: what the picker is trying to learn at one moment, every reported number weighted
//! by how often it is met.

use super::proposal::PickerSettings;
use crate::shootout::Thrown;
use crate::shootout::model::fitter::Fit;
use crate::shootout::model::hand_value::Sparse;
use crate::shootout::model::ratings::Target;
use crate::shootout::model::reporter::Reporter;
use crate::shootout::model::trial::Stratum;

/// `Targets`: each number's weight, and Σg for it, worked out once.
pub(super) struct Targets<'f> {
    fit: &'f Fit,
    weighed: Vec<(f64, Vec<f64>)>,
}

impl<'f> Targets<'f> {
    pub(super) fn new(
        fit: &'f Fit,
        reporter: &Reporter<'_>,
        settings: &PickerSettings,
        allowed: &[Stratum],
    ) -> Result<Self, Thrown> {
        let mut weighed = Vec::new();
        for stratum in allowed {
            let shares = reporter.draw_share(*stratum)?;
            let drawn = reporter.drawn_share(*stratum)?;
            for contrast in reporter.contrasts_in(&fit.theta, *stratum)? {
                let weight = match contrast.target {
                    Target::Card { card, .. } => shares[card],
                    Target::Drawn { card, .. } => settings.drawn_weight * drawn[card],
                    Target::Pair { pair, stratum } => settings.pair_weight * reporter.both_share(stratum, pair)?,
                    Target::WinRate { .. } => settings.win_rate_weight,
                    // The next copy is read, never chased.
                    Target::Next { .. } | Target::Variant { .. } => 0.0,
                };
                if weight > 0.0 {
                    weighed.push((weight, fit.covariance.times(&contrast.gradient)));
                }
            }
        }
        Ok(Self { fit, weighed })
    }

    /// `score(x, information)`: the weighted reduction in the numbers' variances one trial would bring.
    pub(super) fn score(&self, x: &Sparse, information: f64) -> Option<f64> {
        if information <= 0.0 {
            return None;
        }
        let v = self.fit.covariance.sparse_quadratic(&x.index, &x.value);
        let sum = self.weighed.iter().fold(0.0, |sum, (w, u)| {
            let dot = x.index.iter().zip(&x.value).fold(0.0, |dot, (i, value)| dot + u[*i] * value);
            sum + w * dot * dot
        });
        Some(information * sum / (1.0 + information * v))
    }
}
