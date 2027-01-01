//! A swarm's orchestrator that goes on while the panel shows another conversation (`docs/IMPROVEMENTS.md` 127). It is the panel's own
//! run, taken out of the panel whole and put back when the person opens its conversation again: the same conversation, plan, tools and
//! limits, answered by the same code.
//!
//! - **Whose it is.** A conversation whose swarm the person started, with a budget, for as long as that lasts ([`Engine::outlives`]). Any
//!   other stops when it is left, as it always has.
//! - **What it does stays its own.** Its tools read its conversation and never the one on screen ([`within`] and `Host::stands_in`), and
//!   none of them moves the screen, which is the person's.
//! - **It ends as the panel's does**: by its Stop, its budget, the switch that ends Ai, its deck or its conversation deleted.
//!
//! [`Engine::outlives`]: super::crews::Engine::outlives

use std::mem;

use neue_core::ai::chat::AiSession;
use neue_core::ai::chat::ToolUse;
use neue_core::kotlin;

use super::crews;
use super::joined;
use super::run::Asked;
use super::state::{self, AiState};
use crate::shell::{App, Held};
use crate::tools::{Host, Talk};

/// One of them: the panel's state as it would be with this conversation in it, and what the tools hold of it.
pub(crate) struct Apart {
    id: String,
    ai: Box<AiState>,
    seat: Seat,
}

/// What the tools hold of one conversation.
#[derive(Default)]
pub(crate) struct Seat {
    /// The conversation as they read it.
    pub talk: Talk,
    /// Which of its changes that is.
    pub seen_at: u64,
    /// Whether its run was at work.
    pub ran: bool,
    /// It is not the panel's.
    pub aside: bool,
}

/// The conversations that go on outside the panel, in the order they left it.
#[derive(Default)]
pub(crate) struct Aparts(Vec<Apart>);

impl Held for Aparts {
    fn make(_: &App) -> Self {
        Aparts::default()
    }
}

impl Apart {
    /// Its panel in the place of the window's, or back.
    pub(crate) fn trades_panel(&mut self, app: &mut App) {
        app.with(|ai: &mut AiState, _| mem::swap(ai, &mut *self.ai));
    }

    /// What the tools hold of it.
    pub(crate) fn seat(&mut self) -> &mut Seat {
        &mut self.seat
    }
}

/// `id` taken out of the list, and where it stood.
pub(crate) fn takes(app: &mut App, id: &str) -> Option<(usize, Apart)> {
    if app.held::<Aparts>().is_none_or(|all| all.0.is_empty()) {
        return None;
    }
    app.with(|all: &mut Aparts, _| {
        let at = all.0.iter().position(|one| one.id == id)?;
        Some((at, all.0.remove(at)))
    })
}

/// And put back there.
pub(crate) fn puts(app: &mut App, (at, one): (usize, Apart)) {
    app.with(|all: &mut Aparts, _| {
        let at = at.min(all.0.len());
        all.0.insert(at, one);
    });
}

/// `does` done with the conversation `id` in the panel's place, for that moment alone; none where it goes on nowhere.
pub(crate) fn within<R>(app: &mut App, id: &str, does: impl FnOnce(&mut App) -> R) -> Option<R> {
    let (at, mut own) = takes(app, id)?;
    let trades = |own: &mut Apart, app: &mut App| {
        own.trades_panel(app);
        app.with(|host: &mut Host, _| host.trades(&mut own.seat));
    };
    trades(&mut own, app);
    let done = does(app);
    trades(&mut own, app);
    puts(app, (at, own));
    Some(done)
}

/// Every one of them, by its conversation.
pub fn all(app: &App) -> Vec<String> {
    app.held::<Aparts>().map(|all| all.0.iter().map(|one| one.id.clone()).collect()).unwrap_or_default()
}

/// Whether `id` goes on outside the panel.
pub fn is(app: &App, id: &str) -> bool {
    app.held::<Aparts>().is_some_and(|all| all.0.iter().any(|one| one.id == id))
}

/// The one kept as `file` that goes on outside the panel, where there is one.
fn kept_as(app: &App, file: &str) -> Option<String> {
    all(app).into_iter().find(|id| neue_core::ai::memory::ai_memory::safe_id(id) == file)
}

/// The conversation kept as `file` has come as `text` from another device: whether it may take the file's place now
/// ([`AiState::came_elsewhere`]), asked of the panel, or of the run beside it that would write what it holds over what came.
pub fn came_elsewhere(app: &mut App, file: &str, text: &str) -> bool {
    let asks = |app: &mut App| app.with(|ai: &mut AiState, app| ai.came_elsewhere(app, file, text));
    let beside = kept_as(app, file);
    // While a swarm goes on in it, at rest between two answers too, it is this device's: what came waits, and is kept beside it then.
    let on = app.held::<AiState>().and_then(AiState::session).map(|s| s.id.clone());
    let on = on.filter(|id| neue_core::ai::memory::ai_memory::safe_id(id) == file);
    if crews::outlives(app, beside.as_deref().or(on.as_deref()).unwrap_or(file)) {
        return false;
    }
    match beside {
        Some(id) => within(app, &id, asks).unwrap_or(false),
        None => asks(app),
    }
}

/// A run beside the panel, its state `ai`, for a test.
#[cfg(test)]
pub(crate) fn stands_beside(app: &mut App, ai: AiState) {
    let id = ai.session().map(|s| s.id.clone()).unwrap_or_default();
    let seat = Seat { aside: true, ..Seat::default() };
    app.with(|all: &mut Aparts, _| all.0.push(Apart { id, ai: Box::new(ai), seat }));
}

/// Each as an engine may know it: its conversation, its mode, whether it answers, and its plan.
pub(super) fn seen(app: &App) -> Vec<(crews::Panel, Vec<String>)> {
    let one = |one: &Apart| {
        let panel = crews::Panel {
            conversation: one.id.clone(),
            mode: one.ai.session().map(|s| s.mode.clone()).unwrap_or_default(),
            working: one.ai.running(),
        };
        (panel, one.ai.todos.clone())
    };
    app.held::<Aparts>().map(|all| all.0.iter().map(one).collect()).unwrap_or_default()
}

/// Whether any answers now.
pub fn answers(app: &App) -> bool {
    app.held::<Aparts>().is_some_and(|all| all.0.iter().any(|one| one.ai.running()))
}

/// What the runs outside the panel said since the last tick, for the tools to read. Before the tools answer.
pub(super) fn hear(app: &mut App) {
    for id in all(app) {
        within(app, &id, |app| {
            AiState::hear(app);
            joined::gives(app);
        });
    }
}

/// What the tools told of them; and those that are over let go of, which the person is told, since they were not looking.
pub(super) fn tells(app: &mut App) {
    for id in all(app) {
        let over = within(app, &id, |app| {
            joined::takes(app, false);
            app.held::<AiState>().is_none_or(|ai| !ai.running())
        });
        if over == Some(true) && !crews::outlives(app, &id) {
            let of = takes(app, &id).and_then(|(_, one)| one.ai.session().map(named)).unwrap_or_default();
            // It takes the place of the note that said why, so it says it too.
            let why = crews::why_stopped(app, &id);
            app.note(match why {
                Some(why) => {
                    let why = why.trim_end_matches('.');
                    format!("The swarm in {of} stopped: {why}. What it said is in that conversation.")
                }
                None => format!("The swarm in {of} has ended: its answer is in that conversation."),
            });
        }
    }
}

/// What one of them asks the person now.
pub(crate) struct Asks {
    /// Its conversation.
    pub id: String,
    /// What that is called.
    pub name: String,
    /// The question.
    pub what: String,
    /// All of it, where that is cut; else empty.
    pub whole: String,
}

/// What they ask the person now, each in its own conversation, where it is answered.
pub(crate) fn asks(app: &App) -> Vec<Asks> {
    if crate::GUESTS_ALONE {
        return Vec::new();
    }
    let one = |one: &Apart| {
        let (what, whole) = match one.ai.asked()? {
            Asked::Question { question, .. } => (question.clone(), String::new()),
            Asked::Confirm { title, detail, whole, .. } => {
                let all = if whole.is_empty() { String::new() } else { format!("{title}\n{whole}") };
                (format!("{title}\n{detail}"), all)
            }
        };
        Some(Asks { id: one.id.clone(), name: one.ai.session().map(named).unwrap_or_default(), what, whole })
    };
    app.held::<Aparts>().map(|all| all.0.iter().filter_map(one).collect()).unwrap_or_default()
}

/// A conversation, as the person is told of it.
pub(crate) fn named(session: &AiSession) -> String {
    if kotlin::is_blank(&session.title) {
        "a conversation".to_string()
    } else {
        format!("\u{201c}{}\u{201d}", session.title)
    }
}

/// Every one stopped, as Ai is turned off: the answer first, then its agents.
pub(super) fn stops_all(app: &mut App) {
    for id in all(app) {
        within(app, &id, super::hands::stops);
        takes(app, &id);
    }
}

/// The conversation `id` was deleted: what goes on in it ends, and is kept no more.
pub(super) fn gone(app: &mut App, id: &str) {
    if let Some((_, mut one)) = takes(app, id) {
        one.ai.forgets();
    }
}

/// Those answered on `connection`.
pub(super) fn on(app: &App, connection: &str) -> Vec<String> {
    let its = |one: &&Apart| one.ai.session().is_some_and(|s| s.connection.as_deref() == Some(connection));
    app.held::<Aparts>().map(|all| all.0.iter().filter(its).map(|one| one.id.clone()).collect()).unwrap_or_default()
}

/// The app closes: each answer let go of as the panel's is.
pub(super) fn closes(app: &mut App) {
    for id in all(app) {
        within(app, &id, |app| app.with(|ai: &mut AiState, _| ai.closes()));
    }
}

/// Everything is forgotten: what runs is stopped, and none of it is kept or shown again.
pub(super) fn forgets(app: &mut App) {
    for id in all(app) {
        within(app, &id, |app| app.with(|ai: &mut AiState, _| ai.forgets()));
        takes(app, &id);
    }
}

/// The conversation `id`, whose swarm goes on by itself, taken up outside the panel from what is kept of it, with the plan it last
/// set out: the app closed under it, and the panel shows another. Whether it is there now, in the panel or beside it.
pub fn takes_up(app: &mut App, id: &str) -> bool {
    if crate::GUESTS_ALONE
        || is(app, id)
        || app.held::<AiState>().and_then(AiState::session).is_some_and(|s| s.id == id)
    {
        return !crate::GUESTS_ALONE;
    }
    if !crews::outlives(app, id) {
        return false;
    }
    let made = app.with(|ai: &mut AiState, app| ai.beside(app, id));
    let Some(ai) = made else { return false };
    let desk = app.with(|host: &mut Host, _| host.talk.desk);
    let seat = Seat { talk: Talk { desk, ..Talk::default() }, aside: true, ..Seat::default() };
    let words = ai.session().map(named).unwrap_or_default();
    app.with(|all: &mut Aparts, _| all.0.push(Apart { id: id.to_string(), ai: Box::new(ai), seat }));
    app.note(format!("The swarm in {words} goes on: the app closed while it worked."));
    true
}

impl AiState {
    /// The conversation on screen, whose swarm goes on without the panel, taken out of it with everything of its run; the panel has a
    /// run of its own again, and no conversation. What waits in its queue goes to the box, as at a Stop. Whether it was.
    pub(super) fn parts(&mut self, app: &mut App) -> bool {
        let Some(id) = self.session().map(|s| s.id.clone()) else { return false };
        // The tools are asked for from inside themselves where one of them opens a conversation: nothing is moved under them.
        if self.lesson.is_some() || app.held::<Host>().is_none() || !crews::outlives(app, &id) {
            return false;
        }
        let Some(own) = self.another() else { return false };
        self.queue_to_box();
        let mut ai = AiState::aside(own);
        self.trades(&mut ai);
        let seat = app.with(|host: &mut Host, _| {
            let mut seat = Seat { talk: Talk { desk: host.talk.desk, ..Talk::default() }, ..Seat::default() };
            host.trades(&mut seat);
            seat
        });
        let seat = Seat { aside: true, ..seat };
        app.with(|all: &mut Aparts, _| all.0.push(Apart { id, ai: Box::new(ai), seat }));
        true
    }

    /// The conversation `id` back in the panel, where it goes on outside it; whatever was there has left it already. Whether it was.
    pub(super) fn rejoins(&mut self, app: &mut App, id: &str) -> bool {
        let Some((_, mut own)) = takes(app, id) else { return false };
        self.trades(&mut own.ai);
        self.has_back(&own.ai);
        own.seat.aside = false;
        if app.held::<Host>().is_some() {
            app.with(|host: &mut Host, _| host.trades(&mut own.seat));
        }
        true
    }
}

/// The plan a conversation last set out, where the app that kept it was closed since.
pub(super) fn last_plan(session: &AiSession) -> Vec<String> {
    let calls =
        session.turns.iter().rev().flat_map(|turn| turn.tool_uses().into_iter().rev().collect::<Vec<&ToolUse>>());
    calls.into_iter().find_map(state::plan).unwrap_or_default()
}
