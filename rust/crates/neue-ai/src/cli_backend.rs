//! `CliBackend.kt`: a coding plan's command-line app as Ai's model, Claude Code or Codex, installed and signed in by the
//! person. It runs its own loop and reaches the app's tools over the app's own server; what is read here is its stream
//! ([`neue_core::ai::cli`]), and the answer it ends with. It keeps the conversation itself, so each turn sends the new
//! message alone.
//!
//! It runs in a folder of its own ([`crate::private_folders::CLI_RUN`]), which holds this turn's instructions and the
//! server's token while it runs and nothing after. Neither those nor a word of the conversation stands in its arguments,
//! which any program on the computer can read.

use std::ops::ControlFlow;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Image, Part, Role};
use neue_core::ai::cli::claude::{self, ClaudeRun, ClaudeStream};
use neue_core::ai::cli::codex::{CodexRun, CodexStream};
use neue_core::ai::cli::{self, CliLaunch, CliWeb};
use neue_core::ai::queued::{self, Queued};
use neue_core::ai::wire::open_ai_chat;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_net::live::Stop;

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
}

impl Run {
    fn lost_session(&self) -> bool {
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

    fn finished(&self) -> Option<BackendEvent> {
        match self {
            Self::Claude(stream) => stream.finished().cloned(),
            Self::Codex(stream) => stream.finished(),
        }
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
        let files = images.iter().filter_map(|i| picture(&self.ai_root, &i.file));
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
    fn run(&self, launch: CliLaunch, inbox: &mut Inbox<'_>, emit: Emit<'_>) -> Option<Run> {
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
        let mut spoke = false;
        // Its queue is looked at once the model has begun to answer: its conversation is found then, and somebody is signed
        // in. What is written to one that ends before that is heard by nobody. And until its result: a message written in
        // that very moment is a turn of its own, whose result is read too. What is taken and cannot be written is not said
        // to be delivered, and the panel gives it back.
        let mut answers = false;
        let mut look = None;
        loop {
            if look.is_some_and(|at| at <= Instant::now()) {
                look = Some(Instant::now() + QUEUE_LOOK);
                let taken = inbox.as_mut().map(|inbox| inbox()).unwrap_or_default();
                if !taken.is_empty()
                    && lines.say(claude::user_line(&queued::line(&taken), &[]))
                    && emit(BackendEvent::Delivered(queued::turn(&taken, (self.now)()))).is_break()
                {
                    return None;
                }
            }
            match lines.next(look.map(|at| at.saturating_duration_since(Instant::now()))) {
                Next::Quiet => {}
                Next::Stopped => return None,
                Next::Line(line) => {
                    answers |= fed && begins(&line);
                    for event in stream.line(&line) {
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
                Next::Exit { code, errors } => return Some(Run { finished: stream.finished(), code, errors, spoke }),
            }
            if fed && stream.finished().is_some() {
                look = None;
                lines.close();
            } else if answers && look.is_none() {
                look = Some(Instant::now());
            }
        }
    }

    /// The answer, to its last event; none when it was stopped.
    fn answer(&self, request: &TurnRequest, mut inbox: Inbox<'_>, emit: Emit<'_>) -> Option<BackendEvent> {
        let last = request.history.iter().rfind(|t| t.role == Role::User && !t.is_tool_results());
        let message = last.map(said).unwrap_or_default();
        let images: Vec<Image> = last.map(|t| t.images().into_iter().cloned().collect()).unwrap_or_default();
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
        let (launch, made) = match self.launch(request, (&message, resume), &images, fed) {
            Ok(launch) => launch,
            Err(why) => return not(why),
        };
        let mut run = self.run(launch, &mut inbox, emit)?;
        drop(made);
        // A conversation begun in the old working folder is not found from this one: its words go to a new session instead,
        // before anything of this turn was shown.
        if self.app == CliApp::Claude
            && resume.is_some_and(|r| !kotlin::is_blank(r))
            && !run.spoke
            && run.lost_session()
        {
            let words = cli::carried(&request.history, &message, cli::CAP);
            let (launch, made) = match self.launch(request, (&words, None), &images, fed) {
                Ok(launch) => launch,
                Err(why) => return not(why),
            };
            run = self.run(launch, &mut inbox, emit)?;
            drop(made);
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

/// `ClaudeStream.begun`: whether a line of Claude Code's is its model's answer: a word of one as it comes, or a whole message
/// of the model's. Its `init` is not, which it may write before it finds that nobody is signed in; nor is a message of its own
/// (`<synthetic>`), in which it says so, or that a plan's limit is reached.
fn begins(line: &str) -> bool {
    let Ok(Element::Object(said)) = json::parse_strict(line) else { return false };
    let is = |o: &Object, key: &str, what: &str| matches!(o.get(key), Some(Element::Primitive { content, .. }) if content == what);
    if is(&said, "type", "stream_event") {
        return true;
    }
    let message = said.get("message").and_then(Element::as_object);
    is(&said, "type", "assistant") && message.is_some_and(|m| !is(m, "model", "<synthetic>"))
}

/// The pictures of conversations, in Ai's folder.
const IMAGES: &str = "images";

/// The picture `name` of a conversation, `images/…` under Ai's folder `root`, when it is a file and really stands there,
/// every link followed. Any other name is no picture.
fn picture(root: &Path, name: &str) -> Option<PathBuf> {
    let mut parts = Path::new(name).components();
    if parts.next() != Some(Component::Normal(IMAGES.as_ref())) || !parts.all(|p| matches!(p, Component::Normal(_))) {
        return None;
    }
    let file = root.join(name);
    let (real, folder) = (file.canonicalize().ok()?, root.join(IMAGES).canonicalize().ok()?);
    (real.starts_with(folder) && real.is_file()).then_some(file)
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

#[cfg(test)]
mod tests {
    use super::begins;

    /// `claudeCodeHasBegunOnceItsModelAnswersAndNotByItsOwnWords`.
    #[test]
    fn claude_code_has_begun_once_its_model_answers_and_not_by_its_own_words() {
        let says = |model: &str, content: &str| {
            format!(r#"{{"type":"assistant","message":{{"model":"{model}","content":{content}}}}}"#)
        };
        assert!(begins(r#"{"type":"stream_event","event":{"type":"message_start"}}"#));
        for answer in [
            r#"[{"type":"text","text":"Noted."}]"#,
            r#"[{"type":"tool_use","name":"made_up","input":{}}]"#,
            r#"[{"type":"text","text":"You would log in there."}]"#,
            "[]",
            r#""words""#,
        ] {
            assert!(begins(&says("made-up-1", answer)), "{answer}");
            assert!(!begins(&says("<synthetic>", answer)), "{answer}");
        }
        assert!(begins(r#"{"type":"assistant","message":{}}"#));
        for not in [
            r#"{"type":"assistant"}"#,
            r#"{"type":"system","subtype":"init"}"#,
            r#"{"type":"result","result":"Noted."}"#,
            "no event",
        ] {
            assert!(!begins(not), "{not}");
        }
    }
}
