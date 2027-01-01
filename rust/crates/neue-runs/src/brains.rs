//! Sleep and Heavy Swarm over this window: what they ask of the app ([`sleep::Home`], [`swarm::Home`]), and what the page asks
//! of them ([`Sleeps`], [`Campaigns`]).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use neue_ai::sleep::batches::{self, Batches};
use neue_ai::sleep::{self, Learning, Sleep};
use neue_ai::swarm::review::Said;
use neue_ai::swarm::unit::RanCheck;
use neue_ai::swarm::{self, Checked, Local, Swarms};
use neue_core::ai::brain::brain_checks::BrainCheck;
use neue_core::ai::brain::sleep::sleep::SleepRecord;
use neue_core::ai::evidence::evidence::Source;
use neue_core::ai::goal::record::GoalBook;
use neue_core::ai::lint::claim::Claim;
use neue_core::ai::playbook::playbook::{Check, Play, Playbook};
use neue_core::ai::playbook::playbook_edits;
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::day_stop::DayStop;
use neue_core::ai::swarm::keep::keep_journal::{DESK, JournalOutcome, OPERATOR};
use neue_core::ai::swarm::rate::counted::Counted;
use neue_core::ai::swarm::rate::parts::WebDeck;
use neue_core::ai::swarm::swarm_paths;
use neue_core::duel::matches::series::player_series::Verdict;
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_host::awake::KeepAwake;
use neue_net::live::Stop;
use neue_pages::ai::crews::{Beat, Campaigns, Sleeps, Wish, Wishes};
use neue_pages::ai::playbook_series;
use neue_pages::ai::setup::secret_name;
use neue_pages::brain_work;
use neue_pages::goals;
use neue_pages::lint;
use neue_pages::mapper;
use neue_pages::reader::shelf;
use neue_pages::shell::BookLock;
use neue_pages::tools::Until;
use neue_pages::tools::crews::Unit;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::{HoldsAwake, StartsAtLogin, event};

/// What a campaign holds this computer awake for, as the system shows it.
const AWAKE: &str = "A Heavy Swarm campaign is running";

/// What Sleep and Heavy Swarm ask of the app, from threads of their own.
pub struct Brains {
    pub wishes: Wishes,
    pub beat: Beat,
    pub root: DataRoot,
    pub secrets: Secrets,
    pub books: BookLock,
    pub zone: fn(i64) -> i64,
    /// A phone's way to stay alive out of sight.
    phone: Option<HoldsAwake>,
    /// How the app is started with this computer; a phone has none.
    login: Option<StartsAtLogin>,
    learns: super::learning::Learning,
    awake: Mutex<KeepAwake>,
}

/// What only where the app runs can say: its clock's zone, how a phone stays alive, how a computer starts the app at login.
pub type Kept = (fn(i64) -> i64, Option<HoldsAwake>, Option<StartsAtLogin>);

impl Brains {
    pub fn new(
        (wishes, beat): (Wishes, Beat),
        root: DataRoot,
        secrets: Secrets,
        books: BookLock,
        (zone, phone, login): Kept,
        learns: super::learning::Learning,
    ) -> Self {
        Self { wishes, beat, root, secrets, books, zone, phone, login, learns, awake: Mutex::default() }
    }

    fn awake(&self) -> std::sync::MutexGuard<'_, KeepAwake> {
        self.awake.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl sleep::Home for Brains {
    fn brain(&self, deck: &str) -> Option<sleep::Brain> {
        let brain_work::Brain { book, guide, ledger, checks, items } = brain_work::read(&self.wishes, deck)?;
        Some(sleep::Brain { book, guide, ledger, checks, items })
    }

    fn open_print(&self, deck: &str) -> String {
        brain_work::open_print(&self.wishes, deck)
    }

    fn measure(&self, deck: &str, stale: &[Play]) -> Vec<BrainCheck> {
        brain_work::measure(&self.wishes, deck, stale)
    }

    fn has_cards(&self) -> bool {
        !brain_work::cards(&self.wishes).cards().is_empty()
    }

    fn learning(&self, deck: &str) -> Option<Learning> {
        if self.learns.studies_on(deck) {
            return Some(Learning::Course);
        }
        brain_work::tuning(&self.wishes, deck).then_some(Learning::Tuning)
    }

    fn save(&self, was: &Playbook, book: &Playbook) -> Result<bool, String> {
        brain_work::save(&self.wishes, &self.root, was, book)
    }

    fn batches(&self, connection: &AiConnection, stop: &Stop) -> Option<Box<dyn Batches>> {
        let key = self.secrets.look(&secret_name(&connection.id)).ok()?.filter(|key| !kotlin::is_blank(key));
        batches::of(connection, key.as_deref(), stop)
    }

    /// Only a phone stops an app nobody looks at.
    fn awake(&self, words: Option<(&str, &str)>) {
        if let Some(holds) = self.phone {
            holds("sleep", words);
        }
    }
}

/// The playbook's series as Heavy Swarm's gates ask for it ([`playbook_series`]): what it is made from is the window's to give,
/// so each is asked from another thread than its own.
struct Paired(Wishes);

impl swarm::Series for Paired {
    fn plan(&self, deck: &str) -> Option<Vec<i64>> {
        let deck = deck.to_string();
        // Taken there, and planned here: it reads the written effects.
        self.0.does(move |app| playbook_series::to_plan(app, &deck))??.seeds()
    }

    fn print(&self, deck: &str) -> Option<String> {
        let deck = deck.to_string();
        self.0.does(move |app| playbook_series::print_of(app, &deck))?
    }

    fn running(&self) -> bool {
        // A window that has closed plays nothing more, and nothing is to be begun on it.
        self.0.does(|app| playbook_series::plays(app)).unwrap_or(true)
    }

    fn start(&self, deck: &str, seeds: &[i64], told: swarm::SeriesTold) -> Option<String> {
        let (deck, seeds) = (deck.to_string(), seeds.to_vec());
        let hears = Box::new(move |over: Option<(Verdict, String)>| {
            let of = |(v, print): (Verdict, String)| swarm::SeriesVerdict {
                pass: v.pass,
                p: Some(v.p),
                words: v.words,
                print,
            };
            told(over.map(of));
        });
        let begun = self.0.does(move |app| playbook_series::declared(app, &deck, seeds, hears));
        begun.unwrap_or_else(|| Some("the window has closed".to_string()))
    }

    fn stop_declared(&self) {
        self.0.make(Wish::Does(Box::new(playbook_series::stop_declared)));
    }
}

impl swarm::Home for Brains {
    fn check(&self, deck: &str, lines: &[String]) -> Checked {
        Checked { refused: brain_work::check(&self.wishes, deck, lines) }
    }

    fn prove(&self, deck: &str, ids: &[String]) -> Checked {
        Checked { refused: brain_work::prove(&self.wishes, deck, ids) }
    }

    fn counted(&self, deck: &str) -> Counted {
        brain_work::counted(&self.wishes, deck)
    }

    fn goals(&self, deck: &str) -> Option<(GoalBook, BTreeMap<String, String>)> {
        goals::asked_here(&self.wishes, deck)
    }

    fn engine_busy(&self) -> bool {
        // A window that has closed runs nothing, and is asked for nothing more.
        self.wishes.does(mapper::runs_now).unwrap_or(false)
    }

    fn sitting(&self, deck: &str) -> bool {
        self.learns.sits_on(deck)
    }

    fn held_out(&self, _: &str, reference: &str) -> bool {
        brain_work::held_out(&self.wishes, reference)
    }

    fn web(&self, deck: &str) -> Vec<WebDeck> {
        brain_work::web(&self.wishes, deck)
    }

    fn deck_name(&self, deck: &str) -> Option<String> {
        brain_work::deck_name(&self.wishes, deck)
    }

    fn deck_is_gone(&self, deck: &str) -> bool {
        brain_work::deck_is_gone(&self.wishes, deck)
    }

    fn deck_print(&self, deck: &str) -> String {
        brain_work::deck_print(&self.wishes, deck)
    }

    fn card(&self, name: &str) -> Option<(String, String)> {
        brain_work::card(&self.wishes, name)
    }

    fn deck(&self, id: &str) -> Option<Deck> {
        brain_work::deck(&self.wishes, id)
    }

    fn cards(&self) -> Arc<CardIndex> {
        brain_work::cards(&self.wishes)
    }

    fn ruled(&self, deck: &str, entries: &[(String, Claim)]) -> Option<Vec<(String, Vec<String>)>> {
        let (deck, entries) = (deck.to_string(), entries.to_vec());
        self.wishes.does(move |app| lint::of_draft(app, &deck, &entries))?
    }

    fn rules_refused(&self, deck: &str, entries: &[(String, Claim)], came: &str) {
        let (deck, entries, came) = (deck.to_string(), entries.to_vec(), came.to_string());
        self.wishes.does(move |app| lint::draft_settled(app, &deck, &entries, &came));
    }

    fn rules_outvoted(&self, deck: &str, entries: &[(String, Claim)]) {
        let (deck, entries) = (deck.to_string(), entries.to_vec());
        self.wishes.does(move |app| lint::person_kept(app, &deck, &entries));
    }

    fn rules_told(&self, deck: &str) -> String {
        let deck = deck.to_string();
        self.wishes.does(move |app| lint::told(app, &deck)).unwrap_or_default()
    }

    fn correct(&self, deck: &str, draft: &playbook_edits::Draft) -> String {
        brain_work::correct(&self.wishes, deck, draft)
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        self.books.with(step);
    }

    fn book_changed(&self) {
        self.wishes.make(Wish::Does(Box::new(shelf::changed)));
    }

    fn local(&self, at: i64) -> Local {
        Local::of(at, (self.zone)(at))
    }

    fn series(&self) -> Option<Arc<dyn swarm::Series>> {
        Some(Arc::new(Paired(self.wishes.clone())))
    }

    fn hold_awake(&self) -> Option<String> {
        self.awake().hold(AWAKE).err()
    }

    fn release_awake(&self) {
        self.awake().release();
    }

    fn login_start(&self, on: bool) -> Option<String> {
        self.login.and_then(|starts| starts(self.root.clone(), on))
    }

    fn login_start_is(&self, on: bool) {
        self.wishes.make(Wish::Does(Box::new(move |app| app.update_settings(|s| s.ai.swarm_login_start = on))));
    }

    fn note(&self, words: &str) {
        event(&format!("heavy-swarm: {words}"));
    }

    fn tells(&self, words: &str) {
        let words = words.to_string();
        self.wishes.make(Wish::Does(Box::new(move |app| app.notes.beside(neue_pages::shell::Note::new(words)))));
    }

    fn changed(&self) {
        self.beat.changed();
        self.wishes.make(Wish::Does(Box::new(neue_pages::ai::swarm::campaigns::reread)));
    }
}

/// Sleep, as a deck's brain asks it.
pub struct Asleep {
    pub sleep: Sleep,
    pub wishes: Wishes,
}

/// `does` with a Stop that comes with the end of `until`, which may have come already.
fn ended_by<T>(until: &Until, does: impl FnOnce(&Stop) -> T) -> T {
    let stop = Stop::new();
    let ends = stop.clone();
    let _held = until(Box::new(move || ends.stop()));
    does(&stop)
}

impl Asleep {
    fn profile(&self) -> neue_core::stored::generated::SleepProfile {
        self.wishes.seen().prefs.map_or_else(|| neue_core::kotlinx::constant("{}"), |prefs| prefs.sleep.clone())
    }
}

impl Sleeps for Asleep {
    fn connected(&self) -> bool {
        self.sleep.connection(&self.profile()).is_some()
    }

    fn sleeps(&self, deck: &str) -> Vec<SleepRecord> {
        self.sleep.sleeps(deck)
    }

    fn resume(&self, deck: &str, until: &Until) -> Result<Option<SleepRecord>, String> {
        ended_by(until, |stop| self.sleep.resume(deck, stop))
    }

    fn suggestion(&self, deck: &str) -> Option<String> {
        self.sleep.suggestion(deck)
    }

    fn light(&self, deck: &str) -> Result<SleepRecord, String> {
        self.sleep.light(deck)
    }

    fn with_ai(&self, deck: &str, minutes: i32, until: &Until) -> Result<SleepRecord, String> {
        ended_by(until, |stop| self.sleep.with_ai(deck, minutes, &self.profile(), stop))
    }

    fn estimate(&self, deck: &str) -> String {
        self.sleep.deep_estimate(deck)
    }

    fn deep(&self, deck: &str, minutes: i32, until: &Until) -> Result<SleepRecord, String> {
        ended_by(until, |stop| self.sleep.deep(deck, minutes, &self.profile(), stop))
    }

    fn decide(&self, deck: &str, n: i32, op: i32, keep: bool) -> Result<SleepRecord, String> {
        self.sleep.decide(deck, n, op, keep)
    }
}

/// Heavy Swarm, made when it is first wanted: with its switch off nothing of it is built.
pub struct Standing {
    pub root: DataRoot,
    pub made: Arc<OnceLock<Swarms>>,
    pub makes: Box<dyn Fn() -> Swarms + Send + Sync>,
}

impl Standing {
    fn swarms(&self) -> &Swarms {
        self.made.get_or_init(|| (self.makes)())
    }

    /// `reverse(campaign, n, to, DecidedBy.OPERATOR, why)`: decided by Claude at the desk for the person, and written down so: its
    /// gates run as they do for them, and `law` is asked once it is its turn.
    pub fn decides(&self, row: (&str, i32), to: JournalOutcome, why: &str, law: &dyn Fn() -> Option<String>) -> String {
        let by = Said { device: OPERATOR, why, sampled: false };
        let said = self.swarms().reverse_if(row, to, by, law, &Stop::new());
        said.unwrap_or_else(|_| "Stopped.".to_string())
    }
}

impl Campaigns for Standing {
    fn last_unit(&self) -> String {
        self.made.get().map(Swarms::last_unit).unwrap_or_default()
    }

    fn at_work(&self) -> usize {
        self.made.get().map_or(0, Swarms::at_work)
    }

    fn awake_why(&self) -> Option<String> {
        self.made.get().and_then(Swarms::awake_why)
    }

    fn study_line(&self, deck: &str) {
        self.swarms().study_line(deck, "");
    }

    fn start(
        &self,
        (deck, name): (&str, &str),
        decides: Vec<RouteStep>,
        writes: Vec<RouteStep>,
        stop: Option<DayStop>,
    ) -> Result<(), String> {
        self.swarms().starts((deck, "", name), Some(decides), Some(writes), stop).map(|_| ())
    }

    fn stops_at(&self, campaign: &str, stop: Option<DayStop>) -> Result<(), String> {
        self.swarms().stops_at(campaign, stop)
    }

    fn pause(&self, campaign: &str) -> Result<(), String> {
        self.swarms().pause(campaign)
    }

    fn go_on(&self, campaign: &str) -> Result<(), String> {
        self.swarms().go_on(campaign)
    }

    fn stop(&self, campaign: &str) -> Result<(), String> {
        self.swarms().stop(campaign)
    }

    fn deck_gone(&self, deck: &str) {
        // A campaign it left running is taken up as it is switched on, though nothing of it runs now.
        let ever = || self.root.file_path(&format!("ai/{}", swarm_paths::ROOT)).is_ok_and(|at| at.is_dir());
        if self.made.get().is_some() || ever() {
            self.swarms().deck_gone(deck);
        }
    }

    fn reverse(&self, campaign: &str, n: i32, keep: bool) -> String {
        let to = if keep { JournalOutcome::Kept } else { JournalOutcome::Undone };
        let by = Said { device: DESK, why: "", sampled: false };
        let said = self.swarms().reverse((campaign, n), to, by, None, &Stop::new());
        said.unwrap_or_else(|_| "Stopped.".to_string())
    }

    fn answer(&self, campaign: &str, n: i32, keep: bool, why: &str) -> Result<String, String> {
        let by = Said { device: DESK, why, sampled: false };
        self.swarms().answer((campaign, n), keep, by, &Stop::new()).unwrap_or_else(|_| Err("Stopped.".to_string()))
    }

    fn agree(&self, campaign: &str, n: i32) -> Result<(), String> {
        self.swarms().agree(campaign, n, "", false)
    }

    fn switched(&self, on: bool) {
        if on {
            self.swarms().restore();
        } else if let Some(swarms) = self.made.get() {
            swarms.switched_off();
        }
    }

    fn keep_awake(&self, on: bool) {
        if let Some(swarms) = self.made.get() {
            swarms.keep_awake_changed(on);
        }
    }

    fn login_start(&self, on: bool) -> Option<String> {
        self.swarms().set_login_start(on)
    }
}

/// A unit of a campaign's, as the learning tools answer it.
#[derive(Debug)]
pub struct AtWork(pub Arc<swarm::unit::Unit>);

impl Unit for AtWork {
    fn deck(&self) -> &str {
        &self.0.deck
    }

    fn overlay(&self, stored: &Playbook) -> Playbook {
        self.0.overlay(stored)
    }

    fn saw(&self, ids: &[String], stored: &Playbook) {
        self.0.saw(ids, stored);
    }

    fn drafted(
        &self,
        stored: &Playbook,
        after: &Playbook,
        changed: &[String],
        evidence: &[Source],
    ) -> Result<(), String> {
        self.0.drafted(stored, after, changed, evidence)
    }

    fn ran(&self, play: &Play, verdict: &str, words: &str, check: Option<Check>, at: i64) -> Result<(), String> {
        self.0.ran(play, RanCheck { ok: check.is_some(), verdict, words, check, at })
    }

    fn chapter(&self) -> Option<(String, Vec<String>)> {
        self.0.chapter().map(|id| (id.to_string(), self.0.teaches()))
    }

    fn guide(&self, stored: &GuideBook) -> GuideBook {
        self.0.guide(stored)
    }

    fn chaptered(&self, stored: &GuideBook, after: &GuideBook, evidence: &[Source]) -> Result<(), String> {
        self.0.chaptered(stored, after, evidence)
    }

    fn measured(&self, play: &Play, held: bool, verdict: &str, words: &str, at: i64) -> Result<(), String> {
        self.0.ran(play, RanCheck { ok: held, verdict, words, check: None, at })
    }
}
