//! `core/ai/meta/StrategyRatios.kt`: a strategy's lists read card by card, one's own list beside them: what the field plays
//! that it does not, what it runs at another count, its techs, and the list most of them agree on. Counts only: a list that
//! placed tells what it played, never that the card is why.
//!
//! Parity lane: `strategy-ratios`.

use crate::ai::meta::field_builder::{Cards, FieldCluster, Weigh, cards_of, first_most, similarity, weights};
use crate::model::card::CardId;
use crate::model::card_identity;
use crate::model::deck::{Deck, DeckSection};
use crate::prep::pct;
use crate::remote::tournament_decks::TournamentDeck;

/// `StrategyRatios.PLAYED`: "most lists" is at least half, weighted.
const PLAYED: f64 = 0.5;
/// `StrategyRatios.TECH`: a tech is in at most a tenth of the lists.
const TECH: f64 = 0.10;

const MAX_COPIES: usize = 3;
const MAIN_FLOOR: usize = 40;
const MAIN_CAP: usize = 60;
const SIDE_CAP: usize = 15;

const SECTIONS: [DeckSection; 3] = [DeckSection::Main, DeckSection::Extra, DeckSection::Side];

/// `CardRatio`: a card of a strategy's lists against yours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardRatio {
    /// The card.
    pub card: CardId,
    /// Where it is played.
    pub section: DeckSection,
    /// The weighted share of the lists playing it there.
    pub share: f64,
    /// Its mean copies where it is played.
    pub mean: f64,
    /// Its most common count.
    pub mode: usize,
    /// How many yours holds there.
    pub yours: usize,
}

/// `StrategyRatios`.
#[derive(Debug, Clone, PartialEq)]
pub struct StrategyRatios {
    /// The strategy.
    pub name: String,
    /// How many lists.
    pub lists: usize,
    /// Every card, by section, the most played first.
    pub rows: Vec<CardRatio>,
}

/// Each card of `ids` and its copies, in the order they first stand.
fn counted(ids: &[CardId], cards: Cards) -> Vec<(CardId, usize)> {
    let mut out: Vec<(CardId, usize)> = Vec::new();
    for id in ids {
        let card = card_identity::canonical(*id, cards);
        match out.iter_mut().find(|(c, _)| *c == card) {
            Some((_, n)) => *n += 1,
            None => out.push((card, 1)),
        }
    }
    out
}

/// Each word and how often it stands, in the order they first do: `groupingBy { it }.eachCount()`.
pub(crate) fn counted_words<'a>(words: &[&'a str]) -> Vec<(&'a str, usize)> {
    let mut out: Vec<(&str, usize)> = Vec::new();
    for w in words {
        match out.iter_mut().find(|(had, _)| had == w) {
            Some((_, n)) => *n += 1,
            None => out.push((w, 1)),
        }
    }
    out
}

fn copies_in(counts: &[(CardId, usize)], card: CardId) -> Option<usize> {
    counts.iter().find(|(c, _)| *c == card).map(|(_, n)| *n)
}

impl StrategyRatios {
    /// `StrategyRatios.of(name, lists, yours, cards, weigh)`.
    pub fn of(name: &str, lists: &[TournamentDeck], yours: Option<&Deck>, cards: Cards, weigh: Weigh) -> Self {
        let mut w: Vec<f64> = lists.iter().map(|d| weigh(d).max(0.0)).collect();
        if w.iter().sum::<f64>() <= 0.0 {
            w = vec![1.0; lists.len()];
        }
        let total: f64 = w.iter().sum();
        let mut rows = Vec::new();
        for section in SECTIONS {
            let per_list: Vec<_> = lists.iter().map(|d| counted(d.deck.section(section), cards)).collect();
            let mine = yours.map(|d| counted(d.section(section), cards)).unwrap_or_default();
            let mut seen: Vec<CardId> = Vec::new();
            for (card, _) in per_list.iter().flatten().chain(&mine) {
                if !seen.contains(card) {
                    seen.push(*card);
                }
            }
            for card in seen {
                let (mut share, mut copies) = (0.0, 0.0);
                let mut by_count: Vec<(usize, f64)> = Vec::new();
                for (list, w) in per_list.iter().zip(&w) {
                    let Some(n) = copies_in(list, card) else { continue };
                    share += w;
                    copies += w * f64::from(u32::try_from(n).unwrap_or(u32::MAX));
                    match by_count.iter_mut().find(|(m, _)| *m == n) {
                        Some((_, sum)) => *sum += w,
                        None => by_count.push((n, *w)),
                    }
                }
                let mode =
                    by_count.iter().max_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0))).map_or(0, |(n, _)| *n);
                rows.push(CardRatio {
                    card,
                    section,
                    share: if total > 0.0 { share / total } else { 0.0 },
                    mean: if share > 0.0 { copies / share } else { 0.0 },
                    mode,
                    yours: copies_in(&mine, card).unwrap_or(0),
                });
            }
        }
        let place = |s: DeckSection| SECTIONS.iter().position(|x| *x == s);
        rows.sort_by(|a, b| {
            place(a.section).cmp(&place(b.section)).then(b.share.total_cmp(&a.share)).then(b.yours.cmp(&a.yours))
        });
        StrategyRatios { name: name.to_string(), lists: lists.len(), rows }
    }

    /// `missing`: in at least half the lists, and not in yours.
    pub fn missing(&self) -> impl Iterator<Item = &CardRatio> {
        self.rows.iter().filter(|r| r.share >= PLAYED && r.yours == 0)
    }

    /// `counts`: in at least half the lists and in yours, at another count than most of them.
    pub fn counts(&self) -> impl Iterator<Item = &CardRatio> {
        self.rows.iter().filter(|r| r.share >= PLAYED && r.yours > 0 && r.yours != r.mode)
    }

    /// `techs`: in yours and in at most a tenth of the lists.
    pub fn techs(&self) -> impl Iterator<Item = &CardRatio> {
        self.rows.iter().filter(|r| r.yours > 0 && r.share <= TECH)
    }

    /// `of(card, section)`: the row of a card where it is played.
    #[must_use]
    pub fn row(&self, card: CardId, section: DeckSection) -> Option<&CardRatio> {
        self.rows.iter().find(|r| r.card == card && r.section == section)
    }

    /// `consensus()`: each section's cards played by at least half the lists at their most common count; a Main Deck short of
    /// forty filled from the next most played; three copies of a card at most across the sections.
    #[must_use]
    pub fn consensus(&self) -> Deck {
        let mut used: Vec<(CardId, usize)> = Vec::new();
        let mut take = |section: DeckSection, floor: usize, cap: usize| {
            let mut out: Vec<CardId> = Vec::new();
            let mut ranked: Vec<&CardRatio> = self.rows.iter().filter(|r| r.section == section).collect();
            ranked.sort_by(|a, b| b.share.total_cmp(&a.share).then(b.mean.total_cmp(&a.mean)));
            for r in ranked {
                if r.share < PLAYED && out.len() >= floor {
                    break;
                }
                let room = MAX_COPIES.saturating_sub(copies_in(&used, r.card).unwrap_or(0));
                let n = r.mode.min(room).min(cap - out.len());
                if n == 0 {
                    continue;
                }
                out.extend(std::iter::repeat_n(r.card, n));
                match used.iter_mut().find(|(c, _)| *c == r.card) {
                    Some((_, had)) => *had += n,
                    None => used.push((r.card, n)),
                }
                if out.len() >= cap {
                    break;
                }
            }
            out
        };
        let main = take(DeckSection::Main, MAIN_FLOOR, MAIN_CAP);
        let extra = take(DeckSection::Extra, 0, SIDE_CAP);
        let side = take(DeckSection::Side, 0, SIDE_CAP);
        Deck { main, extra, side }
    }
}

/// `StrategyRatios.closest(clusters, deck, cards)`: the strategy most like `deck` as a whole, and how alike; none among none.
#[must_use]
pub fn closest<'a>(clusters: &'a [FieldCluster], deck: &Deck, cards: Cards) -> Option<(&'a FieldCluster, f64)> {
    let all: Vec<TournamentDeck> = clusters.iter().flat_map(|c| c.decks.iter().cloned()).collect();
    if all.is_empty() {
        return None;
    }
    let weights = weights(&all, cards);
    let both: Vec<CardId> = deck.main.iter().chain(&deck.extra).copied().collect();
    let mine = card_identity::distinct(&both, cards);
    let alike: Vec<(&FieldCluster, f64)> = clusters
        .iter()
        .map(|c| {
            let sum: f64 = c.decks.iter().map(|d| similarity(&mine, &cards_of(d, cards), &weights)).sum();
            (c, sum / f64::from(u32::try_from(c.decks.len()).unwrap_or(u32::MAX)))
        })
        .collect();
    first_most(alike.into_iter(), |(_, alike)| alike)
}

/// `StrategyRatios.line(r, lists)`: "3 in 88% of 41 lists".
#[must_use]
pub fn line(r: &CardRatio, lists: usize) -> String {
    if r.share == 0.0 {
        return format!("in none of {lists} lists");
    }
    format!("{} in {} of {lists} lists", r.mode, pct(r.share))
}
