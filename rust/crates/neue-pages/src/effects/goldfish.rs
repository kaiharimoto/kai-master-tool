//! The goldfish on the open deck (`effects/GoldfishRuns.kt`, `Effects.goldfish`): what it is set to, the run under way, the
//! result on show and which of its hands are listed, and the deck's own file of end boards and kept results
//! (`effects/goldfish/<deck>.json`).
//!
//! A run is on threads of its own, tells how far it is a few times a second, and stops when it is asked. Nothing here writes by
//! itself: the person keeps a board from the editor and a result with Keep. A file that is there and does not read is never
//! written over.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Instant;

use neue_core::duel::effects::fx_library::FOLDER;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::end_board::EndBoard;
use neue_core::duel::effects::goldfish::goldfish::{self as core, GoldfishSetup, MOST_HANDS, Pool, Progress};
use neue_core::duel::effects::goldfish::goldfish_browse::{self as browse, HandPick};
use neue_core::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc, GoldfishResult, NotComputable};
use neue_core::duel::effects::goldfish::target_draft::{BoardPlace, TargetDraft};
use neue_core::duel::effects::goldfish::{goldfish_replay, words};
use neue_core::duel::log::DuelCodec;
use neue_core::json::Element;
use neue_core::kotlin;

use super::{Effects, Recipe};
use crate::free_id;
use crate::library::now;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::solve::read_back;
use crate::pages::duel::store::{Kept, Store, TRIES};
use crate::shell::{App, Held, PageId};
use crate::work::{Came, Work};

/// `EndBoard.AI`: a board Ai made.
const AI: &str = "ai";
/// How many hands are listed at a time (`GoldfishRuns.PAGE`).
pub const PAGE: usize = 24;
/// At most this often how far a run is is told, in milliseconds (`POST_MS`).
const POST_MS: u128 = 120;

/// An end board in the editor (`GoldfishRuns.Editing`).
#[derive(Debug, Clone, PartialEq)]
pub struct Editing {
    /// The kept one it edits.
    pub id: Option<String>,
    /// As it is so far.
    pub draft: TargetDraft,
    /// Whose it was.
    pub by: String,
    /// The place whose cards are being picked.
    pub picking: Option<BoardPlace>,
}

/// A result on show (`GoldfishRuns.Shown`).
#[derive(Debug, Clone)]
pub struct Shown {
    /// The result.
    pub result: GoldfishResult,
    /// What makes its hands again, or why they cannot be.
    pub setup: Result<GoldfishSetup, String>,
    /// It is in the deck's file.
    pub kept: bool,
    /// The deck it is for.
    pub deck_id: Option<String>,
}

/// What a run's thread tells.
enum Doing {
    Far(Progress),
    Made(Box<GoldfishResult>),
    Failed(String),
}

/// A change to a deck's file.
pub(crate) type Change = Box<dyn FnOnce(&GoldfishDoc) -> GoldfishDoc + Send>;

/// `Effects.GOLDFISH_HELD`: said when a deck's goldfish file is there and could not be read, so a change to it was not made.
pub(crate) const HELD: &str = "This deck's goldfish targets and results are there but could not be read just now, so nothing was \
                    written and they are as they were. Try again in a moment.";

/// What was done to a deck's file, which the page shows once it is kept and not before.
#[derive(Debug, Clone, PartialEq)]
enum Does {
    /// The board made or edited, by its id.
    Put(String),
    /// A board deleted.
    Drop(String),
    /// The result on show.
    Keep(Box<GoldfishResult>),
    /// Ai's own, which moves nothing the person has on show.
    Beside,
}

/// A deck's file as it is after what was asked of it, and why it could not be written.
struct Filed {
    deck: String,
    doc: Kept<GoldfishDoc>,
    problem: Option<String>,
    /// The change was not made: the file is there, and does not read.
    held: bool,
    /// What was done, once it is.
    did: Option<Does>,
    ticket: Option<u64>,
}

/// Something asked of a deck's file: a change and what it does, or only to be read.
struct Job {
    deck: String,
    change: Option<(Change, Does)>,
    /// The deck is deleted: its file goes.
    gone: bool,
    /// Who asked, when somebody waits for it.
    ticket: Option<u64>,
    /// Whoever waits away from the window to hear what came of it.
    hears: Option<Hears>,
}

/// Somebody told what came of a change, and why the change itself was refused, where it was.
struct Hears {
    refused: Arc<Mutex<Option<String>>>,
    to: Sender<Result<(), String>>,
}

/// What somebody who waits is told: the deck's file as it is now, none when it is there and does not read; or why it could not be
/// kept.
type Told = Result<Option<GoldfishDoc>, String>;

/// The goldfish as the Effects app has it. A run goes on while the page is another.
pub struct GoldfishRuns {
    store: Store,
    /// The deck whose file `doc` is.
    deck: Option<String>,
    doc: Option<Kept<GoldfishDoc>>,
    jobs: VecDeque<Job>,
    filing: Option<Work<Filed>>,
    /// What those who wait are to be told, and the last number given.
    told: Vec<(u64, Told)>,
    tickets: u64,
    /// The result on show is on its way to the file.
    keeping: bool,
    /// How many boards are; the one in the editor stays there until it is kept.
    saving: usize,
    /// The board chosen to run, by its id.
    pub target_id: Option<String>,
    /// The board asked to be deleted, until it is said whether.
    pub(crate) deleting: Option<String>,
    /// Going first.
    pub first: bool,
    /// How many hands, as chosen; none for the device's own.
    pub hands: Option<i32>,
    /// The seed, as typed.
    pub seed_text: String,
    /// The board being made or edited.
    pub editing: Option<Editing>,
    running: Option<GoldfishSetup>,
    progress: Option<Progress>,
    /// The result on show.
    pub shown: Option<Shown>,
    /// Every line of it, not the first few.
    pub(crate) all_lines: bool,
    /// Why the last run could not start.
    pub refusal: Option<NotComputable>,
    /// What there is to say of the last run or the file.
    pub said: Option<String>,
    /// Which hands of the result are listed.
    pub picked: Option<HandPick>,
    /// How many of them.
    pub listed: usize,
    /// Moves on with every result put on show.
    pub reveal: u32,
    doing: Option<Work<Doing>>,
    opening: Option<(i32, String, Work<Opened>)>,
}

/// A hand made again: its duel as it is kept, and where its line stopped.
type Opened = Result<(String, Option<String>), String>;

impl Held for GoldfishRuns {
    fn make(app: &App) -> Self {
        GoldfishRuns {
            store: Store::under(app.folder.clone(), FOLDER),
            deck: None,
            doc: None,
            jobs: VecDeque::new(),
            filing: None,
            told: Vec::new(),
            tickets: 0,
            keeping: false,
            saving: 0,
            target_id: None,
            deleting: None,
            first: true,
            hands: None,
            seed_text: "1".to_string(),
            editing: None,
            running: None,
            progress: None,
            shown: None,
            all_lines: false,
            refusal: None,
            said: None,
            picked: None,
            listed: PAGE,
            reveal: 0,
            doing: None,
            opening: None,
        }
    }
}

/// One thing asked of a deck's file done, on the thread that files, and told to whoever waits for it.
fn file(store: &Store, mut job: Job) -> Filed {
    let hears = job.hears.take();
    let done = filed(store, job);
    if let Some(Hears { refused, to }) = hears {
        let refused = refused.lock().unwrap_or_else(PoisonError::into_inner).take();
        let why = refused.or_else(|| done.held.then(|| HELD.to_string())).or_else(|| done.problem.clone());
        let _ = to.send(why.map_or(Ok(()), Err));
    }
    done
}

fn filed(store: &Store, job: Job) -> Filed {
    let (path, ticket) = (goldfish_result::path(&job.deck), job.ticket);
    if job.gone {
        return Filed {
            deck: job.deck,
            doc: Kept::None,
            problem: store.remove(&path).err(),
            held: false,
            did: None,
            ticket,
        };
    }
    let deck = job.deck;
    let as_it_is =
        |doc: Kept<GoldfishDoc>| Filed { deck: deck.clone(), doc, problem: None, held: false, did: None, ticket };
    let Some((change, does)) = job.change else { return as_it_is(store.read(&path, GoldfishDoc::read)) };
    let Ok(held) = store.to_change(&path, TRIES, GoldfishDoc::read) else {
        return Filed { held: true, ..as_it_is(Kept::Unread) };
    };
    let none = held.is_none();
    let was = held.unwrap_or_default();
    let was = if was.deck.is_empty() { GoldfishDoc { deck: deck.clone(), ..was } } else { was };
    let next = change(&was);
    if next == was {
        return Filed { did: Some(does), ..as_it_is(if none { Kept::None } else { Kept::Read(was) }) };
    }
    let written = next.encode().map_err(String::from).and_then(|text| store.write(&path, &text));
    match written {
        Ok(()) => Filed { did: Some(does), ..as_it_is(Kept::Read(next)) },
        Err(why) => {
            let problem = Some(format!("The end board was not saved: {why}"));
            Filed { problem, ..as_it_is(if none { Kept::None } else { Kept::Read(was) }) }
        }
    }
}

impl GoldfishRuns {
    /// The open deck's file read when it is another. Whether it was.
    pub(crate) fn read_deck(&mut self, app: &App) -> bool {
        let id = app.builder.deck_id.as_ref();
        if self.deck.as_ref() == id {
            return false;
        }
        // A board being made is the deck's it was begun on; one begun on no deck yet goes with the deck that is saved.
        if self.deck.is_some() {
            self.editing = None;
        }
        self.deck = id.cloned();
        (self.doc, self.deleting) = (None, None);
        if let Some(deck) = id {
            self.ask(app, Job { deck: deck.clone(), change: None, gone: false, ticket: None, hears: None });
        }
        true
    }

    /// The file read again: a sync or a restore put another there.
    pub(crate) fn read_again(&mut self, app: &App) {
        if let Some(deck) = self.deck.clone() {
            self.ask(app, Job { deck, change: None, gone: false, ticket: None, hears: None });
        }
    }

    /// The open deck's boards and kept results; none until they are read, or where they do not read.
    pub fn doc(&self) -> Option<&GoldfishDoc> {
        match self.doc.as_ref()? {
            Kept::Read(doc) => Some(doc),
            _ => None,
        }
    }

    /// The deck's file is there and does not read.
    pub fn unread(&self) -> bool {
        self.doc.as_ref().is_some_and(Kept::unread)
    }

    /// A deck's file is being read or written.
    pub fn filing(&self) -> bool {
        self.filing.is_some()
    }

    /// The deck's file was looked for.
    pub fn read(&self) -> bool {
        self.doc.is_some()
    }

    /// `updateGoldfish(deckId, change)` and `goldfish(deckId)` of any deck: what comes of it is told under the number given.
    pub(crate) fn asked_of(&mut self, app: &App, deck: &str, change: Option<Change>) -> u64 {
        self.tickets += 1;
        let ticket = Some(self.tickets);
        let change = change.map(|change| (change, Does::Beside));
        self.ask(app, Job { deck: deck.to_string(), change, gone: false, ticket, hears: None });
        self.tickets
    }

    /// What is told under `ticket`, once it is known; told once.
    pub(crate) fn answer(&mut self, ticket: u64) -> Option<Told> {
        let at = self.told.iter().position(|(of, _)| *of == ticket)?;
        Some(self.told.remove(at).1)
    }

    fn ask(&mut self, app: &App, job: Job) {
        self.jobs.push_back(job);
        self.next_job(app);
    }

    fn next_job(&mut self, app: &App) {
        if self.filing.is_some() {
            return;
        }
        let Some(job) = self.jobs.pop_front() else { return };
        let store = self.store.clone();
        match Work::begin("a deck's goldfish file", app.waker.clone(), move |_, tell| tell.say(file(&store, job))) {
            Ok(work) => self.filing = Some(work),
            Err(why) => self.said = Some(why),
        }
    }

    /// `updateGoldfish(deckId, change)`: one change at a time, each to the file as it is then.
    fn update(&mut self, app: &App, deck: String, does: Does, change: Change) {
        self.ask(app, Job { deck, change: Some((change, does)), gone: false, ticket: None, hears: None });
    }

    /// `putTarget(deck, target)`, for a board Ai's code made: `all` as its conditions, called `label`, in place of Ai's own of
    /// that name and never of the person's. What came of it is told once the file has it.
    pub(crate) fn put_ai_target(
        &mut self,
        app: &App,
        deck: &str,
        label: &str,
        all: Element,
        at: i64,
    ) -> Receiver<Result<(), String>> {
        let (to, told) = channel();
        let refused: Arc<Mutex<Option<String>>> = Arc::default();
        let (of, label, says) = (deck.to_string(), label.to_string(), refused.clone());
        let change = move |doc: &GoldfishDoc| {
            let same = doc.targets.iter().find(|t| kotlin::equals_ignore_case(&t.name, &label));
            let made = if same.is_some_and(|t| t.by != AI) {
                Err(format!("\u{201c}{label}\u{201d} is the person's target: name the package's differently."))
            } else {
                let id = same.map(|t| t.id.clone()).unwrap_or_default();
                goldfish_result::target(&id, &label, &of, Some(&all), AI, at).map_err(|why| format!("Not kept: {why}"))
            };
            match made {
                Ok(target) if target.id.is_empty() => free_id::target(doc, &target),
                Ok(target) => doc.put_target(&target),
                Err(why) => {
                    *says.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
                    doc.clone()
                }
            }
        };
        let change: Option<(Change, Does)> = Some((Box::new(change), Does::Beside));
        self.ask(
            app,
            Job { deck: deck.to_string(), change, gone: false, ticket: None, hears: Some(Hears { refused, to }) },
        );
        told
    }

    /// `putTarget`: the person's board kept, and used from then on; what was made stays in the editor until it is.
    pub fn put_target(&mut self, app: &App, target: EndBoard) {
        let Some(deck) = self.deck.clone() else { return };
        self.saving += 1;
        self.update(app, deck, Does::Put(target.id.clone()), Box::new(move |doc| doc.put_target(&target)));
    }

    /// A board is on its way to the file: a second press on Save meanwhile is the same board.
    pub fn saving(&self) -> bool {
        self.saving > 0
    }

    /// A board deleted; kept results have their copy of it.
    pub fn drop_target(&mut self, app: &App, id: &str) {
        let Some(deck) = self.deck.clone() else { return };
        let id = id.to_string();
        self.update(app, deck, Does::Drop(id.clone()), Box::new(move |doc| doc.drop_target(&id)));
    }

    /// `keep()`: the result on show put in its deck's file. It is said to be kept once it is.
    pub fn keep(&mut self, app: &App) {
        let Some(shown) = self.shown.as_ref().filter(|s| !s.kept) else { return };
        let (Some(deck), result) = (shown.deck_id.clone(), shown.result.clone()) else { return };
        if self.keeping {
            return;
        }
        self.keeping = true;
        let r = result.clone();
        self.update(app, deck, Does::Keep(Box::new(result)), Box::new(move |doc| doc.keep(&r)));
    }

    /// The board a run uses: the one chosen, else the first.
    pub fn chosen(&self) -> Option<&EndBoard> {
        let doc = self.doc()?;
        self.target_id.as_ref().and_then(|id| doc.target(id)).or_else(|| doc.targets.first())
    }

    /// `seed`.
    pub fn seed(&self) -> i64 {
        browse::seed_of(&self.seed_text).unwrap_or(1)
    }

    /// `reroll(now)`: another seed, and so other hands.
    pub fn reroll(&mut self, now: i64) {
        self.seed_text = ((now ^ (now.cast_unsigned() >> 29).cast_signed()) & 0x7fff_ffff).to_string();
    }

    /// The run under way.
    pub fn running(&self) -> Option<&GoldfishSetup> {
        self.running.as_ref()
    }

    /// How far it is.
    pub fn progress(&self) -> Option<Progress> {
        self.progress
    }

    /// The hand being made again.
    pub fn opening(&self) -> Option<i32> {
        self.opening.as_ref().map(|(k, ..)| *k)
    }

    /// `start(setup)`: the run begun, off the frame's thread. One that cannot be made starts nothing, and says what it needs.
    pub fn start(&mut self, app: &mut App, setup: GoldfishSetup) -> bool {
        if self.running.is_some() {
            return false;
        }
        (self.said, self.picked) = (None, None);
        let Some((kit, recipe)) = app.held::<Effects>().map(|e| (e.kit(app), e.recipe(app))) else { return false };
        self.refusal = core::refusal(&setup, &kit);
        if self.refusal.is_some() {
            return false;
        }
        self.progress = Some(Progress { total: setup.hands.clamp(1, MOST_HANDS), ..Progress::default() });
        let of = setup.clone();
        let begun = Work::begin("the goldfish", app.waker.clone(), move |asked, tell| {
            let (begun, mut told) = (Instant::now(), None::<Instant>);
            let mut far = |p: Progress| {
                if p.done == p.total || told.is_none_or(|at| at.elapsed().as_millis() >= POST_MS) {
                    told = Some(Instant::now());
                    tell.say(Doing::Far(Progress { ms: passed(begun), ..p }));
                }
            };
            let cores = thread::available_parallelism().map_or(1, usize::from);
            let make = || recipe.kit();
            let pool = Pool { workers: core::workers(cores), kit: &make, stop: &|| asked.stopped() };
            match core::run(&of, &recipe.kit(), &pool, &mut far, now()) {
                Ok(Some(r)) => tell.say(Doing::Made(Box::new(GoldfishResult { ms: passed(begun), ..r }))),
                Ok(None) => {}
                Err(why) => tell.say(Doing::Failed(why)),
            }
        });
        match begun {
            Ok(work) => (self.doing, self.running) = (Some(work), Some(setup)),
            Err(why) => self.said = Some(format!("The run failed: {why}")),
        }
        self.running.is_some()
    }

    /// `stop()`: what was found so far is let go, and said.
    pub fn stop(&mut self) {
        if self.running.take().is_none() {
            return;
        }
        // Let go of, its thread is asked to stop, and what it says is heard by no one.
        self.doing = None;
        let p = self.progress.unwrap_or_default();
        self.said = Some(format!(
            "Stopped after {} of {} hands: nothing was kept. Run it again to see it through.",
            words::count(p.done),
            words::count(p.total)
        ));
    }

    /// A result put on show.
    pub fn put(&mut self, shown: Shown) {
        self.shown = Some(shown);
        (self.picked, self.listed, self.all_lines) = (None, PAGE, false);
        self.reveal += 1;
    }

    /// `show(r, deck)`: a kept result, its hands to be opened while the deck is the one they were dealt from.
    pub fn show(&mut self, r: &GoldfishResult, deck: &GoldfishDeck) {
        let setup = browse::setup(r, deck).map_err(str::to_string);
        let deck_id = r.deck_id.clone().or_else(|| deck.id.clone());
        self.put(Shown { result: r.clone(), setup, kept: true, deck_id });
    }

    /// `pick(pick)`: its hands listed under the result; again, closed.
    pub fn pick(&mut self, pick: Option<HandPick>) {
        self.picked = if self.picked == pick { None } else { pick };
        self.listed = PAGE;
    }

    /// `open(k)`: a hand of the result made again, then opened on the duel's page as a replay kept only if the person keeps it.
    pub fn open(&mut self, app: &mut App, k: i32) {
        if self.opening.is_some() {
            return;
        }
        let Some(shown) = &self.shown else { return };
        let (Ok(setup), Some(recipe)) = (shown.setup.clone(), app.held::<Effects>().map(|e| e.recipe(app))) else {
            return;
        };
        let title = browse::replay_name(&shown.result, k);
        let begun =
            Work::begin("a hand made again", app.waker.clone(), move |_, tell| tell.say(again(&setup, &recipe, k)));
        match begun {
            Ok(work) => self.opening = Some((k, title, work)),
            Err(why) => self.said = Some(not_again(k, &why)),
        }
    }

    fn take_opened(&mut self, app: &mut App) -> bool {
        let Some((k, title, work)) = &self.opening else { return false };
        let Some(came) = work.next() else { return false };
        match came {
            Came::Found(Ok((record, problem))) => match read_back(&record) {
                Ok(game) => {
                    app.with(|duels: &mut Duels, _| duels.open_game(title, &game));
                    app.go(PageId::Duel, None);
                    if let Some(why) = problem {
                        app.failed(format!("The line stopped short: {why}"));
                    }
                }
                Err(why) => self.said = Some(not_again(*k, &why)),
            },
            Came::Found(Err(why)) | Came::Died(why) => self.said = Some(not_again(*k, &why)),
            Came::Over => self.opening = None,
        }
        true
    }

    /// What was done to the file of `deck`, now that it is kept.
    fn did(&mut self, deck: &str, does: Does) {
        let here = self.deck.as_deref() == Some(deck);
        match does {
            Does::Put(id) if here => (self.target_id, self.editing) = (Some(id), None),
            Does::Put(_) | Does::Beside => {}
            Does::Drop(id) => {
                self.target_id.take_if(|chosen| *chosen == id);
                self.editing.take_if(|e| e.id.as_ref() == Some(&id));
            }
            Does::Keep(result) => {
                if let Some(shown) = self.shown.as_mut().filter(|s| s.result == *result) {
                    shown.kept = true;
                }
            }
        }
    }

    fn take_filed(&mut self, app: &mut App) -> bool {
        let mut changed = false;
        while let Some(came) = self.filing.as_ref().and_then(Work::next) {
            match came {
                Came::Found(filed) => {
                    changed = true;
                    if let Some(does) = filed.did {
                        self.did(&filed.deck, does);
                    }
                    if let Some(ticket) = filed.ticket {
                        let told = match (&filed.doc, &filed.problem) {
                            (Kept::Unread, _) => Ok(None),
                            (_, Some(why)) => Err(why.clone()),
                            (Kept::Read(doc), None) => Ok(Some(doc.clone())),
                            (Kept::None, None) => Ok(Some(GoldfishDoc::default())),
                        };
                        self.told.push((ticket, told));
                    } else if filed.held {
                        app.note(HELD);
                    }
                    // What was on show stays there when the file could not be read for a change to it.
                    if self.deck.as_ref() == Some(&filed.deck) && !(filed.held && self.doc.is_some()) {
                        self.doc = Some(filed.doc);
                    }
                    if filed.problem.is_some() {
                        self.said = filed.problem;
                    }
                }
                Came::Died(why) => {
                    changed = true;
                    self.said = Some(format!("The deck's goldfish file could not be read: {why}"));
                }
                Came::Over => {
                    let left = |is: fn(&Does) -> bool| {
                        self.jobs.iter().filter(|job| job.change.as_ref().is_some_and(|(_, does)| is(does))).count()
                    };
                    self.keeping &= left(|does| matches!(does, Does::Keep(_))) > 0;
                    self.saving = left(|does| matches!(does, Does::Put(_)));
                    self.filing = None;
                    self.next_job(app);
                }
            }
        }
        changed
    }

    /// What its threads found taken in. Whether anything drawn changed.
    pub(super) fn take(&mut self, app: &mut App) -> bool {
        let mut changed = self.take_filed(app);
        while let Some(came) = self.doing.as_ref().and_then(Work::next) {
            changed = true;
            match came {
                Came::Found(Doing::Far(p)) => self.progress = Some(p),
                Came::Found(Doing::Made(r)) => {
                    // Over as its result is on show: a page drawn between the two would move under it once more.
                    if let Some(setup) = self.running.take() {
                        let deck_id = setup.deck.id.clone();
                        self.put(Shown { result: *r, setup: Ok(setup), kept: false, deck_id });
                    }
                }
                Came::Found(Doing::Failed(why)) | Came::Died(why) => self.said = Some(format!("The run failed: {why}")),
                Came::Over => (self.doing, self.running) = (None, None),
            }
        }
        while self.take_opened(app) {
            changed = true;
        }
        changed
    }

    /// A deck deleted: its file goes, and what is asked of it.
    pub(super) fn forget(&mut self, deck: &str) -> Result<(), String> {
        self.jobs.retain(|job| job.deck != deck);
        if self.deck.as_deref() == Some(deck) {
            (self.deck, self.doc, self.editing) = (None, None, None);
        }
        // Kept from here on, a result of it would make the file again.
        if self.running.as_ref().is_some_and(|setup| setup.deck.id.as_deref() == Some(deck)) {
            (self.running, self.doing, self.progress) = (None, None, None);
        }
        if self.shown.as_ref().is_some_and(|shown| shown.deck_id.as_deref() == Some(deck)) {
            (self.shown, self.picked) = (None, None);
        }
        if self.filing.is_some() {
            // What is being written now may be this deck's.
            self.jobs.push_back(Job { deck: deck.to_string(), change: None, gone: true, ticket: None, hears: None });
        }
        self.store.remove(&goldfish_result::path(deck))
    }
}

fn passed(since: Instant) -> i64 {
    i64::try_from(since.elapsed().as_millis()).unwrap_or(i64::MAX)
}

fn not_again(k: i32, why: &str) -> String {
    format!("Hand {} could not be made again: {why}", k + 1)
}

/// Hand `k` dealt and its line played again, as its duel is kept.
fn again(setup: &GoldfishSetup, recipe: &Recipe, k: i32) -> Opened {
    let replay = goldfish_replay::of(setup, &recipe.kit(), k)?;
    let record = DuelCodec::encode(&replay.game.record("", None, None, 0)).map_err(|why| why.to_string())?;
    Ok((record, replay.problem))
}

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::duel::effects::fx_ref;
    use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
    use neue_core::kotlinx;
    use neue_core::model::deck::Deck;

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use crate::shell::Waker;

    /// Whenever its result is on show the run is over: the line that says how far it is stands over the result, and going later
    /// it would move what was brought into sight.
    #[test]
    fn a_result_is_on_show_only_once_its_run_is_over() {
        let builder = BuilderState::new(fx_ref::cards(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        let result: GoldfishResult = kotlinx::constant(
            r#"{"deck":"d","library":"l","target":{"id":"t","deck":"d","name":"Any"},"first":true,"hands":1,"seed":1,"budget":1,"reached":0,"noLine":1,"undecided":0}"#,
        );
        let setup = GoldfishSetup::new(GoldfishDeck::new(Vec::new(), Vec::new()), result.target.clone());
        let mut runs = <GoldfishRuns as Held>::make(&app);
        runs.running = Some(setup);
        let (end, ends) = std::sync::mpsc::channel::<()>();
        let begun = Work::begin("a run", Waker::default(), move |_, tell| {
            tell.say(Doing::Made(Box::new(result)));
            // Its thread is a moment longer about its end.
            let _ = ends.recv();
        });
        runs.doing = Some(begun.expect("begun"));
        while runs.shown.is_none() {
            assert!(runs.running().is_some());
            runs.take(&mut app);
        }
        assert!(runs.doing.is_some() && runs.running().is_none());
        drop(end);
        while runs.doing.is_some() {
            runs.take(&mut app);
        }
        assert!(runs.shown.is_some());
    }
}
