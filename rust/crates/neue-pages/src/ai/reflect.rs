//! What a conversation taught, kept once it is over (`AiState.reflect`): a short pass, out of sight, by which the model writes
//! what will still matter to memory. A note says how many things were remembered, with Undo, which takes back those and
//! nothing anyone else wrote. Only a conversation long enough to teach something, and only on a connection of the app's
//! own: a plan's command-line app would run a whole session for it. Never one that read from outside the app.

use std::sync::Arc;

use neue_core::ai::agent_loop::{Thrown, ToolRunner};
use neue_core::ai::chat::{AiSession, ToolResult, ToolUse};
use neue_core::ai::helping::{Asker, Ending};
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::memory::memory_review::{self, MemoryChange};
use neue_core::ai::memory::{persona, reflection};
use neue_profile::DataRoot;

use super::memory::on_disk;
use super::state::AiState;
use super::{directory, review};
use crate::shell::{App, Note};
use crate::tools::helpers::Ends;
use crate::tools::{self, Caller, Host, ReadBack, Runner, Stood};
use crate::work::{Came, Work};

/// How long the note stands, in milliseconds.
const LASTS: i64 = 10_000;

/// The conversations left since they were last looked at, and those being read back.
#[derive(Default)]
pub(super) struct Reflections {
    left: Vec<ReadBack>,
    under_way: Vec<(Work<Vec<MemoryChange>>, Ends)>,
}

impl Reflections {
    /// `session` was on screen and is left, `about` a deck or web at its last message.
    pub(super) fn left(&mut self, session: &AiSession, about: Option<Stood>) {
        if reflection::due(session) {
            self.left.push(ReadBack { about, session: Arc::new(session.clone()) });
        }
    }

    /// None is read back any more, and nothing of one is kept (`cancelBackground`).
    pub(super) fn end(&mut self) {
        *self = Self::default();
    }
}

/// Every memory file as it stands now, by its path in Ai's folder; and those that cannot be read, of which nothing is known.
fn stands(root: &DataRoot) -> (Vec<(String, Option<String>)>, Vec<String>) {
    let mut paths: Vec<String> =
        [persona::FILE, MemoryKind::User.file(), MemoryKind::Agent.file()].map(String::from).to_vec();
    for folder in ["decks", "guides", "webs"] {
        let names = root.list(&format!("ai/{folder}")).unwrap_or_default().into_iter();
        paths.extend(names.filter(|n| n.strip_suffix(".md").is_some()).map(|n| format!("{folder}/{n}")));
    }
    let (mut stood, mut unread) = (Vec::new(), Vec::new());
    for path in paths {
        match on_disk(root, &path) {
            Ok(text) => stood.push((path, text)),
            Err(_) => unread.push(path),
        }
    }
    (stood, unread)
}

/// The tools as the pass calls them, each call's own changes measured by themselves: what a conversation, a lesson or a sync
/// writes meanwhile is never counted as the pass's.
struct Measured<'a> {
    runner: &'a mut Runner,
    root: &'a DataRoot,
    changes: Vec<MemoryChange>,
}

impl ToolRunner for Measured<'_> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let (before, was_unread) = stands(self.root);
        let said = self.runner.run(call);
        let (after, unread) = stands(self.root);
        let known = |change: &MemoryChange| !was_unread.contains(&change.path) && !unread.contains(&change.path);
        self.changes.extend(memory_review::diff(&before, &after).into_iter().filter(known));
        said
    }
}

/// Begins on the conversations left, and says what those that are done remembered. Whether there was any.
pub(super) fn hear(ai: &mut AiState, app: &mut App) -> bool {
    if !app.settings().ai.enabled {
        ai.reflections.end();
        return false;
    }
    for back in std::mem::take(&mut ai.reflections.left) {
        begins(ai, app, back);
    }
    let mut any = false;
    let mut goes_on = Vec::new();
    for (work, ends) in std::mem::take(&mut ai.reflections.under_way) {
        match work.next() {
            Some(Came::Found(changes)) => {
                any |= !changes.is_empty();
                remembered(app, changes);
            }
            // Nobody watched it, and nobody is told that it came to nothing.
            Some(Came::Died(_) | Came::Over) => {}
            None => goes_on.push((work, ends)),
        }
    }
    ai.reflections.under_way = goes_on;
    any
}

/// `mayReadBack(finished)`: whether it is read back by itself. A conversation that read from outside the app is not (B1157): as
/// its record and its own turns say, and those of the one it carries on from. One that cannot be read is taken to have.
fn may_be_read_back(app: &mut App, root: &DataRoot, session: &AiSession) -> bool {
    let recorded = |app: &mut App, id: &str| app.with(|host: &mut Host, _| host.crews.records(id));
    if session.id.starts_with(tools::SWARM)
        || app.with(|host: &mut Host, app| host.crews.held_to_keep(app, &session.id))
        || reflection::read_outside(session, recorded(app, &session.id))
    {
        return false;
    }
    let mut seen = vec![session.id.clone()];
    let mut from = session.carried_from.clone();
    while let Some(id) = from.filter(|id| !seen.contains(id)) {
        match directory::load(root, &id) {
            Some(before) if !reflection::read_outside(&before, recorded(app, &id)) => from = before.carried_from,
            _ => return false,
        }
        seen.push(id);
    }
    true
}

fn begins(ai: &mut AiState, app: &mut App, back: ReadBack) {
    let session = AiSession::clone(&back.session);
    let prefs = app.settings().ai.clone();
    let on = prefs.connection().filter(|c| session.connection.as_deref() == Some(&c.id)).cloned();
    let (Some(connection), Some(models), Some(root)) = (on, app.models.clone(), app.folder.clone()) else { return };
    // One deleted while it was on screen is not read back, nor kept again by being so.
    if ai.own_loop(&connection) || !directory::is_kept(&root, &session.id) {
        return;
    }
    if !may_be_read_back(app, &root, &session) {
        return;
    }
    // Read once: left again, it is read back for what is new.
    let read = i32::try_from(session.turns.len()).unwrap_or(i32::MAX);
    if ai.keeps(app, &AiSession { reflected: read, ..session.clone() }).is_err() {
        return;
    }
    let name = tools::name(app);
    let words = reflection::ask(&session, &name);
    let (calls, offered) =
        app.with(|host: &mut Host, app| (host.calls(), host.tools(app).into_iter().cloned().collect()));
    let by = Asker {
        session: session.id,
        connection: Some(connection),
        prefs,
        name,
        soul: String::new(),
        tools: offered,
        deck: None,
    };
    let ending = Ending::default();
    let ends = Ends(ending.clone());
    let until = ending.clone();
    let mut runner = Runner {
        calls,
        caller: Arc::new(move || Caller { read_back: Some(back.clone()), ..Caller::default() }),
        until: Box::new(move |end| {
            until.also(end);
            Box::new(())
        }),
    };
    let system = session.system;
    let work = Work::begin("ai-reflect", app.waker.clone(), move |_, tell| {
        let mut measured = Measured { runner: &mut runner, root: &root, changes: Vec::new() };
        // Failed half-way, what it kept until then is said all the same.
        let _ = models.reflect(&by, (&system, &words), &mut measured, &ending);
        tell.say(measured.changes);
    });
    if let Ok(work) = work {
        ai.reflections.under_way.push((work, ends));
    }
}

/// What was remembered said, with the way back.
fn remembered(app: &mut App, changes: Vec<MemoryChange>) {
    if changes.is_empty() {
        return;
    }
    let n = memory_review::count(&changes);
    let words =
        format!("{} remembered {n} thing{} from that conversation", tools::name(app), if n == 1 { "" } else { "s" });
    let undo = move |app: &mut App| {
        // Its own entries, one by one: never a whole file put back, and never a waiting review touched.
        for change in &changes {
            if let Err(why) = review::take_back(app, change) {
                app.note(format!("{} was not put back: {why}", change.path));
            }
        }
    };
    app.notes.say(Note::new(words).with("Undo", undo).lasting(LASTS));
}
