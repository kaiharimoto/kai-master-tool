//! `core/shootout/model/Fitter.kt`: Newton's method to the mode, then Laplace (Phase S §2), with the judges' noise
//! fitted beside it ([`Fitter`]), and what it answers ([`Fit`]).
//!
//! The noise is not fitted at the joint mode: the values by Newton with the noise held, then each judge's noise by
//! maximising its answers' likelihood averaged over what the fit still does not know about each hand's value (plus
//! its prior), alternated as in variational EM.
//!
//! Parity lane: `shootout-fit`.

use crate::shootout::math::matrix::{Cholesky, Matrix};
use crate::shootout::{Thrown, max_of, min_of};

use super::model_spec::ModelSpec;
use super::posterior::{Eval, Posterior};
use super::trial::Trial;

/// `Fit`: the most likely parameters given the priors and the judges' fitted noise, and the Laplace covariance
/// around them. The noise parameters carry no range (their diagonal is zero).
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    /// The mode.
    pub theta: Vec<f64>,
    /// The Laplace covariance.
    pub covariance: Matrix,
    /// The log posterior at the mode.
    pub log_density: f64,
    /// Newton's steps, every round together.
    pub iterations: i32,
    /// Whether the last Newton run converged.
    pub converged: bool,
    /// How many trials it was read from.
    pub trials: usize,
    /// The standard deviation of each noise parameter from the curvature of its own fit, 0 elsewhere.
    pub noise_sd: Vec<f64>,
}

/// `Fitter`.
pub struct Fitter;

/// `Fitter.Mode`.
struct Mode {
    theta: Vec<f64>,
    eval: Eval,
    iterations: i32,
    converged: bool,
}

impl Fitter {
    /// `fit`: fits `spec` to `trials`, from `start` (the last fit's mode) or the prior's middle. `noise_rounds` bounds
    /// how many times the noise and the values are alternated. Kotlin's defaults are 60 iterations and 4 rounds.
    pub fn fit(
        spec: &ModelSpec,
        trials: &[Trial],
        start: Option<&[f64]>,
        max_iterations: i32,
        noise_rounds: i32,
    ) -> Result<Fit, Thrown> {
        let posterior = Posterior::new(spec, trials)?;
        let l = spec.layout();
        let judges = usize::try_from(spec.judges).expect("one or more");
        let held: Vec<usize> = (0..2 * judges)
            .map(|it| if it % 2 == 0 { l.precision(it / 2) } else { l.compare_precision(it / 2) })
            .collect();
        let first = match start {
            Some(given) if given.len() == l.size && posterior.log_density(given).is_finite() => given.to_vec(),
            _ => posterior.start(),
        };
        let mut mode = newton(&posterior, first, &held, max_iterations)?;
        let mut covariance = laplace(&mode.eval.neg_hessian, &held)?;
        let mut iterations = mode.iterations;
        let mut noise_sd = vec![0.0; l.size];
        for i in &held {
            noise_sd[*i] = noise_prior(spec, *i).1;
        }
        let mut rounds = 0;
        while rounds < noise_rounds {
            rounds += 1;
            let mut theta = mode.theta.clone();
            let mut moved = 0.0;
            for i in &held {
                let i = *i;
                if posterior.count(i) == 0 {
                    continue;
                }
                let (mean, sd) = noise_prior(spec, i);
                let (best, bend) = {
                    let expected = posterior.expected_log_likelihood(&theta, &covariance, i);
                    let objective = |s: f64| {
                        let it = (s - mean) / sd;
                        expected(s) - 0.5 * (it * it)
                    };
                    let best = maximise(mean - 4.0 * sd, mean + 4.0 * sd, &objective);
                    let bend = (objective(best + 0.01) - 2.0 * objective(best) + objective(best - 0.01)) / 1e-4;
                    (best, bend)
                };
                noise_sd[i] = if bend < 0.0 { min_of(sd, 1.0 / (-bend).sqrt()) } else { sd };
                moved = max_of(moved, (best - theta[i]).abs());
                theta[i] = best;
            }
            // A noise that moved less than this is not worth refitting the values for; the fit keeps the last mode.
            if moved < 0.01 {
                break;
            }
            mode = newton(&posterior, theta, &held, max_iterations)?;
            covariance = laplace(&mode.eval.neg_hessian, &held)?;
            iterations = iterations.wrapping_add(mode.iterations);
        }
        Ok(Fit {
            theta: mode.theta,
            covariance,
            log_density: mode.eval.log_density,
            iterations,
            converged: mode.converged,
            trials: trials.len(),
            noise_sd,
        })
    }
}

/// `newton`: Newton's method with the `held` parameters fixed. A step that does not raise the log posterior is halved
/// until it does; a curvature that is not quite positive gets a diagonal jitter.
fn newton(posterior: &Posterior<'_>, start: Vec<f64>, held: &[usize], max_iterations: i32) -> Result<Mode, Thrown> {
    let mut theta = start;
    let mut eval = posterior.evaluate(&theta);
    let mut iterations = 0;
    let mut converged = false;
    while iterations < max_iterations {
        iterations += 1;
        hold(&mut eval, held);
        let step = Cholesky::robust(&eval.neg_hessian)?.solve(&eval.gradient);
        let mut t = 1.0;
        let mut next: Vec<f64> = theta.iter().zip(&step).map(|(x, s)| x + s).collect();
        let mut lp = posterior.log_density(&next);
        // Kotlin's `!(lp >= …)`: a NaN is no rise.
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        while !(lp >= eval.log_density - 1e-10) && t > 1e-6 {
            t *= 0.5;
            next = theta.iter().zip(&step).map(|(x, s)| x + t * s).collect();
            lp = posterior.log_density(&next);
        }
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        if !(lp >= eval.log_density - 1e-10) {
            break;
        }
        // `step.maxOf { abs(it) }`: `maxOf` from the first, so a NaN wins.
        let moved = step.iter().skip(1).fold(step[0].abs(), |m, s| max_of(m, s.abs())) * t;
        theta = next;
        eval = posterior.evaluate(&theta);
        if moved < 1e-7
            || (moved < 1e-4 && (0..eval.gradient.len()).all(|it| held.contains(&it) || eval.gradient[it].abs() < 1e-6))
        {
            converged = true;
            break;
        }
    }
    hold(&mut eval, held);
    Ok(Mode { theta, eval, iterations, converged })
}

/// `hold`: takes the `held` parameters out of a step: no gradient, and a unit curvature with no ties to the rest.
fn hold(eval: &mut Eval, held: &[usize]) {
    let m = &mut eval.neg_hessian;
    for i in held {
        eval.gradient[*i] = 0.0;
        for k in 0..m.n {
            m.set(*i, k, 0.0);
            m.set(k, *i, 0.0);
        }
        m.set(*i, *i, 1.0);
    }
}

/// `laplace`: the Laplace covariance, the held parameters' diagonal set to zero.
fn laplace(neg_hessian: &Matrix, held: &[usize]) -> Result<Matrix, Thrown> {
    let mut cov = Cholesky::robust(neg_hessian)?.inverse();
    for i in held {
        cov.set(*i, *i, 0.0);
    }
    Ok(cov)
}

/// `noisePrior`: the prior middle and spread of the noise parameter at `index`.
fn noise_prior(spec: &ModelSpec, index: usize) -> (f64, f64) {
    let p = &spec.priors;
    let layout = spec.layout();
    let judges = 0..spec.judges;
    let judge = |j: i32| usize::try_from(j).expect("judges count from 0");
    if let Some(compare_of) = judges.clone().find(|it| layout.compare_precision(judge(*it)) == index) {
        return (p.compare_precision_mean(compare_of), p.compare_precision_log_sd);
    }
    let of = judges.into_iter().find(|it| layout.precision(judge(*it)) == index).unwrap_or(0);
    (p.precision_mean(of), p.precision_log_sd)
}

/// `maximise`: the maximum of a function that rises then falls on [lo, hi], by golden-section search to a thousandth.
fn maximise(lo: f64, hi: f64, f: &dyn Fn(f64) -> f64) -> f64 {
    let g = 0.618_033_988_749_894_9;
    let (mut a, mut b) = (lo, hi);
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let mut fc = f(c);
    let mut fd = f(d);
    while b - a > 1e-3 {
        if fc >= fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = f(d);
        }
    }
    // Kotlin's `(a + b) / 2`, not `f64::midpoint`, which takes another road for the largest doubles.
    #[allow(clippy::manual_midpoint)]
    let middle = (a + b) / 2.0;
    middle
}
