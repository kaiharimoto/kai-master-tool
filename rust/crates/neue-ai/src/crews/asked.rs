//! What is asked of the crews (`Crews.kt`): an agent started, waited for, taken up again or stopped; the app's own work run as
//! a task; a question that needs the person; and all of them let go of.

use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use neue_core::ai::agent_loop::Spent;
use neue_core::ai::chat::{self, Usage};
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_carry_on::{STOPPED, UNSAID};
use neue_core::ai::crew::crew_engine::{Outcome, Spawn, Spawned};
use neue_core::ai::crew::crew_fold::{self, CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_history::{self, CrewHistory};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::routes::{self, Resolved};
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::{assumptions, claim_scope, claims, consult_brief, crew_rules};
use neue_core::ai::operator_words;
use neue_core::ai::tool_tiers;
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, TierCeiling};
use neue_net::live::Stop;

use super::agent::{CrewRun, Holding};
use super::hosted::{Crew, Stopped, Task};
use super::running::{
    API, Agent, CHECKS, CLI, Crews, DELEGATE_WAIT, Job, MATCHES, Open, Panel, REOPEN_WINDOW_MS, SHOOTOUT, SLEEPS,
    STUDIES, STUDY_CREW, TRAY_DEADLINE_MS, folder, held, is_log, kind, priced, runs_as_cli, study_crew,
};
use crate::remote::kept;

use super::tray::{Answer, Row};

/// How [`Crews::spawn`] is asked for an agent; what it says nothing of is the panel's conversation's.
#[derive(Debug, Clone)]
pub struct Ask<'a> {
    /// The agent that asks; none for the conversation itself.
    pub caller: Option<&'a CrewRun>,
    /// The conversation whose crew it joins.
    pub conversation: &'a str,
    /// Its role; none when there is no such one.
    pub role: Option<&'a AgentRole>,
    /// Its brief.
    pub brief: &'a str,
    /// The rounds asked for.
    pub steps: Option<i32>,
    /// The conversation's mode, where it is not the panel's.
    pub mode: Option<&'a str>,
    /// The connection, where it is not the panel's.
    pub connection: Option<&'a AiConnection>,
    /// What a worker may write, inside the crew's scope.
    pub claims: Vec<Claim>,
    /// Whether it waits for a claim another holds, or is refused.
    pub wait_claims: bool,
    /// A Heavy Swarm campaign's step: its connection stands, and this model wins over the route's (empty for none).
    pub campaign_pin: Option<&'a str>,
    /// Ends the run that asks, where there is one: stopped, it starts nothing more.
    pub stop: Option<&'a Stop>,
}

impl<'a> Ask<'a> {
    /// One of `role` with `brief`, asked for by `conversation` itself.
    #[must_use]
    pub fn new(conversation: &'a str, role: Option<&'a AgentRole>, brief: &'a str) -> Self {
        Self {
            caller: None,
            conversation,
            role,
            brief,
            steps: None,
            mode: None,
            connection: None,
            claims: Vec::new(),
            wait_claims: true,
            campaign_pin: None,
            stop: None,
        }
    }
}

/// How a course study ended as a task ([`Crews::study_task`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Studied {
    /// It ran to its end.
    Ran,
    /// It did not begin: what it claims is another's.
    Refused(String),
    /// It threw, or its crew stopped it or ended it (stalled, its budget, its limits), in words to say: never read as a study
    /// that ran.
    Failed(String),
    /// Whoever asked for it stopped it, and knows why.
    Stopped,
}

const STUDY_STOPPED: &str = "The study was stopped from its swarm.";

/// `a.with(b)`: each tier the stricter of the two.
fn tighter(a: &TierCeiling, b: &TierCeiling) -> TierCeiling {
    TierCeiling {
        write: tool_tiers::stricter(&a.write, &b.write),
        outward: tool_tiers::stricter(&a.outward, &b.outward),
        destructive: tool_tiers::stricter(&a.destructive, &b.destructive),
    }
}

/// Where the app's own work, run as a task, runs.
fn lane_of(role: &AgentRole) -> &'static str {
    match role.name.as_str() {
        agent_role::SLEEPER => SLEEPS,
        agent_role::JUDGE => SHOOTOUT,
        agent_role::SEAT => MATCHES,
        _ => CHECKS,
    }
}

fn or(words: &str, other: &str) -> String {
    if kotlin::is_blank(words) { other } else { words }.to_string()
}

fn at_work(state: TaskState) -> bool {
    matches!(state, TaskState::Queued | TaskState::Running)
}

fn chat_mode() -> String {
    chat::MODE_CHAT.to_string()
}

/// Whether a run under `profile` goes on by itself until its budget is used: one for a night.
fn by_itself(profile: &RunProfile) -> bool {
    let profile = profile.sanitised();
    profile.resume && !profile.asks_near_end()
}

impl Crews {
    /// `profileOf(conversation)`: the profile its crew runs under; none for the panel's own scouts.
    #[must_use]
    pub fn profile_of(&self, conversation: &str) -> Option<RunProfile> {
        self.opened(conversation)?.profile
    }

    /// `studying(deck)`: the conversations whose crews the person started on that deck and no other, and that have not ended.
    #[must_use]
    pub fn studying(&self, deck: &str) -> Vec<String> {
        let ids: Vec<String> = held(&self.0.open).keys().cloned().collect();
        ids.into_iter()
            .filter(|id| {
                self.opened(id).is_some_and(|open| {
                    open.profile.as_ref().is_some_and(|p| p.studies(deck)) && !open.crew.snapshot().over
                })
            })
            .collect()
    }

    /// `heldToKeep(conversation)`: whether what it writes waits for the person's Keep, now or by what is kept of it: its root read
    /// from outside, or a crew of it ran under a profile. A record or a log that cannot be read says so too.
    #[must_use]
    pub fn held_to_keep(&self, conversation: &str) -> bool {
        if self.profile_of(conversation).is_some()
            || !self.reviews().outside().of(conversation, crew_log::ROOT).is_empty()
        {
            return true;
        }
        self.has_kept_a_run(conversation)
    }

    /// Whether the person started a swarm in `conversation` whose run is over: what they gave it is gone with it (B1628).
    #[must_use]
    pub fn run_is_over(&self, conversation: &str) -> bool {
        let open = self.open_or_begun(conversation);
        if open.profile.is_some() { open.crew.is_over() } else { self.has_kept_a_run(conversation) }
    }

    /// Whether a crew of `conversation` ran under a profile, by the logs that are kept of it, and by the line that is kept of one whose log was
    /// cleared (B1692). One that cannot be read says so too.
    fn has_kept_a_run(&self, conversation: &str) -> bool {
        let (of, files) = (folder(conversation), &*self.0.files);
        // The log of one begun here without a profile is known for what it is, and may stand empty while its first line is written.
        let own = self.opened(conversation).filter(|open| open.profile.is_none() && !open.read);
        let own = own.map(|open| open.hosting.log.clone());
        // The profile is a log's first entry.
        let profiled = |name: &String| {
            let text = kept(files, &format!("{of}/{name}")).ok().flatten().unwrap_or_default();
            crew_log::read(text.lines().next().unwrap_or_default()).first().is_none_or(|e| e.kind == crew_log::PROFILE)
        };
        let others = |name: &&String| is_log(name).is_some() && own.as_deref() != Some(&*format!("{of}/{name}"));
        files.list(&of).iter().filter(others).any(profiled) || self.has_cleared_a_run(conversation)
    }

    /// `budgeted(conversation)`: its crew when the person started it under a profile, and its run is not over.
    #[must_use]
    pub fn budgeted(&self, conversation: &str) -> Option<Crew> {
        let open = self.opened(conversation).filter(|open| open.profile.is_some())?;
        (!open.crew.is_over()).then_some(open.crew)
    }

    /// `stands`: how long what `conversation` asks the person may stand: none where it is no run of a crew that uses its whole
    /// budget unattended, and a question waits as long as it takes.
    #[must_use]
    pub fn stands(&self, conversation: &str) -> Option<Duration> {
        self.budgeted(conversation)?;
        let unattended = self.profile_of(conversation).is_some_and(|profile| !profile.asks_near_end());
        unattended.then(|| *held(&self.0.stands))
    }

    /// Another time for it: a test's.
    pub fn stands_for(&self, time: Duration) {
        *held(&self.0.stands) = time;
    }

    /// `rootSpent(conversation, u, connection)`: the root's model call, counted against its crew's budget when it has one,
    /// before the root's next tool.
    ///
    /// # Errors
    ///
    /// The conversation was stopped while the person was asked.
    pub fn root_spent(&self, conversation: &str, used: &Usage, on: &AiConnection, stop: &Stop) -> Result<(), Stopped> {
        self.answers(conversation);
        let used = priced(used, on);
        if let Some(crew) = self.budgeted(conversation) {
            return crew.root_spent(&used, stop);
        }
        self.settled_with(conversation, &used);
        Ok(())
    }

    /// A model call of the root's that nobody took to its end, in the log of the crew the person started: also of one whose run is over,
    /// since what it spent is read later.
    pub(crate) fn root_cut(&self, conversation: &str, used: &Usage, words: &str) {
        if let Some(open) = self.opened(conversation).filter(|open| open.profile.is_some()) {
            open.crew.cut_call(crew_log::ROOT, used, words);
        }
    }

    /// `budgeted(conversation)?.beforeRootTool()`: why the crew's root may use no more tools, once its budget is known.
    ///
    /// # Errors
    ///
    /// The conversation was stopped while the person was asked.
    pub fn before_root_tool(&self, conversation: &str, stop: &Stop) -> Result<Option<String>, Stopped> {
        self.budgeted(conversation).map_or(Ok(None), |crew| crew.before_root_tool(stop))
    }

    /// The answer the root of `conversation` begins now, held to its crew's budget; none where it has none.
    #[must_use]
    pub(crate) fn holds_to_budget(&self, conversation: &str) -> Option<Spent> {
        let mut all = held(&self.0.spent);
        all.remove(conversation);
        self.budgeted(conversation)?;
        Some(all.entry(conversation.to_string()).or_default().clone())
    }

    /// A tool of `conversation`'s root was refused because its budget is spent, or could not be read ([`Self::before_root_tool`]): said by
    /// whoever tells the root so, and `why` stands in what it is told.
    pub fn root_refused(&self, conversation: &str, why: &str) {
        if let Some(spent) = held(&self.0.spent).get(conversation) {
            spent.refuse(why);
        }
    }

    /// Whether the answer of `conversation`'s root was ended because it asked for tools after it was told that its budget is spent.
    pub(crate) fn ended_for_budget(&self, conversation: &str) -> bool {
        held(&self.0.spent).get(conversation).is_some_and(Spent::ended)
    }

    /// `claimsOf(agent)`: what it and the one that started it claimed.
    #[must_use]
    pub fn claims_of(&self, agent: &CrewRun) -> Vec<Claim> {
        let crew = self.of(&agent.crew).snapshot();
        let me = crew.task(&agent.task);
        let starter = me.and_then(|me| crew.task(&me.parent));
        me.into_iter().chain(starter).flat_map(|t| &t.claims).filter_map(|word| Claim::parse(word)).collect()
    }

    /// `rootBusy(conversation)`: the root begins an answer: its time is the crew's working time.
    pub fn root_busy(&self, conversation: &str) {
        if let Some(crew) = self.budgeted(conversation) {
            crew.root_busy();
        }
    }

    /// `rootDone(conversation, why)`: the root answered and nothing cues it again; why its run ended is kept in the log.
    pub fn root_done(&self, conversation: &str, why: Option<&str>) {
        // Until it is over it goes on ([`Self::goes_on`]), for whoever asks between the two; and no longer, should something here break down.
        struct Over<'a>(&'a Mutex<BTreeSet<String>>, &'a str);
        impl Drop for Over<'_> {
            fn drop(&mut self) {
                held(self.0).remove(self.1);
            }
        }
        held(&self.0.ending).insert(conversation.to_string());
        let _over = Over(&self.0.ending, conversation);
        held(&self.0.looks).remove(conversation);
        held(&self.0.waits).remove(conversation);
        held(&self.0.waits_in_row).remove(conversation);
        // What the supervisor remembers of its cues is this run's.
        held(&self.0.memos).remove(conversation);
        held(&self.0.read_back).remove(conversation);
        if let Some(crew) = self.budgeted(conversation) {
            // The root's last words are on the disk before the log says that it is done: an app ended between the two would take
            // the run for over and never ask for them again.
            let app = self.0.app.clone();
            self.0.keeper.put(move || app.saved());
            if crew.unread_from(crew_log::ROOT, operator_words::BY) > 0 {
                let words = format!("Your note to the root of crew {conversation} was not read: its run ended first.");
                self.0.app.tell(kind::NOTICE, &words, &[format!("crew:{conversation}")]);
            }
            crew.root_done(why);
        }
    }

    /// `route(role, panel, campaignPin)`: its route resolved now. The default, the panel's own, is `panel` itself. A family is
    /// resolved against its connection's own list, read once a run of the app.
    #[must_use]
    pub fn route(&self, role: Option<&AgentRole>, panel: &AiConnection, campaign_pin: Option<&str>) -> Resolved {
        let prefs = self.0.app.prefs();
        // Each device its own connection for a role; the synced route keeps the rest.
        let own = role.map_or_else(routes::panels, |role| {
            let own = &prefs.route_connections.0;
            routes::on_device(&routes::route_for(&prefs.routes, &role.name), &role.name, own)
        });
        // Inside a campaign the order's connection stands, and its step's pin wins.
        let route = match campaign_pin {
            Some(pin) => routes::in_campaign(&own, panel, pin),
            None => own,
        };
        let target = if kotlin::is_blank(&route.connection) {
            Some(panel)
        } else {
            prefs.connections.iter().find(|c| c.id == route.connection)
        };
        let list = target.filter(|_| !kotlin::is_blank(&route.family)).and_then(|on| self.live_models(on));
        routes::resolve(&route, &prefs.connections, Some(panel), &|on| {
            let known = held(&self.0.live).get(&on.id).cloned();
            known.or_else(|| list.clone().filter(|_| target.is_some_and(|t| t.id == on.id)))
        })
    }

    /// `liveModels(c)`: its models read from its provider, kept for this run of the app; none when they cannot be read.
    #[must_use]
    pub fn live_models(&self, on: &AiConnection) -> Option<Vec<String>> {
        let known = held(&self.0.live).get(&on.id).cloned();
        known.or_else(|| {
            let got = self.0.app.models(on).filter(|models| !models.is_empty())?;
            held(&self.0.live).insert(on.id.clone(), got.clone());
            Some(got)
        })
    }

    /// `spawn(…)`: an agent started, for an agent of the crew's or for the conversation itself. The connection its run began
    /// on is the agent's too, unless its role is routed elsewhere, and its mode's bars are its.
    #[must_use]
    pub fn spawn(&self, ask: &Ask<'_>) -> Spawned {
        let refused = |why: String| Spawned { task: None, refused: Some(why) };
        if let Some(why) = claim_scope::spawn_refusal(&ask.claims, self.profile_of(ask.conversation).as_ref()) {
            return refused(why);
        }
        let Some(panel) = ask.connection.cloned().or_else(|| self.0.app.panel()) else {
            return refused("No connection is set up.".to_string());
        };
        let to = match self.route(ask.role, &panel, ask.campaign_pin) {
            Resolved::To(to) => *to,
            Resolved::Not(why) => return refused(why),
        };
        let on = AiConnection { model: to.model.clone(), ..to.connection };
        let caller_mode = ask.caller.map(|by| by.mode.clone());
        let mode = ask.mode.map(str::to_string).or(caller_mode).or_else(|| self.0.app.panel_mode());
        let parent = ask.caller.map_or(crew_log::ROOT, |by| by.task.as_str());
        let lane = format!("{}{}", if runs_as_cli(&on) { CLI } else { API }, on.id);
        let agent = Agent {
            judged_on: AiConnection { ceiling: tighter(&on.ceiling, &panel.ceiling), ..on.clone() },
            connection: on,
            mode: mode.unwrap_or_else(chat_mode),
            effort: (!kotlin::is_blank(&to.effort)).then_some(to.effort),
            resumed: false,
            // Its brief is its starter's words: what the starter had read from outside, the root's included, is its too, and
            // taken as it begins, so that it holds everything the starter read before the brief was sent.
            inherits: Some(parent.to_string()),
        };
        let spawn = Spawn {
            parent,
            parent_role: ask.caller.map(|by| &by.role),
            role: ask.role,
            brief: ask.brief,
            steps: ask.steps,
            lane: &lane,
            model: &to.model,
            claims: ask.claims.clone(),
            wait_claims: ask.wait_claims,
        };
        self.start(ask.conversation, spawn, Job::Agent(Box::new(agent)), ask.stop).1
    }

    /// Asked of its engine, and what it is to do handed to it: whether by a crew that is still open or no more is the same.
    fn start(&self, conversation: &str, ask: Spawn<'_>, job: Job, stop: Option<&Stop>) -> (Crew, Spawned) {
        let Open { crew, hosting, shut, .. } = self.open_or_begun(conversation);
        if shut {
            let why =
                "This conversation's swarm could not be read from the disk, so nothing is started in it: try again.";
            return (crew, Spawned { task: None, refused: Some(why.to_string()) });
        }
        let spawned = crew.spawn(ask, stop);
        if let Some(task) = &spawned.task {
            hosting.hand(task, job);
        }
        (crew, spawned)
    }

    /// `resume(conversation, task)`: a stopped task taken up again, on the connection and the model it began on and never
    /// another, under the person's tiers as they are now. Why not, or none.
    #[must_use]
    pub fn resume(&self, conversation: &str, task: &str) -> Option<String> {
        let Some(open) = self.opened(conversation) else { return Some("That swarm is not open.".to_string()) };
        let snapshot = open.crew.snapshot();
        let Some(view) = snapshot.task(task) else { return Some(format!("There is no task {task} in this swarm.")) };
        let id = view.lane.split_once(':').map_or("", |(_, id)| id);
        let Some(connection) = self.0.app.prefs().connections.into_iter().find(|c| c.id == id) else {
            return Some(format!(
                "{task} began on a connection that is gone: it stays stopped. Start a new swarm to do the work again."
            ));
        };
        // Its transcript must be read whole, or it would start again from its brief and run its calls again.
        if view.state == TaskState::Stopped && view.resumable && self.transcript(conversation, task).is_none() {
            open.crew.unresumable(task, "Its transcript could not be read: start it again as a new task.");
            return Some(format!(
                "{task}'s transcript could not be read: it cannot be taken up again. Start it again as a new task."
            ));
        }
        let model = if kotlin::is_blank(&view.model) { connection.model.clone() } else { view.model.clone() };
        let connection = AiConnection { model, ..connection };
        let session = self.0.app.session(conversation);
        // Whose limit it began under can no longer be read: never taken up under its route's alone.
        let on = session.as_ref().and_then(|s| s.connection.as_deref());
        if let Some(why) = crew_rules::left_behind(on, &self.0.app.prefs().connections) {
            return Some(format!("{task}: {why}"));
        }
        // Judged as it was when it began: its route's limit never loosens that of the connection its conversation is held on.
        let held = session.as_ref().and_then(|s| s.connection.clone());
        let limit =
            self.0.app.prefs().connections.into_iter().find(|c| Some(&c.id) == held.as_ref()).map(|c| c.ceiling);
        let no_more = limit.map_or_else(|| connection.ceiling.clone(), |limit| tighter(&connection.ceiling, &limit));
        let agent = Agent {
            judged_on: AiConnection { ceiling: no_more, ..connection.clone() },
            connection,
            mode: session.map_or_else(chat_mode, |s| s.mode),
            effort: None,
            resumed: true,
            inherits: None,
        };
        // Handed over only once the engine took it: a task that works already has its own.
        let refused = open.crew.resume(task, agent_role::named(Some(&view.role)).as_ref());
        if refused.is_none() {
            open.hosting.hand(task, Job::Agent(Box::new(agent)));
        }
        refused
    }

    /// Whether the run of `conversation` is not over and is to go on by itself, after a restart too, until its budget is used. A scheduled
    /// run has no orchestrator to go on: its agent's report is all that comes.
    pub(super) fn goes_on_by_itself(&self, conversation: &str) -> bool {
        self.budgeted(conversation).is_some()
            && self.profile_of(conversation).as_ref().is_some_and(by_itself)
            && !self.is_scheduled(conversation)
    }

    /// `restore(conversation)`: its crew as the app left it, read again: the tasks it closed under stopped, a Go on beside
    /// each, and going on by themselves when its profile says so.
    ///
    /// One whose run is over is only shown again, as its log leaves it: nothing of it goes on, and what its agents wrote stays to be kept
    /// or undone (B1463). The next that is started there is another.
    pub fn restore(&self, conversation: &str) {
        if self.shows_ended(conversation) {
            return;
        }
        let crew = self.of(conversation);
        if self.0.app.panel_is(conversation) == Panel::Working {
            // Nothing was closed under one that answers: it is only shown again.
            return;
        }
        // One left for longer than [`REOPEN_WINDOW_MS`] is opened to be read: it waits for the person, and spends nothing by itself.
        let began = self.latest_log(&folder(conversation)).map(|(began, _)| began);
        let fresh = began.is_none_or(|began| self.now().saturating_sub(began) <= REOPEN_WINDOW_MS);
        let goes_on = fresh && self.profile_of(conversation).is_some_and(|profile| profile.resume);
        let cut_off = self.root_cut_off(conversation);
        // A night's run is its root's as well: the app may have closed between an answer and what comes after it.
        let night = fresh && cut_off == Some(false) && self.goes_on_by_itself(conversation);
        // So is any other that goes on after a restart; and one that waits for the person is not over while its parts are open: what they say
        // there goes on under its budget (LATER 55).
        let owed = fresh
            && cut_off == Some(false)
            && !night
            && self.owes_a_look(conversation)
            && (goes_on || self.has_open(conversation));
        if cut_off == Some(true) || night || owed {
            // Before its agents go on, which may be done in a moment; and where they wait for the person's Go on, too: their
            // reports are its to join, whoever has them go on (B752).
            crew.taken_up(true);
        }
        let mut stopped = crew.snapshot().tasks;
        stopped.retain(|t| t.state == TaskState::Stopped && t.resumable);
        if goes_on {
            for task in &stopped {
                let _ = self.resume(conversation, &task.id);
            }
        }
        // One that waits for the person's Go on is not over, though its root had answered.
        if cut_off == Some(false) && !night && !owed && (goes_on || stopped.is_empty()) {
            crew.taken_up(false);
        }
        // Its root was cut off too: cued to carry on when it is the panel's and idle, else Claude is told.
        if fresh && !crew.is_over() {
            self.resume_root(conversation);
        }
    }

    /// Whether the run of `conversation` that its latest log tells of is over, and nothing of a later one is open: it is shown then.
    fn shows_ended(&self, conversation: &str) -> bool {
        if self.opened(conversation).is_some() {
            return false;
        }
        let era = self.0.era.load(Ordering::SeqCst);
        let Ok(Some(mut ended)) = self.left(conversation) else { return false };
        if !ended.over {
            return false;
        }
        // Its run is no more, so none of its tasks is at work or can be taken up in it.
        for task in &mut ended.tasks {
            task.resumable = false;
            if !task.state.ended() {
                (task.state, task.why) = (TaskState::Stopped, "The app closed while it worked.".to_string());
            }
        }
        {
            let mut shown = held(&self.0.shown);
            // Forgotten or deleted meanwhile, it is not brought back. One begun anew says itself what is shown.
            let gone = self.0.is_gone(&folder(conversation));
            if era != self.0.era.load(Ordering::SeqCst) || gone {
                return true;
            }
            shown.entry(conversation.to_string()).or_insert(ended);
        }
        self.0.app.changed();
        true
    }

    /// The run of `conversation` was begun, and the app closed before anything was said in it: there is nothing it could go on with, and its
    /// clock would run for nobody. It ends, and the person, who pressed Start, is told; not of what the app began, which it begins again.
    /// One that was begun since the app opened is no such, however far it is.
    fn ends_unsaid(&self, conversation: &str) {
        if self.left_closed(conversation).is_none() {
            return;
        }
        self.root_done(conversation, Some(UNSAID));
        self.0.app.event(&format!("crew {conversation} ended at launch: {UNSAID}"));
        if [crate::swarm::PREFIX, STUDY_CREW].iter().any(|own| conversation.starts_with(own)) {
            return;
        }
        let words = format!("swarm {conversation} was not begun: {UNSAID}");
        self.0.app.tell(kind::NOTICE, &words, &[format!("crew:{conversation}")]);
        self.0.app.note(
            "The swarm you started was not begun: the app closed before it was asked for anything. Start it again.",
        );
    }

    /// `reopen(now)`: at launch, every crew started under a profile whose newest log is not over, begun within
    /// [`REOPEN_WINDOW_MS`], is restored, so that an update or a crash in the night never leaves one dead until the person
    /// opens its conversation. Once a run of the app.
    pub fn reopen(&self) {
        if self.0.reopened.swap(true, Ordering::SeqCst) {
            return;
        }
        let now = self.now();
        let mut waiting = Vec::new();
        for conversation in self.0.files.list(crew_log::FOLDER) {
            let Some((began, log)) = self.latest_log(&format!("{}/{conversation}", crew_log::FOLDER)) else { continue };
            if now.saturating_sub(began) > REOPEN_WINDOW_MS {
                continue;
            }
            let Some(text) = self.0.files.read(&log) else { continue };
            let log = crew_log::read(&text);
            let was = crew_fold::fold(&log, true);
            let unfinished = was.tasks.iter().any(|t| !t.state.ended() || t.state == TaskState::Stopped);
            // One that is to use its whole budget by itself goes on though none of its agents was at work just then.
            let night = was.profile.as_ref().is_some_and(by_itself);
            // And one is not done whose root the app closed on before anybody looked at what comes after its answer.
            let of_root = |kind: &str| kind == crew_log::ROOT_BUSY || kind == crew_log::ROOT_IDLE;
            let looked = log.iter().rfind(|e| of_root(&e.kind)).is_none_or(|e| e.kind == crew_log::ROOT_IDLE);
            if !was.over
                && was.profile.is_some()
                && was.tasks.is_empty()
                && !self.reviews().outside().is_kept(&conversation)
            {
                self.ends_unsaid(&conversation);
                continue;
            }
            if was.over || was.profile.is_none() || !(unfinished || night || !looked) || self.has(&conversation) {
                continue;
            }
            self.restore(&conversation);
            // One that does not go on by itself has only been read again.
            let waits = was.profile.as_ref().is_some_and(|p| !p.resume) && self.budgeted(&conversation).is_some();
            let (log, words) = if waits {
                waiting.push(conversation.clone());
                ("waits for the person since the app closed", "waits for the person: the app closed while it worked")
            } else {
                ("taken up again at launch", "was taken up again at launch (it was working when the app closed)")
            };
            self.0.app.event(&format!("crew {conversation} {log}"));
            let words = format!("swarm {conversation} {words}");
            self.0.app.tell(kind::NOTICE, &words, &[format!("crew:{conversation}")]);
        }
        let named = |id: &String| self.0.app.session(id).map(|s| s.title).filter(|title| !kotlin::is_blank(title));
        match waiting.as_slice() {
            [] => {}
            [one] => {
                let of = named(one).map(|title| format!(" in \u{201c}{title}\u{201d}")).unwrap_or_default();
                self.0.app.note(&format!(
                    "The swarm{of} waits for you: the app closed while it worked. Open its conversation to go on with it."
                ));
            }
            many => self.0.app.note(&format!(
                "{} swarms wait for you: the app closed while they worked. Open their conversations to go on with them.",
                many.len()
            )),
        }
    }

    /// `elsewhere(conversation)`: its finished crews from the person's other devices, shown as history and never as this
    /// one's own: never resumed, reviewed or put in any prompt.
    #[must_use]
    pub fn elsewhere(&self, conversation: &str) -> Vec<CrewHistory> {
        let mine = self.0.files.list(&folder(conversation));
        let mine: Vec<&str> = mine.iter().map(|name| name.strip_suffix(".jsonl").unwrap_or(name)).collect();
        let dir = crew_history::dir(conversation);
        let names = self.0.files.list(&dir);
        let others = names.iter().filter(|name| name.strip_suffix(".json").is_some_and(|run| !mine.contains(&run)));
        let read = |name: &String| crew_history::read(self.0.files.read(&format!("{dir}/{name}")).as_deref());
        let mut all: Vec<CrewHistory> = others.filter_map(read).collect();
        all.sort_by_key(|history| history.ended_at);
        all
    }

    /// `codeTask(conversation, caller, brief, role, work)`: the app's own work run as a task of the crew's: code and no
    /// model, seen in the crew's block, stopped by its Stop, counted on its clock, in a lane of its own. Waited for; its
    /// words, or why not. `stop` ends the wait, and the task with it.
    ///
    /// # Errors
    ///
    /// It could not start, failed, was stopped, or took too long.
    pub fn code_task(
        &self,
        (conversation, caller): (&str, Option<&CrewRun>),
        (role, brief): (&AgentRole, &str),
        work: impl FnOnce(&Task) -> Result<String, String> + Send + 'static,
        stop: &Stop,
    ) -> Result<String, String> {
        let parent = caller.map_or(crew_log::ROOT, |by| by.task.as_str());
        let ask = Spawn {
            parent,
            parent_role: caller.map(|by| &by.role),
            role: Some(role),
            brief,
            steps: Some(1),
            lane: lane_of(role),
            model: "",
            claims: Vec::new(),
            wait_claims: true,
        };
        let job = Job::Code(Box::new(|task| work(task).map(|report| Outcome { report, ..Outcome::default() })));
        let (crew, spawned) = self.start(conversation, ask, job, None);
        let id = spawned.task.ok_or_else(|| spawned.refused.unwrap_or_else(|| "It could not start.".to_string()))?;
        let ids = [id];
        // Stopped from outside (a seat's cue past its time): the task stops with it, never left running unwatched.
        let views = crew.wait(&ids, true, DELEGATE_WAIT, Some(parent), stop).map_err(|Stopped| {
            crew.cancel(&ids);
            "The check was stopped.".to_string()
        })?;
        let view = views.into_iter().next().ok_or("It could not start.")?;
        match view.state {
            TaskState::Done => Ok(view.report),
            TaskState::Failed => Err(or(&view.why, "The check failed.")),
            TaskState::Cancelled | TaskState::Stopped => Err("The check was stopped.".to_string()),
            _ => {
                crew.cancel(&ids);
                Err("The check took too long and was stopped.".to_string())
            }
        }
    }

    /// `studyTask(course, profile, claims, brief, body)`: a course study as one task of its own crew, begun under `profile`:
    /// it holds the study's `claims` on the board as their one holder, and the study's browser, until it ends. `body` runs in
    /// it, handed who its calls are for, so that every step's calls are judged by the crew too.
    pub fn study_task(
        &self,
        (course, profile): (&str, &RunProfile),
        claims: Vec<Claim>,
        brief: &str,
        body: impl FnOnce(&CrewRun) -> Result<(), String> + Send + 'static,
        stop: &Stop,
    ) -> Studied {
        let conversation = study_crew(course);
        if let Err(why) = self.begin(&conversation, profile) {
            return Studied::Refused(why);
        }
        let (student, crews, of) = (agent_role::student(), self.clone(), conversation.clone());
        let ask = Spawn {
            parent: crew_log::ROOT,
            parent_role: None,
            role: Some(&student),
            brief,
            steps: Some(1),
            lane: STUDIES,
            model: "",
            claims,
            wait_claims: false,
        };
        let role = student.clone();
        // What the study itself said as it broke off, as Kotlin throws it again: told from what its crew says of it.
        let threw = Arc::new(Mutex::new(None));
        let said = Arc::clone(&threw);
        let job = Job::Code(Box::new(move |task| {
            let _holding = Holding::new(&crews, (&of, &task.work.task));
            crews.take(claims::BROWSER, (&of, &task.work.task), &task.stop).map_err(|Stopped| STUDY_STOPPED)?;
            let mut by = CrewRun::new((&of, &task.work.task), &role, chat::MODE_COURSE, None, task.stop.clone());
            let own = task.clone();
            by.spent = Some(Arc::new(move |used| own.spent(used, "").is_ok()));
            // The whole study is the task's one long call: it waits between its steps, and the stall watch never ends a task
            // while a call of it works. Its own Stop and limits bound it.
            let ran = task.tool(|| body(&by)).unwrap_or_else(|why| Err(why.message.unwrap_or(why.kind)));
            Ok(match ran {
                Ok(()) => Outcome { report: "The study's run ended.".to_string(), ..Outcome::default() },
                Err(why) => {
                    *held(&said) = Some(why.clone());
                    Outcome { failed: Some(why), ..Outcome::default() }
                }
            })
        }));
        let (crew, spawned) = self.start(&conversation, ask, job, None);
        let Some(id) = spawned.task else {
            return Studied::Refused(spawned.refused.unwrap_or_else(|| "it could not start".to_string()));
        };
        let ids = [id];
        let Ok(views) = crew.wait(&ids, true, i64::MAX, None, stop) else {
            crew.cancel(&ids);
            return Studied::Stopped;
        };
        let threw = held(&threw).take();
        match views.into_iter().next() {
            Some(view) if view.state == TaskState::Done => Studied::Ran,
            _ if stop.stopped() => Studied::Stopped,
            Some(view) if view.state == TaskState::Failed => Studied::Failed(threw.unwrap_or_else(|| {
                // Ended by the crew itself: said so, never as what the study broke off for.
                format!("The study's swarm ended it: {}", or(&view.why, "it failed"))
            })),
            _ => Studied::Failed(STUDY_STOPPED.to_string()),
        }
    }

    /// `delegate(conversation, task, steps)`: one scout, waited for. None when the conversation was stopped meanwhile.
    ///
    /// # Errors
    ///
    /// It could not start, failed, was stopped, took too long, or came back with nothing: never a report.
    pub fn delegate(&self, conversation: &str, task: &str, steps: i32, stop: &Stop) -> Option<Result<String, String>> {
        let scout = agent_role::scout();
        let brief = format!("The job: {}", kotlin::trim(task));
        let ask = Ask { steps: Some(steps), stop: Some(stop), ..Ask::new(conversation, Some(&scout), &brief) };
        self.waited(conversation, self.spawn(&ask), ("The helper", "without a report"), stop)
    }

    /// `consult(conversation, caller, brief)`: an advisor, waited for. Each asking task has only so many, counted from the log.
    ///
    /// # Errors
    ///
    /// As [`Self::delegate`]'s, or it has asked for as many as it may.
    pub fn consult(
        &self,
        conversation: &str,
        caller: Option<&CrewRun>,
        brief: &str,
        stop: &Stop,
    ) -> Option<Result<String, String>> {
        let starter = caller.map_or(crew_log::ROOT, |by| by.task.as_str());
        let cap = self.profile_of(conversation).map_or(consult_brief::DEFAULT_CAP, |p| p.consults);
        // Counted and started before the same task's next is counted: two of one round are asked at once.
        let one = held(&self.0.consulting).entry((conversation.to_string(), starter.to_string())).or_default().clone();
        let one = one.lock().unwrap_or_else(PoisonError::into_inner);
        let tasks = self.of(conversation).snapshot().tasks;
        let asked = tasks.iter().filter(|t| t.role == agent_role::ADVISOR && t.parent == starter).count();
        if i32::try_from(asked).map_or(true, |asked| asked >= cap) {
            return Some(Err(format!(
                "No more consults for this task: {asked} of {cap} were asked. Decide with what you have."
            )));
        }
        let advisor = agent_role::advisor();
        let ask = Ask { caller, stop: Some(stop), ..Ask::new(conversation, Some(&advisor), brief) };
        let spawned = self.spawn(&ask);
        drop(one);
        self.waited(conversation, spawned, ("The advisor", "without an answer"), stop)
    }

    /// The report of the agent that was `spawned`, waited for. Once it is stopped nobody waits, so the agent works no more either: one that
    /// went on would be paid for and read by none (B1617).
    fn waited(
        &self,
        conversation: &str,
        spawned: Spawned,
        (who, without): (&str, &str),
        stop: &Stop,
    ) -> Option<Result<String, String>> {
        let Some(id) = spawned.task else {
            if stop.stopped() {
                return None;
            }
            return Some(Err(spawned.refused.unwrap_or_else(|| format!("{who} could not start."))));
        };
        let crew = self.of(conversation);
        let ids = [id];
        let Ok(views) = crew.wait(&ids, true, DELEGATE_WAIT, None, stop) else {
            crew.cancel(&ids);
            return None;
        };
        let view = views.into_iter().next()?;
        Some(match view.state {
            TaskState::Done if kotlin::is_blank(&view.report) => Err(format!("{who} came back {without}.")),
            TaskState::Done => Ok(view.report),
            TaskState::Failed => Err(or(&view.why, &format!("{who} failed."))),
            TaskState::Cancelled | TaskState::Stopped => Err(format!("{who} was stopped.")),
            _ => {
                crew.cancel(&ids);
                Err(format!("{who} took longer than {} minutes and was stopped.", DELEGATE_WAIT / 60_000))
            }
        })
    }

    // ---- questions ----------------------------------------------------------------------------------------

    /// `ask(agent, tool, title, detail)`: a crew's agent's question that needs the person's yes, asked as its profile says:
    /// in the tray, of the agent that started it (whose yes never counts), or answered no and said. None when the person said
    /// yes; else what the agent is told. Every path that asks for a crew goes through this.
    #[must_use]
    pub fn ask(&self, agent: &CrewRun, tool: &str, title: &str, detail: &str) -> Option<String> {
        let profile = self.profile_of(&agent.crew);
        match profile.as_ref().map_or(run_profile::ASSUME, |p| p.asks.as_str()) {
            run_profile::WAIT => (!self.ask_in_tray(agent, title, detail)).then(|| tool_tiers::DENIED.to_string()),
            run_profile::PARENT => {
                let crew = self.of(&agent.crew);
                let parent = crew.snapshot().task(&agent.task).map(|t| t.parent.clone());
                let words = format!(
                    "{} would {tool}: {title}. It needs the person's yes, which no agent can give.",
                    agent.label()
                );
                crew.send(&agent.task, parent.as_deref().unwrap_or(crew_log::ROOT), &words);
                Some(format!(
                    "Not done: {tool} needs the person's yes. Your question went to the agent that started you; a yes from an agent does not count. Say in your report what you would do and why."
                ))
            }
            _ => Some(assumptions::assumed_no(tool, title)),
        }
    }

    /// `askInTray(agent, title, detail)`: the person asked in the tray, the task parked meanwhile. Under a profile a question
    /// never waits for ever: unanswered for [`TRAY_DEADLINE_MS`] it is no, and said so.
    #[must_use]
    pub fn ask_in_tray(&self, agent: &CrewRun, title: &str, detail: &str) -> bool {
        let Some(open) = self.opened(&agent.crew) else { return false };
        // With no id for a phone to answer to, it is not asked: the safe answer.
        let Ok(id) = super::uuid() else { return false };
        open.crew.waiting(&agent.task, title);
        self.0.tray.put(Row {
            id: id.clone(),
            conversation: agent.crew.clone(),
            task: agent.task.clone(),
            who: agent.label(),
            title: title.to_string(),
            detail: detail.to_string(),
        });
        self.0.app.changed();
        let about = [format!("crew:{}", agent.crew), format!("task:{}/{}", agent.crew, agent.task)];
        // The question is a model's words: quoted, one line.
        let quoted = one_line::quoted(title, one_line::MAX);
        let asks = format!("{} asks: {quoted} (tray row {id})", agent.label());
        self.0.app.tell(kind::QUESTION, &asks, &about);
        let deadline = open.profile.is_some().then(|| *held(&self.0.tray_waits));
        let answer = self.0.tray.wait(&id, deadline, &agent.stop);
        if answer == Answer::Late {
            let words = format!(
                "No answer in {} minutes to {}'s question {quoted}: taken as no.",
                TRAY_DEADLINE_MS / 60_000,
                agent.label()
            );
            // The log may be sent to somebody, and the question names what it is about: Claude at the desk hears it whole.
            self.0.app.event(&format!(
                "crew {}: no answer in {} minutes to a question of {}: taken as no",
                agent.crew,
                TRAY_DEADLINE_MS / 60_000,
                agent.label()
            ));
            self.0.app.tell(kind::NOTICE, &words, &about);
        }
        let yes = answer == Answer::Said(true);
        self.0.app.changed();
        open.crew.answered(&agent.task, yes);
        yes
    }

    // ---- stopping and letting go --------------------------------------------------------------------------

    /// `forget()`: every crew stopped and let go of, and nothing they write after this kept.
    pub fn forget(&self) {
        {
            let mut shown = held(&self.0.shown);
            self.0.era.fetch_add(1, Ordering::SeqCst);
            shown.clear();
        }
        let all = std::mem::take(&mut *held(&self.0.open));
        for open in all.values() {
            open.crew.close();
            open.crew.cancel_all();
        }
        held(&self.0.full).clear();
        self.0.reviews.forget(all.into_keys().collect());
        // This desk's out of the synced list; the other desks' stay, or a sync would delete them everywhere.
        if let Err(why) = self.0.schedules.forget_here() {
            self.0.app.event(&format!("schedules: {why}"));
        }
        // Behind any write already under way.
        let files = self.0.files.clone();
        self.0.keeper.put(move || files.remove_folder(crew_log::FOLDER));
        self.0.app.changed();
    }

    /// The conversation deleted, and its crew with it: its agents stopped, and its logs and transcripts gone from the disk behind
    /// whatever of theirs is being written, but for the writes that wait for the person's Keep. Waited for.
    ///
    /// # Errors
    ///
    /// What waits could not be written down: its record stays whole.
    pub fn delete(&self, conversation: &str) -> Result<(), String> {
        held(&self.0.gone).insert(folder(conversation), conversation.to_string());
        if let Some(open) = held(&self.0.open).remove(conversation) {
            open.crew.close();
            open.crew.cancel_all();
        }
        held(&self.0.shown).remove(conversation);
        let (shared, of) = (self.0.clone(), conversation.to_string());
        let went = Arc::new(Mutex::new(Ok(())));
        let how = went.clone();
        self.0.keeper.done(move || {
            *held(&how) = shared.reviews.gone(&of);
            // The other devices' own runs of it are a conversation's that is gone too.
            shared.files.remove_folder(&crew_history::dir(&of));
        });
        self.0.app.changed();
        std::mem::replace(&mut *held(&went), Ok(()))
    }

    /// `forgetCrew(conversation)`: an ended crew let go of. Its log stays, and [`Self::of`] reads it again if asked.
    pub fn forget_crew(&self, conversation: &str) {
        let Some(open) = self.opened(conversation) else { return };
        if open.crew.snapshot().tasks.iter().any(|t| at_work(t.state)) {
            return;
        }
        held(&self.0.open).remove(conversation);
        open.crew.close();
    }

    /// `stop(conversation)`: every agent of its crew stopped: the person's Stop.
    pub fn stop(&self, conversation: &str) {
        if let Some(open) = self.opened(conversation) {
            open.crew.cancel_all();
        }
        // Its root was to be cued in a moment, and nothing is past a stop.
        let looked = held(&self.0.looks).contains_key(conversation);
        if looked {
            self.root_done(conversation, Some(STOPPED));
        }
    }

    /// Stopped as [`Self::stop`] does, and cut off as [`Self::stop_all`]'s are: its work is not done, nor stopped by the person.
    pub fn cut(&self, conversation: &str) {
        if self.working(conversation) {
            held(&self.0.cut_off).insert(conversation.to_string());
            self.stop(conversation);
        }
    }

    /// `stopAll()`: every crew stopped, whichever conversation began it, waiting tasks and all: Ai turned off.
    pub fn stop_all(&self) {
        // Counted before they are looked for: a crew that begins now is either among them or finds that it was (B1407).
        self.0.stops.fetch_add(1, Ordering::SeqCst);
        let open: Vec<(String, bool)> = held(&self.0.open)
            .iter()
            .map(|(of, open)| (of.clone(), open.crew.snapshot().active().next().is_some()))
            .collect();
        held(&self.0.cut_off).extend(open.iter().filter(|(_, works)| *works).map(|(of, _)| of.clone()));
        for (of, _) in &open {
            self.stop(of);
        }
    }

    /// `stops`: how often [`Self::stop_all`] was asked: a unit begun before the last of them, whose crew came after it, does not go on.
    pub fn stops(&self) -> u64 {
        self.0.stops.load(Ordering::SeqCst)
    }

    /// `wasCutOff(conversation)`: whether [`Self::stop_all`] or [`Self::cut`] cut its crew off, said once: its work is not done, nor stopped by
    /// the person.
    pub fn was_cut_off(&self, conversation: &str) -> bool {
        held(&self.0.cut_off).remove(conversation)
    }

    /// `cancel(conversation, task)`: one agent, and those it started, stopped.
    pub fn cancel(&self, conversation: &str, task: &str) {
        if let Some(open) = self.opened(conversation) {
            open.crew.cancel(&[task.to_string()]);
        }
    }

    /// A note of Claude's at the person's desk to a task that works, or to its crew's root: led as Claude's, read as any note is, and
    /// no more than a note: what they may do is what they were given.
    ///
    /// # Errors
    ///
    /// Nobody would read it, and why.
    pub fn claude_says(&self, conversation: &str, task: &str, words: &str) -> Result<(), String> {
        let open = self.opened(conversation).ok_or_else(|| format!("No crew {conversation} is open in the app."))?;
        if task != crew_log::ROOT && open.crew.snapshot().task(task).is_some_and(|t| t.state.ended()) {
            return Err(format!("{task} has ended: nobody would read it."));
        }
        open.crew.send(operator_words::BY, task, &operator_words::led(words)).map_or(Ok(()), Err)
    }

    /// When Claude at the desk spoke to its crew, and when something moved in it: a task began or ended, or something was
    /// written.
    #[must_use]
    pub fn claude_and_moves(&self, conversation: &str) -> (Vec<i64>, Vec<i64>) {
        let entries = self.opened(conversation).map(|open| open.crew.entries()).unwrap_or_default();
        let of = |is: &dyn Fn(&CrewEntry) -> bool| entries.iter().filter(|e| is(e)).map(|e| e.at).collect::<Vec<_>>();
        let said = of(&|e| e.kind == crew_log::NOTE && e.from == operator_words::BY);
        let mut moved = of(&|e| [crew_log::SPAWNED, crew_log::ENDED].contains(&e.kind.as_str()));
        moved.extend(self.reviews().of(conversation).iter().map(|w| w.at));
        (said, moved)
    }

    /// What a tool's answer to its root says of a note of Claude's that waits there: nobody else would tell it.
    #[must_use]
    pub fn claudes_note(&self, conversation: &str) -> String {
        let waits = |open: &Open| open.crew.unread_from(crew_log::ROOT, operator_words::BY);
        crew_fold::footer(self.opened(conversation).as_ref().map_or(0, waits))
    }

    /// `has(conversation)`: whether its crew is open in the app.
    #[must_use]
    pub fn has(&self, conversation: &str) -> bool {
        held(&self.0.open).contains_key(conversation)
    }

    /// `working(conversation)`: whether any agent of its crew works now.
    #[must_use]
    pub fn working(&self, conversation: &str) -> bool {
        self.opened(conversation).is_some_and(|open| open.crew.snapshot().active().next().is_some())
    }

    /// Whether its latest run goes on in this app: an agent works, its root answers, is to be cued in a moment or waits for its provider. One that
    /// was read again after the app closed under it, and waits for the person's Go on, does not. One that is over does for as long as its last
    /// answer is looked at ([`Self::looked_at`]).
    #[must_use]
    pub fn goes_on(&self, conversation: &str) -> bool {
        if held(&self.0.looked_at).contains_key(conversation) {
            return true;
        }
        let Some(open) = self.opened(conversation).filter(|open| !open.shut) else { return false };
        // One whose budget is spent has an answer to end in, and its agents theirs.
        if open.crew.is_over() {
            return false;
        }
        let of_root = |kind: &str| [crew_log::ROOT_BUSY, crew_log::ROOT_IDLE].contains(&kind);
        let answers = || {
            let entries = open.crew.entries();
            let last = entries.iter().rfind(|e| of_root(&e.kind));
            // One begun in this app whose root nobody has heard of yet has just begun: taken for one that the app had closed under, it was told
            // of before its first word.
            last.map_or(!open.read, |e| e.kind == crew_log::ROOT_BUSY)
        };
        open.crew.snapshot().active().next().is_some()
            || answers()
            || held(&self.0.looks).contains_key(conversation)
            || held(&self.0.waits).contains_key(conversation)
            || held(&self.0.ending).contains(conversation)
    }

    /// Each run under a profile that is here and does not go on ([`Self::goes_on`]), by its conversation and how far its log has come.
    #[must_use]
    pub fn at_rest(&self) -> Vec<String> {
        let ids: Vec<String> = held(&self.0.open).keys().cloned().collect();
        let last = |id: &String| self.opened(id)?.crew.entries().last().map(|e| format!("{id}/{}/{}", e.at, e.seq));
        ids.iter().filter(|id| self.profile_of(id).is_some() && !self.goes_on(id)).filter_map(last).collect()
    }

    /// `shown[conversation]`: its crew as the panel shows it.
    #[must_use]
    pub fn shown(&self, conversation: &str) -> Option<CrewSnapshot> {
        held(&self.0.shown).get(conversation).cloned()
    }

    /// `shown`: every crew the panel shows, by its conversation.
    #[must_use]
    pub fn all_shown(&self) -> Vec<(String, CrewSnapshot)> {
        held(&self.0.shown).iter().map(|(id, crew)| (id.clone(), crew.clone())).collect()
    }

    /// `working`: the conversations whose crews have a task at work now.
    #[must_use]
    pub fn all_working(&self) -> Vec<String> {
        let shown = held(&self.0.shown);
        shown.iter().filter(|(_, crew)| crew.active().next().is_some()).map(|(id, _)| id.clone()).collect()
    }
}
