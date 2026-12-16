//! `core/shootout/model/Posterior.kt`: the log posterior of a [`ModelSpec`]'s parameters given the trials, the priors
//! plus every answer's log likelihood (Phase S §2). Its gradient and curvature are what Newton's method climbs and the
//! Laplace ranges read. Each trial's features are worked out once; they do not depend on the parameters.
//!
//! Parity lane: `shootout-fit`.

use crate::shootout::Thrown;
use crate::shootout::math::matrix::Matrix;

use super::hand_value::{HandValue, Sparse};
use super::likelihood::Likelihood;
use super::model_spec::ModelSpec;
use super::prior::Prior;
use super::trial::Trial;

/// `HERMITE_NODES`: five-point Gauss–Hermite quadrature for a standard normal, E f(Z) ≈ Σ wᵢ f(zᵢ).
const HERMITE_NODES: [f64; 5] =
    [-2.856_970_013_872_805_6, -1.355_626_179_974_265_7, 0.0, 1.355_626_179_974_265_7, 2.856_970_013_872_805_6];
/// `HERMITE_WEIGHTS`.
const HERMITE_WEIGHTS: [f64; 5] = [
    0.011_257_411_327_720_691,
    0.222_075_922_005_612_6,
    0.533_333_333_333_333_3,
    0.222_075_922_005_612_6,
    0.011_257_411_327_720_691,
];

/// `Local`: a local variable, the parameters it is and how much of each.
#[derive(Debug, Clone, PartialEq)]
struct Local {
    index: Vec<usize>,
    coef: Vec<f64>,
}

impl Local {
    /// `one`: a local variable that is one parameter.
    fn one(i: usize) -> Self {
        Self { index: vec![i], coef: vec![1.0] }
    }

    /// `none`: a local variable a trial does not have.
    fn none() -> Self {
        Self { index: Vec::new(), coef: Vec::new() }
    }
}

/// What a prepared trial reads.
#[derive(Debug, Clone)]
enum Kind {
    /// A five-point answer `k` by judge `judge`.
    Rated { k: usize, judge: usize },
    /// A comparison.
    Compared { left_preferred: bool },
}

/// `Prepared`: one trial, ready: its local variables, its features (the value, or the two values' difference), and
/// which precision it is read with.
#[derive(Debug, Clone)]
struct Prepared {
    locals: Vec<Local>,
    x: Sparse,
    precision_index: usize,
    kind: Kind,
}

/// `Eval`: one evaluation, the log posterior, its gradient and its negative curvature (−Hessian).
#[derive(Debug, Clone, PartialEq)]
pub struct Eval {
    /// The log posterior.
    pub log_density: f64,
    /// Its gradient.
    pub gradient: Vec<f64>,
    /// Its negative curvature.
    pub neg_hessian: Matrix,
}

/// `Posterior`.
#[derive(Debug, Clone)]
pub struct Posterior<'a> {
    spec: &'a ModelSpec,
    prior: Prior,
    prepared: Vec<Prepared>,
}

impl<'a> Posterior<'a> {
    /// `Posterior(spec, trials)`: Kotlin requires each trial to be of a stratum and a judge the model holds.
    pub fn new(spec: &'a ModelSpec, trials: &[Trial]) -> Result<Self, Thrown> {
        let prior = Prior::new(spec);
        let value = HandValue::new(spec);
        let prepared = trials.iter().map(|t| prepare(spec, &value, t)).collect::<Result<_, _>>()?;
        Ok(Self { spec, prior, prepared })
    }

    /// `start`: the prior's own starting point, for a fit with nothing better.
    pub fn start(&self) -> Vec<f64> {
        self.prior.start.clone()
    }

    /// `logDensity`: log p(θ | trials), up to a constant; −∞ where the cut-offs are out of order.
    pub fn log_density(&self, theta: &[f64]) -> f64 {
        if !self.cuts_in_order(theta) {
            return f64::NEG_INFINITY;
        }
        let mut lp = self.prior.log_density(theta);
        let mut d = [0.0; 4];
        let mut h = [0.0; 16];
        for t in &self.prepared {
            lp += self.log_likelihood(t, theta, &mut d, &mut h);
            if lp == f64::NEG_INFINITY {
                return lp;
            }
        }
        lp
    }

    /// `evaluate`: the log posterior with its gradient and negative curvature at `theta`.
    pub fn evaluate(&self, theta: &[f64]) -> Eval {
        let n = self.spec.layout().size;
        let mut gradient = vec![0.0; n];
        let mut neg = self.prior.precision.clone();
        self.prior.add_gradient(theta, &mut gradient);
        let mut lp = if self.cuts_in_order(theta) { self.prior.log_density(theta) } else { f64::NEG_INFINITY };
        let mut d = [0.0; 4];
        let mut h = [0.0; 16];
        for t in &self.prepared {
            lp += self.log_likelihood(t, theta, &mut d, &mut h);
            let vars = &t.locals;
            let m = vars.len();
            for v in 0..m {
                let dv = d[v];
                let Local { index: iv, coef: cv } = &vars[v];
                for a in 0..iv.len() {
                    gradient[iv[a]] += dv * cv[a];
                }
                for w in 0..m {
                    let hvw = h[v * m + w];
                    if hvw == 0.0 {
                        continue;
                    }
                    let Local { index: iw, coef: cw } = &vars[w];
                    for a in 0..iv.len() {
                        let row = iv[a];
                        let ca = hvw * cv[a];
                        for b in 0..iw.len() {
                            neg.add(row, iw[b], -ca * cw[b]);
                        }
                    }
                }
            }
        }
        Eval { log_density: lp, gradient, neg_hessian: neg }
    }

    /// `cutsInOrder`: every judge's cut-offs must rise.
    fn cuts_in_order(&self, theta: &[f64]) -> bool {
        for j in 1..usize::try_from(self.spec.judges).expect("one or more") {
            for k in 1..4 {
                if self.cut(theta, j, k) <= self.cut(theta, j, k - 1) {
                    return false;
                }
            }
        }
        true
    }

    fn cut(&self, theta: &[f64], judge: usize, k: usize) -> f64 {
        ModelSpec::nominal_cuts()[k] + self.spec.layout().cut(judge, k).map_or(0.0, |i| theta[i])
    }

    /// `Prepared.at`: a trial's log likelihood with the value and the precision given explicitly.
    fn at(&self, t: &Prepared, theta: &[f64], eta: f64, log_precision: f64, d: &mut [f64], h: &mut [f64]) -> f64 {
        match t.kind {
            Kind::Rated { k, judge } => {
                let lower = if k > 0 { self.cut(theta, judge, k - 1) } else { f64::NEG_INFINITY };
                let upper = if k < 4 { self.cut(theta, judge, k) } else { f64::INFINITY };
                let ll = Likelihood::ordinal(eta, lower, upper, log_precision, d, h);
                Likelihood::with_lapse(ll, 0.2, self.spec.lapse, d, h, 4)
            }
            Kind::Compared { left_preferred } => {
                let ll = Likelihood::compared(eta, left_preferred, log_precision, d, h);
                Likelihood::with_lapse(ll, 0.5, self.spec.lapse, d, h, 2)
            }
        }
    }

    /// `Prepared.logLikelihood`.
    fn log_likelihood(&self, t: &Prepared, theta: &[f64], d: &mut [f64], h: &mut [f64]) -> f64 {
        self.at(t, theta, t.x.dot(theta), theta[t.precision_index], d, h)
    }

    /// `expectedLogLikelihood`: the answers read with precision index `precision_index`, as a function of the log
    /// precision, their log likelihood averaged over what the fit still does not know about each value: the value
    /// ~ N(its fitted value, xᵀ Σ x), by five-point Gauss–Hermite quadrature. The means and spreads are read from
    /// `theta` now; the cut-offs as each answer is read.
    pub fn expected_log_likelihood<'p>(
        &'p self,
        theta: &'p [f64],
        covariance: &Matrix,
        precision_index: usize,
    ) -> impl Fn(f64) -> f64 + 'p {
        let mine: Vec<&Prepared> = self.prepared.iter().filter(|t| t.precision_index == precision_index).collect();
        let means: Vec<f64> = mine.iter().map(|t| t.x.dot(theta)).collect();
        let sds: Vec<f64> = mine
            .iter()
            .map(|t| crate::shootout::at_least(covariance.sparse_quadratic(&t.x.index, &t.x.value), 0.0).sqrt())
            .collect();
        move |log_precision| {
            let mut d = [0.0; 4];
            let mut h = [0.0; 16];
            let mut sum = 0.0;
            for i in 0..mine.len() {
                for q in 0..HERMITE_NODES.len() {
                    let eta = means[i] + sds[i] * HERMITE_NODES[q];
                    sum += HERMITE_WEIGHTS[q] * self.at(mine[i], theta, eta, log_precision, &mut d, &mut h);
                }
            }
            sum
        }
    }

    /// `count`: how many trials are read with precision index `precision_index`.
    pub fn count(&self, precision_index: usize) -> usize {
        self.prepared.iter().filter(|t| t.precision_index == precision_index).count()
    }
}

/// `prepare`.
fn prepare(spec: &ModelSpec, value: &HandValue<'_>, trial: &Trial) -> Result<Prepared, Thrown> {
    let layout = spec.layout();
    let Some(s) = spec.stratum_index(trial.stratum()) else {
        return Err(Thrown::argument(format!("trial in {}, which this model does not hold", trial.stratum().name())));
    };
    let j = trial.judge();
    let Some(judge) = usize::try_from(j).ok().filter(|_| j < spec.judges) else {
        return Err(Thrown::argument(format!("judge {j} is not one of this model's")));
    };
    let cut_local = |k: usize| layout.cut(judge, k).map_or_else(Local::none, Local::one);
    Ok(match trial {
        Trial::Rated(t) => {
            let x = value.features(s, &t.hand, t.opponent.as_ref(), j, t.plan);
            let k = t.answer.ordinal();
            let locals = vec![
                Local { index: x.index.clone(), coef: x.value.clone() },
                if k > 0 { cut_local(k - 1) } else { Local::none() },
                if k < 4 { cut_local(k) } else { Local::none() },
                Local::one(layout.precision(judge)),
            ];
            Prepared { locals, x, precision_index: layout.precision(judge), kind: Kind::Rated { k, judge } }
        }
        Trial::Compared(t) => {
            let left = value.features(s, &t.left, t.opponent.as_ref(), j, t.plan);
            let x = left.minus(&value.features(s, &t.right, t.opponent.as_ref(), j, t.plan));
            let locals = vec![
                Local { index: x.index.clone(), coef: x.value.clone() },
                Local::one(layout.compare_precision(judge)),
            ];
            Prepared {
                locals,
                x,
                precision_index: layout.compare_precision(judge),
                kind: Kind::Compared { left_preferred: t.left_preferred },
            }
        }
    })
}
