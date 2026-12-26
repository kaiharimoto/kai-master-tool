//! `core/duel/mapper/compare/VersionCompare.kt`: "is B better than A?" on the same hands. The Mapper run over two
//! versions of a deck, hand k of each dealt from the same keys, compared hand by hand, stopping once the answer is
//! known; with the coverage guard that refuses a comparison the scripts would bias, and the cache of maps.
//!
//! The maps are the setup's crew's ([`super::super::map_work`]), the same answers however many there are. The kinds of board
//! each version reached are a Kotlin `HashSet`, and are given in its order: what lists the first few of them lists the same.
//!
//! Parity lane: `mapper-compare`.

use crate::duel::mapper::map_work::Crew;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use crate::duel::effects::goldfish::deck::{GoldfishDeck, GoldfishReduce};
use crate::duel::effects::goldfish::hands;
use crate::duel::effects::goldfish::kit::{BLANK, GoldfishKit};
use crate::kotlin::java_hash_map::JavaHashMap;

use super::super::board_query::BoardPreset;
use super::super::board_read::BoardTraits;
use super::super::map_deal::MapDeal;
use super::super::map_search;
use super::super::map_work::{self, MapDone, MapPlan};
use super::super::mapper::{self, MapperRun, MapperSetup, Plan};
use super::super::starter_table;
use super::super::stress::stress_deal::StressDeal;
use super::super::stress::stress_search::{self, StressSearch};
use super::field_hold::{FieldHold, Held};
use super::paired::{self, HandAnswer, Paired};

/// `CompareAsk`: what a hand is asked, named for the person.
#[derive(Clone)]
pub struct CompareAsk {
    /// `name`.
    pub name: String,
    /// `atLeast`: the interruptions an interruptions ask needs.
    pub at_least: Option<i32>,
    /// `passes`.
    pub passes: Rc<dyn Fn(&BoardTraits) -> bool>,
}

impl CompareAsk {
    /// `CompareAsk.interruptions(n)`.
    #[must_use]
    pub fn interruptions(n: i32) -> Self {
        Self {
            name: if n == 1 { "at least 1 interruption".to_string() } else { format!("at least {n} interruptions") },
            at_least: Some(n),
            passes: Rc::new(move |t| t.interruptions >= n),
        }
    }

    /// `CompareAsk.of(preset)`: a preset's filters.
    #[must_use]
    pub fn of(preset: &BoardPreset) -> Self {
        let filters = preset.filters.clone();
        Self {
            name: if crate::kotlin::is_blank(&preset.name) { "the ask".to_string() } else { preset.name.clone() },
            at_least: None,
            passes: Rc::new(move |t| filters.iter().all(|f| f.passes(t))),
        }
    }

    /// `CompareAsk.ANY`: a body or a card set.
    #[must_use]
    pub fn any() -> Self {
        Self {
            name: "any board".to_string(),
            at_least: None,
            passes: Rc::new(|t| t.bodies + t.set + t.interruptions > 0),
        }
    }
}

/// `DeckChange`: copies of `out` cut, of `into` added, or both, a swap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeckChange {
    /// `out`.
    pub out: Option<i32>,
    /// `into`.
    pub into: Option<i32>,
    /// `copies`.
    pub copies: i32,
}

impl DeckChange {
    /// `DeckChange(out, into, copies)`.
    ///
    /// # Errors
    ///
    /// A change that neither cuts nor adds, where Kotlin's `require` throws.
    pub fn new(out: Option<i32>, into: Option<i32>, copies: i32) -> Result<Self, String> {
        if out.is_none() && into.is_none() {
            return Err("a change cuts a card, adds one, or both".to_string());
        }
        Ok(Self { out, into, copies })
    }
}

/// `Variants.Diff`: what one deck has that another has not, by card and copies, each in the order first met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    /// `removed`.
    pub removed: Vec<(i32, i32)>,
    /// `added`.
    pub added: Vec<(i32, i32)>,
}

impl Diff {
    /// `cards`.
    #[must_use]
    pub fn cards(&self) -> Vec<i32> {
        let mut out: Vec<i32> = self.removed.iter().map(|x| x.0).collect();
        for (c, _) in &self.added {
            if !out.contains(c) {
                out.push(*c);
            }
        }
        out
    }

    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.added.is_empty()
    }
}

/// `Variants.apply(deck, changes, isExtra)`: the deck with the changes made; none when one cuts more than it holds.
#[must_use]
pub fn apply(deck: &GoldfishDeck, changes: &[DeckChange], is_extra: &dyn Fn(i32) -> bool) -> Option<GoldfishDeck> {
    let mut main = deck.main.clone();
    let mut keys = deck.key_as.clone().filter(|k| k.len() == deck.main.len()).unwrap_or_else(|| deck.main.clone());
    let mut extra = deck.extra.clone();
    for c in changes {
        if let (Some(out), Some(into)) = (c.out, c.into)
            && !is_extra(out)
            && !is_extra(into)
        {
            for _ in 0..c.copies {
                let i = main.iter().rposition(|x| *x == out)?;
                main[i] = into;
            }
            continue;
        }
        if let Some(out) = c.out {
            if is_extra(out) {
                for _ in 0..c.copies {
                    let i = extra.iter().position(|x| *x == out)?;
                    extra.remove(i);
                }
            } else {
                for _ in 0..c.copies {
                    let i = main.iter().rposition(|x| *x == out)?;
                    main.remove(i);
                    keys.remove(i);
                }
            }
        }
        if let Some(into) = c.into {
            for _ in 0..c.copies {
                if is_extra(into) {
                    extra.push(into);
                } else {
                    main.push(into);
                    keys.push(into);
                }
            }
        }
    }
    let key_as = if keys == main { None } else { Some(keys) };
    Some(GoldfishDeck { main, extra, id: deck.id.clone(), name: deck.name.clone(), key_as, ..GoldfishDeck::default() })
}

fn counts(list: &[i32]) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = Vec::new();
    for c in list {
        match out.iter_mut().find(|(k, _)| k == c) {
            Some(e) => e.1 += 1,
            None => out.push((*c, 1)),
        }
    }
    out
}

/// `Variants.diff(a, b, canonical)`: what `b` has that `a` has not, and the reverse, Main and Extra Deck together.
#[must_use]
pub fn diff(a: &GoldfishDeck, b: &GoldfishDeck, canonical: &dyn Fn(i32) -> i32) -> Diff {
    let all = |d: &GoldfishDeck| d.main.iter().chain(d.extra.iter()).map(|c| canonical(*c)).collect::<Vec<_>>();
    let (ca, cb) = (counts(&all(a)), counts(&all(b)));
    let of = |m: &[(i32, i32)], k: i32| m.iter().find(|(x, _)| *x == k).map_or(0, |e| e.1);
    let removed = ca.iter().filter_map(|(k, n)| Some((*k, n - of(&cb, *k))).filter(|e| e.1 > 0)).collect();
    let added = cb.iter().filter_map(|(k, n)| Some((*k, n - of(&ca, *k))).filter(|e| e.1 > 0)).collect();
    Diff { removed, added }
}

/// `CoverageGuard.Check`: what a comparison can and cannot say, before it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// `unwritten`: differing cards inert but not blanks.
    pub unwritten: Vec<i32>,
    /// `questions`: what the comparison cannot value, in words.
    pub questions: Vec<String>,
    /// `diff`.
    pub diff: Diff,
}

impl Check {
    /// `ok`: whether the comparison may run.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.unwritten.is_empty() && !self.diff.is_empty()
    }
}

/// `CoverageGuard.check(a, b, kit)`.
#[must_use]
pub fn check(a: &GoldfishDeck, b: &GoldfishDeck, kit: &GoldfishKit) -> Check {
    let d = diff(a, b, &|c| kit.canonical(c));
    let canon = |x: &GoldfishDeck| {
        GoldfishDeck::new(
            x.main.iter().map(|c| kit.canonical(*c)).collect(),
            x.extra.iter().map(|c| kit.canonical(*c)).collect(),
        )
    };
    let reduce_a = GoldfishReduce::new(kit, &canon(a));
    let reduce_b = GoldfishReduce::new(kit, &canon(b));
    let unwritten = |c: i32, r: &GoldfishReduce| c != BLANK && kit.inert(c) && !r.blank(c);
    let mut bad: Vec<i32> = d.removed.iter().map(|e| e.0).filter(|c| unwritten(*c, &reduce_a)).collect();
    for c in d.added.iter().map(|e| e.0).filter(|c| unwritten(*c, &reduce_b)) {
        bad.push(c);
    }
    bad.sort_unstable();
    bad.dedup();
    let engine_a = starter_table::engine(&a.main, kit);
    let engine_b = starter_table::engine(&b.main, kit);
    let out_engine: Vec<i32> = d.removed.iter().map(|e| e.0).filter(|c| engine_a.contains(c)).collect();
    let in_engine: Vec<i32> = d.added.iter().map(|e| e.0).filter(|c| engine_b.contains(c)).collect();
    let out_other: Vec<i32> = d.removed.iter().map(|e| e.0).filter(|c| !engine_a.contains(c) && *c != BLANK).collect();
    let in_other: Vec<i32> = d.added.iter().map(|e| e.0).filter(|c| !engine_b.contains(c) && *c != BLANK).collect();
    let names = |v: &[i32]| v.iter().map(|c| kit.name(*c)).collect::<Vec<_>>().join(", ");
    let mut questions: Vec<String> = Vec::new();
    if !out_engine.is_empty() && in_engine.is_empty() && !in_other.is_empty() {
        questions.push(format!(
            "The goldfish cannot value {} with no opponent: what {} worth in that slot is a stress test or a Shootout question.",
            names(&in_other),
            if in_other.len() == 1 { "it is" } else { "they are" }
        ));
    }
    if !in_engine.is_empty() && out_engine.is_empty() && !out_other.is_empty() {
        questions.push(format!(
            "The goldfish cannot value {} with no opponent: what is lost by cutting {} is a stress test or a Shootout question.",
            names(&out_other),
            if out_other.len() == 1 { "it" } else { "them" }
        ));
    }
    Check { unwritten: bad, questions, diff: d }
}

/// `ChangedHand`: a hand whose answer changed between the versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedHand {
    /// `k`.
    pub k: i32,
    /// `a`.
    pub a: HandAnswer,
    /// `b`.
    pub b: HandAnswer,
    /// `handA`.
    pub hand_a: Vec<i32>,
    /// `handB`.
    pub hand_b: Vec<i32>,
    /// `held`.
    pub held: Option<i32>,
}

/// `CompareSetup.STRESS_BUDGET`: engine moves for one hand's stress test in a comparison.
pub const STRESS_BUDGET: i32 = 10_000;

/// `CompareSetup`: what a comparison asks.
#[derive(Clone)]
pub struct CompareSetup {
    /// `a`.
    pub a: GoldfishDeck,
    /// `b`.
    pub b: GoldfishDeck,
    /// `ask`.
    pub ask: CompareAsk,
    /// `first`.
    pub first: bool,
    /// `seed`.
    pub seed: i64,
    /// `batch`.
    pub batch: i32,
    /// `most`.
    pub most: i32,
    /// `budget`.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `recheck`.
    pub recheck: i32,
    /// `sequential`.
    pub sequential: bool,
    /// `against`.
    pub against: Option<FieldHold>,
    /// `stressBudget`.
    pub stress_budget: i32,
    /// `workers`: who maps. No answer is another for it.
    pub crew: Crew,
}

impl CompareSetup {
    /// `CompareSetup(a, b, ask)` with every other field its default.
    ///
    /// # Errors
    ///
    /// None here; see [`Self::validated`].
    pub fn new(a: GoldfishDeck, b: GoldfishDeck, ask: CompareAsk) -> Self {
        Self {
            a,
            b,
            ask,
            first: true,
            seed: 1,
            batch: 200,
            most: 4_000,
            budget: map_search::DEFAULT_BUDGET,
            depth: map_search::DEFAULT_DEPTH,
            recheck: 5,
            sequential: true,
            against: None,
            stress_budget: STRESS_BUDGET,
            crew: Crew::default(),
        }
    }

    /// The setup as Kotlin's constructor checks it.
    ///
    /// # Errors
    ///
    /// A field's interruptions held against an ask that is not an interruptions ask, where Kotlin's `require` throws.
    pub fn validated(self) -> Result<Self, String> {
        if self.against.is_some() && self.ask.at_least.is_none() {
            return Err("only an interruptions ask can be answered through an interruption".to_string());
        }
        Ok(self)
    }
}

/// `Comparison`: the pairs, the hands that changed, whether it settled or was stopped, and what it cost.
#[derive(Debug, Clone)]
pub struct Comparison {
    /// `paired`.
    pub paired: Paired,
    /// `changed`.
    pub changed: Vec<ChangedHand>,
    /// `settled`.
    pub settled: bool,
    /// `stopped`.
    pub stopped: bool,
    /// `mappedA`.
    pub mapped_a: i32,
    /// `mappedB`.
    pub mapped_b: i32,
    /// `cachedA`.
    pub cached_a: i32,
    /// `cachedB`.
    pub cached_b: i32,
    /// `moves`.
    pub moves: i64,
    /// `ms`: reported only; 0 here, where no clock is read.
    pub ms: i64,
    /// `rechecked`.
    pub rechecked: i32,
    /// `guard`.
    pub guard: Option<Check>,
    /// `kindsA`, in Kotlin's set's order.
    pub kinds_a: Vec<BoardTraits>,
    /// `kindsB`, in Kotlin's set's order.
    pub kinds_b: Vec<BoardTraits>,
    /// `held`.
    pub held: i32,
    /// `stressedA`.
    pub stressed_a: i32,
    /// `stressedB`.
    pub stressed_b: i32,
}

impl Comparison {
    /// `kindsLost`: kinds of board A reached that no hand of B did.
    #[must_use]
    pub fn kinds_lost(&self) -> Vec<BoardTraits> {
        self.kinds_a.iter().filter(|k| !self.kinds_b.contains(k)).cloned().collect()
    }
}

/// `MapCache.Entry`: every kind of board a map reached, whether it was complete, and its cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// `traits`.
    pub traits: Vec<BoardTraits>,
    /// `complete`.
    pub complete: bool,
    /// `moves`.
    pub moves: i32,
}

/// `MapCache.Stressed`: a hand's stress test as a comparison reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stressed {
    /// `guarantee`.
    pub guarantee: i32,
    /// `complete`.
    pub complete: bool,
    /// `moves`.
    pub moves: i32,
}

/// A `LinkedHashMap` that lets its oldest go past a capacity.
#[derive(Debug, Clone)]
struct Bounded<V> {
    order: VecDeque<String>,
    map: HashMap<String, V>,
}

impl<V> Bounded<V> {
    fn new() -> Self {
        Self { order: VecDeque::new(), map: HashMap::new() }
    }

    fn put(&mut self, key: String, v: V, capacity: usize) {
        if self.map.insert(key.clone(), v).is_none() {
            self.order.push_back(key);
        }
        while self.map.len() > capacity {
            let Some(oldest) = self.order.pop_front() else { break };
            self.map.remove(&oldest);
        }
    }
}

/// `MapCache(capacity)`: maps kept by what they depend on, the oldest let go past `capacity`.
#[derive(Debug, Clone)]
pub struct MapCache {
    capacity: usize,
    entries: Bounded<Entry>,
    stressed: Bounded<Stressed>,
}

impl Default for MapCache {
    fn default() -> Self {
        Self::new(200_000)
    }
}

impl MapCache {
    /// `MapCache(capacity)`.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self { capacity, entries: Bounded::new(), stressed: Bounded::new() }
    }

    /// `stressed(deck, hand)`.
    #[must_use]
    pub fn stressed(&self, deck: &str, hand: &str) -> Option<Stressed> {
        self.stressed.map.get(&format!("{deck}#{hand}")).copied()
    }

    /// `putStressed(deck, hand, s)`.
    pub fn put_stressed(&mut self, deck: &str, hand: &str, s: Stressed) {
        self.stressed.put(format!("{deck}#{hand}"), s, self.capacity);
    }

    /// `get(deck, hand)`.
    #[must_use]
    pub fn get(&self, deck: &str, hand: &str) -> Option<Entry> {
        self.entries.map.get(&format!("{deck}#{hand}")).cloned()
    }

    /// `put(deck, hand, e)`.
    pub fn put(&mut self, deck: &str, hand: &str, e: Entry) {
        self.entries.put(format!("{deck}#{hand}"), e, self.capacity);
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.entries.map.len()
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.entries = Bounded::new();
        self.stressed = Bounded::new();
    }
}

fn sorted_text(v: &[i32]) -> String {
    let mut s = v.to_vec();
    s.sort_unstable();
    s.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
}

/// `MapCache.deckKey(pickable, extra, scripts, first)`.
#[must_use]
pub fn deck_key(pickable: &[i32], extra: &[i32], scripts: &str, first: bool) -> String {
    format!("{}|{}|{scripts}|{}", sorted_text(pickable), sorted_text(extra), if first { 1 } else { 2 })
}

/// `MapCache.handKey(engine, first, seed, budget, depth)`.
#[must_use]
pub fn hand_key(engine: &[i32], first: bool, seed: Option<i64>, budget: i32, depth: i32) -> String {
    format!(
        "{}|{}|{}|{budget}|{depth}",
        sorted_text(engine),
        if first { 1 } else { 2 },
        seed.map_or("-".to_string(), |s| s.to_string())
    )
}

/// One batch of one version: each hand's answer and its cards, and the part each hand was.
struct Batch {
    answers: Vec<HandAnswer>,
    hands: Vec<Vec<i32>>,
    parts: Vec<usize>,
    deals: Vec<MapDeal>,
}

/// One version as the comparison maps it.
struct Side<'k> {
    deck: GoldfishDeck,
    kit: &'k GoldfishKit,
    main: Vec<i32>,
    extra: Vec<i32>,
    key_as: Option<Vec<i32>>,
    maps: MapPlan<'k>,
    reduce: GoldfishReduce<'k>,
    deck_key: String,
    mapped: i32,
    cached: i32,
    moves: i64,
    kinds: Vec<BoardTraits>,
    stressed: i32,
}

/// What a `HashSet` they were added to one after another would go through them in.
fn in_a_set(kinds: &[BoardTraits]) -> Vec<BoardTraits> {
    let mut set: JavaHashMap<&BoardTraits, ()> = JavaHashMap::new();
    for kind in kinds {
        set.put(kind, ());
    }
    set.iter().map(|(kind, ())| (*kind).clone()).collect()
}

impl<'k> Side<'k> {
    fn new(deck: &GoldfishDeck, setup: &CompareSetup, kit: &'k GoldfishKit) -> Self {
        let main: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
        let extra: Vec<i32> = deck.extra.iter().map(|c| kit.canonical(*c)).collect();
        let key_as = deck.key_as.as_ref().map(|k| k.iter().map(|c| kit.canonical(*c)).collect());
        let maps = MapPlan::new(main.clone(), extra.clone(), kit, setup.budget, setup.depth, map_search::none());
        let plain = GoldfishDeck::new(main.clone(), extra.clone());
        let reduce = GoldfishReduce::new(kit, &plain);
        let pickable: Vec<i32> = main.iter().copied().filter(|c| !reduce.blank(*c)).collect();
        let deck_key = deck_key(&pickable, &extra, &mapper::scripts(&plain, kit), setup.first);
        Self {
            deck: deck.clone(),
            kit,
            main,
            extra,
            key_as,
            maps,
            reduce,
            deck_key,
            mapped: 0,
            cached: 0,
            moves: 0,
            kinds: Vec::new(),
            stressed: 0,
        }
    }

    fn keep_kind(&mut self, t: &BoardTraits) {
        if !self.kinds.contains(t) {
            self.kinds.push(t.clone());
        }
    }

    fn answer(ask: &CompareAsk, e: &Entry) -> HandAnswer {
        if e.traits.iter().any(|t| (ask.passes)(t)) {
            HandAnswer::Yes
        } else if !e.complete {
            HandAnswer::Undecided
        } else {
            HandAnswer::No
        }
    }

    fn entry_of(d: &MapDone) -> Entry {
        let mut traits: Vec<BoardTraits> = Vec::new();
        for e in &d.ends {
            let t = e.traits.untested();
            if !traits.contains(&t) {
                traits.push(t);
            }
        }
        Entry { traits, complete: d.complete, moves: d.moves }
    }

    fn batch(
        &mut self,
        setup: &CompareSetup,
        cache: &mut MapCache,
        start: i32,
        n: i32,
        stop: &Rc<dyn Fn() -> bool>,
    ) -> Option<Batch> {
        let ms = MapperSetup {
            first: setup.first,
            hands: n,
            seed: setup.seed,
            budget: setup.budget,
            depth: setup.depth,
            deal: hands::DEAL,
            start,
            ..MapperSetup::new(self.deck.clone())
        };
        let plan = Plan::new(&ms, self.kit);
        let keys: Vec<String> = plan
            .deals
            .iter()
            .map(|d| {
                hand_key(
                    &self.reduce.reduce(&d.dealt()),
                    d.first,
                    if self.maps.ordered { Some(d.seed) } else { None },
                    setup.budget,
                    setup.depth,
                )
            })
            .collect();
        let mut results: Vec<Option<Entry>> = vec![None; plan.deals.len()];
        let mut misses: Vec<usize> = Vec::new();
        for i in 0..plan.deals.len() {
            if let Some(hit) = cache.get(&self.deck_key, &keys[i]) {
                results[i] = Some(hit);
                self.cached += 1;
            } else {
                misses.push(i);
            }
        }
        if !misses.is_empty() {
            let deals: Vec<MapDeal> = misses.iter().map(|i| plan.deals[*i].clone()).collect();
            let done = map_work::all(&self.maps, &setup.crew, &deals, stop, &mut |_| {});
            for (j, i) in misses.iter().enumerate() {
                let d = done[j].as_ref()?;
                let e = Self::entry_of(d);
                if d.complete || !stop() {
                    cache.put(&self.deck_key, &keys[*i], e.clone());
                }
                results[*i] = Some(e);
                self.mapped += 1;
                self.moves += i64::from(d.moves);
            }
        }
        let count = usize::try_from(n).expect("a batch");
        let answers: Vec<HandAnswer> = (0..count)
            .map(|k| Self::answer(&setup.ask, results[plan.dealt[k]].as_ref().expect("every part mapped")))
            .collect();
        for r in results.iter().flatten() {
            for t in &r.traits {
                self.keep_kind(t);
            }
        }
        let hands: Vec<Vec<i32>> = (0..n)
            .map(|k| hands::hand(&self.main, setup.seed, start + k, setup.first, hands::DEAL, self.key_as.as_deref()))
            .collect();
        Some(Batch { answers, hands, parts: plan.dealt, deals: plan.deals })
    }

    fn recheck(
        &mut self,
        setup: &CompareSetup,
        cache: &mut MapCache,
        b: &mut Batch,
        which: &[usize],
        stop: &Rc<dyn Fn() -> bool>,
    ) {
        if which.is_empty() {
            return;
        }
        let budget = setup.budget.wrapping_mul(setup.recheck);
        let wider =
            MapPlan::new(self.main.clone(), self.extra.clone(), self.kit, budget, setup.depth, map_search::none());
        let mut parts: Vec<usize> = Vec::new();
        for i in which {
            if !parts.contains(&b.parts[*i]) {
                parts.push(b.parts[*i]);
            }
        }
        let keys: Vec<String> = parts
            .iter()
            .map(|p| {
                let d = &b.deals[*p];
                hand_key(
                    &self.reduce.reduce(&d.dealt()),
                    setup.first,
                    if wider.ordered { Some(d.seed) } else { None },
                    budget,
                    setup.depth,
                )
            })
            .collect();
        let mut results: HashMap<usize, Entry> = HashMap::new();
        let mut misses: Vec<usize> = Vec::new();
        for (j, p) in parts.iter().enumerate() {
            if let Some(hit) = cache.get(&self.deck_key, &keys[j]) {
                results.insert(*p, hit);
                self.cached += 1;
            } else {
                misses.push(j);
            }
        }
        if !misses.is_empty() {
            let deals: Vec<MapDeal> = misses.iter().map(|j| b.deals[parts[*j]].clone()).collect();
            let done = map_work::all(&wider, &setup.crew, &deals, stop, &mut |_| {});
            for (m, j) in misses.iter().enumerate() {
                let Some(d) = done[m].as_ref() else { continue };
                let e = Self::entry_of(d);
                if d.complete || !stop() {
                    cache.put(&self.deck_key, &keys[*j], e.clone());
                }
                results.insert(parts[*j], e);
                self.mapped += 1;
                self.moves += i64::from(d.moves);
            }
        }
        for i in which {
            if let Some(e) = results.get(&b.parts[*i]) {
                b.answers[*i] = Self::answer(&setup.ask, e);
                for t in &e.traits {
                    self.keep_kind(t);
                }
            }
        }
    }

    fn stress_key(&self, setup: &CompareSetup, deal: &MapDeal, h: &Held, need: i32) -> String {
        let seed = if self.maps.ordered { Some(deal.seed) } else { None };
        format!(
            "{}|vs:{}:{}|{}|{need}",
            hand_key(&self.reduce.reduce(&deal.dealt()), deal.first, seed, setup.budget, setup.depth),
            h.key(),
            self.kit.library(&h.cards()),
            setup.stress_budget
        )
    }

    fn stress(
        &mut self,
        setup: &CompareSetup,
        cache: &mut MapCache,
        b: &mut Batch,
        holds: &[Option<Held>],
        stop: &Rc<dyn Fn() -> bool>,
    ) {
        let Some(need) = setup.ask.at_least else { return };
        let mut jobs: Vec<((usize, i32), String)> = Vec::new();
        for (i, h) in holds.iter().enumerate() {
            if let Some(h) = h
                && b.answers[i] == HandAnswer::Yes
            {
                let job = (b.parts[i], h.card);
                if !jobs.iter().any(|(j, _)| *j == job) {
                    let key = self.stress_key(setup, &b.deals[b.parts[i]], h, need);
                    jobs.push((job, key));
                }
            }
        }
        if jobs.is_empty() {
            return;
        }
        let mut results: Vec<((usize, i32), Stressed)> = Vec::new();
        let mut misses: Vec<(usize, i32)> = Vec::new();
        for (job, key) in &jobs {
            match cache.stressed(&self.deck_key, key) {
                Some(r) => results.push((*job, r)),
                None => misses.push(*job),
            }
        }
        if !misses.is_empty() {
            let (deals, budget) = (&b.deals, setup.stress_budget);
            let one = |plan: &MapPlan<'_>, j: usize, halt: &Rc<dyn Fn() -> bool>| {
                let (part, card) = misses[j];
                let (deal, main, extra, kit) = (&deals[part], &plan.main, &plan.extra, plan.kit);
                let set =
                    stress_search::Settings { budget, cancelled: halt.clone(), ..stress_search::Settings::default() };
                let mut search = StressSearch::new(kit, set);
                let t = StressDeal { deal: deal.clone(), against: vec![card] }
                    .table(main, extra, kit)
                    .expect("a stress deal");
                let fodder = deal.fodder_uids(&deal.table(main, extra, kit).expect("a deal"));
                let r = search.test(&t, &fodder, Some(need));
                Stressed { guarantee: r.guarantee, complete: r.complete, moves: r.moves }
            };
            let done = map_work::each(&self.maps, &setup.crew, misses.len(), stop, &one, &mut |_| {});
            for (j, job) in misses.iter().enumerate() {
                let Some(r) = done[j] else { continue };
                if r.complete || !stop() {
                    let key = &jobs.iter().find(|(x, _)| x == job).expect("a job").1;
                    cache.put_stressed(&self.deck_key, key, r);
                }
                results.push((*job, r));
                self.stressed += 1;
                self.moves += i64::from(r.moves);
            }
        }
        for (i, h) in holds.iter().enumerate() {
            let Some(h) = h else { continue };
            if b.answers[i] != HandAnswer::Yes {
                continue;
            }
            let Some(r) = results.iter().find(|(j, _)| *j == (b.parts[i], h.card)).map(|x| x.1) else {
                b.answers[i] = HandAnswer::Undecided;
                continue;
            };
            b.answers[i] = if r.guarantee >= need {
                HandAnswer::Yes
            } else if r.complete {
                HandAnswer::No
            } else {
                HandAnswer::Undecided
            };
        }
    }
}

/// `VersionCompare.run(setup, kit, cache, workers, stop)`: the two versions compared on the setup's workers, the maps kept
/// in `cache`; refused, an empty comparison carrying the guard's check, when the guard says it would be biased.
#[must_use]
pub fn run(setup: &CompareSetup, kit: &GoldfishKit, cache: &mut MapCache, stop: &Rc<dyn Fn() -> bool>) -> Comparison {
    run_telling(setup, kit, cache, stop, &mut |_| {})
}

/// `CompareProgress`: how far a comparison has got.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    /// `hands`: paired so far.
    pub hands: i32,
    /// `most`: at most this many.
    pub most: i32,
    /// `paired`: the counts so far.
    pub paired: Paired,
}

/// [`run`], told after each batch.
#[must_use]
#[allow(clippy::too_many_lines)] // Kotlin's one function, kept whole so the two read side by side.
pub fn run_telling(
    setup: &CompareSetup,
    kit: &GoldfishKit,
    cache: &mut MapCache,
    stop: &Rc<dyn Fn() -> bool>,
    progress: &mut dyn FnMut(Progress),
) -> Comparison {
    let guard = check(&setup.a, &setup.b, kit);
    if !guard.ok() {
        return Comparison {
            paired: Paired::default(),
            changed: Vec::new(),
            settled: false,
            stopped: false,
            mapped_a: 0,
            mapped_b: 0,
            cached_a: 0,
            cached_b: 0,
            moves: 0,
            ms: 0,
            rechecked: 0,
            guard: Some(guard),
            kinds_a: Vec::new(),
            kinds_b: Vec::new(),
            held: 0,
            stressed_a: 0,
            stressed_b: 0,
        };
    }
    let mut side_a = Side::new(&setup.a, setup, kit);
    let mut side_b = Side::new(&setup.b, setup, kit);
    let mut paired = Paired::default();
    let mut changed: Vec<ChangedHand> = Vec::new();
    let mut start = 0;
    let mut stopped = false;
    let mut rechecked = 0;
    let mut held = 0;
    let most = setup.most.clamp(1, mapper::MOST_HANDS);
    while start < most {
        if stop() {
            stopped = true;
            break;
        }
        let n = setup.batch.max(1).min(most - start);
        let a = side_a.batch(setup, cache, start, n, stop);
        let b = side_b.batch(setup, cache, start, n, stop);
        let (Some(mut a), Some(mut b)) = (a, b) else {
            stopped = true;
            break;
        };
        let count = usize::try_from(n).expect("a batch");
        let again: Vec<usize> = (0..count)
            .filter(|i| {
                a.answers[*i] != b.answers[*i]
                    && (a.answers[*i] == HandAnswer::Undecided || b.answers[*i] == HandAnswer::Undecided)
            })
            .collect();
        if !again.is_empty() && setup.recheck > 1 {
            rechecked += i32::try_from(again.len()).expect("a batch");
            let which_a: Vec<usize> =
                again.iter().copied().filter(|i| a.answers[*i] == HandAnswer::Undecided).collect();
            side_a.recheck(setup, cache, &mut a, &which_a, stop);
            let which_b: Vec<usize> =
                again.iter().copied().filter(|i| b.answers[*i] == HandAnswer::Undecided).collect();
            side_b.recheck(setup, cache, &mut b, &which_b, stop);
        }
        let holds: Option<Vec<Option<Held>>> =
            setup.against.as_ref().map(|f| (0..n).map(|i| f.on(setup.seed, start + i)).collect());
        if let Some(holds) = &holds {
            held += i32::try_from(holds.iter().filter(|h| h.is_some()).count()).expect("a batch");
            side_a.stress(setup, cache, &mut a, holds, stop);
            side_b.stress(setup, cache, &mut b, holds, stop);
            if stop() {
                stopped = true;
                break;
            }
        }
        paired = paired.plus(&Paired::of(&a.answers, &b.answers).expect("one batch's hands"));
        for i in 0..count {
            if (a.answers[i] == HandAnswer::Yes) != (b.answers[i] == HandAnswer::Yes) {
                changed.push(ChangedHand {
                    k: start + i32::try_from(i).expect("a batch"),
                    a: a.answers[i],
                    b: b.answers[i],
                    hand_a: a.hands[i].clone(),
                    hand_b: b.hands[i].clone(),
                    held: holds.as_ref().and_then(|h| h[i].as_ref().map(|x| x.card)),
                });
            }
        }
        start += n;
        progress(Progress { hands: start, most, paired });
        if setup.sequential && paired.settled(paired::CLOSE, paired::FIRST_LOOK) {
            break;
        }
    }
    Comparison {
        paired,
        changed,
        settled: paired.settled(paired::CLOSE, paired::FIRST_LOOK),
        stopped,
        mapped_a: side_a.mapped,
        mapped_b: side_b.mapped,
        cached_a: side_a.cached,
        cached_b: side_b.cached,
        moves: side_a.moves + side_b.moves,
        ms: 0,
        rechecked,
        guard: Some(guard),
        kinds_a: in_a_set(&side_a.kinds),
        kinds_b: in_a_set(&side_b.kinds),
        held,
        stressed_a: side_a.stressed,
        stressed_b: side_b.stressed,
    }
}

/// `VersionCompare.answers(run, ask)`: each hand's answer in a kept run, in deal order; none for a hand never reached.
#[must_use]
pub fn answers(run: &MapperRun, ask: &CompareAsk) -> Vec<Option<HandAnswer>> {
    let ok: Vec<bool> = run.traits.iter().map(|t| (ask.passes)(t)).collect();
    run.dealt
        .iter()
        .map(|p| {
            let p = usize::try_from(*p).ok()?;
            // A hand a damaged run does not hold was never reached either (B644).
            let part = run.parts.get(p)?;
            Some(if part.ends.iter().any(|e| usize::try_from(*e).is_ok_and(|e| ok.get(e) == Some(&true))) {
                HandAnswer::Yes
            } else if !part.complete {
                HandAnswer::Undecided
            } else {
                HandAnswer::No
            })
        })
        .collect()
}
