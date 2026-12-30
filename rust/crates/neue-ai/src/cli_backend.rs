//! `CliBackend.kt`: a coding plan's command-line app as Ai's model, Claude Code or Codex, installed and signed in by the
//! person. It runs its own loop and reaches the app's tools over the app's own server; what is read here is its stream
//! ([`neue_core::ai::cli`]), and the answer it ends with. It keeps the conversation itself, so each turn sends the new
//! message alone.
//!
//! It runs in a folder of its own ([`crate::private_folders::CLI_RUN`]), which holds this turn's instructions and the
//! server's token while it runs and nothing after. Neither those nor a word of the conversation stands in its arguments,
//! which any program on the computer can read.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Spent, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Image, Part, Role, StopReason, Usage};
use neue_core::ai::cli::claude::{self, ClaudeRun, ClaudeStream};
use neue_core::ai::cli::codex::{CodexRun, CodexStream};
use neue_core::ai::cli::unread::CliUnread;
use neue_core::ai::cli::{self, CliLaunch, CliWeb};
use neue_core::ai::queued::{self, Queued};
use neue_core::ai::wire::open_ai_chat;
use neue_core::kotlin;
use neue_net::live::Stop;

use crate::picture_files;
use crate::private_folders::{self, TurnFile};
use crate::programs::{self, Launch, Next};
use crate::secrets;

/// `CliBackend.QUEUE_LOOK_MS`: how often the queue is looked at while Claude Code works, and only then.
pub const QUEUE_LOOK: Duration = Duration::from_millis(300);

/// Which app it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliApp {
    /// Claude Code (`claude -p`).
    Claude,
    /// Codex (`codex exec`).
    Codex,
}

/// Where the app's own server is, and the token it asks for (`McpHandle`). Whoever holds the server keeps it open for as
/// long as a turn runs.
#[derive(Clone, PartialEq, Eq)]
pub struct Reaches {
    /// Its address, on this device.
    pub url: String,
    /// Its token.
    pub token: String,
}

impl std::fmt::Debug for Reaches {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reaches").field("url", &self.url).finish_non_exhaustive()
    }
}

/// A command-line app, for the turns of one conversation.
pub struct CliBackend {
    app: CliApp,
    program: String,
    work_dir: PathBuf,
    ai_root: PathBuf,
    reaches: Reaches,
    stop: Stop,
    now: Box<dyn Fn() -> i64 + Send>,
    /// The budget its answer is given under.
    spent: Option<Spent>,
}

/// So many calls refused for a budget that is spent end an answer of Codex's, whose rounds it may not tell apart. Claude Code always says where
/// a message of its begins.
const REFUSALS: usize = 12;

/// When an app with a loop of its own has had its one round after it was told that its budget is spent. Its rounds are not the app's to
/// count: a call refused in a later round than the first refused one ends it, and several of one message of Claude Code's never do.
#[derive(Default)]
struct Told {
    /// The round of the first refused call, and how many had been refused as it ended.
    first: Option<(usize, usize)>,
}

impl Told {
    /// Whether it is over, with `refused` calls by now, in round `round`, and by their number alone past `most`.
    fn ends(&mut self, refused: usize, round: usize, most: Option<usize>) -> bool {
        if refused == 0 {
            return false;
        }
        let (first, by) = self.first.get_or_insert((round, refused));
        if round == *first {
            *by = refused;
        }
        refused > *by || most.is_some_and(|most| refused > most)
    }
}

impl std::fmt::Debug for CliBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CliBackend").field("app", &self.app).field("reaches", &self.reaches).finish_non_exhaustive()
    }
}

/// How one launch ended: its last word, its exit, and whether it showed any of an answer.
struct Run {
    finished: Option<BackendEvent>,
    code: i32,
    errors: String,
    spoke: bool,
    /// Whether it named its conversation: Codex does as soon as it has it, before anything else.
    named: bool,
    /// What it had used, where it ended in an error.
    used: Option<Usage>,
}

impl Run {
    /// Whether it did not know the conversation it was to go on with. Claude Code says so; Codex's words for it are not
    /// known, and one that ended before it named any had none, but
    /// where it says that nobody is signed in or that the plan's limit is met.
    fn lost_session(&self, app: CliApp) -> bool {
        if app == CliApp::Codex {
            let answered = match self.finished {
                Some(BackendEvent::Finished { .. }) => true,
                Some(BackendEvent::Failed { auth, retryable, .. }) => auth || retryable,
                _ => false,
            };
            return !self.named && !answered;
        }
        let said = match &self.finished {
            Some(BackendEvent::Failed { message, .. }) => Some(message.as_str()),
            _ => None,
        };
        cli::lost_session(said) || cli::lost_session(Some(&self.errors))
    }
}

/// Its stream, read a line at a time.
enum Stream {
    Claude(Box<ClaudeStream>),
    Codex(Box<CodexStream>),
}

impl Stream {
    fn line(&mut self, raw: &str) -> Vec<BackendEvent> {
        match self {
            Self::Claude(stream) => stream.line(raw),
            Self::Codex(stream) => stream.line(raw),
        }
    }

    /// How many rounds of the model's it can tell apart: messages of Claude Code's, and of Codex what it said between its calls.
    fn rounds(&self) -> usize {
        match self {
            Self::Claude(stream) => stream.steps(),
            Self::Codex(stream) => stream.rounds(),
        }
    }

    fn finished(&self) -> Option<BackendEvent> {
        match self {
            Self::Claude(stream) => stream.finished().cloned(),
            Self::Codex(stream) => stream.finished(),
        }
    }

    /// Codex does not say it of a turn that failed.
    fn used(&self) -> Option<Usage> {
        match self {
            Self::Claude(stream) => stream.used().cloned(),
            Self::Codex(_) => None,
        }
    }

    fn steps(&self) -> usize {
        match self {
            Self::Claude(stream) => stream.steps(),
            Self::Codex(stream) => stream.steps(),
        }
    }

    /// How often what it reads next was settled anew. Codex is handed its one message and no more.
    fn turnings(&self) -> usize {
        if let Self::Claude(stream) = self { stream.turnings() } else { 0 }
    }

    /// How often it called a tool, the app's own among them, for the same.
    fn calls(&self) -> usize {
        if let Self::Claude(stream) = self { stream.calls() } else { 0 }
    }

    /// Codex's queue is not looked at.
    fn begun(&self) -> bool {
        matches!(self, Self::Claude(stream) if stream.begun())
    }
}

/// The person's queue, looked at while the app works.
type Inbox<'a> = Option<&'a mut dyn FnMut() -> Vec<Queued>>;
type Emit<'a> = &'a mut dyn FnMut(BackendEvent) -> ControlFlow<()>;

impl CliBackend {
    /// `app` at `program`, run in `work_dir` with the pictures under `ai_root` and the tools at `reaches`. `now` is the clock
    /// a queued message is dated by, `stop` ends what is under way.
    #[must_use]
    pub fn new(
        app: CliApp,
        program: &str,
        (work_dir, ai_root): (&Path, &Path),
        reaches: Reaches,
        stop: Stop,
        now: Box<dyn Fn() -> i64 + Send>,
    ) -> Self {
        Self {
            app,
            program: program.to_string(),
            work_dir: work_dir.to_path_buf(),
            ai_root: ai_root.to_path_buf(),
            reaches,
            stop,
            now,
            spent: None,
        }
    }

    /// Another run's stop: one that was stopped stays so.
    pub fn under(&mut self, stop: Stop) {
        self.stop = stop;
    }

    /// The launch of a turn, with the files it needs while it runs.
    fn launch(
        &self,
        request: &TurnRequest,
        (words, resume): (&str, Option<&str>),
        images: &[Image],
        fed: bool,
    ) -> std::io::Result<(CliLaunch, Vec<TurnFile>)> {
        // Its own web tools only where the app offered its own, and only when the person allows the outside without asking.
        let web = CliWeb::for_turn(request);
        let (model, effort) = (request.model.as_str(), request.effort.as_str());
        if self.app == CliApp::Claude {
            let system = TurnFile::new(&self.work_dir, "system", "md", &request.system)?;
            // The token lives in memory; on disk only in this file, only while this turn runs.
            let config = claude::mcp_config(&self.reaches.url, &self.reaches.token);
            let config = TurnFile::new(&self.work_dir, "mcp", "json", &config)?;
            let whole = |file: &TurnFile| whole(file.path()).display().to_string();
            let launch = ClaudeRun {
                program: &self.program,
                system_file: &whole(&system),
                mcp_file: &whole(&config),
                model,
                effort,
                resume,
                web,
                max_turns: request.max_turns,
                stream_input: fed,
            }
            .launch(words, images);
            return Ok((launch, vec![system, config]));
        }
        // Codex takes no instructions from its command line: the first message of a conversation carries them, and its own
        // session keeps them.
        let carries = resume.is_none_or(kotlin::is_blank);
        let prompt = if carries {
            format!("<instructions>\n{}\n</instructions>\n\n{words}", request.system)
        } else {
            words.to_string()
        };
        let files = images.iter().filter_map(|i| picture_files::of_conversation(&self.ai_root, &i.file));
        let launch = CodexRun {
            program: &self.program,
            work_dir: &whole(&self.work_dir).display().to_string(),
            mcp_url: &self.reaches.url,
            token: &self.reaches.token,
            model,
            effort,
            resume,
            image_files: files.map(|file| whole(&file).display().to_string()).collect(),
            web,
        }
        .launch(&prompt);
        Ok((launch, Vec::new()))
    }

    /// One launch, its events told as they come; none when it was stopped, here or by whoever takes the events.
    /// What it was told of the queue is added to `told`.
    fn run(&self, launch: CliLaunch, inbox: &mut Inbox<'_>, emit: Emit<'_>, told: &mut Vec<String>) -> Option<Run> {
        let fed = self.app == CliApp::Claude && inbox.is_some();
        let launch = Launch {
            args: launch.args,
            stdin: Some(launch.stdin),
            work_dir: Some(self.work_dir.clone()),
            env: launch.env,
        };
        let mut lines = programs::lines(&launch, fed, &self.stop);
        let mut stream = match self.app {
            CliApp::Claude => Stream::Claude(Box::default()),
            CliApp::Codex => Stream::Codex(Box::default()),
        };
        let (mut spoke, mut named) = (false, false);
        // What it was sent and has not begun on yet.
        let (mut unread, launched) = (CliUnread::default(), Instant::now());
        let clock = || i64::try_from(launched.elapsed().as_millis()).unwrap_or(i64::MAX);
        // Its queue is looked at once the model has begun to answer: its conversation is found then, and somebody is signed
        // in. What is written to one that ends before that is heard by nobody. And until its result: a message written in
        // that very moment is a turn of its own, whose result is read too. What is taken and cannot be written is not said
        // to be delivered, and the panel gives it back.
        let mut look = None;
        let (mut past, mut words) = (Told::default(), String::new());
        let most = (self.app == CliApp::Codex).then_some(REFUSALS);
        loop {
            // Told that its budget is spent it had a round to write in, and asks for more: it is ended, and what it said stays.
            if let Some(spent) = self.spent.as_ref().filter(|spent| past.ends(spent.refused(), stream.rounds(), most)) {
                spent.end();
                let whole = kotlin::trim(&words).to_string();
                let served = String::new();
                let finished =
                    BackendEvent::Finished { stop: StopReason::End, turn: None, usage: None, text: whole, served };
                return Some(Run {
                    finished: Some(finished),
                    code: 0,
                    errors: String::new(),
                    spoke,
                    named,
                    used: None,
                });
            }
            if look.is_some_and(|at| at <= Instant::now()) {
                look = Some(Instant::now() + QUEUE_LOOK);
                let taken = inbox.as_mut().map(|inbox| inbox()).unwrap_or_default();
                let at = clock();
                if !taken.is_empty() && lines.say(claude::user_line(&queued::line(&taken), &[])) {
                    told.push(queued::line(&taken));
                    if emit(BackendEvent::Delivered(queued::turn(&taken, (self.now)()))).is_break() {
                        return None;
                    }
                    unread.written(at);
                }
            }
            // Under a budget its refusals are looked at between its lines too: it may say nothing of a call that was refused.
            let wait = look.map(|at| at.saturating_duration_since(Instant::now()));
            match lines.next(wait.or(self.spent.as_ref().map(|_| QUEUE_LOOK))) {
                Next::Quiet => {}
                Next::Stopped => return None,
                Next::Line(line) => {
                    let called = stream.calls();
                    let events = stream.line(&line);
                    let calls = stream.calls() > called;
                    if let Some(left) = unread.line(stream.steps(), stream.turnings(), calls, clock())
                        && emit(BackendEvent::Taken(left)).is_break()
                    {
                        return None;
                    }
                    for event in events {
                        named |= matches!(event, BackendEvent::Session(_));
                        if let BackendEvent::TextDelta(more) = &event {
                            words += more;
                        }
                        spoke |= matches!(
                            event,
                            BackendEvent::TextDelta(_)
                                | BackendEvent::ToolSeen { .. }
                                | BackendEvent::ReasoningDelta(_)
                        );
                        if emit(event).is_break() {
                            return None;
                        }
                    }
                }
                Next::Exit { code, errors } => {
                    return Some(Run { finished: stream.finished(), code, errors, spoke, named, used: stream.used() });
                }
            }
            if fed && stream.finished().is_some() {
                look = None;
                lines.close();
            } else if fed && stream.begun() && look.is_none() {
                look = Some(Instant::now());
            }
        }
    }

    /// The answer, to its last event; none when it was stopped.
    fn answer(&self, request: &TurnRequest, mut inbox: Inbox<'_>, emit: Emit<'_>) -> Option<BackendEvent> {
        let last = request.history.iter().rfind(|t| t.role == Role::User && !t.is_tool_results());
        let message = last.map(said).unwrap_or_default();
        // A run stopped before the program took its message left it unheard: it goes with this one, its pictures too. Where the
        // program has no conversation of this yet, everything said before goes along.
        let unheard = cli::unheard(&request.history);
        let images: Vec<Image> = unheard.iter().copied().chain(last).flat_map(ChatTurn::images).cloned().collect();
        let fed = inbox.is_some();
        let failed = |why: &str| BackendEvent::Failed { message: why.to_string(), auth: false, retryable: false };
        if self.stop.stopped() {
            return None;
        }
        // Made for its owner alone when it is not there; it is, once the app has begun (`prepare_cli_run`).
        if !self.work_dir.is_dir() {
            if let Err(why) = std::fs::create_dir_all(&self.work_dir) {
                return Some(failed(&format!("The app's working folder could not be made: {why}")));
            }
            let _ = private_folders::owner_only(&self.work_dir);
        }
        let not = |why: std::io::Error| Some(failed(&format!("This turn's files could not be written: {why}")));
        let resume = request.resume.as_deref();
        let words = if resume.is_none_or(kotlin::is_blank) {
            cli::carried(&request.history, &message, cli::CAP)
        } else {
            let before = unheard.iter().map(|t| said(t));
            before.chain([message.clone()]).collect::<Vec<_>>().join("\n\n")
        };
        let (launch, made) = match self.launch(request, (&words, resume), &images, fed) {
            Ok(launch) => launch,
            Err(why) => return not(why),
        };
        let mut told = Vec::new();
        let mut run = self.run(launch, &mut inbox, emit, &mut told)?;
        drop(made);
        // A conversation begun in the old working folder, or on another computer, or stopped before the program had written it
        // down, is not found: its words go to a new session instead, before anything of this turn was shown.
        if resume.is_some_and(|r| !kotlin::is_blank(r)) && !run.spoke && run.lost_session(self.app) {
            // What was queued went to a program that is gone, and is already shown as delivered: it goes with the words.
            let mut words = vec![cli::carried(&request.history, &message, cli::CAP)];
            words.append(&mut told);
            let words = words.join("\n\n");
            let (launch, made) = match self.launch(request, (&words, None), &images, fed) {
                Ok(launch) => launch,
                Err(why) => return not(why),
            };
            run = self.run(launch, &mut inbox, emit, &mut told)?;
            drop(made);
        }
        // An end in an error spent what it spent.
        if let Some(used) = run.used.take()
            && emit(BackendEvent::Spent(used)).is_break()
        {
            return None;
        }
        Some(match run.finished {
            Some(BackendEvent::Failed { message, auth, retryable }) => {
                BackendEvent::Failed { message: self.kept_back(&message), auth, retryable }
            }
            Some(whole) => whole,
            None => {
                let errors = kotlin::lines(&run.errors);
                let words = errors.into_iter().rfind(|line| !kotlin::is_blank(line));
                let name = Path::new(&self.program).file_name().map(|n| n.to_string_lossy().into_owned());
                let stopped = || format!("{} stopped (exit {}).", name.unwrap_or_default(), run.code);
                BackendEvent::Failed {
                    message: self.kept_back(&words.map_or_else(stopped, ToString::to_string)),
                    auth: claude::looks_like_auth(&run.errors),
                    retryable: false,
                }
            }
        })
    }

    /// Its own words for what went wrong, without the server's token.
    fn kept_back(&self, said: &str) -> String {
        secrets::held_back(said, [self.reaches.token.as_str()])
    }
}

/// A turn's words, what the app says of the page before them.
fn said(turn: &ChatTurn) -> String {
    let parts = turn.parts.iter().filter_map(|part| match part {
        Part::Context(context) => Some(open_ai_chat::context_block(&context.text)),
        Part::Text(text) => Some(text.text.clone()),
        _ => None,
    });
    parts.collect::<Vec<_>>().join("\n\n")
}

fn whole(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

impl ModelBackend for CliBackend {
    fn runs_own_loop(&self) -> bool {
        true
    }

    /// Claude Code reads what is written to it at its next step; Codex takes its words once, so what is queued for it goes as
    /// the next message.
    fn takes_queue_mid_run(&self) -> bool {
        self.app == CliApp::Claude
    }

    fn held_to(&mut self, spent: &Spent) {
        self.spent = Some(spent.clone());
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        match self.answer(request, inbox, emit) {
            Some(end) => emit(end),
            None => ControlFlow::Break(()),
        }
    }
}
