//! `core/duel/mapper/train/GateSet.kt`: the hands no training ever sees, each mapped whole once for the boards nothing beats,
//! and a network judged on them. They are dealt from a seed no round uses, and no record of one is ever written: by the
//! hand's own cards and the seat order, so the same starter beside other blanks is held out too.
//!
//! Parity lanes: `train-gate`, `train-loop`.

use crate::duel::mapper::map_work::{Crew, OwnPrior};
use crate::duel::mapper::train::net_prior::Copies;
use std::rc::Rc;
use std::sync::Arc;

use super::super::board_read;
use super::super::map_deal::MapDeal;
use super::super::map_moves;
use super::super::map_search::{self, MapSearch, Mapped, MovePrior};
use super::super::map_work::{self, MapPlan};
use super::super::mapper::{self, MapperSetup, Plan};
use super::super::training_export::{MapperVocab, board_heads, hand_key, hash_of};
use super::net_prior::{self, NetPrior, PriorNet, SLOTS};
use super::train_gate::{self, GateHand, GateVerdict, MIN_HANDS};
use crate::ai;
use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::{fx_engine, fx_rules};
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;

/// Asked between engine moves: whether to stop.
pub type Stop = Rc<dyn Fn() -> bool>;

/// `HeldOut.key(deal)`: a hand's identity, never its blanks nor its seed.
#[must_use]
pub fn key(deal: &MapDeal) -> String {
    hand_key(deal, false)
}

/// `HeldOut.keyOf(handId)`: the identity in a record's hand.
#[must_use]
pub fn key_of(hand_id: &str) -> String {
    let (cards, seat) = hand_id.rsplit_once('/').unwrap_or((hand_id, hand_id));
    format!("{}/{seat}", cards.split('+').next().unwrap_or(cards))
}

/// `HeldOut`: the gate hands' identities.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldOut {
    keys: Vec<String>,
}

impl HeldOut {
    /// `HeldOut(keys)`.
    #[must_use]
    pub fn new(keys: Vec<String>) -> Self {
        Self { keys }
    }

    /// `holds(deal)`.
    #[must_use]
    pub fn holds(&self, deal: &MapDeal) -> bool {
        self.keys.contains(&key(deal))
    }

    /// `leaks(lines)`: the audit: the hands of these records that are gate hands'.
    #[must_use]
    pub fn leaks(&self, lines: &[String]) -> Vec<String> {
        let hand = Regex::new("\"hand\":\"([^\"]*)\"", false);
        let hands = lines.iter().filter_map(|l| hand.find(l).map(|f| f.group(1).to_string()));
        ai::distinct(hands.filter(|h| self.keys.contains(&key_of(h))))
    }
}

kotlinx_class! {
    /// `GateDeal`: one gate hand, the boards on its whole map's front, and the most of each trait any of its boards has.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GateDeal {
        /// The deal.
        "deal" => pub deal: MapDeal,
        /// The front, by the boards' keys.
        "front" => pub front: Vec<String> = Vec::new(),
        /// The most of each trait.
        "most" => pub most: Map<String, f64> = Map::default(),
        /// The engine moves its whole map took.
        "moves" => pub moves: i32 = 0,
        /// The hand-written order's recall at the set's budget.
        "bare" => pub bare: f64 = 0.0,
    }
}

impl GateDeal {
    /// `key`.
    #[must_use]
    pub fn key(&self) -> String {
        key(&self.deal)
    }
}

kotlinx_class! {
    /// `GateSet`: the held-out hands, and the one budget every network maps them at.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GateSet {
        /// The shape's version.
        "version" always => pub version: i32 = VERSION,
        /// What it was made from.
        "print" => pub print: String = String::new(),
        /// The budget.
        "budget" => pub budget: i32 = GATE_BUDGET,
        /// The hands.
        "hands" => pub hands: Vec<GateDeal> = Vec::new(),
        /// Deals tried and left out.
        "skipped" => pub skipped: i32 = 0,
    }
}

/// `GateSet.VERSION`.
pub const VERSION: i32 = 1;
/// `GateSet.GATE_SEED`: no round deals from it.
pub const GATE_SEED: i64 = 0x6A7E_5EED;
/// `GateSet.GATE_BUDGET`.
pub const GATE_BUDGET: i32 = 20_000;
/// `GateSet.EXHAUSTIVE_BUDGET`.
pub const EXHAUSTIVE_BUDGET: i32 = 400_000;
/// `GateSet.HANDS`.
pub const HANDS: i32 = 40;
/// `GateSet.DEALS`: hands dealt a side for each wanted.
pub const DEALS: i32 = 6;

pub(super) const JSON: Config = Config { ignore_unknown_keys: true, special_floats: true, ..Config::DEFAULT };

/// How big a gate set is, and what its hands are mapped at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateSizes {
    /// Hands in it.
    pub hands: i32,
    /// The budget every network has.
    pub budget: i32,
    /// What a whole map may spend.
    pub exhaustive: i32,
}

/// What a file of the training's reads as.
fn table<K: PartialEq, V>(entries: impl IntoIterator<Item = (K, V)>) -> Vec<(K, V)> {
    let mut out: Vec<(K, V)> = Vec::new();
    for (k, v) in entries {
        match out.iter_mut().find(|(held, _)| *held == k) {
            Some(held) => held.1 = v,
            None => out.push((k, v)),
        }
    }
    out
}

impl GateSet {
    /// `heldOut`.
    #[must_use]
    pub fn held_out(&self) -> HeldOut {
        HeldOut::new(self.hands.iter().map(GateDeal::key).collect())
    }

    /// `heads()`: the value heads every hand measured.
    #[must_use]
    pub fn heads(&self) -> Vec<String> {
        let measured = |h: &String| self.hands.iter().all(|g| train_gate::of(&g.most.0, h).is_some());
        if self.hands.is_empty() { Vec::new() } else { board_heads().into_iter().filter(measured).collect() }
    }

    /// `bare`: the hand-written order's recall on each hand.
    #[must_use]
    pub fn bare(&self) -> Vec<(String, f64)> {
        table(self.hands.iter().map(|g| (g.key(), g.bare)))
    }

    /// `encode()`.
    ///
    /// # Errors
    ///
    /// Never: a number that is not finite is written too.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }
}

/// `GateSet.decode(text)`.
#[must_use]
pub fn decode(text: &str) -> Option<GateSet> {
    kotlinx::decode(text, &JSON).ok()
}

/// `GateSet.print(deck, kit, hands, budget, exhaustive)`: what a set of these sizes for this deck is made from.
#[must_use]
pub fn print(deck: &GoldfishDeck, kit: &GoldfishKit, sizes: &GateSizes) -> String {
    hash_of(&format!(
        "{VERSION}|{}|{}|{GATE_SEED}|{}|{DEALS}|{}|{}|{}",
        deck.fingerprint,
        mapper::scripts(deck, kit),
        sizes.hands,
        sizes.budget,
        sizes.exhaustive,
        board_read::VERSION
    ))
}

/// The run's deals for `deck` from `seed`.
pub(super) fn planned<'k>(
    deck: &GoldfishDeck,
    kit: &'k GoldfishKit,
    first: bool,
    hands: i32,
    seed: i64,
    budget: i32,
) -> Plan<'k> {
    let mut setup = MapperSetup::new(deck.clone());
    (setup.first, setup.hands, setup.seed, setup.budget) = (first, hands, seed, budget);
    Plan::new(&setup, kit)
}

/// `deal` mapped as `plan` says, by `prior`, its decisions kept where `trace` says how many.
pub(super) fn mapped(
    plan: &MapPlan<'_>,
    deal: &MapDeal,
    prior: Rc<dyn MovePrior>,
    trace: Option<usize>,
    stop: &Stop,
) -> Mapped {
    let t = deal.table(&plan.main, &plan.extra, plan.kit).expect("a deal the deck makes");
    let fodder = deal.fodder_uids(&t);
    let set = map_search::Settings {
        budget: plan.budget,
        depth: plan.depth,
        ordered: plan.ordered,
        zones_matter: plan.zones,
        prior,
        trace: trace.is_some(),
        trace_most: trace.unwrap_or(map_search::MOST_RECORDS),
        cancelled: stop.clone(),
    };
    MapSearch::new(plan.kit, set).map(&t, &fodder)
}

/// `GateSet.build(deck, kit, hands, budget, exhaustive, workers, stop, done)`, its maps `crew`'s: the first hands whose whole maps end and hold a
/// choice, half going first and half second where the deck allows. `done` is told after each map; none when stopped.
#[must_use]
pub fn build(
    deck: &GoldfishDeck,
    kit: &GoldfishKit,
    sizes: &GateSizes,
    (workers, crew): (i32, &Crew),
    stop: &Stop,
    done: &mut dyn FnMut(),
) -> Option<GateSet> {
    let plan = planned(deck, kit, true, 1, GATE_SEED, sizes.exhaustive).maps;
    let deals =
        |first: bool| planned(deck, kit, first, sizes.hands.wrapping_mul(DEALS), GATE_SEED, sizes.exhaustive).deals;
    let chunk = usize::try_from(workers.wrapping_mul(2).max(8)).unwrap_or(8);
    let mut examined: i32 = 0;
    // The first gate hands of `from` from its `at`th on, and how far it read.
    let mut gather = |from: &[MapDeal], need: usize, at: usize| -> Option<(Vec<GateDeal>, usize)> {
        let mut out: Vec<GateDeal> = Vec::new();
        let mut i = at;
        while out.len() < need && i < from.len() {
            let part = &from[i..from.len().min(i + chunk)];
            let budget = sizes.budget;
            let one = |plan: &MapPlan<'_>, j: usize, halt: &Stop| {
                let m = mapped(plan, &part[j], map_search::none(), None, halt);
                (m.complete && m.ends.len() >= 2).then(|| gate_deal(&part[j], &m, budget))
            };
            let maps = map_work::each(&plan, crew, part.len(), stop, &one, &mut |_| done());
            if stop() {
                return None;
            }
            for g in maps {
                if out.len() >= need {
                    break;
                }
                i += 1;
                examined += 1;
                out.extend(g.flatten());
            }
        }
        Some((out, i))
    };
    let size = |n: i32| usize::try_from(n).unwrap_or(0);
    let firsts = deals(true);
    let (a, read) = gather(&firsts, size(sizes.hands / 2), 0)?;
    let left = size(sizes.hands).saturating_sub(a.len());
    let (b, _) = gather(&deals(false), left, 0)?;
    let (c, _) = gather(&firsts, left.saturating_sub(b.len()), read)?;
    let hands: Vec<GateDeal> = a.into_iter().chain(c).chain(b).collect();
    let skipped = examined - i32::try_from(hands.len()).unwrap_or(i32::MAX);
    Some(GateSet { version: VERSION, print: print(deck, kit, sizes), budget: sizes.budget, hands, skipped })
}

fn gate_deal(deal: &MapDeal, m: &Mapped, budget: i32) -> GateDeal {
    let mut front = m.front();
    front.sort_by(|a, b| kotlin::compare(a, b));
    let most = |h: String| {
        let most = m.ends.iter().map(|e| e.traits.get(&h).unwrap_or(0.0)).fold(f64::NEG_INFINITY, f64::max);
        (h, most)
    };
    let bare = train_gate::auc(&front, &m.found(), budget);
    GateDeal {
        deal: deal.clone(),
        front,
        most: Map(board_heads().into_iter().map(most).collect()),
        moves: m.moves,
        bare,
    }
}

/// `Confirmed`: a board the person kept, by the deal that reaches it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmed {
    /// The deal.
    pub deal: MapDeal,
    /// The board's key.
    pub key: String,
    /// What the person calls it.
    pub words: String,
}

/// `Measured`: each hand's front recall, and each head's error.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Measured {
    /// By the hand's key.
    pub recall: Vec<(String, f64)>,
    /// By the head.
    pub value_error: Vec<(String, f64)>,
}

/// The order `net` gives, whose vocabulary was asked for already.
pub(super) fn order(net: Rc<dyn PriorNet>, vocab: Rc<MapperVocab>) -> Rc<dyn MovePrior> {
    Rc::new(NetPrior::new(net, vocab, SLOTS).expect("a network of this vocabulary"))
}

/// The same order for each worker, from its own copy of the network.
pub(super) fn own(copies: Option<&Copies>, vocab: &Rc<MapperVocab>) -> Option<OwnPrior> {
    let (copies, vocab) = (copies?.clone(), (**vocab).clone());
    Some(Arc::new(move |_: &GoldfishKit| order(copies(), Rc::new(vocab.clone()))))
}

/// `GateRun`: a set's hands mapped by one network after another.
pub struct GateRun<'a> {
    set: &'a GateSet,
    plan: MapPlan<'a>,
    vocab: Rc<MapperVocab>,
    crew: Crew,
}

impl<'a> GateRun<'a> {
    /// `GateRun(set, deck, kit, vocab)`.
    #[must_use]
    pub fn new(set: &'a GateSet, deck: &GoldfishDeck, kit: &'a GoldfishKit, vocab: Rc<MapperVocab>) -> Self {
        Self { set, plan: planned(deck, kit, true, 1, GATE_SEED, set.budget).maps, vocab, crew: Crew::default() }
    }

    /// The same, its maps `crew`'s.
    #[must_use]
    pub fn on(self, crew: &Crew) -> Self {
        Self { crew: crew.clone(), ..self }
    }

    /// `recall(prior, stop, done)`: none when stopped. `own` makes the same order for each worker.
    #[must_use]
    pub fn recall(
        &self,
        prior: &Rc<dyn MovePrior>,
        own: Option<OwnPrior>,
        stop: &Stop,
        done: &mut dyn FnMut(),
    ) -> Option<Vec<(String, f64)>> {
        let set = self.set;
        let one = |plan: &MapPlan<'_>, i: usize, halt: &Stop| {
            let g = &set.hands[i];
            let m = mapped(plan, &g.deal, plan.prior.clone(), None, halt);
            (g.key(), train_gate::auc(&g.front, &m.found(), set.budget))
        };
        let plan = MapPlan { prior: prior.clone(), ..self.plan.clone() };
        let out = map_work::each(&plan, &self.crew.ordered_by(own), set.hands.len(), stop, &one, &mut |_| done());
        if stop() { None } else { out.into_iter().collect::<Option<Vec<_>>>().map(table) }
    }

    /// `valueError(net)`: how far its value at each hand's start is from the most the whole map found.
    #[must_use]
    pub fn value_error(&self, net: &dyn PriorNet) -> Vec<(String, f64)> {
        if self.set.hands.is_empty() {
            return Vec::new();
        }
        let start = |g: &GateDeal| {
            let t = g.deal.table(&self.plan.main, &self.plan.extra, self.plan.kit).expect("a deal the deck makes");
            let seat = fx_engine::next(&t);
            let moves = map_moves::distinct(&t, seat, fx_rules::open(&t), self.plan.ordered);
            net_prior::encode(&t, seat, 0, &moves, &self.vocab)
        };
        let out = net.run(&net_prior::batch(&self.set.hands.iter().map(start).collect::<Vec<_>>()));
        let k = net.heads().len();
        let error = |h: String| {
            let j = net.heads().iter().position(|x| *x == h)?;
            let said = |i: usize| f64::from(out.value[i * k + j]);
            Some((h.clone(), self.mean(&h, &said)))
        };
        self.set.heads().into_iter().filter_map(error).collect()
    }

    /// `meanError(heads, headMean)`: version 0's, which predicts each head's mean.
    #[must_use]
    pub fn mean_error(&self, heads: &[String], head_mean: &[f64]) -> Vec<(String, f64)> {
        let error = |h: String| {
            let mean = head_mean.get(heads.iter().position(|x| *x == h)?).copied().unwrap_or(0.0);
            Some((h.clone(), self.mean(&h, &|_| mean)))
        };
        self.set.heads().into_iter().filter_map(error).collect()
    }

    /// The mean absolute error of `said` for a head, over the hands.
    fn mean(&self, head: &str, said: &dyn Fn(usize) -> f64) -> f64 {
        let most = |g: &GateDeal| train_gate::of(&g.most.0, head).unwrap_or(0.0);
        let each = self.set.hands.iter().enumerate().map(|(i, g)| (said(i) - most(g)).abs());
        each.fold(0.0, |sum, x| sum + x) / ai::count(self.set.hands.len().max(1))
    }

    /// `measure(net, stop, done)`: none when stopped. Without `copies` of the network its maps are the asking thread's.
    ///
    /// # Panics
    ///
    /// The network was trained on another vocabulary: whoever loaded it asks [`net_prior::refusal`] first.
    #[must_use]
    pub fn measure(
        &self,
        net: &Rc<dyn PriorNet>,
        copies: Option<&Copies>,
        stop: &Stop,
        done: &mut dyn FnMut(),
    ) -> Option<Measured> {
        let recall = self.recall(&self.prior(net), own(copies, &self.vocab), stop, done)?;
        Some(Measured { recall, value_error: self.value_error(&**net) })
    }

    fn prior(&self, net: &Rc<dyn PriorNet>) -> Rc<dyn MovePrior> {
        order(net.clone(), self.vocab.clone())
    }

    /// `regressions(prior, confirmed, stop)`: the confirmed boards `net`'s maps no longer find; none when stopped.
    ///
    /// # Panics
    ///
    /// As [`GateRun::measure`].
    #[must_use]
    pub fn regressions(
        &self,
        net: &Rc<dyn PriorNet>,
        copies: Option<&Copies>,
        confirmed: &[Confirmed],
        stop: &Stop,
    ) -> Option<Vec<String>> {
        if confirmed.is_empty() {
            return Some(Vec::new());
        }
        let one = |plan: &MapPlan<'_>, i: usize, halt: &Stop| {
            let c = &confirmed[i];
            let m = mapped(plan, &c.deal, plan.prior.clone(), None, halt);
            let words = if kotlin::is_blank(&c.words) { &c.key } else { &c.words };
            if m.ends.iter().any(|e| e.key == c.key) { String::new() } else { words.clone() }
        };
        let plan = MapPlan { prior: self.prior(net), ..self.plan.clone() };
        let crew = self.crew.ordered_by(own(copies, &self.vocab));
        let out = map_work::each(&plan, &crew, confirmed.len(), stop, &one, &mut |_| {});
        if stop() {
            return None;
        }
        let mut lost = out.into_iter().collect::<Option<Vec<_>>>()?;
        lost.retain(|w| !w.is_empty());
        Some(lost)
    }
}

/// `GateRun.verdict(candidate, current, currentError, regressed, attempts, budget)`: on the hands both mapped.
#[must_use]
pub fn verdict(
    candidate: &Measured,
    current: &[(String, f64)],
    current_error: &[(String, f64)],
    regressed: &[String],
    attempts: i32,
    budget: i32,
) -> GateVerdict {
    let mut hands: Vec<GateHand> = Vec::new();
    for (hand, recall) in &candidate.recall {
        if let Some(against) = train_gate::of(current, hand) {
            hands.push(GateHand { hand: hand.clone(), candidate: *recall, current: against, budget });
        }
    }
    hands.sort_by(|a, b| kotlin::compare(&a.hand, &b.hand));
    let heads: Vec<String> = current_error.iter().map(|(h, _)| h.clone()).collect();
    train_gate::judge(&hands, regressed, &candidate.value_error, current_error, attempts, &heads)
}

/// Whether a set is too small for a verdict.
pub(super) fn too_few(set: &GateSet) -> bool {
    set.hands.len() < MIN_HANDS
}
