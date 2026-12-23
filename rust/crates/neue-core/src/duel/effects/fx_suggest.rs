//! `core/duel/effects/FxSuggest.kt`: which of a deck's cards are worth asking an effect for first: a combo's, the
//! engine's, those with the most copies, and those whose script needs repair.
//!
//! Parity lane: `fx-library`.

use crate::deck::deck_dependents::Combo;
use crate::deck::deck_groups::DeckGroups;
use crate::duel::text::name_score;
use crate::kotlin;
use crate::model::card::Card;

use super::fx_library::FxStatus;

/// `FxSuggest.Why`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A combo uses it.
    Combo,
    /// It is in the engine's groups.
    Engine,
    /// It has the copies.
    Copies,
    /// Its script needs repair.
    Repair,
}

impl Why {
    /// The word Kotlin names it by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Combo => "COMBO",
            Self::Engine => "ENGINE",
            Self::Copies => "COPIES",
            Self::Repair => "REPAIR",
        }
    }
}

/// `FxSuggest.Pick`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Suggested {
    /// The card.
    pub card: i32,
    /// Why it.
    pub why: Why,
    /// The combos that use it, or its copies.
    pub count: i32,
    /// The share of opening hands it is in.
    pub opens: Option<f64>,
}

impl Suggested {
    /// `words()`.
    #[must_use]
    pub fn words(&self) -> String {
        let n = self.count;
        match self.why {
            Why::Combo => format!("used by {n} combo{}", if n == 1 { "" } else { "s" }),
            Why::Engine => "in the engine's groups".to_string(),
            Why::Copies => {
                let copies = if n == 1 { "copy" } else { "copies" };
                let percent = |p: f64| crate::ai::double_to_int((p * 100.0).round_ties_even());
                let opens = self.opens.map(|p| format!(": in {} % of opening hands", percent(p))).unwrap_or_default();
                format!("{n} {copies} in the Main Deck{opens}")
            }
            Why::Repair => "its script needs repair".to_string(),
        }
    }
}

/// `opens(copies, size, hand)`: the chance an opening hand holds one of `copies` cards of `size`.
#[must_use]
pub fn opens(copies: i32, size: i32, hand: i32) -> f64 {
    if copies <= 0 || size <= 0 {
        return 0.0;
    }
    let without = |i: i32| f64::from((size - copies - i).max(0)) / f64::from(size - i);
    1.0 - (0..hand.min(size)).fold(1.0, |none, i| none * without(i))
}

/// `ENGINE_WORDS`: what a group of the engine is called.
pub const ENGINE_WORDS: [&str; 9] =
    ["starter", "extender", "engine", "combo", "searcher", "enabler", "payoff", "core", "line"];

/// `engine(groups, canonical)`: the cards of the engine's groups.
#[must_use]
pub fn engine(groups: &DeckGroups, canonical: impl Fn(i32) -> i32) -> Vec<i32> {
    let named = |name: &str| {
        let low = kotlin::lowercase(name);
        ENGINE_WORDS.iter().any(|w| low.contains(w))
    };
    let ids: Vec<&str> = groups.groups.iter().filter(|g| named(&g.name)).map(|g| g.id.as_str()).collect();
    let cards = groups.assignments.iter().filter(|(_, g)| ids.contains(&g.as_str()));
    distinct(cards.map(|(c, _)| canonical(c.0)))
}

/// `comboCards(combo, cards)`: the cards a combo needs, by the nearest name, and those its steps name.
#[must_use]
pub fn combo_cards(combo: &Combo, cards: &[Card]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for need in &combo.needs {
        let mut best: Option<(i32, i32)> = None;
        for c in cards {
            let score = name_score::of(need, &c.name);
            if score >= 70 && best.is_none_or(|(_, s)| score > s) {
                best = Some((c.id.0, score));
            }
        }
        out.extend(best.map(|(card, _)| card));
    }
    let steps = combo.steps.iter().map(|s| kotlin::lowercase(s)).collect::<Vec<_>>().join("\n");
    let said = cards.iter().filter(|c| kotlin::length(&c.name) >= 3 && steps.contains(&kotlin::lowercase(&c.name)));
    out.extend(said.map(|c| c.id.0));
    distinct(out)
}

fn distinct(cards: impl IntoIterator<Item = i32>) -> Vec<i32> {
    let mut out = Vec::new();
    for c in cards {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// What a deck's suggestions are read from.
#[derive(Debug, Clone, Copy)]
pub struct Suggesting<'a> {
    /// The Main Deck.
    pub main: &'a [i32],
    /// The Extra Deck.
    pub extra: &'a [i32],
    /// Each combo's cards.
    pub combos: &'a [Vec<i32>],
    /// The engine's.
    pub engine: &'a [i32],
}

/// `of(main, extra, combos, engine, status, canonical, limit)`: each card once, for its best reason.
#[must_use]
pub fn of(
    from: Suggesting<'_>,
    status: impl Fn(i32) -> FxStatus,
    canonical: impl Fn(i32) -> i32,
    limit: usize,
) -> Vec<Suggested> {
    let main: Vec<i32> = from.main.iter().map(|c| canonical(*c)).collect();
    let deck = distinct(main.iter().copied().chain(from.extra.iter().map(|c| canonical(*c))));
    let status: Vec<FxStatus> = deck.iter().map(|c| status(*c)).collect();
    let missing = |at: usize| status[at] == FxStatus::Missing;
    let repair = |at: usize| matches!(status[at], FxStatus::Failing | FxStatus::Warned | FxStatus::Broken);
    let place = |card: i32| deck.iter().position(|c| *c == card);
    let mut out: Vec<Suggested> = Vec::new();
    let mut add = |at: usize, why: Why, count: i32, opens: Option<f64>| {
        let card = deck[at];
        if !out.iter().any(|p| p.card == card) {
            out.push(Suggested { card, why, count, opens });
        }
    };
    // The most first, two alike as the deck has them.
    let by_most = |counts: &[i32]| {
        let mut at: Vec<(usize, i32)> = counts.iter().copied().enumerate().filter(|(_, n)| *n > 0).collect();
        at.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        at
    };
    let mut uses = vec![0; deck.len()];
    for combo in from.combos {
        distinct(combo.iter().map(|c| canonical(*c))).into_iter().filter_map(place).for_each(|at| uses[at] += 1);
    }
    for (at, n) in by_most(&uses).into_iter().filter(|(at, _)| missing(*at) || repair(*at)) {
        add(at, Why::Combo, n, None);
    }
    let mut engine: Vec<usize> = from.engine.iter().filter_map(|c| place(canonical(*c))).collect();
    engine.sort_unstable();
    for at in engine.into_iter().filter(|at| missing(*at) || repair(*at)) {
        add(at, Why::Engine, 0, None);
    }
    let mut copies = vec![0; deck.len()];
    main.iter().filter_map(|c| place(*c)).for_each(|at| copies[at] += 1);
    let size = i32::try_from(main.len()).expect("a deck's cards");
    for (at, n) in by_most(&copies).into_iter().filter(|(at, _)| missing(*at)) {
        add(at, Why::Copies, n, Some(opens(n, size, 5)));
    }
    (0..deck.len()).filter(|at| repair(*at)).for_each(|at| add(at, Why::Repair, 0, None));
    out.truncate(limit);
    out
}
