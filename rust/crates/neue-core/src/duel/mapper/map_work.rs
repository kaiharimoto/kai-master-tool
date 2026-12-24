//! `core/duel/mapper/MapWork.kt` and `MapperDeck.kt`: many maps, each kept without its tables, the answers in the
//! deals' order; and what a deck's scripts let the mapper skip.
//!
//! **Workers.** Kotlin spreads maps over workers and puts the answers back in the deals' order, so how many ran never
//! changes an answer. A map here holds the engine's tables, which share their book and facts by `Rc` and cannot cross a
//! thread: each worker of a [`Crew`] makes a kit and an order of its own and sends back what it read off its maps, which
//! holds none of either. The thread that asked maps nothing then: it takes what comes, tells how far it is, and asks
//! whether to stop, so whoever called hears all of it on their own thread. With one worker it maps, in order.
//!
//! Parity lanes: `mapper-run`, `mapper-library`, `mapper-compare`.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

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

/// How often the thread that asked looks whether its workers are to stop.
const LOOK: Duration = Duration::from_millis(10);
/// A worker's stack: a search goes as deep as its line is long.
const STACK: usize = 64 << 20;

/// What makes a worker's own order, for its own kit.
pub type OwnPrior = Arc<dyn Fn(&GoldfishKit) -> Rc<dyn MovePrior> + Send + Sync>;

/// Who maps: how many workers, and what each makes for itself. One worker is the thread that asks, with its kit and its order.
#[derive(Clone, Default)]
pub struct Crew {
    workers: usize,
    kit: Option<Arc<dyn Fn() -> GoldfishKit + Send + Sync>>,
    prior: Option<OwnPrior>,
}

impl Crew {
    /// `workers` of them, each with the kit `kit` makes: of the same trust and pool as the one the run was given.
    pub fn new(workers: usize, kit: Arc<dyn Fn() -> GoldfishKit + Send + Sync>) -> Self {
        Self { workers: workers.clamp(1, 64), kit: Some(kit), prior: None }
    }

    /// The same, each with the order `prior` makes: the one the run was given. Without it a run in another order than the
    /// hand-written one is mapped by the thread that asks.
    #[must_use]
    pub fn ordered_by(&self, prior: Option<OwnPrior>) -> Self {
        Self { prior, ..self.clone() }
    }
}

/// What a map asks between engine moves: whether it is to stop.
type Halt = Rc<dyn Fn() -> bool>;

/// What a worker is handed: the numbers to do, one at a time, and whether to stop.
struct Turns<'a, T> {
    next: &'a AtomicUsize,
    n: usize,
    halted: Arc<AtomicBool>,
    done: mpsc::Sender<Result<(usize, T), Box<dyn Any + Send>>>,
}

impl<T> Turns<'_, T> {
    /// Each number that is left done here, until none is or it is to stop.
    fn each(&self, job: &dyn Fn(usize, &Halt) -> T) {
        let halted = self.halted.clone();
        let halt: Halt = Rc::new(move || halted.load(Ordering::Relaxed));
        while !halt() {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.n || self.done.send(Ok((i, job(i, &halt)))).is_err() {
                return;
            }
        }
    }
}

/// `n` jobs on workers that each do `body`; none when no thread could be started. What one of them died of, the thread that
/// asked dies of, once the rest have let go.
fn spread<T: Send>(
    n: usize,
    workers: usize,
    stop: &dyn Fn() -> bool,
    body: &(dyn Fn(&Turns<'_, T>) + Sync),
    done: &mut dyn FnMut(usize),
) -> Option<Vec<Option<T>>> {
    let next = AtomicUsize::new(0);
    let halted = Arc::new(AtomicBool::new(false));
    let mut out: Vec<Option<T>> = (0..n).map(|_| None).collect();
    let mut died = None;
    let mut started = 0;
    thread::scope(|scope| {
        let (send, came) = mpsc::channel();
        for _ in 0..workers {
            let turns = Turns { next: &next, n, halted: halted.clone(), done: send.clone() };
            let work = move || {
                if let Err(why) = catch_unwind(AssertUnwindSafe(|| body(&turns))) {
                    let _ = turns.done.send(Err(why));
                }
            };
            let named = thread::Builder::new().name("a map".to_string()).stack_size(STACK);
            started += usize::from(named.spawn_scoped(scope, work).is_ok());
        }
        drop(send);
        let mut finished = 0;
        loop {
            if stop() {
                halted.store(true, Ordering::Relaxed);
            }
            match came.recv_timeout(LOOK) {
                Ok(Ok((i, made))) => {
                    out[i] = Some(made);
                    finished += 1;
                    done(finished);
                }
                Ok(Err(why)) => {
                    halted.store(true, Ordering::Relaxed);
                    died.get_or_insert(why);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    if let Some(why) = died {
        resume_unwind(why);
    }
    (started > 0).then_some(out)
}

/// One job on `plan`, told its number and what to ask between engine moves whether to stop.
pub type Job<'a, T> = &'a (dyn Fn(&MapPlan<'_>, usize, &Halt) -> T + Sync);

/// `MapWork.each(n, workers, stop, job)`: `n` jobs on `plan`, the answers in their order; one never begun when it stopped is
/// none, and one cut short is what it had. `done` is told after each, with how many are done.
pub fn each<T: Send>(
    plan: &MapPlan<'_>,
    crew: &Crew,
    n: usize,
    stop: &Rc<dyn Fn() -> bool>,
    job: Job<'_, T>,
    done: &mut dyn FnMut(usize),
) -> Vec<Option<T>> {
    let workers = crew.workers.min(n);
    let ours = plan.prior.none();
    if let Some(make) = crew.kit.as_ref().filter(|_| workers > 1 && (ours || crew.prior.is_some())) {
        let (main, extra, own) = (&plan.main, &plan.extra, crew.prior.as_ref().filter(|_| !ours));
        let (budget, depth, ordered, zones) = (plan.budget, plan.depth, plan.ordered, plan.zones);
        let body = |turns: &Turns<'_, T>| {
            let kit = make();
            let prior = own.map_or_else(map_search::none, |own| own(&kit));
            let (main, extra) = (main.clone(), extra.clone());
            let plan = MapPlan { main, extra, kit: &kit, budget, depth, prior, ordered, zones };
            turns.each(&|i, halt| job(&plan, i, halt));
        };
        if let Some(out) = spread(n, workers, &**stop, &body, done) {
            return out;
        }
    }
    let mut finished = 0;
    let mut one = |i: usize| {
        if stop() {
            return None;
        }
        let made = job(plan, i, stop);
        finished += 1;
        done(finished);
        Some(made)
    };
    (0..n).map(&mut one).collect()
}

/// `MapWork.all(plan, deals, workers, stop, done)`: every deal mapped, as [`each`] does its jobs.
pub fn all(
    plan: &MapPlan<'_>,
    crew: &Crew,
    deals: &[MapDeal],
    stop: &Rc<dyn Fn() -> bool>,
    done: &mut dyn FnMut(usize),
) -> Vec<Option<MapDone>> {
    each(plan, crew, deals.len(), stop, &|plan, i, halt| plan.map(&deals[i], halt.clone()), done)
}
