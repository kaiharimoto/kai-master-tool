//! Sleep (`AiSleep.kt`, `AiSleepDeep.kt`, Phase W): a deck's brain read as Sleep reads it, a light sleep run by code and kept
//! as `brain/<deck>/sleep/<n>.json`, Ai's part beside it ([`sweep`]), the answer probes of a Deep one ([`deep`], [`batches`]),
//! and each of its changes kept or undone by the person alone. Nothing applies without the person's Keep.
//!
//! What the app holds of a deck's brain, and what else works on it, is asked through [`Home`].

pub mod batches;
pub mod deep;
mod sweep;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use neue_core::ai::brain::brain_checks::{self, BrainCheck};
use neue_core::ai::brain::brain_items::{self, BrainItem};
use neue_core::ai::brain::sleep::sleep::{self, BrainView, KEPT, SleepRecord, UNDONE};
use neue_core::ai::brain::sleep::sleeper::{self, Light};
use neue_core::ai::brain::sleep::{sleep_ops, sleep_recheck, sleep_suggest};
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::evidence::ledger;
use neue_core::ai::exam::author_exam;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind};
use neue_core::ai::playbook::playbook::{self, Play, Playbook};
use neue_core::stored::generated::{AiConnection, SleepProfile};
use neue_net::live::Stop;

use self::batches::Batches;
use crate::awake::{Limit, of_minutes};
use crate::crews::running::{App, Crews};
use crate::remote::{Files, kept, unknown};

/// Every item of a brain, as the stores say its state is for a view of it (`BrainRead.items`).
pub type Items = Box<dyn Fn(&BrainView) -> Vec<BrainItem> + Send + Sync>;

/// A deck's brain as the stores hold it (`brainRead`): the playbook, the guide, the ledger and the brain's own records.
pub struct Brain {
    /// The playbook, with its forwards.
    pub book: Playbook,
    /// The guide's entries.
    pub guide: Vec<String>,
    /// The evidence ledger.
    pub ledger: Vec<neue_core::ai::evidence::ledger::Proven>,
    /// The brain's own check records.
    pub checks: Vec<BrainCheck>,
    /// Its items.
    pub items: Items,
}

impl std::fmt::Debug for Brain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Brain").finish_non_exhaustive()
    }
}

/// What else is learning about a deck now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Learning {
    /// A course study works on it.
    Course,
    /// The panel answers in a conversation of `AiSession.DECK_MODES` about it.
    Tuning,
}

/// What Sleep asks of the app beside what its crews do. Any of it is called from any thread.
pub trait Home: Send + Sync {
    /// `brainRead(deck)`: none when the playbook or a store of it cannot be read.
    fn brain(&self, deck: &str) -> Option<Brain>;
    /// The builder's deck's print when it is `deck`, saved and not empty; else nothing.
    fn open_print(&self, deck: &str) -> String;
    /// `AiBrainTools.measure(deck, stale)`: those run again by the app's own checks, their records and nothing written. A
    /// line is never verified by it.
    fn measure(&self, deck: &str, stale: &[Play]) -> Vec<BrainCheck>;
    /// Whether the app has read its cards: until then its checks find none, and every item reads as stale.
    fn has_cards(&self) -> bool;
    /// Whether a course study or Fine Tuning works on `deck` now.
    fn learning(&self, deck: &str) -> Option<Learning>;
    /// `AiLearn.save(book)`: the playbook written, and in words beside it, where it still reads as `was`, which `book` was
    /// made from. False when another hand wrote it since: it is as that hand left it.
    ///
    /// # Errors
    ///
    /// It is as it was: why.
    fn save(&self, was: &Playbook, book: &Playbook) -> Result<bool, String>;
    /// `batchesFor(connection)`: its batches, with the key kept for it ([`batches::of`]); none where its provider has none, or
    /// it has no key.
    fn batches(&self, connection: &AiConnection, stop: &Stop) -> Option<Box<dyn Batches>>;
    /// `Platform.keepAwake("sleep", …)`: with a title and a line while a model is asked, none once it is over.
    fn awake(&self, on: Option<(&str, &str)>);
}

/// Sleep, for the app's life.
#[derive(Clone)]
pub struct Sleep(Arc<Of>);

/// How long so many minutes are: a test's may be over at once.
pub type Lasts = Box<dyn Fn(i32) -> Duration + Send>;

struct Of {
    crews: Crews,
    app: Arc<dyn App>,
    home: Arc<dyn Home>,
    files: Arc<dyn Files>,
    /// `crews.here`: on the desk its asks are a task of a crew's; on a phone or tablet they are asked where they stand.
    here: bool,
    jobs: AtomicU64,
    /// How long so many minutes are.
    lasts: Mutex<Lasts>,
    /// One Keep or Undo at a time: each reads the brain, and writes it whole.
    deciding: Mutex<()>,
}

impl std::fmt::Debug for Sleep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sleep")
    }
}

/// `sleepView(deck)`: the brain, and what reads any view of it.
pub(crate) struct Sight {
    pub view: BrainView,
    items: Items,
}

impl Sight {
    /// The view with each item's state and whose word it is, and the items.
    pub fn read(&self, v: &BrainView) -> (BrainView, Vec<BrainItem>) {
        let items = (self.items)(v);
        let mut view = v.clone();
        view.states = items.iter().map(|i| (i.id.clone(), i.state)).collect();
        view.sources = v.book.entries.iter().map(|p| (format!("p:{}", p.id), brain_items::source_of(p))).collect();
        (view, items)
    }
}

const UNREAD: &str = "This deck's brain could not be read.";
const NO_CARDS: &str = "The app is still reading its cards, so nothing can be checked by them: try again in a moment.";
const MOVED: &str = "The deck's brain changed while this was worked out: nothing was written. Try again.";
const STOPPED: &str = "The sleep was stopped.";
const NO_CONNECTION: &str = "Set up a connection first.";

/// A job's claim on its deck's brain, let go of however it ends.
struct Job<'a> {
    of: &'a Of,
    holder: String,
    awake: bool,
}

impl Drop for Job<'_> {
    fn drop(&mut self) {
        self.of.crews.release(&self.holder);
        self.of.crews.job_ended(&self.holder);
        if self.awake {
            self.of.home.awake(None);
        }
    }
}

impl Sleep {
    /// The app's: `here` on the desk, where crews run.
    #[must_use]
    pub fn new(crews: Crews, home: Arc<dyn Home>, here: bool) -> Self {
        let (app, files, _) = crews.desk();
        let (app, files) = (app.clone(), files.clone());
        let (jobs, lasts) = (AtomicU64::new(0), Mutex::new(Box::new(of_minutes) as Lasts));
        Self(Arc::new(Of { crews, app, home, files, here, jobs, lasts, deciding: Mutex::new(()) }))
    }

    /// Another length for a minute: a test's.
    pub fn minutes_last(&self, lasts: Lasts) {
        *self.0.lasts.lock().unwrap_or_else(PoisonError::into_inner) = lasts;
    }

    /// So many minutes from now, of those this computer is awake (B1224).
    fn limit(&self, minutes: i32) -> Limit {
        Limit::begin((self.0.lasts.lock().unwrap_or_else(PoisonError::into_inner))(minutes))
    }

    fn now(&self) -> i64 {
        self.0.crews.desk().2.clock().now()
    }

    pub(crate) fn sight(&self, deck: &str) -> Option<Sight> {
        let (brain, files) = (self.0.home.brain(deck)?, &self.0.files);
        // Whole or not at all: a Keep writes each of them again, so one that does not read is never taken for none.
        let marks = sleep::read_marks(kept(&**files, &sleep::marks_path(deck)).ok()?.as_deref())?;
        let archive = sleep::read_archive(kept(&**files, &sleep::archive_path(deck)).ok()?.as_deref())?;
        let Brain { book, guide, ledger, checks, items } = brain;
        Some(Sight { view: BrainView { guide, ledger, marks, archive, checks, ..BrainView::new(book) }, items })
    }

    /// `AiLearn.save(book)`, for what else writes a playbook whole.
    pub(crate) fn save(&self, was: &Playbook, book: &Playbook) -> Result<bool, String> {
        self.0.home.save(was, book)
    }

    /// `sleeps(deck)`: its sleeps, newest first.
    #[must_use]
    pub fn sleeps(&self, deck: &str) -> Vec<SleepRecord> {
        let (files, folder) = (&self.0.files, sleep::sleeps_path(deck));
        let mut names = files.list(&folder);
        names.retain(|name| name.strip_suffix(".json").is_some());
        let read = |name: String| sleep::read_record(files.read(&format!("{folder}/{name}")).as_deref());
        let mut out: Vec<SleepRecord> = names.into_iter().filter_map(read).collect();
        out.sort_by_key(|r| std::cmp::Reverse(r.n));
        out
    }

    /// `lastSleep(deck)`: the highest number a sleep of it has, by its file's name too: one that cannot be read, or not by this
    /// version, is a sleep all the same, and the next one never takes its number and its file (B1141). Zero before the first.
    fn last(&self, deck: &str) -> i32 {
        let named = self.0.files.list(&sleep::sleeps_path(deck));
        let named = named.iter().filter_map(|name| name.strip_suffix(".json")?.parse::<i32>().ok()).max();
        named.max(self.sleeps(deck).first().map(|r| r.n)).unwrap_or(0)
    }

    fn keep(&self, r: &SleepRecord) -> Result<(), String> {
        self.0.files.write(&sleep::record_path(&r.deck, r.n), Some(&sleep::write_record(r)?))
    }

    /// `sleepLight(deck)`: a light sleep, by code alone, kept as its record: the changeset waits for the person.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    pub fn light(&self, deck: &str) -> Result<SleepRecord, String> {
        let _job = self.job(deck, false)?;
        self.light_now(deck)
    }

    fn light_now(&self, deck: &str) -> Result<SleepRecord, String> {
        if !self.0.home.has_cards() {
            return Err(NO_CARDS.to_string());
        }
        let sight = self.sight(deck).ok_or(UNREAD)?;
        let n = self.last(deck).wrapping_add(1);
        // Where the folder could not be listed for a moment, none is seen in it: never written where one stands.
        if !self.0.files.is_none(&sleep::record_path(deck, n)) {
            return Err("This deck's sleeps could not be read just now, so none was made. Try again.".to_string());
        }
        let print = self.0.home.open_print(deck);
        let (view, items) = sight.read(&sight.view);
        // The stale ones run again by the app's own checks: their records proposed, never written until the person keeps them.
        let (stale, left) = sleep_recheck::plan(&view);
        let stale: Vec<Play> = stale.into_iter().cloned().collect();
        let rechecked = if stale.is_empty() { Vec::new() } else { self.0.home.measure(deck, &stale) };
        // The deck's latest exam when it began: the measure across sleeps, read and never written.
        let sat = author_exam::read(self.0.files.read(&author_exam::path(deck)).as_deref());
        // `maxByOrNull`: the first of those at one time.
        let exam = sat.iter().filter(|run| !run.control).fold(None, |best: Option<&author_exam::ExamRun>, run| {
            if best.is_some_and(|b| b.at >= run.at) { best } else { Some(run) }
        });
        let of = Light { n, deck, now: self.now(), deck_print: &print, rechecked: &rechecked, recheck_left: left };
        let mut record = sleeper::light(&of, &view, &items, &|v| sight.read(v))?;
        record.exam_before =
            exam.map_or_else(String::new, |e| format!("{} of {} first choices", e.firsts(), e.asked()));
        record.exam_at = exam.map_or(0, |e| e.at);
        self.keep(&record)?;
        Ok(record)
    }

    /// `sleepDecide(deck, n, op, keep)`: the person's Keep or Undo on one change of sleep `n`: held to the gate again against
    /// the brain as it is now, written whole, and the change's status kept.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    pub fn decide(&self, deck: &str, n: i32, op: i32, keep: bool) -> Result<SleepRecord, String> {
        let _deciding = self.0.deciding.lock().unwrap_or_else(PoisonError::into_inner);
        let files = &self.0.files;
        let record = sleep::read_record(kept(&**files, &sleep::record_path(deck, n))?.as_deref());
        let mut record = record.ok_or("That sleep is gone.")?;
        if self.last(deck) != n {
            return Err("Only the latest sleep's changes can be kept or undone: the ones before are folded in.".into());
        }
        let o = record.ops.iter().find(|o| o.n == op).ok_or("That change is not in the sleep.")?;
        if keep && !self.0.home.has_cards() {
            return Err(NO_CARDS.to_string());
        }
        self.written_whole(deck)?;
        let was = self.stores(deck)?;
        let sight = self.sight(deck).ok_or(UNREAD)?;
        let (view, items) = sight.read(&sight.view);
        let after = if keep {
            sleeper::keep(&view, &items, o, &record.probes, (n, self.now()), &|v| sight.read(v))?
        } else if o.status == KEPT {
            sleep_ops::undo(&view, o)?
        } else {
            return Err("Only a kept change can be undone.".to_string());
        };
        // One change over several files: every one as it was when the change was worked out, or none is written.
        if self.stores(deck)? != was {
            return Err(MOVED.to_string());
        }
        self.write(deck, &sight.view, &after)?;
        for o in record.ops.iter_mut().filter(|o| o.n == op) {
            o.status = if keep { KEPT } else { UNDONE }.to_string();
            o.refused = String::new();
        }
        files.write(&sleep::record_path(deck, n), Some(&sleep::write_record(&record)?))?;
        Ok(record)
    }

    /// `brainFiles(deck)`: the proofs and the checks, which a decision writes whole from what the brain says of them: one that
    /// says nothing this version knows is never taken for none.
    fn written_whole(&self, deck: &str) -> Result<(), String> {
        let files = &*self.0.files;
        let (proofs, checks) = (ledger::path(deck), brain_checks::path(deck));
        ledger::read_or_none(kept(files, &proofs)?.as_deref()).ok_or_else(|| unknown(&proofs))?;
        brain_checks::read_or_none(kept(files, &checks)?.as_deref()).ok_or_else(|| unknown(&checks))?;
        Ok(())
    }

    /// The stores a decision may write over, as each says now.
    fn stores(&self, deck: &str) -> Result<Vec<Option<String>>, String> {
        let guide = ai_memory::path(MemoryKind::Guide, Some(deck));
        let paths = [
            guide,
            ledger::path(deck),
            playbook::path(deck),
            sleep::marks_path(deck),
            sleep::archive_path(deck),
            brain_checks::path(deck),
        ];
        paths.iter().map(|path| kept(&*self.0.files, path)).collect()
    }

    /// What a decision changed of the brain, each store that did.
    fn write(&self, deck: &str, before: &BrainView, after: &BrainView) -> Result<(), String> {
        let files = &self.0.files;
        // First, since it alone can say that another hand was before it: then nothing is written.
        if after.book != before.book {
            self.0.home.save(&before.book, &after.book)?.then_some(()).ok_or(MOVED)?;
        }
        // A distil's guide is written beside the marks and forwards it goes with, or they would point at entries the guide
        // never held, and every later Keep would be refused.
        if after.guide != before.guide {
            let path = ai_memory::path(MemoryKind::Guide, Some(deck));
            let doc = kept(&**files, &path)?.map(|text| ai_memory::parse(&text));
            let preamble = doc.map_or_else(Vec::new, |doc| doc.preamble);
            files.write(&path, Some(&MemoryDoc { preamble, entries: after.guide.clone() }.render()))?;
        }
        if after.ledger != before.ledger {
            files.write(&ledger::path(deck), Some(&ledger::write(&after.ledger).map_err(|why| why.what)?))?;
        }
        if after.marks != before.marks {
            files.write(&sleep::marks_path(deck), Some(&sleep::write_marks(&after.marks)?))?;
        }
        if after.archive != before.archive {
            files.write(&sleep::archive_path(deck), Some(&sleep::write_archive(&after.archive)?))?;
        }
        if after.checks != before.checks {
            files.write(&brain_checks::path(deck), Some(&brain_checks::write(&after.checks)))?;
        }
        Ok(())
    }

    /// `sleepConnection(profile)`: what Sleep with Ai runs on: this device's own choice, else the profile's as an older build
    /// wrote it, else the panel's; one that is not set up on this device is the panel's, never a refusal.
    #[must_use]
    pub fn connection(&self, profile: &SleepProfile) -> Option<AiConnection> {
        let prefs = self.0.app.prefs();
        let here = Some(&prefs.sleep_connection).filter(|id| !neue_core::kotlin::is_blank(id));
        let id = here.unwrap_or(&profile.connection);
        prefs.connections.iter().find(|c| c.id == *id).cloned().or_else(|| self.0.app.chosen())
    }

    /// `learningBusy(deck)`: why a sleep may not start on it now: one learning job a deck.
    #[must_use]
    pub fn learning_busy(&self, deck: &str) -> Option<&'static str> {
        self.0.home.learning(deck).map(|what| match what {
            Learning::Course => "A course study is working on this deck: Sleep waits until it is paused or done.",
            Learning::Tuning => "Fine Tuning is working on this deck: Sleep waits until it is done.",
        })
    }

    /// `oneJob(deck, awake)`: the deck's one learning job, its write claim on `brain:<deck>` on the crews' board, so that a
    /// second sleep, or a crew's worker claiming the deck's brain, is refused or waits.
    fn job(&self, deck: &str, awake: bool) -> Result<Job<'_>, String> {
        if let Some(why) = self.learning_busy(deck) {
            return Err(why.to_string());
        }
        // Each job has its own name on the board: two sleeps of one deck are two holders, so the second is refused.
        let of = &*self.0;
        let holder = format!("sleep/{deck}#{}", of.jobs.fetch_add(1, Ordering::Relaxed).wrapping_add(1));
        of.crews.job_began(&holder);
        let claims = vec![Claim { resource: format!("brain:{deck}"), write: true }];
        let mut board = of.crews.board().lock().unwrap_or_else(PoisonError::into_inner);
        let taken = board.look(&holder, &claims, &[]);
        drop(board);
        if let Err(why) = taken {
            of.crews.job_ended(&holder);
            return Err(if why.contains("by sleep/") {
                "A sleep is already working on this deck.".to_string()
            } else {
                format!("Sleep waits: {why}.")
            });
        }
        if awake {
            let title = format!("{} is sleeping on a deck", of.app.name());
            of.home.awake(Some((&title, "Tidying what it learned, for your review")));
        }
        Ok(Job { of, holder, awake })
    }

    /// `sleepSuggestion(deck)`: why a sleep is suggested now; a line beside its brain, never a sleep started alone.
    #[must_use]
    pub fn suggestion(&self, deck: &str) -> Option<String> {
        let book = playbook::read(self.0.files.read(&playbook::path(deck)).as_deref(), deck)?;
        let print = self.0.home.open_print(deck);
        sleep_suggest::why(self.sleeps(deck).first(), &book, &print, self.now())
    }

    /// Whether it was stopped, as an error.
    fn on(stop: &Stop) -> Result<(), String> {
        if stop.stopped() { Err(STOPPED.to_string()) } else { Ok(()) }
    }
}
