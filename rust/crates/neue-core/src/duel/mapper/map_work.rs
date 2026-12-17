//! `core/duel/mapper/MapWork.kt` and `MapperDeck.kt`: many maps, each kept without its tables, the answers in the
//! deals' order; and what a deck's scripts let the mapper skip.
//!
//! **One thread.** Kotlin spreads maps over workers and puts the answers back in the deals' order, so how many ran
//! never changes an answer; `here` is what its tests hold the parallel run to. A map here holds the engine's tables,
//! which share their book and facts by `Rc`, so the port maps on one thread, in order: the same answers, by the same
//! rule. The workers' count and the clock are the run's only other inputs, and neither reaches an answer.
//!
//! Parity lanes: `mapper-run`, `mapper-library`, `mapper-compare`.

use std::rc::Rc;

use crate::duel::effects::goldfish::deck::{GoldfishDeck, GoldfishReduce};
use crate::duel::effects::goldfish::kit::GoldfishKit;

use super::board_read::{BoardCards, BoardTraits};
use super::map_deal::MapDeal;
use super::map_line::MapLine;
use super::map_search::{self, MapSearch, MovePrior};

/// `MapEnd`: one end of a map as the library keeps it, without the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEnd {
    /// `key`.
    pub key: String,
    /// `cards`.
    pub cards: BoardCards,
    /// `traits`.
    pub traits: BoardTraits,
    /// `line`.
    pub line: MapLine,
    /// `at`.
    pub at: i32,
}

/// `MapDone`: a map made for `deal`, its ends without tables, whether it was complete and what it cost.
#[derive(Debug, Clone)]
pub struct MapDone {
    /// `deal`.
    pub deal: MapDeal,
    /// `ends`.
    pub ends: Vec<MapEnd>,
    /// `complete`.
    pub complete: bool,
    /// `moves`.
    pub moves: i32,
}

/// `MapperDeck.orderFree(main, extra, kit)`: no script reads the Deck's order.
#[must_use]
pub fn order_free(main: &[i32], extra: &[i32], kit: &GoldfishKit) -> bool {
    GoldfishReduce::new(kit, &GoldfishDeck::new(main.to_vec(), extra.to_vec())).order_free
}

/// `MapperDeck.zonesMatter(main, extra, kit)`: a Link Monster in the deck.
#[must_use]
pub fn zones_matter(main: &[i32], extra: &[i32], kit: &GoldfishKit) -> bool {
    GoldfishReduce::new(kit, &GoldfishDeck::new(main.to_vec(), extra.to_vec())).zones_matter
}

/// `MapPlan`: how a deck is mapped, read once from the deck and its scripts.
#[derive(Clone)]
pub struct MapPlan<'k> {
    /// `main`.
    pub main: Vec<i32>,
    /// `extra`.
    pub extra: Vec<i32>,
    /// `kit`.
    pub kit: &'k GoldfishKit,
    /// `budget`.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `prior`.
    pub prior: Rc<dyn MovePrior>,
    /// `ordered`: a script reads the Deck's order.
    pub ordered: bool,
    /// `zones`: a Link Monster in the deck.
    pub zones: bool,
}

impl<'k> MapPlan<'k> {
    /// `MapPlan(main, extra, kit, budget, depth, prior)`.
    #[must_use]
    pub fn new(
        main: Vec<i32>,
        extra: Vec<i32>,
        kit: &'k GoldfishKit,
        budget: i32,
        depth: i32,
        prior: Rc<dyn MovePrior>,
    ) -> Self {
        let ordered = !order_free(&main, &extra, kit);
        let zones = zones_matter(&main, &extra, kit);
        Self { main, extra, kit, budget, depth, prior, ordered, zones }
    }

    /// `map(deal, cancelled)`: `deal` mapped; `cancelled` stops it between engine moves.
    ///
    /// # Panics
    ///
    /// A deal the deck cannot make, where Kotlin's `check` throws.
    #[must_use]
    pub fn map(&self, deal: &MapDeal, cancelled: Rc<dyn Fn() -> bool>) -> MapDone {
        let table = deal.table(&self.main, &self.extra, self.kit).expect("a deal the deck makes");
        let fodder = deal.fodder_uids(&table);
        let set = map_search::Settings {
            budget: self.budget,
            depth: self.depth,
            ordered: self.ordered,
            zones_matter: self.zones,
            prior: self.prior.clone(),
            cancelled,
            ..map_search::Settings::default()
        };
        let m = MapSearch::new(self.kit, set).map(&table, &fodder);
        let ends = m
            .ends
            .iter()
            .map(|e| MapEnd {
                key: e.key.clone(),
                cards: e.cards.clone(),
                traits: e.traits.clone(),
                line: MapLine::of(deal, e, ""),
                at: e.at,
            })
            .collect();
        MapDone { deal: deal.clone(), ends, complete: m.complete, moves: m.moves }
    }
}

/// `MapWork.here(plan, deals, cancelled, done)`: every deal mapped in order; one after a stop is none.
#[must_use]
pub fn here(
    plan: &MapPlan,
    deals: &[MapDeal],
    cancelled: &Rc<dyn Fn() -> bool>,
    done: &mut dyn FnMut(usize),
) -> Vec<Option<MapDone>> {
    let mut out: Vec<Option<MapDone>> = Vec::with_capacity(deals.len());
    for (i, d) in deals.iter().enumerate() {
        if cancelled() {
            out.push(None);
            continue;
        }
        out.push(Some(plan.map(d, cancelled.clone())));
        done(i + 1);
    }
    out
}

/// `MapWork.each(n, workers = 1, stop, job)`: `n` jobs on this thread, in order; a job after a stop is none.
pub fn each<T>(n: usize, stop: &dyn Fn() -> bool, job: &mut dyn FnMut(usize) -> T) -> Vec<Option<T>> {
    (0..n).map(|i| if stop() { None } else { Some(job(i)) }).collect()
}
