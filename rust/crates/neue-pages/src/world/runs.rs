//! The World's runs (`Worlds.run`, `Worlds.tool`): a file or a line of code, in JavaScript or on the desk in Python, or one
//! of the app's own studies, each on a thread of its own. What it prints is in the terminal as it comes, and the boards it
//! asked for are pinned as it ends. One at a time.

use std::sync::{Arc, Mutex, PoisonError};

use neue_core::ai::tool_tiers::runs_in;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_status;
use neue_core::world::instruments;
use neue_core::world::world::{AI, Board, EventKind, RunRecord, WorldEvent, YOU};
use neue_core::world::world_api::{Limits as Door, Shown, Unanswered, WorldApi};
use neue_core::world::world_codec::{LANG_JS, LANG_PY, lang, safe};
use neue_core::world::world_limits::{self, Collector, RUN_OUTPUT};
use neue_core::world::world_prelude;
use neue_script::{Ears, Host, Limits, Script, python};

use super::files::WorldFiles;
use super::{LineKind, NO_WORLD, Worlds, event};
use crate::shell::App;
use crate::work::{Asked, Came, LetGo, Work};

/// `Worlds.BOOT`: puts the helper's folder on Python's path, which `-I` leaves the script's own off, and runs the script.
const BOOT: &str = r#"import os, runpy, sys
here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
script = sys.argv[1]
sys.path.insert(1, os.getcwd())
sys.argv = [script]
runpy.run_path(script, run_name="__main__")
"#;

/// `RunOutcome`: what a run came to.
#[derive(Debug, Clone, PartialEq)]
pub struct RunOutcome {
    /// How it went.
    pub record: RunRecord,
    /// The boards it pinned.
    pub boards: Vec<Board>,
    /// Its last value.
    pub value: Option<String>,
}

pub(super) fn first(text: &str, most: usize) -> String {
    let mut left = most;
    let fits = text.chars().take_while(|c| {
        let fits = c.len_utf16() <= left;
        left = left.saturating_sub(c.len_utf16());
        fits
    });
    fits.collect()
}

impl RunOutcome {
    /// `words(limit)`: in words for Ai: what it printed, how it ended, what it pinned.
    pub fn words(&self, limit: usize) -> String {
        let r = &self.record;
        let what = r.path.clone().unwrap_or_else(|| format!("a {} snippet", r.lang));
        let mut out = format!("{} {what} in {} ms.", if r.ok { "Ran" } else { "Failed" }, r.ms);
        if !kotlin::is_blank(&r.out) {
            let long = kotlin::length(&r.out);
            let shown = if long <= limit {
                r.out.clone()
            } else {
                let units: Vec<u16> = r.out.encode_utf16().skip(long - limit / 4).collect();
                format!("{}\n\u{2026}\n{}", first(&r.out, limit * 3 / 4), String::from_utf16_lossy(&units))
            };
            out.push_str(&format!("\nOutput:\n{shown}"));
        }
        if let Some(value) = &self.value {
            out.push_str(&format!("\nValue: {}", first(value, 1_000)));
        }
        if !kotlin::is_blank(&r.err) {
            out.push_str(&format!("\nError: {}", first(&r.err, 2_000)));
        }
        if r.cut {
            out.push_str("\n(The output ran past what is kept.)");
        }
        if !self.boards.is_empty() {
            let each = self.boards.iter().map(|b| format!("{} ({}: {})", b.id, b.kind, b.title));
            out.push_str(&format!("\nPinned: {}", each.collect::<Vec<_>>().join(", ")));
        }
        out
    }
}

/// What a run's thread has to say.
enum Said {
    Line(LineKind, String),
    Over(Box<Over>),
    /// It never began.
    Never(String),
}

/// A run's end.
struct Over {
    record: RunRecord,
    value: Option<String>,
    shown: Vec<Shown>,
    /// The whole of what it printed, when that is more than is kept.
    whole: Option<String>,
}

/// The run under way.
pub struct Running {
    /// What is running, in words.
    pub label: String,
    /// Since when.
    pub since: i64,
    path: Option<String>,
    by: String,
    /// One of the app's own studies.
    tool: bool,
    /// It is Python, which reads and writes whatever the person may.
    python: bool,
    work: Work<Said>,
}

/// What a thread is given to run.
struct Task {
    language: &'static str,
    label: String,
    source: String,
    seconds: u32,
    host: Host,
    python: Option<Snake>,
}

/// What Python is given besides.
struct Snake {
    /// Where the person says it is; blank for the one on the PATH.
    at: String,
    files: WorldFiles,
    world: String,
    /// The script's own file; none for a snippet.
    path: Option<String>,
}

impl Worlds {
    /// What is running, in words.
    pub fn running(&self) -> Option<&str> {
        self.running.as_ref().map(|r| r.label.as_str())
    }

    /// What is running and since when.
    pub fn runs(&self) -> Option<(&str, i64)> {
        self.running.as_ref().map(|r| (r.label.as_str(), r.since))
    }

    /// `stop()`: the run asked to end, which it does within a second.
    pub fn stop(&mut self) {
        let Some(r) = &self.running else { return };
        r.work.stop();
        if r.tool {
            // A study is one long sum that never looks up: it is let go of here, and what it comes to is nobody's.
            self.broke("Stopped.".to_string());
        }
    }

    /// Python is allowed on this computer no longer: a run of it ends (`inPython`).
    pub(super) fn python_off(&mut self) {
        if self.running.as_ref().is_some_and(|r| r.python) {
            self.stop();
        }
    }

    /// The run under way, for whoever waits for it: it stops as this is let go of.
    pub(crate) fn stopper(&self) -> Option<LetGo> {
        self.running.as_ref().map(|r| r.work.let_go())
    }

    /// Whether the run `of` was given for is still under way.
    pub(crate) fn runs_still(&self, of: &LetGo) -> bool {
        self.running.as_ref().is_some_and(|r| r.work.gave(of))
    }

    /// `runBlocked`: why the person's Run cannot run now.
    pub fn run_blocked(&self) -> Option<&'static str> {
        if self.open.is_none() {
            Some("No world is open")
        } else if self.running.is_some() {
            Some("Something is running")
        } else if self.is_typing() {
            Some("Ai is still typing")
        } else {
            match self.editor_path.as_deref().map(lang) {
                None => Some("Open a file first"),
                Some(None) => Some("Only .js and .py files run"),
                Some(Some(_)) => None,
            }
        }
    }

    /// `runEditor()`: the person's edit saved, and the file run.
    pub fn run_editor(&mut self, app: &mut App) {
        if self.run_blocked().is_some() {
            return;
        }
        let Some(path) = self.editor_path.clone() else { return };
        if self.edited {
            let text = self.editor_text.clone();
            if let Err(why) = self.write(app, &path, &text, YOU) {
                self.line(LineKind::Err, why);
                return;
            }
        }
        if let Err(why) = self.run(app, Some(&path), None, None, world_limits::RUN_SECONDS, YOU) {
            self.line(LineKind::Err, why);
        }
    }

    /// `run(path, code, lang, seconds, by)`: a file, or a line of code in a language, begun. What it comes to is in
    /// [`Worlds::outcome`] when it ends.
    ///
    /// # Errors
    ///
    /// Why it was not begun.
    pub fn run(
        &mut self,
        app: &mut App,
        path: Option<&str>,
        code: Option<&str>,
        language: Option<&str>,
        seconds: i32,
        by: &str,
    ) -> Result<(), String> {
        let id = self.open.as_ref().ok_or(NO_WORLD)?.id.clone();
        if self.running.is_some() {
            return Err("Something is running already: wait for it, or stop it.".to_string());
        }
        let outside = |p: &str| format!("\u{201c}{p}\u{201d} is not a path inside the world");
        let path = path.map(|p| safe(p).ok_or_else(|| outside(p))).transpose()?;
        let source = match (&path, code.filter(|c| !kotlin::is_blank(c))) {
            (Some(p), _) => {
                let read = if by == AI { self.read(p) } else { self.peek(p) };
                read.ok_or_else(|| format!("There is no {p}. world_state lists the files."))?
            }
            (None, Some(code)) => code.to_string(),
            (None, None) => return Err("Give a path to run, or code.".to_string()),
        };
        let asked = language;
        let language = match &path {
            Some(p) => runs_in(p).ok_or_else(|| format!("{p} is not code: .js or .py"))?,
            None if asked == Some(LANG_PY) => LANG_PY,
            None => LANG_JS,
        };
        // A snippet is called after the language it was said to be in, whatever it is run as.
        let label = path.clone().unwrap_or_else(|| format!("snippet.{}", asked.unwrap_or(LANG_JS)));
        if by == AI {
            self.arrive(app, BuiltInApp::Terminal, &AiDoes::Run(label.clone()));
        }
        let command = format!("{} {label}", if language == LANG_PY { "python" } else { "js" });
        let python = match (language == LANG_PY).then(|| self.snake(app, id, path.clone())) {
            None => None,
            Some(Ok(python)) => Some(python),
            Some(Err(why)) => {
                self.line(LineKind::Command, command);
                self.never_began(&label, &why, by);
                return Err(why);
            }
        };
        let host = self.host_now(app);
        let seconds = u32::try_from(seconds.clamp(1, world_limits::RUN_SECONDS_MAX)).unwrap_or(1);
        let snake = python.is_some();
        let task = Task { language, label: label.clone(), source, seconds, host, python };
        self.begin(app, command, label, path, by, false, move |asked, say| task.run(asked, say))?;
        if let Some(running) = &mut self.running {
            running.python = snake;
        }
        Ok(())
    }

    /// What Python needs, or why it does not run here.
    fn snake(&self, app: &App, world: String, path: Option<String>) -> Result<Snake, String> {
        let prefs = &app.settings().world;
        if !python::POSSIBLE {
            return Err("Python does not run on this device; write JavaScript (.js).".to_string());
        }
        if !prefs.python {
            return Err("Python is off on this computer: the person allows it in Settings \u{203a} Assistant \u{203a} Runs & usage \u{203a} Python in Ai World. Write JavaScript (.js) meanwhile.".to_string());
        }
        if self.disk.root().is_none() {
            return Err("There is no folder to run it in.".to_string());
        }
        Ok(Snake { at: prefs.python_path.clone(), files: self.disk.clone(), world, path })
    }

    fn never_began(&mut self, label: &str, why: &str, by: &str) {
        if by == AI {
            self.desk.ai_run_failed(label, why);
        }
    }

    /// `tool(name, args, by)`: one of the app's own studies, begun.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn tool(&mut self, app: &mut App, name: &str, args: &Object, by: &str) -> Result<(), String> {
        if self.open.is_none() {
            return Err(NO_WORLD.to_string());
        }
        if self.running.is_some() {
            return Err("Something is running already: wait for it, or stop it.".to_string());
        }
        if by == AI {
            let detail = avatar_status::instrument(name, Some(args));
            self.arrive(app, BuiltInApp::Terminal, &AiDoes::Tool(name.to_string(), Some(detail)));
        }
        let written = json::to_text(&Element::Object(args.clone()));
        let command = format!("instrument {name} {}", first(&written, 200));
        let host = self.host_now(app);
        let (study, args) = (name.to_string(), args.clone());
        let label = format!("instrument {name}");
        self.begin(app, command, label, Some(name.to_string()), by, true, move |_, say| {
            let answered = match instruments::run(&study, &args, host.as_ref()) {
                Ok(answered) => answered,
                Err(why) => return say(Said::Never(why)),
            };
            for l in &answered.lines {
                say(Said::Line(LineKind::Out, l.clone()));
            }
            let out = answered.lines.join("\n");
            let record = RunRecord { lang: "instrument".to_string(), out, ..blank(LANG_JS) };
            let value = Some(first(&json::to_text(&answered.answer), 4_000));
            say(Said::Over(Box::new(Over { record, value, shown: answered.boards, whole: None })));
        })
    }

    #[allow(clippy::too_many_arguments)] // A run's own facts, each once.
    fn begin(
        &mut self,
        app: &App,
        command: String,
        label: String,
        path: Option<String>,
        by: &str,
        tool: bool,
        does: impl FnOnce(&Asked, &dyn Fn(Said)) + Send + 'static,
    ) -> Result<(), String> {
        self.outcome = None;
        let work =
            Work::begin("a world's run", app.waker.clone(), move |asked, tell| does(asked, &|said| tell.say(said)))
                .map_err(|why| format!("The run could not begin: {why}"))?;
        self.line(LineKind::Command, command);
        self.running = Some(Running { label, since: self.now(), path, by: by.to_string(), tool, python: false, work });
        Ok(())
    }

    /// What the run has said since this was last asked, taken in. Whether it said anything.
    pub fn hear(&mut self, app: &mut App) -> bool {
        let mut heard = self.hear_apps(app) | self.hear_library(app);
        while let Some(came) = self.running.as_ref().and_then(|r| r.work.next()) {
            heard = true;
            match came {
                Came::Found(Said::Line(kind, text)) => self.line(kind, text),
                Came::Found(Said::Over(over)) => self.over(app, *over),
                Came::Found(Said::Never(why)) => self.broke(why),
                Came::Died(why) => self.broke(format!("The run ended by itself: {why}")),
                Came::Over => self.broke("The run ended without a word.".to_string()),
            }
        }
        heard
    }

    fn broke(&mut self, why: String) {
        let Some(r) = self.running.take() else { return };
        self.line(LineKind::Err, why.clone());
        let label = if r.tool { r.path.as_deref().unwrap_or(&r.label) } else { &r.label };
        self.never_began(label, &why, &r.by);
        self.outcome = Some(Err(why));
    }

    fn over(&mut self, app: &mut App, over: Over) {
        let Some(r) = self.running.take() else { return };
        let Over { mut record, value, shown, whole } = over;
        let source = r.path.as_deref().filter(|_| !r.tool);
        let boards = self.pin(app, &shown, source, &r.by, true);
        let at = self.now();
        record.path.clone_from(&r.path);
        record.boards = boards.iter().map(|b| b.id.clone()).collect();
        record.ms = at - r.since;
        let logged = whole.and_then(|whole| self.keep_whole(app, &whole, at));
        if let Some(pointer) = &logged {
            record.out.push_str(&format!("\n{pointer}"));
        }
        let pinned = if boards.is_empty() && !r.tool { String::new() } else { format!(", {} board(s)", boards.len()) };
        if record.ok {
            self.line(LineKind::Note, format!("\u{2014} done in {} ms{pinned}", record.ms));
        } else {
            self.line(LineKind::Err, record.err.clone());
        }
        if let Some(pointer) = logged {
            self.line(LineKind::Note, pointer);
        }
        let name = if r.tool { r.path.clone().unwrap_or_default() } else { r.label.clone() };
        let text = match (r.tool, record.ok) {
            (true, _) => format!("Instrument {name}"),
            (false, true) => format!("Ran {name}"),
            (false, false) => format!("Failed {name}"),
        };
        let kept =
            RunRecord { out: if r.tool { record.out.clone() } else { first(&record.out, 4_000) }, ..record.clone() };
        let told = WorldEvent {
            path: r.path.clone().filter(|_| !r.tool),
            run: Some(kept),
            ..event(at, EventKind::Run, &r.by, text)
        };
        self.log(app, told);
        let went = if record.ok { Ok(()) } else { Err(record.err.as_str()) };
        self.desk.ran(&name, went, record.ms, boards.len(), at, &r.by);
        self.outcome = Some(Ok(RunOutcome { record, boards, value }));
    }

    /// `keepWholeOutput`: all it printed in a file of its own, and the line that says where.
    fn keep_whole(&mut self, app: &App, whole: &str, at: i64) -> Option<String> {
        let id = self.open.as_ref()?.id.clone();
        let kept = self.disk.write_file(&id, &world_limits::log_path(at), whole);
        self.refresh(app);
        kept.is_ok().then(|| world_limits::pointer(at))
    }
}

fn blank(language: &str) -> RunRecord {
    RunRecord {
        lang: language.to_string(),
        path: None,
        ok: true,
        ms: 0,
        out: String::new(),
        err: String::new(),
        boards: Vec::new(),
        cut: false,
    }
}

type Say<'s> = &'s dyn Fn(Said);

fn held<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Task {
    fn run(self, asked: &Asked, say: Say<'_>) {
        if self.language == LANG_PY { self.python(asked, say) } else { self.javascript(asked, say) }
    }

    fn javascript(&self, asked: &Asked, say: Say<'_>) {
        let whole = Arc::new(Mutex::new(Collector::default()));
        // The script's own thread says its lines here, and this one hands them on: one it gave up on is heard no more.
        let (tell, told) = std::sync::mpsc::channel::<Heard>();
        let (collects, stops) = (Arc::clone(&whole), asked.clone());
        let lines = tell.clone();
        let ears = Ears {
            line: Arc::new(move |l| {
                let _ = lines.send(Heard::Line(l.to_string()));
            }),
            every_line: Arc::new(move |l| held(&collects).line(l)),
            stop: Arc::new(move || stops.stopped()),
        };
        let limits = Limits { millis: u64::from(self.seconds) * 1000, ..Limits::default() };
        let (code, name, host) = (self.source.clone(), self.label.clone(), Arc::clone(&self.host));
        let ran = std::thread::Builder::new().name("a world's script".to_string()).spawn(move || {
            let ran = neue_script::run(limits, Script { code: &code, name: &name, data: false }, &host, &ears);
            let _ = tell.send(Heard::Ran(Box::new(ran)));
        });
        if let Err(why) = ran {
            return say(Said::Never(format!("The run could not begin: {why}")));
        }
        for heard in told {
            match heard {
                Heard::Line(l) => say(Said::Line(LineKind::Out, l)),
                Heard::Wrong(_) | Heard::Show(_) | Heard::Ended(_) => {}
                Heard::Ran(r) => {
                    if let Some(value) = &r.value {
                        say(Said::Line(LineKind::Out, format!("\u{2192} {value}")));
                    }
                    let record = RunRecord { ok: r.ok, out: r.out, err: r.err, cut: r.cut, ..blank(LANG_JS) };
                    return say(Said::Over(Box::new(Over {
                        record,
                        value: r.value,
                        shown: r.shown,
                        whole: kept(&whole),
                    })));
                }
            }
        }
        say(Said::Never("The script failed.".to_string()));
    }

    fn python(&self, asked: &Asked, say: Say<'_>) {
        let Some(snake) = &self.python else { return };
        let Some(python) = python::find(&snake.at) else {
            let place =
                if kotlin::is_blank(&snake.at) { "on the PATH".to_string() } else { format!("at {}", snake.at) };
            return say(Said::Never(format!("No Python 3 was found {place}.")));
        };
        let (dir, args) = match self.lay_out(snake) {
            Ok(laid) => laid,
            Err(why) => return say(Said::Never(why)),
        };
        let heard = Arc::new(Mutex::new(PyHeard::default()));
        let (tell, told) = std::sync::mpsc::channel::<Heard>();
        let (keeps, stops, seconds) = (Arc::clone(&heard), asked.clone(), self.seconds);
        let lines = tell.clone();
        let line = move |l: &str, error: bool| {
            if let Some(kept) = held(&keeps).line(l, error) {
                let _ = lines.send(kept);
            }
        };
        let ran = std::thread::Builder::new().name("a world's Python".to_string()).spawn(move || {
            let job = python::Job { dir: &dir, args: &args, seconds };
            let _ = tell.send(Heard::Ended(python::run(&python, job, line, || stops.stopped())));
        });
        if let Err(why) = ran {
            return say(Said::Never(format!("The run could not begin: {why}")));
        }
        let mut api = WorldApi::new(self.host.as_ref(), Door::default(), |_| (), || 1);
        for came in told {
            match came {
                Heard::Line(l) => say(Said::Line(LineKind::Out, l)),
                Heard::Wrong(l) => say(Said::Line(LineKind::Err, l)),
                Heard::Show(board) => {
                    if let Err(why) = show(&mut api, &board) {
                        say(Said::Line(LineKind::Err, format!("show: {why}")));
                    }
                }
                Heard::Ended(ended) => {
                    let mut heard = held(&heard);
                    let ok = ended.code == Some(0);
                    let err = match ended.code {
                        None => ended.why,
                        Some(0) => String::new(),
                        Some(code) => {
                            let all = kotlin::lines(kotlin::trim(&heard.err));
                            let last = all[all.len().saturating_sub(12)..].join("\n");
                            if last.is_empty() { format!("Python ended with code {code}.") } else { last }
                        }
                    };
                    let record =
                        RunRecord { ok, out: std::mem::take(&mut heard.out), err, cut: heard.cut, ..blank(LANG_PY) };
                    let whole = heard.whole.needed().then(|| heard.whole.text().to_string());
                    let shown = std::mem::take(&mut api.shown);
                    return say(Said::Over(Box::new(Over { record, value: None, shown, whole })));
                }
                Heard::Ran(_) => {}
            }
        }
        say(Said::Never("Python was lost.".to_string()));
    }

    /// What a Python run reads, written beside the world's files, and the folder and the words it is begun with.
    fn lay_out(&self, snake: &Snake) -> Result<(std::path::PathBuf, Vec<String>), String> {
        let beside = |name: &str| format!("{}/.py/{name}", WorldFiles::folder(&snake.world));
        let api = WorldApi::new(self.host.as_ref(), Door::default(), |_| (), || 1);
        snake.files.write(&beside(world_prelude::PY_MODULE), world_prelude::PYTHON)?;
        snake.files.write(&beside(world_prelude::PY_DATA), &api.python_data(40))?;
        snake.files.write(&beside("boot.py"), BOOT)?;
        let root = snake.files.root().ok_or("There is no folder to run it in.")?;
        root.create_dir(&format!("{}/out", WorldFiles::files_folder(&snake.world))).map_err(|e| e.to_string())?;
        let script = if let Some(path) = &snake.path {
            WorldFiles::file(&snake.world, path)
        } else {
            snake.files.write(&beside("snippet.py"), &self.source)?;
            beside("snippet.py")
        };
        let full = |at: &str| root.file_path(at).map_err(|e| e.to_string());
        let word = |at: &str| {
            full(at)?.to_str().map(str::to_string).ok_or_else(|| "its folder's name is not text".to_string())
        };
        Ok((full(&WorldFiles::files_folder(&snake.world))?, vec![word(&beside("boot.py"))?, word(&script)?]))
    }
}

fn kept(whole: &Mutex<Collector>) -> Option<String> {
    let whole = held(whole);
    whole.needed().then(|| whole.text().to_string())
}

/// What a script's thread hands the run's.
enum Heard {
    Line(String),
    Wrong(String),
    Show(String),
    Ran(Box<neue_script::Ran>),
    Ended(python::Ended),
}

/// What Python said, as much of it as is kept.
#[derive(Default)]
struct PyHeard {
    out: String,
    err: String,
    lengths: [usize; 2],
    cut: bool,
    whole: Collector,
}

impl PyHeard {
    fn line(&mut self, l: &str, error: bool) -> Option<Heard> {
        if let Some(board) = l.strip_prefix(world_prelude::SHOW_MARK).filter(|_| !error) {
            return Some(Heard::Show(board.to_string()));
        }
        if !error {
            self.whole.line(l);
        }
        let length = &mut self.lengths[usize::from(error)];
        let long = kotlin::length(l);
        if *length + long > RUN_OUTPUT {
            self.cut = true;
        } else {
            *length += long + 1;
            let sink = if error { &mut self.err } else { &mut self.out };
            sink.push_str(l);
            sink.push('\n');
        }
        (!self.cut).then(|| if error { Heard::Wrong(l.to_string()) } else { Heard::Line(l.to_string()) })
    }
}

/// A Python run's `show(…)`, checked as a script's is.
fn show(api: &mut WorldApi<'_>, board: &str) -> Result<(), String> {
    let Ok(Element::Object(o)) = json::parse(board) else { return Err("the board is not JSON".to_string()) };
    let text = |key: &str| match o.get(key) {
        Some(Element::Null) | None => String::new(),
        Some(e @ (Element::Array(_) | Element::Object(_))) => json::to_text(e),
        Some(e) => e.content().unwrap_or_default().to_string(),
    };
    let mut asked = Object::default();
    asked.put("kind", Element::string(text("kind")));
    asked.put("body", Element::string(text("body")));
    for key in ["title", "id", "note"] {
        if let Some(e) = o.get(key) {
            asked.put(key, e.clone());
        }
    }
    api.call("show", &asked).map(|_| ()).map_err(|why| match why {
        Unanswered::Said(words) => words,
        Unanswered::Thrown(_) => "the board could not be read".to_string(),
    })
}
