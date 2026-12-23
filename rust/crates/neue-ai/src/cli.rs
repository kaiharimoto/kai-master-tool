//! `CliBackend.kt`: a coding plan's command-line app as Ai's model, Claude Code (`claude -p`) or Codex (`codex exec`),
//! installed and signed in by the person. It runs its own loop and reaches the app's tools over the app's own server; this
//! reads its stream into the chat's events and hands back the finished answer. It keeps the conversation itself, carried on by
//! its session's id, so a turn sends the new message alone.
//!
//! It runs in a folder of its own outside Ai's, which holds only this turn's instructions and the server's address and token,
//! its owner's alone, while the turn runs.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Image, Part, Role};
use neue_core::ai::cli::claude::{self, ClaudeRun, ClaudeStream};
use neue_core::ai::cli::codex::{CodexRun, CodexStream};
use neue_core::ai::cli::{self, CliLaunch, CliWeb};
use neue_core::ai::queued::{self, Queued};
use neue_core::ai::wire::open_ai_chat;
use neue_core::kotlin;
use neue_net::live::Stop;

use crate::private_folders::TurnFile;
use crate::program::{self, Got, Start};
use crate::programs::Programs;
use crate::secrets;

/// `CliBackend.QUEUE_LOOK_MS`: how often the queue is looked at while Claude Code works, and only then.
const LOOK: Duration = Duration::from_millis(300);

/// Which command-line app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    /// Claude Code.
    Claude,
    /// Codex.
    Codex,
}

/// Where the app's tools are served to it, and the token it must show.
#[derive(Clone, PartialEq, Eq)]
pub struct Tools {
    /// The address.
    pub url: String,
    /// The token.
    pub token: String,
}

/// A command-line app as a model.
pub struct CliBackend {
    app: App,
    program: String,
    folder: PathBuf,
    ai_root: PathBuf,
    tools: Tools,
    programs: Arc<Programs>,
    stop: Stop,
    now: Box<dyn Fn() -> i64 + Send>,
}

impl std::fmt::Debug for CliBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CliBackend").field("app", &self.app).finish_non_exhaustive()
    }
}

/// How one launch ended.
struct Run {
    finished: Option<BackendEvent>,
    exit: Option<(i32, String)>,
    /// It showed something of an answer.
    spoke: bool,
}

impl Run {
    fn lost_session(&self) -> bool {
        let failed = match &self.finished {
            Some(BackendEvent::Failed { message, .. }) => Some(message.as_str()),
            _ => None,
        };
        cli::lost_session(failed) || cli::lost_session(self.exit.as_ref().map(|(_, errors)| errors.as_str()))
    }
}

type Emit<'a> = &'a mut dyn FnMut(BackendEvent) -> ControlFlow<()>;
type Inbox<'a> = &'a mut dyn FnMut() -> Vec<Queued>;

impl CliBackend {
    /// `app` at `program`, working in `folder`, its pictures under `ai_root`, given `tools`; `now` is the clock its turns are
    /// dated by, `stop` ends what is under way.
    #[must_use]
    pub fn new(
        (app, program): (App, &str),
        (folder, ai_root): (&Path, &Path),
        tools: Tools,
        programs: Arc<Programs>,
        stop: Stop,
        now: Box<dyn Fn() -> i64 + Send>,
    ) -> Self {
        Self {
            app,
            program: program.to_string(),
            folder: folder.to_path_buf(),
            ai_root: ai_root.to_path_buf(),
            tools,
            programs,
            stop,
            now,
        }
    }

    /// Another run's stop: one that was stopped stays so.
    pub fn under(&mut self, stop: Stop) {
        self.stop = stop;
    }

    fn launch(
        &self,
        request: &TurnRequest,
        (words, resume): (&str, Option<&str>),
        images: &[Image],
        (open, made): (bool, &mut Vec<TurnFile>),
    ) -> std::io::Result<CliLaunch> {
        // Its own web tools only where the app offered its own, and only when the person allows the outside without asking.
        let web = CliWeb::for_turn(request);
        let (model, effort) = (request.model.as_str(), request.effort.as_str());
        let shown = |path: &Path| path.to_string_lossy().into_owned();
        Ok(match self.app {
            App::Claude => {
                let mut file = |stem: &str, extension: &str, text: &str| {
                    let file = TurnFile::new(&self.folder, stem, extension, text)?;
                    let path = shown(file.path());
                    made.push(file);
                    Ok::<String, std::io::Error>(path)
                };
                let system = file("system", "md", &request.system)?;
                // The token is on the disk only here, only while this turn runs.
                let tools = file("mcp", "json", &claude::mcp_config(&self.tools.url, &self.tools.token))?;
                ClaudeRun {
                    program: &self.program,
                    system_file: &system,
                    mcp_file: &tools,
                    model,
                    effort,
                    resume,
                    web,
                    max_turns: request.max_turns,
                    stream_input: open,
                }
                .launch(words, images)
            }
            App::Codex => {
                // It takes no instructions from the command line: a conversation's first message carries them.
                let first = resume.is_none_or(kotlin::is_blank);
                let prompt = if first {
                    format!("<instructions>\n{}\n</instructions>\n\n{words}", request.system)
                } else {
                    words.to_string()
                };
                let files = images.iter().map(|image| self.ai_root.join(&image.file)).filter(|file| file.is_file());
                CodexRun {
                    program: &self.program,
                    work_dir: &shown(&self.folder),
                    mcp_url: &self.tools.url,
                    token: &self.tools.token,
                    model,
                    effort,
                    resume,
                    image_files: files.map(|file| shown(&file)).collect(),
                    web,
                }
                .launch(&prompt)
            }
        })
    }

    /// The turn, its last event given back; none when it was stopped, here or by whoever takes the events.
    fn answer(&self, request: &TurnRequest, mut inbox: Option<Inbox>, emit: Emit) -> Option<BackendEvent> {
        let last = request.history.iter().rev().find(|t| t.role == Role::User && !t.is_tool_results());
        let message = last.map(said).unwrap_or_default();
        let images: Vec<Image> = last.map(|t| t.images().into_iter().cloned().collect()).unwrap_or_default();
        let resume = request.resume.as_deref().filter(|id| !kotlin::is_blank(id));
        // Its files go when it ends, however it does.
        let mut made = Vec::new();
        let open = inbox.is_some();
        let unwritten = |why: std::io::Error| BackendEvent::Failed {
            message: format!("The app could not write what {} is started with: {why}", self.name()),
            auth: false,
            retryable: false,
        };
        let launch = match self.launch(request, (&message, resume), &images, (open, &mut made)) {
            Ok(launch) => launch,
            Err(why) => return Some(unwritten(why)),
        };
        let mut run = self.run(launch, again(&mut inbox), emit)?;
        // A conversation begun in another folder is not found from this one: its words go to a new one instead, before
        // anything of this turn was shown.
        if self.app == App::Claude && resume.is_some() && !run.spoke && run.lost_session() {
            made.clear();
            let carried = cli::carried(&request.history, &message, cli::CAP);
            let launch = match self.launch(request, (&carried, None), &images, (open, &mut made)) {
                Ok(launch) => launch,
                Err(why) => return Some(unwritten(why)),
            };
            run = self.run(launch, inbox, emit)?;
        }
        drop(made);
        Some(run.finished.unwrap_or_else(|| {
            let (code, errors) = run.exit.unwrap_or((-1, String::new()));
            let last = errors.lines().rev().find(|line| !kotlin::is_blank(line));
            BackendEvent::Failed {
                message: last.map_or_else(|| format!("{} stopped (exit {code}).", self.name()), str::to_string),
                auth: claude::looks_like_auth(&errors),
                retryable: false,
            }
        }))
    }

    fn name(&self) -> String {
        Path::new(&self.program).file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    fn run(&self, launch: CliLaunch, mut inbox: Option<Inbox>, emit: Emit) -> Option<Run> {
        let (mut claude, mut codex) = (ClaudeStream::default(), CodexStream::default());
        let start = Start {
            env: self.programs.environment(&self.program, &launch.env),
            args: launch.args,
            folder: Some(self.folder.clone()),
            stdin: Some(launch.stdin),
        };
        // Codex takes its prompt once, so what is queued for it goes as the next message.
        inbox = inbox.filter(|_| self.app == App::Claude);
        let mut running = program::begin(&start, inbox.is_some(), &self.stop);
        let mut spoke = false;
        loop {
            if let Some(inbox) = &mut inbox {
                let taken = inbox();
                // What is taken and cannot be written is not said to be: whoever handed it out gives it back.
                if !taken.is_empty()
                    && running.feed(&claude::user_line(&queued::line(&taken), &[]))
                    && emit(BackendEvent::Delivered(queued::turn(&taken, (self.now)()))).is_break()
                {
                    return None;
                }
            }
            let events = match running.got(inbox.is_some().then_some(LOOK)) {
                Got::Line(line) if self.app == App::Claude => claude.line(&line),
                Got::Line(line) => codex.line(&line),
                Got::Nothing => Vec::new(),
                Got::Exit { code, errors } => {
                    let finished = if self.app == App::Claude { claude.finished().cloned() } else { codex.finished() };
                    return Some(Run { finished, exit: Some((code, errors)), spoke });
                }
                Got::Stopped => return None,
            };
            for event in events {
                spoke |= matches!(
                    event,
                    BackendEvent::TextDelta(_) | BackendEvent::ToolSeen { .. } | BackendEvent::ReasoningDelta(_)
                );
                if emit(event).is_break() {
                    return None;
                }
            }
            if claude.finished().is_some() {
                // Its result is said: nothing more is read of the queue, and it may end.
                inbox = None;
                running.close();
            }
        }
    }

    /// A token it says back, or one in a file's name, is not shown.
    fn safe(&self, event: BackendEvent) -> BackendEvent {
        match event {
            BackendEvent::Failed { message, auth, retryable } => BackendEvent::Failed {
                message: secrets::held_back(&message, [self.tools.token.as_str()]),
                auth,
                retryable,
            },
            other => other,
        }
    }
}

fn again<'a>(inbox: &'a mut Option<Inbox<'_>>) -> Option<Inbox<'a>> {
    match inbox {
        Some(inbox) => Some(&mut **inbox),
        None => None,
    }
}

/// A message as a command-line app is told it: the page set apart, then the person's words.
fn said(turn: &ChatTurn) -> String {
    let words = turn.parts.iter().filter_map(|part| match part {
        Part::Context(c) => Some(open_ai_chat::context_block(&c.text)),
        Part::Text(t) => Some(t.text.clone()),
        _ => None,
    });
    words.collect::<Vec<_>>().join("\n\n")
}

impl ModelBackend for CliBackend {
    fn runs_own_loop(&self) -> bool {
        true
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.app == App::Claude
    }

    fn turn(&mut self, request: &TurnRequest, inbox: Option<Inbox>, emit: Emit) -> ControlFlow<()> {
        match self.answer(request, inbox, emit) {
            Some(end) => emit(self.safe(end)),
            None => ControlFlow::Break(()),
        }
    }
}
