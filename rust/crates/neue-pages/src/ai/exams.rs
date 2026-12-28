//! A set of Test scores' questions being asked (`AiEval.kt`): begun by the person, told how far it is while it goes on whatever
//! is on show, and kept with its connection's others when it ends. What asks a model is whoever joins the window to one.

use std::sync::Arc;

use neue_core::ai::eval::{self, EvalRun, EvalSet};
use neue_core::ai::held;
use neue_core::ai::memory::persona;
use neue_core::ai::providers::providers;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_profile::DataRoot;

use super::memory::{on_disk, to_disk};
use crate::shell::{App, Held, UNREACHED, Waker};
use crate::tools::{Calls, Host};

/// What a run is begun with.
pub struct Sitting {
    /// The set.
    pub set: EvalSet,
    /// How many times each of its questions is asked.
    pub tries: i32,
    /// The connection it is asked of, to its end.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// Every tool there is here.
    pub tools: Vec<ToolSpec>,
    /// The way to them, which are answered on the window's thread.
    pub calls: Calls,
    /// The cards.
    pub cards: Arc<CardIndex>,
    /// Called, from any thread, when [`Examines::next`] has something.
    pub waker: Waker,
}

/// What a run tells, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// So many of its questions are graded.
    Graded(usize),
    /// It is over, and what was graded; none when nothing was.
    Over(Option<Box<EvalRun>>),
}

/// What a crew is tried against one loop with.
pub struct Trying {
    /// The connection both are asked of.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// Ai's name and soul.
    pub who: (String, String),
    /// Every tool there is here.
    pub tools: Vec<ToolSpec>,
    /// The way to them, which are answered on the window's thread.
    pub calls: Calls,
    /// Called, from any thread, when it is over.
    pub waker: Waker,
}

/// A trial under way: let go of, it stops.
pub trait Trial {
    /// What it came to, line by line, or why it did not run; none while it goes on.
    fn over(&mut self) -> Option<Result<Vec<String>, String>>;
}

/// Whoever asks a model the questions: one run at a time.
pub trait Examines {
    /// Whether the connection's model runs its own loop (a plan's command-line app).
    fn own_loop(&self, connection: &AiConnection) -> bool;

    /// Begins one.
    ///
    /// # Errors
    ///
    /// Why nothing began, in words.
    fn begin(&mut self, sitting: Sitting) -> Result<(), String>;

    /// What it has told since, the oldest first. It never waits.
    fn next(&mut self) -> Option<Told>;

    /// It is to stop: what it graded comes with [`Told::Over`].
    fn stop(&mut self);

    /// `crewTrial(sets, connection)`: a crew and one loop asked the same questions.
    ///
    /// # Errors
    ///
    /// Why nothing began, in words.
    fn tries(&mut self, trying: Trying) -> Result<Box<dyn Trial>, String>;
}

/// The set being asked, how many of its questions are graded, and how many there are (`evalProgress`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// The set.
    pub set: String,
    /// How many are graded.
    pub done: usize,
    /// How many there are.
    pub of: usize,
}

/// The runs, over the app's life.
#[derive(Default)]
pub struct Exams {
    examines: Option<Box<dyn Examines>>,
    progress: Option<Progress>,
    /// The connection it is asked of, by its id.
    on: Option<String>,
    /// Why the last one did not begin, or was not kept (`evalNote`).
    note: Option<String>,
    /// How many ended since the app opened (`evalVersion`): what is on show is read again at each.
    ended: usize,
}

impl Held for Exams {
    fn make(_: &App) -> Self {
        Exams::default()
    }
}

impl Exams {
    /// `by` asks the questions from now on.
    pub fn asked_by(&mut self, by: Box<dyn Examines>) {
        self.examines = Some(by);
    }

    /// Whether there is somebody to ask them.
    #[must_use]
    pub fn asks(&self) -> bool {
        self.examines.is_some()
    }

    /// Whether a set is being asked.
    #[must_use]
    pub fn running(&self) -> bool {
        self.progress.is_some()
    }

    /// How far it is.
    #[must_use]
    pub fn progress(&self) -> Option<&Progress> {
        self.progress.as_ref()
    }

    /// What is said of the last one.
    #[must_use]
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(super) fn ended(&self) -> usize {
        self.ended
    }

    /// `stopEval()`.
    pub fn stop(&mut self) {
        if self.running()
            && let Some(by) = &mut self.examines
        {
            by.stop();
        }
    }
}

/// `startEval(set, connection, tries)`: begun, unless one goes on; why not is said in the dialog.
pub fn start(app: &mut App, set: &EvalSet, connection: &AiConnection, tries: i32) {
    app.with(|exams: &mut Exams, app| {
        if exams.running() {
            return;
        }
        exams.note = begins(exams, app, set, connection, tries).err();
        if exams.note.is_none() {
            exams.progress = Some(Progress { set: set.id.clone(), done: 0, of: set.items.len() });
            exams.on = Some(connection.id.clone());
        }
    });
}

/// `runsAsCli(connection)`: whether the connection's model runs its own loop.
pub(super) fn own_loop(app: &App, connection: &AiConnection) -> bool {
    app.held::<Exams>().and_then(|exams| exams.examines.as_ref()).is_some_and(|by| by.own_loop(connection))
}

/// A crew tried against one loop on `connection`; why not is said where it was asked for.
pub(super) fn tries(app: &mut App, connection: &AiConnection) -> Result<Box<dyn Trial>, String> {
    let ai = &app.settings().ai;
    let name = if ai.persona == "chessy" { "Chessy".to_string() } else { ai.name.clone() };
    let kept = app.folder.as_ref().and_then(|root| on_disk(root, persona::FILE).ok().flatten());
    let soul = kept.unwrap_or_else(|| persona::default(&name));
    app.with(|exams: &mut Exams, app| {
        let by = exams.examines.as_mut().ok_or(UNREACHED)?;
        let (tools, calls) =
            app.with(|host: &mut Host, app| (host.tools(app).into_iter().cloned().collect(), host.calls()));
        by.tries(Trying {
            connection: connection.clone(),
            prefs: app.settings().ai.clone(),
            who: (name, soul),
            tools,
            calls,
            waker: app.waker.clone(),
        })
    })
}

fn begins(
    exams: &mut Exams,
    app: &mut App,
    set: &EvalSet,
    connection: &AiConnection,
    tries: i32,
) -> Result<(), String> {
    let by = exams.examines.as_mut().ok_or(UNREACHED)?;
    if let Some(why) = eval::refusal(set, connection, by.own_loop(connection)) {
        return Err(why);
    }
    let (tools, calls) =
        app.with(|host: &mut Host, app| (host.tools(app).into_iter().cloned().collect(), host.calls()));
    let begun = by.begin(Sitting {
        set: set.clone(),
        tries,
        connection: connection.clone(),
        prefs: app.settings().ai.clone(),
        tools,
        calls,
        cards: Arc::clone(&app.builder.cards),
        waker: app.waker.clone(),
    });
    // Kotlin says that it could not connect and not why, which is a key to be put right as often as not.
    begun.map_err(|why| format!("Could not connect to {}. {why}", called(connection)))
}

fn called(connection: &AiConnection) -> &str {
    if !kotlin::is_blank(&connection.label) {
        return &connection.label;
    }
    providers::by_id(Some(&connection.provider)).map_or(&connection.provider, |provider| provider.label)
}

/// Why the set was let go of before its end, where the person's settings ended it and not its Stop.
fn let_go(app: &App, exams: &Exams, run: Option<&EvalRun>) -> Option<String> {
    let (ai, on) = (&app.settings().ai, exams.on.as_deref()?);
    let whole = run.is_some_and(|run| !run.stopped_early);
    let why = match () {
        () if whole => return None,
        () if !ai.enabled => held::AI_OFF,
        () if !ai.connections.iter().any(|c| c.id == on) => held::REMOVED,
        () => return None,
    };
    let (done, of) = (run.map_or(0, |run| run.items.len()), exams.progress.as_ref().map_or(0, |p| p.of));
    Some(format!("Stopped after {done} of {of}: {why}"))
}

/// What the run has told since the last tick; one that is over is kept. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    if !app.held::<Exams>().is_some_and(Exams::running) {
        return false;
    }
    app.with(|exams: &mut Exams, app| {
        let mut any = false;
        while let Some(told) = exams.examines.as_mut().and_then(|by| by.next()) {
            any = true;
            match told {
                Told::Graded(done) => {
                    if let Some(progress) = &mut exams.progress {
                        progress.done = done;
                    }
                }
                Told::Over(run) => {
                    let why = let_go(app, exams, run.as_deref());
                    let kept = run.zip(app.folder.as_ref()).map_or(Ok(()), |(run, root)| keep(root, *run));
                    exams.note = kept.err().or(why);
                    exams.progress = None;
                    exams.ended += 1;
                    break;
                }
            }
        }
        any
    })
}

/// `run` kept with its connection's others. A file that is there and does not read is never written over.
fn keep(root: &DataRoot, run: EvalRun) -> Result<(), String> {
    let path = eval::path(&run.connection);
    let file = format!("ai/{path}");
    let unread = || format!("{file} could not be read just now, so nothing is written over it. Try again.");
    let mut runs = super::stored::to_change(root, &file, |text| eval::read(Some(text))).ok_or_else(unread)?;
    runs.push(run);
    let unkept = |why: String| format!("The scores could not be kept: {why}");
    let text = eval::write(&runs).map_err(|why| unkept(why.to_string()))?;
    to_disk(root, &path, &text).map_err(unkept)
}

/// A connection's runs, the oldest first (`evalRuns`).
pub(super) fn kept(app: &App, connection: Option<&str>) -> Vec<EvalRun> {
    let text = connection.zip(app.folder.as_ref());
    let text = text.and_then(|(id, root)| on_disk(root, &eval::path(id)).ok().flatten());
    eval::read(text.as_deref())
}
