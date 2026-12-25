//! `core/shootout/model/Prior.kt`: the priors of a [`ModelSpec`] as one Gaussian over the whole parameter vector,
//! log p(θ) = −½ θᵀPθ + bᵀθ. Every prior is "this combination of parameters is near that number, give or take so
//! much", so the hierarchy (role → card → stratum) is one matrix, and its curvature is simply −P.
//!
//! Parity lane: `shootout-hands`.

use crate::shootout::math::matrix::Matrix;

use super::model_spec::ModelSpec;

/// `Prior`.
#[derive(Debug, Clone, PartialEq)]
pub struct Prior {
    n: usize,
    /// `precision`, P: how sharply the priors hold each combination.
    pub precision: Matrix,
    /// `shift`, b: where they hold it.
    pub shift: Vec<f64>,
    /// `start`: each parameter at its prior's middle, a sensible place to start the fit.
    pub start: Vec<f64>,
}

impl Prior {
    /// `Prior(spec)`.
    pub fn new(spec: &ModelSpec) -> Self {
        let l = spec.layout();
        let n = l.size;
        let mut prior = Self { n, precision: Matrix::zero(n), shift: vec![0.0; n], start: vec![0.0; n] };
        let p = &spec.priors;
        for r in 0..spec.role_count() {
            let mean = p.role_mean(r);
            prior.hold(l.role(r), mean, p.role_sd);
            prior.start[l.role(r)] = mean;
        }
        for c in 0..spec.cards {
            let role = spec.role_of(c);
            prior.hold_difference(l.card(c), l.role(role), p.card_sd);
            prior.start[l.card(c)] = prior.start[l.role(role)];
            for s in 0..l.deviations_per_card {
                prior.hold(l.deviation(c, s), 0.0, p.deviation_sd);
            }
            if l.drawn_per_card > 0 {
                let (drawn, drawn_role) = (l.drawn(c).expect("drawn"), l.drawn_role(role).expect("drawn"));
                // Held near its role's average as the draw, its own number: nothing learned of the five moves it.
                prior.hold_difference(drawn, drawn_role, p.card_sd);
                prior.start[drawn] = p.role_mean(role);
            }
        }
        if l.drawn_per_card > 0 {
            for r in 0..spec.role_count() {
                let mean = p.role_mean(r);
                let drawn_role = l.drawn_role(r).expect("drawn");
                prior.hold(drawn_role, mean, p.role_sd);
                prior.start[drawn_role] = mean;
            }
        }
        for i in 0..spec.pairs.len() {
            prior.hold(l.pair(i), 0.0, p.pair_sd);
        }
        if spec.opponent_cards > 0 {
            prior.hold(l.opponent_mean, 0.0, p.role_sd);
            for o in 0..usize::try_from(spec.opponent_cards).expect("above 0") {
                prior.hold_difference(l.opponent(o), l.opponent_mean, p.opponent_sd);
            }
        }
        for s in 0..spec.strata.len() {
            prior.hold(l.intercept(s), 0.0, p.intercept_sd);
        }
        // An older plan's offsets: its starting point near the plan as it stands; its changed cards read afresh.
        for (i, plan) in spec.plans.iter().enumerate() {
            prior.hold(l.plan_intercept(i), 0.0, p.plan_sd);
            for c in plan.changed() {
                prior.hold(l.plan_card(i, c).expect("a card the plan changed"), 0.0, p.card_sd);
            }
        }
        for j in 0..spec.judges {
            let judge = usize::try_from(j).expect("judges count from 0");
            if j > 0 {
                for k in 0..4 {
                    prior.hold(l.cut(judge, k).expect("not the reference"), 0.0, p.cut_sd);
                }
            }
            if j > 0 {
                for c in 0..spec.cards {
                    prior.hold(l.judge_card(judge, c).expect("not the reference"), 0.0, p.judge_card_sd);
                }
            }
            prior.hold(l.precision(judge), p.precision_mean(j), p.precision_log_sd);
            prior.hold(l.compare_precision(judge), p.compare_precision_mean(j), p.compare_precision_log_sd);
            prior.start[l.precision(judge)] = p.precision_mean(j);
            prior.start[l.compare_precision(judge)] = p.compare_precision_mean(j);
        }
        prior
    }

    /// `logDensity`: log p(θ), up to a constant.
    pub fn log_density(&self, theta: &[f64]) -> f64 {
        let mut s = 0.0;
        for i in 0..self.n {
            s += self.shift[i] * theta[i];
        }
        s - 0.5 * self.precision.quadratic(theta)
    }

    /// `addGradient`: adds the prior's gradient (b − Pθ) into `gradient`.
    pub fn add_gradient(&self, theta: &[f64], gradient: &mut [f64]) {
        let pt = self.precision.times(theta);
        for i in 0..self.n {
            gradient[i] += self.shift[i] - pt[i];
        }
    }

    /// `hold`: θᵢ ≈ mean ± sd.
    fn hold(&mut self, i: usize, mean: f64, sd: f64) {
        let w = 1.0 / (sd * sd);
        self.precision.add(i, i, w);
        self.shift[i] += w * mean;
    }

    /// `holdDifference`: θᵢ − θⱼ ≈ 0 ± sd.
    fn hold_difference(&mut self, i: usize, j: usize, sd: f64) {
        let w = 1.0 / (sd * sd);
        self.precision.add(i, i, w);
        self.precision.add(j, j, w);
        self.precision.add(i, j, -w);
        self.precision.add(j, i, -w);
    }
}
