//! The Mapper's runs (`Mappers.kt`): the starter table, dealt hands, every line played again, a stress test, a comparison, each
//! card without its copies, and a search of the ratios. One at a time, on a thread of its own; what it finds is told as it
//! goes, and its files are written there, so a window gone since loses none of it. Stopped, it keeps what it had and says how
//! far it got.
//!
//! What a run would write over is read again first. A library that does not read is left as it is, and one that grew
//! meanwhile (a sync brought another device's) is put together with the run's.

use neue_core::duel::effects::goldfish::goldfish;
use neue_core::duel::mapper::map_work::Crew;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::playbook::playbook::Play;
use neue_core::ai::playbook::playbook_edits::Draft;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::effects::goldfish::words::count;
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::mapper::board_library::{self, BoardEntry, BoardLibrary};
use neue_core::duel::mapper::board_query::BoardPreset;
use neue_core::duel::mapper::board_read;
use neue_core::duel::mapper::compare::ablation::{self, Copies};
use neue_core::duel::mapper::compare::compare_words;
use neue_core::duel::mapper::compare::field_hold::FieldHold;
use neue_core::duel::mapper::compare::ratio_search::{self, Search, Step, Swap};
use neue_core::duel::mapper::compare::version_compare::{self, CompareAsk, CompareSetup, Comparison, MapCache};
use neue_core::duel::mapper::map_line::MapLine;
use neue_core::duel::mapper::map_replay;
use neue_core::duel::mapper::map_search::{self, MovePrior};
use neue_core::duel::mapper::mapper::{self, MapperRun, MapperSetup};
use neue_core::duel::mapper::mapper_files::{self, StarterRun};
use neue_core::duel::mapper::mapper_lines;
use neue_core::duel::mapper::mapper_report;
use neue_core::duel::mapper::starter_table;
use neue_core::duel::mapper::stress::stress_run::{self, Report};
use neue_core::duel::mapper::stress::stress_suite::{StressSet, StressSuite};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_store::decks;

use super::{Mappers, Side, at, keep, rows_of};
use crate::effects::{Effects, Recipe};
use crate::library::now;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::store::{Store, TRIES};
use crate::playbooks;
use crate::shell::{App, PageId};
use crate::work::{Asked, Came, Tell, Work};

/// `POST_MS`: progress is told at most this often.
const POST: Duration = Duration::from_millis(120);
/// `RUN_BUDGET`: engine moves a dealt hand's map may spend, a fifth of a starter's, since a run maps hundreds.
pub const RUN_BUDGET: i32 = 20_000;
/// `COMPARE_HANDS`: a comparison's most hands, a batch at a time; it stops sooner once it knows.
pub const COMPARE_HANDS: i32 = 2_000;
const COMPARE_BATCH: i32 = 100;
/// `WITHOUT_HANDS`: the hands each card is measured on without its copies.
pub const WITHOUT_HANDS: i32 = 300;
/// `DESK_HANDS`: the hands a run deals unless others are typed, on a desk.
pub const DESK_HANDS: i32 = 500;
/// `PHONE_HANDS`: and on a phone.
pub const PHONE_HANDS: i32 = 100;

/// What orders a run's moves, with a word on it (`Mappers.priors`), asked on the run's thread. It only ever orders them.
pub type Priors = Arc<dyn Fn(&GoldfishDeck, &GoldfishKit) -> (Rc<dyn MovePrior>, Option<String>) + Send + Sync>;

/// What is running (`Mappers.Kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Kind {
    Starters,
    Hands,
    Check,
    Compare,
    Without,
    Stress,
    Ratios,
}

impl Kind {
    /// Its words.
    pub fn words(self) -> &'static str {
        match self {
            Kind::Starters => "Mapping the starters",
            Kind::Hands => "Mapping dealt hands",
            Kind::Check => "Playing every line again",
            Kind::Compare => "Comparing two versions",
            Kind::Without => "Measuring each card without it",
            Kind::Stress => "Stress testing",
            Kind::Ratios => "Searching the ratios",
        }
    }
}

/// What a run is begun with beside the deck: the page's side and seed and the runs' own sizes, unless a tool says others.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sizes {
    /// Whether pairs are mapped beside the starters alone.
    pub pairs: bool,
    /// The most hands two versions are compared on.
    pub compared: i32,
    /// The hands each card is measured on.
    pub without: i32,
    /// What of a card is cut to measure it.
    pub copies: Copies,
}

impl Default for Sizes {
    fn default() -> Self {
        Sizes { pairs: true, compared: COMPARE_HANDS, without: WITHOUT_HANDS, copies: Copies::One }
    }
}

/// The run under way (`Mappers.Running`).
#[derive(Debug, Clone)]
pub struct Running {
    /// Which.
    pub kind: Kind,
    /// Its deck.
    pub deck_id: String,
    /// Going first, or second.
    pub first: bool,
    /// Set once its deck is deleted: it writes nothing after. Held while it writes.
    gone: Arc<Mutex<bool>>,
    /// Whether its deck was in the library as it began: only then is its absence at the end a deletion.
    stood: bool,
}

/// Whether the library has the deck. Nothing where it cannot be asked.
fn stands(app: &App, deck_id: &str) -> Option<bool> {
    app.library.as_deref().and_then(|library| decks::by_id(library, deck_id).ok()).map(|deck| deck.is_some())
}

/// How far it is (`RunProgress`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// How many are done.
    pub done: usize,
    /// Of how many.
    pub total: usize,
    /// For how long, in milliseconds.
    pub ms: u64,
}

/// What a comparison asks of a hand, as it is handed to a thread (`CompareAsk`).
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// At least so many interruptions.
    Interruptions(i32),
    /// A board that passes a preset.
    Preset(BoardPreset),
    /// Any board at all.
    Any,
}

impl Ask {
    /// As the core asks it.
    pub fn read(&self) -> CompareAsk {
        match self {
            Ask::Interruptions(n) => CompareAsk::interruptions(*n),
            Ask::Preset(preset) => CompareAsk::of(preset),
            Ask::Any => CompareAsk::any(),
        }
    }

    /// Its words.
    pub fn name(&self) -> String {
        self.read().name
    }
}

/// A comparison on show (`Mappers.Compared`).
#[derive(Debug, Clone)]
pub struct Compared {
    /// The change, in words.
    pub label: String,
    /// What was asked, in words.
    pub ask: String,
    /// Going first, or second.
    pub first: bool,
    /// The seed its hands are dealt from.
    pub seed: i64,
    /// The deck.
    pub a: GoldfishDeck,
    /// The deck it is held against, kept to open its hands.
    pub b: GoldfishDeck,
    /// How far it has got.
    pub progress: Option<version_compare::Progress>,
    /// Its answer.
    pub result: Option<Comparison>,
}

/// Each engine card's worth without it, for the deck's print, the side and the ask it was measured on (`Mappers.Without`).
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct Without {
    pub print: String,
    pub first: bool,
    pub ask: String,
    pub rows: Vec<ablation::Row>,
    pub hands: i32,
}

/// A search of the ratios on show (`Mappers.Ratios`).
#[derive(Debug, Clone)]
pub struct Ratios {
    /// The print of the deck it ran on.
    pub print: String,
    /// Going first, or second.
    pub first: bool,
    /// What was asked, in words.
    pub ask: String,
    /// The hands a swap was compared on.
    pub hands: i32,
    /// The swaps asked.
    pub swaps: Vec<Swap>,
    /// What the other seat held.
    pub held: Option<FieldHold>,
    /// The swaps compared so far.
    pub steps: Vec<Step>,
    /// The answer, once it is done.
    pub result: Option<Search>,
}

/// What a run's thread tells the window.
pub(super) enum Doing {
    Progress(Progress),
    /// Files written, or made and not written: they go on screen either way.
    Made(Box<Made>),
    Stressed(String, Box<Report>),
    Compared(version_compare::Progress),
    Comparison(Box<Comparison>),
    Without(Box<ablation::Row>),
    Ratio(Box<Step>),
    Ratios(Box<Search>),
    Said(String),
}

/// What a run made of a side's files.
#[derive(Default)]
pub(super) struct Made {
    library: Option<BoardLibrary>,
    run: Option<MapperRun>,
    starters: Option<StarterRun>,
}

/// What the thread that makes a line again found.
pub(super) struct Opened {
    /// The duel as far as the line went, as it is kept.
    record: Option<String>,
    problem: Option<String>,
}

/// A run, as its thread sees it.
struct Run<'a> {
    asked: &'a Asked,
    tell: &'a Tell<Doing>,
    store: Store,
    of: Running,
    began: Instant,
    /// When progress was last told.
    told: Cell<Option<Instant>>,
}

impl Run<'_> {
    fn stop(&self) -> Rc<dyn Fn() -> bool> {
        let asked = self.asked.clone();
        Rc::new(move || asked.stopped())
    }

    fn ms(&self) -> u64 {
        u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// `posted(done, total)`.
    fn posted(&self, done: usize, total: usize) {
        if done == total || self.told.get().is_none_or(|at| at.elapsed() >= POST) {
            self.told.set(Some(Instant::now()));
            self.tell.say(Doing::Progress(Progress { done, total, ms: self.ms() }));
        }
    }

    /// `write(id, first, …)`: what it made written, `before` the library it began from, and put on screen whether or not it
    /// could be.
    fn write(&self, before: &BoardLibrary, mut made: Made) -> Result<(), String> {
        let gone = self.of.gone.lock().unwrap_or_else(PoisonError::into_inner);
        if *gone {
            return Ok(());
        }
        let written = self.write_files(before, &mut made);
        self.tell.say(Doing::Made(Box::new(made)));
        written
    }

    fn write_files(&self, before: &BoardLibrary, made: &mut Made) -> Result<(), String> {
        let (id, first, store) = (&*self.of.deck_id, self.of.first, &self.store);
        if let Some(library) = made.library.take() {
            let rel = mapper_files::library(id, first);
            // Brought by a sync meanwhile, it is put together with what the run made; one that cannot be read is left (B439).
            let there = store.to_change(&rel, TRIES, board_library::decode);
            let library = made.library.insert(match &there {
                Ok(Some(there)) if there != before => library.merged(there),
                _ => library,
            });
            there?;
            keep(store, &rel, library.encode()).map_err(|why| not_kept(&why))?;
        }
        if let Some(run) = &made.run {
            keep(store, &mapper_files::run(id, first), run.encode()).map_err(|why| not_kept(&why))?;
        }
        if let Some(starters) = &made.starters {
            keep(store, &mapper_files::starters(id, first), starters.encode()).map_err(|why| not_kept(&why))?;
        }
        Ok(())
    }
}

fn not_kept(why: &str) -> String {
    format!("What it made is on the page, and could not be kept: {why}")
}

/// The order a run's moves are tried in, and a word on it.
fn order_of(priors: Option<&Priors>, deck: &GoldfishDeck, kit: &GoldfishKit) -> (Rc<dyn MovePrior>, String) {
    // It only orders: a network that cannot even be looked at never ends the run.
    let failed =
        |_| (map_search::none(), Some("Mapped in the hand-written order: the network could not be read.".into()));
    let asked = |priors: &Priors| catch_unwind(AssertUnwindSafe(|| priors(deck, kit))).unwrap_or_else(failed);
    let (prior, how) = priors.map_or_else(|| (map_search::none(), None), asked);
    (prior, how.map(|how| format!(" {how}")).unwrap_or_default())
}

/// Who a run's maps are made by (`MapWork.workers`): every core but one, each with a kit of its own from the library.
pub(crate) fn crew(recipe: &Recipe) -> Crew {
    let (recipe, cores) = (recipe.clone(), thread::available_parallelism().map_or(1, usize::from));
    Crew::new(goldfish::workers(cores), Arc::new(move || recipe.kit()))
}

/// The same, each worker trying its moves in the order `prior` is: from the same files, so it is the same one.
fn ordered(crew: &Crew, prior: &Rc<dyn MovePrior>, priors: Option<&Priors>, deck: &GoldfishDeck) -> Crew {
    let Some(priors) = priors.filter(|_| !prior.none()).cloned() else { return crew.clone() };
    let deck = deck.clone();
    crew.ordered_by(Some(Arc::new(move |kit: &GoldfishKit| order_of(Some(&priors), &deck, kit).0)))
}

fn canonical(cards: &[i32], kit: &GoldfishKit) -> Vec<i32> {
    cards.iter().map(|c| kit.canonical(*c)).collect()
}

fn few(n: usize) -> String {
    count(i32::try_from(n).unwrap_or(i32::MAX))
}

/// `moves.toInt()` counted, as Kotlin says a long count.
fn moves(n: i64) -> String {
    count(i32::try_from(n).unwrap_or(i32::MAX))
}

/// The effects library as the window has it, and what a thread makes its own from.
fn kits(app: &mut App) -> (Rc<GoldfishKit>, Recipe) {
    app.with(|effects: &mut Effects, app| (effects.kit(app), effects.recipe(app)))
}

impl Mappers {
    /// The run under way.
    pub fn running(&self) -> Option<&Running> {
        self.running.as_ref()
    }

    /// Whether `run` is still the one under way.
    pub(crate) fn still(&self, run: &Running) -> bool {
        self.running.as_ref().is_some_and(|now| Arc::ptr_eq(&now.gone, &run.gone))
    }

    /// `begins`, with another side, seed and sizes than the page's, which stand again after: a run asked for by a tool. The run
    /// it began, or none and why in [`Mappers::said`].
    pub(crate) fn asked_as(
        &mut self,
        (first, seed): (bool, Option<i64>),
        sizes: Sizes,
        begins: impl FnOnce(&mut Self) -> bool,
    ) -> Option<Running> {
        let page = (self.first, self.seed_text.clone(), self.sizes);
        (self.first, self.sizes) = (first, sizes);
        if let Some(seed) = seed {
            self.seed_text = seed.to_string();
        }
        let begun = begins(self);
        (self.first, self.seed_text, self.sizes) = page;
        self.running.clone().filter(|_| begun)
    }

    /// Whether one is.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Whether it was asked to stop and has not said its last word yet.
    pub fn stopping(&self) -> bool {
        self.stopping
    }

    /// How far it is.
    pub fn progress(&self) -> Option<Progress> {
        self.progress
    }

    /// The comparison on show.
    pub fn compared(&self) -> Option<&Compared> {
        self.compared.as_ref()
    }

    /// Each card's worth without it.
    pub fn without(&self) -> Option<&Without> {
        self.without.as_ref()
    }

    /// The search of the ratios on show.
    pub fn ratios(&self) -> Option<&Ratios> {
        self.ratios.as_ref()
    }

    /// `stop()`: the run stops between two engine moves; what it mapped is kept and written.
    pub fn stop(&mut self) {
        if let Some(doing) = &self.doing {
            doing.stop();
            self.stopping = true;
        }
    }

    /// `refusal(deck, kit, first)`: why a run on this deck cannot start.
    pub fn refusal(&self, deck: &GoldfishDeck, kit: &GoldfishKit, first: bool) -> Option<String> {
        let Some(id) = deck.id.as_deref() else {
            return Some("Save the deck first: its boards are kept with it.".to_string());
        };
        if let Some(running) = &self.running {
            return Some(format!("{} already.", running.kind.words()));
        }
        if self.deck_id.as_deref() != Some(id) || !self.loaded {
            return Some("The deck's boards are still being read.".to_string());
        }
        let unreadable = &self.files.sides[at(first)].unreadable;
        if !unreadable.is_empty() {
            return Some(format!(
                "{} could not be read by this version, so nothing is written over it. Update the app to map this deck.",
                unreadable.join(", ")
            ));
        }
        if starter_table::engine(&deck.main, kit).is_empty() {
            let why = "None of this deck's cards has a written effect the mapper trusts yet: write some in the \
                       Effects app first.";
            return Some(why.to_string());
        }
        None
    }

    fn launch(
        &mut self,
        app: &App,
        (kind, deck_id, first, total): (Kind, String, bool, usize),
        body: impl FnOnce(&Run) -> Result<String, String> + Send + 'static,
    ) -> bool {
        let stood = stands(app, &deck_id) == Some(true);
        let running = Running { kind, deck_id, first, gone: Arc::default(), stood };
        let (of, store) = (running.clone(), self.store.clone());
        let begun = Work::begin("the Mapper", app.waker.clone(), move |asked, tell| {
            let run = Run { asked, tell, store, of, began: Instant::now(), told: Cell::new(None) };
            tell.say(Doing::Said(body(&run).unwrap_or_else(|why| format!("The run failed: {why}"))));
        });
        match begun {
            Ok(work) => {
                self.said = None;
                self.stopping = false;
                self.running = Some(running);
                self.progress = Some(Progress { done: 0, total, ms: 0 });
                self.doing = Some(work);
                true
            }
            Err(why) => {
                self.said = Some(format!("The run failed: {why}"));
                false
            }
        }
    }

    /// What a run on `deck` begins from, refused in words when it cannot start.
    fn starting(
        &mut self,
        app: &mut App,
        deck: &GoldfishDeck,
        first: bool,
    ) -> Option<(Rc<GoldfishKit>, Recipe, String)> {
        let (kit, recipe) = kits(app);
        if let Some(why) = self.refusal(deck, &kit, first) {
            self.said = Some(why);
            return None;
        }
        Some((kit, recipe, deck.id.clone()?))
    }

    /// `startStarters(deck, kit, first)`: the starter table mapped into the library; both written when it is done or stopped.
    pub fn start_starters(&mut self, app: &mut App, deck: &GoldfishDeck, first: bool) -> bool {
        let Some((kit, recipe, id)) = self.starting(app, deck, first) else { return false };
        let pairs = self.sizes.pairs;
        let total = starter_table::starters(&canonical(&deck.main, &kit), &kit, pairs).len();
        let (side, seed, priors, deck) =
            (self.files.sides[at(first)].clone(), self.seed(), self.priors.clone(), deck.clone());
        self.launch(app, (Kind::Starters, id.clone(), first, total), move |run| {
            let kit = recipe.kit();
            let scripts = mapper::scripts(&deck, &kit);
            let from = side.adopted(&deck.also, &deck.fingerprint).library.rebased(&deck.fingerprint, &scripts);
            let from = BoardLibrary { deck_id: id.clone(), first, ..from };
            let (prior, how) = order_of(priors.as_ref(), &deck, &kit);
            let (at, crew) = (now(), ordered(&crew(&recipe), &prior, priors.as_ref(), &deck));
            let cancelled = run.stop();
            let set = starter_table::Settings { first, seed, pairs, prior, at, cancelled, crew, ..Default::default() };
            let table = starter_table::run_telling(&deck.main, &deck.extra, &kit, &from, &set, &mut |done, all| {
                run.posted(done, all);
            })?;
            let mapped = table.rows.len();
            let kept = StarterRun {
                deck_id: id,
                deck: deck.fingerprint.clone(),
                library: scripts,
                first,
                seed,
                budget: map_search::DEFAULT_BUDGET,
                pairs,
                moves: table.rows.iter().map(|row| i64::from(row.moves)).sum(),
                rows: table.rows,
                ms: i64::try_from(run.ms()).unwrap_or(i64::MAX),
                at,
                stopped: mapped < total,
                version: 1,
                keys: board_read::VERSION,
            };
            let boards = table.library.boards.len();
            let stopped = if kept.stopped { " Stopped before the end; what was mapped is kept." } else { "" };
            run.write(&side.library, Made { library: Some(table.library), starters: Some(kept), ..Made::default() })?;
            Ok(format!("Mapped {mapped} of {total} starters: {} boards in the library.{stopped}{how}", few(boards)))
        })
    }

    /// `startHands(deck, kit, hands, seed, first)`: hands dealt and mapped, counted by kinds of board, the best of each kind
    /// put into the library.
    pub fn start_hands(&mut self, app: &mut App, deck: &GoldfishDeck, hands: i32, first: bool) -> bool {
        let Some((_, recipe, id)) = self.starting(app, deck, first) else { return false };
        let (side, seed, priors, deck) =
            (self.files.sides[at(first)].clone(), self.seed(), self.priors.clone(), deck.clone());
        let hands = hands.clamp(1, mapper::MOST_HANDS);
        self.launch(app, (Kind::Hands, id, first, usize::try_from(hands).unwrap_or(1)), move |run| {
            let kit = recipe.kit();
            // Made on the deck as it is under its earlier print: kept, not staled, by the change of prints.
            let from = side.adopted(&deck.also, &deck.fingerprint).library;
            let (prior, how) = order_of(priors.as_ref(), &deck, &kit);
            let crew = ordered(&crew(&recipe), &prior, priors.as_ref(), &deck);
            let setup = MapperSetup { first, hands, seed, budget: RUN_BUDGET, prior, crew, ..MapperSetup::new(deck) };
            let ran = mapper::run_telling(&setup, &kit, &from, &run.stop(), now(), &mut |n, all| run.posted(n, all));
            let (counts, library) = ran?;
            let counts = MapperRun { ms: i64::try_from(run.ms()).unwrap_or(i64::MAX), ..counts };
            let words = mapper_report::run(&counts);
            run.write(&side.library, Made { library: Some(library), run: Some(counts), ..Made::default() })?;
            Ok(format!("{words}{how}"))
        })
    }

    /// `startCheck(deck, kit, first)`: every line played again on the deck as it is. Kotlin's cannot be stopped; stopped here,
    /// the library stands as it was.
    pub fn start_check(&mut self, app: &mut App, deck: &GoldfishDeck, first: bool) -> bool {
        let Some(id) = deck.id.clone() else {
            self.said = Some("Save the deck first.".to_string());
            return false;
        };
        if self.running.is_some() || self.deck_id.as_ref() != Some(&id) || !self.loaded {
            return false;
        }
        let side = self.files.sides[at(first)].clone();
        if !side.unreadable.is_empty() {
            let files = side.unreadable.join(", ");
            self.said = Some(format!("{files} could not be read; nothing is written over it."));
            return false;
        }
        let from = side.adopted(&deck.also, &deck.fingerprint).library;
        if from.boards.is_empty() {
            return false;
        }
        let (_, recipe) = kits(app);
        let deck = deck.clone();
        self.launch(app, (Kind::Check, id, first, from.boards.len()), move |run| {
            let kit = recipe.kit();
            let from = from.rebased(&deck.fingerprint, &mapper::scripts(&deck, &kit));
            let (main, extra) = (canonical(&deck.main, &kit), canonical(&deck.extra, &kit));
            let went = Cell::new(0);
            let next = from.revalidated_telling(&main, &extra, &kit, &|| run.asked.stopped(), &mut |done, all| {
                went.set(done);
                run.posted(done, all);
            });
            let all = few(from.boards.len());
            let Some(next) = next else {
                return Ok(format!("Stopped after {} of {all} boards; the library is as it was.", few(went.get())));
            };
            let live = next.boards.iter().filter(|b| !b.stale).count();
            run.write(&side.library, Made { library: Some(next), ..Made::default() })?;
            Ok(format!("Played every line again: {} of {all} boards still land on the deck as it is.", few(live)))
        })
    }

    /// `startStress(deck, kit, set, boards, first)`: a set of interruptions held against the boards named, in the order on
    /// show, and the starter table; what each board keeps is written into the library.
    pub fn start_stress(&mut self, app: &mut App, deck: &GoldfishDeck, set: &StressSet, boards: &[String]) -> bool {
        let first = self.first;
        let Some((kit, recipe, id)) = self.starting(app, deck, first) else { return false };
        let missing = stress_run::missing(set, &kit);
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().map(|c| kit.name(*c)).collect();
            self.said = Some(format!(
                "Not written yet: {}. A card with no written effect cannot answer, so nothing was tested.",
                names.join(", ")
            ));
            return false;
        }
        let keys: Vec<String> = boards.iter().take(stress_run::MOST_BOARDS).cloned().collect();
        let side = self.files.sides[at(first)].clone();
        let rows = rows_of(&side);
        let seed = side.starters.as_ref().map_or(1, |table| table.seed);
        let (deck, set) = (deck.clone(), set.clone());
        self.launch(app, (Kind::Stress, id, first, keys.len() + rows.len()), move |run| {
            let kit = recipe.kit();
            let (next, report) = stress_run::run_telling(
                &side.library,
                &rows,
                &deck,
                &set,
                &kit,
                &keys,
                stress_run::BOARD_BUDGET,
                seed,
                &run.stop(),
                &mut |done, all| run.posted(done, all),
            );
            let stopped = if report.stopped { " Stopped before the end; what was tested is kept." } else { "" };
            let words = format!(
                "Stress tested {} boards ({} settled) and {} starters: {} engine moves.{stopped}",
                report.tested,
                report.settled,
                report.hands.len(),
                moves(report.moves)
            );
            let written = run.write(&side.library, Made { library: Some(next), ..Made::default() });
            run.tell.say(Doing::Stressed(set.key(), Box::new(report)));
            written.map(|()| words)
        })
    }

    /// The comparison on show let go, before another is asked.
    pub fn clear_compared(&mut self) {
        self.compared = None;
    }

    /// What runs now, in words.
    pub(crate) fn at_work(&self) -> Option<&'static str> {
        self.running.as_ref().map(|running| running.kind.words())
    }

    fn already(&mut self) -> bool {
        if let Some(running) = &self.running {
            self.said = Some(format!("{} already.", running.kind.words()));
        }
        self.running.is_some()
    }

    /// `startCompare(a, b, label, ask, kit)`: two versions on the same hands, refused before anything is mapped when a card
    /// they differ in cannot be played.
    pub fn start_compare(&mut self, app: &mut App, a: &GoldfishDeck, b: &GoldfishDeck, label: &str, ask: &Ask) -> bool {
        if self.already() {
            return false;
        }
        let (kit, recipe) = kits(app);
        let (first, seed, most) = (self.first, self.seed(), self.sizes.compared);
        let guard = version_compare::check(a, b, &kit);
        let refused = (!guard.ok()).then(|| {
            let setup = CompareSetup::new(a.clone(), b.clone(), ask.read());
            version_compare::run(&setup, &kit, &mut MapCache::default(), &(Rc::new(|| true) as Rc<dyn Fn() -> bool>))
        });
        let stands = refused.is_some();
        self.compared = Some(Compared {
            label: label.to_string(),
            ask: ask.name(),
            first,
            seed,
            a: a.clone(),
            b: b.clone(),
            progress: None,
            result: refused,
        });
        if stands {
            return false;
        }
        let (a, b, ask, cache) = (a.clone(), b.clone(), ask.clone(), self.cache.clone());
        let id = a.id.clone().unwrap_or_default();
        self.launch(app, (Kind::Compare, id, first, usize::try_from(most).unwrap_or(1)), move |run| {
            let kit = recipe.kit();
            let setup = CompareSetup {
                first,
                seed,
                batch: COMPARE_BATCH,
                most,
                budget: RUN_BUDGET,
                crew: crew(&recipe),
                ..CompareSetup::new(a, b, ask.read())
            };
            let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
            let r = version_compare::run_telling(&setup, &kit, &mut cache, &run.stop(), &mut |p| {
                run.posted(usize::try_from(p.hands).unwrap_or(0), usize::try_from(p.most).unwrap_or(0));
                run.tell.say(Doing::Compared(p));
            });
            let r = Comparison { ms: i64::try_from(run.ms()).unwrap_or(i64::MAX), ..r };
            let words = compare_words::all(&r, &ask.name(), "the change", &|c| format!("#{c}"));
            run.tell.say(Doing::Comparison(Box::new(r)));
            Ok(words.into_iter().take(2).collect::<Vec<_>>().join(" "))
        })
    }

    /// `closeCompare()`: stopped if it is under way.
    pub fn close_compare(&mut self) {
        if self.running.as_ref().is_some_and(|r| r.kind == Kind::Compare) {
            self.stop();
        }
    }

    /// `startWithout(deck, kit, ask)`: each engine card measured without a copy of it, the rows shown as each is done.
    pub fn start_without(&mut self, app: &mut App, deck: &GoldfishDeck, ask: &Ask) -> bool {
        if self.already() {
            return false;
        }
        let (kit, recipe) = kits(app);
        let total = starter_table::engine(&deck.main, &kit).len();
        if total == 0 {
            self.said = Some("None of this deck's cards has a written effect the mapper trusts yet.".to_string());
            return false;
        }
        let (first, seed, cache) = (self.first, self.seed(), self.cache.clone());
        let Sizes { without: hands, copies, .. } = self.sizes;
        self.without =
            Some(Without { print: deck.fingerprint.clone(), first, ask: ask.name(), rows: Vec::new(), hands });
        let (deck, ask) = (deck.clone(), ask.clone());
        self.launch(app, (Kind::Without, deck.id.clone().unwrap_or_default(), first, total), move |run| {
            let kit = recipe.kit();
            let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
            let (stop, crew) = (run.stop(), crew(&recipe));
            let set = ablation::Settings { first, seed, hands, budget: RUN_BUDGET, stop, crew };
            let rows =
                ablation::engine_telling(&deck, copies, &ask.read(), &kit, &mut cache, &set, &mut |row, n, all| {
                    run.posted(n, all);
                    run.tell.say(Doing::Without(Box::new(row.clone())));
                });
            Ok(format!("Measured {} of {total} cards without them, on {} hands each.", rows.len(), count(hands)))
        })
    }

    /// `startRatios(deck, kit, swaps, ask, held, hands)`: swaps of the deck's ratios each compared with it, called once all are.
    pub fn start_ratios(
        &mut self,
        app: &mut App,
        deck: &GoldfishDeck,
        swaps: Vec<Swap>,
        ask: &Ask,
        held: Option<FieldHold>,
        hands: i32,
    ) -> bool {
        if self.already() {
            return false;
        }
        if swaps.is_empty() {
            let why = "No swap to compare: the engine has no card below its limit, or only one card.";
            self.said = Some(why.to_string());
            return false;
        }
        let (_, recipe) = kits(app);
        let (first, seed, cache) = (self.first, self.seed(), self.cache.clone());
        self.ratios = Some(Ratios {
            print: deck.fingerprint.clone(),
            first,
            ask: ask.name(),
            hands,
            swaps: swaps.clone(),
            held: held.clone(),
            steps: Vec::new(),
            result: None,
        });
        let (deck, ask) = (deck.clone(), ask.clone());
        self.launch(app, (Kind::Ratios, deck.id.clone().unwrap_or_default(), first, swaps.len()), move |run| {
            let kit = recipe.kit();
            let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
            let (stop, crew) = (run.stop(), crew(&recipe));
            let set = ratio_search::Settings { against: held, first, seed, hands, budget: RUN_BUDGET, stop, crew };
            let told = &mut |step: &Step, n: usize, all: usize| {
                run.posted(n, all);
                run.tell.say(Doing::Ratio(Box::new(step.clone())));
            };
            let r = ratio_search::run_telling(&deck, &swaps, &ask.read(), &kit, &mut cache, &set, told);
            let done = r.steps.iter().filter(|step| step.complete()).count();
            let better = match r.better().len() {
                0 => "none called better.".to_string(),
                n => format!("{n} called better."),
            };
            run.tell.say(Doing::Ratios(Box::new(r)));
            Ok(format!("Compared {done} of {} swaps: {better}", swaps.len()))
        })
    }

    /// `closeRatios()`: stopped if it is under way.
    pub fn close_ratios(&mut self) {
        if self.running.as_ref().is_some_and(|r| r.kind == Kind::Ratios) {
            self.stop();
        }
    }

    // ---- a line made again ------------------------------------------------------------------------------------------

    /// The line being made into a replay.
    pub fn opening(&self) -> Option<&MapLine> {
        self.opening.as_ref().map(|(line, ..)| line)
    }

    /// `replay(line, main, extra, kit)`: a kept line played again on the deck as it is, then opened on the duel's page as a
    /// replay that is kept only if the person keeps it. One at a time.
    pub fn replay(&mut self, app: &mut App, line: &MapLine, deck: &GoldfishDeck) {
        self.again(app, line, deck, None);
    }

    /// `teach(entry, line)`: a line of a board taught to Ai: played again on the deck as it is, and kept in its playbook only
    /// when it still plays whole, with the engine's proof on it; or it is said why not.
    pub fn teach(&mut self, app: &mut App, entry: &BoardEntry, line: &MapLine, deck: &GoldfishDeck) {
        let Some(id) = self.deck_id.clone() else { return };
        let Some(draft) = mapper_lines::draft(entry, line, &|c| name(app, c)) else {
            app.note("This board cannot be taught: it is stale, or its line makes no move");
            return;
        };
        let first = line.deal.first;
        if playbooks::refs(app, &id).contains(&mapper_lines::reference(&entry.key, first)) {
            app.note(format!("{} already knows this line", app.assistant()));
            return;
        }
        let lesson = Lesson {
            deck: id,
            draft,
            library: self.files.sides[at(first)].library.library.clone(),
            // Played again on the deck as it is: its print now is what the proof is of.
            print: deck.fingerprint.clone(),
        };
        self.again(app, line, deck, Some(lesson));
    }

    fn again(&mut self, app: &mut App, line: &MapLine, deck: &GoldfishDeck, lesson: Option<Lesson>) {
        if self.opening.is_some() {
            return;
        }
        let (_, recipe) = kits(app);
        let (again, deck) = (line.clone(), deck.clone());
        let begun = Work::begin("a line made again", app.waker.clone(), move |_, tell| {
            let kit = recipe.kit();
            let (main, extra) = (canonical(&deck.main, &kit), canonical(&deck.extra, &kit));
            let r = map_replay::of(&again, &main, &extra, &kit);
            let record = r.game.map(|game| DuelCodec::encode(&game.record("", None, None, 0)).expect("a duel writes"));
            tell.say(Opened { record, problem: r.problem });
        });
        match begun {
            Ok(work) => self.opening = Some((line.clone(), lesson, work)),
            Err(why) => self.said = Some(format!("The line could not be played again: {why}")),
        }
    }

    fn take_opened(&mut self, app: &mut App) -> bool {
        let Some((line, lesson, work)) = &mut self.opening else { return false };
        let Some(came) = work.next() else { return false };
        let line = line.clone();
        match came {
            Came::Found(opened) => match lesson.take() {
                Some(lesson) => taught(app, &line, &opened, &lesson),
                None => watch(app, &line, &opened),
            },
            Came::Died(why) => self.said = Some(format!("The line could not be played again: {why}")),
            Came::Over => self.opening = None,
        }
        true
    }

    pub(super) fn take(&mut self, app: &mut App) -> bool {
        let mut changed = self.take_files(app);
        while let Some(came) = self.doing.as_ref().and_then(Work::next) {
            changed = true;
            match came {
                Came::Found(doing) => self.took(doing),
                Came::Died(why) => self.said = Some(format!("The run failed: {why}")),
                Came::Over => {
                    self.doing = None;
                    let ran = self.running.take();
                    self.stopping = false;
                    // Deleted on another device while it ran, its deck is not asked for its boards again: they go too (B352).
                    let gone = |r: &Running| r.stood && stands(app, &r.deck_id) == Some(false);
                    if let Some(ran) = ran.filter(gone) {
                        self.forget_deck(&ran.deck_id);
                    }
                    if std::mem::take(&mut self.came) {
                        self.reload(app);
                    }
                }
            }
        }
        while self.take_opened(app) {
            changed = true;
        }
        changed
    }

    fn took(&mut self, doing: Doing) {
        match doing {
            Doing::Progress(p) => self.progress = Some(p),
            Doing::Made(made) => self.took_made(*made),
            Doing::Stressed(set, report) => {
                // Another deck may have been opened since: its sets have the same names.
                let of = self.running.as_ref().filter(|r| Some(&*r.deck_id) == self.deck_id.as_deref());
                if let Some(first) = of.map(|r| r.first) {
                    self.stressed.insert((set, first), *report);
                }
            }
            Doing::Compared(p) => {
                if let Some(compared) = &mut self.compared {
                    compared.progress = Some(p);
                }
            }
            Doing::Comparison(r) => {
                if let Some(compared) = &mut self.compared {
                    compared.result = Some(*r);
                }
            }
            Doing::Without(row) => {
                if let Some(without) = &mut self.without {
                    without.rows.push(*row);
                }
            }
            Doing::Ratio(step) => {
                if let Some(ratios) = &mut self.ratios {
                    ratios.steps.push(*step);
                }
            }
            Doing::Ratios(r) => {
                if let Some(ratios) = &mut self.ratios {
                    ratios.steps.clone_from(&r.steps);
                    ratios.result = Some(*r);
                }
            }
            Doing::Said(words) => self.said = Some(words),
        }
    }

    fn took_made(&mut self, made: Made) {
        let Some(running) = &self.running else { return };
        if self.deck_id.as_deref() == Some(&*running.deck_id) {
            let side: &mut Side = &mut self.files.sides[at(running.first)];
            if let Some(library) = made.library {
                side.library = library;
            }
            side.run = made.run.or(side.run.take());
            side.starters = made.starters.or(side.starters.take());
            self.wrote += 1;
        }
        self.revision += 1;
    }

    /// The run of a deck that is deleted: it writes nothing from here on.
    pub(super) fn abandon(&mut self) {
        if let Some(running) = self.running.take() {
            *running.gone.lock().unwrap_or_else(PoisonError::into_inner) = true;
        }
        self.doing = None;
        self.progress = None;
        self.stopping = false;
    }
}

/// A card's name as the page says it (`name(h, id)`).
pub fn name(app: &App, id: i32) -> String {
    if id == 0 {
        return "Token".to_string();
    }
    app.builder.cards.by_id(CardId(id)).map_or_else(|| format!("#{id}"), |card| card.name.clone())
}

/// What a line played again is to teach, once it is seen to play whole.
pub(super) struct Lesson {
    /// The deck whose playbook it joins.
    deck: String,
    draft: Draft,
    /// The scripts' print the board was mapped on.
    library: String,
    /// The deck's, as it is.
    print: String,
}

/// The line kept in the deck's playbook, or why it is not (`MapperPage.kt`'s `teach`).
fn taught(app: &mut App, line: &MapLine, opened: &Opened, lesson: &Lesson) {
    if opened.record.is_none() || opened.problem.is_some() {
        let why = opened.problem.as_deref().unwrap_or("the hand could not be dealt");
        app.failed(format!("Not taught: the line no longer plays on the deck as it is ({why})"));
        return;
    }
    let at = now();
    let prove = |play: &Play| mapper_lines::check(play, line, &lesson.library, at, &lesson.print);
    let said = playbooks::keep(app, &lesson.deck, std::slice::from_ref(&lesson.draft), Some(&prove));
    let first = kotlin::lines(&said).first().copied().unwrap_or_default().to_string();
    app.note(if kotlin::is_blank(&first) { "Taught".to_string() } else { first });
}

/// The line on the duel's page (`MapperPage.kt`'s `replay`).
fn watch(app: &mut App, line: &MapLine, opened: &Opened) {
    let record = opened.record.as_deref().and_then(DuelCodec::decode);
    let Some(game) = record.and_then(|record| DuelGame::of(&record).ok()) else {
        let why = opened.problem.as_deref().unwrap_or("the hand could not be dealt");
        app.failed(format!("The line could not be played: {why}"));
        return;
    };
    let cards: Vec<String> = line.starter().iter().map(|c| name(app, *c)).collect();
    let going = if line.deal.first { "first" } else { "second" };
    let title = format!("Gameplay Mapper: {}, going {going}", cards.join(" + "));
    app.with(|duels: &mut Duels, _| duels.open_game(&title, &game));
    app.go(PageId::Duel, None);
    if let Some(why) = &opened.problem {
        app.failed(format!("The line stopped short: {why}"));
    }
}

impl Mappers {
    /// `demoWithout`: every engine card measured here and now, for a scene.
    pub fn demo_without(&mut self, app: &mut App, deck: &GoldfishDeck, ask: &Ask, hands: i32, budget: i32) {
        let (kit, _) = kits(app);
        let set = ablation::Settings {
            first: self.first,
            seed: 1,
            hands,
            budget,
            stop: Rc::new(|| false),
            crew: Crew::default(),
        };
        let rows = ablation::engine(deck, Copies::One, &ask.read(), &kit, &mut MapCache::default(), &set);
        let print = deck.fingerprint.clone();
        self.without = Some(Without { print, first: self.first, ask: ask.name(), rows, hands });
    }

    /// `demoStress`: the sets made the suite, each tested here and now in memory, for a scene.
    pub fn demo_stress(&mut self, app: &mut App, deck: &GoldfishDeck, sets: &[StressSet], budget: i32) {
        self.demo_suite(sets);
        let (kit, _) = kits(app);
        let never = Rc::new(|| false) as Rc<dyn Fn() -> bool>;
        for set in sets {
            let keys: Vec<String> =
                self.ordered().iter().take(stress_run::MOST_BOARDS).map(|r| r.entry.key.clone()).collect();
            let side = self.side();
            let rows = side.starters.as_ref().map(|table| table.rows.clone()).unwrap_or_default();
            let (library, report) = stress_run::run(&side.library, &rows, deck, set, &kit, &keys, budget, 1, &never);
            self.files.sides[at(self.first)].library = library;
            self.stressed.insert((set.key(), self.first), report);
        }
        self.stress_set = sets.first().map(StressSet::key);
        self.revision += 1;
    }

    /// `demoSuite`: the sets made the suite, in memory.
    pub fn demo_suite(&mut self, sets: &[StressSet]) {
        self.files.suite = sets.iter().fold(StressSuite::default(), |suite, set| suite.put(set));
    }

    /// `demoCompare`: two versions compared here and now, for a scene.
    pub fn demo_compare(&mut self, app: &mut App, decks: [GoldfishDeck; 2], label: &str, hands: i32, budget: i32) {
        let (kit, _) = kits(app);
        let [a, b] = decks;
        let ask = CompareAsk::any();
        let setup = CompareSetup {
            first: self.first,
            seed: 1,
            batch: hands,
            most: hands,
            budget,
            sequential: false,
            ..CompareSetup::new(a.clone(), b.clone(), ask.clone())
        };
        let never = Rc::new(|| false) as Rc<dyn Fn() -> bool>;
        let result = version_compare::run(&setup, &kit, &mut MapCache::default(), &never);
        self.compared = Some(Compared {
            label: label.to_string(),
            ask: ask.name,
            first: self.first,
            seed: 1,
            a,
            b,
            progress: None,
            result: Some(result),
        });
    }

    /// `demoRatios`: swaps searched here and now, for a scene.
    pub fn demo_ratios(
        &mut self,
        app: &mut App,
        deck: &GoldfishDeck,
        swaps: Vec<Swap>,
        held: Option<FieldHold>,
        (hands, budget): (i32, i32),
    ) {
        let (kit, _) = kits(app);
        let ask = CompareAsk::interruptions(1);
        let set = ratio_search::Settings {
            against: held.clone(),
            first: self.first,
            seed: 1,
            hands,
            budget,
            stop: Rc::new(|| false),
            crew: Crew::default(),
        };
        let r = ratio_search::run(deck, &swaps, &ask, &kit, &mut MapCache::default(), &set);
        self.ratios = Some(Ratios {
            print: deck.fingerprint.clone(),
            first: self.first,
            ask: ask.name,
            hands,
            swaps,
            held,
            steps: r.steps.clone(),
            result: Some(r),
        });
    }
}
