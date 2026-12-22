//! `core/ai/meta/FieldProfile.kt`: what the field interrupts with, and what it sides: per strategy, weighted as its share is,
//! the Main Deck's hand traps and negates, the chance it opens one and two of them, and its Side Deck. Products and quotients
//! are in Kotlin's order.
//!
//! Parity lanes: `mapper-compare` ([`at_least`]) and `field-strategies`.

use crate::ai::meta::field_builder::{Cards, FieldCluster, Weigh};
use crate::kotlin::java_hash_map::JavaHashMap;
use crate::model::card::CardId;
use crate::model::card_identity;
use crate::search::effect_kinds::{self, EffectKind};

/// `CardCopies`: a card across lists: the weighted share of lists playing it, and its mean copies where it is played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardCopies {
    /// `card`.
    pub card: CardId,
    /// `share`, 0 to 1.
    pub share: f64,
    /// `mean`.
    pub mean: f64,
}

/// `Opens`: the chance of opening at least one, and at least two, interruptions in five cards and in six.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Opens {
    /// `one5`.
    pub one5: f64,
    /// `two5`.
    pub two5: f64,
    /// `one6`.
    pub one6: f64,
    /// `two6`.
    pub two6: f64,
}

/// `StrategyProfile`: one strategy's interaction and Side Deck.
#[derive(Debug, Clone, PartialEq)]
pub struct StrategyProfile {
    /// `name`.
    pub name: String,
    /// `share`, in percent.
    pub share: i32,
    /// `lists`.
    pub lists: usize,
    /// `handTraps`.
    pub hand_traps: Vec<CardCopies>,
    /// `negates`.
    pub negates: Vec<CardCopies>,
    /// `opens`.
    pub opens: Opens,
    /// `side`.
    pub side: Vec<CardCopies>,
}

/// `FieldProfile`: the strategies, and the field's chance of opening interruptions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldProfile {
    /// `strategies`.
    pub strategies: Vec<StrategyProfile>,
    /// `field`.
    pub field: Opens,
}

impl FieldProfile {
    /// `interaction()`: the field's hand traps and negates, weighted by share, the most common first.
    #[must_use]
    pub fn interaction(&self) -> Vec<CardCopies> {
        merge(self.strategies.iter().map(|s| {
            let mut both: Vec<CardCopies> = Vec::new();
            for c in s.hand_traps.iter().chain(&s.negates) {
                if !both.iter().any(|had| had.card == c.card) {
                    both.push(*c);
                }
            }
            (f64::from(s.share), both)
        }))
    }

    /// `sided()`: the field's side cards, weighted by share.
    #[must_use]
    pub fn sided(&self) -> Vec<CardCopies> {
        merge(self.strategies.iter().map(|s| (f64::from(s.share), s.side.clone())))
    }
}

/// A sum for each card, in `java.util.HashMap`'s order, which breaks a tie.
type Sums = JavaHashMap<i32, f64>;

fn add(sums: &mut Sums, card: i32, more: f64) {
    let sum = sums.get(card).copied().unwrap_or(0.0) + more;
    sums.put(card, sum);
}

fn merge(parts: impl Iterator<Item = (f64, Vec<CardCopies>)>) -> Vec<CardCopies> {
    let parts: Vec<(f64, Vec<CardCopies>)> = parts.collect();
    let total: f64 = parts.iter().map(|(w, _)| w).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let (mut share, mut copies) = (Sums::new(), Sums::new());
    for (w, list) in &parts {
        for c in list {
            add(&mut share, c.card.0, w / total * c.share);
            add(&mut copies, c.card.0, w / total * c.share * c.mean);
        }
    }
    let one = |(card, s): &(i32, f64)| CardCopies {
        card: CardId(*card),
        share: *s,
        mean: if *s > 0.0 { copies.get(*card).expect("as many") / s } else { 0.0 },
    };
    let mut out: Vec<CardCopies> = share.iter().map(one).collect();
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out
}

/// `FieldProfiles.of`: each strategy's profile and the field's chance of opening interruptions, by their shares.
pub fn of(clusters: &[FieldCluster], cards: Cards, weigh: Weigh) -> FieldProfile {
    let strategies: Vec<StrategyProfile> = clusters.iter().map(|c| profile(c, cards, weigh)).collect();
    let total = f64::from(strategies.iter().map(|s| s.share).sum::<i32>());
    let sum =
        |part: fn(&Opens) -> f64| strategies.iter().map(|s| f64::from(s.share) / total * part(&s.opens)).sum::<f64>();
    let field = if total == 0.0 {
        Opens::default()
    } else {
        Opens { one5: sum(|o| o.one5), two5: sum(|o| o.two5), one6: sum(|o| o.one6), two6: sum(|o| o.two6) }
    };
    FieldProfile { strategies, field }
}

/// `FieldProfiles.profile`.
fn profile(cluster: &FieldCluster, cards: Cards, weigh: Weigh) -> StrategyProfile {
    let lists = &cluster.decks;
    let size = |n: usize| i32::try_from(n).expect("a deck");
    let weights: Vec<f64> = lists.iter().map(|d| weigh(d).max(0.0)).collect();
    let sum: f64 = weights.iter().sum();
    let (total, w) =
        if sum > 0.0 { (sum, weights) } else { (f64::from(size(lists.len())).max(1.0), vec![1.0; lists.len()]) };
    let is = |id: CardId, kind: EffectKind| cards(id).is_some_and(|c| effect_kinds::of(c).contains(&kind));
    let (trap, negate) = (|id| is(id, EffectKind::HandTrap), |id| is(id, EffectKind::Negate));
    let mains: Vec<Vec<CardId>> = lists.iter().map(|d| card_identity::canonicalised(&d.deck.main, cards)).collect();
    let sides: Vec<Vec<CardId>> = lists.iter().map(|d| card_identity::canonicalised(&d.deck.side, cards)).collect();
    let mut opens = Opens::default();
    for (main, w) in mains.iter().zip(&w) {
        let k = size(main.iter().filter(|id| trap(**id) || negate(**id)).count());
        let n = size(main.len());
        opens.one5 += w * at_least(n, k, 5, 1);
        opens.two5 += w * at_least(n, k, 5, 2);
        opens.one6 += w * at_least(n, k, 6, 1);
        opens.two6 += w * at_least(n, k, 6, 2);
    }
    StrategyProfile {
        name: cluster.name.clone(),
        share: cluster.share,
        lists: lists.len(),
        hand_traps: copies(&mains, &w, trap),
        negates: copies(&mains, &w, |id| negate(id) && !trap(id)),
        opens: Opens {
            one5: opens.one5 / total,
            two5: opens.two5 / total,
            one6: opens.one6 / total,
            two6: opens.two6 / total,
        },
        side: copies(&sides, &w, |_| true),
    }
}

/// `FieldProfiles.copies`: each card `keep` passes across `lists`: the weighted share playing it and its mean copies there.
fn copies(lists: &[Vec<CardId>], weights: &[f64], keep: impl Fn(CardId) -> bool) -> Vec<CardCopies> {
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let (mut share, mut copies) = (Sums::new(), Sums::new());
    for (list, weight) in lists.iter().zip(weights) {
        let mut each: Vec<(i32, i32)> = Vec::new();
        for id in list {
            match each.iter_mut().find(|(card, _)| *card == id.0) {
                Some(one) => one.1 += 1,
                None => each.push((id.0, 1)),
            }
        }
        for (card, n) in each.into_iter().filter(|(card, _)| keep(CardId(*card))) {
            add(&mut share, card, *weight);
            add(&mut copies, card, weight * f64::from(n));
        }
    }
    let one = |(card, s): &(i32, f64)| CardCopies {
        card: CardId(*card),
        share: s / total,
        mean: copies.get(*card).expect("as many") / s,
    };
    let mut out: Vec<CardCopies> = share.iter().map(one).collect();
    out.sort_by(|a, b| b.share.total_cmp(&a.share).then(b.mean.total_cmp(&a.mean)));
    out
}

/// `FieldProfiles.atLeast(size, hits, draw, k)`: at least `k` hits drawing `draw` cards from `size` holding `hits`.
#[must_use]
pub fn at_least(size: i32, hits: i32, draw: i32, k: i32) -> f64 {
    if size <= 0 || draw > size {
        return 0.0;
    }
    let mut below = 0.0;
    for x in 0..k {
        below += exactly(size, hits.clamp(0, size), draw, x);
    }
    (1.0 - below).clamp(0.0, 1.0)
}

fn exactly(n: i32, k: i32, draw: i32, x: i32) -> f64 {
    if x > k || draw - x > n - k || x < 0 {
        return 0.0;
    }
    choose(k, x) * choose(n - k, draw - x) / choose(n, draw)
}

fn choose(n: i32, k: i32) -> f64 {
    if k < 0 || k > n {
        return 0.0;
    }
    let mut r = 1.0;
    for i in 0..k.min(n - k) {
        r = r * f64::from(n - i) / f64::from(i + 1);
    }
    r
}
