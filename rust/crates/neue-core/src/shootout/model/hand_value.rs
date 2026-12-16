//! `core/shootout/model/HandValue.kt`: a hand's value (Phase S §2) as log-odds of a win ([`HandValue`]), and the
//! parameters one hand's value reads ([`Sparse`]).
//!
//! The value is the stratum's starting point; each card in the opening five, its worth plus its stratum's deviation,
//! times its copies' worth; going second, the turn's draw by its own worth as the draw, times what one more copy adds;
//! each named pair held; less each of the opponent's cards held. A hand of six that does not name its draw is read as
//! each of its cards the draw by its share of the hand. Linear in the parameters.
//!
//! Parity lane: `shootout-hands`.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::shootout::double;

use super::hand::Hand;
use super::model_spec::ModelSpec;

/// `Sparse`: the parameters one hand's value reads and how much of each, sorted by parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct Sparse {
    /// The parameters, ascending.
    pub index: Vec<usize>,
    /// How much of each.
    pub value: Vec<f64>,
}

impl Sparse {
    /// `dot`: the value these features give under `theta`.
    pub fn dot(&self, theta: &[f64]) -> f64 {
        let mut s = 0.0;
        for i in 0..self.index.len() {
            s += self.value[i] * theta[self.index[i]];
        }
        s
    }

    /// `minus`: these features less `other`'s; a parameter whose difference is zero is left out.
    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        let (mut idx, mut v) = (Vec::new(), Vec::new());
        let (mut i, mut j) = (0, 0);
        while i < self.index.len() || j < other.index.len() {
            let a = if i < self.index.len() { self.index[i] } else { usize::MAX };
            let b = if j < other.index.len() { other.index[j] } else { usize::MAX };
            let (at, x) = match a.cmp(&b) {
                Ordering::Less => {
                    i += 1;
                    (a, self.value[i - 1])
                }
                Ordering::Greater => {
                    j += 1;
                    (b, -other.value[j - 1])
                }
                Ordering::Equal => {
                    i += 1;
                    j += 1;
                    (a, self.value[i - 1] - other.value[j - 1])
                }
            };
            if x != 0.0 {
                idx.push(at);
                v.push(x);
            }
        }
        Self { index: idx, value: v }
    }
}

/// `HandValue`: a hand's value under a [`ModelSpec`].
#[derive(Debug, Clone)]
pub struct HandValue<'a> {
    spec: &'a ModelSpec,
    has_deviations: bool,
    second: Vec<bool>,
}

impl<'a> HandValue<'a> {
    /// `HandValue(spec)`.
    pub fn new(spec: &'a ModelSpec) -> Self {
        let has_deviations = spec.layout().deviations_per_card > 0;
        let second = spec.strata.iter().map(|s| !s.going_first()).collect();
        Self { spec, has_deviations, second }
    }

    /// `of`: the value of `hand` against `opponent` in stratum number `s` under `theta`.
    pub fn of(&self, theta: &[f64], s: usize, hand: &Hand, opponent: Option<&Hand>) -> f64 {
        let layout = self.spec.layout();
        let mut v = theta[layout.intercept(s)] + self.own(theta, s, hand);
        if let Some(opponent) = opponent {
            for o in opponent.cards() {
                v -= self.spec.copies(opponent.get(*o)) * theta[layout.opponent(*o)];
            }
        }
        v
    }

    /// `addFeatures`: adds `scale` times the value's gradient into `target`.
    pub fn add_features(&self, target: &mut [f64], scale: f64, s: usize, hand: &Hand, opponent: Option<&Hand>) {
        let layout = self.spec.layout();
        target[layout.intercept(s)] += scale;
        self.walk(s, hand, &mut |i, x| target[i] += scale * x);
        if let Some(opponent) = opponent {
            for o in opponent.cards() {
                target[layout.opponent(*o)] -= scale * self.spec.copies(opponent.get(*o));
            }
        }
    }

    /// `swapped`: the value of `other` — `hand` with one card changed, against the same opponent — from the hand's own
    /// value `base`, reading only your own cards.
    pub fn swapped(&self, theta: &[f64], s: usize, hand: &Hand, base: f64, other: &Hand) -> f64 {
        if other == hand { base } else { base + self.own(theta, s, other) - self.own(theta, s, hand) }
    }

    /// `addSwapFeatures`: adds `scale` times what [`HandValue::swapped`] changes in the features into `target`.
    pub fn add_swap_features(&self, target: &mut [f64], scale: f64, s: usize, hand: &Hand, other: &Hand) {
        if other == hand {
            return;
        }
        self.walk(s, other, &mut |i, x| target[i] += scale * x);
        self.walk(s, hand, &mut |i, x| target[i] -= scale * x);
    }

    /// `own`: your own cards' part of the value: the five, the draw and the pairs.
    fn own(&self, theta: &[f64], s: usize, hand: &Hand) -> f64 {
        let mut v = 0.0;
        self.walk(s, hand, &mut |i, x| v += x * theta[i]);
        v
    }

    /// `walk`: each parameter your cards read and how much, perhaps more than once: the draw named, none (going
    /// first, or five cards), or — a hand of six going second that does not name it — each card the draw by its share.
    fn walk(&self, s: usize, hand: &Hand, emit: &mut dyn FnMut(usize, f64)) {
        if !self.second[s] || hand.size() <= Hand::OPENING {
            self.reading(s, hand, None, 1.0, emit);
        } else if let Some(draw) = hand.draw() {
            self.reading(s, hand, Some(draw), 1.0, emit);
        } else {
            for d in hand.cards() {
                self.reading(s, hand, Some(*d), double(hand.get(*d)) / double(hand.size()), emit);
            }
        }
    }

    /// `reading`: the parameters read when `draw` is the turn's draw, weighted `w`.
    fn reading(&self, s: usize, hand: &Hand, draw: Option<usize>, w: f64, emit: &mut dyn FnMut(usize, f64)) {
        let (spec, layout) = (self.spec, self.spec.layout());
        for c in hand.cards() {
            let opened = hand.get(*c) - i32::from(Some(*c) == draw);
            if opened == 0 {
                continue;
            }
            let x = w * spec.copies(opened);
            emit(layout.card(*c), x);
            if self.has_deviations {
                emit(layout.deviation(*c, s), x);
            }
        }
        if let Some(draw) = draw {
            let before = hand.get(draw) - 1;
            let drawn = layout.drawn(draw).expect("a stratum goes second");
            emit(drawn, w * (spec.copies(before + 1) - spec.copies(before)));
        }
        // A pair is both cards in hand by your turn, the draw too: drawing the second piece still makes the combo.
        for (p, pair) in spec.pairs.iter().enumerate() {
            if hand.has(pair.first()) && hand.has(pair.second()) {
                emit(layout.pair(p), w);
            }
        }
    }

    /// `features`: the value's features, sorted by parameter, as `judge` reads the hand: a judge other than the
    /// reference adds its own reading of each card held, and a hand of an older plan its plan's offset and reading.
    pub fn features(&self, s: usize, hand: &Hand, opponent: Option<&Hand>, judge: i32, plan: i32) -> Sparse {
        let (spec, layout) = (self.spec, self.spec.layout());
        let mut at: BTreeMap<usize, f64> = BTreeMap::new();
        let mut add = |i: usize, x: f64| *at.entry(i).or_insert(0.0) += x;
        self.walk(s, hand, &mut |i, x| add(i, x));
        if let Some(opponent) = opponent {
            for o in opponent.cards() {
                add(layout.opponent(*o), -spec.copies(opponent.get(*o)));
            }
        }
        add(layout.intercept(s), 1.0);
        if judge > 0 {
            let judge = usize::try_from(judge).expect("above 0");
            for c in hand.cards() {
                add(layout.judge_card(judge, *c).expect("not the reference"), spec.copies(hand.get(*c)));
            }
        }
        // A hand of an older plan: its plan's offset, and its own reading of each card the plan changed.
        if let Ok(plan) = usize::try_from(plan) {
            add(layout.plan_intercept(plan), 1.0);
            for c in hand.cards() {
                let card = i32::try_from(*c).expect("a card of an Int array");
                if let Some(i) = layout.plan_card(plan, card) {
                    add(i, spec.copies(hand.get(*c)));
                }
            }
        }
        let (index, value) = at.into_iter().filter(|(_, x)| *x != 0.0).unzip();
        Sparse { index, value }
    }
}
