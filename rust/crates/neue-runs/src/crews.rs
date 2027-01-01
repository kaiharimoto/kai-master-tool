//! Ai's crews in this window: the engine of `neue-ai` ([`Crews`]) made with what it asks of the app ([`Window`]), and stood
//! behind what the page shows of it ([`Runs`]) and what the tools' policy asks of it ([`super::crew_tools`]).
//!
//! - **An engine works on threads of its own.** What it needs of the window it wishes for ([`Wishes`]) and waits for there; the
//!   window never waits for it.
//! - **A call of an agent's is a call of the window's**, made in the agent's name and ended with the agent.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use neue_ai::crews::agent::CrewRun;
use neue_ai::crews::carry_on;
use neue_ai::crews::reviews::Follows;
use neue_ai::crews::running::{App, Crews, Panel};
use neue_ai::crews::seat::CrewSeat;
use neue_ai::mcp_desk::McpHandle;
use neue_ai::nights::{self, About, Nights};
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::desk;
use neue_ai::remote::on_desk::{Begins, OnDesk};
use neue_ai::sleep::Sleep;
use neue_ai::swarm::Swarms;
use neue_ai::talks::Talks;
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::{ModelBackend, Thrown};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{AiSession, ToolResult, ToolUse};
use neue_core::ai::crew::crew_carry_on;
use neue_core::ai::crew::crew_clearing::EndedCrew;
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_history::CrewHistory;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::crew_review::{BOOK, CrewWrite};
use neue_core::ai::crew::run_profile::{NONE, RunProfile};
use neue_core::ai::crew::schedules::{self, Schedule};
use neue_core::ai::goal::manager::{self, GoalRun, Turn};
use neue_core::ai::goal::record::{CLAUDE, PERSON, Piece};
use neue_core::ai::memory::ai_memory;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::remote::remote_feed::Ask;
use neue_core::ai::remote::remote_messages::Decide;
use neue_core::ai::report::night::report::Report;
use neue_core::ai::report::night::taking::Read;
use neue_core::ai::swarm::keep::keep_journal::JournalOutcome;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::duel::matches::ai_match::MatchPlayer;
use neue_core::kotlinx;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;
use neue_pages::ai::AiState;
use neue_pages::ai::apart;
use neue_pages::ai::crews::{self as page, Beat, Campaigns, Routed, Row, Wish, Wishes};
use neue_pages::ai::hands;
use neue_pages::brain_work;
use neue_pages::goals;
use neue_pages::playbooks;
use neue_pages::reader::shelf;
use neue_pages::remote;
use neue_pages::shell::{self, BookLock};
use neue_pages::sync;
use neue_pages::tools::crews::Agent;
use neue_pages::tools::helpers;
use neue_pages::tools::helpers::Helpers;
use neue_pages::tools::{Caller, Calls, Host};
use neue_profile::DataRoot;

use super::awake::Awake;
use super::brains::{Asleep, AtWork, Brains, Standing};
use super::crew_tools::{Policy, Tools};
use super::learning::Learning;
use super::model::Models;
use super::talk::{now, soul};
use super::{Place, event};

/// What Claude at the desk is told with: a kind, words, and what they are about.
type Tells = Box<dyn Fn(&str, &str, &[String]) + Send + Sync>;

/// `AiState.PHASE`: the release phase of the tools there are.
const PHASE: i32 = 3;

/// The window as the engine asks it, from any thread.
pub struct Window {
    pub(crate) wishes: Wishes,
    beat: Beat,
    root: DataRoot,
    files: Arc<AiFiles>,
    pub(crate) talks: Talks,
    models: Models,
    calls: Calls,
    books: BookLock,
    tells: OnceLock<Tells>,
    /// This computer kept awake meanwhile, where that was chosen on it.
    awake: Arc<Awake>,
    /// The crews themselves, once they are made with this.
    crews: OnceLock<Crews>,
    /// Heavy Swarm, once anything of it was wanted.
    swarms: Arc<OnceLock<Swarms>>,
    /// How far this device's clocks stand ahead of UTC at a moment.
    zone: fn(i64) -> i64,
}

/// When a morning begins here: a campaign that goes on has its day told from then on.
const MORNING_MS: i64 = 6 * 3_600_000;
const DAY_MS: i64 = 24 * 3_600_000;

/// The latest morning there was at `now`, where the clocks stand `ahead` of UTC.
fn morning(now: i64, ahead: i64) -> i64 {
    now.saturating_sub(now.saturating_add(ahead.saturating_sub(MORNING_MS)).rem_euclid(DAY_MS))
}

impl About for Window {
    fn decks(&self) -> Option<Vec<String>> {
        brain_work::deck_ids(&self.wishes)
    }

    fn print(&self, deck: &str) -> String {
        brain_work::deck_print(&self.wishes, deck)
    }

    fn device(&self) -> String {
        self.wishes.does(|app| sync::device_name(app)).unwrap_or_default()
    }

    fn morning(&self, now: i64) -> i64 {
        morning(now, (self.zone)(now))
    }

    fn made(&self, _: &[Report]) {
        self.wishes.make(Wish::Does(Box::new(neue_pages::nights::made)));
    }
}

impl Window {
    fn prefs_now(&self) -> AiPrefs {
        self.wishes.seen().prefs.map_or_else(|| kotlinx::constant("{}"), |prefs| (*prefs).clone())
    }

    /// Something the page shows is another.
    pub fn shows(&self) {
        self.beat.changed();
    }

    /// The way to the window's tools.
    pub fn calls(&self) -> Calls {
        self.calls.clone()
    }

    /// This computer is kept awake from now where the person chose so, while a swarm works.
    fn stays_awake(&self) {
        let Some(crews) = self.crews.get().filter(|_| self.awake.is_on()).cloned() else { return };
        let wishes = self.wishes.clone();
        let says = move |why: &str| wishes.make(Wish::Note(format!("This computer could not be kept awake. {why}")));
        self.awake.watches(move || crews.any_at_work(), says);
    }

    /// `conversation` as it goes on beside the panel, with its plan; none where it does not.
    fn beside(&self, conversation: &str) -> Option<(page::Panel, Vec<String>)> {
        self.wishes.seen().aside.into_iter().find(|(panel, _)| panel.conversation == conversation)
    }

    /// What a wish comes to; none when the window closed.
    fn asks<T>(&self, of: impl FnOnce(std::sync::mpsc::Sender<T>) -> Wish) -> Option<T> {
        self.wishes.ask(of).recv().ok()
    }
}

impl App for Window {
    fn prefs(&self) -> AiPrefs {
        self.prefs_now()
    }

    fn name(&self) -> String {
        self.wishes.seen().name
    }

    fn soul(&self) -> String {
        soul(&self.files, &self.name())
    }

    fn tools(&self) -> Vec<ToolSpec> {
        ai_tools::offered(PHASE).into_iter().cloned().collect()
    }

    fn panel(&self) -> Option<AiConnection> {
        self.wishes.seen().run_connection.or_else(|| self.chosen())
    }

    fn panel_mode(&self) -> Option<String> {
        self.wishes.seen().panel.map(|panel| panel.mode)
    }

    fn session(&self, conversation: &str) -> Option<AiSession> {
        self.talks.stored(conversation)
    }

    fn keep(&self, session: &AiSession) {
        self.talks.save(session);
    }

    fn report(&self, conversation: &str, words: &str, now: i64) {
        puts_in(&self.wishes, self.talks.clone(), (conversation.to_string(), words.to_string(), now), AGAIN);
    }

    fn saved(&self) {
        self.talks.settle();
    }

    fn panel_is(&self, conversation: &str) -> Panel {
        match self.wishes.seen().panel.filter(|panel| panel.conversation == conversation) {
            Some(panel) if panel.working => Panel::Working,
            Some(_) => Panel::Idle,
            None => match self.beside(conversation) {
                Some((panel, _)) if panel.working => Panel::Working,
                Some(_) => Panel::Idle,
                None => Panel::Elsewhere,
            },
        }
    }

    fn begins_goal(&self, on: (&str, &str), by: (&str, &str), now: i64) -> Option<GoalRun> {
        goals::begins(&self.wishes, on, by, now)
    }

    fn judges(&self, run: &GoalRun, piece: &Piece, turns: (i32, bool)) -> Option<(GoalRun, Turn)> {
        goals::judges(&self.wishes, run, piece, turns)
    }

    fn plan(&self, conversation: &str) -> Vec<String> {
        let seen = self.wishes.seen();
        let there = seen.panel.is_some_and(|panel| panel.conversation == conversation);
        if there { seen.plan } else { self.beside(conversation).map(|(_, plan)| plan).unwrap_or_default() }
    }

    fn takes_up(&self, conversation: &str) -> bool {
        let id = conversation.to_string();
        self.wishes.does(move |app| apart::takes_up(app, &id)).unwrap_or(false)
    }

    fn cue(&self, conversation: &str, words: &str, on: &str) -> bool {
        let (conversation, words, on) = (conversation.to_string(), words.to_string(), on.to_string());
        let by = crew_carry_on::BY.to_string();
        self.asks(|to| Wish::Say { conversation, words, by, on, plan: None, to }).unwrap_or(false)
    }

    fn models(&self, connection: &AiConnection) -> Option<Vec<String>> {
        self.models.offered(connection)
    }

    fn backend(
        &self,
        connection: &AiConnection,
        served: Option<&McpHandle>,
        stop: &Stop,
    ) -> Result<Box<dyn ModelBackend + Send>, String> {
        self.models.backend(connection, served, stop)
    }

    fn run(&self, call: &ToolUse, by: &CrewRun) -> Result<ToolResult, Thrown> {
        let agent = Agent {
            crew: by.crew.clone(),
            task: by.task.clone(),
            role: by.role.clone(),
            mode: by.mode.clone(),
            connection: by.connection.clone(),
            turns: by.evidence(),
            unit: self.swarms.get().and_then(|swarms| swarms.unit_of(&by.crew)).map(|unit| Arc::new(AtWork(unit)) as _),
        };
        let waiting = self.calls.ask(call.clone(), move || Caller { agent: Some(agent), ..Caller::default() });
        let ends = by.stop.also(waiting.ends());
        let answer = waiting.wait();
        drop(ends);
        answer.ok_or_else(|| Thrown { message: Some("it was stopped".into()), kind: "CancellationException".into() })
    }

    fn confirm(&self, title: &str, detail: &str, action: &str, stop: &Stop) -> bool {
        let (to, said) = channel();
        let gone = Arc::new(AtomicBool::new(false));
        let (over, wishes) = (gone.clone(), self.wishes.clone());
        // The window lets go of a question that is over, and of all of them as it closes: the only end there is to answer by goes with it, or
        // this would wait for ever.
        let ended = stop.also(move || {
            over.store(true, Ordering::Release);
            wishes.wake();
        });
        let (title, detail, action) = (title.to_string(), detail.to_string(), action.to_string());
        self.wishes.make(Wish::Confirm { title, detail, action, to, gone: gone.clone() });
        let yes = said.recv().unwrap_or(false);
        gone.store(true, Ordering::Release);
        drop(ended);
        // A yes that crossed a stop begins nothing.
        yes && !stop.stopped()
    }

    fn event(&self, line: &str) {
        event(line);
    }

    fn note(&self, words: &str) {
        self.wishes.make(Wish::Note(words.to_string()));
    }

    fn tell(&self, kind: &str, words: &str, about: &[String]) {
        if let Some(tells) = self.tells.get() {
            tells(kind, words, about);
        }
    }

    fn changed(&self) {
        self.beat.changed();
        self.stays_awake();
    }
}

impl Follows for Window {
    fn playbook(&self, book: &Playbook) -> Result<(), String> {
        let open = self.wishes.seen().deck.filter(|(id, _)| *id == book.deck_id);
        playbooks::save_in(&self.root, book, &open.map_or_else(|| "the deck".to_string(), |(_, name)| name))
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        self.books.with(step);
    }

    fn undone(&self, write: &CrewWrite) {
        if write.kind == BOOK {
            self.wishes.make(Wish::Does(Box::new(shelf::changed)));
        }
        if write.resource.starts_with("skill:") {
            let of = write.clone();
            let does = move |app: &mut _| {
                helpers::skill_undone(app, &of.path, of.after.as_deref(), of.before.as_deref());
            };
            self.wishes.make(Wish::Does(Box::new(does)));
        }
        if let Some(deck) = write.resource.strip_prefix("brain:").map(str::to_string) {
            self.wishes.make(Wish::Does(Box::new(move |app| helpers::package_undone(app, &deck))));
        }
    }
}

impl Window {
    /// `startCrew(brief, profile, by)`: the conversation it runs in. `by` is who starts it, when it is not the person's own hand:
    /// the brief is then that one's words and never theirs.
    ///
    /// The conversation is the window's to make, its crew the engine's to begin, and only then is the brief said: a root that
    /// answered before its profile stood would run under none.
    fn started(&self, brief: &str, profile: &RunProfile, by: Option<&str>) -> Result<String, String> {
        const CLOSED: &str = "The window closed.";
        let crews = self.crews.get().ok_or(CLOSED)?;
        let id = self.asks(Wish::Fresh).ok_or(CLOSED)??;
        crews.reviews().outside().mark_here(&id);
        crews.begin(&id, profile)?;
        // The connection the person chose is the run's to its end, whatever becomes of the conversation's file.
        let on = App::chosen(self).map(|connection| connection.id).unwrap_or_default();
        if on.is_empty() || !crews.begins_on(&id, &on) {
            crews.stop(&id);
            crews.forget_crew(&id);
            return Err("What the swarm runs on could not be kept on this computer, so it was not begun.".to_string());
        }
        // The phone's next default for this profile: the minutes the person just chose.
        desk::remember(&*self.files, profile);
        let open = self.wishes.seen().deck;
        let deck = |id: &str| open.as_ref().filter(|(of, _)| of == id).map(|(_, name)| name.clone());
        let mut words = carry_on::opening(brief, profile, by, &deck);
        let about = manager::is_about(profile, open.as_ref().map(|(id, _)| id.as_str()));
        if let Some(on) = &about {
            crews.is_about(&id, on);
        }
        // A run that goes on by itself on one deck works on its goals, and what was asked for is the first of them.
        if let Some(on) = about.filter(|_| manager::works(profile)) {
            let who = if by.is_some() { CLAUDE } else { PERSON };
            words.extend(crews.works_for(&id, &on, (who, brief)).map(|goal| format!("\n\n({goal})")));
        }
        let parts = profile.sanitised().parts;
        let plan = (!parts.is_empty()).then(|| crew_carry_on::seed(&parts));
        let (conversation, by) = (id.clone(), by.unwrap_or_default().to_string());
        let said = self.asks(|to| Wish::Say { conversation, words, by, on, plan, to });
        if said == Some(true) {
            return Ok(id);
        }
        // Nothing was said under it: a crew with a clock that runs for nobody.
        crews.stop(&id);
        crews.forget_crew(&id);
        Err("Ai could not be asked: the panel turned to something else.".to_string())
    }
}

impl Begins for Window {
    fn begin(&self, brief: &str, profile: &RunProfile) -> Result<(), String> {
        self.started(brief, profile, None).map(|_| ())
    }

    fn stops(&self, conversation: &str) {
        let conversation = conversation.to_string();
        let done = self.asks(|to| {
            Wish::Does(Box::new(move |app| {
                hands::stops_on(app, &conversation);
                let _ = to.send(());
            }))
        });
        // None: the window closed, and its answer with it.
        done.unwrap_or_default();
    }

    fn asks(&self) -> Vec<Ask> {
        self.wishes.seen().asks.to_vec()
    }

    fn decide(&self, answer: &Decide, device: &str) -> Result<String, String> {
        let (answer, device) = (answer.clone(), device.to_string());
        let done = self.wishes.does(move |app| remote::decided(app, &answer, &device));
        done.unwrap_or_else(|| Err("The window closed.".to_string()))
    }
}

/// The crews, as the page and the conversation's run have them.
pub struct Runs {
    crews: Crews,
    window: Arc<Window>,
    /// Heavy Swarm, once the person's switch is on and it was started.
    swarms: Arc<OnceLock<Swarms>>,
    standing: Arc<Standing>,
    /// The reports of the nights: made on a desk, read anywhere.
    nights: Nights,
    /// Whether agents run here (`Crews.here`): on a desk.
    agents: bool,
}

/// Made for `app`'s window, whose folder is `root`: nothing of a crew runs until the person or Ai starts one, but what the app
/// closed under is taken up again, and the schedules' clock begins. On a phone or a tablet no agent runs, and Sleep does.
pub fn runs(
    app: &mut shell::App,
    root: &DataRoot,
    kept: (&Talks, &Traces),
    models: &Models,
    (place, helpers): (&Place, Helpers),
) -> Arc<Runs> {
    let (desk, awake, login) = (place.runs_agents(), place.awake, place.login);
    let calls = app.with(|host: &mut Host, _| host.calls());
    let (books, zone, version) = (app.books.clone(), app.zone, app.version.clone());
    let mut made = None;
    page::runs(app, |wishes, beat| {
        let files = Arc::new(AiFiles::new(root.clone()));
        let swarms = Arc::<OnceLock<Swarms>>::default();
        let window = Arc::new(Window {
            wishes,
            beat,
            root: root.clone(),
            files: files.clone(),
            talks: kept.0.clone(),
            models: models.clone(),
            calls,
            books,
            tells: OnceLock::new(),
            awake: Arc::new(Awake::new(root.clone())),
            crews: OnceLock::new(),
            swarms: swarms.clone(),
            zone,
        });
        let crews = Crews::new(window.clone(), files, kept.1.clone(), &version);
        let _ = window.crews.set(crews.clone());
        let kept = (window.wishes.clone(), window.beat.clone());
        let secrets = models.secrets.clone();
        let learns = Learning::new(crews.clone(), window.wishes.clone());
        let on = (zone, awake, login);
        let brains = Arc::new(Brains::new(kept, root.clone(), secrets, window.books.clone(), on, learns.clone()));
        let sleep = Sleep::new(crews.clone(), brains.clone(), desk);
        let (of, on, root) = (crews.clone(), sleep.clone(), root.clone());
        let makes = Box::new(move || Swarms::new(of.clone(), on.clone(), brains.clone(), root.clone(), desk));
        let standing = Arc::new(Standing { root: window.root.clone(), made: swarms.clone(), makes });
        let asleep = Asleep { sleep, wishes: window.wishes.clone() };
        let nights = Nights::new(crews.clone(), window.clone());
        let runs = Arc::new(Runs { crews, window, swarms, standing: standing.clone(), nights, agents: desk });
        made = Some(runs.clone());
        page::Made {
            engine: runs,
            sleep: Some(Arc::new(asleep)),
            swarm: desk.then_some(standing as Arc<dyn Campaigns>),
            learns: Some(Arc::new(learns)),
        }
    });
    let runs = made.unwrap_or_else(|| unreachable!("they are made as they are asked for"));
    if !desk {
        return runs;
    }
    let (policy, tools) = (Policy::new(runs.clone()), Tools::new(runs.clone(), helpers));
    app.with(|host: &mut Host, _| {
        host.crews = Box::new(policy);
        host.join(Box::new(tools));
    });
    runs
}

impl Runs {
    /// What waits in the tray, as a paired phone is sent it.
    #[cfg(test)]
    pub(crate) fn phone_asks(&self) -> Vec<Ask> {
        self.window.wishes.seen().asks.to_vec()
    }

    /// The crews themselves.
    pub fn crews(&self) -> &Crews {
        &self.crews
    }

    pub(crate) fn window(&self) -> &Arc<Window> {
        &self.window
    }

    /// Ai's files, as everything that runs reads and writes them.
    pub fn files(&self) -> Arc<AiFiles> {
        self.window.files.clone()
    }

    /// A crew begun in the person's name by whoever `by` says (`startCrew`): the conversation it runs in. It waits for the window.
    pub fn starts(&self, brief: &str, profile: &RunProfile, by: &str) -> Result<String, String> {
        self.window.started(brief, profile, Some(by))
    }

    /// `AiState.stopCrew(conversation)`: its crew stopped from elsewhere than the panel: its agents, and its orchestrator where that is
    /// answering. It waits for the window.
    pub fn stops(&self, conversation: &str) {
        self.window.stops(conversation);
        self.crews.stop(conversation);
    }

    /// A draft of Heavy Swarm's decided by Claude at the desk, for the person.
    pub fn decides(&self, row: (&str, i32), to: JournalOutcome, why: &str, law: &dyn Fn() -> Option<String>) -> String {
        self.standing.decides(row, to, why, law)
    }

    /// The morning report as the person reads it, `back` pages before the first, for Claude at the desk. It waits for the window.
    /// The desk's alone, as it is.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn report(&self, back: usize) -> Result<String, String> {
        use neue_ai::swarm::Local;

        let read =
            self.nights.read().ok_or("The library cannot be read now, so what the reports are of is not known.")?;
        let window = &self.window;
        let says = neue_pages::nights::Says {
            deck: &|id| brain_work::deck_name(&window.wishes, id),
            when: &|at| Local::of(at, (window.zone)(at)).words,
            assistant: &window.name(),
        };
        neue_pages::nights::told(&read, back, &says)
    }

    /// Whether Heavy Swarm runs.
    pub fn swarms(&self) -> bool {
        self.swarms.get().is_some()
    }

    /// Its campaigns, where it does.
    pub fn campaigns(&self) -> Option<Swarms> {
        self.swarms.get().cloned()
    }

    /// What a paired phone reaches of what runs.
    pub fn on_desk(&self) -> OnDesk {
        OnDesk::new(self.crews.clone(), self.swarms.clone(), self.window.clone())
    }

    /// Claude at the desk is told with `tells` from now on.
    pub fn tells_by(&self, tells: impl Fn(&str, &str, &[String]) + Send + Sync + 'static) {
        let _ = self.window.tells.set(Box::new(tells));
    }

    /// At launch, while Ai is on: what the app closed under is taken up again, and the schedules' clock begins.
    ///
    /// `heavy`: Heavy Swarm's switch is on, and the campaigns that ran are taken up too.
    pub fn launch(&self, heavy: bool) {
        let (nights, desk) = (self.nights.clone(), self.agents);
        let (crews, standing, root) = (self.crews.clone(), self.standing.clone(), self.window.root.clone());
        away("ai-crews-launch", move || {
            crews.reopen();
            // Once a day, and never in a preview, whose crews are not the person's own (B814).
            if neue_core::edition::SWITCHED {
                crews.start_clearing(move || neue_store::start::began(&root));
            }
            crews.owed_reports();
            if crews.schedules().any_here() {
                crews.start_schedules();
            }
            if heavy {
                Campaigns::switched(&*standing, true);
            }
            // After what the app closed under was taken up again: that goes on, and its night is not over. A phone's runs are none.
            if desk {
                nights.start(if cfg!(test) { Duration::from_millis(50) } else { nights::EVERY });
            }
        });
    }

    /// A conversation begun on this desk: marked before anything in it can spawn, its record's mark written off the window's
    /// thread.
    pub fn begun_here(&self, conversation: &str) {
        self.crews.reviews().outside().mark_here(conversation);
        let (crews, id) = (self.crews.clone(), conversation.to_string());
        away("ai-crew-begun", move || {
            if let Err(why) = crews.reviews().outside().begun_here(&id) {
                event(&format!("crews: {id} could not be marked as begun here: {why}"));
            }
        });
    }

    /// What `from` read from outside the app is `to`'s too, which carries its summary.
    pub fn carries(&self, from: &str, to: &str) {
        self.begun_here(to);
        if let Err(why) = self.crews.reviews().outside().carry(from, to) {
            event(&format!("crews: what {from} read from outside is not written down for {to}: {why}"));
        }
    }
}

/// How often a scheduled run's report is put in once more where its conversation does not read, and how long after.
const AGAIN: u32 = 5;
const A_MOMENT: Duration = Duration::from_secs(1);

/// A scheduled run's report put into its conversation on the window's thread, `again` more times where that does not read: another program may hold
/// the file. Then it is said where the report stands, for it is lost to nobody.
fn puts_in(wishes: &Wishes, talks: Talks, (conversation, words, now): (String, String, i64), again: u32) {
    let next = wishes.clone();
    wishes.make(Wish::Does(Box::new(move |app| {
        if app.with(|ai: &mut AiState, app| ai.takes_report(app, &conversation, &words, now)) {
            return;
        }
        if let Some(run) = talks.stored(&conversation) {
            return talks.save(&schedules::reported(&run, &words, now));
        }
        // One that the person deleted wants no report.
        if !talks.unread(&conversation) {
            return;
        }
        if again > 0 {
            return away("neue-report-again", move || {
                thread::sleep(A_MOMENT);
                puts_in(&next, talks, (conversation, words, now), again - 1);
            });
        }
        // Its id has the schedule's in it, and its crew goes by the same.
        let place = format!("ai/{}/{}", crew_log::FOLDER, ai_memory::safe_id(&conversation));
        event(&format!("schedules: the report of {conversation} was not put in, for its conversation does not read; it is in {place}"));
        // With Ai turned off meanwhile nothing speaks of it: the log has it.
        if app.settings().ai.enabled {
            app.note(format!(
                "A scheduled run ended, and its report could not be put into its conversation, whose file does not read. The report is in {place}, in the app's folder."
            ));
        }
    })));
}

/// `does` on a thread of its own, that nobody waits for.
pub fn away(name: &str, does: impl FnOnce() + Send + 'static) {
    if let Err(why) = thread::Builder::new().name(name.to_string()).spawn(does) {
        event(&format!("{name}: no thread could be begun: {why}"));
    }
}

impl page::Engine for Runs {
    fn with_ai(&self, on: bool, heavy: bool) {
        if on {
            return self.launch(heavy);
        }
        let standing = self.standing.clone();
        away("ai-swarm-off", move || Campaigns::switched(&*standing, false));
    }

    fn shown(&self, conversation: &str) -> Option<CrewSnapshot> {
        self.crews.shown(conversation)
    }

    fn arrived(&self, conversations: &[String]) -> Result<(), String> {
        if !self.agents {
            return Ok(());
        }
        self.crews.reviews().outside().all_arrived(conversations)
    }

    fn waits(&self, conversation: &str) -> Option<i64> {
        self.crews.waits(conversation)
    }

    fn used(&self, conversation: &str) -> Option<f64> {
        self.crews.budgeted(conversation)?.shown_used()
    }

    fn cut_off(&self, conversation: &str) -> Option<String> {
        self.crews.cut_off(conversation)
    }

    fn profiled(&self, conversation: &str) -> bool {
        self.crews.profile_of(conversation).is_some()
    }

    fn outlives(&self, conversation: &str) -> bool {
        // A lesson's own crew has no budget, and its answer is the lesson.
        let budget = |profile: RunProfile| profile.budget.kind != NONE;
        self.crews.budgeted(conversation).is_some() && self.crews.profile_of(conversation).is_some_and(budget)
    }

    fn working(&self) -> Vec<(String, usize)> {
        let count = |(id, crew): (String, CrewSnapshot)| Some((id, crew.active().count())).filter(|(_, n)| *n > 0);
        self.crews.all_shown().into_iter().filter_map(count).collect()
    }

    fn tray(&self) -> Vec<Row> {
        let rows = self.crews.tray().rows().into_iter();
        rows.map(|r| Row {
            id: r.id,
            conversation: r.conversation,
            who: r.who,
            title: r.title,
            detail: r.detail,
            whole: r.whole,
        })
        .collect()
    }

    fn reply(&self, question: &str, yes: bool) {
        self.crews.tray().reply(question, yes);
    }

    fn stop(&self, conversation: &str) {
        self.crews.stop(conversation);
    }

    fn studying(&self, deck: &str) -> Vec<String> {
        self.crews.studying(deck)
    }

    fn unscheduled(&self, deck: &str) -> Result<bool, String> {
        self.crews.schedules().loses_deck(deck)
    }

    fn stop_all(&self) {
        self.crews.stop_all();
    }

    fn cancel(&self, conversation: &str, task: &str) {
        self.crews.cancel(conversation, task);
    }

    fn reviewed(&self) -> u64 {
        self.crews.reviews().revision()
    }

    fn restore(&self, conversation: &str) {
        self.crews.restore(conversation);
    }

    fn resume(&self, conversation: &str, task: &str) -> Option<String> {
        self.crews.resume(conversation, task)
    }

    fn writes(&self, conversation: &str) -> Vec<CrewWrite> {
        self.crews.reviews().of(conversation)
    }

    fn left_behind(&self) -> Vec<(String, Vec<CrewWrite>)> {
        self.crews.reviews().left_behind()
    }

    fn outside_waits(&self) -> Vec<(String, Vec<CrewWrite>)> {
        self.crews.reviews().outside_waits()
    }

    fn proved(&self) -> Vec<(String, Vec<CrewWrite>)> {
        self.crews.reviews().proved()
    }

    fn knows(&self, conversation: &str) -> bool {
        self.crews.reviews().is_known(conversation)
    }

    fn proves(
        &self,
        conversation: &str,
        was: &CrewWrite,
        proven: (&[String], &str),
        stands: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        self.crews.reviews().proves(conversation, was, proven, stands)?;
        self.window.beat.changed();
        Ok(())
    }

    fn taken_back(&self, resource: &str) -> Option<Vec<String>> {
        self.crews.reviews().taken_back(resource)
    }

    fn waits_for_later(&self, conversation: &str, n: i32) -> bool {
        self.crews.reviews().waits_for_later(conversation, n)
    }

    fn review(&self, conversation: &str) -> Option<Vec<CrewWrite>> {
        self.crews.reviews().read(conversation)
    }

    fn desk(&self) -> Option<String> {
        self.crews.schedules().id()
    }

    fn names_desk(&self) -> Option<String> {
        self.crews.schedules().desk().ok()
    }

    fn gone(&self, conversation: &str) -> Result<(), String> {
        // A save already on its way would bring the file back: the deletion goes in after it.
        self.window.talks.delete(conversation);
        self.crews.delete(conversation)?;
        self.window.beat.changed();
        Ok(())
    }

    fn keep(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.crews.reviews().keep_pressed(conversation, n)?;
        self.window.beat.changed();
        Ok(())
    }

    fn undo(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.crews.reviews().undo(conversation, n, &*self.window, now())?;
        self.window.beat.changed();
        Ok(())
    }

    fn takes_out(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.crews.reviews().takes_out(conversation, n, &*self.window, now())?;
        self.window.beat.changed();
        Ok(())
    }

    fn elsewhere(&self, conversation: &str) -> Vec<CrewHistory> {
        self.crews.elsewhere(conversation)
    }

    fn cleared(&self, conversation: &str) -> Vec<EndedCrew> {
        self.crews.cleared(conversation)
    }

    fn routed(&self) -> Option<Routed> {
        let of = self.crews.routed()?;
        Some(Routed { roles: of.roles, priced: of.priced, plan: of.plan })
    }

    fn start(&self, form: &Fields) -> Result<(), String> {
        self.crews.start_swarm(form, &*self.window).map(|_| ())
    }

    fn keeps_awake(&self) -> bool {
        self.window.awake.is_on()
    }

    fn keep_awake(&self, on: bool) -> Result<(), String> {
        let kept = self.window.awake.choose(on);
        self.window.stays_awake();
        kept
    }

    fn schedules(&self) -> Vec<page::Standing> {
        let kept = self.crews.schedules();
        let desk = kept.this_desk();
        let one = |(schedule, runs): (Schedule, bool)| {
            let here = desk.as_ref() == Some(&schedule.desk);
            page::Standing { schedule, here, runs }
        };
        kept.standing().into_iter().map(one).collect()
    }

    fn models(&self, connection: &AiConnection) -> Vec<String> {
        self.crews.live_models(connection).unwrap_or_default()
    }

    fn pause(&self, schedule: &str, paused: bool) -> Result<(), String> {
        self.crews.schedules().pause(schedule, paused)
    }

    fn delete(&self, schedule: &str) -> Result<(), String> {
        self.crews.schedules().delete(schedule)
    }

    fn confirm(&self, schedule: &str) -> Result<bool, String> {
        self.crews.confirm_schedule(schedule, &Stop::new())
    }

    fn nights(&self) -> Option<Read> {
        self.nights.read()
    }

    fn take_over(&self, schedule: &str, device: &str) -> Result<bool, String> {
        self.crews.take_schedule_over(schedule, device, &Stop::new())
    }

    fn seat(
        &self,
        player: Box<dyn MatchPlayer>,
        of: &str,
        seat: usize,
        ends: Arc<dyn Fn() + Send + Sync>,
    ) -> Box<dyn MatchPlayer> {
        Box::new(CrewSeat::new(player, self.crews.clone(), of, seat, ends))
    }

    fn forget(&self) {
        self.crews.forget();
    }
}

#[cfg(test)]
#[path = "crews_tests.rs"]
pub(crate) mod tests;
