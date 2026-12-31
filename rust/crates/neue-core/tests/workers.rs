//! However many workers map, every answer is the one a single thread gives (`MapWork`, and Kotlin's own test of it): the
//! runs of the Mapper, its comparisons, and a gate's hands, on the ladder's own made-up decks.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::duel::effects::fx_engine::FxMove;
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::mapper::board_library::BoardLibrary;
use neue_core::duel::mapper::compare::ablation::{self, Copies};
use neue_core::duel::mapper::compare::field_hold::FieldHold;
use neue_core::duel::mapper::compare::ratio_search;
use neue_core::duel::mapper::compare::version_compare::{self, CompareAsk, CompareSetup, MapCache};
use neue_core::duel::mapper::map_search::MovePrior;
use neue_core::duel::mapper::map_work::Crew;
use neue_core::duel::mapper::mapper::{self, MapperSetup};
use neue_core::duel::mapper::starter_table;
use neue_core::duel::mapper::stress::stress_suite::{StressSet, StressSuite};
use neue_core::duel::mapper::train::gate_set::{self, GateSizes};
use neue_core::duel::search::ladder::bench;

/// One, as many as this machine may have, and more than it has.
const WORKERS: [usize; 3] = [1, 2, 7];

fn crew(workers: usize) -> Crew {
    Crew::new(workers, Arc::new(bench::kit))
}

/// The bench's first deck with fewer cards of each name, so that its maps are quick and its hands are many.
fn deck() -> GoldfishDeck {
    let b = &bench::decks()[0];
    GoldfishDeck {
        id: Some("d".into()),
        fingerprint: "print".into(),
        ..GoldfishDeck::new(b.main.clone(), b.extra.clone())
    }
}

/// Two answers held to each other, and not printed: each is a library of boards.
fn is(ours: &str, alone: &str, what: &str) {
    let at = ours.bytes().zip(alone.bytes()).position(|(a, b)| a != b);
    assert_eq!((at, ours.len()), (None, alone.len()), "{what}");
}

/// What `of` answers with each number of workers, the same every time.
fn same(what: &str, of: impl Fn(Crew) -> String) {
    let alone = of(crew(WORKERS[0]));
    assert!(alone.len() > 40, "{what} says something: {alone}");
    for workers in &WORKERS[1..] {
        is(&of(crew(*workers)), &alone, &format!("{what} with {workers} workers"));
    }
    is(&of(Crew::default()), &alone, &format!("{what} with nobody named"));
}

fn never() -> Rc<dyn Fn() -> bool> {
    Rc::new(|| false)
}

#[test]
fn a_run_and_the_starters_are_the_same_with_any_number_of_workers() {
    let (deck, kit) = (deck(), bench::kit());
    same("a run", |crew| {
        let setup = MapperSetup { hands: 24, budget: 1_500, crew, ..MapperSetup::new(deck.clone()) };
        let told = Cell::new((0, 0));
        let mut far = |done: usize, all: usize| {
            assert_eq!(done, told.get().0 + 1, "each map is told once, in turn");
            told.set((done, all));
        };
        let run = mapper::run_telling(&setup, &kit, &BoardLibrary::default(), &never(), 5, &mut far);
        let (run, library) = run.expect("a run");
        assert_eq!(told.get().0, told.get().1, "to its end");
        run.encode().expect("written") + &library.encode().expect("written")
    });
    same("the starters", |crew| {
        let set = starter_table::Settings { budget: 400, crew, ..Default::default() };
        let t = starter_table::run(&deck.main, &deck.extra, &kit, &BoardLibrary::default(), &set).expect("a table");
        format!("{:?}{}", t.rows, t.library.encode().expect("written"))
    });
}

/// Comparisons keep their maps in one cache and count what they found there: that is the same too.
#[test]
fn a_comparison_the_cards_without_and_the_ratios_are_the_same() {
    let (deck, kit) = (deck(), bench::kit());
    let set = StressSet { share: Some(1.0), ..StressSet::new(vec![900_000_047]) };
    let suite = StressSuite { sets: vec![set], ..StressSuite::default() };
    let field = FieldHold::of(&suite, &|c| kit.book.has(c), &|_| None);
    let ask = CompareAsk::interruptions(1);
    let engine = starter_table::engine(&deck.main, &kit);
    let without =
        ablation::variant(&deck, engine[0], Copies::All, &kit, neue_core::duel::effects::goldfish::kit::BLANK)
            .expect("a copy");
    same("a comparison", |crew| {
        let mut cache = MapCache::default();
        let setup = CompareSetup {
            batch: 12,
            most: 24,
            budget: 600,
            stress_budget: 300,
            against: field.clone(),
            crew,
            ..CompareSetup::new(deck.clone(), without.clone(), ask.clone())
        };
        let first = version_compare::run(&setup, &kit, &mut cache, &never());
        assert!(first.mapped_a > 0, "it maps");
        format!("{first:?}{:?}", version_compare::run(&setup, &kit, &mut cache, &never()))
    });
    same("each card without", |crew| {
        let set = ablation::Settings { first: true, seed: 1, hands: 8, budget: 300, stop: never(), crew };
        format!("{:?}", ablation::engine(&deck, Copies::One, &ask, &kit, &mut MapCache::default(), &set))
    });
    let swaps = ratio_search::swaps(&deck, &kit, &|_| 3, 3);
    same("the ratios", |crew| {
        let set =
            ratio_search::Settings { against: None, first: true, seed: 1, hands: 8, budget: 300, stop: never(), crew };
        format!("{:?}", ratio_search::run(&deck, &swaps, &ask, &kit, &mut MapCache::default(), &set).steps)
    });
}

/// How many hands are read at a time goes by the workers, and the set does not.
#[test]
fn the_gates_hands_are_the_same() {
    let (deck, kit) = (deck(), bench::kit());
    let sizes = GateSizes { hands: 6, budget: 40, exhaustive: 400 };
    let set = |workers: i32, crew: &Crew| {
        gate_set::build(&deck, &kit, &sizes, (workers, crew), &never(), &mut || {})
            .expect("a set")
            .encode()
            .expect("it")
    };
    let alone = set(1, &Crew::default());
    for (named, workers) in [(1, 1), (2, 2), (7, 7), (1, 7)] {
        is(&set(named, &crew(workers)), &alone, &format!("{workers} workers"));
    }
}

/// The last move first, which is no hand-written order.
struct Backwards;

impl MovePrior for Backwards {
    fn order(&self, _: &FxTable, _: i32, moves: &[FxMove], _: i32) -> Vec<FxMove> {
        moves.iter().rev().cloned().collect()
    }

    fn at(self: Rc<Self>, _: &FxTable, _: i32) -> Rc<dyn MovePrior> {
        self
    }
}

/// An order that is not the hand-written one is each worker's own, and one that no worker can make is not left out.
#[test]
fn a_run_in_another_order_is_that_order_s_with_any_number_of_workers() {
    let (deck, kit) = (deck(), bench::kit());
    let run = |crew: Crew, prior: Rc<dyn MovePrior>| {
        let setup = MapperSetup { hands: 16, budget: 300, crew, prior, ..MapperSetup::new(deck.clone()) };
        let (run, library) = mapper::run(&setup, &kit, &BoardLibrary::default(), &never(), 5).expect("a run");
        run.encode().expect("written") + &library.encode().expect("written")
    };
    let alone = run(Crew::default(), Rc::new(Backwards));
    assert_ne!(
        run(Crew::default(), neue_core::duel::mapper::map_search::none()),
        alone,
        "the order matters to a budget"
    );
    let own = crew(7).ordered_by(Some(Arc::new(|_: &GoldfishKit| Rc::new(Backwards) as Rc<dyn MovePrior>)));
    is(&run(own, Rc::new(Backwards)), &alone, "its own order");
    is(&run(crew(7), Rc::new(Backwards)), &alone, "nobody can make it: it is the asking thread's");
}

/// Stopped, what was mapped is kept and what was not begun is left out; and it stops within a moment. The workers go on while the
/// thread that is to tell them waits for its turn on a busy computer, and have a hand more by then. So it is stopped again, five
/// times at most, and what is too much every time is the run's doing.
#[test]
fn a_stop_reaches_every_worker_between_two_moves() {
    let (deck, kit) = (deck(), bench::kit());
    let stopped = |workers: usize| {
        let (asked, begun) = (Rc::new(Cell::new(false)), Cell::new(Instant::now()));
        let stop: Rc<dyn Fn() -> bool> = {
            let asked = asked.clone();
            Rc::new(move || asked.get())
        };
        let setup = MapperSetup { hands: 400, budget: 20_000, crew: crew(workers), ..MapperSetup::new(deck.clone()) };
        let mut far = |done: usize, _: usize| {
            if done == 3 {
                asked.set(true);
                begun.set(Instant::now());
            }
        };
        let (run, _) = mapper::run_telling(&setup, &kit, &BoardLibrary::default(), &stop, 5, &mut far).expect("a run");
        assert!(run.parts.len() >= 3, "{workers}: {} kept", run.parts.len());
        (begun.get().elapsed(), run.parts.len())
    };
    for workers in WORKERS {
        let mut tries = Vec::new();
        while !tries.last().is_some_and(|(took, kept)| *took < Duration::from_secs(1) && *kept <= 3 + workers) {
            assert!(tries.len() < 5, "{workers} workers, not once in {}: {tries:?}", tries.len());
            tries.push(stopped(workers));
        }
    }
}

/// What a worker dies of, the run dies of, in the same words.
#[test]
fn a_worker_that_dies_ends_the_run_in_its_own_words() {
    let (deck, kit) = (deck(), bench::kit());
    let setup = MapperSetup {
        hands: 24,
        budget: 300,
        crew: Crew::new(3, Arc::new(|| panic!("no kit today"))),
        ..MapperSetup::new(deck)
    };
    let died = catch_unwind(AssertUnwindSafe(|| mapper::run(&setup, &kit, &BoardLibrary::default(), &never(), 5)));
    let why = died.expect_err("it ends");
    assert_eq!(why.downcast_ref::<&str>(), Some(&"no kit today"));
}
