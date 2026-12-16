//! `core/shootout/model/Reporter.kt`: reads the numbers a person is shown out of a fit (Phase S §2): each card's
//! worth, each pair's, and the real-world win rate, per stratum, in points of win chance and averaged over hands
//! dealt as a real shuffle would.
//!
//! A card's worth is a contrast: the hand as dealt against the same hand with that copy given up for whatever the
//! rest of the deck would have dealt instead. Going second a card has two numbers, in the opening five and as the
//! turn's draw, each read only off the hands it stands in that way.
//!
//! Parity lane: `shootout-report`.

use crate::shootout::math::logistic::Logistic;
use crate::shootout::{Thrown, double};

use super::decks::{Decks, Pool};
use super::fitter::Fit;
use super::hand::Hand;
use super::hand_value::HandValue;
use super::model_spec::ModelSpec;
use super::ratings::{CardRating, Contrast, Estimate, PairRating, Ratings, Target};
use super::trial::{Stratum, Trial};

/// `Change`: one copy of `from` made a copy of `to`; none on either side is "any other card alike".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// The card given up, or any other card alike.
    pub from: Option<usize>,
    /// The card it becomes, or any other card alike.
    pub to: Option<usize>,
}

/// `Move`: the copies a change moves, the card given up, the card it becomes and the weight per held copy.
struct Move {
    from: usize,
    to: usize,
    weight: f64,
}

/// `Reporter`.
#[derive(Debug, Clone)]
pub struct Reporter<'a> {
    spec: &'a ModelSpec,
    decks: Decks,
    pools: Vec<(Stratum, Pool)>,
    value: HandValue<'a>,
}

impl<'a> Reporter<'a> {
    /// `Reporter(spec, decks, poolSize, seed)`: each stratum's pool dealt from `seed * 31 + its ordinal`, wrapping as a
    /// `Long`. Kotlin's defaults are 400 hands and seed 1.
    pub fn new(spec: &'a ModelSpec, decks: Decks, pool_size: usize, seed: i64) -> Result<Self, Thrown> {
        let mut pools = Vec::with_capacity(spec.strata.len());
        for stratum in &spec.strata {
            let ordinal = i64::try_from(stratum.ordinal()).expect("six strata");
            let pool = Pool::deal(&decks, *stratum, pool_size, seed.wrapping_mul(31).wrapping_add(ordinal))?;
            pools.push((*stratum, pool));
        }
        Ok(Self { spec, decks, pools, value: HandValue::new(spec) })
    }

    /// `pools`: the hands each stratum's numbers are averaged over, in the strata's order.
    pub fn pools(&self) -> &[(Stratum, Pool)] {
        &self.pools
    }

    fn pool(&self, stratum: Stratum) -> Result<&Pool, Thrown> {
        self.pools
            .iter()
            .find(|(s, _)| *s == stratum)
            .map(|(_, p)| p)
            .ok_or_else(|| Thrown::no_such_element(format!("Key {} is missing in the map.", stratum.name())))
    }

    /// `drawShare`: the chance each card is in the opening five, per stratum.
    pub fn draw_share(&self, stratum: Stratum) -> Result<Vec<f64>, Thrown> {
        Ok(self.decks.own(stratum)?.draw_share(Hand::OPENING))
    }

    /// `drawnShare`: the chance each card is the turn's draw, going second; zero for every card going first.
    pub fn drawn_share(&self, stratum: Stratum) -> Result<Vec<f64>, Thrown> {
        if stratum.going_first() { Ok(vec![0.0; self.spec.cards]) } else { Ok(self.decks.own(stratum)?.drawn_share()) }
    }

    /// `bothShare`: the chance a hand holds both cards of pair number `p` by your turn.
    pub fn both_share(&self, stratum: Stratum, p: usize) -> Result<f64, Thrown> {
        let pair = self.spec.pairs[p];
        let n = i32::try_from(stratum.hand_size()).expect("five or six");
        Ok(self.decks.own(stratum)?.both_share(pair.first(), pair.second(), n))
    }

    /// `contrasts(theta)`: every reported number at `theta`, each with its gradient, stratum after stratum.
    pub fn contrasts(&self, theta: &[f64]) -> Result<Vec<Contrast>, Thrown> {
        let mut out = Vec::new();
        for stratum in &self.spec.strata {
            out.extend(self.contrasts_in(theta, *stratum)?);
        }
        Ok(out)
    }

    /// `contrasts(theta, stratum)`: the reported numbers of one stratum at `theta`.
    #[allow(clippy::too_many_lines)] // Kotlin's one function, kept whole so the two read side by side.
    pub fn contrasts_in(&self, theta: &[f64], stratum: Stratum) -> Result<Vec<Contrast>, Thrown> {
        let spec = self.spec;
        let s = spec.stratum_index(stratum);
        let pool = self.pool(stratum)?;
        let s = s.expect("a pool is dealt for each stratum the model holds");
        let deck = self.decks.own(stratum)?;
        let layout = spec.layout();
        let n = layout.size;
        let mut card_value = vec![0.0; spec.cards];
        let mut card_grad = vec![vec![0.0; n]; spec.cards];
        let mut card_held = vec![0_i32; spec.cards];
        let mut drawn_value = vec![0.0; spec.cards];
        let mut drawn_grad = vec![vec![0.0; n]; spec.cards];
        let mut drawn_held = vec![0_i32; spec.cards];
        let mut pair_value = vec![0.0; spec.pairs.len()];
        let mut pair_grad = vec![vec![0.0; n]; spec.pairs.len()];
        let mut pair_held = vec![0_i32; spec.pairs.len()];
        let mut win_value = 0.0;
        let mut win_grad = vec![0.0; n];

        for i in 0..pool.size() {
            let hand = &pool.hands[i];
            let opp = pool.opponents[i].as_ref();
            let eta = self.value.of(theta, s, hand, opp);
            let w0 = Logistic::of(eta);
            let slope0 = Logistic::slope(eta);
            win_value += w0;
            self.value.add_features(&mut win_grad, slope0, s, hand, opp);

            let rest = deck.rest(hand);
            let rest_size = double(rest.iter().fold(0_i32, |sum, r| sum.wrapping_add(*r)));
            // E over the card the deck would have dealt instead of the one `other` gives up.
            let contrast = |grad: &mut [f64], other: &dyn Fn(usize) -> Hand| -> f64 {
                let mut replaced = 0.0;
                let mut slope_sum = 0.0;
                for x in 0..rest.len() {
                    if rest[x] == 0 {
                        continue;
                    }
                    let q = double(rest[x]) / rest_size;
                    let h = other(x);
                    let eta_x = self.value.swapped(theta, s, hand, eta, &h);
                    replaced += q * Logistic::of(eta_x);
                    let sx = q * Logistic::slope(eta_x);
                    slope_sum += sx;
                    self.value.add_swap_features(grad, -sx, s, hand, &h);
                }
                self.value.add_features(grad, slope0 - slope_sum, s, hand, opp);
                w0 - replaced
            };
            // A card in the opening five, and the turn's draw, are rated apart.
            for c in hand.cards() {
                let c = *c;
                if hand.opened(c) == 0 {
                    continue;
                }
                card_value[c] += contrast(&mut card_grad[c], &|x| hand.swap(c, x).expect("a card held"));
                card_held[c] += 1;
            }
            if let Some(d) = hand.draw()
                && !stratum.going_first()
            {
                drawn_value[d] += contrast(&mut drawn_grad[d], &|x| hand.swap_draw(x).expect("a draw"));
                drawn_held[d] += 1;
            }
            for (p, pair) in spec.pairs.iter().enumerate() {
                if !(hand.has(pair.first()) && hand.has(pair.second())) {
                    continue;
                }
                let bonus = theta[layout.pair(p)];
                let slope_without = Logistic::slope(eta - bonus);
                pair_value[p] += w0 - Logistic::of(eta - bonus);
                self.value.add_features(&mut pair_grad[p], slope0 - slope_without, s, hand, opp);
                pair_grad[p][layout.pair(p)] += slope_without;
                pair_held[p] += 1;
            }
        }

        let mut out = Vec::with_capacity(spec.cards + spec.pairs.len() + 1);
        for (c, grad) in card_grad.into_iter().enumerate() {
            let k = card_held[c];
            out.push(Contrast {
                target: Target::Card { card: c, stratum },
                value: points(card_value[c], k),
                gradient: scaled(grad, k),
            });
        }
        if !stratum.going_first() {
            for (c, grad) in drawn_grad.into_iter().enumerate() {
                let k = drawn_held[c];
                out.push(Contrast {
                    target: Target::Drawn { card: c, stratum },
                    value: points(drawn_value[c], k),
                    gradient: scaled(grad, k),
                });
            }
        }
        for (p, grad) in pair_grad.into_iter().enumerate() {
            let k = pair_held[p];
            out.push(Contrast {
                target: Target::Pair { pair: p, stratum },
                value: points(pair_value[p], k),
                gradient: scaled(grad, k),
            });
        }
        let k = i32::try_from(pool.size()).expect("an Int");
        out.push(Contrast {
            target: Target::WinRate { stratum },
            value: points(win_value, k),
            gradient: scaled(win_grad, k),
        });
        Ok(out)
    }

    /// `nextCopy`: the next copy's worth per card, the stratum's win rate with one more copy of the card in the place
    /// of a copy of any other card alike, less the win rate as it is.
    pub fn next_copy(&self, theta: &[f64], stratum: Stratum) -> Result<Vec<Contrast>, Thrown> {
        let changes: Vec<Change> = (0..self.spec.cards).map(|it| Change { from: None, to: Some(it) }).collect();
        self.variants(theta, stratum, &changes)
    }

    /// `variants`: what-if, the stratum's win rate with one copy of `from` made a copy of `to`, less as it is, read on
    /// the pool's own hands.
    pub fn variants(&self, theta: &[f64], stratum: Stratum, changes: &[Change]) -> Result<Vec<Contrast>, Thrown> {
        let spec = self.spec;
        let s = spec.stratum_index(stratum);
        let pool = self.pool(stratum)?;
        let s = s.expect("a pool is dealt for each stratum the model holds");
        let deck = self.decks.own(stratum)?;
        let n = spec.layout().size;
        // Each change as the copies it moves.
        let moves: Vec<Vec<Move>> = changes
            .iter()
            .map(|ch| match (ch.from, ch.to) {
                (Some(from), Some(to)) => {
                    if from == to || deck.get(from) == 0 {
                        Vec::new()
                    } else {
                        vec![Move { from, to, weight: 1.0 / double(deck.get(from)) }]
                    }
                }
                (None, Some(to)) => {
                    let others = deck.size() - deck.get(to);
                    (0..spec.cards)
                        .filter(|it| *it != to && deck.get(*it) > 0)
                        .map(|it| Move { from: it, to, weight: 1.0 / double(others) })
                        .collect()
                }
                (Some(from), None) => {
                    let others = deck.size() - deck.get(from);
                    if deck.get(from) == 0 || others == 0 {
                        Vec::new()
                    } else {
                        (0..spec.cards)
                            .filter(|it| *it != from && deck.get(*it) > 0)
                            .map(|y| Move {
                                from,
                                to: y,
                                weight: double(deck.get(y)) / double(others) / double(deck.get(from)),
                            })
                            .collect()
                    }
                }
                (None, None) => Vec::new(),
            })
            .collect();
        let mut sums = vec![0.0; changes.len()];
        let mut grads = vec![vec![0.0; n]; changes.len()];
        for i in 0..pool.size() {
            let hand = &pool.hands[i];
            let opp = pool.opponents[i].as_ref();
            let eta = self.value.of(theta, s, hand, opp);
            let w0 = Logistic::of(eta);
            let slope0 = Logistic::slope(eta);
            let mut add = |j: usize, w: f64, h: &Hand| {
                let eta_x = self.value.swapped(theta, s, hand, eta, h);
                let slope_x = Logistic::slope(eta_x);
                sums[j] += w * (Logistic::of(eta_x) - w0);
                // d(σ(ηx) − σ(η)) = (σ'(ηx) − σ'(η))·∇η + σ'(ηx)·(∇ηx − ∇η)
                self.value.add_features(&mut grads[j], w * (slope_x - slope0), s, hand, opp);
                self.value.add_swap_features(&mut grads[j], w * slope_x, s, hand, h);
            };
            for (j, list) in moves.iter().enumerate() {
                for m in list {
                    if !hand.has(m.from) {
                        continue;
                    }
                    let opened = hand.opened(m.from);
                    if opened > 0 {
                        add(j, double(opened) * m.weight, &hand.swap(m.from, m.to).expect("a card held"));
                    }
                    if hand.draw() == Some(m.from) {
                        add(j, m.weight, &hand.swap_draw(m.to).expect("a draw"));
                    }
                }
            }
        }
        let k = i32::try_from(pool.size()).expect("an Int");
        Ok(changes
            .iter()
            .zip(sums)
            .zip(grads)
            .map(|((ch, sum), grad)| {
                let target = match (ch.from, ch.to) {
                    (None, Some(to)) => Target::Next { card: to, stratum },
                    (from, to) => Target::Variant { from, to, stratum },
                };
                Contrast { target, value: points(sum, k), gradient: scaled(grad, k) }
            })
            .collect())
    }

    /// `ratings`: every number with its range under `fit`; `trials` count the trials behind each pair.
    pub fn ratings(&self, fit: &Fit, trials: &[Trial]) -> Result<Ratings, Thrown> {
        let all = self.contrasts(&fit.theta)?;
        let (mut cards, mut pairs, mut drawn, mut rates) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut shares = Vec::new();
        let mut drawn_shares = Vec::new();
        for stratum in &self.spec.strata {
            shares.push((*stratum, self.draw_share(*stratum)?));
        }
        for stratum in &self.spec.strata {
            drawn_shares.push((*stratum, self.drawn_share(*stratum)?));
        }
        let share_of = |list: &[(Stratum, Vec<f64>)], stratum: Stratum, card: usize| {
            list.iter().find(|(s, _)| *s == stratum).map(|(_, v)| v[card]).expect("each stratum's shares")
        };
        for c in all {
            let estimate = Estimate { value: c.value, sd: c.sd(fit) };
            match c.target {
                Target::Card { card, stratum } => {
                    cards.push(CardRating { card, stratum, estimate, draw_share: share_of(&shares, stratum, card) });
                }
                Target::Drawn { card, stratum } => {
                    drawn.push(CardRating {
                        card,
                        stratum,
                        estimate,
                        draw_share: share_of(&drawn_shares, stratum, card),
                    });
                }
                Target::Pair { pair, stratum } => {
                    let backed_by = self.backing(trials, pair, stratum);
                    pairs.push(PairRating { pair: self.spec.pairs[pair], stratum, estimate, backed_by });
                }
                Target::WinRate { stratum } => {
                    // `LinkedHashMap.set`: a stratum met again keeps its first place.
                    match rates.iter_mut().find(|(s, _)| *s == stratum) {
                        Some(rate) => rate.1 = estimate,
                        None => rates.push((stratum, estimate)),
                    }
                }
                Target::Next { .. } | Target::Variant { .. } => {}
            }
        }
        Ok(Ratings { cards, pairs, win_rates: rates, drawn })
    }

    /// `backing`: how many trials of the stratum showed a hand holding both of pair number `p`.
    fn backing(&self, trials: &[Trial], p: usize, stratum: Stratum) -> usize {
        let pair = self.spec.pairs[p];
        let holds = |h: &Hand| h.has(pair.first()) && h.has(pair.second());
        trials
            .iter()
            .filter(|tr| {
                tr.stratum() == stratum
                    && match tr {
                        Trial::Rated(t) => holds(&t.hand),
                        Trial::Compared(t) => holds(&t.left) || holds(&t.right),
                    }
            })
            .count()
    }
}

/// `points`: a mean over `k` hands, in points; nothing held is nothing known, reported as 0.
fn points(sum: f64, k: i32) -> f64 {
    if k == 0 { 0.0 } else { 100.0 * sum / double(k) }
}

/// `scaled`: a gradient summed over `k` hands as a mean, in points.
fn scaled(mut g: Vec<f64>, k: i32) -> Vec<f64> {
    if k == 0 {
        return vec![0.0; g.len()];
    }
    let f = 100.0 / double(k);
    for x in &mut g {
        *x *= f;
    }
    g
}
