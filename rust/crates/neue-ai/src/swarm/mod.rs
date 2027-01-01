//! Heavy Swarm (`neue/ai/swarm`, Phase X), the desk's alone and built only while `AiPrefs.heavySwarm` is on: a standing study of
//! a deck and its field. Its units at work ([`unit`], [`study`]) and their drafts; the advisor's Keep ([`keeper`], [`judge`],
//! [`land`]): every draft through the code's gates first, then the advisor, then into the playbook through its own save, each
//! outcome one line of the journal; the person's reviews and the phone's ([`review`], [`feed`]); the campaigns ([`campaigns`],
//! [`tick`]), what they work on next ([`scheduler`]) and what they measure ([`measures`]).
//!
//! **A draft never enters the stores before Keep**: the table, the search, Teach Ai and sync read kept items only. What Heavy
//! Swarm asks of the app beside what its crews do goes through [`Home`].

pub mod campaigns;
pub mod chapters;
mod day;
pub mod feed;
pub mod files;
pub mod judge;
pub mod keeper;
mod land;
mod looks;
pub mod measures;
mod places;
pub mod review;
pub mod scheduler;
pub mod study;
mod tick;
pub mod unit;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use neue_core::ai::goal::record::GoalBook;
use neue_core::ai::lint::claim::Claim;
use neue_core::ai::memory::ai_memory;
use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::ai::playbook::playbook_edits;
use neue_core::ai::swarm::keep::draft::{self, Draft, OPEN};
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry};
use neue_core::ai::swarm::rate::counted::Counted;
use neue_core::ai::swarm::rate::parts::WebDeck;
use neue_core::ai::swarm::swarm_feed::SwarmFeed;
use neue_core::ai::swarm::swarm_paths;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_profile::DataRoot;

use crate::crews::hosted::Stopped;
use crate::crews::running::{App, Crews};
use crate::remote::{Files, kept};
use crate::sleep::Sleep;
use campaigns::Campaigns;
use looks::Looks;
pub use measures::{Series, Told as SeriesTold, Verdict as SeriesVerdict};
use unit::Unit;

/// `PREFIX`: the start of every unit's crew conversation: what the host knows a swarm's writes by.
pub const PREFIX: &str = "swarm-";
/// `HAND`: the start of a hand campaign's id: a unit started at the desk by hand, with a log and no campaign file.
pub const HAND: &str = "desk-";
/// `DRAFTED`: the writes a unit makes that become drafts; every other write of a unit's crew is refused by the host.
pub const DRAFTED: [&str; 3] = ["playbook_write", "playbook_check", "reader_guide"];
/// `ORPHAN`: said when a unit's crew writes with no unit at work: a campaign stopped, an app restarted.
pub const ORPHAN: &str = "This Heavy Swarm unit's campaign is not running here: nothing is written.";

pub(crate) fn held<T: ?Sized>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A moment as this desk's calendar has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    /// The day, `2099-01-31`.
    pub day: String,
    /// The hour, 0 to 23.
    pub hour: i32,
    /// The ISO week, `2099-W05`.
    pub week: String,
    /// The moment in words, as the app's lists say one: `31 Jan 2099, 07:05`.
    pub words: String,
}

impl Local {
    /// The moment `at`, where the clocks stand `ahead` milliseconds ahead of UTC then.
    #[must_use]
    pub fn of(at: i64, ahead: i64) -> Self {
        let here = at.saturating_add(ahead);
        let days = here.div_euclid(86_400_000);
        let (year, month, day) = civil(days);
        // A week is its Thursday's year's.
        let weekday = (days + 3).rem_euclid(7);
        let thursday = days - weekday + 3;
        let (of_year, _, _) = civil(thursday);
        let first = days_to(of_year);
        let hour = i32::try_from(here.rem_euclid(86_400_000) / 3_600_000).unwrap_or(0);
        let minute = here.rem_euclid(3_600_000) / 60_000;
        let of_month = usize::try_from(month - 1).ok().and_then(|m| MONTHS.get(m)).copied().unwrap_or_default();
        Self {
            day: format!("{year:04}-{month:02}-{day:02}"),
            hour,
            words: format!("{day} {of_month} {year}, {hour:02}:{minute:02}"),
            week: format!("{of_year}-W{:02}", (thursday - first) / 7 + 1),
        }
    }
}

/// A day counted from 1970 as a year, a month and a day.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

/// The first of January of `year`, counted from 1970.
fn days_to(year: i64) -> i64 {
    let y = year - 1;
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) - 719_162
}

/// What the app's own check of a playbook's lines came to (`AiLearn.check`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Checked {
    /// Why it did not run: the engine busy, the deck changed while it ran; none when it did, each line's check written.
    pub refused: Option<String>,
}

/// What Heavy Swarm asks of the app. Any of it is called from any thread.
pub trait Home: Send + Sync {
    /// `AiLearn.check(deck, lines)`: those lines run on the engine, each one's check written into the playbook.
    fn check(&self, deck: &str, lines: &[String]) -> Checked;
    /// Those decisions and rulings measured by the app's own search and engine, each one's record kept: what a Keep of one is held to.
    fn prove(&self, deck: &str, ids: &[String]) -> Checked;
    /// `h.mapper.running != null`.
    fn engine_busy(&self) -> bool;
    /// `exams.sitsOn(deck)`: whether a sitting of the deck's exam runs now.
    fn sitting(&self, deck: &str) -> bool;
    /// Whether `reference` names a `DuelingBook` replay a course of the deck's holds out (`ReplayExam.heldFor`).
    fn held_out(&self, deck: &str, reference: &str) -> bool;
    /// The decks of the web that holds `deck`, each by its name and share.
    fn web(&self, deck: &str) -> Vec<WebDeck>;
    /// What the app has counted of how `deck` is played: its openings, the person's judged decisions and their games.
    fn counted(&self, deck: &str) -> Counted {
        let _ = deck;
        Counted::default()
    }
    /// The goals of `deck`, and those asked for on this device by their ids, each in the words of then; none where they cannot be read.
    fn goals(&self, deck: &str) -> Option<(GoalBook, BTreeMap<String, String>)> {
        let _ = deck;
        None
    }
    /// `deckNames[deck]`.
    fn deck_name(&self, deck: &str) -> Option<String>;
    /// `deckIsGone(deck)`: whether the library has no such deck; one that cannot be read is not taken for gone.
    fn deck_is_gone(&self, deck: &str) -> bool {
        let _ = deck;
        false
    }
    /// The print of `deck` as it is saved now (`Ledger.fingerprint`); empty where it cannot be read.
    fn deck_print(&self, deck: &str) -> String;
    /// A card by its name: its own, and its text.
    fn card(&self, name: &str) -> Option<(String, String)>;
    /// `deckOf(id)`: a deck as it is kept: the builder's while it is open there, else the library's.
    fn deck(&self, id: &str) -> Option<Deck> {
        let _ = id;
        None
    }
    /// Every card there is (`h.builder.index`).
    fn cards(&self) -> Arc<CardIndex> {
        Arc::default()
    }
    /// What the deck's rules (`ai/lint`) say of a draft's entries, by their ids; none where they do not read, or nobody can say.
    fn ruled(&self, deck: &str, entries: &[(String, Claim)]) -> Option<Vec<(String, Vec<String>)>> {
        let _ = (deck, entries);
        Some(Vec::new())
    }
    /// The draft `came` names is settled, and its rules refused some of it: that is kept with them, each by where it would stand.
    fn rules_refused(&self, deck: &str, entries: &[(String, Claim)], came: &str) {
        let _ = (deck, entries, came);
    }
    /// The person kept what only the deck's rules refused: those rules stop.
    fn rules_outvoted(&self, deck: &str, entries: &[(String, Claim)]) {
        let _ = (deck, entries);
    }
    /// The deck's rules as a unit is told them before it writes; nothing where there are none.
    fn rules_told(&self, deck: &str) -> String {
        let _ = deck;
        String::new()
    }
    /// `AiLearn.keep(deck, listOf(draft))`: the person's own correction kept in the playbook: the answer in words.
    fn correct(&self, deck: &str, draft: &playbook_edits::Draft) -> String;
    /// `BookLocks.with(deck)`: `step` run while nothing else writes the deck's guide book.
    fn with_book(&self, deck: &str, step: &mut dyn FnMut());
    /// `bookChanged()`: a guide book is another.
    fn book_changed(&self);
    /// This desk's calendar at `at` ([`Local::of`]).
    fn local(&self, at: i64) -> Local;
    /// The paired series the gates are asked by (`h.playbookSeries`); none where there is none.
    fn series(&self) -> Option<Arc<dyn Series>>;
    /// `KeepAwake.hold()`: why the computer could not be held awake, or none.
    fn hold_awake(&self) -> Option<String>;
    /// `KeepAwake.release()`.
    fn release_awake(&self);
    /// `LoginStart.set(on)`: why the app could not be started at login, or none.
    fn login_start(&self, on: bool) -> Option<String>;
    /// `swarmLoginStart` kept as `on`.
    fn login_start_is(&self, on: bool);
    /// `DiagnosticLog.note("heavy-swarm", words)`.
    fn note(&self, words: &str);
    /// `h.neue.note = Note(words)`: a quiet note to the person.
    fn tells(&self, words: &str);
    /// What is shown of Heavy Swarm is another.
    fn changed(&self);
    /// A test's seam: how long a campaign's loop rests between two steps.
    fn tick_ms(&self) -> i64 {
        campaigns::TICK_MS
    }
    /// A test's seam: called in moments another hand could fall into, for the test to hold them open.
    fn moment(&self, _: Moment) {}
}

/// The moments a test can hold open ([`Home::moment`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// A unit is in its campaign's log as begun, and has no crew yet.
    UnitStarts,
    /// The last look of the loop over waiting drafts found none, and it has not ended.
    HandLoopEnds,
    /// What an app that ended left under way was read, and is about to be queued again.
    LoopBegins,
    /// No campaign was seen to run, and the computer is still held awake.
    NoneRuns,
    /// A unit was begun, and nothing of it is at work yet.
    UnitBegins,
    /// A unit's crew has ended and its lane is free, and its end is not written yet.
    UnitEnds,
}

/// Heavy Swarm, for the app's life.
#[derive(Clone)]
pub struct Swarms(pub(crate) Arc<Of>);

pub(crate) struct Of {
    pub crews: Crews,
    pub sleep: Sleep,
    pub app: Arc<dyn App>,
    pub home: Arc<dyn Home>,
    pub files: Arc<dyn Files>,
    pub root: DataRoot,
    /// `crews.here`.
    pub here: bool,
    /// The units at work, by their crews' conversations.
    pub units: Mutex<BTreeMap<String, Arc<Unit>>>,
    /// One writer of a journal or a draft at a time.
    pub writing: Mutex<()>,
    /// One draft judged at a time: a Keep is a write to the stores.
    pub judging: Turnstile,
    /// Raised by each draft saved: what [`Swarms::drafts_of`] read is read again after it.
    pub drafts_at: AtomicU64,
    pub drafts_read: Mutex<BTreeMap<String, (u64, Vec<Draft>)>>,
    /// The loop that tries the hand's drafts that wait again.
    pub hand_waits: Looks,
    /// Ends every loop and unit when it is let go of.
    pub closing: Stop,
    pub feed: Mutex<Option<SwarmFeed>>,
    pub reading: AtomicBool,
    pub last_unit: Mutex<String>,
    /// The decks deleted since the app opened: a unit that was at work there as it went has its draft judged by nobody (B1320).
    pub gone: Mutex<BTreeSet<String>>,
    pub campaigns: Campaigns,
}

impl std::fmt::Debug for Swarms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Swarms")
    }
}

/// One at a time, each to be told to stop while it waits.
#[derive(Debug, Default)]
pub(crate) struct Turnstile {
    busy: Mutex<bool>,
    bell: Condvar,
}

/// A turn, over when it is let go of.
pub(crate) struct Turn<'a>(&'a Turnstile);

impl Turnstile {
    pub fn enter(&self, stop: &Stop) -> Result<Turn<'_>, Stopped> {
        let mut busy = held(&self.busy);
        while *busy {
            if stop.stopped() {
                return Err(Stopped);
            }
            // A stop does not ring this bell, so it is looked at now and then, by those that wait alone.
            let waited = self.bell.wait_timeout(busy, Duration::from_millis(100));
            busy = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        *busy = true;
        Ok(Turn(self))
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *held(&self.0.busy) = false;
        self.0.bell.notify_one();
    }
}

impl Swarms {
    /// The desk's own, over the data folder `root`: nothing runs until the person starts it, or [`Self::restore`] takes up what
    /// was running.
    #[must_use]
    pub fn new(crews: Crews, sleep: Sleep, home: Arc<dyn Home>, root: DataRoot, here: bool) -> Self {
        let (app, files, _) = crews.desk();
        let (app, files) = (app.clone(), files.clone());
        let of = Arc::new_cyclic(|me: &Weak<Of>| {
            // What a unit reads from outside is on its draft as it happens, not only at its end.
            let units = me.clone();
            crews.reviews().outside().on_taint(Box::new(move |conversation, sources| {
                if let Some(of) = units.upgrade() {
                    let unit = held(&of.units).get(conversation).cloned();
                    if let Some(unit) = unit {
                        unit.outside(sources);
                    }
                }
            }));
            Of {
                crews,
                sleep,
                app,
                home,
                files,
                root,
                here,
                units: Mutex::default(),
                writing: Mutex::default(),
                judging: Turnstile::default(),
                drafts_at: AtomicU64::new(0),
                drafts_read: Mutex::default(),
                hand_waits: Looks::default(),
                closing: Stop::new(),
                feed: Mutex::default(),
                reading: AtomicBool::new(false),
                last_unit: Mutex::default(),
                gone: Mutex::default(),
                campaigns: Campaigns::default(),
            }
        });
        Self(of)
    }

    pub(crate) fn now(&self) -> i64 {
        self.0.crews.desk().2.clock().now()
    }

    /// `on()`: whether it may act now: its switch and Ai's, read at every step.
    pub(crate) fn on(&self) -> bool {
        let prefs = self.0.app.prefs();
        prefs.heavy_swarm && prefs.enabled
    }

    /// `units.size`: how many units are at work.
    #[must_use]
    pub fn at_work(&self) -> usize {
        held(&self.0.units).len()
    }

    /// `unitOf(conversation)`: the unit at work in a crew's conversation.
    #[must_use]
    pub fn unit_of(&self, conversation: &str) -> Option<Arc<Unit>> {
        held(&self.0.units).get(conversation).cloned()
    }

    /// `lastUnit`: what the last unit started by hand came to, in words.
    #[must_use]
    pub fn last_unit(&self) -> String {
        held(&self.0.last_unit).clone()
    }

    /// `playbookStored(deck)`: the playbook as it is kept; none when it cannot be read.
    pub(crate) fn stored(&self, deck: &str) -> Option<Playbook> {
        // One that is there and does not read is not a new one: a Keep would write that over it.
        playbook::read(kept(&*self.0.files, &playbook::path(deck)).ok()?.as_deref(), deck)
    }

    pub(crate) fn connections(&self) -> Vec<AiConnection> {
        self.0.app.prefs().connections
    }

    // ---- the desk's own files ----

    /// `drafts(campaign)`: read from the disk, the oldest first.
    #[must_use]
    pub fn drafts(&self, campaign: &str) -> Vec<Draft> {
        let folder = swarm_paths::drafts(campaign);
        let mut names = self.0.files.list(&folder);
        names.retain(|name| name.strip_suffix(".json").is_some());
        let read = |name: &String| draft::read(self.0.files.read(&format!("{folder}/{name}")).as_deref());
        let mut out: Vec<Draft> = names.iter().filter_map(read).collect();
        out.sort_by_key(|d| d.at);
        out
    }

    /// `draftsOf(campaign)`: the same, read again only when a draft was saved since.
    #[must_use]
    pub fn drafts_of(&self, campaign: &str) -> Vec<Draft> {
        let at = self.0.drafts_at.load(Ordering::SeqCst);
        if let Some((read, drafts)) = held(&self.0.drafts_read).get(campaign)
            && *read == at
        {
            return drafts.clone();
        }
        let drafts = self.drafts(campaign);
        held(&self.0.drafts_read).insert(campaign.to_string(), (at, drafts.clone()));
        drafts
    }

    /// `draft(campaign, id)`.
    #[must_use]
    pub fn draft(&self, campaign: &str, id: &str) -> Option<Draft> {
        draft::read(self.0.files.read(&swarm_paths::draft(campaign, id)).as_deref())
    }

    /// `saveDraft(d)`. An open draft never replaces a settled one: a unit queued again after a restart, or a call still in
    /// flight, cannot write over a draft that waits, or was kept, held or refused.
    ///
    /// # Errors
    ///
    /// It was not written, or the one there does not read.
    pub(crate) fn save_draft(&self, d: &Draft) -> Result<(), String> {
        let done = {
            let _writing = held(&self.0.writing);
            let path = swarm_paths::draft(&d.campaign, &d.id);
            let there = kept(&*self.0.files, &path)?;
            if d.state == OPEN && draft::read(there.as_deref()).is_some_and(|there| there.state != OPEN) {
                return Ok(());
            }
            draft::write(d).map_err(|why| why.what).and_then(|text| self.0.files.write(&path, Some(&text)))
        };
        self.0.drafts_at.fetch_add(1, Ordering::SeqCst);
        self.0.home.changed();
        done
    }

    /// The person starts something on `deck`: it is there again.
    pub(super) fn found(&self, deck: &str) {
        held(&self.0.gone).remove(deck);
    }

    /// `dropWaiting(deck)`: what still waits of the deck's drafts waits no more, and asks no advisor.
    pub(super) fn drop_waiting(&self, deck: &str) {
        let drafts = self.campaign_ids().into_iter().flat_map(|id| self.drafts(&id));
        for d in
            drafts.filter(|d| d.deck == deck && [draft::WAITING, draft::AWAITING_KEEPER].contains(&d.state.as_str()))
        {
            self.say_unwritten(self.save_draft(&Draft { state: draft::UNDONE.to_string(), ..d }));
        }
    }

    /// Whether a draft is past its unit: waiting for the advisor, or decided.
    pub(crate) fn settled(&self, campaign: &str, id: &str) -> bool {
        self.draft(campaign, id).is_some_and(|d| d.state != OPEN)
    }

    /// What could not be written down, where nothing that follows rests on it: said in the diagnostic log.
    pub(super) fn say_unwritten<T>(&self, done: Result<T, String>) {
        if let Err(why) = done {
            self.0.home.note(&why);
        }
    }

    /// The journal, for what decides by it: one that is there and does not read is never taken for an empty one.
    pub(super) fn journal_known(&self, campaign: &str) -> Result<Vec<JournalEntry>, String> {
        Ok(keep_journal::read(kept(&*self.0.files, &swarm_paths::journal(campaign))?.as_deref()))
    }

    /// `journal(campaign)`: as it is shown.
    #[must_use]
    pub fn journal(&self, campaign: &str) -> Vec<JournalEntry> {
        keep_journal::read(self.0.files.read(&swarm_paths::journal(campaign)).as_deref())
    }

    /// `journalNow(campaign, e)`: numbered after the journal as it is now and added to it, under one lock: no two share a number.
    ///
    /// # Errors
    ///
    /// It is not in the journal: nothing that rests on it may follow.
    pub(crate) fn journal_now(&self, campaign: &str, e: JournalEntry) -> Result<JournalEntry, String> {
        let entry = {
            let _writing = held(&self.0.writing);
            let n = keep_journal::next(&self.journal_known(campaign)?);
            let entry = JournalEntry { n, at: self.now(), ..e };
            let line = keep_journal::line(&entry).map_err(|why| why.what)?;
            self.0.files.append_line(&swarm_paths::journal(campaign), &line)?;
            entry
        };
        self.0.home.changed();
        Ok(entry)
    }

    /// `campaignIds()`: every campaign with a folder on this desk.
    #[must_use]
    pub fn campaign_ids(&self) -> Vec<String> {
        let mut out = self.0.files.list(swarm_paths::ROOT);
        out.retain(|name| self.0.files.is_folder(&format!("{}/{name}", swarm_paths::ROOT)));
        out.sort();
        out
    }

    /// `handCampaign(deck)`: the campaign a unit started by hand at the desk belongs to, one a deck.
    #[must_use]
    pub fn hand_campaign(deck: &str) -> String {
        format!("{HAND}{}", ai_memory::safe_id(deck))
    }
}
