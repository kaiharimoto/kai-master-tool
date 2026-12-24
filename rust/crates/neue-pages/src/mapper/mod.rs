//! Gameplay Mapper's holder (`mapper/Mappers.kt`, Phase M): the open deck's files under `effects/mapper/<deck>/` (its libraries
//! of end boards, its runs, its starter tables, its presets and its stress suite), what is on screen of them, and the runs
//! ([`runs`]), each on a thread of its own with the person's Stop. It lives as long as the app, so a run goes on while the
//! page is left.
//!
//! A file that is there and cannot be read is never written over: the runs say so and do not begin, and neither is a preset or
//! a set kept. Kotlin reads such a file of presets or of sets as none, and its next save writes over it.

pub mod puzzles;
pub mod runs;
pub mod series;
pub mod training;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::mapper::board_library::{self, BoardEntry, BoardLibrary};
use neue_core::duel::mapper::board_query::{self, BoardFilter, BoardPreset, Ranked};
use neue_core::duel::mapper::board_read::{BoardTraits, MORE_IS_BETTER};
use neue_core::duel::mapper::compare::version_compare::MapCache;
use neue_core::duel::mapper::map_line::MapLine;
use neue_core::duel::mapper::mapper::{self, MapperRun};
use neue_core::duel::mapper::mapper_files::{self, MapperPresets, StarterRun};
use neue_core::duel::mapper::mapper_view::{self, Density, Order};
use neue_core::duel::mapper::starter_table::Row;
use neue_core::duel::mapper::stress::stress_run::Report;
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet, StressSuite};
use neue_core::kotlin;
use neue_core::kotlinx::Failure;

use crate::library::now;
use crate::pages::duel::store::{Kept, Store};
use crate::shell::{App, Held};
use crate::work::{Came, Work};

use runs::{Compared, Doing, Opened, Progress, Ratios, Running, Without};

/// The folder of the library of effects, in which the Mapper's is.
/// What is said of a file of the deck that could not be written, so is not shown as kept.
const NOT_WRITTEN: &str =
    "That could not be written just now (is the disk full?), so it was not kept. Try again in a moment.";
const FOLDER: &str = "effects";

/// The page's tabs (`MapperTab`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum Tab {
    #[default]
    Library,
    Starters,
    Stress,
    Puzzles,
    Training,
}

impl Tab {
    /// All of them, in order.
    pub const ALL: [Tab; 5] = [Tab::Library, Tab::Starters, Tab::Stress, Tab::Puzzles, Tab::Training];

    /// Its words.
    pub fn words(self) -> &'static str {
        match self {
            Tab::Library => "Library",
            Tab::Starters => "Starters",
            Tab::Stress => "Stress",
            Tab::Puzzles => "Puzzles",
            Tab::Training => "Training",
        }
    }

    /// `shown(trains)`: those this device offers, Training only where the trainer runs.
    pub fn shown(trains: bool) -> Vec<Tab> {
        Tab::ALL.into_iter().filter(|tab| trains || *tab != Tab::Training).collect()
    }
}

/// What the library shows (`MapperShow`): its boards at a density, or the map of two traits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Show {
    Overview,
    Rows,
    Cards,
    Map,
}

impl Show {
    /// All of them, in order.
    pub const ALL: [Show; 4] = [Show::Overview, Show::Rows, Show::Cards, Show::Map];

    /// Its words.
    pub fn words(self) -> &'static str {
        match self {
            Show::Overview => "Overview",
            Show::Rows => "Rows",
            Show::Cards => "Cards",
            Show::Map => "Map",
        }
    }

    /// Its density; the map has none.
    pub fn density(self) -> Option<Density> {
        match self {
            Show::Overview => Some(Density::Overview),
            Show::Rows => Some(Density::Rows),
            Show::Cards => Some(Density::Cards),
            Show::Map => None,
        }
    }

    /// `of(d)`.
    pub fn of(density: Density) -> Show {
        match density {
            Density::Overview => Show::Overview,
            Density::Rows => Show::Rows,
            Density::Cards => Show::Cards,
        }
    }
}

/// One side of the deck's files, going first or second (`MapperSide`).
#[derive(Debug, Clone, Default)]
pub struct Side {
    /// Its boards.
    pub library: BoardLibrary,
    /// The last run's counts.
    pub run: Option<MapperRun>,
    /// Its starter table.
    pub starters: Option<StarterRun>,
    /// The names of the files there that do not read, which are never written over.
    pub unreadable: Vec<String>,
}

impl Side {
    /// `adopted(from, to)`: what was made on the deck as it is under an earlier print of it, moved to its print now.
    fn adopted(&self, from: &[String], to: &str) -> Side {
        Side {
            library: self.library.adopted(from, to),
            run: self.run.as_ref().map(|run| run.adopted(from, to)),
            starters: self.starters.as_ref().map(|table| table.adopted(from, to)),
            unreadable: self.unreadable.clone(),
        }
    }
}

/// A deck's files as they were read.
#[derive(Debug, Clone, Default)]
struct Files {
    /// Going second, then first: by [`at`].
    sides: [Side; 2],
    presets: MapperPresets,
    suite: StressSuite,
    /// The presets' file, and the suite's, when it is there and does not read.
    unread: [Option<&'static str>; 2],
}

/// Where a side is.
fn at(first: bool) -> usize {
    usize::from(first)
}

/// Only the boards of one starter (`Mappers.Only`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Only {
    /// The starter, in words.
    pub words: String,
    /// The boards.
    pub keys: Vec<String>,
}

type Remembered<K, V> = RefCell<Option<(K, V)>>;
/// What a ranking is of: the revision, the side, the query and the starter it is cut to.
type Asked = (u32, bool, BoardPreset, Option<Only>);

/// The Mapper (`Mappers`).
#[allow(clippy::struct_excessive_bools)] // What is open on the page, each its own switch.
pub struct Mappers {
    store: Store,
    /// The tab on show.
    pub tab: Tab,
    /// Going first (five cards) or second (six): two libraries.
    pub first: bool,
    /// The deck whose files are read.
    deck_id: Option<String>,
    files: Files,
    /// Whether they have been.
    loaded: bool,
    /// The filters and weights on screen: a preset's, or the person's own until they are saved.
    query: BoardPreset,
    /// The board in the inspector, by its key.
    pub selected: Option<String>,
    /// What the library shows, once it was chosen; until then its density follows how long it is.
    pub chosen_show: Option<Show>,
    /// What the library is ordered by.
    pub order: Order,
    /// The weights, bounds and card rules unfolded beside the library.
    pub tuning: bool,
    /// A run's settings unfolded on its line.
    pub run_settings: bool,
    /// The two traits the map plots, across and up.
    pub plot: (String, String),
    /// Only the boards of one starter.
    pub only: Option<Only>,
    /// A phone's inspector, open over the list.
    pub inspecting: bool,
    /// The starter row chosen, by its cards.
    pub starter: Option<Vec<i32>>,
    /// The name being given to the query, while it is.
    pub naming: Option<String>,
    /// Hands a run deals, as typed; none for the device's own number.
    pub hands_text: Option<String>,
    /// The seed, as typed.
    pub seed_text: String,
    /// A line about the last run or file: finished, stopped, failed, unreadable.
    pub said: Option<String>,
    /// Moves on whenever a file is written or read again, and the libraries with it.
    pub revision: u32,
    /// The card being added to the stress suite, as typed.
    pub adding: String,
    /// The set of the stress suite on show, by its key.
    pub stress_set: Option<String>,
    /// The last run of each set since the app opened, by its key and side.
    stressed: HashMap<(String, bool), Report>,
    /// The starter whose stress line is open.
    pub stress_starter: Option<Vec<i32>>,
    /// "Compare with…" is to open once its page is on show, read once.
    pub comparing: bool,
    /// What of it, by simulated matches: Ai's offer (`preset`, `presetDeck`, `presetMatches`).
    pub(crate) matches: Option<series::Asked>,
    compared: Option<Compared>,
    without: Option<Without>,
    ratios: Option<Ratios>,
    /// Maps kept as long as the app runs by what they depend on, so a version compared once costs nothing the next time.
    cache: Arc<Mutex<MapCache>>,
    /// What the run being begun is to take, the runs' own unless a tool asks for others.
    sizes: runs::Sizes,
    running: Option<Running>,
    progress: Option<Progress>,
    doing: Option<Work<Doing>>,
    /// A run asked to stop that has not said its last word yet.
    stopping: bool,
    /// The line being made again: to be watched, or taught.
    opening: Option<(MapLine, Option<runs::Lesson>, Work<Opened>)>,
    reading: Option<Work<(String, Files)>>,
    ranked: Remembered<Asked, Rc<Vec<Ranked>>>,
    ordered: Remembered<(*const Vec<Ranked>, Order), Rc<Vec<Ranked>>>,
    shares: Remembered<(u32, bool), HashMap<BoardTraits, f64>>,
    /// What orders a run's moves, with a word on it: a network the person trained, once there is one.
    pub priors: Option<runs::Priors>,
}

impl Held for Mappers {
    fn make(app: &App) -> Self {
        Mappers {
            store: Store::under(app.folder.clone(), FOLDER),
            tab: Tab::Library,
            first: true,
            deck_id: None,
            files: Files::default(),
            loaded: false,
            query: BoardPreset::default_preset(),
            selected: None,
            chosen_show: None,
            order: Order::Asked,
            tuning: false,
            run_settings: false,
            plot: ("bodies".to_string(), "interruptions".to_string()),
            only: None,
            inspecting: false,
            starter: None,
            naming: None,
            hands_text: None,
            seed_text: "1".to_string(),
            said: None,
            revision: 0,
            adding: String::new(),
            stress_set: None,
            stressed: HashMap::new(),
            stress_starter: None,
            comparing: false,
            matches: None,
            compared: None,
            without: None,
            ratios: None,
            cache: Arc::default(),
            sizes: runs::Sizes::default(),
            running: None,
            progress: None,
            doing: None,
            stopping: false,
            opening: None,
            reading: None,
            ranked: RefCell::default(),
            ordered: RefCell::default(),
            shares: RefCell::default(),
            priors: None,
        }
    }
}

/// `text` kept as `rel`, or why it could not be.
fn keep(store: &Store, rel: &str, text: Result<String, Failure>) -> Result<(), String> {
    store.write(rel, &text.map_err(|failure| format!("{failure:?}"))?)
}

/// `read(id)`, with the presets and the suite: a deck's files, read on whichever thread asks.
fn read(store: &Store, id: &str) -> Files {
    let side = |first: bool| {
        let mut unreadable = Vec::new();
        let mut said = |rel: &str| {
            unreadable.push(rel.rsplit_once('/').map_or(rel, |(_, name)| name).to_string());
        };
        let (library, run, starters) =
            (mapper_files::library(id, first), mapper_files::run(id, first), mapper_files::starters(id, first));
        let empty = BoardLibrary { deck_id: id.to_string(), first, ..BoardLibrary::default() };
        let library = one(store, &library, board_library::decode, &mut said).unwrap_or(empty);
        let run = one(store, &run, mapper::decode_run, &mut said);
        let starters = one(store, &starters, mapper_files::decode_starters, &mut said);
        Side { library, run, starters, unreadable }
    };
    let sides = [side(false), side(true)];
    let mut unread = [None, None];
    let presets = one(store, &mapper_files::presets(id), mapper_files::decode_presets, &mut |_| {
        unread[0] = Some("presets.json");
    });
    let suite = one(store, &mapper_files::suite(id), stress_suite::decode, &mut |_| unread[1] = Some("suite.json"));
    Files { sides, presets: presets.unwrap_or_default(), suite: suite.unwrap_or_default(), unread }
}

/// One file read, `unread` told of one that is there and does not.
fn one<T>(store: &Store, rel: &str, parse: impl FnOnce(&str) -> Option<T>, unread: &mut dyn FnMut(&str)) -> Option<T> {
    match store.read(rel, parse) {
        Kept::Read(read) => Some(read),
        Kept::None => None,
        Kept::Unread => {
            unread(rel);
            None
        }
    }
}

/// The files read again over what this device holds (a sync or a restore brought them): runs only add, so its boards are put
/// together with the file's, and written back when that is more than the file has.
fn reread(store: &Store, id: &str, mine: &[Side; 2]) -> Files {
    let mut files = read(store, id);
    for first in [true, false] {
        let side = &mut files.sides[at(first)];
        if !side.unreadable.is_empty() {
            continue;
        }
        let merged = mine[at(first)].library.merged(&side.library);
        if merged != side.library {
            // Not written, it is still held here, and the next run writes it.
            let _ = keep(store, &mapper_files::library(id, first), merged.encode());
            side.library = merged;
        }
    }
    files
}

impl Mappers {
    /// The deck whose files are read, or being read.
    pub fn deck_id(&self) -> Option<&str> {
        self.deck_id.as_deref()
    }

    /// Whether its files have been read.
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// The side on show.
    pub fn side(&self) -> &Side {
        &self.files.sides[at(self.first)]
    }

    /// The side going first, or second.
    pub fn side_going(&self, first: bool) -> &Side {
        &self.files.sides[at(first)]
    }

    /// What the deck's boards are asked.
    pub fn presets(&self) -> &MapperPresets {
        &self.files.presets
    }

    /// The sets of interruptions the deck is tested against.
    pub fn suite(&self) -> &StressSuite {
        &self.files.suite
    }

    /// The filters and weights on show.
    pub fn query(&self) -> &BoardPreset {
        &self.query
    }

    // ---- the files --------------------------------------------------------------------------------------------------

    /// `open(id)`: that deck's files read, unless they are the ones that are.
    pub fn open(&mut self, app: &App, id: Option<&str>) {
        let Some(id) = id else {
            if self.deck_id.is_some() && self.running.is_none() {
                self.let_go();
            }
            return;
        };
        if self.deck_id.as_deref() == Some(id) && (self.loaded || self.reading.is_some()) {
            return;
        }
        if self.deck_id.as_deref() != Some(id) {
            self.let_go();
            self.deck_id = Some(id.to_string());
        }
        self.begin_reading(app, id, None);
    }

    /// Its files are being read.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// `reload()`, after a sync or a restore: the files read again and put together with what is held here. A run under way
    /// keeps its own, and writes them after.
    pub fn reload(&mut self, app: &App) {
        if self.running.is_some() {
            return;
        }
        let Some(id) = self.deck_id.clone() else { return };
        let mine = self.loaded.then(|| self.files.sides.clone());
        self.begin_reading(app, &id, mine);
    }

    fn begin_reading(&mut self, app: &App, id: &str, mine: Option<[Side; 2]>) {
        let (store, id) = (self.store.clone(), id.to_string());
        let begun = Work::begin("the Mapper's files", app.waker.clone(), move |_, tell| {
            let files = mine.map_or_else(|| read(&store, &id), |mine| reread(&store, &id, &mine));
            tell.say((id, files));
        });
        match begun {
            Ok(work) => self.reading = Some(work),
            Err(why) => self.said = Some(why),
        }
    }

    fn let_go(&mut self) {
        self.deck_id = None;
        self.files = Files::default();
        self.loaded = false;
        self.selected = None;
        self.starter = None;
        self.only = None;
        self.stress_set = None;
        self.stress_starter = None;
        self.stressed = HashMap::new();
        self.reading = None;
        self.revision += 1;
    }

    fn took_files(&mut self, id: &str, files: Files) {
        if self.deck_id.as_deref() != Some(id) {
            return;
        }
        self.files = files;
        if !self.loaded {
            let presets = &self.files.presets;
            self.query = presets.by_id(&presets.chosen).unwrap_or_else(BoardPreset::default_preset);
        }
        self.loaded = true;
        self.revision += 1;
        if let Some(name) = self.files.unread.iter().flatten().next() {
            self.said = Some(unread(name));
        }
    }

    /// `forgetDeck(id)`: its folder goes with it, and a run of it stops.
    pub fn forget_deck(&mut self, id: &str) {
        if self.deck_id.as_deref() == Some(id) {
            self.let_go();
        }
        if self.running.as_ref().is_some_and(|r| r.deck_id == id) {
            self.abandon();
        }
        self.deleted(id);
    }

    fn deleted(&mut self, id: &str) {
        if let Err(why) = self.store.remove_all(&mapper_files::deck(id)) {
            self.said = Some(why);
        }
    }

    /// The deck's file of `rel` written now. Whether it was: one that could not be is not to be shown as kept (B438).
    fn write_small(&mut self, rel: &str, text: Result<String, Failure>) -> bool {
        let kept = keep(&self.store, rel, text);
        if kept.is_err() {
            self.said = Some(NOT_WRITTEN.to_string());
        }
        self.revision += 1;
        kept.is_ok()
    }

    // ---- the stress suite -------------------------------------------------------------------------------------------

    /// `shownSet()`: the set the Stress tab shows, or the first of the suite.
    pub fn shown_set(&self) -> Option<&StressSet> {
        let chosen = self.stress_set.as_deref().and_then(|key| self.files.suite.by_key(key));
        chosen.or_else(|| self.files.suite.sets.first())
    }

    /// `putSet(set)`: a set put into the suite, in place of its twin, and shown. Whether it was.
    pub fn put_set(&mut self, set: &StressSet) -> bool {
        let next = self.files.suite.put(set);
        let kept = self.set_suite(next);
        if kept {
            self.stress_set = Some(set.key());
        }
        kept
    }

    /// `removeSet(key)`.
    pub fn remove_set(&mut self, key: &str) -> bool {
        let next = self.files.suite.remove(key);
        let kept = self.set_suite(next);
        if kept && self.stress_set.as_deref() == Some(key) {
            self.stress_set = None;
        }
        kept
    }

    fn set_suite(&mut self, next: StressSuite) -> bool {
        let Some(id) = self.keeping(1) else { return false };
        let kept = self.write_small(&mapper_files::suite(&id), next.encode());
        if kept {
            self.files.suite = next;
        }
        kept
    }

    /// The deck a small file may be written for now; one that did not read is left as it is, and that is said.
    fn keeping(&mut self, which: usize) -> Option<String> {
        if let Some(name) = self.files.unread[which] {
            self.said = Some(unread(name));
            return None;
        }
        self.deck_id.clone().filter(|_| self.loaded)
    }

    /// `stressReport(key, first)`: the last run of a set since the app opened.
    pub fn stress_report(&self, key: &str) -> Option<&Report> {
        self.stress_report_going(key, self.first)
    }

    /// The same, of the side going first or second.
    pub(crate) fn stress_report_going(&self, key: &str, first: bool) -> Option<&Report> {
        self.stressed.get(&(key.to_string(), first))
    }

    /// `read(id)` and `readPresets(id)`: any deck's files, to be read on whichever thread asks.
    pub(crate) fn reader(&self, id: &str) -> impl FnOnce() -> ([Side; 2], MapperPresets) + Send + use<> {
        let (store, id) = (self.store.clone(), id.to_string());
        move || {
            let files = read(&store, &id);
            (files.sides, files.presets)
        }
    }

    // ---- what is on show --------------------------------------------------------------------------------------------

    /// `show(boards, phone)`: what the library shows: what was chosen, else the density that suits so many boards.
    pub fn show(&self, boards: usize, phone: bool) -> Show {
        let chosen = self.chosen_show.filter(|show| !(phone && *show == Show::Rows));
        chosen.unwrap_or_else(|| Show::of(mapper_view::auto_density(boards as i32, phone)))
    }

    /// `stepDensity(denser)`: a step denser or looser than what is on show; the map steps back into the list.
    pub fn step_density(&mut self, denser: bool, boards: usize, phone: bool) {
        let on = |d: Density| if denser { d.denser() } else { d.looser() };
        let mut next = on(self.show(boards, phone).density().unwrap_or(Density::Cards));
        if phone && next == Density::Rows {
            next = on(next);
        }
        self.chosen_show = Some(Show::of(next));
    }

    /// `ranked()`: the side's library as the query ranks it, one starter's boards when one is chosen.
    pub fn ranked(&self) -> Rc<Vec<Ranked>> {
        let key = (self.revision, self.first, self.query.clone(), self.only.clone());
        if let Some((of, ranked)) = &*self.ranked.borrow()
            && *of == key
        {
            return ranked.clone();
        }
        let boards = &self.side().library.boards;
        let ranked = Rc::new(match &self.only {
            None => board_query::rank(boards, &self.query),
            Some(only) => {
                let of: Vec<BoardEntry> = boards.iter().filter(|b| only.keys.contains(&b.key)).cloned().collect();
                board_query::rank(&of, &self.query)
            }
        });
        *self.ranked.borrow_mut() = Some((key, ranked.clone()));
        ranked
    }

    /// `ordered()`: the same in the order on show.
    pub fn ordered(&self) -> Rc<Vec<Ranked>> {
        let ranked = self.ranked();
        let key = (Rc::as_ptr(&ranked), self.order);
        if let Some((of, ordered)) = &*self.ordered.borrow()
            && *of == key
        {
            return ordered.clone();
        }
        let ordered = Rc::new(mapper_view::order(&ranked, self.order, &|e| self.share_of(e)));
        *self.ordered.borrow_mut() = Some((key, ordered.clone()));
        ordered
    }

    /// `counted`: the run's counts, when they were made on this library's deck and scripts; a share would else be of other
    /// boards.
    pub fn counted(&self) -> Option<&MapperRun> {
        let side = self.side();
        side.run.as_ref().filter(|r| r.deck == side.library.deck && r.library == side.library.library && r.hands > 0)
    }

    /// `shareOf(e)`: the share of the counted hands that make at least as much; none when no run counted this library.
    pub fn share_of(&self, e: &BoardEntry) -> Option<f64> {
        let run = self.counted()?;
        let mut kept = self.shares.borrow_mut();
        let of = (self.revision, self.first);
        if kept.as_ref().is_none_or(|(was, _)| *was != of) {
            *kept = Some((of, HashMap::new()));
        }
        let (_, shares) = kept.as_mut()?;
        Some(*shares.entry(e.traits.clone()).or_insert_with(|| run.at_least(&e.traits).share()))
    }

    /// `starterRows()`: the starter table, the ones that reach the most boards first.
    pub fn starter_rows(&self) -> Vec<Row> {
        rows_of(self.side())
    }

    /// `step(step)`: the board, or the starter, so many after the one chosen; the first when none is.
    pub fn step(&mut self, step: isize) {
        let to = |at: Option<usize>, n: usize| at.map_or(0, |at| at.saturating_add_signed(step).min(n - 1));
        if self.tab == Tab::Starters {
            let rows = self.starter_rows();
            if !rows.is_empty() {
                let at = rows.iter().position(|row| Some(&row.cards) == self.starter.as_ref());
                self.starter = Some(rows[to(at, rows.len())].cards.clone());
            }
            return;
        }
        let boards = self.ordered();
        if !boards.is_empty() {
            let at = boards.iter().position(|b| Some(&b.entry.key) == self.selected.as_ref());
            self.selected = Some(boards[to(at, boards.len())].entry.key.clone());
        }
    }

    // ---- the query --------------------------------------------------------------------------------------------------

    /// The query changed by hand: nobody's preset any more.
    fn asked(&mut self, change: impl FnOnce(&mut BoardPreset)) {
        (self.query.id, self.query.name) = (String::new(), String::new());
        change(&mut self.query);
    }

    /// `query = p`: another whole.
    pub fn set_query(&mut self, query: BoardPreset) {
        self.query = query;
    }

    /// `atLeast(e)`: at least as much as this board of every trait where more is plainly better, as a share counts it.
    pub fn at_least(&mut self, e: &BoardEntry) {
        let bounds: Vec<BoardFilter> = MORE_IS_BETTER
            .iter()
            .filter_map(|h| {
                let v = e.traits.get(h).filter(|v| *v > 0.0)?;
                Some(BoardFilter { head: (*h).to_string(), min: Some(v), max: None })
            })
            .collect();
        self.asked(|q| {
            q.filters.retain(|f| !bounds.iter().any(|b| b.head == f.head));
            q.filters.extend(bounds);
        });
    }

    /// `ask(p)`: one of the questions the library answers: its weights, the filters and cards kept.
    pub fn ask(&mut self, p: &BoardPreset) {
        self.asked(|q| {
            q.weights = p.weights.clone();
            q.by = board_query::PERSON.to_string();
            q.why = String::new();
        });
    }

    /// `weigh(head, w)`: a trait's weight, none at 0.
    pub fn weigh(&mut self, head: &str, w: f64) {
        self.asked(|q| {
            let weights = &mut q.weights.0;
            if w == 0.0 {
                weights.retain(|(h, _)| h != head);
            } else if let Some(kept) = weights.iter_mut().find(|(h, _)| h == head) {
                kept.1 = w;
            } else {
                weights.push((head.to_string(), w));
            }
        });
    }

    /// `bound(head, min)`: at least so much of a trait, no bound at 0.
    pub fn bound(&mut self, head: &str, min: i32) {
        self.asked(|q| {
            q.filters.retain(|f| f.head != head);
            if min > 0 {
                q.filters.push(BoardFilter { head: head.to_string(), min: Some(f64::from(min)), max: None });
            }
        });
    }

    /// `card(card, use)`: boards that use a card, or that do not. A card on one list leaves the other.
    pub fn card(&mut self, card: i32, uses: bool) {
        self.asked(|q| {
            q.uses.retain(|c| *c != card);
            q.avoids.retain(|c| *c != card);
            if uses { &mut q.uses } else { &mut q.avoids }.push(card);
        });
    }

    /// A card on neither list.
    pub fn neither(&mut self, card: i32) {
        self.asked(|q| {
            q.uses.retain(|c| *c != card);
            q.avoids.retain(|c| *c != card);
        });
    }

    // ---- presets ----------------------------------------------------------------------------------------------------

    /// `savePreset(name)`: the query kept under a name, the one of that name replaced, and chosen. Whether it was.
    pub fn save_preset(&mut self, name: &str) -> bool {
        let name = kotlin::trim(name);
        if name.is_empty() {
            return false;
        }
        let presets = &self.files.presets;
        let old = presets.presets.iter().find(|p| kotlin::equals_ignore_case(&p.name, name));
        let id = old.map_or_else(|| format!("p{}", now()), |p| p.id.clone());
        let by = board_query::PERSON.to_string();
        let kept = BoardPreset { id, name: name.to_string(), by, why: String::new(), ..self.query.clone() };
        let next = MapperPresets { chosen: kept.id.clone(), ..presets.put(kept.clone()) };
        let saved = self.set_presets(next);
        if saved {
            self.query = kept;
        }
        saved
    }

    /// `putAiPreset(p)`: a query of Ai's kept as its own preset, and put on screen. Whether it was.
    pub(crate) fn put_ai_preset(&mut self, p: BoardPreset) -> bool {
        let id = if p.id.is_empty() { format!("ai{}", now()) } else { p.id.clone() };
        let kept = BoardPreset { id, by: board_query::AI.to_string(), ..p };
        let next = MapperPresets { chosen: kept.id.clone(), ..self.files.presets.put(kept.clone()) };
        let saved = self.set_presets(next);
        if saved {
            self.query = kept;
        }
        saved
    }

    /// `deletePreset(id)`.
    pub fn delete_preset(&mut self, id: &str) -> bool {
        let next = self.files.presets.remove(id);
        let gone = self.set_presets(next);
        if gone && self.query.id == id {
            self.query = BoardPreset::default_preset();
        }
        gone
    }

    /// `choosePreset(id)`: a preset put on screen, and remembered as the one last chosen where that can be kept.
    pub fn choose_preset(&mut self, id: &str) {
        let Some(preset) = self.files.presets.by_id(id) else { return };
        self.query = preset;
        if self.files.presets.chosen != id && self.files.unread[0].is_none() {
            let next = MapperPresets { chosen: id.to_string(), ..self.files.presets.clone() };
            self.set_presets(next);
        }
    }

    fn set_presets(&mut self, next: MapperPresets) -> bool {
        let Some(id) = self.keeping(0) else { return false };
        let kept = self.write_small(&mapper_files::presets(&id), next.encode());
        if kept {
            self.files.presets = next;
        }
        kept
    }

    // ---- what is typed ----------------------------------------------------------------------------------------------

    /// The seed typed, or 1.
    pub fn seed(&self) -> i64 {
        kotlin::to_long_or_null(kotlin::trim(&self.seed_text)).unwrap_or(1)
    }

    /// `hands(default)`: the hands typed.
    pub fn hands(&self, default: i32) -> i32 {
        let typed = self.hands_text.as_deref().and_then(|text| kotlin::to_int_or_null(kotlin::trim(text)));
        typed.map_or(default, |n| n.clamp(1, mapper::MOST_HANDS))
    }

    /// `reroll(now)`: another seed, so the next run deals other hands.
    pub fn reroll(&mut self, now: i64) {
        let folded = now ^ now.cast_unsigned().wrapping_shr(29).cast_signed();
        self.seed_text = (folded & 0x7fff_ffff).to_string();
    }

    /// The library made `side` for `deck`, in memory only: a scene's (`--mapper=demo`).
    pub fn give(&mut self, deck: &GoldfishDeck, side: Side) {
        self.let_go();
        self.deck_id = Some(deck.id.clone().unwrap_or_else(|| "demo".to_string()));
        self.files.sides[at(true)] = side;
        self.loaded = true;
        self.revision += 1;
    }
}

/// `starterRows()` of a side.
fn rows_of(side: &Side) -> Vec<Row> {
    let mut rows = side.starters.as_ref().map(|table| table.rows.clone()).unwrap_or_default();
    let key = |row: &Row| row.cards.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    rows.sort_by(|a, b| {
        let most = b.ends.len().cmp(&a.ends.len());
        most.then_with(|| b.odds.total_cmp(&a.odds)).then_with(|| kotlin::compare(&key(a), &key(b)))
    });
    rows
}

/// What is said of a small file that does not read.
fn unread(name: &str) -> String {
    format!("{name} could not be read by this version, so nothing is written over it.")
}

/// What the Mapper's threads found taken in, when a page has asked for it. Whether anything drawn changed.
pub(crate) fn follow(app: &mut App) -> bool {
    let ran = app.held::<Mappers>().is_some() && app.with(|m: &mut Mappers, app| m.take(app));
    let solved = puzzles::follow(app);
    let trained = training::follow(app);
    series::follow(app) || solved || ran || trained
}

/// A deck deleted: everything kept of its boards goes.
pub(crate) fn forget(app: &mut App, id: &str) {
    training::forget(app, id);
    app.with(|m: &mut Mappers, _| m.forget_deck(id));
}

impl Mappers {
    fn take_files(&mut self) -> bool {
        let mut changed = false;
        while let Some(came) = self.reading.as_ref().and_then(Work::next) {
            changed = true;
            match came {
                Came::Found((id, files)) => self.took_files(&id, files),
                Came::Died(why) => self.said = Some(format!("The deck's boards could not be read: {why}")),
                Came::Over => self.reading = None,
            }
        }
        changed
    }
}
