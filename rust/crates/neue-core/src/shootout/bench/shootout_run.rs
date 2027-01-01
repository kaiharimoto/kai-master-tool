//! `core/shootout/bench/ShootoutRun.kt`: a Shootout under way, the kept trials, the fit read from them, the picker, and
//! every answer added and fitted in turn.

use crate::everywhere::exp;
use std::cell::OnceCell;

use super::deck_bench::{Bench, Given, PERSON};
use super::shootout_pin;
use super::shootout_reasons::{SURPRISE_MIN_ANSWERS, surprise};
use super::shootout_results::ShootoutResults;
use crate::shootout::math::logistic::Logistic;
use crate::shootout::model::fitter::{Fit, Fitter};
use crate::shootout::model::hand::Hand;
use crate::shootout::model::hand_value::{HandValue, Sparse};
use crate::shootout::model::likelihood::Likelihood;
use crate::shootout::model::model_spec::ModelSpec;
use crate::shootout::model::ratings::Estimate;
use crate::shootout::model::reporter::{Change, Reporter};
use crate::shootout::model::trial::{Answer, Stratum, Trial};
use crate::shootout::select::picker::Picker;
use crate::shootout::select::proposal::{Compare, PickerSettings, Proposal, Rate};
use crate::shootout::select::stop_rule::{Settled, StopRule};
use crate::shootout::store::shootout_log::{LEFT, RIGHT, ShootoutLog, StoredTrial};
use crate::shootout::teach::judge_brief::Prediction;
use crate::shootout::{Thrown, at_least};

/// `STOP`: 21 of 24 cards known within ±5 points.
pub const STOP: StopRule = StopRule { half_width: 5.0, share: 0.875 };
/// `SESSION_MS`: about ten minutes, then stopping is suggested.
pub const SESSION_MS: i64 = 600_000;
/// `REPORT_POOL`: hands the results are averaged over.
pub const REPORT_POOL: usize = 400;
/// `REPORT_SEED`.
pub const REPORT_SEED: i64 = 1;

/// `Fitter.fit` with Kotlin's defaults.
pub(crate) fn fit(spec: &ModelSpec, trials: &[Trial], start: Option<&[f64]>) -> Result<Fit, Thrown> {
    Fitter::fit(spec, trials, start, 60, 4)
}

/// `ShootoutRun`.
pub struct ShootoutRun<'b, 'c> {
    /// The bench.
    pub bench: &'b Bench<'c>,
    /// `pinned`: the stratum the session is held to, one the model can deal.
    pub pinned: Option<Stratum>,
    log: ShootoutLog,
    with_ai: bool,
    model: Vec<Trial>,
    fit: Fit,
    picker: Picker<'b>,
    trials_read: usize,
    reporter: OnceCell<Reporter<'b>>,
}

impl<'b, 'c> ShootoutRun<'b, 'c> {
    /// `ShootoutRun(bench, log, pinned, seed, withAi)`. Kotlin's default seed is 7.
    pub fn new(
        bench: &'b Bench<'c>,
        log: ShootoutLog,
        pinned: Option<Stratum>,
        seed: i64,
        with_ai: bool,
    ) -> Result<Self, Thrown> {
        let (pinned, _) = shootout_pin::carry(pinned, &bench.spec.strata, &[]);
        let settings = PickerSettings { pinned, ..PickerSettings::default() };
        let picker = Picker::new(&bench.spec, &bench.decks, settings, seed)?;
        let (model, trials_read) = read(bench, &log.trials, with_ai);
        let fit = fit(&bench.spec, &model, None)?;
        Ok(Self { bench, pinned, log, with_ai, model, fit, picker, trials_read, reporter: OnceCell::new() })
    }

    /// `log`: with every answer of this run added.
    #[must_use]
    pub fn log(&self) -> &ShootoutLog {
        &self.log
    }

    /// `fit`.
    #[must_use]
    pub fn fit(&self) -> &Fit {
        &self.fit
    }

    /// `trialsRead`: kept trials the model reads, hands and not answers.
    #[must_use]
    pub fn trials_read(&self) -> usize {
        self.trials_read
    }

    /// The hands the model reads an answer to, whoever gave it, each once.
    pub(crate) fn hands_read(&self) -> usize {
        let reads = |t: &&StoredTrial| !self.bench.observations(t, self.with_ai).is_empty();
        let hands = self.log.trials.iter().filter(reads).map(|t| {
            // Ai's answer to a hand that is here is an answer to that hand.
            let of = t.of.as_deref().filter(|of| self.log.trials.iter().any(|here| here.id == *of));
            of.unwrap_or(&t.id)
        });
        hands.collect::<std::collections::HashSet<_>>().len()
    }

    /// `fitted`: answers it reads.
    #[must_use]
    pub fn fitted(&self) -> usize {
        self.model.len()
    }

    /// `next()`: the next trial, repeats and variants made of the person's blind hands alone.
    pub fn next_proposal(&mut self) -> Result<Proposal, Thrown> {
        let mine: Vec<Trial> = self.model.iter().filter(|t| t.judge() == PERSON).cloned().collect();
        self.picker.next(&mine, &self.fit)
    }

    /// `record(trial)`: kept and fitted.
    pub fn record(&mut self, trial: StoredTrial) -> Result<(), Thrown> {
        self.record_all(vec![trial])
    }

    /// `recordAll(trials)`: kept at once, fitted once.
    pub fn record_all(&mut self, trials: Vec<StoredTrial>) -> Result<(), Thrown> {
        let (model, read) = read(self.bench, &trials, self.with_ai);
        self.log.trials.extend(trials);
        if read > 0 {
            self.model.extend(model);
            self.trials_read += read;
            self.fit = fit(&self.bench.spec, &self.model, Some(&self.fit.theta))?;
        }
        Ok(())
    }

    /// `amend(change)`: the log changed in what is not a trial, nothing to fit.
    pub fn amend(&mut self, change: impl FnOnce(ShootoutLog) -> ShootoutLog) {
        let trials = self.log.trials.clone();
        self.log = ShootoutLog { trials, ..change(self.log.clone()) };
    }

    /// `rewrite(change)`: its trials changed, and the fit read again from the start.
    pub fn rewrite(&mut self, change: impl FnOnce(ShootoutLog) -> ShootoutLog) -> Result<(), Thrown> {
        self.log = change(self.log.clone());
        (self.model, self.trials_read) = read(self.bench, &self.log.trials, self.with_ai);
        self.fit = fit(&self.bench.spec, &self.model, None)?;
        Ok(())
    }

    /// `answer(p, answer, …)`: the person's rating, kept and fitted; the kept trial.
    pub fn answer(&mut self, p: &Rate, answer: Answer, given: &Given<'_>) -> Result<StoredTrial, Thrown> {
        let surprised = self.surprise(&Proposal::Rate(p.clone()), answer.name(), given.saw_ai);
        let trial = self.bench.rated(p, answer, given, surprised);
        self.record(trial.clone())?;
        Ok(trial)
    }

    /// `prefer(p, leftPreferred, …)`: the person's choice in a comparison, likewise.
    pub fn prefer(&mut self, p: &Compare, left: bool, given: &Given<'_>) -> Result<StoredTrial, Thrown> {
        let said = if left { LEFT } else { RIGHT };
        let surprised = self.surprise(&Proposal::Compare(p.clone()), said, given.saw_ai);
        let trial = self.bench.compared(p, left, given, surprised);
        self.record(trial.clone())?;
        Ok(trial)
    }

    /// `surprise`: the chance the model gave the answer when it surprised it, read before the answer is fitted.
    fn surprise(&self, p: &Proposal, given: &str, saw_ai: bool) -> Option<f64> {
        let answers = self.log.trials.iter().filter(|t| t.blind()).count();
        if saw_ai || answers < SURPRISE_MIN_ANSWERS {
            return None;
        }
        surprise(&[-1.0, 0.0, 1.0].map(|shift| self.predict(p, shift)), given, answers)
    }

    /// `mark(id, tags, decisive)`: the person's reasons set after the answer, nothing to fit.
    pub fn mark(&mut self, id: &str, tags: &[String], decisive: Option<i32>) {
        if let Some(log) = self.log.marked(id, tags, decisive) {
            self.log = log;
        }
    }

    fn precision(&self, judge: i32) -> f64 {
        self.fit.theta[self.bench.spec.layout().precision(place(judge))]
    }

    /// `noiseOf(judge)`: in log-odds.
    #[must_use]
    pub fn noise_of(&self, judge: i32) -> f64 {
        exp(-self.precision(judge))
    }

    /// `weightOf(judge)`: how much one of its answers weighs beside one of the person's blind ones.
    #[must_use]
    pub fn weight_of(&self, judge: i32) -> f64 {
        exp(2.0 * (self.precision(judge) - self.precision(PERSON)))
    }

    /// `leanOf(judge)`: against the person's bands, in points of win chance at an even hand.
    #[must_use]
    pub fn lean_of(&self, judge: i32) -> f64 {
        if judge == PERSON {
            return 0.0;
        }
        let l = self.bench.spec.layout();
        let cut = |k| self.fit.theta[l.cut(place(judge), k).expect("a judge other than the reference")];
        let shift = (0..4).fold(0.0, |sum, k| sum + cut(k)) / 4.0;
        100.0 * (0.5 - Logistic::of(shift))
    }

    /// `answersOf(judge)`.
    #[must_use]
    pub fn answers_of(&self, judge: i32) -> usize {
        self.model.iter().filter(|t| t.judge() == judge).count()
    }

    /// `reporter`: the same hands every time.
    pub(crate) fn reporter(&self) -> Result<&Reporter<'b>, Thrown> {
        if let Some(reporter) = self.reporter.get() {
            return Ok(reporter);
        }
        let made = Reporter::new(&self.bench.spec, self.bench.decks.clone(), REPORT_POOL, REPORT_SEED)?;
        Ok(self.reporter.get_or_init(|| made))
    }

    /// `settled()`: the session's progress line.
    pub fn settled(&self) -> Result<Settled, Thrown> {
        Ok(STOP.read(&self.reporter()?.ratings(&self.fit, &self.model)?, &self.strata_in_play()))
    }

    /// `results(classes)`: every number with its range, from the whole log.
    pub fn results(&self, classes: &[(String, String)]) -> Result<ShootoutResults, Thrown> {
        ShootoutResults::read(self, classes)
    }

    /// `whatIf(from, to)`: each stratum's win rate with one copy of `from` made a copy of `to`, none being any other
    /// card alike; none when a card is not one the hands have numbered.
    pub fn what_if(&self, from: Option<i32>, to: Option<i32>) -> Result<Option<Vec<(Stratum, Estimate)>>, Thrown> {
        let index = |p: i32| {
            let p = self.bench.canonical(p);
            self.bench.own.iter().position(|c| *c == p)
        };
        let (a, b) = (from.map(index), to.map(index));
        if a == Some(None) || b == Some(None) || a == b {
            return Ok(None);
        }
        let change = Change { from: a.flatten(), to: b.flatten() };
        let mut out = Vec::new();
        for stratum in &self.bench.strata {
            let read = self.reporter()?.variants(&self.fit.theta, *stratum, &[change])?;
            out.push((*stratum, Estimate { value: read[0].value, sd: read[0].sd(&self.fit) }));
        }
        Ok(Some(out))
    }

    /// `strataInPlay()`.
    #[must_use]
    pub fn strata_in_play(&self) -> Vec<Stratum> {
        self.pinned.map_or_else(|| self.bench.spec.strata.clone(), |s| vec![s])
    }

    /// `noise`: the person's, in log-odds.
    #[must_use]
    pub fn noise(&self) -> f64 {
        self.noise_of(PERSON)
    }

    pub(crate) fn model_trials(&self) -> &[Trial] {
        &self.model
    }

    /// `predict(p, shift)`: the model's own prediction, the hand's value moved `shift` of its standard deviations.
    #[must_use]
    pub fn predict(&self, p: &Proposal, shift: f64) -> Prediction {
        let spec = &self.bench.spec;
        let l = spec.layout();
        let theta = &self.fit.theta;
        let value = HandValue::new(spec);
        let s = spec.stratum_index(p.stratum()).expect("a stratum the model holds");
        let features = |hand: &Hand| value.features(s, hand, p.opponent(), 0, -1);
        let read = |x: &Sparse| {
            let sd = at_least(self.fit.covariance.sparse_quadratic(&x.index, &x.value), 0.0).sqrt();
            (x.dot(theta) + shift * sd, sd)
        };
        let person = place(PERSON);
        match p {
            Proposal::Rate(r) => {
                let (eta, sd) = read(&features(&r.hand));
                let chances = Likelihood::answer_chances(eta, &l.cuts(theta, person), theta[l.precision(person)]);
                let mut most = 0;
                for (i, c) in chances.iter().enumerate() {
                    if *c > chances[most] {
                        most = i;
                    }
                }
                Prediction {
                    win: Logistic::of(eta),
                    sd,
                    likeliest: Some(Answer::ENTRIES[most]),
                    chances: chances.to_vec(),
                    prefers_left: None,
                }
            }
            Proposal::Compare(c) => {
                let (difference, sd) = read(&features(&c.left).minus(&features(&c.right)));
                let win = Logistic::of(exp(theta[l.compare_precision(person)]) * difference);
                Prediction { win, sd, likeliest: None, chances: Vec::new(), prefers_left: Some(difference >= 0.0) }
            }
        }
    }
}

fn place(judge: i32) -> usize {
    usize::try_from(judge).expect("a judge's number")
}

/// Trials as the model reads them, and how many of them it reads.
fn read(bench: &Bench<'_>, trials: &[StoredTrial], with_ai: bool) -> (Vec<Trial>, usize) {
    let mut model = Vec::new();
    let mut count = 0;
    for t in trials {
        let read = bench.observations(t, with_ai);
        count += usize::from(!read.is_empty());
        model.extend(read);
    }
    (model, count)
}
