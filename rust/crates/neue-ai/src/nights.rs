//! The morning reports made (IMPROVEMENTS 129): the app's own records read as they stand, a report written for each deck that is due one
//! ([`taking::due`]), and what a page asks of what stands now ([`Nights::records`]). No model is asked, and nothing here is on the window's
//! thread: a year's logs are read.
//!
//! - **How far each was told is written before the report is** ([`own`]), with the report in it: cut off at any moment, the next look puts it in
//!   its place, and none is told twice.
//! - **A record of how far that does not read is left as it is**, and no report is made until it does: told from the beginning again it would
//!   be told twice.
//! - What the person was shown is the page's to write, in a file of its own.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::ai::chat::{AiSession, Part};
use neue_core::ai::crew::{crew_fold, crew_log, crew_review};
use neue_core::ai::goal::record as goal;
use neue_core::ai::memory::ai_memory::safe_id;
use neue_core::ai::proposals::proposals;
use neue_core::ai::questions::tray;
use neue_core::ai::report::night::own::{self, Own, Reach};
use neue_core::ai::report::night::report::{self as night, Report};
use neue_core::ai::report::night::taking::{self, Campaign, Crew, Here, Records};
use neue_core::ai::swarm::keep::keep_journal;
use neue_core::ai::swarm::{campaign, campaign_log, swarm_paths};
use neue_core::json::Element;

use crate::crews::running::Crews;
use crate::remote::{Files, kept, unknown};

/// How long between two looks for a morning that came, where no run's end asks for one sooner.
const AGAIN: Duration = Duration::from_mins(10);
/// How long after an end the look is: what it wrote last is on the disk by then, and ends that come together are one.
const SETTLES: Duration = Duration::from_secs(5);
/// The most days of traces that are read. No more are kept.
const DAYS: usize = 15;
const DAY_MS: i64 = 24 * 3_600_000;
/// What the conversations of a campaign's units begin with; the campaign tells of them.
const UNITS: &str = "swarm-";

/// What the reports ask of the app, from a thread of their own.
pub trait About: Send + Sync {
    /// Each deck of the library's, by its id, with its print; none while that cannot be said, and nothing is made then.
    fn decks(&self) -> Option<Vec<(String, String)>>;
    /// This device's name.
    fn device(&self) -> String;
    /// The latest morning there was at `now`: when a campaign that goes on has its day told.
    fn morning(&self, now: i64) -> i64;
    /// New reports are there.
    fn made(&self, reports: &[Report]);
}

struct Shared {
    crews: Crews,
    about: Arc<dyn About>,
    /// One look at a time.
    turn: Mutex<()>,
    /// A run ended since the last look.
    ended: Mutex<bool>,
    bell: Condvar,
    begun: AtomicBool,
    /// What was last said to be wrong, so that it is said once.
    said: Mutex<String>,
}

/// The reports of this device's nights.
#[derive(Clone)]
pub struct Nights(Arc<Shared>);

impl fmt::Debug for Nights {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Nights").finish_non_exhaustive()
    }
}

fn held<T: ?Sized>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A file that is there and reads as `read` has it; none for one that is there and does not. One that is not there is `nothing`.
fn as_it_is<T>(files: &dyn Files, path: &str, nothing: T, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    match kept(files, path) {
        Ok(Some(text)) => read(&text),
        Ok(None) => Some(nothing),
        Err(_) => None,
    }
}

/// The plan `session` last set out; an empty one where it set out none.
fn plan(session: &AiSession) -> Vec<String> {
    let calls = session.turns.iter().rev().flat_map(|turn| turn.parts.iter().rev());
    let sets = |part: &Part| {
        let Part::ToolUse(call) = part else { return None };
        if call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name) != "todo_write" {
            return None;
        }
        let Some(Element::Array(items)) = call.input.get("items") else { return None };
        Some(items.iter().filter_map(|item| item.content().map(str::to_string)).collect())
    };
    calls.into_iter().find_map(sets).unwrap_or_default()
}

impl Nights {
    /// Those of what `crews` leaves behind.
    #[must_use]
    pub fn new(crews: Crews, about: Arc<dyn About>) -> Self {
        Self(Arc::new(Shared {
            crews,
            about,
            turn: Mutex::default(),
            ended: Mutex::default(),
            bell: Condvar::new(),
            begun: AtomicBool::new(false),
            said: Mutex::default(),
        }))
    }

    /// From now on a report is made at every end, and once a morning, while Ai is on. Once a run of the app.
    pub fn start(&self) {
        if self.0.begun.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = Arc::downgrade(&self.0);
        let looks = thread::Builder::new().name("neue-nights".into()).spawn(move || {
            let mut last = i64::MIN;
            while let Some(shared) = shared.upgrade() {
                let nights = Self(shared);
                let now = nights.now();
                // As the app opens, once something ended, and at a morning: nothing is read for the minutes between.
                let ended = std::mem::take(&mut *held(&nights.0.ended));
                let due = ended || last == i64::MIN || last < nights.0.about.morning(now);
                if due && nights.0.crews.desk().0.prefs().enabled {
                    nights.looks();
                    last = now;
                }
                let bell = held(&nights.0.ended);
                let waits = nights.0.bell.wait_timeout_while(bell, AGAIN, |ended| !*ended);
                let rang = *waits.unwrap_or_else(PoisonError::into_inner).0;
                drop(nights);
                if rang {
                    thread::sleep(SETTLES);
                }
            }
        });
        if let Err(why) = looks {
            self.event(&format!("nights: no report is made in this run: {why}"));
        }
    }

    /// A run ended, was paused or was taken up: there may be a report to make.
    pub fn ended(&self) {
        *held(&self.0.ended) = true;
        self.0.bell.notify_all();
    }

    fn now(&self) -> i64 {
        self.0.crews.traces().clock().now()
    }

    fn event(&self, words: &str) {
        self.0.crews.desk().0.event(words);
    }

    /// [`Self::look`], and what was wrong with it said once in the log.
    fn looks(&self) {
        let wrong = match self.look() {
            Ok(made) => {
                if !made.is_empty() {
                    self.event(&format!("nights: {} made", made.len()));
                    self.0.about.made(&made);
                }
                String::new()
            }
            Err(why) => why,
        };
        let mut said = held(&self.0.said);
        if *said != wrong && !wrong.is_empty() {
            self.event(&format!("nights: no report was made: {wrong}"));
        }
        *said = wrong;
    }

    /// Every report that is due made, and those that had their time taken away: what was made.
    ///
    /// # Errors
    ///
    /// None could be, and why: the library cannot be asked, how far they were told does not read, or the disk took nothing.
    pub fn look(&self) -> Result<Vec<Report>, String> {
        let _turn = held(&self.0.turn);
        let files = &**self.0.crews.desk().1;
        let now = self.now();
        let decks = self.0.about.decks().ok_or("the library could not be asked")?;
        let mut own = if let Some(text) = kept(files, own::PATH)? {
            own::read(&text).ok_or_else(|| unknown(own::PATH))?
        } else {
            // What ended before now is history.
            let first = Own { since: now, ..Own::default() };
            keep(files, &first)?;
            first
        };
        if let Some(owed) = own.owed.clone() {
            files.write(&owed.path, Some(&owed.text))?;
            own = own.paid();
            keep(files, &own)?;
        }
        let there = |deck: &str| deck.is_empty() || decks.iter().any(|(id, _)| id == deck);
        let gone: Vec<String> = own.decks.0.iter().map(|(deck, _)| deck.clone()).filter(|deck| !there(deck)).collect();
        if !gone.is_empty() {
            own = gone.iter().fold(own, |own, deck| own.without(deck));
            keep(files, &own)?;
        }
        own = forget_old(files, own, now)?;
        let mut all = self.gathered(decks.clone());
        let morning = self.0.about.morning(now);
        let due: Vec<(String, i64)> =
            taking::due(&all, &own, morning).into_iter().filter(|(deck, _)| there(deck)).collect();
        let from = due.iter().map(|(deck, begun)| own.reach(deck).map_or(*begun, |r| r.to)).min();
        let Some(from) = from else { return Ok(Vec::new()) };
        let days = usize::try_from(now.saturating_sub(from) / DAY_MS).unwrap_or(0).saturating_add(2).min(DAYS);
        all.traces = self.0.crews.traces().read_known(days).ok();
        let (on, name) = (self.0.crews.schedules().desk()?, self.0.about.device());
        let mut made = Vec::new();
        for (deck, begun) in due {
            let here = Here { on: &on, name: &name, now, begun };
            let (report, reach): (Report, Reach) = taking::take(&all, &deck, own.reach(&deck), &here);
            let text = night::encode(&report).map_err(|why| why.what)?;
            let next = own.wrote(&report, &text, reach);
            keep(files, &next)?;
            files.write(&report.path(), Some(&text))?;
            own = next.paid();
            keep(files, &own)?;
            made.push(report);
        }
        Ok(made)
    }

    /// Every record as it stands now, but for the traces: what a page asks what a report says of ([`taking::now`]). It reads many files.
    #[must_use]
    pub fn records(&self) -> Records {
        self.gathered(self.0.about.decks().unwrap_or_default())
    }

    fn gathered(&self, prints: Vec<(String, String)>) -> Records {
        let files = &**self.0.crews.desk().1;
        let mut folders = files.list(crew_log::FOLDER);
        folders.retain(|name| !name.starts_with(UNITS));
        folders.sort();
        let of_deck = |folder: &str, path: &dyn Fn(&str) -> String| -> Vec<String> {
            let names = files.list(folder);
            let there = |deck: &str| names.iter().any(|name| path(deck) == format!("{folder}/{name}"));
            // What belongs to no deck, and each deck of the library's; a file of a deck that is gone is nobody's.
            std::iter::once(String::new()).chain(prints.iter().map(|(id, _)| id.clone())).filter(|d| there(d)).collect()
        };
        let trays = of_deck(tray::FOLDER, &tray::path).into_iter().map(|deck| {
            let read = as_it_is(files, &tray::path(&deck), tray::Tray::of(&deck), tray::read);
            (deck, read)
        });
        let books = of_deck(proposals::FOLDER, &proposals::path).into_iter().map(|deck| {
            let read = as_it_is(files, &proposals::path(&deck), proposals::decode(None), proposals::read_book);
            (deck, read)
        });
        let goals = of_deck(goal::FOLDER, &goal::path).into_iter().map(|deck| {
            let read = as_it_is(files, &goal::path(&deck), goal::GoalBook::new(&deck), goal::read);
            (deck, read)
        });
        Records {
            trays: trays.collect(),
            proposals: books.collect(),
            goals: goals.collect(),
            crews: folders.iter().filter_map(|folder| self.crew(files, folder)).collect(),
            campaigns: files.list(swarm_paths::ROOT).iter().filter_map(|id| campaign_of(files, id)).collect(),
            traces: None,
            prints,
        }
    }

    /// The crews of the conversation whose folder is `folder`; none where it holds none.
    fn crew(&self, files: &dyn Files, folder: &str) -> Option<Crew> {
        let at = format!("{}/{folder}", crew_log::FOLDER);
        let mut logs: Vec<(i64, String)> =
            files.list(&at).into_iter().filter_map(|name| Some((began(&name)?, name))).collect();
        logs.sort();
        let read = |name: &str| as_it_is(files, &format!("{at}/{name}"), Vec::new(), |text| Some(crew_log::read(text)));
        let logs: Vec<_> =
            logs.into_iter().map(|(_, name)| (read(&name), name)).map(|(log, name)| (name, log)).collect();
        let writes = as_it_is(files, &crew_review::path(folder), Vec::new(), |t| crew_review::readable(Some(t)));
        if logs.is_empty() && writes.as_ref().is_some_and(Vec::is_empty) {
            return None;
        }
        // Its conversation is asked for its plan only where there is a part of the person's that the plan would have.
        let last = logs.last().and_then(|(_, log)| log.as_deref()).unwrap_or_default();
        let parts = crew_fold::fold(last, true).profile.is_some_and(|p| !p.parts.is_empty());
        let plan = if parts { self.0.crews.desk().0.session(folder).as_ref().map(plan) } else { Some(Vec::new()) };
        Some(Crew { conversation: folder.to_string(), logs, live: self.0.crews.goes_on(folder), writes, plan })
    }
}

/// `own` without the reports of this device's that had their time, each taken away where it is still as it was written.
fn forget_old(files: &dyn Files, own: Own, now: i64) -> Result<Own, String> {
    let old: Vec<String> = own.old(now).map(|w| w.path.clone()).collect();
    if old.is_empty() {
        return Ok(own);
    }
    for path in &old {
        if files.read(path).is_some_and(|text| own.is_mine(path, &text)) {
            files.write(path, None)?;
        }
    }
    let own = old.iter().fold(own, |own, path| own.let_go(path));
    keep(files, &own)?;
    Ok(own)
}

fn keep(files: &dyn Files, own: &Own) -> Result<(), String> {
    files.write(own::PATH, Some(&own::encode(own).map_err(|why| why.what)?))
}

/// When the crew whose log is `name` began, by that name; none for any other file.
fn began(name: &str) -> Option<i64> {
    name.strip_prefix("log-")?.strip_suffix(".jsonl")?.parse().ok()
}

fn campaign_of(files: &dyn Files, folder: &str) -> Option<Campaign> {
    if files.is_none(&swarm_paths::log(folder)) {
        return None;
    }
    let journal =
        as_it_is(files, &swarm_paths::journal(folder), Vec::new(), |text| Some(keep_journal::read(Some(text))));
    let made = files.read(&swarm_paths::campaign(folder)).and_then(|text| campaign::read(Some(&text)));
    // Where what it is does not read, what it decided still says which deck it is for.
    let decided = || journal.iter().flatten().map(|e| e.deck.clone()).find(|deck| !deck.is_empty());
    let deck = made.map(|c| c.deck).or_else(decided).unwrap_or_default();
    let log = as_it_is(files, &swarm_paths::log(folder), Vec::new(), |text| Some(campaign_log::read(Some(text))));
    Some(Campaign { id: folder.to_string(), deck, log, journal })
}

/// The reports there are for `decks`, and for what belongs to none: each file under Ai's folder with what it holds. What does not read, or is not the
/// one whose place it is in, is none, and is counted.
#[must_use]
pub fn reports(files: &dyn Files, decks: &[String]) -> (Vec<(String, String, Report)>, usize) {
    let (mut out, mut unread) = (Vec::new(), 0);
    let folders: Vec<String> =
        std::iter::once(String::new()).chain(decks.iter().cloned()).map(|d| night::dir(&d)).collect();
    let longest = u64::try_from(night::LONGEST).unwrap_or(u64::MAX);
    for folder in folders {
        for name in files.list(&folder) {
            let path = format!("{folder}/{name}");
            if name.strip_suffix(".json").is_none_or(|id| safe_id(id) != id) {
                continue;
            }
            let text = files.size(&path).filter(|n| *n <= longest).and_then(|_| files.read(&path));
            match text.and_then(|text| night::read(&path, &text).map(|report| (text, report))) {
                Some((text, report)) => out.push((path, text, report)),
                None => unread += 1,
            }
        }
    }
    out.sort_by(|a, b| a.2.to.cmp(&b.2.to).then_with(|| a.0.cmp(&b.0)));
    (out, unread)
}
