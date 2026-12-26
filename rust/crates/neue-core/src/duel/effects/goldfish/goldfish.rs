//! `core/duel/effects/goldfish/Goldfish.kt`: a run, a deck's hands dealt from a seed and each searched for its end
//! board, or played by a recorded combo; how many get there, by which lines, and what was not known.
//!
//! **Threads.** Kotlin's workers take hands one at a time and share what a hand's engine part came to, whichever hand of
//! it was searched first. Here the hands are parted before any search, and each part's first hand is the one searched,
//! so no count, move or line depends on how many workers ran: a run is Kotlin's `runHere` on any number of them. An
//! engine's table shares its book and facts by `Rc`, so each worker makes a kit of its own. This crate reads no clock:
//! how long a run took is the caller's to fill, and 0 here.
//!
//! Parity lane: `goldfish-run`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

use crate::ai::long_to_double;
use crate::duel::ai::combos::{self, Combo};
use crate::duel::effects::card_script::{Filter, FxVocab};
use crate::duel::effects::fx_engine::FxMove;
use crate::duel::log::DuelGame;
use crate::kotlin;

use super::deck::{GoldfishDeck, GoldfishReduce};
use super::end_board::{self, BoardCond, EndBoard};
use super::goldfish_plan::{self, GoldfishPlan};
use super::goldfish_result::{
    GoldfishResult, HandEnd, HandOutcome, LineCount, NotComputable, VERSION, decode_target, encode_target,
};
use super::goldfish_search::{self, Bounds, Found, GoldfishSearch};
use super::kit::GoldfishKit;
use super::{hands, words};

/// `Goldfish.DESK_HANDS`.
pub const DESK_HANDS: i32 = 2_000;
/// `Goldfish.PHONE_HANDS`.
pub const PHONE_HANDS: i32 = 500;
/// `Goldfish.MOST_HANDS`.
pub const MOST_HANDS: i32 = 20_000;
/// The hands looked at for one that holds what a combo needs.
const PROBED: i32 = 2_000;
/// A worker's stack: a search goes as deep as its line is long.
const STACK: usize = 16 << 20;

/// `GoldfishSetup`.
#[derive(Debug, Clone, PartialEq)]
pub struct GoldfishSetup {
    /// `deck`.
    pub deck: GoldfishDeck,
    /// `target`.
    pub target: EndBoard,
    /// `first`.
    pub first: bool,
    /// `hands`.
    pub hands: i32,
    /// `seed`.
    pub seed: i64,
    /// `budget`: engine moves a hand.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `combo`: a recorded line to play instead of searching.
    pub combo: Option<Combo>,
    /// `reduce`: hands with one engine part share a search.
    pub reduce: bool,
    /// `deal`.
    pub deal: i32,
}

impl GoldfishSetup {
    /// `GoldfishSetup(deck, target)`, every other field its default.
    #[must_use]
    pub fn new(deck: GoldfishDeck, target: EndBoard) -> Self {
        Self {
            deck,
            target,
            first: true,
            hands: DESK_HANDS,
            seed: 1,
            budget: goldfish_search::DEFAULT_BUDGET,
            depth: goldfish_search::DEFAULT_DEPTH,
            combo: None,
            reduce: true,
            deal: hands::DEAL,
        }
    }
}

/// `GoldfishProgress`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    /// `done`.
    pub done: i32,
    /// `total`.
    pub total: i32,
    /// `reached`.
    pub reached: i32,
    /// `ms`: the caller's clock.
    pub ms: i64,
}

impl Progress {
    /// `handsPerSecond`.
    #[must_use]
    pub fn hands_per_second(&self) -> f64 {
        if self.ms <= 0 { 0.0 } else { f64::from(self.done) * 1000.0 / long_to_double(self.ms) }
    }
}

/// `Goldfish.workers()` on a computer of `cores`: one left for the app.
#[must_use]
pub fn workers(cores: usize) -> usize {
    cores.saturating_sub(1).max(1)
}

/// `Goldfish.refusal(setup, kit)`: why the run cannot be made at all, none when it can.
#[must_use]
pub fn refusal(setup: &GoldfishSetup, kit: &GoldfishKit) -> Option<NotComputable> {
    let target = &setup.target;
    let no = |cards: Vec<i32>, why: &str| {
        let (what, name, why) = ("target".to_string(), target.name.clone(), why.to_string());
        Some(NotComputable { what, name, cards, why })
    };
    if end_board::unread(target) {
        return no(Vec::new(), "The target holds a condition a newer build wrote: it cannot be judged here.");
    }
    if target.all.is_empty() {
        return no(Vec::new(), "The target has no conditions: name what the end board must hold.");
    }
    let mut needs: Vec<i32> = Vec::new();
    for c in target.all.iter().flat_map(named).map(|c| kit.canonical(c)) {
        if kit.inert(c) && !needs.contains(&c) {
            needs.push(c);
        }
    }
    if !needs.is_empty() {
        let why = format!(
            "The target needs {} on the board, which the goldfish plays as inert (no trusted effect): write {} first.",
            said(&needs, kit),
            if needs.len() == 1 { "it" } else { "them" },
        );
        return no(needs, &why);
    }
    if setup.deck.main.len() < hands::size(setup.first) {
        return no(Vec::new(), "The Main Deck holds fewer cards than a hand.");
    }
    None
}

fn said(cards: &[i32], kit: &GoldfishKit) -> String {
    cards.iter().map(|c| kit.name(*c)).collect::<Vec<_>>().join(", ")
}

/// The cards a condition names on the field, in the GY or banished, that it cannot do without.
fn named(c: &BoardCond) -> Vec<i32> {
    match c {
        BoardCond::Controls(m) | BoardCond::InGy(m) | BoardCond::Banished(m) => names(&m.where_),
        BoardCond::AnyOf(a) => every(&a.any, named),
        _ => Vec::new(),
    }
}

fn names(f: &Filter) -> Vec<i32> {
    match f {
        Filter::Name(n) => vec![n.card],
        Filter::All(a) => a.all.iter().flat_map(names).collect(),
        Filter::AnyOf(a) => every(&a.any, names),
        _ => Vec::new(),
    }
}

/// What a choice names when every way of it names a card; nothing when one way does without.
fn every<T>(any: &[T], of: impl Fn(&T) -> Vec<i32>) -> Vec<i32> {
    let each: Vec<Vec<i32>> = any.iter().map(of).collect();
    if each.iter().all(|n| !n.is_empty()) { each.concat() } else { Vec::new() }
}

/// What a run keeps of a hand's search, without its tables.
#[derive(Debug, Clone)]
struct Came {
    end: HandEnd,
    moves: i32,
    skeleton: String,
    cards: Vec<i32>,
    touched: Vec<i32>,
    used: Vec<i32>,
}

impl Came {
    fn of(found: &Found, kit: &GoldfishKit) -> Self {
        let mut came = Self {
            end: found.end,
            moves: found.moves,
            skeleton: String::new(),
            cards: Vec::new(),
            touched: Vec::new(),
            used: Vec::new(),
        };
        if found.end != HandEnd::Reached {
            return came;
        }
        let parts = words::parts(found, kit);
        came.skeleton = words::said(&parts, kit);
        came.cards = parts.into_iter().map(|(c, _)| c).collect();
        for step in &found.line {
            came.touched.extend(&step.touched);
            if matches!(step.mv, FxMove::Activate { .. } | FxMove::Procedure { .. }) {
                came.used.extend(step.card);
            }
            came.used.extend(&step.effects);
        }
        came
    }
}

/// How a hand is dealt and played, worked out once for a run: the deck by canonical card, the seed, the bounds, what the
/// deck's scripts make a search mind, and the combo that is played, if one can be. Every worker reads the same one.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
struct Table {
    main: Vec<i32>,
    extra: Vec<i32>,
    seed: i64,
    first: bool,
    deal: i32,
    budget: i32,
    depth: i32,
    ordered: bool,
    zones_matter: bool,
    end_triggers: bool,
    combo: Option<Combo>,
}

impl Table {
    fn game(&self, k: i32) -> Result<DuelGame, String> {
        hands::game(&self.main, &self.extra, self.seed, k, self.first, "", self.deal, None)
    }

    /// `searchHand(k, stop)`.
    fn search(
        &self,
        target: &EndBoard,
        kit: &GoldfishKit,
        k: i32,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Found, String> {
        let t = hands::table(&self.game(k)?, kit);
        let set = Bounds {
            budget: self.budget,
            depth: self.depth,
            ordered: self.ordered,
            zones_matter: self.zones_matter,
            end_triggers: self.end_triggers,
            finish_only: false,
            cancelled,
        };
        match &self.combo {
            Some(combo) => GoldfishPlan { combo, target, kit, set }.play(&t).map_err(|e| e.to_string()),
            None => Ok(GoldfishSearch::new(target, kit, set).search(&t)),
        }
    }
}

/// `Goldfish.Context`.
struct Context<'a> {
    setup: &'a GoldfishSetup,
    table: Table,
    not_computable: Vec<NotComputable>,
}

impl<'a> Context<'a> {
    /// The context, and the deck by canonical card.
    fn new(setup: &'a GoldfishSetup, kit: &GoldfishKit) -> Result<(Self, GoldfishDeck), String> {
        let main: Vec<i32> = setup.deck.main.iter().map(|c| kit.canonical(*c)).collect();
        let extra: Vec<i32> = setup.deck.extra.iter().map(|c| kit.canonical(*c)).collect();
        let deck = GoldfishDeck { main: main.clone(), extra: extra.clone(), ..setup.deck.clone() };
        let reduce = GoldfishReduce::toward(kit, &deck, &setup.target.all);
        let table = Table {
            main,
            extra,
            seed: setup.seed,
            first: setup.first,
            deal: setup.deal,
            budget: setup.budget,
            depth: setup.depth,
            ordered: !reduce.order_free,
            zones_matter: reduce.zones_matter,
            end_triggers: reduce.end_triggers,
            combo: None,
        };
        let mut ctx = Self { setup, table, not_computable: Vec::new() };
        if let Some(c) = &setup.combo {
            let needs = ctx.inert_needs(c, kit)?;
            if needs.is_empty() {
                ctx.table.combo = Some(c.clone());
            } else {
                let why = format!(
                    "“{}” activates, summons or uses as material {}, played as inert (no trusted effect): not computable — \
                     the search ran instead.",
                    c.name,
                    said(&needs, kit),
                );
                ctx.not_computable =
                    vec![NotComputable { what: c.id.clone(), name: c.name.clone(), cards: needs, why }];
            }
        }
        Ok((ctx, deck))
    }

    /// The cards the combo needs that are played as inert, read on the first hand that holds what it needs.
    fn inert_needs(&self, c: &Combo, kit: &GoldfishKit) -> Result<Vec<i32>, String> {
        for k in 0..self.hands().min(PROBED) {
            let game = self.table.game(k)?;
            if combos::missing(&game.state, 0, &c.needs, &kit.catalog).map_err(|e| e.to_string())?.is_empty() {
                return goldfish_plan::needs_inert(c, &hands::table(&game, kit), kit).map_err(|e| e.to_string());
            }
        }
        Ok(Vec::new())
    }

    fn hands(&self) -> i32 {
        self.setup.hands.clamp(1, MOST_HANDS)
    }

    /// `memo`: hands with one engine part come out alike.
    fn memo(&self) -> bool {
        self.setup.reduce && !self.table.ordered && self.table.combo.is_none()
    }
}

/// The run's hands, dealt and parted before any is searched.
struct Dealt {
    hands: Vec<Vec<i32>>,
    reduced: Vec<Vec<i32>>,
    /// Each hand's part.
    part: Vec<usize>,
    /// Each part's first hand, the one searched.
    first: Vec<i32>,
    /// How many hands each part stands for.
    count: Vec<i32>,
}

impl Dealt {
    fn new(ctx: &Context<'_>, kit: &GoldfishKit, deck: &GoldfishDeck) -> Self {
        let reduce = GoldfishReduce::toward(kit, deck, &ctx.setup.target.all);
        let s = ctx.setup;
        let mut out =
            Self { hands: Vec::new(), reduced: Vec::new(), part: Vec::new(), first: Vec::new(), count: Vec::new() };
        let mut known: HashMap<Vec<i32>, usize> = HashMap::new();
        for k in 0..ctx.hands() {
            let hand = hands::hand(&ctx.table.main, s.seed, k, s.first, s.deal, None);
            let reduced = reduce.reduce(&hand);
            let met = if ctx.memo() { known.get(&reduced).copied() } else { None };
            let part = met.unwrap_or_else(|| {
                out.first.push(k);
                out.count.push(0);
                if ctx.memo() {
                    known.insert(reduced.clone(), out.first.len() - 1);
                }
                out.first.len() - 1
            });
            out.count[part] += 1;
            out.part.push(part);
            out.hands.push(hand);
            out.reduced.push(reduced);
        }
        out
    }
}

/// `Goldfish.runHere(setup, kit, now)`: every hand in order, on this thread.
///
/// # Errors
///
/// What [`refusal`] says, and a hand the table refuses.
///
/// # Panics
///
/// Never: nothing stops it.
pub fn run_here(setup: &GoldfishSetup, kit: &GoldfishKit, now: i64) -> Result<GoldfishResult, String> {
    let alone =
        Pool { workers: 1, kit: &|| unreachable!("a run on its caller's thread uses its kit"), stop: &|| false };
    Ok(run(setup, kit, &alone, &mut |_| {}, now)?.expect("a run nothing stops"))
}

/// Who plays a run's hands: how many workers, the kit each makes for itself (of the same trust and pool), and what stops
/// them.
#[derive(Clone, Copy)]
pub struct Pool<'a> {
    /// `workers`: with one, the caller's own thread and kit.
    pub workers: usize,
    /// A worker's own kit.
    pub kit: &'a (dyn Fn() -> GoldfishKit + Sync),
    /// Asked between engine moves.
    pub stop: &'a (dyn Fn() -> bool + Sync),
}

/// `Goldfish.run(setup, kit, workers, progress, now)`: the same run on `pool`; none when it was stopped, nothing kept.
///
/// # Errors
///
/// As [`run_here`].
pub fn run(
    setup: &GoldfishSetup,
    kit: &GoldfishKit,
    pool: &Pool<'_>,
    progress: &mut dyn FnMut(Progress),
    now: i64,
) -> Result<Option<GoldfishResult>, String> {
    if let Some(no) = refusal(setup, kit) {
        return Err(no.why);
    }
    let (ctx, deck) = Context::new(setup, kit)?;
    let dealt = Dealt::new(&ctx, kit, &deck);
    let mut came: Vec<Option<Came>> = vec![None; dealt.first.len()];
    let mut at = Progress { total: ctx.hands(), ..Progress::default() };
    let mut took = |part: usize, c: Came| {
        at.done += dealt.count[part];
        if c.end == HandEnd::Reached {
            at.reached += dealt.count[part];
        }
        came[part] = Some(c);
        progress(at);
    };
    let workers = pool.workers.clamp(1, 64).min(dealt.first.len());
    if workers == 1 {
        for (part, k) in dealt.first.iter().enumerate() {
            let found = ctx.table.search(&setup.target, kit, *k, &|| (pool.stop)())?;
            if (pool.stop)() {
                return Ok(None);
            }
            took(part, Came::of(&found, kit));
        }
    } else {
        spread(&ctx.table, &setup.target, &dealt.first, workers, pool, &mut took)?;
        if (pool.stop)() {
            return Ok(None);
        }
    }
    let came: Vec<Came> = came.into_iter().flatten().collect();
    Ok(Some(ctx.result(kit, &dealt, &came, now)))
}

/// Every part's first hand searched on `workers` threads, each taking the next hand when it is free.
fn spread(
    table: &Table,
    target: &EndBoard,
    first: &[i32],
    workers: usize,
    pool: &Pool<'_>,
    took: &mut dyn FnMut(usize, Came),
) -> Result<(), String> {
    // A target's words are shared by `Rc`, as a kit's are: a worker reads its own.
    let target = encode_target(target).map_err(|why| why.to_string())?;
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let stopped = || failed.load(Ordering::Relaxed) || (pool.stop)();
    thread::scope(|scope| {
        let (send, came) = mpsc::channel::<(usize, Result<Came, String>)>();
        for _ in 0..workers {
            let (send, target, next, stopped) = (send.clone(), &target, &next, &stopped);
            let worker = move || {
                let kit = (pool.kit)();
                let target = decode_target(target).expect("a target just written");
                loop {
                    let part = next.fetch_add(1, Ordering::Relaxed);
                    let Some(k) = first.get(part) else { return };
                    if stopped() {
                        return;
                    }
                    let found = table.search(&target, &kit, *k, stopped).map(|f| Came::of(&f, &kit));
                    if stopped() || send.send((part, found)).is_err() {
                        return;
                    }
                }
            };
            thread::Builder::new().stack_size(STACK).spawn_scoped(scope, worker).map_err(|e| e.to_string())?;
        }
        drop(send);
        let mut said = Ok(());
        for (part, found) in came {
            match found {
                Ok(c) => took(part, c),
                Err(why) => {
                    failed.store(true, Ordering::Relaxed);
                    said = Err(why);
                }
            }
        }
        said
    })
}

/// `Goldfish.hand(setup, kit, k)`: hand `k` searched on its own, its line and end board whole.
///
/// # Errors
///
/// A hand the table refuses.
pub fn hand(setup: &GoldfishSetup, kit: &GoldfishKit, k: i32) -> Result<Found, String> {
    Context::new(setup, kit)?.0.table.search(&setup.target, kit, k, &|| false)
}

impl Context<'_> {
    /// `result(hands, ms, at)`.
    fn result(&self, kit: &GoldfishKit, dealt: &Dealt, came: &[Came], at: i64) -> GoldfishResult {
        let setup = self.setup;
        let total = |end: HandEnd| came.iter().zip(&dealt.count).filter(|(c, _)| c.end == end).map(|(_, n)| *n).sum();
        // The lines by their words, each the parts it came of, in the order first met.
        let mut lines: Vec<(&str, Vec<usize>, i32)> = Vec::new();
        let mut at_line: HashMap<&str, usize> = HashMap::new();
        for (part, c) in came.iter().enumerate().filter(|(_, c)| c.end == HandEnd::Reached) {
            let i = *at_line.entry(&c.skeleton).or_insert_with(|| {
                lines.push((&c.skeleton, Vec::new(), 0));
                lines.len() - 1
            });
            lines[i].1.push(part);
            lines[i].2 += dealt.count[part];
        }
        lines.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| kotlin::compare(a.0, b.0)));
        let place: HashMap<&str, i32> = lines.iter().map(|l| l.0).zip(0..).collect();
        let combo = self.table.combo.as_ref().map(|c| c.id.clone());
        let lines: Vec<LineCount> = lines
            .iter()
            .map(|(skeleton, parts, count)| LineCount {
                skeleton: (*skeleton).to_string(),
                count: *count,
                combo: combo.clone(),
                touches: sorted(parts.iter().flat_map(|p| came[*p].touched.iter().copied()).collect()),
                cards: came[parts[0]].cards.clone(),
            })
            .collect();
        let outcomes: Vec<HandOutcome> = (0..)
            .zip(dealt.hands.iter().zip(&dealt.reduced).zip(&dealt.part))
            .map(|(index, ((hand, reduced), part))| {
                let c = &came[*part];
                HandOutcome {
                    index,
                    hand: hand.clone(),
                    reduced: reduced.clone(),
                    end: c.end,
                    line: (c.end == HandEnd::Reached).then(|| place[c.skeleton.as_str()]),
                    moves: c.moves,
                    held_unknown: hand.iter().any(|x| kit.inert(*x)),
                    touched_unknown: !c.touched.is_empty(),
                }
            })
            .collect();
        let used: Vec<i32> =
            sorted(came.iter().flat_map(|c| c.used.iter().copied()).filter(|c| kit.book.has(*c)).collect());
        let mut all = self.table.main.clone();
        all.extend(&self.table.extra);
        let library = kit.library(&all);
        let mut unknown: Vec<i32> = Vec::new();
        for c in all {
            if kit.inert(c) && !unknown.contains(&c) {
                unknown.push(c);
            }
        }
        let how_many = |n: usize| i32::try_from(n).expect("no more than the hands dealt");
        GoldfishResult {
            version: VERSION,
            deck: setup.deck.fingerprint.clone(),
            library,
            target: setup.target.clone(),
            first: setup.first,
            hands: self.hands(),
            seed: setup.seed,
            budget: setup.budget,
            reached: total(HandEnd::Reached),
            no_line: total(HandEnd::NoLine),
            undecided: total(HandEnd::Undecided),
            unknown,
            held_unknown: how_many(outcomes.iter().filter(|o| o.held_unknown).count()),
            touched_unknown: how_many(outcomes.iter().filter(|o| o.touched_unknown).count()),
            not_computable: self.not_computable.clone(),
            lines,
            outcomes,
            ms: 0,
            warned: used.iter().copied().filter(|c| !kit.trust.open_warnings(*c).is_empty()).collect(),
            played_by_you: how_many(used.iter().filter(|c| kit.trust.played_by_you(**c)).count()),
            used,
            deck_id: setup.deck.id.clone(),
            combo,
            ordered: !self.memo(),
            depth: setup.depth,
            at,
            engine: FxVocab::ENGINE,
            name: String::new(),
            deal: setup.deal,
        }
    }
}

/// `distinct().sorted()`.
fn sorted(mut all: Vec<i32>) -> Vec<i32> {
    all.sort_unstable();
    all.dedup();
    all
}
