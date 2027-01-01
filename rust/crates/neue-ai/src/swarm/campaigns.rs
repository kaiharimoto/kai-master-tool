//! Heavy Swarm's campaigns on this desk (`SwarmCampaigns.kt`): each a loop that keeps its lanes full of units, moves a unit to the
//! next step of its order when a connection is out, holds writing units back while the advisor's backlog is full, logs what
//! each cost and warns once a day past the line. It stops on none but the amount a day the person set ([`super::day`]). One instance of the app runs them; one made on another
//! desk, or brought back from a backup, waits for the person's Go on. What a loop does at each step is [`super::tick`]'s.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::chat::Usage;
use neue_core::ai::operator_words;
use neue_core::ai::swarm::campaign::{self, Campaign, RUNNING, RouteStep, STOPPED};
use neue_core::ai::swarm::campaign_decisions::{self as decisions, AtLaunch};
use neue_core::ai::swarm::campaign_log::{self, CampaignEntry, CampaignView, kinds};
use neue_core::ai::swarm::day_stop::DayStop;
use neue_core::ai::swarm::failover::{self, Out};
use neue_core::ai::swarm::rate::competency::Rating;
use neue_core::ai::swarm::rate::counted::Counted;
use neue_core::ai::swarm::rate::parts::Part;
use neue_core::ai::swarm::swarm_feed::Target;
use neue_core::ai::swarm::swarm_paths;
use neue_core::ai::usage::spend;
use neue_core::kotlin;
use neue_core::kotlinx::Map;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::day::dollars_of;
use super::files::{desk_id, lock_desk};
use super::judge::short;
use super::places::Places;
use super::scheduler::CHECK;
use super::study::Cut;
use super::unit::Unit;
use super::{HAND, Moment, Swarms, held};
use crate::crews::running::kind;
use crate::remote::kept;

/// `TICK_MS`.
pub const TICK_MS: i64 = 30_000;
/// How long what a campaign began is waited for, once its deck is gone.
const LOOPS_END: Duration = Duration::from_secs(5);
/// `SECOND`: said on a second copy of the app: the first holds the desk's campaigns.
pub const SECOND: &str = "Another copy of Neue on this computer runs the campaigns: this one runs none.";
/// `DECK_GONE`: why a campaign ended whose deck was deleted.
pub const DECK_GONE: &str = "its deck was deleted";
/// `LEGACY_DESK`: a campaign's desk as an older build wrote it, before desks had ids: read as this one.
const LEGACY_DESK: &str = "desk";

/// `CampaignEntry(n, at, kind)`: a line with nothing else said.
#[must_use]
pub fn entry(n: i32, at: i64, kind: &str) -> CampaignEntry {
    campaign_log::entry(n, at, kind, "")
}

/// A campaign's parts and their ratings, as its cycle last read them.
pub(super) type CycleRead = (Vec<Part>, Vec<(String, Rating)>);

/// A campaign's loop at work: what ends it, and which one it is.
pub(super) type Loop = (Stop, Arc<()>);

/// What the campaigns keep in memory.
#[derive(Default)]
pub(crate) struct Campaigns {
    pub loops: Mutex<BTreeMap<String, Loop>>,
    /// The loops that have not ended yet, one told to stop among them.
    at_work: AtomicUsize,
    /// Connections out, to when they may be tried again, and why.
    pub out_until: Mutex<BTreeMap<String, (i64, Out)>>,
    /// Since when each campaign waits for the app's cards, and whether the person was told.
    pub no_cards: Mutex<BTreeMap<String, (i64, bool)>>,
    /// When each connection began to stay busy, until a unit on it ends otherwise.
    pub busy_since: Mutex<BTreeMap<String, i64>>,
    pub cycle: Mutex<BTreeMap<String, CycleRead>>,
    /// The units whose crews have ended, and that are still judged and written down: their lanes are free, and their parts are not.
    pub ending: Mutex<BTreeSet<String>>,
    pub places: Places,
    /// What the app had counted of each campaign's deck as its cycle began.
    pub counted: Mutex<BTreeMap<String, Arc<Counted>>>,
    /// Each line's failed checks in a row, and when the last was, by deck and line.
    pub failed_checks: Mutex<BTreeMap<String, (i32, i64)>>,
    /// The declarations whose series play in this run of the app.
    pub gates: Mutex<Vec<String>>,
    /// Each log's length after this process's last line, and the number the next takes.
    tails: Mutex<BTreeMap<String, (u64, i32)>>,
    desk: OnceLock<String>,
    restored: AtomicBool,
    /// Held while the system is asked, which can take a program that is started some twenty seconds: never on the window's thread.
    awake: Mutex<Awake>,
    /// Why it could not be, as it was last known: what the window shows, and never waits for (B1229).
    awake_why: Mutex<Option<String>>,
    /// Held while one is started.
    starting: Mutex<()>,
}

#[derive(Default)]
struct Awake {
    held: bool,
    /// Asked for once a run of the app: a failure is said, not tried again at every start.
    asked: bool,
}

impl Swarms {
    // ---- files ----

    /// `campaign(id)`.
    #[must_use]
    pub fn campaign(&self, id: &str) -> Option<Campaign> {
        campaign::read(self.0.files.read(&swarm_paths::campaign(id)).as_deref())
    }

    /// `all()`.
    #[must_use]
    pub fn all_campaigns(&self) -> Vec<Campaign> {
        self.campaign_ids().iter().filter_map(|id| self.campaign(id)).collect()
    }

    /// `log(id)`.
    #[must_use]
    pub fn log(&self, id: &str) -> Vec<CampaignEntry> {
        campaign_log::read(self.0.files.read(&swarm_paths::log(id)).as_deref())
    }

    /// `view(id)`: as its log leaves it.
    #[must_use]
    pub fn view(&self, id: &str) -> CampaignView {
        campaign_log::fold(&self.log(id), &|at| self.0.home.local(at).day)
    }

    /// The campaign and its log, for what acts on them: one that is there and does not read is never taken for none.
    pub(super) fn known(&self, id: &str) -> Result<(Option<Campaign>, Vec<CampaignEntry>), String> {
        let c = campaign::read(kept(&*self.0.files, &swarm_paths::campaign(id))?.as_deref());
        Ok((c, self.log_known(id)?))
    }

    /// Its log alone, as [`Self::known`] reads it.
    pub(super) fn log_known(&self, id: &str) -> Result<Vec<CampaignEntry>, String> {
        Ok(campaign_log::read(kept(&*self.0.files, &swarm_paths::log(id))?.as_deref()))
    }

    /// `append(id, e)`: a line put into a campaign's log under the next number, its words capped to one line of a length.
    ///
    /// # Errors
    ///
    /// It is not in the log: what it says did not happen.
    pub(super) fn append(&self, id: &str, e: CampaignEntry) -> Result<CampaignEntry, String> {
        let path = swarm_paths::log(id);
        let entry = {
            let _writing = held(&self.0.writing);
            let mut tails = held(&self.0.campaigns.tails);
            // The whole log is read again only when something else wrote it: a restore, another build.
            let long = self.0.files.size(&path).unwrap_or(0);
            let known = tails.get(id).filter(|(was, _)| *was == long).map(|(_, next)| *next);
            let n = match known {
                Some(n) => n,
                None => campaign_log::next(&self.log_known(id)?),
            };
            let caps = kotlin::length(&e.why) > decisions::WHY_CHARS || e.why.contains('\n');
            let entry = CampaignEntry { n, why: if caps { short(&e.why) } else { e.why.clone() }, ..e };
            let line = campaign_log::line(&entry).map_err(|why| why.what)?;
            self.0.files.append_line(&path, &line)?;
            tails.insert(id.to_string(), (self.0.files.size(&path).unwrap_or(0), entry.n.wrapping_add(1)));
            entry
        };
        // A campaign's pause or stop says why in the app's log too: its reason, never a word of the work. Claude's own words for it may hold
        // one, and that log may be sent to somebody: they stand in the campaign's alone.
        if entry.kind == kinds::PAUSED || entry.kind == kinds::STOPPED {
            let how = if entry.kind == kinds::PAUSED { "paused" } else { "stopped" };
            let why = if kotlin::is_blank(&entry.why) { "by the person" } else { &entry.why };
            let logged = if operator_words::is_led(why) { "by Claude at the desk" } else { why };
            self.0.app.event(&format!("heavy-swarm campaign {id} {how}: {logged}"));
            // Units that fail together each write that it paused: told once, as the person is. A pause of the person's own over
            // one of the app's is told too: it is the one nobody else goes on from.
            let own = kotlin::is_blank(&entry.why);
            let again = entry.kind == kinds::PAUSED && {
                let log = self.log(id);
                let since = log.iter().rev().filter(|e| e.n < entry.n).take_while(|e| e.kind != kinds::RESUMED);
                since.filter(|e| e.kind == kinds::PAUSED).any(|e| !own || kotlin::is_blank(&e.why))
            };
            if !again {
                self.tells_claude(id, &format!("Campaign {id} {how}: {}", why.strip_prefix("paused: ").unwrap_or(why)));
            }
        }
        self.0.home.changed();
        Ok(entry)
    }

    /// What the person is quietly told of a campaign, Claude at the desk is told too.
    pub(super) fn tells(&self, campaign: &str, words: &str) {
        self.0.home.tells(words);
        self.tells_claude(campaign, words);
    }

    /// A campaign's word for Claude at the desk, by code: nobody there is told anything while the operator is off.
    fn tells_claude(&self, campaign: &str, words: &str) {
        self.0.app.tell(kind::CAMPAIGN, words, &[format!("campaign:{campaign}")]);
    }

    /// `save(c)`.
    ///
    /// # Errors
    ///
    /// It is as it was.
    pub(super) fn save_campaign(&self, c: &Campaign) -> Result<(), String> {
        {
            let _writing = held(&self.0.writing);
            let text = campaign::write(c).map_err(|why| why.what)?;
            self.0.files.write(&swarm_paths::campaign(&c.id), Some(&text))?;
        }
        self.0.home.changed();
        Ok(())
    }

    // ---- the person's controls ----

    /// `deskId`: what a campaign's desk is checked against at launch.
    pub fn desk_id(&self) -> String {
        let desk = &self.0.campaigns.desk;
        if let Some(id) = desk.get() {
            return id.clone();
        }
        match desk_id(&*self.0.files) {
            Ok(id) => desk.get_or_init(|| id).clone(),
            Err(why) => {
                self.0.home.note(&why);
                String::new()
            }
        }
    }

    /// [`Self::starts`] with no amount a day at which it stops, as Kotlin's.
    ///
    /// # Errors
    ///
    /// As [`Self::starts`]'s.
    pub fn start(
        &self,
        of: (&str, &str, &str),
        decides: Option<Vec<RouteStep>>,
        writes: Option<Vec<RouteStep>>,
    ) -> Result<Campaign, String> {
        self.starts(of, decides, writes, None)
    }

    /// `start(deck, web, name, decides, writes)`: a campaign started by the person's click on the start card. One a deck: its
    /// running one is given back instead, as it is. `decides` and `writes` are the orders they set there; none, the panel's first.
    /// `stop` is the amount a day at which it stops, where they set one.
    ///
    /// # Errors
    ///
    /// An order they set has nobody in it. Kotlin starts on the panel's own instead, which they had not chosen.
    pub fn starts(
        &self,
        of: (&str, &str, &str),
        decides: Option<Vec<RouteStep>>,
        writes: Option<Vec<RouteStep>>,
        stop: Option<DayStop>,
    ) -> Result<Campaign, String> {
        self.set_up(of, decides, writes, stop, campaign::START_WORDS)
    }

    /// [`Self::start`], its first line saying `why`: Claude at the person's desk starts one in its own name.
    ///
    /// # Errors
    ///
    /// As [`Self::start`].
    pub fn start_as(
        &self,
        of: (&str, &str, &str),
        decides: Option<Vec<RouteStep>>,
        writes: Option<Vec<RouteStep>>,
        why: &str,
    ) -> Result<Campaign, String> {
        self.set_up(of, decides, writes, None, why)
    }

    fn set_up(
        &self,
        (deck, web, name): (&str, &str, &str),
        decides: Option<Vec<RouteStep>>,
        writes: Option<Vec<RouteStep>>,
        stop: Option<DayStop>,
        why: &str,
    ) -> Result<Campaign, String> {
        self.found(deck);
        // One at a time: a phone and the desk that start the same one at once make one.
        let _starting = held(&self.0.campaigns.starting);
        let is_its = |c: &Campaign| c.deck == deck && self.view(&c.id).state != STOPPED;
        if let Some(there) = self.all_campaigns().into_iter().find(is_its) {
            return Ok(there);
        }
        let empty = |order: &Option<Vec<RouteStep>>| order.as_ref().is_some_and(Vec::is_empty);
        if empty(&decides) {
            return Err("Choose at least one connection that decides.".to_string());
        }
        if empty(&writes) {
            return Err("Choose at least one connection that writes.".to_string());
        }
        let now = self.now();
        let c = Campaign {
            name: if kotlin::is_blank(name) { "Campaign" } else { name }.to_string(),
            web: web.to_string(),
            made: now,
            desk: self.desk_id(),
            profile: Self::unit_profile(deck),
            orders_set: decides.is_some(),
            failover: Map(vec![
                ("worker".to_string(), writes.unwrap_or_else(|| self.default_order())),
                ("keeper".to_string(), decides.unwrap_or_else(|| self.default_order())),
            ]),
            ..Campaign::new(&format!("c{now}"), deck)
        }
        .sanitised();
        // Before the campaign itself: one that could not be held to its amount is not started.
        if stop.is_some() {
            self.stops_at(&c.id, stop)?;
        }
        self.save_campaign(&c)?;
        let said = CampaignEntry { why: why.to_string(), ..self.entry(kinds::MADE) };
        self.append(&c.id, said)?;
        self.run(&c.id)?;
        Ok(c)
    }

    /// `pause(id)`.
    ///
    /// # Errors
    ///
    /// It was not written down, so it goes on: the person is told.
    pub fn pause(&self, id: &str) -> Result<(), String> {
        self.pause_as(id, "")
    }

    /// [`Self::pause`], saying `why`: nothing is the person's own word.
    ///
    /// # Errors
    ///
    /// As [`Self::pause`].
    pub fn pause_as(&self, id: &str, why: &str) -> Result<(), String> {
        self.append(id, CampaignEntry { why: why.to_string(), ..self.entry(kinds::PAUSED) })?;
        self.awake();
        self.judge_hand_waiting();
        Ok(())
    }

    /// `resume(id)`: Go on: here, so it is this desk's from now and never paused again for being another's.
    ///
    /// # Errors
    ///
    /// It was not written down: it is as it was.
    pub fn go_on(&self, id: &str) -> Result<(), String> {
        self.go_on_as(id, "")
    }

    /// [`Self::go_on`], saying `why`: nothing is the person's own word.
    ///
    /// # Errors
    ///
    /// As [`Self::go_on`].
    pub fn go_on_as(&self, id: &str, why: &str) -> Result<(), String> {
        let desk = self.desk_id();
        if let Some(c) = self.campaign(id) {
            // Its deck may have been deleted and put back since the app opened: what is studied there is judged again.
            self.found(&c.deck);
            if c.desk != desk {
                self.save_campaign(&Campaign { desk, ..c })?;
            }
        }
        self.append(id, CampaignEntry { why: why.to_string(), ..self.entry(kinds::RESUMED) })?;
        self.run(id)?;
        self.awake();
        Ok(())
    }

    /// `stop(id)`: for good: its loop ended, and with it every unit and judge it started.
    ///
    /// # Errors
    ///
    /// All of it ended, and that could not be written down: it would be taken up again when the app is next opened.
    pub fn stop(&self, id: &str) -> Result<(), String> {
        self.stops(id, "")
    }

    /// [`Self::stop`], saying `why`: nothing is the person's own word.
    ///
    /// # Errors
    ///
    /// As [`Self::stop`].
    pub fn stop_as(&self, id: &str, why: &str) -> Result<(), String> {
        self.stops(id, why)
    }

    fn stops(&self, id: &str, why: &str) -> Result<(), String> {
        let done = self.append(id, CampaignEntry { why: why.to_string(), ..self.entry(kinds::STOPPED) });
        if let Some((stop, _)) = held(&self.0.campaigns.loops).remove(id) {
            stop.stop();
        }
        self.stop_units(|u| u.campaign == id);
        self.awake();
        // What it had decided and not written down whole is nobody's to look at after this.
        self.judge_hand_waiting();
        done.map(|_| ())
    }

    /// `deckGone(deck)`: the deck is out of the library, whoever deleted it (B1320): its campaign is stopped for good, and so is a
    /// unit started by hand there; what waited for an advisor asks none. Returns once their loops have ended, for what is kept
    /// for the deck to go next, or after a moment where one will not: never on the window's thread, which they ask.
    pub fn deck_gone(&self, deck: &str) {
        held(&self.0.gone).insert(deck.to_string());
        let is_its = |c: &Campaign| c.deck == deck && self.view(&c.id).state != STOPPED;
        let its: Vec<String> = self.all_campaigns().into_iter().filter(is_its).map(|c| c.id).collect();
        // A loop's own mark is let go of as its thread ends.
        let ending: Vec<Weak<()>> = {
            let loops = held(&self.0.campaigns.loops);
            its.iter().filter_map(|id| loops.get(id)).map(|(_, its)| Arc::downgrade(its)).collect()
        };
        for id in &its {
            self.say_unwritten(self.stops(id, DECK_GONE));
        }
        self.stop_units(|u| u.deck == deck);
        let late = Instant::now() + LOOPS_END;
        while ending.iter().any(|its| its.strong_count() > 0) && Instant::now() < late {
            thread::sleep(Duration::from_millis(10));
        }
        self.drop_waiting(deck);
    }

    fn stop_units(&self, which: impl Fn(&Unit) -> bool) {
        let units = held(&self.0.units);
        let theirs = units.values().filter(|u| which(u));
        let conversations: Vec<String> = theirs.map(|u| u.conversation.clone()).collect();
        drop(units);
        for conversation in conversations {
            self.0.crews.stop(&conversation);
        }
    }

    /// `switchedOff()`: Heavy Swarm or Ai switched off: every loop and its units ended. The campaigns keep their state, and run
    /// again only when the switch is on and the app is opened; the desk may sleep, and nothing starts at login.
    pub fn switched_off(&self) {
        let loops = std::mem::take(&mut *held(&self.0.campaigns.loops));
        if !loops.is_empty() {
            let n = loops.len();
            self.0.app.event(&format!("heavy-swarm switched off: {n} campaign loop(s) stopped, their state kept"));
        }
        if let Some(series) = self.0.home.series() {
            series.stop_declared();
        }
        for (stop, _) in loops.values() {
            stop.stop();
        }
        self.stop_units(|_| true);
        // Switched on again, the campaigns left running are taken up as at launch.
        self.0.campaigns.restored.store(false, Ordering::SeqCst);
        let own = self.clone();
        self.off_the_window("letting the computer sleep", move || {
            own.let_sleep();
            held(&own.0.campaigns.awake).asked = false;
            if own.0.app.prefs().swarm_login_start && own.0.home.login_start(false).is_none() {
                own.0.home.login_start_is(false);
            }
        });
    }

    /// `setLoginStart(on, said)`: the person's "Start when you log in"; why it could not be set. Never on the window's thread.
    #[must_use]
    pub fn set_login_start(&self, on: bool) -> Option<String> {
        let why = self.0.home.login_start(on);
        if why.is_none() {
            self.0.home.login_start_is(on);
        }
        why
    }

    /// `awakeWhy`: why the desk could not be held awake, or that another copy of the app runs the campaigns: the last known, whatever is
    /// being asked of the system meanwhile.
    #[must_use]
    pub fn awake_why(&self) -> Option<String> {
        held(&self.0.campaigns.awake_why).clone()
    }

    /// `keepAwakeChanged(on)`: the person turned "Keep the computer awake" on or off: asked again on, let go off.
    pub fn keep_awake_changed(&self, on: bool) {
        held(&self.0.campaigns.awake).asked = false;
        if on {
            self.awake();
        } else {
            self.let_sleep();
        }
    }

    fn let_sleep(&self) {
        // Under its lock, so that a hold and a release never pass each other.
        let mut awake = held(&self.0.campaigns.awake);
        if awake.held {
            self.0.home.release_awake();
        }
        *awake = Awake::default();
        *held(&self.0.campaigns.awake_why) = None;
    }

    /// `awake()`: the desk held awake while any campaign runs, if the person asked; let go when none does.
    pub(super) fn awake(&self) {
        // Looked at under the lock it is done under: one that saw none run never lets go behind one that began meanwhile.
        let mut awake = held(&self.0.campaigns.awake);
        let loops: Vec<String> = held(&self.0.campaigns.loops).keys().cloned().collect();
        // A paused campaign's loop waits, and holds nothing.
        let running = loops.iter().any(|id| self.view(id).state == RUNNING);
        if !running {
            self.0.home.moment(Moment::NoneRuns);
            if awake.held {
                self.0.home.release_awake();
                awake.held = false;
                awake.asked = false;
            }
        } else if self.0.app.prefs().swarm_keep_awake && !awake.held && !awake.asked {
            awake.asked = true;
            let why = self.0.home.hold_awake();
            awake.held = why.is_none();
            *held(&self.0.campaigns.awake_why) = why;
            drop(awake);
            // Whoever shows it had drawn what was known before.
            self.0.home.changed();
        }
    }

    /// `defaultOrder()`: this desk's connections, the panel's first.
    #[must_use]
    pub fn default_order(&self) -> Vec<RouteStep> {
        let first = self.0.app.chosen();
        let rest = self.connections().into_iter().filter(|c| first.as_ref().is_none_or(|f| f.id != c.id));
        first.iter().cloned().chain(rest).map(|c| RouteStep::new(&c.id, "")).collect()
    }

    /// The connections `c`'s units and advisors may be asked on: those of its orders, and every one while the person set none,
    /// for an advisor is taken from any. With no campaign, those of one started now.
    #[must_use]
    pub fn may_ask(&self, c: Option<&Campaign>) -> Vec<AiConnection> {
        let mut all = self.connections();
        if let Some(c) = c.filter(|c| c.orders_set) {
            let steps: Vec<RouteStep> = ["worker", "keeper"].iter().flat_map(|role| self.order(c, role)).collect();
            all.retain(|on| steps.iter().any(|step| step.connection == on.id));
        }
        all
    }

    // ---- at launch ----

    /// `queueAgain(id)`: each unit its log leaves running and not at work here queued again with its saved draft as its loop is begun: at launch, and
    /// as a campaign that was paused when the app ended is gone on with, whose units no launch had looked at (B487). [`Self::run`]'s alone.
    fn queue_again(&self, id: &str) -> Result<(), String> {
        let at_work: Vec<String> =
            held(&self.0.units).values().flat_map(|u| [u.unit.clone(), u.conversation.clone()]).collect();
        let view = campaign_log::fold(&self.log_known(id)?, &|at| self.0.home.local(at).day);
        self.0.home.moment(Moment::LoopBegins);
        for u in decisions::requeue(&view.running().collect::<Vec<_>>(), &at_work) {
            if u.kind != CHECK {
                // What it spent died with the app: said, never guessed.
                let why = "unpriced: the unit ended with the app".to_string();
                let (unit, connection) = (u.unit.clone(), u.connection.clone());
                self.append(id, CampaignEntry { unit, connection, why, ..self.entry(kinds::SPENT) })?;
            }
            let why = "the app restarted".to_string();
            self.append(id, CampaignEntry { unit: u.unit.clone(), why, ..self.entry(kinds::REQUEUED) })?;
        }
        Ok(())
    }

    /// `restore()`: every running campaign taken up at launch, once a run of the app and by one instance of it. One made on
    /// another desk is paused for the person; each unit the log leaves running and not at work here is queued again with its
    /// saved draft, never run twice.
    pub fn restore(&self) {
        if !self.on() || !self.0.here || self.0.campaigns.restored.swap(true, Ordering::SeqCst) {
            return;
        }
        let holds = lock_desk(&self.0.root);
        if !holds {
            *held(&self.0.campaigns.awake_why) = Some(SECOND.to_string());
            self.0.home.note("another copy of the app holds this desk's campaigns: none is run here");
        }
        let desk = self.desk_id();
        for c in self.all_campaigns() {
            // What was at work cannot be queued again from a log that does not read: it waits for the next launch.
            let log = match self.log_known(&c.id) {
                Ok(log) => log,
                Err(why) => {
                    self.0.home.note(&format!("{} was not taken up: {why}", c.id));
                    continue;
                }
            };
            let state = campaign_log::fold(&log, &|at| self.0.home.local(at).day).state;
            let made = if c.desk == LEGACY_DESK { "" } else { &c.desk };
            match decisions::at_launch(state, made, &desk, holds) {
                AtLaunch::Leave => {}
                AtLaunch::Pause => {
                    let why = "made on another desk: press Go on to run it here".to_string();
                    self.say_unwritten(self.append(&c.id, CampaignEntry { why, ..self.entry(kinds::PAUSED) }));
                }
                AtLaunch::Run => {
                    // Its units not queued again would be left running for ever: it is taken up at the next launch.
                    if let Err(why) = self.run(&c.id) {
                        self.0.home.note(&format!("{} was not taken up: {why}", c.id));
                    }
                }
            }
        }
        // Drafts of units started by hand that were left waiting are judged again here too, and a Keep that landed in a campaign
        // that does not run is written down.
        if holds {
            self.judge_hand_waiting();
        }
    }

    // ---- the loop ----

    /// `run(id)`: its loop begun, unless it goes on already or another copy of the app holds the desk.
    ///
    /// # Errors
    ///
    /// What an app that ended left under way could not be queued again: no loop is begun, and it is as it was.
    fn run(&self, id: &str) -> Result<(), String> {
        if held(&self.0.campaigns.loops).contains_key(id) {
            return Ok(());
        }
        if !lock_desk(&self.0.root) {
            *held(&self.0.campaigns.awake_why) = Some(SECOND.to_string());
            return Ok(());
        }
        let (stop, its) = (Stop::new(), Arc::new(()));
        {
            // Looked at again as it is put in: a phone's Go on and the desk's come at once.
            let mut loops = held(&self.0.campaigns.loops);
            if loops.contains_key(id) {
                return Ok(());
            }
            loops.insert(id.to_string(), (stop.clone(), its.clone()));
        }
        // Inside the claim, by whoever won it: of two Go ons at once one queues again what was cut off (B487).
        if let Err(why) = self.queue_again(id) {
            self.leaves(id, &its);
            return Err(why);
        }
        let (own, id) = (self.clone(), id.to_string());
        let at_work = AtWork::new(self);
        self.off_the_window("a campaign", move || {
            let _at_work = at_work;
            // The app's end is the loop's.
            let also = stop.clone();
            let _ends = own.0.closing.also(move || also.stop());
            own.repeat(&id, &stop);
            own.leaves(&id, &its);
            own.awake();
        });
        self.awake();
        Ok(())
    }

    /// The loop that `its` is leaves the list, and no other: another may have begun in its place.
    fn leaves(&self, id: &str, its: &Arc<()>) {
        let mut loops = held(&self.0.campaigns.loops);
        if loops.get(id).is_some_and(|(_, there)| Arc::ptr_eq(there, its)) {
            loops.remove(id);
        }
    }

    /// `loop(id)`: every unit and judge it starts is its child, and ends with it. Each step reads both switches; one that fails is
    /// logged and the loop backs off, doubling to an hour, never ending.
    fn repeat(&self, id: &str, stop: &Stop) {
        thread::scope(|scope| {
            let mut failures = 0;
            loop {
                let prefs = self.0.app.prefs();
                // Its files read first: one that does not read is a step that failed, and never a campaign that is gone or not
                // paused.
                let stepped = match self.known(id) {
                    Ok((None, _)) => break,
                    Ok((Some(c), log)) => {
                        let state = campaign_log::fold(&log, &|at| self.0.home.local(at).day).state;
                        if decisions::ends(state, prefs.heavy_swarm, prefs.enabled) || stop.stopped() {
                            break;
                        }
                        let may = decisions::may_step(state, prefs.heavy_swarm, prefs.enabled);
                        if may {
                            self.tick(scope, &c, stop).map(|()| true)
                        } else if self.has_units(&c) {
                            // Paused, its units go on to their ends: they spend, and are cut at its amount all the same.
                            self.day_ends(&c).map(|_| false).map_err(Cut::Failed)
                        } else {
                            Ok(false)
                        }
                    }
                    Err(why) => Err(Cut::Failed(why)),
                };
                match stepped {
                    Ok(true) => failures = 0,
                    Ok(false) => {}
                    Err(Cut::Stopped) => break,
                    Err(Cut::Failed(why)) => {
                        failures += 1;
                        self.0.home.note(&format!("a step of {id} failed: {why}"));
                        let line = CampaignEntry { why: short(&why), ..self.entry(kinds::FAILED) };
                        self.say_unwritten(self.append(id, line));
                    }
                }
                let wait = decisions::backoff_ms(failures, self.0.home.tick_ms());
                if stop.wait(Duration::from_millis(u64::try_from(wait).unwrap_or(0))) {
                    break;
                }
            }
            // Ended: what it started ends with it.
            stop.stop();
        });
    }

    /// The app is closing: every loop and unit ends, their state kept.
    pub fn close(&self) {
        self.0.closing.stop();
    }

    /// Whether every loop and unit it began has ended: what a close waits for, so that nothing is written after it.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.0.campaigns.at_work.load(Ordering::SeqCst) == 0 && held(&self.0.units).is_empty()
    }

    // ---- what it costs ----

    /// `spentOn(campaign, connection, used, unpriced, who)`: what a model's rounds cost, a unit's, the advisor's or the
    /// planner's, logged for the warning line: at list prices, and said as unpriced when it cannot be.
    ///
    /// # Errors
    ///
    /// It is in no log.
    pub(super) fn spent_on(
        &self,
        campaign: &str,
        connection: &AiConnection,
        used: &Usage,
        unpriced: bool,
        who: &str,
    ) -> Result<(), String> {
        self.unit_spent((campaign, ""), connection, used, unpriced, who)
    }

    /// The same of a unit's, by its name: what was paid for is told from what no connection took (LATER 71).
    pub(super) fn unit_spent(
        &self,
        (campaign, unit): (&str, &str),
        connection: &AiConnection,
        used: &Usage,
        unpriced: bool,
        who: &str,
    ) -> Result<(), String> {
        // A unit started by hand has a log and no campaign file: its spend is logged all the same, against no line.
        let c = self.campaign(campaign);
        if c.is_none() && !campaign.starts_with(HAND) {
            return Ok(());
        }
        let any = [used.input, used.output, used.cache_read, used.cache_write];
        if any.into_iter().fold(0, i64::wrapping_add) == 0 && used.cost_usd.is_none() {
            return Ok(());
        }
        let plan = spend::is_plan(&connection.provider);
        let dollars = dollars_of(connection, used, unpriced);
        let spent = CampaignEntry {
            connection: connection.id.clone(),
            provider: connection.provider.clone(),
            model: connection.model.clone(),
            dollars,
            plan,
            unit: unit.to_string(),
            why: who.to_string(),
            ..self.entry(kinds::SPENT)
        };
        self.append(campaign, spent)?;
        let Some(c) = c else { return Ok(()) };
        let (view, day) = (self.view(&c.id), self.0.home.local(self.now()).day);
        let reading = failover::warn_read(&view, &day, c.warn_at);
        if failover::warn_notify(&reading, &view) {
            let why = failover::warn_words(&reading);
            self.append(&c.id, CampaignEntry { why, ..self.entry(kinds::WARNED) })?;
        }
        Ok(())
    }

    /// `targets(c)`: what a mark may name: its parts as the cycle last read them, else read now.
    #[must_use]
    pub fn targets(&self, c: &Campaign) -> Vec<Target> {
        let read = held(&self.0.campaigns.cycle).get(&c.id).map(|(parts, _)| parts.clone());
        let parts = read.unwrap_or_else(|| self.parts(c));
        parts.into_iter().map(|p| Target { id: p.id, words: p.words }).collect()
    }
}

/// A loop's thread, counted from before it begins until it has ended.
struct AtWork(Swarms);

impl AtWork {
    fn new(of: &Swarms) -> Self {
        of.0.campaigns.at_work.fetch_add(1, Ordering::SeqCst);
        Self(of.clone())
    }
}

impl Drop for AtWork {
    fn drop(&mut self) {
        self.0.0.campaigns.at_work.fetch_sub(1, Ordering::SeqCst);
    }
}
