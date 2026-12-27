//! Where a deck's hands are judged and read off the window's thread (`Shootouts.scope`, `Dispatchers.Default`): one thread for
//! each deck and target opened, which owns the bench, the session on it and the log both write to.
//!
//! What it is asked is a [`Job`], done in the order asked; what a job comes to is a [`Then`], done on the window's thread when
//! the window is woken. A deck or a target changed lets the thread go: what it was still doing is finished, so an answer given
//! is kept, and what that came to is told to nobody.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::shootout::Thrown;
use neue_core::shootout::bench::deck_bench::{self, Bench, BenchInput, CardSwap};
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::model::trial::Stratum;
use neue_core::shootout::store::shootout_log::{self, ShootoutLog, StoredTrial};
use neue_core::shootout::store::shootout_priors::ShootoutPriors;
use neue_core::shootout::versus::versus_run::VersusRun;
use neue_core::siding::deck_siding::SidePlan;
use neue_profile::DataRoot;

use super::{Shootouts, UNREAD};
use crate::pages::duel::store::is_file_of_nothing;
use crate::shell::{App, Waker};

/// How many threads there have been.
static LINES: AtomicU64 = AtomicU64::new(1);

/// Something asked of a thread.
pub(super) type Job = Box<dyn for<'b, 'c> FnOnce(&mut Table<'b, 'c>) -> Then + Send>;
/// What it came to, done on the window's thread.
pub(super) type Then = Box<dyn FnOnce(&mut Shootouts, &mut App) + Send>;

/// `BenchInput` with everything in it its own, so it can go to another thread: what a bench is built from.
#[derive(Clone)]
pub struct Input {
    /// The deck.
    pub deck: Deck,
    /// Its groups.
    pub groups: DeckGroups,
    /// The cards both decks, their plans and the kept hands name, by every printing.
    pub cards: std::sync::Arc<CardIndex>,
    /// The opponent's id, name and deck.
    pub opponent: Option<(String, String, Deck)>,
    /// The deck's plans against it, by turn.
    pub mine: [Option<SidePlan>; 2],
    /// Its plans against the deck.
    pub theirs: [Option<SidePlan>; 2],
    /// Where the ratings start.
    pub priors: Option<ShootoutPriors>,
    /// Card against card: the card, and the one in its place.
    pub swap: Option<CardSwap>,
}

impl Input {
    /// What `with` makes of it as the core reads it, beside the trials kept.
    pub(super) fn read<R>(&self, trials: &[StoredTrial], with: impl FnOnce(&BenchInput<'_>) -> R) -> R {
        let find = |id: CardId| self.cards.by_id(id);
        with(&BenchInput {
            deck: &self.deck,
            cards: &find,
            groups: &self.groups,
            opponent: self.opponent.as_ref().map(|(id, name, deck)| deck_bench::Opponent { id, name, deck }),
            mine: [self.mine[0].as_ref(), self.mine[1].as_ref()],
            theirs: [self.theirs[0].as_ref(), self.theirs[1].as_ref()],
            trials,
            swap: self.swap,
            priors: self.priors.as_ref(),
        })
    }

    /// A card's own passcode, whichever printing it is.
    pub fn canonical(&self, passcode: i32) -> i32 {
        self.cards.by_id(CardId(passcode)).map_or(passcode, |card| card.id.0)
    }
}

/// The cards of `pool` that `ids` name, each once: all a thread needs of it.
pub(super) fn named(pool: &CardIndex, ids: impl Iterator<Item = i32>) -> CardIndex {
    let mut seen = std::collections::HashSet::new();
    let found = ids.filter_map(|id| pool.by_id(CardId(id)));
    let cards: Vec<Card> = found.filter(|card| seen.insert(card.id)).cloned().collect();
    CardIndex::build(cards)
}

/// Every passcode a kept hand names.
pub(super) fn in_trials(trials: &[StoredTrial]) -> impl Iterator<Item = i32> + '_ {
    trials.iter().flat_map(|t| {
        let theirs = t.opponent.iter().flatten().copied();
        t.hand.iter().chain(&t.left).chain(&t.right).copied().chain(theirs).chain(t.decisive)
    })
}

/// What a thread holds while it lives: the bench, the session dealt from it, and the log.
pub(super) struct Table<'b, 'c> {
    pub bench: &'b Bench<'c>,
    /// The session under way.
    pub run: Option<ShootoutRun<'b, 'c>>,
    /// Card against card's.
    pub versus: Option<VersusRun<'b, 'c>>,
    /// The log while no session has it.
    pub log: ShootoutLog,
    pub pinned: Option<Stratum>,
    root: DataRoot,
    path: String,
    /// The hands as they were last read or written here: what a sync has put in the file since is told by them (B681).
    written: ShootoutLog,
}

impl<'b, 'c> Table<'b, 'c> {
    /// The log as it stands (`run?.log ?: log`).
    pub fn kept(&self) -> &ShootoutLog {
        match (&self.run, &self.versus) {
            (Some(run), _) => run.log(),
            (None, Some(versus)) => versus.log(),
            (None, None) => &self.log,
        }
    }

    /// The session, or one read afresh from the trials kept (`runOrNew`).
    pub fn read<R>(&self, with: impl FnOnce(&ShootoutRun<'b, 'c>) -> Result<R, Thrown>) -> Result<R, Thrown> {
        match &self.run {
            Some(run) => with(run),
            None => with(&ShootoutRun::new(self.bench, self.log.clone(), self.pinned, SEED, true)?),
        }
    }

    /// The session ended, its log kept here.
    pub fn end(&mut self) {
        self.log = self.kept().clone();
        (self.run, self.versus) = (None, None);
    }

    /// The deck's classifiers of Ai's own, admitted here.
    pub fn classifiers(&self, deck: &str) -> Vec<String> {
        crate::tools::code::classifiers(&self.root, deck)
    }

    /// An answer of Ai's put with the hands kept, and written: fitted in a session, and otherwise the next time they are read.
    pub fn keep(&mut self, trial: StoredTrial) -> Option<String> {
        let fitted = if let Some(run) = &mut self.run {
            run.record(trial)
        } else {
            self.log.trials.push(trial);
            Ok(())
        };
        fitted.err().map(|thrown| thrown.message).or_else(|| self.save())
    }

    /// The log written whole, with what a sync has put in the file since it was last read or written, which is then held here
    /// too (B681): why it could not be, in words.
    pub fn save(&mut self) -> Option<String> {
        let ours = self.kept().clone();
        let there = match self.there() {
            Ok(there) => there.filter(|there| !same(there, &self.written)),
            Err(why) => return Some(why),
        };
        // A hand that is not in the file may have been erased there, or the file be an older one: it is kept.
        let all = there.map_or_else(|| ours.clone(), |there| ours.joined(Some(&self.written), &there, false));
        let text = match shootout_log::encode(&all) {
            Ok(text) => text,
            Err(why) => return Some(format!("{why}")),
        };
        if let Some(why) = write(&self.root, &self.path, &text) {
            return Some(why);
        }
        self.written = all.clone();
        if same(&all, &ours) {
            return None;
        }
        let taken = match (&mut self.run, &mut self.versus) {
            (Some(run), _) => run.rewrite(|_| all),
            (None, Some(versus)) => versus.rewrite(|_| all),
            (None, None) => {
                self.log = all;
                Ok(())
            }
        };
        taken.err().map(|thrown| thrown.message)
    }

    /// What the file holds now; none where there is none, or one with nothing in it. One that does not read (torn, or a newer
    /// version's) is not taken for none, and is not written over.
    fn there(&self) -> Result<Option<ShootoutLog>, String> {
        if self.root.file_path(&self.path).is_ok_and(|file| matches!(file.try_exists(), Ok(false))) {
            return Ok(None);
        }
        let bytes = self.root.read(&self.path).map_err(|why| why.to_string())?;
        let text = String::from_utf8(bytes).ok();
        if text.as_deref().is_some_and(is_file_of_nothing) {
            return Ok(None);
        }
        text.and_then(|text| shootout_log::decode(Some(&text))).map(Some).ok_or_else(|| UNREAD.to_string())
    }
}

/// Whether two logs hold the same hands, notes and trust.
fn same(a: &ShootoutLog, b: &ShootoutLog) -> bool {
    (&a.trials, &a.notes, a.trust) == (&b.trials, &b.notes, b.trust)
}

/// The seed a run read only for its numbers is made with (`ShootoutRun`'s own).
pub(super) const SEED: i64 = 7;

/// `text` written whole to `path`, its folder made. Why it could not be, in words.
pub(super) fn write(root: &DataRoot, path: &str, text: &str) -> Option<String> {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    root.create_dir(folder).and_then(|()| root.write(path, text.as_bytes())).err().map(|why| why.to_string())
}

/// To whom what a job came to is told.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owed {
    /// The page, while it is on this thread.
    Page,
    /// Ai's exam or "Is it better?", wherever the page is.
    Going,
    /// The page has left since it asked.
    Nobody,
}

/// The window's end of a thread.
pub(super) struct Line {
    jobs: Sender<Job>,
    then: Receiver<Then>,
    /// The jobs that have not come back, oldest first, and to whom each is told.
    owed: VecDeque<Owed>,
    /// Which thread this is: what goes on asks its own, wherever the page is.
    pub id: u64,
}

impl Line {
    /// A thread begun on `input` and its `log`, kept at `path`; none where the system starts no thread.
    pub fn open(
        (root, waker): (DataRoot, Waker),
        input: Input,
        (log, path): (ShootoutLog, String),
        pinned: Option<Stratum>,
    ) -> Option<Self> {
        let (jobs, asked) = channel::<Job>();
        let (tell, then) = channel::<Then>();
        let work = move || {
            let made = input.read(&log.trials.clone(), |given| {
                let bench = match Bench::of(given) {
                    Ok(bench) => bench,
                    Err(why) => return Some(format!("{why}")),
                };
                let written = log.clone();
                let mut table = Table { bench: &bench, run: None, versus: None, log, pinned, root, path, written };
                while let Ok(job) = asked.recv() {
                    let done = job(&mut table);
                    let _ = tell.send(done);
                    waker.wake();
                }
                None
            });
            if let Some(why) = made {
                // Every job asked of it is answered, with the same words.
                while let Ok(_job) = asked.recv() {
                    let why = why.clone();
                    let _ = tell.send(Box::new(move |s: &mut Shootouts, _: &mut App| s.no_bench(&why)));
                    waker.wake();
                }
            }
        };
        thread::Builder::new().name("shootout".to_string()).spawn(work).ok()?;
        Some(Line { jobs, then, owed: VecDeque::new(), id: LINES.fetch_add(1, Ordering::Relaxed) })
    }

    /// Asks for `job`. Whether there is anyone to do it.
    pub fn ask(&mut self, job: Job) -> bool {
        self.sends(job, Owed::Page)
    }

    /// The same for a job of Ai's exam or of "Is it better?", which go on when the page has left this thread.
    pub fn ask_kept(&mut self, job: Job) -> bool {
        self.sends(job, Owed::Going)
    }

    fn sends(&mut self, job: Job, owed: Owed) -> bool {
        let sent = self.jobs.send(job).is_ok();
        if sent {
            self.owed.push_back(owed);
        }
        sent
    }

    /// The page has left this thread: what it had asked is told to nobody.
    pub fn leaves(&mut self) {
        self.owed.iter_mut().filter(|owed| **owed == Owed::Page).for_each(|owed| *owed = Owed::Nobody);
    }

    /// What has come back, oldest first.
    pub fn take(&mut self) -> Option<Then> {
        loop {
            let then = self.then.try_recv().ok()?;
            if self.owed.pop_front() != Some(Owed::Nobody) {
                return Some(then);
            }
        }
    }

    /// The next thing to come back, waited for; none when nothing is owed.
    pub fn wait(&mut self) -> Option<Then> {
        while let Some(owed) = self.owed.pop_front() {
            let Ok(then) = self.then.recv() else {
                self.owed.clear();
                return None;
            };
            if owed != Owed::Nobody {
                return Some(then);
            }
        }
        None
    }
}
