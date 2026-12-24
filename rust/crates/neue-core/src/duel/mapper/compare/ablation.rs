//! `core/duel/mapper/compare/Ablation.kt`: "without it", a card's worth as the hands that lose their board when it is
//! gone, each copy cut put back as a blank so the deck keeps its size.
//!
//! Parity lane: `mapper-compare`.

use crate::duel::mapper::map_work::Crew;
use std::rc::Rc;

use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::kit::{BLANK, GoldfishKit};

use super::super::starter_table;
use super::paired::HandAnswer;
use super::version_compare::{self, ChangedHand, CompareAsk, CompareSetup, Comparison, MapCache};

/// `Ablation.Copies`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copies {
    /// `ONE`.
    One,
    /// `ALL`.
    All,
}

/// `variant(deck, card, copies, kit, into)`: `copies` of `card` replaced by `into`, each in its section; none when the
/// deck does not hold the card.
#[must_use]
pub fn variant(deck: &GoldfishDeck, card: i32, copies: Copies, kit: &GoldfishKit, into: i32) -> Option<GoldfishDeck> {
    let c = kit.canonical(card);
    let mut main: Vec<i32> = deck.main.iter().map(|x| kit.canonical(*x)).collect();
    let keys: Vec<i32> = deck
        .key_as
        .clone()
        .filter(|k| k.len() == deck.main.len())
        .unwrap_or_else(|| deck.main.clone())
        .iter()
        .map(|x| kit.canonical(*x))
        .collect();
    let mut extra: Vec<i32> = deck.extra.iter().map(|x| kit.canonical(*x)).collect();
    let in_main = main.iter().filter(|x| **x == c).count();
    let in_extra = extra.iter().filter(|x| **x == c).count();
    if in_main + in_extra == 0 {
        return None;
    }
    let swap = |list: &mut Vec<i32>, n: usize| {
        for _ in 0..n {
            let i = list.iter().rposition(|x| *x == c).expect("a copy to swap");
            list[i] = into;
        }
    };
    match copies {
        Copies::One => {
            if in_main > 0 {
                swap(&mut main, 1);
            } else {
                swap(&mut extra, 1);
            }
        }
        Copies::All => {
            swap(&mut main, in_main);
            swap(&mut extra, in_extra);
        }
    }
    Some(GoldfishDeck {
        main,
        extra,
        id: deck.id.clone(),
        name: deck.name.clone(),
        key_as: Some(keys),
        ..GoldfishDeck::default()
    })
}

/// `Ablation.Row`: one card ablated.
#[derive(Debug, Clone)]
pub struct Row {
    /// `card`.
    pub card: i32,
    /// `copies`.
    pub copies: Copies,
    /// `comparison`.
    pub comparison: Comparison,
}

impl Row {
    /// `worth`: the share lost without it.
    #[must_use]
    pub fn worth(&self) -> f64 {
        -self.comparison.paired.difference()
    }

    /// `bricks`: hands that reached the ask with the card and do not without it.
    #[must_use]
    pub fn bricks(&self) -> Vec<ChangedHand> {
        self.comparison.changed.iter().filter(|h| h.a == HandAnswer::Yes && h.b != HandAnswer::Yes).cloned().collect()
    }
}

/// `Ablation.run`'s settings beyond the deck and the card.
#[derive(Clone)]
pub struct Settings {
    /// `first`.
    pub first: bool,
    /// `seed`.
    pub seed: i64,
    /// `hands`.
    pub hands: i32,
    /// `budget`.
    pub budget: i32,
    /// `stop`.
    pub stop: Rc<dyn Fn() -> bool>,
    /// `workers`: who maps. No answer is another for it.
    pub crew: Crew,
}

/// `run(deck, card, copies, ask, kit, cache, …)`: the deck as it is against the deck without `copies` of `card`, never
/// sequential.
#[must_use]
pub fn run(
    deck: &GoldfishDeck,
    card: i32,
    copies: Copies,
    ask: &CompareAsk,
    kit: &GoldfishKit,
    cache: &mut MapCache,
    set: &Settings,
) -> Option<Row> {
    let without = variant(deck, card, copies, kit, BLANK)?;
    let setup = CompareSetup {
        first: set.first,
        seed: set.seed,
        batch: set.hands,
        most: set.hands,
        budget: set.budget,
        recheck: 1,
        sequential: false,
        crew: set.crew.clone(),
        ..CompareSetup::new(deck.clone(), without, ask.clone())
    };
    Some(Row { card: kit.canonical(card), copies, comparison: version_compare::run(&setup, kit, cache, &set.stop) })
}

/// `engine(deck, copies, ask, kit, cache, …)`: every engine card ablated in turn, in [`starter_table::engine`]'s order.
#[must_use]
pub fn engine(
    deck: &GoldfishDeck,
    copies: Copies,
    ask: &CompareAsk,
    kit: &GoldfishKit,
    cache: &mut MapCache,
    set: &Settings,
) -> Vec<Row> {
    engine_telling(deck, copies, ask, kit, cache, set, &mut |_, _, _| {})
}

/// [`engine`], told each card's row as it is done: which of how many it is.
#[must_use]
pub fn engine_telling(
    deck: &GoldfishDeck,
    copies: Copies,
    ask: &CompareAsk,
    kit: &GoldfishKit,
    cache: &mut MapCache,
    set: &Settings,
    done: &mut dyn FnMut(&Row, usize, usize),
) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let cards = starter_table::engine(&deck.main, kit);
    for (i, c) in cards.iter().copied().enumerate() {
        if (set.stop)() {
            break;
        }
        let Some(row) = run(deck, c, copies, ask, kit, cache, set) else { continue };
        if row.comparison.stopped {
            break;
        }
        done(&row, i + 1, cards.len());
        out.push(row);
    }
    out
}
