//! Training on this computer (`mapper/MapperTraining.kt`, M.md §4.4): the person's switch, their Python and what this machine
//! trains on, the open deck's rounds (`effects/mapper/<deck>/train/`, which never leaves the device), their curves as they
//! come, and the network in use, which the Mapper's own runs order their maps by ([`prior`]).
//!
//! **The switch is the person's**: nothing here begins while it is off, whoever asks. Only the gate puts a network in use. The
//! Python and the network's engine are the app's to hand in ([`train_over`]); without them, on a phone, nothing trains and
//! every map keeps the hand-written order.

use neue_core::duel::mapper::map_work::Crew;
use neue_core::duel::mapper::train::net_prior::Copies;
use std::cell::Cell;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::duel::effects::fx_library::FOLDER;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::mapper::map_search::{self, MovePrior};
use neue_core::duel::mapper::mapper_files;
use neue_core::duel::mapper::train::gate_set::{self, GateSet, Stop};
use neue_core::duel::mapper::train::hardware_plan::{HardwarePlan, HardwareProbe};
use neue_core::duel::mapper::train::net_prior::{self, NetPrior, PriorNet, SLOTS};
use neue_core::duel::mapper::train::train_ladder::{self, TrainLadder};
use neue_core::duel::mapper::train::train_loop::{
    self, GATE, GATING, HEADS, LADDER, NetLoader, PERSON, Progress, STATE, TrainLoop, TrainSizes, TrainState,
    TrainStore, VOCAB,
};
use neue_core::duel::mapper::train::train_words;
use neue_core::duel::mapper::train::trainer::{Found, Trainer};
use neue_core::duel::mapper::train::trainer_link::{TrainConfig, TrainCurves, TrainEvent};
use neue_core::duel::mapper::training_export::{self, MapperVocab, board_heads};
use neue_core::kotlin;
use neue_core::stored::generated::MapperTrainPrefs;
use neue_profile::DataRoot;

use super::Mappers;
use crate::effects::{Effects, goldfish_deck};
use crate::library::now;
use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// Why nothing trains where the app has handed in no trainer (`MapperTrainer.android.kt`'s `why`, without its engine's name).
pub const WHY: &str = "Training is the desk's alone. A phone or tablet maps in the hand-written order: the engine that runs a \
                       network is not in its app, so it waits.";
/// Where the trainer's own files are laid out, beside the decks' folders (`TRAINER`).
const TRAINER: &str = "effects/mapper/trainer";
/// At most this often how far a mapping is is told (`POST_MS`).
const POST: Duration = Duration::from_millis(150);

/// Where a deck's training is kept, from the app's folder.
fn folder(deck: &str) -> String {
    format!("{FOLDER}/{}/{}", mapper_files::deck(deck), mapper_files::TRAIN)
}

/// A deck's `train/` folder (`FileTrainStore`). What cannot be read or written ends the round, and is said: nothing is taken
/// for a file that is not there, and so nothing is written over it.
struct Files {
    root: DataRoot,
    dir: String,
    /// The deck is deleted: nothing more is written.
    gone: Arc<AtomicBool>,
}

impl Files {
    fn of(&self, rel: &str) -> String {
        format!("{}/{rel}", self.dir)
    }

    /// A file's words, none where there is no file; why it could not be read.
    fn looked_at(&self, rel: &str) -> Result<Option<String>, String> {
        let file = self.of(rel);
        if self.root.is_none(&file) {
            return Ok(None);
        }
        let bytes = self.root.read(&file).map_err(|why| format!("{rel} could not be read: {why}"))?;
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// A file written; why it could not be.
    fn keeps(&self, rel: &str, text: &str) -> Result<(), String> {
        if self.gone.load(Ordering::SeqCst) {
            return Ok(());
        }
        let file = self.of(rel);
        let folder = file.rsplit_once('/').map_or(&*self.dir, |(folder, _)| folder);
        let written = self.root.create_dir(folder).and_then(|()| self.root.write(&file, text.as_bytes()));
        written.map_err(|why| format!("{rel} could not be written: {why}"))
    }

    /// What the trainer wrote as it stopped, after the deck was deleted.
    fn gone_with_the_deck(&self) {
        if !self.gone.load(Ordering::SeqCst) {
            return;
        }
        for file in self.root.files_and_halves(&self.dir).unwrap_or_default() {
            let _ = self.root.remove_file(&file);
        }
    }
}

/// On a round's own thread, where what cannot be read or written ends the round and is said.
impl TrainStore for Files {
    fn read(&self, rel: &str) -> Option<String> {
        self.looked_at(rel).unwrap_or_else(|why| panic!("{why}"))
    }

    fn write(&self, rel: &str, text: &str) {
        self.keeps(rel, text).unwrap_or_else(|why| panic!("{why}"));
    }

    fn delete(&self, rel: &str) {
        let file = self.of(rel);
        // What stays is a round's records or a checkpoint nobody goes on from: the next round is the same without them gone.
        if self.root.file_path(&file).is_ok_and(|path| path.is_file()) {
            let _ = self.root.remove_file(&file);
            return;
        }
        for file in self.root.files(&file).unwrap_or_default() {
            let _ = self.root.remove_file(&file);
        }
    }

    fn list(&self, rel: &str) -> Vec<String> {
        let mut names = self.root.list(&self.of(rel)).unwrap_or_default();
        names.retain(|name| !name.starts_with('.'));
        names.sort();
        names
    }

    fn path(&self, rel: &str) -> String {
        self.root.file_path(&self.of(rel)).map(|path| path.display().to_string()).unwrap_or_default()
    }
}

/// The network's engine, as the loop asks for one.
struct Loads(Arc<dyn Trainer>);

impl NetLoader for Loads {
    fn load(&self, path: &str, version: i32) -> Result<Rc<dyn PriorNet>, Option<String>> {
        self.0.load(Path::new(path), version).map_err(Some)
    }

    fn copies(&self, path: &str, version: i32) -> Option<Copies> {
        let (trainer, path) = (self.0.clone(), PathBuf::from(path));
        let again = move || trainer.load(&path, version).unwrap_or_else(|why| panic!("{why}"));
        Some(Arc::new(again))
    }
}

/// What a deck's training is, as it is kept.
struct Kept {
    deck: String,
    state: TrainState,
    ladder: TrainLadder,
    gate_set: Option<GateSet>,
    /// The first of its files that is there and does not read.
    unread: Option<String>,
}

fn read(root: &DataRoot, deck: String) -> Kept {
    let files = Files { root: root.clone(), dir: folder(&deck), gone: Arc::default() };
    let (state, ladder, set) = (files.read(STATE), files.read(LADDER), files.read(GATE));
    let read = |text: &Option<String>| text.as_deref().and_then(train_loop::decode_state);
    let (kept_state, kept_ladder) = (read(&state), ladder.as_deref().and_then(train_ladder::decode));
    let lost = |name: &str, lost: bool| lost.then(|| name.to_string());
    let unread = lost(STATE, state.is_some() && kept_state.is_none())
        .or_else(|| lost(LADDER, ladder.is_some() && kept_ladder.is_none()));
    Kept {
        state: kept_state.unwrap_or_else(|| TrainState::new(&deck)),
        ladder: kept_ladder.unwrap_or_else(|| TrainLadder::new(&deck)),
        gate_set: set.as_deref().and_then(gate_set::decode),
        unread,
        deck,
    }
}

/// Any deck's training as it is kept, the open one or not: where its rounds stand, its networks and its held-out hands.
pub(crate) fn kept(root: &DataRoot, deck: &str) -> (TrainState, TrainLadder, Option<GateSet>) {
    let kept = read(root, deck.to_string());
    (kept.state, kept.ladder, kept.gate_set)
}

/// What the search for a Python finds as it goes.
enum Looked {
    Asking(String),
    Found(Option<Found>),
    Missing(Result<Vec<&'static str>, String>),
    Probed(Box<Result<HardwareProbe, String>>),
}

/// What a round tells.
enum Told {
    Far(Box<Progress>),
    /// What it said as it ended, and the deck's files as it left them.
    Ended(String, Box<Kept>),
}

/// A round, or a gate, under way.
struct Round {
    work: Work<Told>,
    pausing: Arc<AtomicBool>,
    /// Lines for its log said while it holds the file: written once it has stopped.
    notes: Arc<Mutex<Vec<(String, String)>>>,
    gone: Arc<AtomicBool>,
}

/// The Training tab's state (`MapperTraining`). A round goes on whatever page is on show.
pub struct Training {
    trainer: Option<Arc<dyn Trainer>>,
    /// The Python the trainer runs with, once found.
    pub python: Option<Found>,
    /// What it lacks; none until it was asked.
    pub missing: Option<Vec<&'static str>>,
    /// What is being looked for.
    pub checking: Option<String>,
    /// What the last look said, when it went wrong.
    pub check_said: Option<String>,
    looking: Option<Work<Looked>>,
    /// A Python was looked for since the switch was last turned.
    looked: bool,
    /// The Python's path as it is being typed.
    pub(crate) typing: Option<String>,
    deck_id: Option<String>,
    /// Where the deck's rounds stand.
    pub state: TrainState,
    /// Every network made for it.
    pub ladder: TrainLadder,
    /// Its held-out hands.
    pub gate_set: Option<GateSet>,
    unread: Option<String>,
    reading: Option<Work<Kept>>,
    round: Option<Round>,
    /// What the round is doing.
    pub progress: Option<Progress>,
    /// Its curves.
    pub curves: TrainCurves,
    /// What the last round or gate said.
    pub said: Option<String>,
    /// The network whose verdict is open.
    pub chosen: Option<i32>,
    /// A picture's round stands: nothing is read over it.
    pictured: Option<bool>,
}

impl Held for Training {
    fn make(_: &App) -> Self {
        Training {
            trainer: None,
            python: None,
            missing: None,
            checking: None,
            check_said: None,
            looking: None,
            looked: false,
            typing: None,
            deck_id: None,
            state: TrainState::new(""),
            ladder: TrainLadder::new(""),
            gate_set: None,
            unread: None,
            reading: None,
            round: None,
            progress: None,
            curves: TrainCurves::default(),
            said: None,
            chosen: None,
            pictured: None,
        }
    }
}

/// From now on this device trains with `trainer`, and the Mapper orders its maps by the network a deck has in use.
pub fn train_over(app: &mut App, trainer: Arc<dyn Trainer>) {
    app.with(|t: &mut Training, _| t.trainer = Some(trainer.clone()));
    let Some(root) = app.folder.clone() else { return };
    let priors: super::runs::Priors = Arc::new(move |deck, kit| prior(&*trainer, &root, deck, kit));
    app.with(|m: &mut Mappers, _| m.priors = Some(priors));
}

/// The app is closing: whatever of the trainer's runs is asked to stop, and this waits a few seconds at most until none does.
pub fn close(app: &App) {
    if let Some(trainer) = app.held::<Training>().and_then(|t| t.trainer.as_ref()) {
        trainer.close();
    }
}

/// Whether this device trains.
pub(crate) fn possible(app: &App) -> bool {
    app.held::<Training>().is_some_and(|t| t.trainer.is_some() || t.pictured.is_some())
}

/// What its threads found taken in. Whether anything drawn changed.
pub(crate) fn follow(app: &mut App) -> bool {
    app.held::<Training>().is_some() && app.with(|t: &mut Training, app| t.take(app))
}

/// A deck deleted: its round stops, and writes nothing more.
pub(super) fn forget(app: &mut App, deck: &str) {
    if app.held::<Training>().is_none() {
        return;
    }
    app.with(|t: &mut Training, _| {
        if t.deck_id.as_deref() == Some(deck) {
            if let Some(round) = t.round.take() {
                round.gone.store(true, Ordering::SeqCst);
            }
            (t.deck_id, t.progress) = (None, None);
            (t.state, t.ladder, t.gate_set) = (TrainState::new(""), TrainLadder::new(""), None);
        }
    });
}

fn cores() -> i32 {
    thread::available_parallelism().ok().and_then(|n| i32::try_from(n.get()).ok()).unwrap_or(1)
}

/// The order a deck's maps are made in: the network it has in use, when this computer can run it on the deck as it is, else the
/// hand-written one; and which, in words. It is asked on the run's own thread, and only ever orders: a whole map's boards are
/// the same either way.
fn prior(
    trainer: &dyn Trainer,
    root: &DataRoot,
    deck: &GoldfishDeck,
    kit: &GoldfishKit,
) -> (Rc<dyn MovePrior>, Option<String>) {
    let bare = |why: Option<String>| (map_search::none(), why);
    let Some(id) = &deck.id else { return bare(None) };
    let files = Files { root: root.clone(), dir: folder(id), gone: Arc::default() };
    let Some(ladder) = files.read(LADDER).as_deref().and_then(train_ladder::decode) else { return bare(None) };
    let Some(v) = ladder.by_version(ladder.in_use).filter(|_| ladder.in_use > 0) else { return bare(None) };
    let previous = files.read(VOCAB).as_deref().and_then(training_export::read_vocab).unwrap_or_default();
    let cards: Vec<i32> = deck.main.iter().chain(&deck.extra).map(|c| kit.canonical(*c)).collect();
    let vocab = Rc::new(MapperVocab::new(&cards, &previous));
    let heads = files.read(HEADS).as_deref().and_then(training_export::read_heads).unwrap_or_default();
    let heads = training_export::grown_heads(&board_heads(), &heads);
    let net = match trainer.load(Path::new(&files.path(&v.file)), v.version) {
        Ok(net) => net,
        Err(why) => return bare(Some(why)),
    };
    let hand_written = |why: String| bare(Some(format!("Mapped in the hand-written order: {why}")));
    if let Some(why) = net_prior::refusal(&*net, &vocab.hash(), &heads) {
        return hand_written(why);
    }
    match NetPrior::new(net, vocab, SLOTS) {
        Ok(prior) => (Rc::new(prior), Some(format!("Ordered by network {}.", v.version))),
        Err(why) => hand_written(why),
    }
}

impl Training {
    /// Whether a round, or a gate, is under way.
    pub fn running(&self) -> bool {
        self.round.is_some() || self.pictured == Some(true)
    }

    /// The deck whose rounds are read.
    pub fn deck_id(&self) -> Option<&str> {
        self.deck_id.as_deref()
    }

    /// Its files are being read.
    pub fn reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The first of the deck's files that is there and does not read.
    pub fn unread(&self) -> Option<&str> {
        self.unread.as_deref()
    }

    fn prefs(app: &App) -> &MapperTrainPrefs {
        &app.settings().mapper_train
    }

    /// The plan in force: the person's own, else the probe's.
    pub fn plan(app: &App) -> HardwarePlan {
        train_words::plan_in_force(Self::prefs(app), cores())
    }

    /// `open(id)`: the builder's deck's training read, when it is another or `again`; never over a round of another.
    pub(crate) fn open(&mut self, app: &App, again: bool) -> bool {
        let Some(id) = &app.builder.deck_id else { return false };
        let same = self.deck_id.as_ref() == Some(id);
        if self.pictured.is_some() || (same && !again) || (self.running() && !same) {
            return false;
        }
        if !same {
            (self.said, self.chosen, self.progress, self.curves) = (None, None, None, TrainCurves::default());
            (self.state, self.ladder) = (TrainState::new(id), TrainLadder::new(id));
            self.gate_set = None;
        }
        self.deck_id = Some(id.clone());
        let Some(root) = app.folder.clone() else { return !same };
        let id = id.clone();
        match Work::begin("a deck's training", app.waker.clone(), move |_, tell| tell.say(read(&root, id))) {
            Ok(work) => self.reading = Some(work),
            Err(why) => self.said = Some(why),
        }
        !same
    }

    /// `switch(on)`: the person's, by the tab's switch alone. On, a Python is looked for and the machine probed. Off, a round under way stops
    /// as its own Stop stops it, to be gone on with (LATER 58).
    pub(crate) fn switch(&mut self, app: &mut App, on: bool) {
        app.update_settings(|s| s.mapper_train.on = on);
        self.looked = false;
        if on {
            self.check(app, true);
        } else {
            self.pause(PERSON);
        }
    }

    /// `setPython(path)`: the Python to train with, as it was typed.
    pub(crate) fn set_python(&mut self, app: &mut App, path: &str) {
        app.update_settings(|s| s.mapper_train.python = kotlin::trim(path).to_string());
        (self.python, self.missing, self.typing) = (None, None, None);
    }

    /// The tab is opened: a Python not found the last time may be there now.
    pub(crate) fn opened(&mut self) {
        self.looked = false;
    }

    /// The tab is on show and the switch is on: a Python is looked for, once, when none was.
    pub(crate) fn look_once(&mut self, app: &App) -> bool {
        let prefs = Self::prefs(app);
        if !prefs.on || self.looked || self.python.is_some() || self.pictured.is_some() {
            return false;
        }
        self.check(app, prefs.probe.is_none())
    }

    /// `check(probe)`: a Python looked for and asked what it has; with everything there and `probe`, the machine measured.
    pub(crate) fn check(&mut self, app: &App, probe: bool) -> bool {
        let (Some(trainer), None) = (self.trainer.clone(), &self.looking) else { return false };
        let own = &Self::prefs(app).python;
        let path = if kotlin::is_blank(own) { &app.settings().world.python_path } else { own }.clone();
        let home = app.folder.clone();
        (self.checking, self.check_said, self.looked) = (Some("Looking for Python".to_string()), None, true);
        let begun = Work::begin("a look for Python", app.waker.clone(), move |_, tell| {
            let found = trainer.python(&path);
            tell.say(Looked::Found(found.clone()));
            let Some(found) = found else { return };
            tell.say(Looked::Asking(format!("Asking {} for torch", found.version)));
            let missing = trainer.missing(&found);
            let whole = missing.as_ref().is_ok_and(Vec::is_empty);
            tell.say(Looked::Missing(missing));
            if probe && whole {
                tell.say(Looked::Asking("Probing this machine".to_string()));
                let probed = home_of(home.as_ref()).and_then(|home| trainer.probe(&found, Path::new(&home)));
                tell.say(Looked::Probed(Box::new(probed)));
            }
        });
        match begun {
            Ok(work) => self.looking = Some(work),
            Err(why) => (self.checking, self.check_said) = (None, Some(why)),
        }
        true
    }

    /// `refusal()`: why a round cannot start now.
    pub fn refusal(&self, app: &App) -> Option<String> {
        if !possible(app) && self.trainer.is_none() {
            Some(WHY.to_string())
        } else if !Self::prefs(app).on {
            let off = "The trainer is off. Only the person switches it on, in Gameplay Mapper's Training tab: it runs their \
                       own Python.";
            Some(off.to_string())
        } else if self.running() {
            Some("A round is running already.".to_string())
        } else if app.builder.deck_id.is_none() {
            Some("Save the deck first: its training is kept with it.".to_string())
        } else if self.python.is_none() {
            let not_yet = "Python has not been found yet: the Training tab looks for it.";
            Some(self.check_said.clone().unwrap_or_else(|| not_yet.to_string()))
        } else {
            match &self.missing {
                None => Some("Python has not been asked for torch yet.".to_string()),
                Some(missing) if !missing.is_empty() => Some(train_words::missing(missing)),
                Some(_) => None,
            }
        }
    }

    /// `start(by)`: a round begun on the builder's deck, or the paused one gone on with; why not, where it is not.
    pub fn start(&mut self, app: &mut App, by: &str) -> Result<(), String> {
        self.refusal(app).map_or(Ok(()), Err)?;
        self.launch(app, by, "Started a round", false)
    }

    /// `gate(by)`: the network that waits at the gate judged; why not, where it is not.
    pub fn gate(&mut self, app: &mut App, by: &str) -> Result<(), String> {
        let why = if self.trainer.is_none() {
            Some(WHY)
        } else if self.running() {
            Some("A round is running: it ends at the gate by itself.")
        } else if app.builder.deck_id.is_none() {
            Some("Save the deck first.")
        } else if self.state.phase != GATING {
            Some("No network waits for the gate: a round ends there by itself.")
        } else {
            None
        };
        why.map_or(Ok(()), |why| Err(why.to_string()))?;
        let what = format!("Asked the gate to judge network {}", self.state.candidate);
        self.launch(app, by, &what, true)
    }

    /// `pause(by)`: the round stopped between two steps, to be gone on with.
    pub fn pause(&mut self, by: &str) {
        let Some(round) = &self.round else { return };
        if !round.pausing.swap(true, Ordering::SeqCst) {
            let mut notes = round.notes.lock().unwrap_or_else(PoisonError::into_inner);
            notes.push((by.to_string(), "Paused the round".to_string()));
        }
    }

    /// `tune(config, by, why)`: the next round's settings, inside their bounds, as `by` gave them; the batch and the minutes stay
    /// the plan's. None while a round runs, whose own the file is until it stops, or where it does not read.
    ///
    /// # Errors
    ///
    /// Its file could not be read or written, in words.
    pub(crate) fn tune(
        &mut self,
        app: &App,
        config: &TrainConfig,
        by: &str,
        why: &str,
    ) -> Result<Option<TrainConfig>, String> {
        let Some((id, root)) = app.builder.deck_id.as_ref().zip(app.folder.as_ref()) else { return Ok(None) };
        if self.running() {
            return Ok(None);
        }
        let files = Files { root: root.clone(), dir: folder(id), gone: Arc::default() };
        let base = match files.looked_at(STATE)?.map(|text| train_loop::decode_state(&text)) {
            None => TrainState::new(id),
            Some(Some(state)) => state,
            Some(None) => return Ok(None),
        };
        let config = config.bounded();
        let why = if kotlin::is_blank(why) { String::new() } else { format!(" ({why})") };
        let next = TrainState { config: config.clone(), ..base }.noted(
            by,
            &format!("Set the training{why}: {}", config.json()),
            now(),
        );
        let text = next.encode().map_err(|why| format!("{why}"))?;
        files.keeps(STATE, &text)?;
        if self.deck_id.as_ref() == Some(id) {
            self.state = next;
        }
        Ok(Some(config))
    }

    /// The round was asked to pause and has not yet.
    pub fn pausing(&self) -> bool {
        self.round.as_ref().is_some_and(|round| round.pausing.load(Ordering::SeqCst))
    }

    fn launch(&mut self, app: &mut App, by: &str, what: &str, gate_only: bool) -> Result<(), String> {
        let id = app.builder.deck_id.clone().ok_or("Save the deck first.")?;
        let python = self.python.clone().ok_or("Python has not been found yet.")?;
        let (Some(trainer), Some(root)) = (self.trainer.clone(), app.folder.clone()) else { return Err(WHY.into()) };
        let library = app.held::<Effects>().filter(|e| e.loaded).map(|e| e.recipe(app));
        let recipe = library.ok_or("The library of written effects is still being read.")?;
        let (deck, plan) = (goldfish_deck(app), Self::plan(app));
        self.open(app, false);
        let (pausing, gone) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let notes = Arc::new(Mutex::new(vec![(by.to_string(), what.to_string())]));
        let files = Files { root: root.clone(), dir: folder(&id), gone: gone.clone() };
        let (asked_to, said) = (pausing.clone(), notes.clone());
        let work = Work::begin("a round of training", app.waker.clone(), move |asked, tell| {
            write_notes(&files, &said);
            let asked = asked.clone();
            let stop: Stop = Rc::new(move || asked.stopped() || asked_to.load(Ordering::SeqCst));
            let last = Cell::new(None::<Instant>);
            let told = |p: Progress| {
                let mapping = p.event.is_none() && p.done > 0 && p.done < p.total;
                if mapping && last.get().is_some_and(|at| at.elapsed() < POST) {
                    return;
                }
                last.set(Some(Instant::now()));
                tell.say(Told::Far(Box::new(p)));
            };
            let (kits, workers) = (recipe.clone(), usize::try_from(plan.workers).unwrap_or(1));
            let crew = Crew::new(workers, Arc::new(move || kits.kit()));
            let made = home_of(Some(&root)).and_then(|home| trainer.helper(&python, Path::new(&home)));
            let words = match made {
                Err(why) => format!("The round failed: {why}"),
                Ok(helper) => {
                    let round = TrainLoop {
                        deck: &deck,
                        kit: &recipe.kit(),
                        store: &files,
                        helper: &*helper,
                        loader: &Loads(trainer.clone()),
                        plan: &plan,
                        sizes: TrainSizes::default(),
                        confirmed: &[],
                        now: &now,
                        told: &told,
                        crew,
                    };
                    if gate_only { round.gate(&stop) } else { round.round(&stop) }.words
                }
            };
            write_notes(&files, &said);
            files.gone_with_the_deck();
            tell.say(Told::Ended(words, Box::new(read(&root, id))));
        })?;
        (self.said, self.progress, self.curves) = (None, None, TrainCurves::default());
        self.round = Some(Round { work, pausing, notes, gone });
        Ok(())
    }

    fn take(&mut self, app: &mut App) -> bool {
        let (mut changed, mut again) = (false, false);
        while let Some(came) = self.reading.as_ref().and_then(Work::next) {
            changed = true;
            match came {
                Came::Found(kept) => self.stands(kept),
                Came::Died(why) => self.said = Some(format!("The deck's training could not be read: {why}")),
                Came::Over => self.reading = None,
            }
        }
        while let Some(came) = self.looking.as_ref().and_then(Work::next) {
            changed = true;
            self.looked_at(app, came);
        }
        while let Some(came) = self.round.as_ref().and_then(|round| round.work.next()) {
            changed = true;
            match came {
                Came::Found(Told::Far(p)) => {
                    if let Some(e) = p.event.clone().filter(|e| !matches!(e, TrainEvent::Other(_))) {
                        self.curves.add(e);
                    }
                    self.progress = Some(*p);
                }
                Came::Found(Told::Ended(words, kept)) => {
                    self.said = Some(words);
                    self.stands(*kept);
                }
                Came::Died(why) => {
                    self.said = Some(format!("The round failed: {why}"));
                    again = true;
                }
                Came::Over => {
                    self.round = None;
                    again |= app.builder.deck_id != self.deck_id;
                }
            }
        }
        if again {
            self.open(app, true);
        }
        changed
    }

    /// The open deck's files as they were read.
    fn stands(&mut self, kept: Kept) {
        if self.deck_id.as_ref() == Some(&kept.deck) {
            (self.state, self.ladder) = (kept.state, kept.ladder);
            (self.gate_set, self.unread) = (kept.gate_set, kept.unread);
        }
    }

    fn looked_at(&mut self, app: &mut App, came: Came<Looked>) {
        match came {
            Came::Found(Looked::Asking(words)) => self.checking = Some(words),
            Came::Found(Looked::Found(found)) => {
                if found.is_none() {
                    let path = &Self::prefs(app).python;
                    let path = if kotlin::is_blank(path) { &app.settings().world.python_path } else { path };
                    let at = if kotlin::is_blank(path) { " on the PATH".to_string() } else { format!(" at {path}") };
                    self.missing = None;
                    self.check_said = Some(format!(
                        "No Python 3 found{at}. Install Python 3.10 or newer, then {}.",
                        train_words::INSTALL
                    ));
                }
                self.python = found;
            }
            Came::Found(Looked::Missing(Ok(missing))) => self.missing = Some(missing),
            Came::Found(Looked::Missing(Err(why))) => (self.missing, self.check_said) = (None, Some(why)),
            Came::Found(Looked::Probed(probed)) => match *probed {
                Ok(probe) => app.update_settings(|s| s.mapper_train.probe = Some(probe)),
                Err(why) => self.check_said = Some(format!("The probe failed: {why}")),
            },
            Came::Died(why) => self.check_said = Some(why),
            Came::Over => (self.looking, self.checking) = (None, None),
        }
    }

    /// `demo(…)`: a run made up for a picture, `running` or not. Nothing is read, written or run.
    pub fn demo(&mut self, app: &App, python: Found, running: bool) {
        (self.deck_id, self.pictured) = (app.builder.deck_id.clone(), Some(running));
        (self.python, self.missing) = (Some(python), Some(Vec::new()));
    }
}

/// Where the trainer's files are laid out: the folder made, and its path.
fn home_of(root: Option<&DataRoot>) -> Result<String, String> {
    let root = root.ok_or("There is no folder to lay the trainer out in.")?;
    let made = root.of_this_computer().and_then(|own| own.create_dir(TRAINER).and_then(|()| own.file_path(TRAINER)));
    made.map(|path| path.display().to_string()).map_err(|why| why.to_string())
}

/// The lines waiting for the run's log put in it, where there is one that reads.
fn write_notes(files: &Files, notes: &Mutex<Vec<(String, String)>>) {
    let notes = std::mem::take(&mut *notes.lock().unwrap_or_else(PoisonError::into_inner));
    let Some(mut state) = files.read(STATE).as_deref().and_then(train_loop::decode_state) else { return };
    for (by, what) in notes {
        state = state.noted(&by, &what, now());
    }
    if let Ok(text) = state.encode() {
        files.write(STATE, &text);
    }
}
