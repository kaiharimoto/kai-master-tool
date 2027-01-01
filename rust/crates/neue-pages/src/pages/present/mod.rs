//! `06 Present` (`PresentPage.kt`): the library of presentations, or the one open in the editor.
//!
//! What it holds is [`Presentations`]'; this folder is how it is looked at and worked.

mod aloud;
mod ask;
mod asked;
mod bar;
mod canvas;
mod cards;
mod colour;
mod console;
pub(crate) mod devices;
mod editor;
mod export;
mod form;
mod library;
mod menus;
mod module;
mod new;
mod picture;
mod profile_slide;
mod props;
mod reasons;
mod recording;
mod review;
mod said;
mod scrub;
mod show;
mod sorter;
mod taken;
pub(crate) mod with_ai;
mod words;

use std::sync::Arc;

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::kotlin;
use neue_core::present::present_model::{Element, Fill, Presentation, Slide};
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node};
use neue_kit::text::Caret;

use crate::brought::{self, For};
use crate::desk::{Input, Outcome};
use crate::fingers::FingerPhase;
use crate::menus::Ask;
use crate::own_art;
use crate::parts::{self, Writing, Wrote};
use crate::present::holder::{Asks, Presentations};
use crate::present::service::Made;
use crate::present::{actions, archive, service};
use crate::shell::{App, Beside, Command, Drawn, Field, Page, PageId, Pointer, Room};
use editor::Editor;
pub(crate) use export::under_way as exporting;
pub(crate) use taken::follow as show_takes;

/// How a show is begun.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Start {
    /// The slide it opens at.
    pub at: usize,
    /// Whether each slide's time is kept.
    pub rehearse: bool,
    /// In a window of its own for a recorder, the notes on this one.
    pub recorder: bool,
}

/// The page.
#[derive(Default)]
pub(super) struct Present {
    /// What the library is searched for.
    query: String,
    /// The field that has the keys, the library's or the editor's.
    writing: Option<Writing>,
    editor: Editor,
    /// Whether it is the page on show.
    shown: bool,
    /// The hands on the slides of a show, and on the presenter's copy of them.
    hands: show::Hands,
    hand: console::Hand,
    ticks: show::Ticks,
    /// How far whoever listens has been told.
    told: aloud::Told,
}

/// What a picture is asked of the system's picker for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picks {
    /// A picture of its own on the slide.
    New,
    /// The slide's background.
    Background,
    /// Another for the one selected.
    Replace,
}

/// A picture kept with the presentations, by the name it is drawn by.
///
/// # Errors
///
/// It is none that can be read.
fn keep_picture(app: &mut App, bytes: &[u8]) -> Result<String, String> {
    let extension = own_art::kind(bytes).unwrap_or("png");
    app.with(|present: &mut Presentations, _| present.put_media(bytes.to_vec(), extension)).map(|(name, _)| name)
}

/// A picture asked for, to be put where `what` says once it comes.
fn ask_picture(app: &mut App, what: Picks, by: Ask) {
    let spot = spot(app, what);
    brought::ask(app, For::Slide(what, spot), by);
}

/// A presentation, the slide of it in view, and what is chosen on it where that is what the picture is for.
pub type Spot = (String, Option<String>, Vec<String>);

fn spot(app: &App, what: Picks) -> Option<Spot> {
    let present = app.held::<Presentations>()?;
    let chosen = if what == Picks::Replace { present.selection.clone() } else { Vec::new() };
    Some((present.open()?.id.clone(), present.slide().map(|slide| slide.id.clone()), chosen))
}

/// A talk's file, read.
pub(crate) fn talk(app: &mut App, bytes: &[u8]) {
    let bytes = bytes.to_vec();
    export::job(app, |present, _| service::import(present, bytes));
}

/// A file dropped on the page: a picture is put on the slide in view.
fn take(app: &mut App, name: &str, bytes: &[u8]) -> bool {
    if kotlin::lowercase(name).ends_with(&format!(".{}", archive::EXT)) {
        talk(app, bytes);
        return true;
    }
    if !editing(app) || !own_art::is_picture(bytes) {
        return false;
    }
    put(app, Picks::New, bytes);
    true
}

/// A picture chosen or pasted for the page, put where it was asked for. Whether that is there still: another slide is not it.
pub(crate) fn chosen(app: &mut App, what: Picks, at: Option<&Spot>, bytes: &[u8]) -> bool {
    let there = app.taking.is_some() && at.is_some() && spot(app, what).as_ref() == at;
    if there {
        put(app, what, bytes);
    }
    there
}

/// A picture chosen or pasted for whoever is thanked on the module's dialog. Whether they are there still.
pub(crate) fn thanked(app: &mut App, whom: (usize, usize), bytes: &[u8]) -> bool {
    module::thanked(app, whom, bytes)
}

fn put(app: &mut App, what: Picks, bytes: &[u8]) {
    if what == Picks::New {
        let extension = own_art::kind(bytes).unwrap_or("png");
        menus::with(app, |present| actions::insert_picture(present, bytes.to_vec(), extension));
        return;
    }
    match keep_picture(app, bytes) {
        Err(why) => app.note(why),
        Ok(name) => app.with(|present: &mut Presentations, _| match what {
            Picks::New => {}
            Picks::Background => actions::on_slide(present, "Background", None, |s| {
                let fill = Fill { media: Some(name.clone()), scrim: 0.35, ..Fill::solid("@bg") };
                Slide { background: Some(fill), ..s }
            }),
            Picks::Replace => {
                let ids = present.selection.clone();
                actions::on_elements(present, &ids, "Picture", None, |e| Element { media: Some(name.clone()), ..e });
            }
        }),
    }
}

/// Shows the presentation open.
fn present(app: &mut App, start: Start) {
    show::start(app, start);
}

/// An outline or a travel copy, from the system's picker.
fn import(app: &mut App) {
    app.asked.push(Ask::ChooseTalk);
}

/// A travel copy of `p`, for the person to keep.
fn travel(app: &mut App, p: &Arc<Presentation>) {
    export::job(app, |present, app| service::travel(app, present, p));
}

fn profile_slide(app: &mut App) {
    profile_slide::open(app);
}

/// What came of a job, once it is over. Whether anything did.
fn made(app: &mut App) -> bool {
    let busy = app.held::<Presentations>().is_some_and(|present| present.job.is_some());
    let made = app.with(|present: &mut Presentations, _| present.made.take());
    if !busy && app.dialog_is::<ask::Busy>() {
        app.shut::<ask::Busy>();
    }
    match made {
        None => return false,
        Some(Err(why)) => {
            app.with(|present: &mut Presentations, _| present.then_built = false);
            app.open_dialog(ask::Wrong(why));
        }
        Some(Ok(Made::New(p))) => {
            let (id, lacks) = (p.id.clone(), service::missing(&p));
            app.with(|present: &mut Presentations, _| {
                present.create(*p);
                if std::mem::take(&mut present.then_built) {
                    present.asks = Some(Asks::Build);
                }
            });
            app.shut::<new::New>();
            app.update_settings(|s| s.present.open = Some(id));
            if lacks > 0 {
                app.note(format!("{lacks} card pictures are missing. Use Check to attach them before recording."));
            }
        }
        Some(Ok(Made::Changed(from, next, label, said))) => {
            let same = |present: &Presentations| present.open().is_some_and(|open| Arc::ptr_eq(open, &from));
            let took = app.with(|present: &mut Presentations, _| {
                let same = same(present);
                if same {
                    present.commit(*next, label, None);
                }
                same
            });
            let changed = "The presentation changed meanwhile, so nothing was done to it. Try again.";
            if let Some(words) = if took { said } else { Some(changed.to_string()) } {
                app.note(words);
            }
        }
        Some(Ok(Made::Read(input))) => export::job(app, |present, app| service::imported(app, present, *input)),
        Some(Ok(Made::File(name, bytes))) => app.asked.push(Ask::KeepDocument { name, bytes, missing: 0 }),
    }
    true
}

impl Present {
    /// The field that has the keys lets go of them: what is said in it once it is done with is said now.
    fn let_go(&mut self, app: &mut App) -> bool {
        let Some(writing) = self.writing.take() else { return false };
        editor::put(app, &writing.name, writing.field.text(), true);
        app.with(|present: &mut Presentations, _| {
            if writing.name == sorter::NAMING {
                present.naming_section = None;
            }
            present.seal();
        });
        true
    }

    /// The keys put in the field called `name`, when it is one.
    fn write(&mut self, app: &App, name: &str) -> bool {
        let of = |present: &Presentations| editor::field(app, present, name);
        let field = match name {
            library::FIND => Some((self.query.clone(), false)),
            _ => app.held::<Presentations>().and_then(of),
        };
        self.writing = field.map(|(text, lines)| Writing::new(name, &text, lines));
        self.writing.is_some()
    }

    /// A key or words for the field that has the keys. Whether it took them.
    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => _ = self.let_go(app),
            Wrote::Changed => {
                let (name, text) = (writing.name.clone(), writing.field.text().to_string());
                if name == library::FIND {
                    self.query = text;
                } else if name.starts_with(form::PROP) {
                    editor::put(app, &name, &text, false);
                } else {
                    app.with(|present: &mut Presentations, _| editor::wrote(present, &name, &text));
                }
            }
        }
        true
    }
}

/// Whether a presentation is in the editor.
fn editing(app: &App) -> bool {
    app.held::<Presentations>().is_some_and(|present| present.open().is_some())
}

impl Page for Present {
    fn id(&self) -> PageId {
        PageId::Present
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let Some(present) = app.held::<Presentations>() else { return Node::space().with(Modifier::FillMaxSize) };
        let writing = self.writing.as_ref();
        match present.open() {
            Some(open) => editor::body(kit, (app, present, open), (&self.editor, writing), room),
            None => library::body(kit, app, present, room, (&self.query, writing)),
        }
    }

    fn over(&self, kit: &Kit, app: &App, window: (i32, i32)) -> Vec<Node> {
        if self.fills(app) { show::over(kit, app, window) } else { self.editor.over(kit, app) }
    }

    fn fills(&self, app: &App) -> bool {
        show::playing(app).is_some()
    }

    fn pointer(&self, app: &App) -> Pointer {
        show::pointer(app)
    }

    fn beside(&self, app: &App) -> Option<Beside> {
        show::beside(app)
    }

    fn beside_drawn(&self, kit: &Kit, app: &App, size: (i32, i32)) -> Node {
        show::stage(kit, app, size)
    }

    fn beside_input(&mut self, app: &mut App, input: Input<'_>, size: (i32, i32)) -> Outcome {
        if self.hands.input(app, input, size) { Outcome::done() } else { Outcome::default() }
    }

    fn beside_closed(&mut self, app: &mut App) {
        show::closed(app);
    }

    fn commands(&self, app: &App, _here: bool) -> Vec<Command> {
        let act = |label: &str, action| Command::action("Present", label, action);
        let does = |label: &str, does: fn(&mut App)| Command::new("Present", label, does);
        // Turned to first: a dialog opened now would be put away with the page it was opened over.
        let mut rows = vec![does("New deck profile", |app| {
            app.with(|present: &mut Presentations, _| present.asks = Some(Asks::New));
            app.go(PageId::Present, None);
        })];
        if !editing(app) {
            return rows;
        }
        rows.extend([
            act("Present from the start", DeskAction::PresentStart),
            act("Present from this slide", DeskAction::PresentFromHere),
            does("Rehearse timings", |app| present(app, Start { at: 0, rehearse: true, recorder: false })),
            act("New slide", DeskAction::SlideNew),
        ]);
        if app.settings().ai.enabled {
            let there = |asks| {
                move |app: &mut App| {
                    app.with(|present: &mut Presentations, _| present.asks = Some(asks));
                    app.go(PageId::Present, None);
                }
            };
            let words = format!("Build these slides with {}", app.assistant());
            rows.push(Command::new("Present", words, there(Asks::Build)));
            let words = format!("Restyle these slides with {}", app.assistant());
            rows.push(Command::new("Present", words, there(Asks::Restyle)));
        }
        rows
    }

    fn open(&mut self, app: &mut App, about: Option<&str>) {
        self.shown = true;
        app.taking = Some(take);
        app.with(|present: &mut Presentations, _| present.load());
        if let Some(deck) = about {
            new::open(app, Some(deck));
        }
    }

    fn close(&mut self, app: &mut App) {
        self.shown = false;
        app.taking = None;
        if self.fills(app) {
            show::stop(app);
        }
        self.let_go(app);
        self.editor.put_down(app);
        app.with(|present: &mut Presentations, _| {
            present.writing = None;
            present.flush();
        });
    }

    fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        if self.fills(app) {
            return None;
        }
        if let Some(writing) = &self.writing {
            return Some(writing.field.text());
        }
        app.held::<Presentations>()?.writing.as_ref()?;
        self.editor.writes()
    }

    fn edits(&mut self, app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        !self.fills(app) && parts::edits(&mut self.writing, change)
    }

    fn stands(&self, app: &App) -> Option<String> {
        let present = app.held::<Presentations>().filter(|present| present.writing.is_none())?;
        let [one] = &present.selection[..] else { return None };
        (editing(app) && self.writing.is_none()).then(|| format!("{}{one}", canvas::ITEM))
    }

    fn written(&self, app: &App) -> Option<(String, String, Caret)> {
        app.held::<Presentations>()?.writing.as_ref().filter(|_| self.writing.is_none() && !self.fills(app))?;
        self.editor.written()
    }

    fn typing<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.writing.as_ref().map(|w| w.name.as_str())
    }

    /// Words written on the slide: the slide stands over the soft keyboard (B1298).
    fn raised_for<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        let slide = || app.held::<Presentations>().is_some_and(|present| present.writing.is_some());
        self.typing(app).or_else(|| slide().then_some(canvas::CANVAS))
    }

    fn many_lines(&self) -> bool {
        self.writing.as_ref().is_some_and(Writing::many_lines)
    }

    fn scope(&self, app: &App, context: &mut DeskContext) {
        context.on_present = editing(app);
        context.presenting = self.fills(app);
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        // A show ends before anything under it is put away.
        flags.draft = self.fills(app);
        flags.focus = self.field(app).is_some();
        flags.selection =
            app.held::<Presentations>().is_some_and(|present| present.open().is_some() && editor::selected(present));
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        if what == Unwind::Draft {
            show::stop(app);
        } else if what == Unwind::Focus && !self.let_go(app) {
            app.with(|present: &mut Presentations, _| {
                present.writing = None;
                present.seal();
                self.editor.follow(present);
            });
        } else if what == Unwind::Selection {
            app.with(|present: &mut Presentations, _| editor::unselect(present));
        }
    }

    fn leaves(&mut self, app: &mut App) -> bool {
        let open = editing(app);
        if open {
            app.with(|present: &mut Presentations, _| present.close());
        }
        open
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        app.with(|present: &mut Presentations, _| present.fetch());
        aloud::follow(app, &mut self.told);
        if self.fills(app) {
            return self.let_go(app);
        }
        // A section begun is named at once.
        let naming = app.held::<Presentations>().is_some_and(|present| present.naming_section.is_some());
        let begun = naming && self.writing.is_none() && self.write(app, sorter::NAMING);
        let settled = editing(app) && self.editor.settle(app, drawn);
        let written = export::follow(app) | review::follow(app);
        made(app) | with_ai::asked(app) || begun || settled || written
    }

    fn wakes(&self, app: &App) -> Option<i64> {
        let saves = app.held::<Presentations>().and_then(Presentations::wakes);
        let own = if self.fills(app) { self.ticks.wakes(app) } else { self.editor.wakes() };
        [saves, own, export::wakes(app)].into_iter().flatten().min()
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        app.with(|present: &mut Presentations, _| present.tick(time));
        if matches!(input, Input::Tick) && (export::follow(app) | review::follow(app)) {
            return Outcome::done();
        }
        if self.fills(app) {
            let changed = match input {
                Input::Tick => self.ticks.tick(app),
                _ if show::beside(app).is_some() => self.hand.input(app, drawn, input),
                _ => self.hands.input(app, input, drawn.size),
            };
            return Outcome { redraw: changed, handled: changed, ..Outcome::default() };
        }
        let down = matches!(input, Input::Pressed(..))
            || matches!(input, Input::Finger(finger) if finger.phase == FingerPhase::Down);
        let let_go = down && self.let_go(app);
        // In a field a bracket is a letter, which the window types once nobody has taken its key.
        let steps = |app: &mut App| app.with(|present: &mut Presentations, app| Editor::steps(app, present, &input));
        if self.takes(app, &input)
            || editing(app) && (self.writing.is_none() && steps(app) || self.editor.input(app, drawn, input, time))
        {
            return Outcome::done();
        }
        Outcome { redraw: let_go, ..Outcome::default() }
    }

    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        if recording::menu(app, name) || Editor::menu(app, name, at) { Outcome::done() } else { Outcome::default() }
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        if self.fills(app) {
            return if recording::chose(app, name) || console::chose(app, drawn, name) {
                Outcome::done()
            } else {
                Outcome::default()
            };
        }
        // A press in a section's name while it is written is no leaving it, which would take the field away.
        if name == sorter::NAMING && self.writing.as_ref().is_some_and(|writing| writing.name == name) {
            return Outcome::done();
        }
        self.let_go(app);
        if self.write(app, name) {
            app.with(|present: &mut Presentations, _| present.writing = None);
            return Outcome::done();
        }
        if editing(app) {
            return if editor::chose(app, drawn, name) { Outcome::done() } else { Outcome::default() };
        }
        library::chose(app, drawn, name)
    }

    fn run(&mut self, app: &mut App, _drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        if self.fills(app) && show::run(app, action) {
            return Outcome::done();
        }
        // Undo is the builder's anywhere but here.
        let elsewhere = [DeskAction::Undo, DeskAction::Redo, DeskAction::RemoveSelected].contains(&action);
        if editing(app) && (self.shown || !elsewhere) && self.editor.run(app, action) {
            return Outcome::done();
        }
        Outcome::default()
    }
}
