//! Ai's answers on the desk: the panel's run ([`neue_pages::ai::run::Run`]) made of a conversation that runs
//! ([`neue_ai::talk`]). The panel knows no provider and the conversation no page, so what turns one into the other is here.
//!
//! - **The tools are the window's** ([`neue_pages::tools`]): each call of the run waits for the window, and no longer than the run.
//!   A plan's command-line app reaches them through a server of the run's own, gone when it ends.
//! - **A conversation may have a crew** ([`super::crews`]): the run is its root, and what it spends and reads is its crew's.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_ai::crews::LookedAt;
use neue_ai::crews::running::{Crews, runs_as_cli};
use neue_ai::helper::{self, Checked as Found, Helper};
use neue_ai::helping::{Places, Reaching};
use neue_ai::judged::Judged;
use neue_ai::mcp_desk::{self, McpHandle};
use neue_ai::private_folders;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::{Files, kept};
use neue_ai::talk::{self, Desk, Talk, Talker};
use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::{ModelBackend, ToolRunner};
use neue_core::ai::ai_modes;
use neue_core::ai::chat::{AiSession, ChatTurn, MODE_DUEL, Part, Role, Usage};
use neue_core::ai::check::fact_check;
use neue_core::ai::chessy::chessy_voice;
use neue_core::ai::claude_tools;
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::schedules;
use neue_core::ai::goal_tools;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::memory::persona;
use neue_core::ai::prompt::prompt_builder::{self, Setup};
use neue_core::ai::providers::providers;
use neue_core::ai::queued::Queued;
use neue_core::ai::skills::built_in_skills;
use neue_core::ai::skills::skills::{self, Skill};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::operator::claude_channel;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;
use neue_pages::ai::AiState;
use neue_pages::ai::run::{Answer, Begin, Checked, Checking, Inbox, Problem, Run, Told, Work};
use neue_pages::shell::App;
use neue_pages::tools::helpers::Helpers;
use neue_pages::tools::{Caller, Calls, Ends, Host, Runner, soul_of};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::crews::{self, Runs};
use super::model::Models;
use super::{Place, event, scores};

/// How what an earlier version said in front of each message began: it had no tools, and a conversation keeps it for good.
const HAD_NONE: &str = "In this version of the app you have no tools,";
/// Said once in such a conversation, now that there are.
const HAS: &str = "You have the app's tools now: what earlier messages here say of having none is no longer so. One that is not in \
                   this version yet says so when it is called.";

/// Ai answers in `app`'s panel from now on, its conversations kept in `root` and its keys with the app's others, and its
/// crews run. On a phone or a tablet there are no crews: what the panel's conversation asks of a helper, an advisor and Shootout's judge
/// is asked by itself.
pub fn answers(app: &mut App, root: DataRoot, secrets: Secrets, place: &Place) -> Arc<Runs> {
    let desk = place.runs_agents();
    let folder = |root: &DataRoot| Some(root.file_to_write("ai").ok()?.parent()?.to_path_buf());
    let own = root.of_this_computer().ok().and_then(|own| folder(&own));
    if let (Some(data), Some(own)) = (folder(&root), own) {
        // The keys a version before 1.0.99 kept in Ai's folder are moved to their own, before any is asked for.
        private_folders::secrets_file(&data, if desk { "credentials.json" } else { "credentials.bin" });
        // Its folder emptied of what a crash left, once a launch and before anything runs in it.
        if desk && let Err(why) = private_folders::prepare_cli_run(&data, &own) {
            event(&format!("the command-line apps' folder could not be made: {why}"));
        }
    }
    let clock = Arc::new(Here { ahead: app.zone });
    let (talks, traces) = (Talks::new(root.clone()).logged(event), Traces::new(root.clone(), clock));
    let models = Models::new(root.clone(), secrets.clone(), desk).held_to(app.ai_now.clone());
    let reaching = helps(app, &models, &traces);
    let calls = app.with(|host: &mut Host, _| host.calls());
    let coded = Helpers::new(reaching.clone(), calls);
    let runs = crews::runs(app, &root, (&talks, &traces), &models, (place, coded));
    let mut talker = Talker::new(talks, traces.clone());
    if desk {
        let _ = reaching.crews.set(runs.crews().clone());
        app.models = Some(Arc::new(Judged::new(reaching, runs.crews().clone(), now())));
        talker = talker.with_crews(runs.crews().clone());
    } else {
        app.models = Some(reaching);
    }
    scores::asked(app, models.clone(), traces);
    // What Ai's tools read of the web: an address that is not a public page's is refused, and so is a way to one.
    let page = |url: &str| neue_ai::web::page(&mut neue_ai::web::network(&Stop::new()), url);
    neue_pages::tools::read_by(app, Arc::new(page));
    let own = desk.then(|| runs.clone());
    let version = app.version.clone();
    app.with(|ai: &mut AiState, _| {
        ai.reaches(place.ways.clone(), Some(secrets));
        ai.runs_on(Box::new(Desktop {
            version,
            root,
            talker,
            models,
            runs: own,
            talk: None,
            served: None,
            checks: None,
            looked: None,
            of_a_run: false,
        }));
    });
    runs
}

/// The tools that ask a model for themselves, joined. A helper and an advisor are among them for where no crew runs: the crews'
/// tools are joined after these, and answer for them. What asks is Shootout's too.
fn helps(app: &mut App, models: &Models, traces: &Traces) -> Arc<Reaching> {
    let (makes, keys, held) = (models.clone(), models.secrets.clone(), models.secrets.clone());
    let reaching = Arc::new(Reaching {
        backend: Box::new(move |connection, served, stop| makes.backend(connection, served, stop)),
        key: Box::new(move |name| keys.get(name)),
        secrets: Box::new(move || held.values()),
        version: app.version.clone(),
        traces: Arc::new(traces.clone()),
        places: Places::default(),
        picked: Mutex::default(),
        crews: OnceLock::new(),
    });
    app.with(|host: &mut Host, _| {
        let calls = host.calls();
        host.join(Box::new(Helpers::new(reaching.clone(), calls)));
    });
    reaching
}

/// `files.soul(name)`: who Ai is, written the first time it is read and never over one that could not be.
pub fn soul(files: &AiFiles, name: &str) -> String {
    // Read and judged in one look: another thread's, that found it in between, would let the default go over it (B1418).
    let Ok(kept) = kept(files, persona::FILE) else { return persona::default(name) };
    let (soul, writes) = soul_of(kept, name);
    if writes && let Err(why) = files.write(persona::FILE, Some(&soul)) {
        event(&format!("who Ai is could not be written down: {why}"));
    }
    soul
}

/// The desk's clock, and how far its day is ahead of UTC.
struct Here {
    ahead: fn(i64) -> i64,
}

impl Clock for Here {
    fn now(&self) -> i64 {
        now()
    }

    fn today(&self) -> String {
        let at = now();
        prep_plan::iso_of((at + (self.ahead)(at)).div_euclid(86_400_000))
    }
}

pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// Why a swarm's last answer was not looked at, under it.
const NOTHING_LEFT: &str = "the swarm's budget is spent";

/// How often it is looked whether a swarm's run is over.
const LOOKS: Duration = Duration::from_millis(500);

/// Whether the run of `conversation`'s crew came to its end, waited for until `stop`.
fn is_over(crews: &Crews, conversation: &str, stop: &Stop) -> bool {
    while crews.budgeted(conversation).is_some() {
        if stop.wait(LOOKS) {
            return false;
        }
    }
    !stop.stopped()
}

/// The window's tools as a run calls them, each wait ended with `stop`.
pub fn runner(calls: &Calls, stop: &Stop) -> Runner {
    lined(calls, stop, None, None)
}

/// The same for the panel's own run, in the name of the conversation `line` when Claude opened it: nothing else gives a call that
/// name, by which alone Ai's word to Claude is answered. `of` is the conversation whose own run it is, which its tools read wherever it
/// goes on ([`neue_pages::ai::apart`]).
fn lined(calls: &Calls, stop: &Stop, of: Option<String>, line: Option<String>) -> Runner {
    let stop = stop.clone();
    let until = move |end: Ends| Box::new(stop.also(end)) as Box<dyn std::any::Any>;
    Runner {
        calls: calls.clone(),
        caller: Arc::new(move || Caller { claude_line: line.clone(), of: of.clone(), ..Caller::default() }),
        until: Box::new(until),
    }
}

/// The panel's run.
struct Desktop {
    /// The app's own.
    version: String,
    root: DataRoot,
    talker: Talker,
    models: Models,
    /// The crews; none on a phone, and in a test of the conversation alone.
    runs: Option<Arc<Runs>>,
    /// The conversation under way.
    talk: Option<Talk>,
    /// The tools as a command-line app reaches them, while it runs.
    served: Option<McpHandle>,
    /// The last answer looked at, while it is.
    checks: Option<Checks>,
    /// Held while the last answer of a swarm's run is looked at, and while it is put right.
    looked: Option<LookedAt>,
    /// The answer under way, or the last there was, is one of a swarm's run.
    of_a_run: bool,
}

/// A check under way: of which conversation's answer, what it comes to, and what ends it.
struct Checks {
    /// It looks, and waits for no run's end any more.
    looks: Arc<AtomicBool>,
    session: String,
    at: usize,
    from: Receiver<Option<Found>>,
    stop: Stop,
}

impl Drop for Checks {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

impl Run for Desktop {
    fn another(&self) -> Option<Box<dyn Run>> {
        // Beside the panel only a swarm's orchestrator works, and there are none without the crews.
        self.runs.as_ref()?;
        Some(Box::new(Desktop {
            version: self.version.clone(),
            root: self.root.clone(),
            talker: self.talker.clone(),
            models: self.models.clone(),
            runs: self.runs.clone(),
            talk: None,
            served: None,
            checks: None,
            looked: None,
            of_a_run: false,
        }))
    }

    fn begin(&mut self, begin: Begin) -> Result<(), String> {
        let Begin { mut session, connection, prefs, device, strength, names, work, mut tools, calls, inbox, waker } =
            begin;
        // A deck's goals are spoken of by the run that works on them alone.
        if self.runs.as_ref().is_some_and(|runs| runs.crews().works_on_goals(&session.id)) {
            tools.extend(goal_tools::all());
        }
        if let Some(crews) = self.runs.as_ref().map(|runs| runs.crews()).filter(|_| work == Work::Answer) {
            // What is still looked at is an answer that this one follows: of a run its last is looked at alone.
            if self.of_a_run {
                (self.checks, self.looked) = (None, None);
            }
            self.of_a_run = crews.budgeted(&session.id).is_some();
            crews.goes_its_own_way(&session.id);
        }
        let stop = Stop::new();
        let cli = runs_as_cli(&connection);
        let line = claude_line(&session, &work, &tools);
        let of = Some(session.id.clone());
        let served = if cli {
            // What this run is offered and no more: the window refuses the rest whatever is called.
            let offered = talk::offered(&tools, &session.mode, &prefs, &connection, line.is_some());
            let (calls, stop, of, line) = (calls.clone(), stop.clone(), of.clone(), line.clone());
            let runners =
                Box::new(move || Box::new(lined(&calls, &stop, of.clone(), line.clone())) as Box<dyn ToolRunner>);
            let name = providers::by_id(Some(&connection.provider)).map_or("it", |p| p.label);
            let cannot = |why| format!("The app could not open its tools to {name}: {why}");
            Some(mcp_desk::own(&self.version, offered, runners).map_err(cannot)?)
        } else {
            None
        };
        let model = self.models.backend(&connection, served.as_ref(), &stop)?;
        if session.system.is_empty() {
            // Written once, and never again for this conversation.
            session.system = self.instructions(&prefs, &session, names, (cli, device));
            if let Some(runs) = &self.runs {
                runs.begun_here(&session.id);
            }
        }
        told_of_tools(&mut session);
        let tells_claude = line.is_some();
        let tools_of = lined(&calls, &stop, of, line);
        let standing = Standing { calls, connection: connection.clone(), stop: stop.clone() };
        let work = match work {
            Work::Answer => talk::Work::Answer,
            Work::Correction => talk::Work::Correction,
            Work::Summary(focus) => talk::Work::Summary { focus },
            Work::Fresh => talk::Work::Fresh,
        };
        let looked = self.looked.take();
        let talk = self.talker.begin(talk::Begin {
            session,
            connection,
            prefs,
            model,
            stop,
            tools,
            runner: Box::new(tools_of),
            desk: Box::new(standing),
            inbox: Arc::new(Queue(inbox)),
            wake: Arc::new(move || waker.wake()),
            strength,
            rounds: None,
            work,
            tells_claude,
        })?;
        // Refused before this, the tools' door has closed again with it.
        (self.talk, self.served, self.looked) = (Some(talk), served, looked);
        Ok(())
    }

    fn next(&mut self) -> Option<Told> {
        Some(match self.talk.as_ref()?.next()? {
            talk::Told::Event(event) => Told::Event(event),
            talk::Told::Session(session) => Told::Session(session),
            // Told of a conversation begun afresh alone, and an answer is all that is asked for here.
            talk::Told::Summed(summary) => Told::Summed(summary),
            talk::Told::Over { problem, out_of_steps } => {
                self.talk = None;
                self.served = None;
                self.puts_right_no_more();
                let problem = problem.map(|why| Problem { message: why.message, auth: why.auth });
                Told::Over { problem, out_of_steps }
            }
        })
    }

    /// Only a tool asks, and the window's own answers that.
    fn answer(&mut self, _: u64, _: Answer) {}

    fn stop(&mut self) -> Option<AiSession> {
        self.lets_go(Talk::stop)
    }

    fn closes(&mut self) -> Option<AiSession> {
        let left = self.lets_go(Talk::leave);
        let until = Instant::now() + CLOSING;
        if !self.talker.talks().settle_within(CLOSING) {
            crate::event("closing: a conversation was not kept in time");
        }
        let rest = until.saturating_duration_since(Instant::now());
        if self.runs.as_ref().is_some_and(|runs| !runs.crews().settle_within(rest)) {
            crate::event("closing: a swarm's log was not kept in time");
        }
        left
    }

    /// What waits is let go, and what is being written now is waited for: its file is there to be deleted then.
    fn forget(&mut self) {
        let talks = self.talker.talks();
        talks.forget_saves();
        talks.settle();
        if let Some(runs) = &self.runs {
            runs.crews().forget();
        }
    }

    fn clear_results(&mut self, turn: i32) -> bool {
        self.talk.as_ref().is_some_and(|talk| {
            talk.change(|session| {
                session.cleared_before = turn;
                session.context = 0;
            })
        })
    }

    fn reported(&mut self, words: &str, now: i64) -> bool {
        self.talk
            .as_ref()
            .is_some_and(|talk| talk.change(|session| *session = schedules::reported(session, words, now)))
    }

    fn reads_queue(&self) -> bool {
        self.talk.as_ref().is_some_and(Talk::reads_queue)
    }

    fn check(&mut self, of: Checking) -> bool {
        (self.checks, self.looked) = (None, None);
        let Some(at) = helper::due(&of.session, &of.prefs, of.asked) else { return false };
        // A plan's command-line app runs its own loop, and one that cannot be asked checks nothing.
        if runs_as_cli(&of.connection) {
            return false;
        }
        let stop = Stop::new();
        let Ok(model) = self.models.backend(&of.connection, None, &stop) else { return false };
        // Of a swarm's run its last answer alone is looked at, within its budget: what that costs, and an answer put right by it, are the run's.
        let run = self.runs.as_ref().filter(|_| self.of_a_run).map(|runs| runs.crews().clone());
        let (to, from) = channel();
        let looked = run.as_ref().map(|crews| crews.looked_at(&of.session.id));
        let (session, traces, ends) = (of.session.id.clone(), self.talker.traces().clone(), stop.clone());
        let mut tools_of = runner(&of.calls, &stop);
        let clock = self.talker.traces().clock();
        let begun = Arc::new(AtomicBool::new(run.is_none()));
        let looking = begun.clone();
        let looks = move || {
            let mut model: Box<dyn ModelBackend> = match &run {
                Some(crews) => crews.beside((&of.session.id, ROOT), &of.connection, model, clock),
                None => model,
            };
            let mut helper = Helper {
                session: &of.session.id,
                connection: &of.connection,
                prefs: &of.prefs,
                model: &mut *model,
                tools: &of.tools,
                runner: &mut tools_of,
                traces: &traces,
                stop: &stop,
            };
            let table = of.session.mode == MODE_DUEL;
            let id = of.session.id.as_str();
            let looks = |helper: &mut Helper<'_>| {
                helper.check(&of.session.turns[at].text(), &of.cards, table, of.session.deck_id.as_deref())
            };
            let found = match &run {
                None => looks(&mut helper),
                // The next answer ends this look, where the run goes on.
                Some(crews) if !is_over(crews, id, &stop) => None,
                Some(crews) if crews.is_spent(id) => {
                    let why = fact_check::not_made(NOTHING_LEFT);
                    Some(Found { claims: vec![why], spent: Usage::default(), complete: true })
                }
                Some(crews) => {
                    looking.store(true, Ordering::SeqCst);
                    of.waker.wake();
                    crews.settles_with(id);
                    looks(&mut helper)
                }
            };
            let _ = to.send(found);
            of.waker.wake();
        };
        if let Err(why) = thread::Builder::new().name("ai-fact-check".into()).spawn(looks) {
            event(&format!("an answer could not be checked: {why}"));
            return false;
        }
        self.checks = Some(Checks { looks: begun, session, at, from, stop: ends });
        self.looked = looked;
        true
    }

    fn checked(&mut self, on: Option<&AiSession>, now: i64) -> Checked {
        let Some(checks) = &self.checks else { return Checked::Nothing };
        let found = match checks.from.try_recv() {
            Err(TryRecvError::Empty) => return Checked::Waits,
            // One that broke down has checked nothing.
            Err(TryRecvError::Disconnected) => None,
            Ok(found) => found,
        };
        let Some(checks) = self.checks.take() else { return Checked::Over };
        let looked = self.looked.take();
        let on = on.filter(|s| s.id == checks.session);
        let Some((found, on)) = found.zip(on) else { return Checked::Over };
        // The run under way alone changes its conversation, and tells of it.
        if let Some(talk) = &self.talk {
            talk.change(|s| *s = helper::kept(s, checks.at, &found, false, now).0);
            return Checked::Over;
        }
        // Nothing is put right for a swarm that has nothing left to pay it with: what is wrong is said.
        let spent = self.of_a_run && self.runs.as_ref().is_some_and(|runs| runs.crews().is_spent(&on.id));
        let (kept, corrected) = helper::kept(on, checks.at, &found, !spent, now);
        self.talker.talks().save(&kept);
        self.looked = looked.filter(|_| corrected.is_some());
        Checked::Done(Box::new(kept), corrected.map(Box::new))
    }

    fn check_waits(&self) -> bool {
        self.checks.as_ref().is_some_and(|checks| !checks.looks.load(Ordering::SeqCst))
    }

    fn uncheck(&mut self) {
        (self.checks, self.looked) = (None, None);
    }

    fn stored(&self, id: &str) -> Option<AiSession> {
        self.talker.talks().stored(id)
    }

    fn saving(&self, id: &str) -> bool {
        self.talker.talks().saving(id)
    }

    fn unkept(&mut self) -> Option<(String, String)> {
        self.talker.talks().unkept()
    }

    fn keeps(&self, session: &AiSession) -> bool {
        self.talker.talks().save(session);
        true
    }

    fn own_loop(&self, connection: &AiConnection) -> bool {
        runs_as_cli(connection)
    }

    fn carries(&mut self, from: &str, to: &str) {
        if let Some(runs) = &self.runs {
            runs.carries(from, to);
        }
    }
}

impl Desktop {
    /// An answer is over: where it was one that put the last of a run right, nothing more comes of that run.
    fn puts_right_no_more(&mut self) {
        if self.checks.is_none() {
            self.looked = None;
        }
    }

    /// The answer under way ended by `ends`, and the conversation as it left it.
    fn lets_go(&mut self, ends: impl FnOnce(&Talk) -> Option<AiSession>) -> Option<AiSession> {
        let talk = self.talk.take()?;
        self.served = None;
        // One that ended before that may have told of its end already: what it left is the last it told.
        let left = ends(&talk).or_else(|| {
            let told = std::iter::from_fn(|| talk.next());
            told.filter_map(|told| if let talk::Told::Session(left) = told { Some(*left) } else { None }).last()
        });
        self.puts_right_no_more();
        left
    }

    fn read(&self, path: &str) -> Option<String> {
        String::from_utf8(self.root.read(&format!("ai/{path}")).ok()?).ok()
    }

    /// `systemPrompt`: what a conversation begins with, from who Ai is, what it knows of the person, its own notes within their
    /// room, and what it can do.
    fn instructions(
        &self,
        prefs: &AiPrefs,
        session: &AiSession,
        names: Vec<String>,
        (cli, device): (bool, &str),
    ) -> String {
        let entries = |kind: MemoryKind| {
            let doc = self.read(&ai_memory::path(kind, None)).map(|text| ai_memory::parse(&text));
            doc.map(|doc| doc.entries).unwrap_or_default()
        };
        let lines = |all: Vec<String>| all.iter().map(|entry| format!("- {entry}")).collect::<Vec<_>>().join("\n");
        let voice = chessy_voice::key(&prefs.persona, prefs.cat_mode);
        let name = if prefs.persona == "chessy" { "Chessy" } else { &prefs.name };
        let soul = soul(&AiFiles::new(self.root.clone()), name);
        // The most relevant of its own notes to the person's first words, and a line for the rest.
        let query = session.turns.last().map(ChatTurn::person_text).unwrap_or_default();
        let on = prefs.connections.iter().find(|c| Some(&c.id) == session.connection.as_ref());
        let room = memory_budget::chars(MemoryKind::Agent, on.map_or(0, talk::window));
        let focus = Focus { query, names };
        let notes = memory_budget::pick(&entries(MemoryKind::Agent), room, &focus, MemoryKind::Agent, "agent");
        let own = self.root.list("ai/skills").unwrap_or_default();
        let own: Vec<Skill> = own
            .iter()
            .filter_map(|dir| skills::parse(&self.read(&format!("skills/{dir}/SKILL.md"))?, Some(dir), false))
            .collect();
        let known = skills::index(&skills::merge(&built_in_skills::up_to(PHASE), &own));
        prompt_builder::system(&Setup {
            via_mcp: cli,
            mode: session.mode.clone(),
            voice: chessy_voice::section(voice),
            ..Setup::new(name, &soul, &lines(entries(MemoryKind::User)), &notes.lines(), &known, device)
        })
    }
}

/// `claudeLine(start)`: the conversation whose run this is, when it may send Claude a word: a reply in a chat that Claude opened,
/// where the word is there at all, which is on a desk while Claude at the desk is on.
pub(crate) fn claude_line(session: &AiSession, work: &Work, tools: &[ToolSpec]) -> Option<String> {
    let here = work.speaks() && tools.iter().any(|tool| tool.name == claude_tools::TELL);
    let its = ai_modes::tells_claude(&session.mode) && claude_channel::claude_opened(&session.turns);
    (here && its).then(|| session.id.clone())
}

/// `AiState.PHASE`: the release phase of the tools and skills offered.
const PHASE: i32 = 3;
/// `CLOSING_MS`: how long the app that closes waits for what is not on the disk.
const CLOSING: Duration = Duration::from_secs(5);

/// In a conversation that was told it has no tools, the message now being answered says that it has them, once.
fn told_of_tools(session: &mut AiSession) {
    let says = |turn: &ChatTurn, words: &str| {
        turn.parts.iter().any(|part| matches!(part, Part::Context(text) if text.text.contains(words)))
    };
    let had = session.turns.iter().any(|turn| says(turn, HAD_NONE));
    if had
        && !session.turns.iter().any(|turn| says(turn, HAS))
        && let Some(message) = session.turns.last_mut().filter(|turn| turn.role == Role::User)
    {
        message.parts.insert(0, Part::of_context(HAS));
    }
}

/// The panel's queue as the conversation reads it.
struct Queue(Arc<dyn Inbox>);

impl talk::Inbox for Queue {
    fn take(&self) -> Vec<Queued> {
        self.0.take()
    }

    fn waits(&self) -> bool {
        self.0.waits()
    }
}

/// What must not leave with the turns a summary stands for, asked of the window; a run that is stopped waits for it no more.
struct Standing {
    calls: Calls,
    connection: AiConnection,
    stop: Stop,
}

impl Desk for Standing {
    fn standing(&self, session: &AiSession) -> String {
        self.calls.standing(session, &self.connection, |end| Box::new(self.stop.also(end)))
    }
}

#[cfg(test)]
#[path = "talk_tests.rs"]
pub(crate) mod tests;
