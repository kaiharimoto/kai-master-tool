//! `core/ai/meta/FieldBuilder.kt`: tournament lists grouped into strategies by what they play, each with its share of the
//! results. Similarity is weighted by rarity, copies are counted by card, and a list joins a strategy, or two merge, only on
//! their mean similarity.
//!
//! A tie between cards is broken by `java.util.HashMap`'s order, as Kotlin's is, so the counts are Java's map here.
//!
//! Parity lane: `field-strategies`.

use crate::everywhere::ln;
use std::cell::RefCell;

use crate::kotlin::java_hash_map::JavaHashMap;
use crate::kotlin::{self, round_to_long};
use crate::model::card::{Card, CardId};
use crate::model::card_identity;
use crate::remote::tournament_decks::TournamentDeck;

/// `FieldBuilder.STAPLE_SHARE`: a card in at least this share of the lists is a staple.
const STAPLE_SHARE: f64 = 0.6;
/// `FieldBuilder.SAME_STRATEGY`: how alike two lists must be to be one strategy.
const SAME_STRATEGY: f64 = 0.4;

/// What resolves a printing to its card.
pub type Cards<'a, 'p> = &'a dyn Fn(CardId) -> Option<&'p Card>;
/// A list's weight in its strategy's share.
pub type Weigh<'a> = &'a dyn Fn(&TournamentDeck) -> f64;

/// `FieldCluster`: one strategy among the results.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldCluster {
    /// `name`.
    pub name: String,
    /// `share`: of the weighted results, in percent.
    pub share: i32,
    /// `decks`: the best results first.
    pub decks: Vec<TournamentDeck>,
    /// `representative`: the list most like the others in it.
    pub representative: TournamentDeck,
    /// `core`: the cards nearly every list of it plays, staples aside.
    pub core: Vec<CardId>,
}

fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).expect("a count"))
}

/// The most of `of` over `all`, the first of those alike (`maxByOrNull`).
pub(super) fn first_most<T: Copy>(all: impl Iterator<Item = T>, of: impl Fn(T) -> f64) -> Option<T> {
    let mut best: Option<(T, f64)> = None;
    for one in all {
        let value = of(one);
        if best.is_none_or(|(_, most)| value.total_cmp(&most).is_gt()) {
            best = Some((one, value));
        }
    }
    best.map(|(one, _)| one)
}

/// `FieldBuilder.build`: the strategies among `decks`, the `top` biggest.
pub fn build(decks: &[TournamentDeck], top: usize, cards: Cards, weigh: Weigh) -> Vec<FieldCluster> {
    if decks.is_empty() {
        return Vec::new();
    }
    let weights = weights(decks, cards);
    let staples = staples(decks, cards);
    let sets: Vec<Vec<CardId>> = decks.iter().map(|d| cards_of(d, cards)).collect();
    // Kept by the pair, but worked out the way round it is first asked: the last bit of a sum is its order's.
    let n = decks.len();
    let memo: RefCell<Vec<Option<f64>>> = RefCell::new(vec![None; n * n]);
    let sim = |a: usize, b: usize| {
        let key = a.min(b) * n + a.max(b);
        let kept = memo.borrow()[key];
        kept.unwrap_or_else(|| {
            let s = similarity(&sets[a], &sets[b], &weights);
            memo.borrow_mut()[key] = Some(s);
            s
        })
    };
    let mean =
        |deck: usize, members: &[usize]| members.iter().map(|m| sim(deck, *m)).sum::<f64>() / count(members.len());
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| decks[*b].weight().total_cmp(&decks[*a].weight()));
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    for deck in order {
        let home = first_most(0..clusters.len(), |c| mean(deck, &clusters[c]));
        match home.filter(|c| mean(deck, &clusters[*c]) >= SAME_STRATEGY) {
            Some(c) => clusters[c].push(deck),
            None => clusters.push(vec![deck]),
        }
    }
    merge(&mut clusters, sim);
    let total = Some(decks.iter().map(weigh).sum::<f64>()).filter(|t| *t > 0.0).unwrap_or(1.0);
    let mut found: Vec<(f64, FieldCluster)> = clusters
        .iter()
        .map(|at| {
            let alike = |m: usize| at.iter().map(|o| sim(m, *o)).sum::<f64>() + decks[m].weight() * 0.01;
            let representative = first_most(at.iter().copied(), alike).expect("a member");
            let mut members: Vec<TournamentDeck> = at.iter().map(|m| decks[*m].clone()).collect();
            let name = name_of(&members);
            let core = core(&members, &staples, cards);
            let share = members.iter().map(weigh).sum::<f64>() / total * 100.0;
            members.sort_by(|a, b| b.weight().total_cmp(&a.weight()));
            let size = members.iter().map(weigh).sum::<f64>();
            let cluster = FieldCluster {
                name,
                // `kotlin.math.round`: a half to the even.
                share: i32::try_from(round_to_long(share.round_ties_even())).expect("a share"),
                decks: members,
                representative: decks[representative].clone(),
                core,
            };
            (size, cluster)
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().take(top).map(|(_, cluster)| cluster).collect()
}

/// Strategies founded before their kin arrived put together, the two most alike first, while their mean similarity allows.
fn merge(clusters: &mut Vec<Vec<usize>>, sim: impl Fn(usize, usize) -> f64) {
    let between = |x: &[usize], y: &[usize]| x.iter().map(|a| y.iter().map(|b| sim(*a, *b)).sum::<f64>()).sum::<f64>();
    let mut sums: Vec<Vec<f64>> = (0..clusters.len())
        .map(|x| {
            let to = |y: usize| if x == y { 0.0 } else { between(&clusters[x], &clusters[y]) };
            (0..clusters.len()).map(to).collect()
        })
        .collect();
    while clusters.len() > 1 {
        let (mut best, mut pair) = (-1.0, (0, 0));
        for x in 0..clusters.len() {
            for y in x + 1..clusters.len() {
                let mean = sums[x][y] / count(clusters[x].len() * clusters[y].len());
                if mean > best {
                    (best, pair) = (mean, (x, y));
                }
            }
        }
        if best < SAME_STRATEGY {
            return;
        }
        let (x, y) = pair;
        let gone = sums[y].clone();
        for (z, more) in gone.into_iter().enumerate().filter(|(z, _)| *z != x && *z != y) {
            sums[x][z] += more;
            sums[z][x] = sums[x][z];
        }
        sums.remove(y);
        for row in &mut sums {
            row.remove(y);
        }
        let gone = clusters.remove(y);
        clusters[x].extend(gone);
    }
}

/// How many of the sets each card is in.
fn counted(sets: impl Iterator<Item = Vec<CardId>>) -> JavaHashMap<i32, i32> {
    let mut counts: JavaHashMap<i32, i32> = JavaHashMap::new();
    for card in sets.flatten() {
        let n = counts.get(card.0).copied().unwrap_or(0) + 1;
        counts.put(card.0, n);
    }
    counts
}

/// `FieldBuilder.weights`: each card's weight; rare cards tell strategies apart, common ones do not.
pub(super) fn weights(decks: &[TournamentDeck], cards: Cards) -> JavaHashMap<i32, f64> {
    let n = count(decks.len());
    let mut out: JavaHashMap<i32, f64> = JavaHashMap::new();
    for (card, k) in counted(decks.iter().map(|d| cards_of(d, cards))).iter() {
        out.put(*card, ln((n + 1.0) / (f64::from(*k) + 0.5)).max(0.01));
    }
    out
}

/// `FieldBuilder.staples`: the cards in most of the lists' Main Decks.
fn staples(decks: &[TournamentDeck], cards: Cards) -> Vec<i32> {
    let floor = (count(decks.len()) * STAPLE_SHARE).max(3.0);
    let counts = counted(decks.iter().map(|d| card_identity::distinct(&d.deck.main, cards)));
    counts.iter().filter(|(_, n)| f64::from(*n) >= floor).map(|(card, _)| *card).collect()
}

/// `FieldBuilder.cardsOf`: a list's distinct Main and Extra Deck cards, by card.
pub(super) fn cards_of(deck: &TournamentDeck, cards: Cards) -> Vec<CardId> {
    let both: Vec<CardId> = deck.deck.main.iter().chain(&deck.deck.extra).copied().collect();
    card_identity::distinct(&both, cards)
}

/// `FieldBuilder.similarity`: the weight two lists share over the weight either has, each list its distinct cards in order.
#[must_use]
pub fn similarity(a: &[CardId], b: &[CardId], weights: &JavaHashMap<i32, f64>) -> f64 {
    let (mut shared, mut either) = (0.0, 0.0);
    let mut add = |card: &CardId, both: bool| {
        let w = weights.get(card.0).copied().unwrap_or(1.0);
        either += w;
        if both {
            shared += w;
        }
    };
    for card in a {
        add(card, b.contains(card));
    }
    for card in b.iter().filter(|card| !a.contains(card)) {
        add(card, false);
    }
    if either == 0.0 { 1.0 } else { shared / either }
}

/// The cards at least four in five of a strategy's lists play, the most common first.
fn core(members: &[TournamentDeck], staples: &[i32], cards: Cards) -> Vec<CardId> {
    let counts = counted(members.iter().map(|d| card_identity::distinct(&d.deck.main, cards)));
    let most = count(members.len()) * 0.8;
    let mut kept: Vec<(i32, i32)> =
        counts.iter().filter(|(card, n)| !staples.contains(card) && f64::from(*n) >= most).copied().collect();
    kept.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    kept.into_iter().map(|(card, _)| CardId(card)).collect()
}

/// `FieldBuilder.nameOf`: the words a strategy's lists' names share, else the most common name.
fn name_of(members: &[TournamentDeck]) -> String {
    let names: Vec<&str> = members.iter().map(|m| kotlin::trim(&m.name)).collect();
    let times = |name: &str| names.iter().filter(|n| **n == name).count();
    let common = first_most(names.iter().copied(), |n| count(times(n))).unwrap_or("Unnamed").to_string();
    if members.len() < 2 {
        return common;
    }
    let words: Vec<Vec<&str>> = names.iter().map(|n| n.split(' ').filter(|w| !kotlin::is_blank(w)).collect()).collect();
    let everywhere = |w: &&&str| words.iter().all(|list| list.iter().any(|x| kotlin::equals_ignore_case(x, w)));
    let shared = words[0].iter().filter(everywhere).copied().collect::<Vec<_>>().join(" ");
    if kotlin::length(&shared) >= 4 { shared } else { common }
}
