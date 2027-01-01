//! A desk of our own for the crews' tests: made-up models that answer by what they were asked, tools that answer in words, a
//! person who says what a test has them say, and everything the crews tell the app written down. No request leaves it.
#![allow(dead_code)] // Not every file of tests uses all of it.

pub mod brains;

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::crews::agent::CrewRun;
use neue_ai::crews::running::{App, Crews, Panel};
use neue_ai::crews::tools::{Answer, Asks, Call, Proposal};
use neue_ai::mcp_desk::McpHandle;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Thrown, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::tool_tiers::{self, ASK, OFF};
use neue_core::json::{Element, Object};
use neue_core::kotlinx::{self, Typed};
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;

pub fn held<T: ?Sized>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a made-up model does when it is asked: its events, the last its answer.
pub type Mind = Arc<dyn Fn(&AiConnection, &TurnRequest, &Stop) -> Vec<BackendEvent> + Send + Sync>;
/// What a tool answers.
pub type Hand = Arc<dyn Fn(&ToolUse, &CrewRun) -> Result<ToolResult, Thrown> + Send + Sync>;

struct Made {
    on: AiConnection,
    mind: Mind,
    stop: Stop,
}

impl ModelBackend for Made {
    fn runs_own_loop(&self) -> bool {
        self.on.id.starts_with("own-loop")
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        for event in (self.mind)(&self.on, request, &self.stop) {
            if self.stop.stopped() {
                return ControlFlow::Break(());
            }
            emit(event)?;
        }
        ControlFlow::Continue(())
    }
}

/// The clock of the computer, or one a test moves.
pub struct Time(pub Mutex<Option<i64>>, Instant);

type Then = Box<dyn FnOnce()>;

thread_local! {
    static AT_NEXT: std::cell::Cell<Option<Then>> = const { std::cell::Cell::new(None) };
}

/// What is done as this thread next asks what time it is: between two steps that nothing else of a test's stands between.
pub fn at_the_next_look(then: impl FnOnce() + 'static) {
    AT_NEXT.set(Some(Box::new(then)));
}

impl Clock for Time {
    fn now(&self) -> i64 {
        if let Some(then) = AT_NEXT.take() {
            then();
        }
        held(&self.0).unwrap_or_else(|| 1_000_000 + i64::try_from(self.1.elapsed().as_millis()).unwrap_or(0))
    }

    fn today(&self) -> String {
        "2099-01-02".to_string()
    }
}

/// The app, as a crew knows it.
pub struct Desk {
    pub prefs: Mutex<AiPrefs>,
    pub mind: Mutex<Mind>,
    pub hand: Mutex<Hand>,
    pub models: Mutex<Option<Vec<String>>>,
    pub listed: Mutex<usize>,
    /// Each model made: on which connection.
    pub made: Mutex<Vec<AiConnection>>,
    /// Each call run, in whose name.
    pub ran: Mutex<Vec<(String, String)>>,
    pub says_yes: Mutex<bool>,
    pub confirmed: Mutex<Vec<String>>,
    /// How long the person takes to answer a question, and the most that stood before them at once.
    pub asking: Mutex<Duration>,
    asked_now: AtomicUsize,
    pub asked_at_once: AtomicUsize,
    pub events: Mutex<Vec<String>>,
    pub notes: Mutex<Vec<String>>,
    pub told: Mutex<Vec<(String, String, Vec<String>)>>,
    /// The conversations kept.
    pub sessions: Mutex<Vec<AiSession>>,
    /// The one in the panel, and whether it answers.
    pub panel_shows: Mutex<Option<(String, bool)>>,
    pub plan: Mutex<Vec<String>>,
    pub cues: Mutex<Vec<(String, String)>>,
    pub mode: Mutex<Option<String>>,
    pub proposed: Mutex<Vec<Proposal>>,
    /// While there is one, a conversation takes until then to be on the disk.
    pub saves: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    crews: OnceLock<Weak<Crews>>,
}

impl App for Desk {
    fn prefs(&self) -> AiPrefs {
        held(&self.prefs).clone()
    }

    fn name(&self) -> String {
        "Ai".to_string()
    }

    fn soul(&self) -> String {
        "A made-up soul.".to_string()
    }

    fn tools(&self) -> Vec<ToolSpec> {
        ai_tools::all().to_vec()
    }

    fn panel(&self) -> Option<AiConnection> {
        let prefs = held(&self.prefs);
        prefs.connections.iter().find(|c| Some(&c.id) == prefs.active.as_ref()).cloned()
    }

    fn panel_mode(&self) -> Option<String> {
        held(&self.mode).clone()
    }

    fn session(&self, conversation: &str) -> Option<AiSession> {
        let kept = held(&self.sessions).iter().find(|s| s.id == conversation).cloned();
        kept.or_else(|| {
            let mode = held(&self.mode).clone()?;
            Some(AiSession { mode, ..AiSession::new(conversation) })
        })
    }

    fn keep(&self, session: &AiSession) {
        let mut all = held(&self.sessions);
        all.retain(|s| s.id != session.id);
        all.push(session.clone());
    }

    fn saved(&self) {
        if let Some(until) = held(&self.saves).take() {
            let _ = until.recv_timeout(std::time::Duration::from_secs(20));
        }
    }

    fn panel_is(&self, conversation: &str) -> Panel {
        match &*held(&self.panel_shows) {
            Some((there, answers)) if there == conversation && *answers => Panel::Working,
            Some((there, _)) if there == conversation => Panel::Idle,
            _ => Panel::Elsewhere,
        }
    }

    fn plan(&self, _: &str) -> Vec<String> {
        held(&self.plan).clone()
    }

    fn cue(&self, conversation: &str, words: &str, _on: &str) -> bool {
        held(&self.cues).push((conversation.to_string(), words.to_string()));
        true
    }

    fn models(&self, _: &AiConnection) -> Option<Vec<String>> {
        *held(&self.listed) += 1;
        held(&self.models).clone()
    }

    fn backend(
        &self,
        on: &AiConnection,
        _served: Option<&McpHandle>,
        stop: &Stop,
    ) -> Result<Box<dyn ModelBackend + Send>, String> {
        held(&self.made).push(on.clone());
        Ok(Box::new(Made { on: on.clone(), mind: held(&self.mind).clone(), stop: stop.clone() }))
    }

    /// The person's tiers and the crew's profile, as the app's own host asks them.
    fn run(&self, call: &ToolUse, by: &CrewRun) -> Result<ToolResult, Thrown> {
        held(&self.ran).push((by.task.clone(), call.name.clone()));
        let crews = self.crews.get().and_then(Weak::upgrade).expect("the crews");
        let (prefs, on) = (App::prefs(self), by.connection.as_ref());
        let policy = ai_tools::named(&call.name).map(|spec| {
            let own = tool_tiers::policy_for(spec, Some(&call.input), &prefs, on);
            let under = crews.profile_of(&by.crew).map(|profile| {
                let of = tool_tiers::tiers_of(spec, Some(&call.input)).into_iter();
                of.map(|tier| profile.policy(tier, &prefs, on)).fold(own.clone(), |a, b| tool_tiers::stricter(&a, &b))
            });
            under.unwrap_or(own)
        });
        let refused = match policy.as_deref() {
            Some(OFF) => Some("That is off.".to_string()),
            Some(ASK) => crews.ask(by, &call.name, &format!("Run {}?", call.name), ("made up", "")),
            _ => None,
        };
        if let Some(why) = refused {
            let mut result = ToolResult::new(&call.id, &call.name, &why);
            result.is_error = true;
            return Ok(result);
        }
        let hand = held(&self.hand).clone();
        hand(call, by)
    }

    fn confirm(&self, title: &str, detail: &str, action: &str, _: &Stop) -> bool {
        self.asked_at_once.fetch_max(self.asked_now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        let takes = *held(&self.asking);
        thread::sleep(takes);
        self.asked_now.fetch_sub(1, Ordering::SeqCst);
        held(&self.confirmed).push(format!("{title}|{detail}|{action}"));
        *held(&self.says_yes)
    }

    fn event(&self, line: &str) {
        held(&self.events).push(line.to_string());
    }

    fn note(&self, words: &str) {
        held(&self.notes).push(words.to_string());
    }

    fn tell(&self, kind: &str, words: &str, about: &[String]) {
        held(&self.told).push((kind.to_string(), words.to_string(), about.to_vec()));
    }

    fn changed(&self) {}
}

impl Asks for Desk {
    fn recipe(&self, asked: &str) -> Result<AgentRole, String> {
        Err(format!("Not started: there is no {asked}."))
    }

    fn deck(&self) -> (Option<String>, Option<String>) {
        (Some("d-1".to_string()), None)
    }

    fn device(&self) -> String {
        "A made-up desk".to_string()
    }

    fn propose(&self, proposal: Proposal) {
        held(&self.proposed).push(proposal);
    }
}

/// A desk, its crews and the folder they are kept in.
pub struct Room {
    pub desk: Arc<Desk>,
    pub crews: Arc<Crews>,
    pub time: Arc<Time>,
    pub root: neue_profile::DataRoot,
    _profile: neue_profile::Scratch,
}

/// A stored thing as its text says, the rest at its defaults.
pub fn plain<T: Typed>(text: &str) -> T {
    kotlinx::constant(text)
}

pub fn connection(id: &str) -> AiConnection {
    AiConnection { id: id.into(), model: "scripted".into(), ..plain(r#"{"id":"","provider":"anthropic"}"#) }
}

impl Room {
    pub fn new() -> Self {
        let profile = neue_profile::DataRoot::scratch().expect("a folder");
        let root = profile.root().clone();
        Self::at(root, profile)
    }

    fn at(root: neue_profile::DataRoot, profile: neue_profile::Scratch) -> Self {
        let on = connection("c-made");
        let prefs = AiPrefs { active: Some(on.id.clone()), connections: vec![on], ..plain("{}") };
        let desk = Arc::new(Desk {
            prefs: Mutex::new(prefs),
            mind: Mutex::new(Arc::new(|_, _, _| vec![answers("Report")])),
            hand: Mutex::new(Arc::new(|call, _| Ok(ToolResult::new(&call.id, &call.name, "Found it.")))),
            models: Mutex::default(),
            listed: Mutex::default(),
            made: Mutex::default(),
            ran: Mutex::default(),
            says_yes: Mutex::new(true),
            confirmed: Mutex::default(),
            asking: Mutex::default(),
            asked_now: AtomicUsize::new(0),
            asked_at_once: AtomicUsize::new(0),
            events: Mutex::default(),
            notes: Mutex::default(),
            told: Mutex::default(),
            sessions: Mutex::default(),
            panel_shows: Mutex::default(),
            plan: Mutex::default(),
            cues: Mutex::default(),
            mode: Mutex::default(),
            proposed: Mutex::default(),
            saves: Mutex::default(),
            crews: OnceLock::new(),
        });
        let time = Arc::new(Time(Mutex::default(), Instant::now()));
        let mut made = Self { crews: Self::opened(&desk, &root, &time), desk, time, root, _profile: profile };
        made.again();
        made
    }

    fn opened(desk: &Arc<Desk>, root: &neue_profile::DataRoot, time: &Arc<Time>) -> Arc<Crews> {
        let traces = Traces::new(root.clone(), time.clone());
        Arc::new(Crews::new(desk.clone(), Arc::new(AiFiles::new(root.clone())), traces, "1.0.0"))
    }

    /// The app opened again on the same folder: what it held in memory is gone.
    pub fn again(&mut self) {
        self.crews.settle();
        self.desk = Arc::new(Desk::like(&self.desk));
        self.crews = Self::opened(&self.desk, &self.root, &self.time);
        let _ = self.desk.crews.set(Arc::downgrade(&self.crews));
    }

    pub fn mind(&self, mind: impl Fn(&AiConnection, &TurnRequest, &Stop) -> Vec<BackendEvent> + Send + Sync + 'static) {
        *held(&self.desk.mind) = Arc::new(mind);
    }

    pub fn hand(&self, hand: impl Fn(&ToolUse, &CrewRun) -> Result<ToolResult, Thrown> + Send + Sync + 'static) {
        *held(&self.desk.hand) = Arc::new(hand);
    }

    /// One of the crew's tools, called by the conversation itself.
    pub fn tool(&self, conversation: &str, name: &str, input: &str) -> Answer {
        let Ok(Element::Object(input)) = neue_core::json::parse(input) else { panic!("{input}") };
        let stop = Stop::new();
        let call = Call { me: None, conversation: Some(conversation), stop: &stop };
        self.crews.tool(call, &*self.desk, name, &input).expect("a crew's tool")
    }

    /// A crew's file, or one beside the crews' folder.
    pub fn path(&self, of: &str) -> PathBuf {
        let of = of.strip_prefix("../").map_or_else(|| format!("ai/crews/{of}"), |of| format!("ai/{of}"));
        self.root.file_path(&of).expect("a path")
    }

    pub fn read(&self, of: &str) -> Option<String> {
        self.crews.settle();
        std::fs::read_to_string(self.path(of)).ok()
    }

    pub fn put(&self, of: &str, text: &str) {
        let path = self.path(of);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        std::fs::write(path, text).expect("written");
    }
}

impl Desk {
    /// The same person's desk, with nothing said or done on it yet.
    fn like(other: &Self) -> Self {
        Self {
            prefs: Mutex::new(held(&other.prefs).clone()),
            mind: Mutex::new(held(&other.mind).clone()),
            hand: Mutex::new(held(&other.hand).clone()),
            models: Mutex::new(held(&other.models).clone()),
            listed: Mutex::default(),
            made: Mutex::default(),
            ran: Mutex::default(),
            says_yes: Mutex::new(*held(&other.says_yes)),
            confirmed: Mutex::default(),
            asking: Mutex::default(),
            asked_now: AtomicUsize::new(0),
            asked_at_once: AtomicUsize::new(0),
            events: Mutex::default(),
            notes: Mutex::default(),
            told: Mutex::default(),
            sessions: Mutex::new(held(&other.sessions).clone()),
            panel_shows: Mutex::new(held(&other.panel_shows).clone()),
            plan: Mutex::new(held(&other.plan).clone()),
            cues: Mutex::default(),
            mode: Mutex::new(held(&other.mode).clone()),
            proposed: Mutex::default(),
            saves: Mutex::default(),
            crews: OnceLock::new(),
        }
    }
}

pub fn used(input: i64, output: i64, cost: Option<f64>) -> Usage {
    Usage { input, output, cost_usd: cost, ..Usage::default() }
}

/// A round's end with these parts.
pub fn round(parts: Vec<Part>, usage: Usage) -> BackendEvent {
    let stop = if parts.iter().any(|p| matches!(p, Part::ToolUse(_))) { StopReason::ToolUse } else { StopReason::End };
    let turn = Some(ChatTurn::new(Role::Assistant, parts, 0));
    BackendEvent::Finished { stop, turn, usage: Some(usage), text: String::new(), served: String::new() }
}

pub fn answers(words: &str) -> BackendEvent {
    round(vec![Part::of_text(words)], used(200, 30, None))
}

pub fn call(id: &str, name: &str, with: &[(&str, &str)]) -> Part {
    let mut input = Object::default();
    for (key, value) in with {
        input.put(*key, Element::string(*value));
    }
    Part::ToolUse(ToolUse { id: id.into(), name: name.into(), input, extra: None, extra_from: String::new() })
}

/// Everything a model was answered so far.
pub fn answered(request: &TurnRequest) -> Vec<ToolResult> {
    request.history.iter().flat_map(ChatTurn::tool_results).cloned().collect()
}

pub fn until(what: &str, is: impl Fn() -> bool) {
    let began = Instant::now();
    while !is() {
        assert!(began.elapsed() < Duration::from_mins(2), "never: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}
