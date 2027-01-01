//! What the hands do to Ai's panel: a press on something of its own, a key and words while one of its fields has them, the
//! wheel over the conversation, and its edge dragged. The window asks it first for what is named `ai:`.

use crate::effects::asks;
use neue_core::ai::chat::{AiSession, MODE_WRITE, Role};
use neue_core::ai::held;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::queued::Queued;
use neue_core::ai::report::session_report::SessionReport;
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::duel::effects::fx_asks;
use neue_core::model::card::CardId;

use super::answer::CARD;
use super::apart;
use super::context::Context;
use super::course::{self, Studies};
use super::crew;
use super::crews;
use super::demo;
use super::directory::{self, Read, Scope, Shown};
use super::exams::Exams;
use super::face;
use super::hearing;
use super::in_world;
use super::joined;
use super::lessons;
use super::living::{self, Living};
use super::memory::{Forgetting, Memory};
use super::panel;
use super::pictures;
use super::proposed;
use super::quick::Quick;
use super::review;
use super::rows::Entry;
use super::run::{Answer, Asked};
use super::seminar;
use super::setup;
use super::state::{AiState, Place, Writing};
use super::talk;
use super::trust::Trust;
use super::tune;
use super::video_key;
use crate::brought::{self, For};
use crate::lab::Labs;
use crate::menus::Ask;
use crate::pages::duel::matches;
use crate::prep::Prep;
use crate::reader::page;
use crate::shell::{App, Drawn, Field, Held};
use crate::study::Studies as Study;
use crate::{nights, tray};

/// What everything of the panel's to press begins with.
pub const OWN: &str = "ai:";
/// The badge in the window's bar, which opens the panel and puts it away.
pub const BADGE: &str = "ai:badge";
/// The same at the head of the duel's log.
pub const LOG: &str = "ai:badge:log";
/// How far one press of the panel's edge may take it is the settings' own to hold (`AiPrefs.sanitised`).
pub const EDGE: &str = panel::EDGE;

/// Whether Ai is wanted at all: off, nothing of it is left on any page.
pub fn enabled(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    app.settings().ai.enabled
}

/// Whether the panel is open: with a connection, since without one there is nothing to say it to.
pub fn open(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let ai = &app.settings().ai;
    ai.enabled && ai.panel_open && ai.connection().is_some()
}

/// The panel opened or put away (`setOpen`).
pub fn set_open(app: &mut App, wanted: bool) {
    if crate::GUESTS_ALONE {
        return;
    }
    if !enabled(app) {
        return;
    }
    if wanted && app.settings().ai.connection().is_none() {
        setup::open(app, false);
        return;
    }
    if !wanted {
        setup::put_away(app);
    }
    app.update_settings(|s| s.ai.panel_open = wanted);
    app.with(|ai: &mut AiState, _| {
        ai.groups_shown = false;
        ai.writing = None;
        if wanted {
            ai.writes();
        }
        ai.come_back();
    });
}

/// Whether Ai's first setup has the whole window: it is asked for and has no connection yet.
pub fn setting_up(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    setup::first(app)
}

/// The setup opened, on the connections already made when there are any; `adding` one, on the ways to connect.
pub fn set_up(app: &mut App, adding: bool) {
    if crate::GUESTS_ALONE {
        return;
    }
    setup::open(app, adding);
}

/// Ai wanted, or not (`Assistant`): off, what runs is stopped, and which that was is said ([`follows_the_switches`]).
pub fn enable(app: &mut App, on: bool) {
    app.update_settings(|s| s.ai.enabled = on);
    follows_the_switches(app);
}

/// `use(connectionId)`: answers go through it from now on, in a conversation of its own.
pub fn use_connection(app: &mut App, id: &str) {
    setup::use_connection(app, id);
}

/// `forget(connectionId)`: the connection and its key gone.
pub fn forget(app: &mut App, id: &str) {
    setup::forget(app, id);
}

/// Whether Back and Esc have something of the panel's to go back from: the first setup, what is behind More, and the
/// panel where the page is under it.
pub fn goes_back(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    app.under_ai() || open(app) && app.held::<AiState>().is_some_and(|ai| ai.history_open)
}

/// Goes back from it. Whether there was anything.
pub fn back(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if !goes_back(app) {
        return false;
    }
    if setting_up(app) {
        setup::close(app);
        return true;
    }
    let gone = app.with(|ai: &mut AiState, _| {
        let there = ai.history_open || ai.groups_shown;
        if ai.history_open {
            ai.back();
        }
        ai.groups_shown = false;
        there
    });
    if !gone {
        set_open(app, false);
    }
    true
}

/// The person's Stop (`stop()`): the answer, and every agent of its conversation, whoever started them: nothing works on for
/// an answer nobody waits for.
pub fn stops(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    let on = app.held::<AiState>().and_then(|ai| Some(ai.session()?.id.clone()));
    // The answer first: one that starts an agent at this moment starts none after its crew is stopped.
    app.with(|ai: &mut AiState, _| ai.stop());
    if let Some((engine, on)) = crews::engine(app).zip(on) {
        engine.stop(&on);
    }
}

/// [`stops`], where `conversation` is the one that is answered: a Stop from the phone or of Claude's is no other's.
pub fn stops_on(app: &mut App, conversation: &str) {
    if app.held::<AiState>().is_some_and(|ai| ai.answers_in(conversation)) {
        stops(app);
    }
    apart::within(app, conversation, stops);
}

/// `losesDeck(deckId)`: the deck called `id` was deleted, whoever did (B1303): an answer in a conversation that is about that deck
/// to its end, a lesson or its guide being written, is paid for no further, nor is a crew that the person started on that deck
/// alone, and a schedule of one is paused (B1304).
pub(crate) fn loses_deck(app: &mut App, id: &str) {
    let engine = crews::engine(app).filter(|_| crews::here(app));
    let on = engine.as_ref().map(|engine| engine.studying(id)).unwrap_or_default();
    let lesson = app.held::<AiState>().and_then(|ai| {
        let session = ai.session()?;
        let about = session.pins_guide() && session.deck_id.as_deref() == Some(id);
        let deck = session.deck_name.clone().filter(|name| about && !neue_core::kotlin::is_blank(name));
        (ai.running() && (about || on.contains(&session.id))).then_some(deck)
    });
    if lesson.is_some() {
        stops(app);
    }
    let mut ends = lesson.is_some();
    if let Some(engine) = engine {
        ends |= engine.working().iter().any(|(at, _)| on.contains(at));
        for conversation in &on {
            ends |= apart::is(app, conversation);
            apart::within(app, conversation, stops);
            engine.stop(conversation);
        }
    }
    if ends {
        let deck = lesson.flatten().map_or_else(|| "the deck".to_string(), |name| format!("\u{201c}{name}\u{201d}"));
        app.note(format!("{} stopped: {deck} was deleted.", crate::tools::name(app)));
    }
    let id = id.to_string();
    crews::does(app, "schedule", move |engine| match engine.unscheduled(&id) {
        // That what worked was stopped is said already.
        Ok(false) => None,
        Ok(true) if ends => None,
        Ok(true) => Some("A schedule was paused: the deck it studies was deleted.".to_string()),
        Err(why) => Some(why),
    });
}

/// `words` written in the box and sent, as the person's own.
pub fn say(app: &mut App, words: &str) {
    app.with(|ai: &mut AiState, _| ai.draft = Field::new(words));
    AiState::submit(app);
}

/// `words` begun in the box, for the person to go on with.
pub fn drafts(app: &mut App, words: &str) {
    if open(app) {
        app.with(|ai: &mut AiState, _| {
            ai.draft = Field::new(words);
            ai.writing = Some(Writing::Box);
        });
    }
}

/// A conversation begun afresh, in the panel.
pub fn new_chat(app: &mut App) {
    set_open(app, true);
    if open(app) {
        app.with(|ai: &mut AiState, app| ai.new_chat(app));
    }
}

/// "What can you do?" asked from elsewhere: the panel opened, and its show played there.
pub fn show_what(app: &mut App) {
    set_open(app, true);
    if open(app) {
        demo::show(app, None);
    }
}

/// The builder's groups in the conversation's place while the panel is open (`showBuilderAiGroups`). Whether they came.
pub fn show_groups(app: &mut App) -> bool {
    if !open(app) || app.held::<AiState>().is_some_and(|ai| ai.groups_shown) {
        return false;
    }
    app.with(|ai: &mut AiState, _| ai.groups_shown = true);
    app.builder.column_out |= app.builder.frame().is_some_and(|frame| frame.budget.column_layer);
    true
}

/// The guide of the deck on the builder, written by Ai: at once where there is somebody to write it, else as its setup ends.
pub fn write_guide(app: &mut App) {
    let connected = app.settings().ai.connection().is_some();
    set_open(app, true);
    if connected {
        lessons::start(app, MODE_WRITE, TuneIntensity::Standard, None);
    } else {
        setup::then_writes(app);
    }
}

/// What fills the model's window, opened.
pub fn open_context(app: &mut App) {
    let context = Context::new(app, true);
    app.open_dialog(context);
}

/// Ai's tools and the conversations kept, in the panel (`openDirectory`).
pub fn open_more(app: &mut App) {
    app.with(|ai: &mut AiState, app| {
        ai.groups_shown = false;
        ai.directory = directory::Directory::default();
        ai.history_open = true;
        // A finger's keyboard stays down until the search is pressed.
        ai.writing = (!app.builder.form.touch()).then_some(Writing::Find);
        look(ai, app);
    });
}

/// Fine Tuning's ways in beside the panel, from anywhere, on `mode` when one is asked for.
pub fn teach(app: &mut App, mode: Option<&'static str>) {
    if crate::GUESTS_ALONE {
        return;
    }
    set_open(app, true);
    if open(app) {
        tune::ask(app, mode);
    }
}

/// Learn About You's, the same.
pub fn learn_about(app: &mut App) {
    set_open(app, true);
    if open(app) {
        tune::ask_about(app);
    }
}

/// Ai's quick settings, opened.
pub fn open_settings(app: &mut App) {
    let settings = Quick::new(app);
    app.open_dialog(settings);
}

/// Its brain, opened on the file at `path` of its folder.
pub fn open_brain(app: &mut App, path: &str) {
    if crate::GUESTS_ALONE {
        return;
    }
    // The games logged are what its hypotheses are held to.
    app.with(|_: &mut Prep, _| ());
    let brain = Memory::new(app, path);
    app.open_dialog(brain);
}

/// The rules made of Ai's mistakes on `deck`, in its brain.
pub(crate) fn open_rules(app: &mut App, deck: &str) {
    if crate::GUESTS_ALONE {
        return;
    }
    app.with(|_: &mut Prep, _| ());
    let brain = Memory::rules(app, deck);
    app.open_dialog(brain);
}

/// The guide of the deck this conversation is about, read as it is written.
fn read_guide(app: &mut App) {
    let deck = app.held::<AiState>().and_then(|ai| ai.session()).and_then(|s| s.deck_id.clone());
    page::open(app, deck.as_deref());
}

/// Its brain, on what it knows of the person.
pub fn look_into(app: &mut App) {
    open_brain(app, MemoryKind::User.file());
}

/// A right-click on the badge, or a finger held on it: its brain, or it put away again.
pub(crate) fn menu(app: &mut App, name: &str) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let badge = [BADGE, LOG].contains(&name);
    if badge {
        look_into(app);
    }
    badge
}

/// How `deck` plays, as Ai was taught it, or the deck on the builder.
pub fn open_notes(app: &mut App, deck: Option<&str>) {
    if crate::GUESTS_ALONE {
        return;
    }
    match Living::deck(app, deck) {
        Some(living) => app.open_dialog(living),
        None => app.note("Save the deck first to open its guide"),
    }
}

/// Test scores: how a connection does on questions with known answers.
pub fn open_scores(app: &mut App) {
    open_scores_on(app, &[]);
}

/// The same with the sets at the places `out` opened out (`trustExpanded`).
pub fn open_scores_on(app: &mut App, out: &[usize]) {
    let mut trust = Trust::new(app);
    trust.open_out(out);
    app.open_dialog(trust);
}

/// What speaking to Ai needs, on a desk.
pub fn open_voice(app: &mut App) {
    hearing::ask_model(app, false);
}

/// The report a Fine Tuning session ended with, as a document to keep: for the end of one (`EndReport`).
pub fn deliver_report(app: &mut App, report: &SessionReport) {
    living::deliver_report(app, report);
}

/// What it knows about the person, as a document.
pub fn open_profile(app: &mut App) {
    let living = Living::person(app);
    app.open_dialog(living);
}

/// Whether everything it remembers is to go, asked first.
pub fn ask_to_forget(app: &mut App) {
    app.open_dialog(Forgetting);
}

/// `Ctrl I`, the badge and the palette's row (`toggle`).
pub fn toggle(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    let open = open(app);
    set_open(app, !open);
}

/// What the panel's field that has the keys says; none while none of them has.
pub fn field(app: &App) -> Option<&str> {
    if crate::GUESTS_ALONE {
        return None;
    }
    let ai = app.held::<AiState>()?;
    // A question of the duel's stands in its log, whether the panel is open or not.
    let at_the_table = ai.writing == Some(Writing::Own) && app.page() == crate::shell::PageId::Duel;
    if !(open(app) || setting_up(app) || at_the_table) {
        return None;
    }
    Some(ai.field()?.text())
}

/// The panel's field that has the keys handed to `change`. Whether one had.
pub fn edits(app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    field(app).is_some()
        && app.with(|ai: &mut AiState, _| {
            ai.field_mut().is_some_and(|field| {
                change(field);
                true
            })
        })
}

impl AiState {
    pub(super) fn field(&self) -> Option<&Field> {
        Some(match self.writing? {
            Writing::Box => &self.draft,
            Writing::Name => &self.naming,
            Writing::Find => &self.directory.find,
            Writing::Own => &self.asks.as_ref()?.own,
            Writing::Video => &self.video.as_ref()?.field,
            Writing::Setup(line) => self.wizard.field(line),
        })
    }

    fn field_mut(&mut self) -> Option<&mut Field> {
        Some(match self.writing? {
            Writing::Box => &mut self.draft,
            Writing::Name => &mut self.naming,
            Writing::Find => &mut self.directory.find,
            Writing::Own => &mut self.asks.as_mut()?.own,
            Writing::Video => &mut self.video.as_mut()?.field,
            Writing::Setup(line) => self.wizard.field_mut(line),
        })
    }
}

/// The panel's edge dragged `dp` to the left, which widens it (`PanelEdge`).
pub fn widen(app: &mut App, dp: f32) {
    if crate::GUESTS_ALONE {
        return;
    }
    if dp != 0.0 {
        app.update_settings(|s| s.ai.panel_width += dp * s.scale);
    }
}

/// What the pointer is on, for what of the panel's says so by its words. Whether any of it is drawn otherwise.
pub fn pointed(app: &mut App, name: Option<&str>) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let Some(was) = app.held::<AiState>().map(|ai| ai.over.as_deref()) else { return false };
    let now = name.filter(|name| name.starts_with(OWN));
    if was == now {
        return false;
    }
    let (told, now) = (loud(was) || loud(now), now.map(str::to_string));
    app.with(|ai: &mut AiState, _| ai.over = now);
    told
}

/// The card of an answer's that is called `name`, its art or its name, read in the side column while the pointer is on it.
pub fn reads(app: &App, name: &str) -> Option<CardId> {
    if crate::GUESTS_ALONE {
        return None;
    }
    let id = name.strip_prefix(CARD).or_else(|| name.strip_prefix(talk::CHIP))?.parse().ok().map(CardId)?;
    app.builder.cards.by_id(id).map(|card| card.id)
}

/// Whether what is called `name` is drawn louder under the pointer.
fn loud(name: Option<&str>) -> bool {
    name.is_some_and(|name| name == panel::MODEL || name == panel::CONTEXT || name.starts_with(talk::CHIP))
}

/// After the window is laid out: a reader who let go at the conversation's end is followed on from it.
///
/// The courses kept begin to be read when the panel is first on show. Whether that changes what is drawn.
pub fn settle(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    setup::settle(app);
    // A lesson left by anything but Finish hands over what it learned all the same.
    let learned = review::settle(app) | review::offered(app);
    if app.held::<AiState>().is_some() {
        app.with(|ai: &mut AiState, _| ai.settled());
    }
    if open(app) && app.held::<Studies>().is_none() {
        app.with(|_: &mut Studies, _| ());
    }
    let stand = proposed::settle(app) | tray::ready(app) | tray::writes::settle(app) | nights::settle(app);
    pictures::settle(app) || stand || learned
}

/// Whether the conversation is on show and can be written to: the panel's open on it, and nothing else is in its place.
pub fn talking(app: &App) -> bool {
    open(app) && app.held::<AiState>().is_none_or(|ai| !ai.wizard_open && !ai.history_open && !ai.groups_shown)
}

/// Whether Ai, and Python in the World, were on at the last tick.
#[derive(Default)]
struct WereOn(Option<(bool, bool)>);

impl Held for WereOn {
    fn make(_: &App) -> Self {
        WereOn::default()
    }
}

/// What the person has turned off, by whichever way, stops what goes on of it (B1335): of Ai's, what would otherwise go on to a
/// mark, a forfeit or a run that says nothing.
pub(crate) fn follows_the_switches(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let now = (app.settings().ai.enabled, app.settings().world.python);
    let was = app.with(|were: &mut WereOn, _| were.0.replace(now)).unwrap_or(now);
    if was.0 && !now.0 {
        let work = at_work(app);
        setup::put_away(app);
        setup::forgets_key(app);
        // The answer first: one that starts an agent at this moment starts none after its crew is stopped.
        stops(app);
        apart::stops_all(app);
        if let Some(engine) = crews::engine(app) {
            engine.stop_all();
        }
        hearing::off(app);
        if app.held::<Exams>().is_some() {
            app.with(|exams: &mut Exams, _| exams.stop());
        }
        matches::stop(app);
        crate::lab::shut(app);
        super::nights::off(app);
        if let Some(words) = held::stopped(app.assistant(), &work) {
            app.note(words);
        }
    }
    if was.1 && !now.1 {
        crate::world::python_off(app);
    }
    was != now
}

/// What Ai is at now, each in a word or two.
fn at_work(app: &App) -> Vec<String> {
    let agents: usize = crews::engine(app).map_or(0, |engine| engine.working().iter().map(|(_, n)| n).sum());
    let studies = app.held::<Study>();
    let all = [
        (app.held::<AiState>().is_some_and(AiState::running) || apart::answers(app), "its answer".to_string()),
        (agents > 0, if agents == 1 { "an agent".to_string() } else { format!("{agents} agents") }),
        (studies.is_some_and(Study::runs), "a course study".to_string()),
        (studies.is_some_and(Study::sits), "an exam".to_string()),
        (app.held::<Exams>().is_some_and(Exams::running), "Test scores".to_string()),
        (matches::running(app), "a match".to_string()),
        (app.held::<Labs>().is_some_and(Labs::runs), "a trial".to_string()),
        (super::nights::plays(app), "a night\u{2019}s play".to_string()),
    ];
    all.into_iter().filter_map(|(is, words)| is.then_some(words)).collect()
}

/// What the run has said since the last tick, and what was found behind More. Whether any of it is drawn.
pub fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let campaigns = super::swarm::campaigns::hear(app);
    let lab = super::lab::hear(app);
    let run = app.held::<AiState>().is_some() && (AiState::hear(app) | lessons::wrapped(app));
    // After the run, whose answer talk mode reads.
    let spoken = hearing::hear(app);
    super::aloud::follow(app);
    let courses = Studies::hear(app);
    let pictures = pictures::hear(app);
    let crews = crews::hear(app);
    let video = video_key::hear(app);
    let world = in_world::hear(app);
    let exams = super::exams::hear(app);
    let ladder = super::ladder::hear(app);
    let series = super::playbook_series::hear(app);
    let nights = super::nights::hear(app);
    let listed = super::crew::listed::hear(app);
    listed
        || exams
        || ladder
        || series
        || nights
        || campaigns
        || lab
        || run
        || spoken
        || courses
        || pictures
        || crews
        || video
        || world
}

/// What plays in the panel by itself, at `time` on the window's clock. Whether any of it is drawn.
pub fn plays(app: &mut App, drawn: &Drawn<'_>, time: i64) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    app.held::<AiState>().is_some() && open(app) && demo::plays(app, drawn, time)
}

/// When it next does; none while nothing plays, or the panel is put away.
pub fn wakes(app: &App) -> Option<i64> {
    if crate::GUESTS_ALONE {
        return None;
    }
    let demo = demo::due(app).filter(|_| open(app));
    demo.into_iter().chain(seminar::bar::wakes(app)).chain(joined::wakes(app)).min()
}

/// The keys let go of the panel's field, the name kept if it was being written.
pub fn lets_go(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if app.held::<AiState>().is_none() {
        return false;
    }
    let writing = app.with(|ai: &mut AiState, _| ai.writing.take().map(|of| (of, ai.naming.text().to_string())));
    if let Some((Writing::Name, name)) = &writing {
        rename(app, name);
    }
    writing.is_some()
}

/// `rename(to)`: what Ai is called from now on, unless that is nothing.
pub fn rename(app: &mut App, name: &str) {
    if !neue_core::kotlin::is_blank(name) {
        setup::rename(app, name);
    }
}

/// Words typed in the panel's field. Whether they were.
pub fn typed(app: &mut App, words: &str) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if field(app).is_none() {
        return false;
    }
    let took = app.with(|ai: &mut AiState, _| ai.field_mut().is_some_and(|field| field.typed(words)));
    if took {
        written(app);
    }
    took
}

/// The whole of the panel's field as an input method holds it.
pub fn said(app: &mut App, words: &str) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let took = app.with(|ai: &mut AiState, _| {
        let Some(field) = ai.field_mut().filter(|field| field.text() != words) else { return false };
        // What was a key's field is still one: nothing of it is told or copied out.
        field.say(words.to_string());
        true
    });
    if took {
        written(app);
    }
    took
}

/// After a field of the panel's changed: the conversations are looked through again as their search does.
fn written(app: &mut App) {
    app.with(|ai: &mut AiState, app| {
        if ai.writing == Some(Writing::Find) {
            ai.directory.at = None;
            ai.directory.list.to(0);
            look(ai, app);
        }
        if let Some(Writing::Setup(line)) = ai.writing {
            setup::written(ai, app, line);
        }
        if let (Some(Writing::Video), Some(card)) = (ai.writing, &mut ai.video) {
            card.written();
        }
    });
}

pub(super) fn look(ai: &mut AiState, app: &App) {
    let on = ai.session().cloned();
    let listed = ai.listed.clone();
    ai.directory.look(app, on.as_ref(), &listed);
}

/// Whether the keys are in the message's own box, which may be several lines: Enter sends it, and Shift with it begins another.
pub fn in_the_box(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    field(app).is_some() && app.held::<AiState>().is_some_and(|ai| ai.writing == Some(Writing::Box))
}

/// A key pressed while a field of the panel's has the keys. Whether it was the field's.
pub fn key(app: &mut App, key: &str, (ctrl, alt, shift): (bool, bool, bool)) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    // With Shift the keys that move the caret choose, as in any other field.
    if ctrl || alt || shift && ["left", "right", "home", "end"].contains(&key) {
        return false;
    }
    let Some(writing) = app.with(|ai: &mut AiState, _| ai.writing) else { return false };
    match (writing, key) {
        (Writing::Box, "enter") if shift => {
            app.with(|ai: &mut AiState, _| ai.draft.broken());
        }
        (Writing::Box, "enter") => AiState::submit(app),
        (Writing::Box, "escape") if app.held::<AiState>().is_some_and(AiState::running) => {
            stops(app);
        }
        (Writing::Own, "enter") => answer(app),
        (Writing::Video, "enter") => {
            video_key::saves(app);
        }
        (Writing::Setup(line), "enter") => setup::entered_key(app, line),
        (Writing::Name, "escape") => {
            app.with(|ai: &mut AiState, _| ai.writing = None);
        }
        (Writing::Find, "enter") => {
            let at = app.with(|ai: &mut AiState, _| ai.directory.at.unwrap_or(0));
            choose_row(app, at);
        }
        (Writing::Find, "down" | "up") => {
            app.with(|ai: &mut AiState, app| {
                let last = ai.directory.rows(app, ai).len().saturating_sub(1);
                let at = ai.directory.at;
                let to = if key == "down" { at.map_or(0, |at| (at + 1).min(last)) } else { at.unwrap_or(0).max(1) - 1 };
                ai.directory.at = Some(to);
                ai.directory.list.to(to);
            });
        }
        (Writing::Name, "enter") | (_, "escape") => {
            lets_go(app);
        }
        (_, key) => {
            let took = app.with(|ai: &mut AiState, _| {
                let field = ai.field_mut()?;
                let was = field.text().to_string();
                Some((field.key(key), field.text() != was))
            });
            if let Some((_, true)) = took {
                written(app);
            }
            return took.is_some_and(|(took, _)| took);
        }
    }
    true
}

/// What was chosen and typed in answer to a question, given (`Answer`).
pub(crate) fn answer(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    let Some(ask) = app.held::<AiState>().and_then(|ai| ai.asks.as_ref()) else { return };
    let own = neue_core::kotlin::trim(ask.own.text());
    let all: Vec<&str> = ask.picked.iter().map(String::as_str).chain([own]).filter(|w| !w.is_empty()).collect();
    if !all.is_empty() {
        let said = all.join("; ");
        joined::answers(app, Answer::Said(said));
    }
}

pub(crate) fn choose_option(app: &mut App, at: usize) {
    if crate::GUESTS_ALONE {
        return;
    }
    let only = app.with(|ai: &mut AiState, _| {
        let ask = ai.asks.as_mut()?;
        let Asked::Question { options, multiple, .. } = &ask.what else { return None };
        let option = options.get(at).cloned()?;
        if !*multiple {
            return Some(option);
        }
        if let Some(chosen) = ask.picked.iter().position(|of| *of == option) {
            ask.picked.remove(chosen);
        } else {
            ask.picked.push(option);
        }
        None
    });
    if let Some(option) = only {
        joined::answers(app, Answer::Said(option));
    }
}

/// A press on something of the panel's, by its name.
pub fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) {
    if crate::GUESTS_ALONE {
        return;
    }
    // A press anywhere else keeps the name that was being written.
    if name != panel::NAME && app.held::<AiState>().is_some_and(|ai| ai.writing == Some(Writing::Name)) {
        lets_go(app);
    }
    let number = |lead: &str| name.strip_prefix(lead).and_then(|at| at.parse::<usize>().ok());
    if let Some(at) = number(talk::OPTION) {
        choose_option(app, at);
    } else if let Some(at) = number(talk::IDEA) {
        let idea = talk::ideas(app).get(at).copied().unwrap_or_default();
        app.with(|ai: &mut AiState, _| {
            ai.draft = Field::new(idea);
            ai.writing = Some(Writing::Box);
        });
    } else if let Some(at) = number(talk::OPENS) {
        app.with(|ai: &mut AiState, _| {
            if !ai.opened.remove(&at) {
                ai.opened.insert(at);
            }
        });
    } else if let Some(at) = name.strip_prefix(talk::THOUGHT) {
        fold(app, at);
    } else if let Some(id) = name.strip_prefix(CARD).or_else(|| name.strip_prefix(talk::CHIP)) {
        if let Some(id) = id.parse().ok().map(CardId).filter(|id| app.builder.cards.by_id(*id).is_some()) {
            app.desk.viewing = Some(id);
        }
    } else if let Some(id) = number(panel::EDIT) {
        app.with(|ai: &mut AiState, _| ai.edit_queued(id as u64));
        keep_unsent(app);
    } else if let Some(id) = number(panel::REMOVE) {
        app.with(|ai: &mut AiState, _| ai.queue.off(id as u64));
        keep_unsent(app);
    } else if let Some(at) = number(directory::SCOPE) {
        app.with(|ai: &mut AiState, _| {
            ai.directory.scope = [Scope::All, Scope::Tools, Scope::Conversations][at.min(2)];
            ai.directory.at = None;
            ai.directory.list.to(0);
        });
    } else if let Some(at) = number(directory::ROW) {
        app.with(|ai: &mut AiState, _| {
            ai.directory.at = Some(at);
            ai.directory.list.to(at);
        });
        choose_row(app, at);
    } else if let Some(at) = number(talk::DECLINE) {
        proposed::decline(app, at);
    } else if let Some(at) = number(talk::NOT_NOW) {
        app.with(|ai: &mut AiState, _| {
            if let Some(Entry::Request(offer)) = ai.rows().get(at) {
                let id = offer.id.clone();
                ai.not_now.insert(id);
            }
        });
    } else if name.starts_with(setup::OWN) {
        setup::chose(app, drawn, name);
    } else if name == video_key::FIELD {
        write_in(app, Writing::Video);
    } else if name.starts_with(video_key::OWN) {
        video_key::pressed(app, name);
    } else if let Some(at) = number(talk::WRITE) {
        let offer = app.with(|ai: &mut AiState, _| match ai.rows().get(at) {
            Some(Entry::Request(offer)) => Some(offer.clone()),
            _ => None,
        });
        if let Some(offer) = offer {
            asks::go(app, &offer, fx_asks::CHAT);
        }
    } else if let Some(at) = number(talk::APPLY) {
        proposed::apply(app, at);
    } else {
        press(app, drawn, name);
    }
}

/// A thought opened or folded, and left so by how it begins.
fn fold(app: &mut App, at: &str) {
    if let Some(text) = at.strip_prefix(super::at_table::LOG) {
        app.with(|ai: &mut AiState, app| {
            let live = talk::thought_key(&ai.live.reasoning) == text;
            let open = talk::unfolded(ai, app, text, live);
            ai.thoughts.insert(text.to_string(), !open);
        });
        return;
    }
    app.with(|ai: &mut AiState, app| {
        let live = at == "live";
        let text = match at.parse::<usize>().ok().and_then(|at| ai.rows().get(at)) {
            Some(Entry::Thought(text)) => text.clone(),
            _ if live => ai.live.reasoning.clone(),
            _ => return,
        };
        let open = talk::unfolded(ai, app, &text, live);
        ai.thoughts.insert(talk::thought_key(&text), !open);
    });
}

fn press(app: &mut App, _: &Drawn<'_>, name: &str) {
    match name {
        BADGE | LOG => toggle(app),
        // Its hands look on for themselves (`face::hand`).
        face::FACE => {}
        panel::BOX => write_in(app, Writing::Box),
        talk::OWN => write_in(app, Writing::Own),
        directory::FIND => write_in(app, Writing::Find),
        panel::NAME => {
            let name = app.settings().ai.name.clone();
            app.with(|ai: &mut AiState, _| {
                if ai.writing != Some(Writing::Name) {
                    ai.naming = Field::new(name);
                    ai.writing = Some(Writing::Name);
                }
            });
        }
        panel::SEND | panel::QUEUE => AiState::submit(app),
        panel::TEACH => tune::ask(app, None),
        panel::FINISH => lessons::finish(app),
        panel::ABOUT => tune::ask_about(app),
        panel::MODEL => open_settings(app),
        panel::CREW => crew::start::open(app, None),
        panel::SEMINAR => seminar::bar::toggle(app),
        panel::CONTEXT => {
            let cost = Context::new(app, false);
            app.open_dialog(cost);
        }
        panel::READ => read_guide(app),
        panel::PICTURE => brought::ask(app, For::Ai, Ask::ChoosePicture),
        panel::PHOTO => brought::ask(app, For::Ai, Ask::TakePhoto),
        panel::STOP => stops(app),
        talk::YES => joined::answers(app, Answer::Confirmed(true)),
        talk::WHOLE => app.with(|ai: &mut AiState, _| {
            if let Some(ask) = ai.asks.as_mut() {
                ask.whole = !ask.whole;
            }
        }),
        talk::NO => joined::answers(app, Answer::Confirmed(false)),
        talk::ANSWER => answer(app),
        talk::FIX => set_up(app, false),
        talk::ASK_AGAIN => app.with(|ai: &mut AiState, app| ai.asks_again(app)),
        talk::DEMO => demo::show(app, None),
        panel::CHAT | panel::GROUPS => {
            app.with(|ai: &mut AiState, _| {
                ai.groups_shown = name == panel::GROUPS;
                ai.come_back();
                ai.writing = None;
            });
        }
        panel::SPEAK => hearing::toggle(app),
        panel::TALK => hearing::toggle_talk(app),
        panel::MORE => open_more(app),
        tray::dialog::OPEN => tray::dialog::open(app),
        nights::dialog::OPEN => nights::dialog::open(app),
        directory::BACK => app.with(|ai: &mut AiState, _| ai.back()),
        directory::CLEAR => {
            app.with(|ai: &mut AiState, _| {
                ai.directory.find = Field::default();
                ai.directory.at = None;
            });
            app.with(|ai: &mut AiState, app| look(ai, app));
        }
        directory::DELETE => app.with(|ai: &mut AiState, _| ai.directory.confirming = true),
        directory::KEEP => app.with(|ai: &mut AiState, _| ai.directory.confirming = false),
        directory::OPEN => app.with(|ai: &mut AiState, app| ai.open_previewed(app)),
        directory::REALLY => {
            app.with(delete);
            keep_unsent(app);
        }
        _ => {
            _ = crews::block::chose(app, name)
                || pictures::chose(app, name)
                || demo::chose(app, name)
                || course::strip::chose(app, name);
        }
    }
}

fn delete(ai: &mut AiState, app: &mut App) {
    let Some((id, _)) = ai.directory.preview.take() else { return };
    ai.directory.confirming = false;
    if app.folder.as_ref().is_some_and(|root| !directory::delete(root, &id)) {
        app.note("The conversation could not be deleted.");
        return;
    }
    ai.unsent.forget(&id);
    if ai.session().is_some_and(|s| s.id == id) {
        ai.show(None);
    }
    apart::gone(app, &id);
    crews::does(app, crews::REVIEW, move |engine| engine.gone(&id).err());
    look(ai, app);
}

fn write_in(app: &mut App, field: Writing) {
    app.with(|ai: &mut AiState, _| ai.writing = Some(field));
}

/// A row of what is behind More chosen: a tool of the panel's, or a conversation read before it is opened.
fn choose_row(app: &mut App, at: usize) {
    let row = app.with(|ai: &mut AiState, app| {
        let rows = ai.directory.rows(app, ai);
        rows.into_iter().nth(at)
    });
    match row {
        Some(Shown::Conversation(s)) => app.with(|ai: &mut AiState, app| {
            let on = ai.session().cloned();
            ai.directory.read(app, on.as_ref(), &s.id);
            ai.writing = None;
        }),
        Some(Shown::Tool(tool)) if !tool.off => match tool.name.as_str() {
            "New conversation" => app.with(|ai: &mut AiState, app| ai.new_chat(app)),
            directory::FROM_SETUP => {
                setup::put_away(app);
                app.with(|ai: &mut AiState, _| ai.back());
            }
            "Set up a connection" => set_up(app, false),
            "Close" => {
                app.with(|ai: &mut AiState, _| ai.history_open = false);
                set_open(app, false);
            }
            "Model settings" => open_settings(app),
            "Context" => open_context(app),
            name if name.starts_with("Read ") && name.ends_with("memory") => look_into(app),
            "Teach this deck" => tune::ask(app, None),
            "Start a Swarm" => crew::start::open(app, None),
            "About you" => tune::ask_about(app),
            "Read the deck guide" => page::open(app, None),
            "Record a seminar" | "Stop seminar" => seminar::bar::toggle(app),
            "Read past seminars" => seminar::list::open(app),
            nights::dialog::TITLE => nights::dialog::open(app),
            tray::dialog::TITLE => tray::dialog::open(app),
            // Every tool the directory lists is above.
            _ => {}
        },
        _ => {}
    }
}

/// The app closes: an answer under way is let go of, with what it had said and what waited behind it kept, and a swarm's left to be
/// taken up as the app opens; and what was deleted is gone. Never as a phone puts the app out of sight, where the answer goes on.
pub fn shut(app: &mut App) {
    if app.held::<AiState>().is_some() {
        app.with(|ai: &mut AiState, _| ai.closes());
        apart::closes(app);
    }
    crews::settles(app);
}

/// The app is out of sight on a phone, or closing: what is half written to Ai is kept until it is back (B790).
/// Whether the disk took it.
pub fn keep_unsent(app: &mut App) -> bool {
    let Some(root) = app.folder.clone().filter(|_| app.held::<AiState>().is_some()) else { return true };
    app.with(|ai: &mut AiState, app| {
        // One with nothing said in it is kept nowhere, and is not there to be opened again.
        let id = ai.session().filter(|s| !s.turns.is_empty()).map(|s| s.id.clone());
        match ai.unsent.keep(&root, id.as_deref(), ai.draft.text(), ai.queue.untold()) {
            Ok(all) => {
                ai.unsent.kept(all);
                true
            }
            Err(why) => {
                app.note(format!("What you were writing to {} could not be kept: {why}", app.assistant()));
                false
            }
        }
    })
}

/// Whether anything is half written to Ai.
pub fn owes_unsent(app: &App) -> bool {
    app.held::<AiState>().is_some_and(|ai| !neue_core::kotlin::is_blank(ai.draft.text()))
}

/// A tool of the lesson under way that does `does`, for a test: only what the lesson has its tools write is its own.
pub fn in_a_lesson(app: &mut App, does: impl FnOnce(&App)) {
    review::works(app, &crate::tools::Caller::default());
    does(app);
    review::worked(app, &crate::tools::Caller::default());
}

/// The file at `at` in the app's folder comes from another device as a sync puts it there, for a test.
pub fn comes(app: &App, at: &str, now: &str) {
    let root = app.folder.as_ref().expect("a folder");
    let was = root.read(at).ok();
    let put = || root.write(at, now.as_bytes());
    app.meanwhile.comes(at, (was.as_deref(), Some(now.as_bytes())), put).expect("written");
}

/// `open(id)` and the panel with it: a conversation kept among Ai's, to be read and carried on; one that is there no more
/// leaves the one on screen.
pub fn open_kept(app: &mut App, id: &str) {
    if crate::GUESTS_ALONE {
        return;
    }
    app.with(|ai: &mut AiState, app| {
        if ai.may_leave(app)
            && let Some(session) = ai.newest(app, id)
        {
            ai.puts_on(app, session);
        }
    });
    set_open(app, true);
}

/// [`open_kept`], where the conversation came on screen.
///
/// # Errors
///
/// It did not, and why, in words: it is there no more, or an answer goes on in the one on screen.
pub(crate) fn opens_kept(app: &mut App, id: &str) -> Result<(), String> {
    let on = |ai: &AiState| ai.session().is_some_and(|s| s.id == id);
    let why = app.with(|ai: &mut AiState, app| {
        if on(ai) {
            None
        } else if ai.newest(app, id).is_none() {
            Some("That conversation is not here any more.".to_string())
        } else {
            let busy =
                || format!("{} is answering in another conversation. See this one once that is done.", app.assistant());
            (!ai.may_leave(app)).then(busy)
        }
    });
    if let Some(why) = why {
        return Err(why);
    }
    open_kept(app, id);
    if app.held::<AiState>().is_some_and(on) {
        Ok(())
    } else {
        Err("That conversation could not be opened.".to_string())
    }
}

impl AiState {
    /// Back from what is behind More: from a conversation to the rows, and from them to the conversation on screen.
    pub(super) fn back(&mut self) {
        if self.directory.preview.take().is_some() {
            // The rows stand again where the one read is among them.
            self.directory.list.to(self.directory.at.unwrap_or(0));
        } else {
            self.come_back();
            self.history_open = false;
            self.writes();
        }
    }

    /// The conversation being read put on screen, to be carried on.
    ///
    /// As it is now, and not as it was when the reading began: an answer or a scheduled run's report may have come since, and what
    /// is on screen is what its next message is kept with (B1295).
    fn open_previewed(&mut self, app: &mut App) {
        if !self.may_leave(app) {
            return;
        }
        let Some((id, Read::Here(_))) = self.directory.preview.take() else { return };
        if let Some(session) = self.newest(app, &id) {
            return self.puts_on(app, session);
        }
        // Deleted meanwhile, on another device say.
        app.note(directory::GONE);
        look(self, app);
    }

    fn puts_on(&mut self, app: &mut App, session: AiSession) {
        // Read again where it is: nothing leaves.
        if self.running() && self.session().is_some_and(|s| s.id == session.id) {
            self.history_open = false;
            return;
        }
        self.parts(app);
        self.problem = None;
        self.leaves_for(Some(&session.id));
        if !self.rejoins(app, &session.id) {
            self.show(Some(session));
        }
        self.come_back();
        self.history_open = false;
    }

    /// One of the panel's own boxes, `list`, moved by `pixels`; none for a box that is not its own.
    pub fn scrolls(&mut self, list: &str, pixels: f32) -> Option<bool> {
        Some(match list {
            talk::SCROLL => self.scrolled(pixels),
            directory::LIST => self.directory.list.scrolled(pixels),
            directory::READING => self.directory.turns.scrolled(pixels),
            _ => return None,
        })
    }

    /// The panel's conversation moved by `pixels` with a hand on it (`ChatFollow`): it is left where it is let go.
    pub fn scrolled(&mut self, pixels: f32) -> bool {
        let Some(Place::Row(row, into)) = self.place.get() else { return false };
        let by = pixels.round() as i32;
        if by == 0 || (by > 0 && self.at_end.get()) {
            return false;
        }
        self.scrolled_by_hand(false);
        self.place.set(Some(Place::Row(row, into + by)));
        true
    }

    /// After it is drawn: a reader let go of at its end is followed on from there.
    pub fn settled(&mut self) {
        if self.at_end.get() {
            self.scrolled_by_hand(true);
        }
    }

    /// Something for the box said to the run as the person's, for a test of the queue.
    pub fn waiting(&self) -> Vec<Queued> {
        self.queue.waiting().into_iter().map(|m| Queued { text: m.text }).collect()
    }
}

/// Whether any turn of the conversation on screen is an answer's.
pub fn answered(app: &App) -> bool {
    let session = app.held::<AiState>().and_then(AiState::session);
    session.is_some_and(|s| s.turns.iter().any(|turn| turn.role == Role::Assistant))
}
