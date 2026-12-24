//! `core/duel/mapper/Mapper.kt`: the mapper over many dealt hands. Hand k is the goldfish's, so the same seed deals the
//! same hands everywhere; hands with one engine part share a map while no script reads the Deck's order; each run's
//! counts say which boards each dealt hand reaches, and the library keeps each field's best board.
//!
//! The run's own file (`encode`, `decode`) is the Mapper's store, R7's with the page. Kotlin reads the clock for how long
//! a run took, which is reported only; this crate reads no clock, so `ms` is the caller's to fill and is 0 here.
//!
//! Parity lane: `mapper-run`.

use crate::duel::mapper::map_work::Crew;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::duel::effects::goldfish::deck::{GoldfishDeck, GoldfishReduce};
use crate::duel::effects::goldfish::hands;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::search::regret::jcompare;
use crate::kotlin;

use super::board_library::{BoardLibrary, Standing};
use super::board_query::BoardPreset;
use super::board_read::{self, BoardTraits, HEADS, MORE_IS_BETTER};
use super::map_deal::MapDeal;
use super::map_search::{self, MovePrior};
use super::map_work::{self, MapDone, MapPlan};
use super::train::train_gate;

/// `Mapper.DESK_HANDS`.
pub const DESK_HANDS: i32 = 1_000;
/// `Mapper.PHONE_HANDS`.
pub const PHONE_HANDS: i32 = 200;
/// `Mapper.MOST_HANDS`: the most hands one run deals.
pub const MOST_HANDS: i32 = 20_000;

/// `MapperSetup`: a deck, a seat order, how many hands from which seed, and the bounds of each map.
#[derive(Clone)]
pub struct MapperSetup {
    /// `deck`.
    pub deck: GoldfishDeck,
    /// `first`.
    pub first: bool,
    /// `hands`.
    pub hands: i32,
    /// `seed`.
    pub seed: i64,
    /// `budget`.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `deal`: how hands are dealt.
    pub deal: i32,
    /// `start`: the first hand's number.
    pub start: i32,
    /// `prior`.
    pub prior: Rc<dyn MovePrior>,
    /// `workers`: who maps. No answer is another for it.
    pub crew: Crew,
}

impl MapperSetup {
    /// `MapperSetup(deck)` with every other field its default.
    #[must_use]
    pub fn new(deck: GoldfishDeck) -> Self {
        Self {
            deck,
            first: true,
            hands: DESK_HANDS,
            seed: 1,
            budget: map_search::DEFAULT_BUDGET,
            depth: map_search::DEFAULT_DEPTH,
            deal: hands::DEAL,
            start: 0,
            prior: map_search::none(),
            crew: Crew::default(),
        }
    }
}

kotlinx_class! {
    /// `RunPart`: one distinct hand of a run, mapped once.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RunPart {
        /// `cards`: the engine part, sorted canonical passcodes.
        "cards" => pub cards: Vec<i32>,
        /// `fodder`.
        "fodder" => pub fodder: Vec<i32> = Vec::new(),
        /// `hands`: how many of the run's hands it stands for.
        "hands" => pub hands: i32 = 1,
        /// `ends`: the kinds of board it reaches, indexes into the run's traits.
        "ends" => pub ends: Vec<i32> = Vec::new(),
        /// `complete`.
        "complete" => pub complete: bool = true,
        /// `moves`.
        "moves" => pub moves: i32 = 0,
    }
}

kotlinx_class! {
    /// `MapperRun`: a run's counts, which boards each dealt hand reaches.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MapperRun {
        /// `version`.
        "version" => pub version: i32 = 1,
        /// `deckId`.
        "deckId" => pub deck_id: String = String::new(),
        /// `deck`.
        "deck" => pub deck: String = String::new(),
        /// `library`.
        "library" => pub library: String = String::new(),
        /// `first`.
        "first" => pub first: bool = true,
        /// `hands`.
        "hands" => pub hands: i32 = 0,
        /// `seed`.
        "seed" => pub seed: i64 = 1,
        /// `budget`.
        "budget" => pub budget: i32 = 0,
        /// `keys`.
        "keys" always => pub keys: i32 = board_read::VERSION,
        /// `traits`: every kind of board a hand reached, without stress results, in a fixed order.
        "traits" => pub traits: Vec<BoardTraits> = Vec::new(),
        /// `added`: the boards the run added to the library, sorted.
        "added" => pub added: Vec<String> = Vec::new(),
        /// `parts`.
        "parts" => pub parts: Vec<RunPart> = Vec::new(),
        /// `dealt`: hand k's part, −1 for a hand left out because the run stopped.
        "dealt" => pub dealt: Vec<i32> = Vec::new(),
        /// `moves`.
        "moves" => pub moves: i64 = 0,
        /// `ms`: reported only.
        "ms" => pub ms: i64 = 0,
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `stopped`.
        "stopped" => pub stopped: bool = false,
        /// `deal`.
        "deal" => pub deal: i32 = 1,
    }
}

impl Default for MapperRun {
    fn default() -> Self {
        Self {
            version: 1,
            deck_id: String::new(),
            deck: String::new(),
            library: String::new(),
            first: true,
            hands: 0,
            seed: 1,
            budget: 0,
            keys: board_read::VERSION,
            traits: Vec::new(),
            added: Vec::new(),
            parts: Vec::new(),
            dealt: Vec::new(),
            moves: 0,
            ms: 0,
            at: 0,
            stopped: false,
            deal: 1,
        }
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `MapperRun.decode(text)`: none for a file that does not read.
#[must_use]
pub fn decode_run(text: &str) -> Option<MapperRun> {
    kotlinx::decode(text, &JSON).ok()
}

impl MapperRun {
    /// `encode()`.
    ///
    /// # Errors
    ///
    /// None in practice: it holds whole numbers and words.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }

    /// `stale(deck, library)`: the run describes another deck, other scripts or another key version.
    #[must_use]
    pub fn stale(&self, deck: &str, library: &str) -> bool {
        deck != self.deck || library != self.library || self.keys != board_read::VERSION
    }

    /// `adopted(from, to)`: the run under the deck's print now when it was made under an earlier print of it.
    #[must_use]
    pub fn adopted(&self, from: &[String], to: &str) -> Self {
        if from.contains(&self.deck) && !to.is_empty() {
            Self { deck: to.to_string(), ..self.clone() }
        } else {
            self.clone()
        }
    }

    /// `reaching(passes)`: how many of the run's hands reach at least one board that passes.
    #[must_use]
    pub fn reaching(&self, passes: &dyn Fn(&BoardTraits) -> bool) -> i32 {
        let ok: Vec<bool> = self.traits.iter().map(passes).collect();
        let mut sum: i32 = 0;
        for p in &self.parts {
            sum = sum.wrapping_add(
                if p.ends.iter().any(|e| usize::try_from(*e).is_ok_and(|e| ok.get(e) == Some(&true))) {
                    p.hands
                } else {
                    0
                },
            );
        }
        sum
    }

    /// `share(passes)`.
    #[must_use]
    pub fn share(&self, passes: &dyn Fn(&BoardTraits) -> bool) -> Share {
        Share { hits: self.reaching(passes), of: self.hands }
    }

    /// `share(preset)`: the share of hands reaching a board that passes the preset's filters.
    #[must_use]
    pub fn share_of(&self, preset: &BoardPreset) -> Share {
        self.share(&|t| preset.filters.iter().all(|f| f.passes(t)))
    }

    /// `atLeast(t)`: the share of hands reaching a board at least as good as `t` on every trait where more is plainly
    /// better.
    #[must_use]
    pub fn at_least(&self, t: &BoardTraits) -> Share {
        self.share(&|o| MORE_IS_BETTER.iter().all(|h| o.get(h).unwrap_or(0.0) >= t.get(h).unwrap_or(0.0)))
    }

    /// `incomplete`: hands whose map was incomplete.
    #[must_use]
    pub fn incomplete(&self) -> i32 {
        let mut sum: i32 = 0;
        for p in self.parts.iter().filter(|p| !p.complete) {
            sum = sum.wrapping_add(p.hands);
        }
        sum
    }
}

/// `Share`: `hits` of `of` hands, with the 95 % Wilson range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Share {
    /// `hits`.
    pub hits: i32,
    /// `of`.
    pub of: i32,
}

impl Share {
    /// `share`.
    #[must_use]
    pub fn share(&self) -> f64 {
        if self.of == 0 { 0.0 } else { f64::from(self.hits) / f64::from(self.of) }
    }

    /// `range`.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        train_gate::wilson(self.share(), self.of, 1.96)
    }
}

/// `Mapper.scripts(deck, kit)`: the trusted scripts' print for the deck.
#[must_use]
pub fn scripts(deck: &GoldfishDeck, kit: &GoldfishKit) -> String {
    let mut all: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
    all.extend(deck.extra.iter().map(|c| kit.canonical(*c)));
    kit.library(&all)
}

/// `TRAIT_ORDER`: kinds of board by each head in [`HEADS`] order.
fn trait_order(a: &BoardTraits, b: &BoardTraits) -> std::cmp::Ordering {
    for h in HEADS {
        let c = jcompare(a.get(h).unwrap_or(0.0), b.get(h).unwrap_or(0.0));
        if c.is_ne() {
            return c;
        }
    }
    std::cmp::Ordering::Equal
}

/// `Mapper.Plan`: the run's deals, worked out before any map.
pub struct Plan<'k> {
    /// `main`.
    pub main: Vec<i32>,
    /// `extra`.
    pub extra: Vec<i32>,
    /// `maps`.
    pub maps: MapPlan<'k>,
    /// `hands`.
    pub hands: i32,
    /// `dealt`: each hand's part.
    pub dealt: Vec<usize>,
    /// `deals`: each part's deal.
    pub deals: Vec<MapDeal>,
    /// `counts`: the hands each part stands for.
    pub counts: Vec<i32>,
}

impl<'k> Plan<'k> {
    /// `Plan(setup, kit)`.
    #[must_use]
    pub fn new(setup: &MapperSetup, kit: &'k GoldfishKit) -> Self {
        let main: Vec<i32> = setup.deck.main.iter().map(|c| kit.canonical(*c)).collect();
        let key_as: Option<Vec<i32>> =
            setup.deck.key_as.as_ref().map(|k| k.iter().map(|c| kit.canonical(*c)).collect());
        let extra: Vec<i32> = setup.deck.extra.iter().map(|c| kit.canonical(*c)).collect();
        let maps = MapPlan::new(main.clone(), extra.clone(), kit, setup.budget, setup.depth, setup.prior.clone());
        let hands = setup.hands.clamp(1, MOST_HANDS);
        let reduce = GoldfishReduce::new(kit, &GoldfishDeck::new(main.clone(), extra.clone()));
        let mut by_key: HashMap<Vec<i32>, usize> = HashMap::new();
        let mut deals: Vec<MapDeal> = Vec::new();
        let mut counts: Vec<i32> = Vec::new();
        let mut parts_of: Vec<usize> = Vec::new();
        for j in 0..hands {
            let k = setup.start.wrapping_add(j);
            let hand = hands::hand(&main, setup.seed, k, setup.first, setup.deal, key_as.as_deref());
            let key = if maps.ordered { None } else { Some(reduce.reduce(&hand)) };
            if let Some(known) = key.as_ref().and_then(|k| by_key.get(k)).copied() {
                parts_of.push(known);
                counts[known] += 1;
                continue;
            }
            let mut fodder: Vec<i32> = hand.iter().copied().filter(|c| kit.inert(*c)).collect();
            fodder.sort_unstable();
            let mut engine: Vec<i32> = hand.iter().copied().filter(|c| !kit.inert(*c)).collect();
            engine.sort_unstable();
            let seed = if maps.ordered { hands::hand_seed(setup.seed, k) } else { setup.seed };
            parts_of.push(deals.len());
            if let Some(key) = key {
                by_key.insert(key, deals.len());
            }
            deals.push(MapDeal::new(engine, setup.first, seed, fodder));
            counts.push(1);
        }
        Self { main, extra, maps, hands, dealt: parts_of, deals, counts }
    }
}

/// `Mapper.runHere(setup, kit, library, now)`: every map in order, on this thread.
///
/// # Errors
///
/// A library going the other way that already holds boards, where Kotlin's `require` throws.
pub fn run_here(
    setup: &MapperSetup,
    kit: &GoldfishKit,
    library: &BoardLibrary,
    now: i64,
) -> Result<(MapperRun, BoardLibrary), String> {
    let plan = Plan::new(setup, kit);
    let never: Rc<dyn Fn() -> bool> = Rc::new(|| false);
    let dones = map_work::all(&plan.maps, &Crew::default(), &plan.deals, &never, &mut |_| {});
    fold(setup, kit, &plan, &dones, library, now)
}

/// `Mapper.run(setup, kit, library, workers, stop, now)`: as [`run_here`], on the setup's workers, `stop` asked between engine moves; what
/// was mapped is kept and a hand never mapped is left out.
///
/// # Errors
///
/// As [`run_here`].
pub fn run(
    setup: &MapperSetup,
    kit: &GoldfishKit,
    library: &BoardLibrary,
    stop: &Rc<dyn Fn() -> bool>,
    now: i64,
) -> Result<(MapperRun, BoardLibrary), String> {
    run_telling(setup, kit, library, stop, now, &mut |_, _| {})
}

/// [`run`], told after each deal mapped: how many are, of how many.
///
/// # Errors
///
/// As [`run_here`].
pub fn run_telling(
    setup: &MapperSetup,
    kit: &GoldfishKit,
    library: &BoardLibrary,
    stop: &Rc<dyn Fn() -> bool>,
    now: i64,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(MapperRun, BoardLibrary), String> {
    let plan = Plan::new(setup, kit);
    let total = plan.deals.len();
    let dones = map_work::all(&plan.maps, &setup.crew, &plan.deals, stop, &mut |n| progress(n, total));
    fold(setup, kit, &plan, &dones, library, now)
}

fn fold(
    setup: &MapperSetup,
    kit: &GoldfishKit,
    plan: &Plan,
    dones: &[Option<MapDone>],
    library: &BoardLibrary,
    at: i64,
) -> Result<(MapperRun, BoardLibrary), String> {
    let mut all = plan.main.clone();
    all.extend(plan.extra.iter().copied());
    let scripts = kit.library(&all);
    let mut lib = library.rebased(&setup.deck.fingerprint, &scripts);
    if lib.boards.is_empty() && lib.first != setup.first {
        lib = BoardLibrary { first: setup.first, ..lib };
    }
    if lib.deck_id.is_empty() {
        lib = BoardLibrary { deck_id: setup.deck.id.clone().unwrap_or_default(), ..lib };
    }
    let run = lib.runs.wrapping_add(1);
    let kept: Vec<usize> = (0..dones.len()).filter(|i| dones[*i].is_some()).collect();
    let mut traits: Vec<BoardTraits> = Vec::new();
    let mut met: HashSet<BoardTraits> = HashSet::new();
    for i in &kept {
        for e in &dones[*i].as_ref().expect("kept").ends {
            let t = e.traits.untested();
            if met.insert(t.clone()) {
                traits.push(t);
            }
        }
    }
    traits.sort_by(trait_order);
    let places: HashMap<&BoardTraits, usize> = traits.iter().enumerate().map(|(i, t)| (t, i)).collect();
    let mut standing = Standing::of(&lib, true);
    let mut added: Vec<String> = Vec::new();
    let mut renumber: Vec<i32> = vec![-1; dones.len()];
    let mut parts: Vec<RunPart> = Vec::new();
    for (j, i) in kept.iter().enumerate() {
        renumber[*i] = i32::try_from(j).expect("a part");
        let d = dones[*i].as_ref().expect("kept");
        let taken = standing.admits(&d.ends);
        if !taken.is_empty() {
            lib = lib.add(&d.deal, &taken, run, at)?;
            added.extend(taken.iter().filter(|e| !standing.knows(&e.key)).map(|e| e.key.clone()));
            standing.took(&lib, &taken);
        }
        let mut ends: Vec<i32> = Vec::new();
        for e in &d.ends {
            let x = i32::try_from(places[&e.traits.untested()]).expect("a few kinds of board");
            if !ends.contains(&x) {
                ends.push(x);
            }
        }
        ends.sort_unstable();
        parts.push(RunPart {
            cards: d.deal.hand.clone(),
            fodder: d.deal.fodder.clone(),
            hands: plan.counts[*i],
            ends,
            complete: d.complete,
            moves: d.moves,
        });
    }
    let dealt: Vec<i32> = plan.dealt.iter().map(|p| renumber[*p]).collect();
    let mut added_sorted = added;
    added_sorted.sort_by(|a, b| kotlin::compare(a, b));
    added_sorted.dedup();
    let mut moves: i64 = 0;
    for p in &parts {
        moves = moves.wrapping_add(i64::from(p.moves));
    }
    let result = MapperRun {
        deal: setup.deal,
        deck_id: setup.deck.id.clone().unwrap_or_default(),
        deck: setup.deck.fingerprint.clone(),
        library: scripts,
        first: setup.first,
        hands: i32::try_from(dealt.iter().filter(|p| **p >= 0).count()).expect("a few hands"),
        seed: setup.seed,
        budget: setup.budget,
        traits,
        added: added_sorted,
        stopped: kept.len() < dones.len(),
        parts,
        dealt,
        moves,
        ms: 0,
        at,
        ..MapperRun::default()
    };
    Ok((result, lib))
}
