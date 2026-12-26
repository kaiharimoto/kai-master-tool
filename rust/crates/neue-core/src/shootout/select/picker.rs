//! `core/shootout/select/Picker.kt`: chooses the next trial, mostly the one expected to teach the most, and sometimes a
//! plain shuffled hand, one shown before, or a comparison. The same seed and answers choose the same trials.

use super::proposal::{Compare, PickerSettings, Proposal, Rate, Reason};
use super::targets::Targets;
use crate::kotlin::random::Random;
use crate::shootout::math::everywhere::exp;
use crate::shootout::math::logistic::Logistic;
use crate::shootout::model::decks::Decks;
use crate::shootout::model::fitter::Fit;
use crate::shootout::model::hand::Hand;
use crate::shootout::model::hand_value::{HandValue, Sparse};
use crate::shootout::model::likelihood::Likelihood;
use crate::shootout::model::model_spec::ModelSpec;
use crate::shootout::model::reporter::Reporter;
use crate::shootout::model::trial::{Rated, Stratum, Trial};
use crate::shootout::{Thrown, at_least, max_of};

/// `Picker`.
#[derive(Debug, Clone)]
pub struct Picker<'a> {
    spec: &'a ModelSpec,
    decks: &'a Decks,
    settings: PickerSettings,
    random: Random,
    value: HandValue<'a>,
    reporter: Reporter<'a>,
    strata: Vec<Stratum>,
}

struct Candidate {
    proposal: Proposal,
    x: Sparse,
    information: f64,
}

/// `Picker.Reading`: the fit's reading of the reference judge, its information raised by the doubt about its precision.
struct Reading<'f> {
    fit: &'f Fit,
    cuts: [f64; 4],
    precision: f64,
    compare_precision: f64,
    rate_doubt: f64,
    compare_doubt: f64,
}

impl<'f> Reading<'f> {
    fn new(spec: &ModelSpec, fit: &'f Fit) -> Self {
        let l = spec.layout();
        let doubt = |at: usize| exp(2.0 * (fit.noise_sd[at] * fit.noise_sd[at]));
        Self {
            fit,
            cuts: l.cuts(&fit.theta, 0),
            precision: fit.theta[l.precision(0)],
            compare_precision: fit.theta[l.compare_precision(0)],
            rate_doubt: doubt(l.precision(0)),
            compare_doubt: doubt(l.compare_precision(0)),
        }
    }

    fn rate_information(&self, x: &Sparse) -> f64 {
        self.rate_doubt * Likelihood::ordinal_information(x.dot(&self.fit.theta), &self.cuts, self.precision)
    }

    fn compare_information(&self, difference: f64) -> f64 {
        self.compare_doubt * Likelihood::compare_information(difference, self.compare_precision)
    }

    fn sd(&self, x: &Sparse) -> f64 {
        at_least(self.fit.covariance.sparse_quadratic(&x.index, &x.value), 0.0).sqrt()
    }
}

/// A place in a list drawn at random.
fn place(random: &mut Random, of: usize) -> usize {
    let n = random.next_int_until(i32::try_from(of).expect("a list Kotlin holds"));
    usize::try_from(n).expect("from 0")
}

fn ratings(trials: &[Trial], allowed: &[Stratum]) -> Vec<Rated> {
    trials
        .iter()
        .filter_map(|t| match t {
            Trial::Rated(r) if allowed.contains(&r.stratum) => Some(r.clone()),
            _ => None,
        })
        .collect()
}

impl<'a> Picker<'a> {
    /// `Picker(spec, decks, settings, seed)`. Kotlin's default seed is 7.
    pub fn new(spec: &'a ModelSpec, decks: &'a Decks, settings: PickerSettings, seed: i64) -> Result<Self, Thrown> {
        Ok(Self {
            spec,
            decks,
            settings,
            random: Random::new(seed),
            value: HandValue::new(spec),
            reporter: Reporter::new(spec, decks.clone(), settings.target_pool, seed.wrapping_mul(3).wrapping_add(1))?,
            strata: settings.pinned.map_or_else(|| spec.strata.clone(), |s| vec![s]),
        })
    }

    /// `strata`: the pinned one, or all the model holds.
    #[must_use]
    pub fn strata(&self) -> &[Stratum] {
        &self.strata
    }

    /// `next(trials, fit)`: the next trial, given what has been answered and the fit read from it.
    pub fn next(&mut self, trials: &[Trial], fit: &Fit) -> Result<Proposal, Thrown> {
        let allowed = self.lagging(trials);
        let mut roll = self.random.next_double();
        if roll < self.settings.plain_share {
            return self.plain(&allowed).map(Proposal::Rate);
        }
        roll -= self.settings.plain_share;
        if roll < self.settings.repeat_share
            && let Some(again) = self.repeat(trials, &allowed)
        {
            return Ok(Proposal::Rate(again));
        }
        roll -= self.settings.repeat_share;
        match self.chosen(trials, fit, &allowed, roll < self.settings.compare_share)? {
            Some(chosen) => Ok(chosen),
            None => self.plain(&allowed).map(Proposal::Rate),
        }
    }

    /// `plain(allowed)`: an opening hand dealt as a shuffle would.
    pub fn plain(&mut self, allowed: &[Stratum]) -> Result<Rate, Thrown> {
        let stratum = allowed[place(&mut self.random, allowed.len())];
        let (hand, opponent) = self.decks.deal(stratum, &mut self.random)?;
        Ok(Rate { hand, opponent, stratum, reason: Reason::Plain })
    }

    /// `lagging(trials)`: the strata that may be dealt now, all of them unless one has fallen behind.
    #[must_use]
    pub fn lagging(&self, trials: &[Trial]) -> Vec<Stratum> {
        if self.strata.len() == 1 {
            return self.strata.clone();
        }
        let count = |s: &Stratum| trials.iter().filter(|t| t.stratum() == *s).count();
        let counts: Vec<usize> = self.strata.iter().map(count).collect();
        let least = counts.iter().copied().min().unwrap_or(0);
        let most = counts.iter().copied().max().unwrap_or(0);
        if most - least > self.settings.balance_slack + trials.len() / 10 {
            self.strata.iter().zip(&counts).filter(|(_, n)| **n == least).map(|(s, _)| *s).collect()
        } else {
            self.strata.clone()
        }
    }

    /// `repeat(trials, allowed)`: a hand rated long enough ago, shown again unannounced.
    fn repeat(&mut self, trials: &[Trial], allowed: &[Stratum]) -> Option<Rate> {
        let old = ratings(&trials[..trials.len().saturating_sub(self.settings.repeat_age)], allowed);
        if old.is_empty() {
            return None;
        }
        let t = &old[place(&mut self.random, old.len())];
        Some(Rate { hand: t.hand.clone(), opponent: t.opponent.clone(), stratum: t.stratum, reason: Reason::Repeat })
    }

    /// `chosen(trials, fit, allowed, comparisonsOnly)`: the candidate that teaches the most, none when every one was
    /// already known.
    pub fn chosen(
        &mut self,
        trials: &[Trial],
        fit: &Fit,
        allowed: &[Stratum],
        comparisons_only: bool,
    ) -> Result<Option<Proposal>, Thrown> {
        let targets = Targets::new(fit, &self.reporter, &self.settings, allowed)?;
        let reading = Reading::new(self.spec, fit);
        let mut candidates = self.variants(trials, &reading, allowed)?;
        if !comparisons_only {
            candidates.extend(self.dealt(&reading, allowed)?);
        }
        let mut best: Option<Proposal> = None;
        let mut most = f64::NEG_INFINITY;
        for c in candidates {
            if let Some(score) = targets.score(&c.x, c.information)
                && score > most
            {
                most = score;
                best = Some(c.proposal);
            }
        }
        match best {
            Some(Proposal::Rate(rate)) if self.settings.climb > 0 => {
                self.climb(rate, most, &targets, &reading).map(|r| Some(Proposal::Rate(r)))
            }
            other => Ok(other),
        }
    }

    fn index(&self, stratum: Stratum) -> usize {
        self.spec.stratum_index(stratum).expect("a stratum the model holds")
    }

    /// `dealt`: opening hands, less those the fit already calls with near certainty.
    fn dealt(&mut self, r: &Reading<'_>, allowed: &[Stratum]) -> Result<Vec<Candidate>, Thrown> {
        let mut out = Vec::new();
        for i in 0..self.settings.hand_candidates {
            let stratum = allowed[i % allowed.len()];
            let (hand, opponent) = self.decks.deal(stratum, &mut self.random)?;
            let x = self.value.features(self.index(stratum), &hand, opponent.as_ref(), 0, -1);
            let chances = Likelihood::answer_chances(x.dot(&r.fit.theta), &r.cuts, r.precision);
            let sure = chances.iter().copied().fold(f64::NEG_INFINITY, max_of);
            if sure > self.settings.skip_certainty && r.sd(&x) < self.settings.skip_sd {
                continue;
            }
            let information = r.rate_information(&x);
            let proposal = Proposal::Rate(Rate { hand, opponent, stratum, reason: Reason::Chosen });
            out.push(Candidate { proposal, x, information });
        }
        Ok(out)
    }

    /// `variants`: one-card variants of judged hands, as comparisons against the hand they came from.
    fn variants(&mut self, trials: &[Trial], r: &Reading<'_>, allowed: &[Stratum]) -> Result<Vec<Candidate>, Thrown> {
        let judged = ratings(trials, allowed);
        let mut out = Vec::new();
        if judged.is_empty() {
            return Ok(out);
        }
        for _ in 0..self.settings.compare_candidates {
            let t = &judged[place(&mut self.random, judged.len())];
            let s = self.index(t.stratum);
            let give = t.hand.cards()[place(&mut self.random, t.hand.cards().len())];
            let rest = self.decks.own(t.stratum)?.rest(&t.hand);
            let Some(take) = self.replacement(&rest, give) else { continue };
            let variant = t.hand.swap(give, take)?;
            let (left, right) =
                if self.random.next_boolean() { (t.hand.clone(), variant) } else { (variant, t.hand.clone()) };
            let features = |hand: &Hand| self.value.features(s, hand, t.opponent.as_ref(), 0, -1);
            let x = features(&left).minus(&features(&right));
            if x.index.is_empty() {
                continue;
            }
            let difference = x.dot(&r.fit.theta);
            let p = Logistic::of(exp(r.compare_precision) * difference);
            if (p - 0.5).abs() > self.settings.skip_certainty / 2.0 && r.sd(&x) < self.settings.skip_sd {
                continue;
            }
            let information = r.compare_information(difference);
            let (opponent, stratum) = (t.opponent.clone(), t.stratum);
            let proposal = Proposal::Compare(Compare { left, right, opponent, stratum, reason: Reason::Chosen });
            out.push(Candidate { proposal, x, information });
        }
        Ok(out)
    }

    /// `climb`: a chosen hand improved one card at a time, yours and theirs, the best swap of each round kept.
    fn climb(&self, first: Rate, start: f64, targets: &Targets<'_>, r: &Reading<'_>) -> Result<Rate, Thrown> {
        let stratum = first.stratum;
        let s = self.index(stratum);
        let mut hand = first.hand;
        let mut opponent = first.opponent;
        let mut score = start;
        let score_of = |h: &Hand, o: Option<&Hand>| {
            let x = self.value.features(s, h, o, 0, -1);
            targets.score(&x, r.rate_information(&x)).unwrap_or(f64::NEG_INFINITY)
        };
        for _ in 0..self.settings.climb {
            let mut best = score;
            let mut better: Option<(Hand, Option<Hand>)> = None;
            let rest = self.decks.own(stratum)?.rest(&hand);
            for (give, take) in swaps(&hand, &rest) {
                let h = hand.swap(give, take)?;
                let v = score_of(&h, opponent.as_ref());
                if v > best {
                    best = v;
                    better = Some((h, opponent.clone()));
                }
            }
            if let (Some(o), Some(theirs)) = (&opponent, self.decks.theirs(stratum)) {
                for (give, take) in swaps(o, &theirs.rest(o)) {
                    let other = o.swap(give, take)?;
                    let v = score_of(&hand, Some(&other));
                    if v > best {
                        best = v;
                        better = Some((hand.clone(), Some(other)));
                    }
                }
            }
            let Some((h, o)) = better else { break };
            hand = h;
            opponent = o;
            score = best;
        }
        Ok(Rate { hand, opponent, stratum, reason: Reason::Chosen })
    }

    /// `pickReplacement`: a card from the rest of the deck other than `give`, by its copies there.
    fn replacement(&mut self, rest: &[i32], give: usize) -> Option<usize> {
        let others = || rest.iter().enumerate().filter(move |(c, _)| *c != give);
        let total: i32 = others().map(|(_, n)| n).sum();
        if total == 0 {
            return None;
        }
        let mut left = self.random.next_int_until(total);
        for (c, n) in others() {
            left -= n;
            if left < 0 {
                return Some(c);
            }
        }
        None
    }
}

/// Every card of `hand` for every card still in its deck, in order.
fn swaps(hand: &Hand, rest: &[i32]) -> Vec<(usize, usize)> {
    let taken = |give: usize| (0..rest.len()).filter(move |take| *take != give && rest[*take] != 0);
    hand.cards().iter().flat_map(|give| taken(*give).map(|take| (*give, take))).collect()
}
