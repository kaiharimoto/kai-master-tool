//! `core/shootout/model/HandRates.kt`: win rates over chosen sets of real hands (Phase S, S4.2): a stratum's hands
//! sorted into opening patterns, read with the same model the same way [`super::reporter::Reporter`] reads a
//! stratum's win rate. Each rate's range counts two doubts: the fit's, by the delta method, and the pool's own.
//!
//! Kotlin sorts the hands into `java.util.HashMap`s keyed by the patterns' names (`HandRates.kt:43`) and answers in
//! that map's order: by bucket, not by when a pattern was first met. [`hash_order`] puts them in that order, the
//! map's growth followed step by step; nine or more names in one bucket of a table of 64 or more, which the JDK turns
//! into a tree, is the one order it does not follow.
//!
//! Parity lane: `shootout-report`.

use crate::shootout::math::logistic::Logistic;
use crate::shootout::{Thrown, at_least, double};

use super::decks::Pool;
use super::fitter::Fit;
use super::hand::Hand;
use super::hand_value::HandValue;
use super::model_spec::ModelSpec;
use super::ratings::Estimate;
use super::trial::Stratum;

/// `POINTS`.
const POINTS: f64 = 100.0;

/// `Rate`: one rate in points of win chance over `hands` of the pool's hands: the sum of their win chances (in
/// points), of their squares, and of each hand's gradient, not yet divided.
#[derive(Debug, Clone, PartialEq)]
pub struct Rate {
    /// How many hands.
    pub hands: i32,
    /// Their win chances, summed.
    pub sum: f64,
    /// Their squares, summed.
    pub sum_sq: f64,
    /// Their gradients, summed.
    pub gradient: Vec<f64>,
}

impl Rate {
    /// `value`: the mean win chance, 0 over no hands.
    pub fn value(&self) -> f64 {
        if self.hands == 0 { 0.0 } else { self.sum / double(self.hands) }
    }

    /// `sampling`: the pool's own doubt of the value, as a variance.
    pub fn sampling(&self) -> f64 {
        if self.hands < 2 {
            return 0.0;
        }
        let n = double(self.hands);
        at_least((self.sum_sq - self.sum * self.sum / n) / double(self.hands - 1), 0.0) / n
    }

    /// `meanGradient`: what the value moves by with each parameter.
    pub fn mean_gradient(&self) -> Vec<f64> {
        self.gradient.iter().map(|g| if self.hands == 0 { 0.0 } else { g / double(self.hands) }).collect()
    }

    /// `estimate`: the value with its range under `fit`, the pool's doubt counted.
    pub fn estimate(&self, fit: &Fit) -> Estimate {
        let sd = at_least(fit.covariance.quadratic(&self.mean_gradient()) + self.sampling(), 0.0).sqrt();
        Estimate { value: self.value(), sd }
    }

    /// `minus`: the hands here but not in `part`.
    #[must_use]
    pub fn minus(&self, part: &Self) -> Self {
        Self {
            hands: self.hands - part.hands,
            sum: self.sum - part.sum,
            sum_sq: self.sum_sq - part.sum_sq,
            gradient: self.gradient.iter().zip(&part.gradient).map(|(a, b)| a - b).collect(),
        }
    }
}

/// `HandRates`.
#[derive(Debug, Clone)]
pub struct HandRates<'a> {
    spec: &'a ModelSpec,
    value: HandValue<'a>,
}

impl<'a> HandRates<'a> {
    /// `ALL`: the key every hand is counted under, the pool's whole rate.
    pub const ALL: &'static str = "";

    /// `HandRates(spec)`.
    pub fn new(spec: &'a ModelSpec) -> Self {
        Self { spec, value: HandValue::new(spec) }
    }

    /// `sorted`: the hands of `pool` read in `stratum` under `theta`, each counted in the rate of every pattern
    /// `classify` names for it (once, however often it names it: B36), and in [`HandRates::ALL`]. The rates come in the order of
    /// Kotlin's `HashMap` of their names. Kotlin throws reading a hand in a stratum the model does not hold.
    pub fn sorted(
        &self,
        theta: &[f64],
        stratum: Stratum,
        pool: &Pool,
        classify: &dyn Fn(&Hand, Option<&Hand>) -> Vec<String>,
    ) -> Result<Vec<(String, Rate)>, Thrown> {
        let n = self.spec.layout().size;
        let mut keys: Vec<String> = Vec::new();
        let mut rates: Vec<Rate> = Vec::new();
        let mut add = |key: &str, w: f64, slope: f64, hand: &Hand, opp: Option<&Hand>, s: usize| {
            let at = if let Some(at) = keys.iter().position(|k| k == key) {
                at
            } else {
                keys.push(key.to_string());
                rates.push(Rate { hands: 0, sum: 0.0, sum_sq: 0.0, gradient: vec![0.0; n] });
                keys.len() - 1
            };
            let rate = &mut rates[at];
            rate.hands = rate.hands.wrapping_add(1);
            rate.sum += w;
            rate.sum_sq += w * w;
            self.value.add_features(&mut rate.gradient, slope, s, hand, opp);
        };
        for i in 0..pool.size() {
            let s = self
                .spec
                .stratum_index(stratum)
                .ok_or_else(|| Thrown::index(format!("{} is not held", stratum.name())))?;
            let hand = &pool.hands[i];
            let opp = pool.opponents[i].as_ref();
            let eta = self.value.of(theta, s, hand, opp);
            let w = POINTS * Logistic::of(eta);
            let slope = POINTS * Logistic::slope(eta);
            add(Self::ALL, w, slope, hand, opp, s);
            let named = classify(hand, opp);
            for (i, key) in named.iter().enumerate() {
                if key != Self::ALL && !named[..i].contains(key) {
                    add(key, w, slope, hand, opp, s);
                }
            }
        }
        let order = hash_order(&keys);
        let mut out: Vec<(String, Rate)> = Vec::with_capacity(keys.len());
        for at in order {
            out.push((keys[at].clone(), rates[at].clone()));
        }
        Ok(out)
    }

    /// `all`: the win rate over every hand of `pool` in `stratum` under `theta`. Kotlin's `getValue` throws for a pool
    /// with no hands.
    pub fn all(&self, theta: &[f64], stratum: Stratum, pool: &Pool) -> Result<Rate, Thrown> {
        let rates = self.sorted(theta, stratum, pool, &|_, _| Vec::new())?;
        rates
            .into_iter()
            .find(|(k, _)| k == Self::ALL)
            .map(|(_, r)| r)
            .ok_or_else(|| Thrown::no_such_element("Key  is missing in the map."))
    }

    /// `difference`: a difference of two rates read under one fit, `a` less `b`, with its range: the fit's doubt by the
    /// two gradients' difference, and the pools' doubts added, read apart or `nested` when `b`'s hands hold `a`'s.
    pub fn difference(a: &Rate, b: &Rate, fit: &Fit, nested: bool) -> Estimate {
        let ga = a.mean_gradient();
        let gb = b.mean_gradient();
        let g: Vec<f64> = ga.iter().zip(&gb).map(|(x, y)| x - y).collect();
        let sampling = if nested {
            // b = share·a + (1 − share)·rest, so a − b = (1 − share)(a − rest), the two read apart.
            let share = if b.hands == 0 { 0.0 } else { double(a.hands) / double(b.hands) };
            let rest = b.minus(a);
            (1.0 - share) * (1.0 - share) * (a.sampling() + rest.sampling())
        } else {
            a.sampling() + b.sampling()
        };
        let sd = at_least(fit.covariance.quadratic(&g) + sampling, 0.0).sqrt();
        Estimate { value: a.value() - b.value(), sd }
    }
}

/// `String.hashCode`: each UTF-16 unit added to 31 times the hash, wrapping.
fn string_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0_i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

/// The order a `java.util.HashMap<String, …>` made with no size, filled with `keys` in turn, iterates them, as
/// places in `keys`: by bucket, a bucket's keys in the order they came. The table starts at 16, doubles past three
/// quarters full, and doubles too when a bucket of a table under 64 reaches nine keys; a resize keeps each bucket's
/// order.
fn hash_order(keys: &[String]) -> Vec<usize> {
    let spread = |key: &str| {
        let h = string_hash(key);
        h ^ ((h.cast_unsigned() >> 16).cast_signed())
    };
    let slot = |at: usize, capacity: usize| {
        usize::try_from(spread(&keys[at]).cast_unsigned()).expect("32 bits") & (capacity - 1)
    };
    let mut capacity = 16_usize;
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); capacity];
    let resize = |buckets: &mut Vec<Vec<usize>>, capacity: &mut usize| {
        *capacity *= 2;
        let mut grown: Vec<Vec<usize>> = vec![Vec::new(); *capacity];
        for at in buckets.iter().flatten() {
            grown[slot(*at, *capacity)].push(*at);
        }
        *buckets = grown;
    };
    for at in 0..keys.len() {
        let bucket = slot(at, capacity);
        let before = buckets[bucket].len();
        buckets[bucket].push(at);
        if before >= 8 && capacity < 64 {
            resize(&mut buckets, &mut capacity);
        }
        if at + 1 > capacity / 4 * 3 {
            resize(&mut buckets, &mut capacity);
        }
    }
    buckets.into_iter().flatten().collect()
}
