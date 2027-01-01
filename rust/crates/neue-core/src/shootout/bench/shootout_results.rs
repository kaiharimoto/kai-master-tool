//! `core/shootout/bench/ShootoutResults.kt`: what the trials say, every number with its range and the trials behind it.
//!
//! Parity lanes: `mapper-compare` (`holm`), `shootout-results`.

use super::deck_bench::Bench;
use super::shootout_patterns::{self, PatternFamily, PatternRow, PatternSorter, PlanResult};
use super::shootout_run::{STOP, ShootoutRun};
use crate::duel::search::regret::jcompare;
use crate::layout::double_to_int;
use crate::shootout::math::logistic::Normal;
use crate::shootout::model::ratings::{CardRating, Estimate, Target};
use crate::shootout::model::trial::Stratum;
use crate::shootout::select::proposal::Proposal;
use crate::shootout::select::real_world::{self, Check};
use crate::shootout::select::stop_rule::Settled;
use crate::shootout::store::shootout_log::{AI, PERSON, RATE, StoredTrial};
use crate::shootout::teach::agreement::{AUDIT, JudgedPair};
use crate::shootout::{Thrown, double_of, max_of};
use crate::world::world_stats::normal_cdf;

/// `ShootoutResults.CALL_ALPHA`: the family-wise error over every call.
pub const CALL_ALPHA: f64 = 0.05;

/// `CardCell`: a card's number in one stratum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardCell {
    /// Its worth a copy.
    pub estimate: Estimate,
    /// How often it is drawn.
    pub draw_share: f64,
    /// The trials behind it; none is "unrated", never a number.
    pub trials: usize,
}

/// `CardResult`: a card's row.
#[derive(Debug, Clone, PartialEq)]
pub struct CardResult {
    /// The canonical passcode.
    pub card: i32,
    /// Its role.
    pub role: String,
    /// Copies in the deck as built.
    pub copies: i32,
    /// In the opening five, by stratum.
    pub cells: Vec<(Stratum, CardCell)>,
    /// As the turn's draw, rated apart.
    pub drawn: Vec<(Stratum, CardCell)>,
    /// The next copy's worth.
    pub next: Vec<(Stratum, Estimate)>,
}

/// The entry of a stratum.
pub(crate) fn at<T>(by: &[(Stratum, T)], stratum: Stratum) -> Option<&T> {
    by.iter().find(|(s, _)| *s == stratum).map(|(_, v)| v)
}

/// `PairResult`: a pair whose 95 % range excludes zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairResult {
    /// One card.
    pub a: i32,
    /// The other.
    pub b: i32,
    /// The stratum.
    pub stratum: Stratum,
    /// The extra from holding both.
    pub estimate: Estimate,
    /// The trials behind it.
    pub trials: usize,
}

/// `Call`: a card the hands have called.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Call {
    /// The card.
    pub card: i32,
    /// Where.
    pub stratum: Stratum,
    /// Its worth.
    pub estimate: Estimate,
}

impl Call {
    /// `gains`.
    #[must_use]
    pub fn gains(&self) -> bool {
        self.estimate.value > 0.0
    }
}

/// `Behind`: which trials a number stands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Behind {
    /// Those holding a card in the opening five.
    Card(i32, Stratum),
    /// Those whose turn's draw it is.
    Drawn(i32, Stratum),
    /// Those holding both.
    Pair(i32, i32, Stratum),
    /// Every trial of a stratum.
    WinRate(Stratum),
    /// The person's tagged hands; with a card, those holding it or those without.
    Tagged(String, Stratum, Option<(i32, bool)>),
    /// The person's hands a card was named as deciding.
    Deciding(i32, Stratum),
    /// Those showing an opening pattern.
    Pattern(String, Stratum),
    /// Those behind a siding plan's number, yours or theirs.
    Plan(Stratum, Vec<i32>, bool),
    /// Every trial kept.
    All,
    /// The hands of one kind both judged; only the audits when so asked.
    Kind(String, bool),
    /// Ai's answers alone.
    Ai,
}

/// `Roll`: going second less going first, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Roll {
    /// The stratum going first.
    pub first: Stratum,
    /// Going second.
    pub second: Stratum,
    /// The difference.
    pub difference: f64,
    /// Its standard deviation.
    pub sd: f64,
}

impl Roll {
    /// `half95`.
    #[must_use]
    pub fn half95(&self) -> f64 {
        Normal::Z95 * self.sd
    }

    /// `choice`: go first (true) or second, none while the range holds zero.
    #[must_use]
    pub fn choice(&self) -> Option<bool> {
        if self.difference - self.half95() > 0.0 {
            Some(false)
        } else if self.difference + self.half95() < 0.0 {
            Some(true)
        } else {
            None
        }
    }
}

/// `ShootoutResults`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShootoutResults {
    /// The strata dealt.
    pub strata: Vec<Stratum>,
    /// Those waiting for a plan, and why.
    pub waiting: Vec<(Stratum, String)>,
    /// Each card's row.
    pub cards: Vec<CardResult>,
    /// The pairs that earned a place.
    pub pairs: Vec<PairResult>,
    /// Each stratum's win rate over real hands.
    pub win_rates: Vec<(Stratum, Estimate)>,
    /// The check against the plain hands.
    pub checks: Vec<Check>,
    /// Hands kept, by stratum.
    pub counts: Vec<(Stratum, usize)>,
    /// Every hand in the log, once whoever judged it.
    pub kept: usize,
    /// Every answer to them, Ai's to a hand of the person's among them.
    pub answers: usize,
    /// The hands the model read.
    pub fitted: usize,
    /// Sided trials dealt under older plans.
    pub older_plans: usize,
    /// How much is settled.
    pub settled: Settled,
    /// The person's noise, in log-odds.
    pub noise: f64,
    /// How often they would answer a hand the same way twice.
    pub steadiness: Option<f64>,
    /// The strata `settled` reads.
    pub in_play: Vec<Stratum>,
    /// Opening patterns.
    pub patterns: Vec<PatternRow>,
    /// Siding plans.
    pub plans: Vec<PlanResult>,
    /// A classifier's classes, a reading of their own.
    pub class_patterns: Vec<PatternRow>,
}

impl ShootoutResults {
    /// `calls(alpha)`: what the hands have called, the clearest first: one Holm family over every card and stratum.
    #[must_use]
    pub fn calls(&self, alpha: f64) -> Vec<Call> {
        let tests: Vec<Call> = self
            .cards
            .iter()
            .flat_map(|r| r.cells.iter().map(|(s, c)| Call { card: r.card, stratum: *s, estimate: c.estimate }))
            .collect();
        let p: Vec<f64> = tests.iter().map(|c| p_value(&c.estimate)).collect();
        let mut out: Vec<Call> =
            holm(&p, alpha).into_iter().zip(tests).filter(|(kept, _)| *kept).map(|(_, c)| c).collect();
        out.sort_by(|a, b| b.estimate.value.abs().total_cmp(&a.estimate.value.abs()));
        out
    }

    /// `roll()`: in the first pair of strata dealt both ways.
    #[must_use]
    pub fn roll(&self) -> Option<Roll> {
        let pairs = [
            (Stratum::G1First, Stratum::G1Second),
            (Stratum::AloneFirst, Stratum::AloneSecond),
            (Stratum::SidedFirst, Stratum::SidedSecond),
        ];
        pairs.into_iter().find_map(|(first, second)| {
            let (a, b) = (at(&self.win_rates, first)?, at(&self.win_rates, second)?);
            Some(Roll { first, second, difference: b.value - a.value, sd: (a.sd * a.sd + b.sd * b.sd).sqrt() })
        })
    }

    /// `handsToSettle()`: about how many more of the person's hands until the stop rule is met.
    #[must_use]
    pub fn hands_to_settle(&self) -> Option<i32> {
        if self.settled.enough {
            return Some(0);
        }
        if self.fitted == 0 || self.cards.is_empty() {
            return None;
        }
        let widest = |r: &CardResult| {
            let mut widths =
                r.cells.iter().filter(|(s, _)| self.in_play.contains(s)).map(|(_, c)| c.estimate.half_width95());
            let first = widths.next()?;
            Some(widths.fold(first, max_of))
        };
        let mut widths: Vec<f64> = self.cards.iter().filter_map(widest).collect();
        widths.sort_by(f64::total_cmp);
        let last = widths.len().checked_sub(1)?;
        let rank = double_to_int((STOP.share * double_of(widths.len())).ceil()) - 1;
        let at = widths[usize::try_from(rank.max(0)).unwrap_or(0).min(last)];
        if at <= self.settled.half_width {
            return Some(0);
        }
        let ratio = at / self.settled.half_width;
        Some(double_to_int((double_of(self.fitted) * (ratio * ratio - 1.0)).ceil()))
    }

    /// `read(run, classes)`.
    pub fn read(run: &ShootoutRun<'_, '_>, classes: &[(String, String)]) -> Result<Self, Thrown> {
        let bench = run.bench;
        let trials = &run.log().hands()[..];
        let canon = |c: i32| bench.canonical(c);
        let reporter = run.reporter()?;
        let ratings = reporter.ratings(run.fit(), run.model_trials())?;
        let mut next: Vec<(usize, Stratum, Estimate)> = Vec::new();
        for stratum in &bench.strata {
            for c in reporter.next_copy(&run.fit().theta, *stratum)? {
                if let Target::Next { card, stratum } = c.target {
                    next.push((card, stratum, Estimate { value: c.value, sd: c.sd(run.fit()) }));
                }
            }
        }
        let names = |s: Stratum| trials.iter().filter(move |t| t.stratum == s.name());
        let main = bench.decks.own(bench.spec.strata[0])?;
        let mut cards: Vec<(usize, CardResult)> = Vec::new();
        for (i, passcode) in bench.own.iter().enumerate() {
            let cells = |rated: &[CardRating], drawn: bool| -> Vec<(Stratum, CardCell)> {
                let shows = |t: &&StoredTrial| {
                    if drawn { draws(t, *passcode, &canon) } else { opens(t, *passcode, &canon) }
                };
                rated
                    .iter()
                    .filter(|r| r.card == i && r.draw_share > 0.0)
                    .map(|r| {
                        let trials = names(r.stratum).filter(shows).count();
                        (r.stratum, CardCell { estimate: r.estimate, draw_share: r.draw_share, trials })
                    })
                    .collect()
            };
            let opened = cells(&ratings.cards, false);
            if opened.is_empty() {
                continue;
            }
            let role = bench.role(i);
            let next = next.iter().filter(|(card, s, _)| *card == i && at(&opened, *s).is_some());
            cards.push((
                role,
                CardResult {
                    card: *passcode,
                    role: bench.role_names[role].clone(),
                    copies: main.get(i),
                    drawn: cells(&ratings.drawn, true),
                    next: next.map(|(_, s, e)| (*s, *e)).collect(),
                    cells: opened,
                },
            ));
        }
        // By the first role of that name, since the order is the name's.
        let role_at = |r: &CardResult| bench.role_names.iter().position(|n| *n == r.role);
        cards.sort_by_key(|(_, r)| (role_at(r), -r.copies));
        let pairs = ratings
            .shown_pairs()
            .iter()
            .map(|p| {
                let (a, b) = (bench.own[p.pair.first()], bench.own[p.pair.second()]);
                let trials = names(p.stratum).filter(|t| holds_both(t, a, b, &canon)).count();
                PairResult { a, b, stratum: p.stratum, estimate: p.estimate, trials }
            })
            .collect();
        let (rows, plans) = shootout_patterns::read(run, trials, classes)?;
        let (class_patterns, patterns) = rows.into_iter().partition(|r| r.pattern.family == PatternFamily::Class);
        let all = bench.strata.iter().copied().chain(bench.waiting.iter().map(|(s, _)| *s));
        Ok(Self {
            strata: bench.strata.clone(),
            waiting: bench.waiting.clone(),
            cards: cards.into_iter().map(|(_, r)| r).collect(),
            pairs,
            win_rates: ratings.win_rates.clone(),
            checks: real_world::check(&bench.spec, run.fit(), reporter, run.model_trials())?,
            counts: all.map(|s| (s, names(s).count())).collect(),
            kept: trials.len(),
            answers: run.log().trials.len(),
            fitted: run.hands_read(),
            older_plans: trials.iter().filter(|t| bench.under_older_plan(t)).count(),
            settled: STOP.read(&ratings, &run.strata_in_play()),
            noise: run.noise(),
            steadiness: steadiness(run),
            in_play: run.strata_in_play(),
            patterns,
            plans,
            class_patterns,
        })
    }
}

/// `pValue(e)`: two-sided, against zero.
#[must_use]
pub fn p_value(e: &Estimate) -> f64 {
    if e.sd <= 0.0 {
        return if e.value == 0.0 { 1.0 } else { 0.0 };
    }
    (2.0 * (1.0 - normal_cdf(e.value.abs() / e.sd))).clamp(0.0, 1.0)
}

/// `holm(p, alpha)`: Holm's step-down, which of `p` are kept at `alpha`. The p values in rising order, the first of
/// equals first, and the first one past its line stops the rest.
#[must_use]
pub fn holm(p: &[f64], alpha: f64) -> Vec<bool> {
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sort_by(|a, b| jcompare(p[*a], p[*b]));
    let mut kept = vec![false; p.len()];
    let size = p.len();
    for (rank, i) in order.into_iter().enumerate() {
        let left = f64::from(i32::try_from(size - rank).expect("a few"));
        if p[i] > alpha / left {
            break;
        }
        kept[i] = true;
    }
    kept
}

/// `opens(t, card, canon)`: a hand it shows holds the card in its opening five, the copy named as the draw left out.
#[must_use]
pub fn opens(t: &StoredTrial, card: i32, canon: &dyn Fn(i32) -> i32) -> bool {
    t.dealt().into_iter().any(|(hand, sixth)| {
        let held = hand.iter().filter(|c| canon(**c) == card).count();
        held > usize::from(sixth.is_some_and(|s| canon(s) == card))
    })
}

/// `draws(t, card, canon)`: a hand it shows has the card as its turn's draw.
#[must_use]
pub fn draws(t: &StoredTrial, card: i32, canon: &dyn Fn(i32) -> i32) -> bool {
    t.dealt().into_iter().any(|(_, sixth)| sixth.is_some_and(|s| canon(s) == card))
}

/// `holdsBoth(t, a, b, canon)`: in one hand.
#[must_use]
pub fn holds_both(t: &StoredTrial, a: i32, b: i32, canon: &dyn Fn(i32) -> i32) -> bool {
    t.hands().iter().any(|h| h.iter().any(|c| canon(*c) == a) && h.iter().any(|c| canon(*c) == b))
}

/// `STEADY_HANDS`: the person's newest hands read for their steadiness.
const STEADY_HANDS: usize = 400;

/// The chance of the same answer twice, by the fit, over the person's blind ratings; none under ten.
fn steadiness(run: &ShootoutRun<'_, '_>) -> Option<f64> {
    let rated: Vec<&StoredTrial> = run.log().trials.iter().filter(|t| t.blind() && t.kind == RATE).collect();
    let same: Vec<f64> = rated[rated.len().saturating_sub(STEADY_HANDS)..]
        .iter()
        .filter_map(|t| run.bench.proposal(t).filter(|p| matches!(p, Proposal::Rate(_))))
        .map(|p| run.predict(&p, 0.0).chances.iter().fold(0.0, |sum, c| sum + c * c))
        .collect();
    (same.len() >= 10).then(|| same.iter().fold(0.0, |sum, s| sum + s) / double_of(same.len()))
}

/// How a kept trial is sorted for [`trials_behind`].
pub struct Sorting<'a, 'c> {
    /// A trial's kind of hand.
    pub kind_of: &'a dyn Fn(&StoredTrial) -> Option<String>,
    /// A passcode as its card's canonical one.
    pub canon: &'a dyn Fn(i32) -> i32,
    /// The bench's opening patterns.
    pub patterns: Option<&'a PatternSorter<'a, 'c>>,
}

/// `trialsBehind(trials, behind, kindOf, canon, patterns)`: the kept trials behind a number, newest first.
#[must_use]
pub fn trials_behind(trials: &[StoredTrial], behind: &Behind, by: &Sorting<'_, '_>) -> Vec<StoredTrial> {
    if let Behind::Kind(key, audits) = behind {
        let mut out: Vec<StoredTrial> = Vec::new();
        for p in JudgedPair::all(trials, by.kind_of) {
            let listed = if *audits { p.person.mode.as_deref() == Some(AUDIT) } else { p.counts() };
            if p.kind.as_ref() == Some(key) && listed {
                out.push(p.person);
                out.extend(p.ai_trial);
            }
        }
        out.reverse();
        return out;
    }
    let canon = by.canon;
    let here = |t: &StoredTrial, s: &Stratum| t.stratum == s.name();
    let theirs = |t: &StoredTrial, s: &Stratum| here(t, s) && t.judge == PERSON;
    let shows = |t: &&StoredTrial| match behind {
        Behind::Card(card, s) => here(t, s) && opens(t, *card, canon),
        Behind::Drawn(card, s) => here(t, s) && draws(t, *card, canon),
        Behind::Pair(a, b, s) => here(t, s) && holds_both(t, *a, *b, canon),
        Behind::WinRate(s) => here(t, s),
        Behind::Tagged(tag, s, card) => {
            theirs(t, s)
                && t.tags.contains(tag)
                && card.is_none_or(|(card, holding)| t.kind == RATE && opens(t, card, canon) == holding)
        }
        Behind::Deciding(card, s) => theirs(t, s) && t.decisive.map(canon) == Some(*card),
        Behind::Pattern(key, s) => by.patterns.is_some_and(|p| p.matches(t, key, *s)),
        Behind::Plan(s, cards, of_theirs) => shootout_patterns::plan_shows(t, *s, cards, *of_theirs, canon),
        Behind::All => true,
        Behind::Ai => t.judge == AI,
        Behind::Kind(..) => false,
    };
    trials.iter().rev().filter(shows).cloned().collect()
}

impl Bench<'_> {
    /// The trials behind a number of this bench's, its own kinds and cards read, with a classifier's `classes`.
    #[must_use]
    pub fn behind(&self, trials: &[StoredTrial], behind: &Behind, classes: &[(String, String)]) -> Vec<StoredTrial> {
        let sorter = PatternSorter::new(self, classes);
        let by = Sorting {
            kind_of: &|t| self.kind_of_trial(t).map(crate::shootout::teach::hand_kinds::HandKind::key),
            canon: &|c| self.canonical(c),
            patterns: Some(&sorter),
        };
        trials_behind(trials, behind, &by)
    }
}
