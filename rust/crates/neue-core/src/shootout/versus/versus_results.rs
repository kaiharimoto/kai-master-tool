//! `core/shootout/versus/VersusResults.kt`: what card against card says, every number the substitute less the card in
//! points of win chance: the two on their own, beside each other card, and the two decks overall.

use crate::shootout::bench::deck_bench::{Bench, Swap};
use crate::shootout::math::logistic::Logistic;
use crate::shootout::model::decks::Pool;
use crate::shootout::model::fitter::Fit;
use crate::shootout::model::hand::Hand;
use crate::shootout::model::hand_value::HandValue;
use crate::shootout::model::ratings::Estimate;
use crate::shootout::model::trial::{Stratum, Trial};
use crate::shootout::{Thrown, at_least, double_of};

/// `POOL`: hands each stratum's numbers are averaged over.
pub const POOL: usize = 3000;
/// `QUICK_POOL`: the progress line's.
pub const QUICK_POOL: usize = 400;
/// `MIN_PARTNER_HANDS`: a partner held in fewer of the hands is left out.
pub const MIN_PARTNER_HANDS: usize = 20;

const SEED: i64 = 1;

/// `VersusPartner`: a card held with the one compared, and what it changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VersusPartner {
    /// The passcode.
    pub partner: i32,
    /// The substitute against the card in hands that hold the partner too, every effect counted.
    pub both: Estimate,
    /// The part of it the partner makes.
    pub synergy: Estimate,
    /// How many hands held both.
    pub hands: usize,
}

impl VersusPartner {
    /// `shown`: it tells the two cards apart.
    #[must_use]
    pub fn shown(&self) -> bool {
        self.synergy.excludes_zero()
    }
}

/// `VersusSide`: card against card in one stratum.
#[derive(Debug, Clone, PartialEq)]
pub struct VersusSide {
    /// The stratum.
    pub stratum: Stratum,
    /// The two cards on their own, in the opening five.
    pub alone: Estimate,
    /// The hands that held it there.
    pub alone_hands: usize,
    /// As the turn's draw, going second.
    pub drawn: Option<Estimate>,
    /// Those hands.
    pub drawn_hands: usize,
    /// Beside each other card, the most telling first.
    pub partners: Vec<VersusPartner>,
    /// The two decks over every hand.
    pub overall: Estimate,
    /// The deck as built.
    pub with_card: Estimate,
    /// The deck with the substitute.
    pub with_substitute: Estimate,
    /// How often the choice matters at all.
    pub held_share: f64,
}

/// `VersusResults`.
#[derive(Debug, Clone, PartialEq)]
pub struct VersusResults {
    /// The card.
    pub card: i32,
    /// The substitute.
    pub substitute: i32,
    /// Each stratum dealt.
    pub sides: Vec<VersusSide>,
    /// The two on their own, over them alike.
    pub alone: Estimate,
    /// The two decks, likewise.
    pub overall: Estimate,
    /// Hands answered holding the card.
    pub with_card: usize,
    /// Holding the substitute.
    pub with_substitute: usize,
    /// Every answer the fit read.
    pub answered: usize,
}

impl VersusResults {
    /// `telling`: the partners that tell the two apart anywhere, the most telling first.
    #[must_use]
    pub fn telling(&self) -> Vec<(Stratum, VersusPartner)> {
        let shown = |s: &VersusSide| s.partners.iter().filter(|p| p.shown()).copied().collect::<Vec<_>>();
        let mut out: Vec<(Stratum, VersusPartner)> =
            self.sides.iter().flat_map(|s| shown(s).into_iter().map(|p| (s.stratum, p))).collect();
        out.sort_by(|a, b| b.1.synergy.value.abs().total_cmp(&a.1.synergy.value.abs()));
        out
    }
}

/// Rated hands of the strata that held the card, and the substitute.
pub(super) fn held(trials: &[Trial], strata: &[Stratum], swap: &Swap) -> (usize, usize) {
    let holding = |card: usize| {
        trials
            .iter()
            .filter(|t| matches!(t, Trial::Rated(r) if strata.contains(&r.stratum) && r.hand.has(card)))
            .count()
    };
    (holding(swap.card), holding(swap.substitute))
}

/// A sum over some hands of a number and its gradient.
#[derive(Clone)]
struct Tally {
    sum: f64,
    gradient: Vec<f64>,
    hands: usize,
}

/// How a stratum's hands are read: under one set of parameters.
struct Reader<'r> {
    value: HandValue<'r>,
    fit: &'r Fit,
    /// What either card makes beside another.
    pairs: Vec<usize>,
    /// The fit's parameters with those held aside.
    apart: Vec<f64>,
}

impl Reader<'_> {
    fn none(&self) -> Tally {
        Tally { sum: 0.0, gradient: vec![0.0; self.fit.theta.len()], hands: 0 }
    }

    /// The chance of winning `hand` added in, `sign` times.
    fn win(&self, theta: &[f64], into: &mut Tally, sign: f64, s: usize, hand: &Hand, opponent: Option<&Hand>) -> f64 {
        let eta = self.value.of(theta, s, hand, opponent);
        self.value.add_features(&mut into.gradient, sign * Logistic::slope(eta), s, hand, opponent);
        Logistic::of(eta)
    }

    /// `diff`: the chance with `b` less that with `a`, its gradient added in.
    fn compare(&self, theta: &[f64], into: &mut Tally, s: usize, (a, b): (&Hand, &Hand), opponent: Option<&Hand>) {
        let with = self.win(theta, into, 1.0, s, b, opponent);
        let without = self.win(theta, into, -1.0, s, a, opponent);
        into.sum += with - without;
        into.hands += 1;
    }

    /// The pairs' part of a gradient held aside.
    fn aside(&self, gradient: &mut [f64]) {
        for i in &self.pairs {
            gradient[*i] = 0.0;
        }
    }

    fn sd(&self, gradient: &[f64]) -> f64 {
        at_least(self.fit.covariance.quadratic(gradient), 0.0).sqrt()
    }

    /// A tally as an estimate in points, 0 ± 0 over no hands.
    fn estimate(&self, t: &Tally) -> Estimate {
        if t.hands == 0 {
            return Estimate { value: 0.0, sd: 0.0 };
        }
        let k = double_of(t.hands);
        let f = 100.0 / k;
        let gradient: Vec<f64> = t.gradient.iter().map(|g| g * f).collect();
        Estimate { value: 100.0 * t.sum / k, sd: self.sd(&gradient) }
    }

    /// A stratum's mean, for the headline over them alike.
    fn mean(t: &Tally) -> (f64, Vec<f64>) {
        if t.hands == 0 {
            return (0.0, t.gradient.clone());
        }
        let k = double_of(t.hands);
        (t.sum / k, t.gradient.iter().map(|g| g / k).collect())
    }

    fn headline(&self, parts: &[(f64, Vec<f64>)]) -> Estimate {
        if parts.is_empty() {
            return Estimate { value: 0.0, sd: 0.0 };
        }
        let n = double_of(parts.len());
        let mut gradient = vec![0.0; self.fit.theta.len()];
        for (_, part) in parts {
            for (g, p) in gradient.iter_mut().zip(part) {
                *g += 100.0 * p / n;
            }
        }
        let sum = parts.iter().fold(0.0, |sum, (mean, _)| sum + mean);
        Estimate { value: 100.0 * sum / n, sd: self.sd(&gradient) }
    }
}

/// `read(bench, fit, trials, strata, pool)`: averaged over hands dealt from the deck as built, each beside its twin with
/// the substitute.
pub fn read(
    bench: &Bench<'_>,
    fit: &Fit,
    trials: &[Trial],
    strata: &[Stratum],
    pool: usize,
) -> Result<VersusResults, Thrown> {
    let swap = bench.swap.as_ref().ok_or_else(|| Thrown::argument("Required value was null."))?;
    let spec = &bench.spec;
    let l = spec.layout();
    let (x, y) = (swap.card, swap.substitute);
    // Every pair here names one of the two cards.
    let names = |c: usize| c == x || c == y;
    let pairs: Vec<usize> = spec
        .pairs
        .iter()
        .enumerate()
        .filter(|(_, p)| names(p.first()) || names(p.second()))
        .map(|(i, _)| l.pair(i))
        .collect();
    let mut reader = Reader { value: HandValue::new(spec), fit, pairs, apart: fit.theta.clone() };
    let mut apart = std::mem::take(&mut reader.apart);
    reader.aside(&mut apart);
    reader.apart = apart;

    let mut sides = Vec::new();
    let (mut alones, mut overalls) = (Vec::new(), Vec::new());
    for stratum in strata.iter().copied() {
        let Some(s) = spec.stratum_index(stratum) else { continue };
        let seed = SEED * 31 + i64::try_from(stratum.ordinal()).expect("six strata");
        let hands = Pool::deal(&bench.decks, stratum, pool, seed)?;
        let (side, alone, overall) = side(bench, &reader, swap, s, &hands)?;
        alones.push(Reader::mean(&alone));
        overalls.push(Reader::mean(&overall));
        sides.push(side);
    }
    let (with_card, with_substitute) = held(trials, strata, swap);
    Ok(VersusResults {
        card: bench.own[x],
        substitute: bench.own[y],
        sides,
        alone: reader.headline(&alones),
        overall: reader.headline(&overalls),
        with_card,
        with_substitute,
        answered: trials.len(),
    })
}

/// One stratum's numbers, and the two tallies the headlines are made of.
fn side(
    bench: &Bench<'_>,
    r: &Reader<'_>,
    swap: &Swap,
    s: usize,
    hands: &Pool,
) -> Result<(VersusSide, Tally, Tally), Thrown> {
    let (x, y) = (swap.card, swap.substitute);
    let theta = &r.fit.theta[..];
    let first = hands.stratum.going_first();
    let (mut alone, mut drawn, mut overall) = (r.none(), r.none(), r.none());
    let (mut with_card, mut with_substitute) = (r.none(), r.none());
    let mut held = 0;
    // Beside each card held with it: everything counted, and the cards on their own.
    let mut beside: std::collections::BTreeMap<usize, (Tally, Tally)> = std::collections::BTreeMap::new();
    for (hand, opponent) in hands.hands.iter().zip(&hands.opponents) {
        let opponent = opponent.as_ref();
        let twin = swap.twin(hand)?;
        with_card.sum += r.win(theta, &mut with_card, 1.0, s, hand, opponent);
        with_substitute.sum += r.win(theta, &mut with_substitute, 1.0, s, &twin, opponent);
        r.compare(theta, &mut overall, s, (hand, &twin), opponent);
        if !hand.has(x) {
            continue;
        }
        held += 1;
        let one = hand.swap(x, y)?;
        if hand.opened(x) > 0 {
            r.compare(&r.apart, &mut alone, s, (hand, &one), opponent);
        }
        if !first && hand.draw() == Some(x) {
            r.compare(&r.apart, &mut drawn, s, (hand, &hand.swap_draw(y)?), opponent);
        }
        for c in hand.cards().iter().copied().filter(|c| *c != x && *c != y) {
            let (both, apart) = beside.entry(c).or_insert_with(|| (r.none(), r.none()));
            r.compare(theta, both, s, (hand, &one), opponent);
            r.compare(&r.apart, apart, s, (hand, &one), opponent);
        }
    }
    (with_card.hands, with_substitute.hands) = (hands.size(), hands.size());
    r.aside(&mut alone.gradient);
    r.aside(&mut drawn.gradient);
    let mut partners: Vec<VersusPartner> = beside
        .into_iter()
        .filter(|(_, (both, _))| both.hands >= MIN_PARTNER_HANDS)
        .map(|(c, (both, mut apart))| {
            r.aside(&mut apart.gradient);
            let gradient = both.gradient.iter().zip(&apart.gradient).map(|(b, a)| b - a).collect();
            let synergy = Tally { sum: both.sum - apart.sum, gradient, hands: both.hands };
            VersusPartner {
                partner: bench.own[c],
                both: r.estimate(&both),
                synergy: r.estimate(&synergy),
                hands: both.hands,
            }
        })
        .collect();
    let telling = |p: &VersusPartner| p.synergy.value.abs() / (p.synergy.sd + 1e-9);
    partners.sort_by(|a, b| telling(b).total_cmp(&telling(a)));
    let side = VersusSide {
        stratum: hands.stratum,
        alone: r.estimate(&alone),
        alone_hands: alone.hands,
        drawn: (!first).then(|| r.estimate(&drawn)),
        drawn_hands: drawn.hands,
        partners,
        overall: r.estimate(&overall),
        with_card: r.estimate(&with_card),
        with_substitute: r.estimate(&with_substitute),
        held_share: double_of(held) / double_of(hands.size()),
    };
    Ok((side, alone, overall))
}
