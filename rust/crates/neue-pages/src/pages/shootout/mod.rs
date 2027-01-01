//! `09 Shootout` (`ShootoutPage.kt`): the deck, the builder's unless another is chosen, judged alone or against an opponent of
//! its web. A session shows a hand at a time, each chosen for what it would teach, and asks one question of it; the results
//! say what the answers make of every card, with its range. Everything it shows is [`crate::shootout`]'s, which works on a
//! thread of its own; what is here draws it and says what was pressed.
//!
//! While a session runs the page's head gives its room to the cards: the deck, Results, Trust and Stop stand in the window's
//! bar, or in a row of their own on a phone.

mod aloud;
mod axis;
mod charts;
mod hands;
mod patterns;
mod reading;
mod results;
mod setup;
mod teach;
mod trial;
mod trials;
mod trust;
mod versus;

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::shootout::bench::shootout_reasons as reasons;
use neue_core::shootout::bench::shootout_results::Behind;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::model::trial::{Answer, Stratum};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Kind, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::ai::interview;
use crate::builder::Form;
use crate::desk::{Input, Outcome};
use crate::fingers::{Finger, FingerPhase, LONG_PRESS_MS, SLOP_DP};
use crate::parts::{self, Writing, Wrote};
use crate::shell::{App, Bar, Claim, Command, Drawn, Field, Menu, Page, PageId, Room, Row, SWIPE, keys as chord};
use crate::shootout::versus::Phase;
use crate::shootout::{Mode, Shootouts, View};
use crate::webs::Webs;

const DECK: &str = "shootout:deck";
const OPPONENT: &str = "shootout:opponent";
const RESULTS: &str = "shootout:results";
const TRUST: &str = "shootout:trust";
const STOP: &str = "shootout:stop";
const LEAVE: &str = "shootout:leave";
/// What every field of the page is called, before what it is of.
const FIELD: &str = "shootout:in:";
/// The page's scrolling box, whichever of its views has one.
const BODY: &str = "scroll:shootout";
/// What is asked of a hand on a phone lying down, beside it.
const ASKS: &str = "scroll:shootout:asks:";
/// The hands of a phone lying down, drawn up where large letters leave them no room, by the same.
const HANDS_UP: &str = "scroll:shootout:hands:";

/// The page: what is being written on it, the finger answering a hand, and what is under the pointer.
#[derive(Default)]
pub(super) struct Shootout {
    /// It is the page on show.
    shown: bool,
    writing: Option<Writing>,
    swipe: Option<Swipe>,
    /// The answer the swipe under way would give.
    hint: Option<Answer>,
    /// The card under the pointer, by its name, and the pointer.
    over: Option<String>,
    at: Option<(f32, f32)>,
    /// What the results' own choices stand on: the view, and which reading of the results.
    on: Option<((View, Phase), u32)>,
    /// It came back to its setup, and has not asked since whether its deck is still the one read (B1080).
    asks: bool,
    /// How far whoever listens has been told.
    told: aloud::Told,
}

/// A finger on a hand to rate (`swipeToAnswer`).
struct Swipe {
    finger: i32,
    from: (f32, f32),
    began: i64,
    /// It went past the slop.
    left: bool,
    /// It rested first, so it reads a card and answers nothing.
    held: bool,
    /// The hands' box.
    size: (f32, f32),
}

impl Page for Shootout {
    fn id(&self) -> PageId {
        PageId::Shootout
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let Some(sheet) = Sheet::of(kit, app, self) else { return Node::space() };
        let s = sheet.s;
        let mut above = Vec::new();
        if !s.running() && parts::headed_under(kit, app, room, sheet.bar_room()) {
            above.push(parts::head(kit, &sheet.subtitle(), None, sheet.head_actions()));
        } else if s.running() && sheet.phone {
            above.push(sheet.session_row());
        }
        let taken: i32 = above.iter().map(|node| tall(node, room.width)).sum();
        let room = Room { height: (room.height - taken).max(0), ..room };
        let body = match s.view {
            View::Setup => sheet.setup(room),
            View::Trial => sheet.trial(room),
            View::Results => sheet.results(room),
            View::Exam => sheet.exam(),
            View::Versus => sheet.versus(room),
        };
        above.push(body.outside(vec![Modifier::FillMaxWidth]).weighted(1.0, true));
        Node::column(0, Bias::START, above).with(Modifier::FillMaxSize)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        let Some(sheet) = Sheet::of(kit, app, self) else { return Bar::Claim(Claim::default()) };
        if sheet.s.running() {
            let narrow = ((room.left + room.width) as f32 / kit.density) < NARROW;
            let items = move |_| {
                let mut row = vec![kit.label(&sheet.subtitle(), true).weighted(1.0, true)];
                row.extend(sheet.session_actions(narrow));
                Node::row(sheet.px(tokens().grid.gutter as f32), Bias::CENTER, row)
            };
            return Bar::Own { edge: None, items: Box::new(items), switches: true };
        }
        if parts::headed_under(kit, app, room, sheet.bar_room()) {
            return Bar::Claim(Claim::default());
        }
        Bar::Claim(Claim { subject: Some(sheet.subtitle()), actions: sheet.head_actions(), ..Claim::default() })
    }

    fn commands(&self, app: &App, here: bool) -> Vec<Command> {
        let act = |label: &str, action| Command::action("Shootout", label, action);
        let mut rows = vec![
            act("Begin a session, or carry on", DeskAction::ShootoutStart),
            act("The results, or back to the trials", DeskAction::ShootoutResults),
        ];
        let ai = &app.settings().ai;
        if ai.enabled {
            let trust = format!("Trust: how far {} is trusted on this matchup", app.assistant());
            rows.push(act(&trust, DeskAction::ShootoutTrust));
            rows.push(Command::new("Shootout", "Interview: write how you judge this matchup", |app: &mut App| {
                app.go(PageId::Shootout, None);
                interview::start(app);
            }));
        }
        if here && app.held::<Shootouts>().is_some_and(Shootouts::running) {
            rows.push(act("Stop the session, every answer kept", DeskAction::ShootoutStop));
        }
        rows
    }

    fn open(&mut self, app: &mut App, about: Option<&str>) {
        *self = Shootout { shown: true, ..Shootout::default() };
        app.scrolls.remove(BODY);
        app.with(|s: &mut Shootouts, app| {
            s.look(app);
            if about == Some(TRUST) {
                trust::open(s, app);
            }
        });
    }

    fn close(&mut self, _app: &mut App) {
        *self = Shootout::default();
    }

    fn typing<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.writing.as_ref().map(|w| w.name.as_str())
    }

    fn many_lines(&self) -> bool {
        self.writing.as_ref().is_some_and(Writing::many_lines)
    }

    fn edits(&mut self, _app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn scope(&self, _app: &App, context: &mut DeskContext) {
        context.on_shootout = true;
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        flags.focus = self.writing.is_some();
        // Its own steps back come before the chain's; with the keys in a field there are none.
        flags.siding = !flags.focus && app.held::<Shootouts>().is_some_and(back);
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        match what {
            Unwind::Focus => self.writing = None,
            Unwind::Siding => app.with(|s: &mut Shootouts, app| step_back(s, app)),
            _ => {}
        }
    }

    fn prepare(&mut self, app: &mut App) {
        self.follows(app);
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let changed = self.follows(app) | self.hover(app, drawn);
        aloud::follow(app, &mut self.told);
        changed
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, _time: i64) -> Outcome {
        match input {
            Input::Moved(x, y) => {
                self.at = Some((x, y));
                return Outcome { redraw: self.hover(app, drawn), ..Outcome::default() };
            }
            Input::Left => {
                self.at = None;
                return Outcome { redraw: self.hover(app, drawn), ..Outcome::default() };
            }
            Input::Finger(finger) => return self.finger(app, drawn, finger),
            Input::Pressed(..) if self.writing.take().is_some() => return Outcome::done(),
            Input::Key("z", true, false, false) if self.writing.is_none() => return changes_the_last(app),
            _ => {}
        }
        let Some(writing) = &mut self.writing else { return Outcome::default() };
        match writing.takes(&input) {
            Wrote::Nothing => return Outcome::default(),
            Wrote::Moved => {}
            Wrote::Done => {
                let name = self.writing.take().map(|w| w.name);
                if name.as_deref() == Some(teach::NOTE) {
                    app.with(|s: &mut Shootouts, _| s.send_note());
                }
            }
            Wrote::Changed => {
                let (name, said) = (writing.name.clone(), writing.field.text().to_string());
                app.with(|s: &mut Shootouts, _| match (&*name, &mut s.teach.note) {
                    (trial::WHY, _) => s.why_note(&said),
                    (teach::NOTE, Some(note)) => note.draft = said,
                    _ => {}
                });
                if let (Some(writing), Some(kept)) = (&mut self.writing, kept(app, &name)) {
                    writing.kept(kept);
                }
            }
        }
        Outcome::done()
    }

    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, _at: (f32, f32)) -> Outcome {
        // Only a finger opens one: a card held is read.
        let Some((_, id)) = hands::card_of(name) else { return Outcome::default() };
        app.with(|s: &mut Shootouts, _| s.reading = Some(id));
        Outcome::done()
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        self.writing = None;
        if name.starts_with(FIELD) {
            let kept = kept(app, name).unwrap_or_default();
            self.writing = Some(Writing::new(name, &kept, false));
        } else if let Some((tap, id)) = hands::card_of(name) {
            app.with(|s: &mut Shootouts, _| match tap {
                hands::Tap::Reads => {}
                hands::Tap::Marks => s.mark_deciding(id),
                hands::Tap::Chooses(left) => s.prefer(left),
            });
        } else if !(Shootout::head(app, drawn, name)
            || trial::chose(app, name)
            || setup::chose(app, drawn, name)
            || teach::chose(app, name)
            || reading::chose(app, name)
            || results::chose(app, drawn, name)
            || versus::chose(app, drawn, name))
        {
            return Outcome::default();
        }
        Outcome::done()
    }

    fn run(&mut self, app: &mut App, _drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        if action == DeskAction::Undo && self.shown {
            return changes_the_last(app);
        }
        let answer = ANSWERS.iter().position(|a| *a == action).and_then(|at| words::SCALE.get(at)).copied();
        if answer.is_none() && !KEYS.contains(&action) {
            return Outcome::default();
        }
        let shown = self.shown;
        let compares = shown && app.held::<Shootouts>().is_some_and(|s| s.view == View::Versus);
        if compares && versus::run(app, action, answer) {
            return Outcome::done();
        }
        if action == DeskAction::ShootoutTrust {
            // Turned to first where it is not on show: what turns to a page closes what is open over the last.
            if app.settings().ai.enabled && !shown {
                app.go(PageId::Shootout, Some(TRUST.to_string()));
            } else if app.dialog_is::<trust::Trust>() {
                app.close_dialog();
            } else if app.settings().ai.enabled {
                app.with(|s: &mut Shootouts, app| trust::open(s, app));
            }
            return Outcome::done();
        }
        app.with(|s: &mut Shootouts, app| keyed(s, app, action, answer));
        Outcome::done()
    }
}

/// Ctrl Z: the last answer opened to be changed, or the way to an older one said (B1726).
fn changes_the_last(app: &mut App) -> Outcome {
    if !trials::last(app) {
        app.note("No answer of this sitting to change. An older one: Results, a card's number, Change answer.");
    }
    Outcome::done()
}

/// The window's width, in dp, under which its bar says less (`narrow`).
const NARROW: f32 = 1500.0;
/// The page's width, in dp, under which its deck, its opponent, Results and Trust stand on the page and not in the bar.
const BAR_ROOM: f32 = 1060.0;
/// The same where Trust is there too, and Ai's face after it.
const BAR_ROOM_TEACHING: f32 = 1200.0;

const ANSWERS: [DeskAction; 5] = [
    DeskAction::ShootoutAnswer1,
    DeskAction::ShootoutAnswer2,
    DeskAction::ShootoutAnswer3,
    DeskAction::ShootoutAnswer4,
    DeskAction::ShootoutAnswer5,
];

/// The page's other actions.
const KEYS: [DeskAction; 14] = [
    DeskAction::ShootoutLeft,
    DeskAction::ShootoutRight,
    DeskAction::ShootoutStart,
    DeskAction::ShootoutStop,
    DeskAction::ShootoutResults,
    DeskAction::ShootoutAccept,
    DeskAction::ShootoutTrust,
    DeskAction::ShootoutDrawMine,
    DeskAction::ShootoutDrawTheirs,
    DeskAction::ShootoutTagBricked,
    DeskAction::ShootoutTagInterrupted,
    DeskAction::ShootoutTagOutResourced,
    DeskAction::ShootoutTagTheyBricked,
    DeskAction::ShootoutDeciding,
];

/// `runShootout`: the page's keys, and the same actions from the palette.
fn keyed(s: &mut Shootouts, app: &mut App, action: DeskAction, answer: Option<Answer>) {
    let running = s.running();
    // Nothing answers or marks the hand behind a note that has a phone's page.
    let still = matches!(action, DeskAction::ShootoutStop | DeskAction::ShootoutResults);
    if trial::note_alone(app, s) && !still {
        return;
    }
    let tag = |s: &mut Shootouts, tag: &str| {
        if running && (tag == reasons::BRICKED || s.stand.as_ref().is_some_and(|stand| !stand.alone())) {
            s.toggle_tag(tag);
        }
    };
    match action {
        // Enter is always a session of the person's own: a key never starts spending Ai's requests.
        DeskAction::ShootoutStart => {
            app.go(PageId::Shootout, None);
            if s.asking.is_some() {
                s.close_why(true);
            } else if !running {
                s.begin(app, Mode::Judge);
            }
        }
        DeskAction::ShootoutStop => s.stop(),
        DeskAction::ShootoutResults => {
            app.go(PageId::Shootout, None);
            // Nothing judged, nothing to show: the key does what the action it stands for would.
            if s.view == View::Results || s.judged() > 0 || running {
                s.toggle_results();
            }
        }
        DeskAction::ShootoutTagBricked => tag(s, reasons::BRICKED),
        DeskAction::ShootoutTagInterrupted => tag(s, reasons::INTERRUPTED),
        DeskAction::ShootoutTagOutResourced => tag(s, reasons::OUT_RESOURCED),
        DeskAction::ShootoutTagTheyBricked => tag(s, reasons::THEY_BRICKED),
        _ if !running => {}
        DeskAction::ShootoutDrawMine => s.draw(false),
        DeskAction::ShootoutDrawTheirs => s.draw(true),
        DeskAction::ShootoutDeciding => s.cycle_deciding(),
        DeskAction::ShootoutAccept if app.settings().ai.enabled => s.accept(),
        DeskAction::ShootoutLeft => s.prefer(true),
        DeskAction::ShootoutRight => s.prefer(false),
        _ => {
            if let Some(answer) = answer {
                s.answer(answer);
            }
        }
    }
}

/// Whether Esc or Back has a step of the page's own to take (`dismissShootout`).
fn back(s: &Shootouts) -> bool {
    let open = s.teach.note.is_some() || s.asking.is_some() || s.reading.is_some() || s.running();
    s.view == View::Versus || open || matches!(s.view, View::Results | View::Exam)
}

/// That step: the note put away, the question skipped, the card being read let go, the session stopped, then back to the setup.
fn step_back(s: &mut Shootouts, app: &mut App) {
    if s.view == View::Versus {
        if s.reading.is_some() {
            s.reading = None;
        } else if s.compares() {
            s.versus_stop();
        } else if s.versus.phase == Phase::Results {
            s.versus_setup(app);
        } else {
            s.leave_versus();
        }
    } else if s.teach.note.is_some() {
        s.teach.note = None;
    } else if s.asking.is_some() {
        s.close_why(false);
    } else if s.reading.is_some() {
        s.reading = None;
    } else if s.running() {
        s.stop();
    } else {
        s.view = View::Setup;
    }
}

/// What the field called `name` says; none while it is not there to be written in.
fn kept(app: &App, name: &str) -> Option<String> {
    let s = app.held::<Shootouts>()?;
    match name {
        trial::WHY => s.asking.as_ref().map(|asking| asking.note.clone()),
        teach::NOTE => s.teach.note.as_ref().filter(|_| s.view == View::Trial).map(|note| note.draft.clone()),
        _ => None,
    }
}

impl Shootout {
    /// What the page's head, or the bar's session, does.
    fn head(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
        match name {
            DECK => app.menu = deck_menu(app, drawn.under_choice(DECK)),
            OPPONENT => app.menu = opponent_menu(app, drawn.under_choice(OPPONENT)),
            trial::REASONS => app.menu = trial::reasons_menu(app, drawn.under_choice(trial::REASONS)),
            RESULTS => app.with(|s: &mut Shootouts, _| s.toggle_results()),
            TRUST => app.with(|s: &mut Shootouts, app| trust::open(s, app)),
            STOP => app.with(|s: &mut Shootouts, _| s.stop()),
            LEAVE => app.with(|s: &mut Shootouts, _| s.leave_versus()),
            _ => return false,
        }
        true
    }

    /// What was chosen elsewhere since: another deck in the builder, another view, a field that is gone. Whether anything was.
    fn follows(&mut self, app: &mut App) -> bool {
        let mut changed = app.with(|s: &mut Shootouts, app| s.follow_builder(app));
        let Some(s) = app.held::<Shootouts>() else { return changed };
        let (on, sets_up) = (((s.view, s.versus.phase), s.reads), s.on_setup());
        if self.on != Some(on) {
            if self.on.is_some_and(|was| was.0 != on.0) {
                app.scrolls.remove(BODY);
                self.asks = sets_up;
            }
            changed |= self.on.is_some();
            self.on = Some(on);
            app.with(|s: &mut Shootouts, _| (s.one, s.partners) = (None, false));
        }
        // Nothing is read under a session's feet, nor under the results it left: a deck opened in the builder meanwhile is asked
        // for on the way back to a setup, once nothing is under way there (`followAgain`).
        if app.held::<Shootouts>().is_some_and(|s| (self.asks || s.owes_look) && s.on_setup() && !s.busy()) {
            self.asks = false;
            app.with(|s: &mut Shootouts, app| s.look(app));
            changed = true;
        }
        if self.writing.as_ref().is_some_and(|w| kept(app, &w.name).is_none()) {
            self.writing = None;
            changed = true;
        }
        changed
    }

    /// The card under the pointer read, and the one it left let go. Whether what is read changed.
    fn hover(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        // Only a mouse moves without pressing, on a tablet as at a desk.
        let on = self.at.filter(|_| !app.covered());
        let on = on.and_then(|(x, y)| drawn.placed.pressed(x, y)).map(|(press, _)| press.name.clone());
        let on = on.filter(|name| hands::card_of(name).is_some());
        if on == self.over {
            return false;
        }
        let was = std::mem::replace(&mut self.over, on);
        let card = |name: &Option<String>| hands::card_of(name.as_ref()?).map(|(_, id)| id);
        let (was, on) = (card(&was), card(&self.over));
        app.with(|s: &mut Shootouts, _| {
            let read = s.reading;
            if was.is_some() && s.reading == was {
                s.reading = None;
            }
            s.reading = on.or(s.reading);
            s.reading != read
        })
    }

    /// `swipeToAnswer`: right a win, left a loss, long the clear one, up a coin flip; the answer it would give said while it
    /// moves. A finger that rested first was reading a card, and its drift after answers nothing.
    fn finger(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger) -> Outcome {
        let at = (finger.x, finger.y);
        match finger.phase {
            FingerPhase::Down => {
                let written = self.writing.take().is_some();
                let hands = drawn.placed.targets(SWIPE);
                let on = hands.iter().find(|(_, r)| (r[0]..r[2]).contains(&at.0) && (r[1]..r[3]).contains(&at.1));
                if let (Some((_, r)), None) = (on, &self.swipe) {
                    let size = (r[2] - r[0], r[3] - r[1]);
                    let began = finger.time;
                    self.swipe = Some(Swipe { finger: finger.id, from: at, began, left: false, held: false, size });
                }
                return if written { Outcome::done() } else { Outcome::default() };
            }
            FingerPhase::Cancelled => self.swipe = None,
            FingerPhase::Moved | FingerPhase::Up => {
                let Some(swipe) = self.swipe.as_mut().filter(|swipe| swipe.finger == finger.id) else {
                    return Outcome::default();
                };
                swipe.held |= !swipe.left && finger.time - swipe.began >= LONG_PRESS_MS;
                let gone = (at.0 - swipe.from.0, at.1 - swipe.from.1);
                swipe.left |= gone.0.hypot(gone.1) > SLOP_DP * drawn.density;
                let said = if swipe.held { None } else { words::swipe(gone.0 / swipe.size.0, gone.1 / swipe.size.1) };
                // Up draws the hands up where they are more than the window has room for, and answers nothing.
                let said = said.filter(|of| *of != Answer::CoinFlip || drawn.placed.targets(HANDS_UP).is_empty());
                if finger.phase == FingerPhase::Moved {
                    let redraw = self.hint != said;
                    self.hint = said;
                    return Outcome { redraw, handled: true, ..Outcome::default() };
                }
                self.swipe = None;
                if let Some(answer) = said {
                    app.with(|s: &mut Shootouts, _| match s.view {
                        View::Versus => s.versus_answer(answer),
                        _ => s.answer(answer),
                    });
                }
            }
        }
        self.hint = None;
        Outcome::done()
    }
}

/// The hands behind a number listed over the page, the chooser of a card's substitute, and the results offered to the deck's
/// guide: for a picture of each.
pub fn list_hands(app: &mut App, behind: Behind) {
    results::list(app, behind);
}

/// See [`list_hands`].
pub fn choose_substitute(app: &mut App) {
    app.open_dialog(versus::Chooser::default());
}

/// See [`list_hands`].
pub fn offer_write_up(app: &mut App) {
    app.with(|s: &mut Shootouts, app| reading::WriteUp::offer(s, app));
}

/// The library's decks; the builder's own is followed, not fixed.
fn deck_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let s = app.held::<Shootouts>()?;
    let chosen = s.deck_named(app).map(String::from);
    let row = |(id, name): &(String, String)| {
        let own = id.clone();
        let does = move |app: &mut App| {
            let follows = app.builder.deck_id.as_ref() == Some(&own);
            let id = (!follows).then(|| own.clone());
            app.with(|s: &mut Shootouts, app| s.choose_deck(app, id));
        };
        Row::new(id, name, does).chosen(chosen.as_ref() == Some(id))
    };
    Some(Menu::new("shootoutdeck", at, s.decks.iter().map(row).collect()))
}

/// The deck alone, or one of its web's.
fn opponent_menu(app: &App, at: (f32, f32)) -> Option<Menu> {
    let s = app.held::<Shootouts>()?;
    let row = |id: Option<&str>, words: String| {
        let own = id.map(String::from);
        let does = move |app: &mut App| app.with(|s: &mut Shootouts, app| s.choose_opponent(app, own.clone()));
        Row::new(id.unwrap_or("alone"), words, does).chosen(s.opponent_id.as_deref() == id)
    };
    let mut rows = vec![row(None, "The deck alone".to_string())];
    rows.extend(s.opponents.iter().map(|(id, name)| row(Some(id), format!("Against {name}"))));
    Some(Menu::new("shootoutopponent", at, rows))
}

/// A word on its own, the one to press, and one that opens or goes.
const PLAIN: ActionStyle = ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };
const PRIMARY: ActionStyle = ActionStyle { primary: true, ..PLAIN };
const OPENS: ActionStyle = ActionStyle { opens: true, ..PLAIN };
const GOES: ActionStyle = ActionStyle { goes: true, ..PLAIN };

/// What a row that has something for a situation has for `stratum`.
fn of<T>(rows: &[(Stratum, T)], stratum: Stratum) -> Option<&T> {
    rows.iter().find(|(s, _)| *s == stratum).map(|(_, what)| what)
}

/// `"%.0f"` and `roundToInt`, for a number never below nothing.
fn nought(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// How tall `node` is in `width` pixels.
fn tall(node: &Node, width: i32) -> i32 {
    measure(node, Constraints::up_to(width, INFINITY)).bounds.height
}

/// The page being drawn.
#[derive(Clone, Copy)]
struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    page: &'a Shootout,
    s: &'a Shootouts,
    phone: bool,
    touch: bool,
    /// Whether Ai is on, and its name.
    ai: bool,
    name: &'a str,
}

impl<'a> Sheet<'a> {
    fn of(kit: &'a Kit, app: &'a App, page: &'a Shootout) -> Option<Self> {
        let form = app.builder.form;
        let ai = &app.settings().ai;
        let s = app.held::<Shootouts>()?;
        Some(Sheet {
            kit,
            app,
            page,
            s,
            phone: form.phone(),
            touch: form.touch(),
            ai: ai.enabled,
            name: app.assistant(),
        })
    }

    /// A phone lying down, where what is asked of a hand stands beside it.
    fn lying(&self) -> bool {
        self.app.builder.form == Form::Phone { tall: false }
    }

    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    /// Parts one under another, `gap` dp apart.
    fn column(&self, gap: f32, parts: Vec<Node>) -> Node {
        Node::column(self.px(gap), Bias::START, parts)
    }

    /// The same, no wider than `most` dp.
    fn held(&self, most: f32, gap: f32, parts: Vec<Node>) -> Node {
        self.column(gap, parts).outside(vec![Modifier::WidthIn(0, self.px(most))])
    }

    /// Side by side, in the middle of their line.
    fn row(&self, gap: f32, parts: Vec<Node>) -> Node {
        Node::row(self.px(gap), Bias::CENTER, parts)
    }

    /// Words that wrap (`FlowRow`), `gaps` dp apart, each at the top of its line.
    fn flow(&self, gaps: (f32, f32), parts: Vec<Node>) -> Node {
        let mut flow = Node::flow(self.px(gaps.0), Along::Start, self.px(gaps.1), parts);
        if let Kind::Flow { across, .. } = &mut flow.kind {
            *across = Bias::START;
        }
        flow
    }

    /// The same, each in the middle of its line.
    fn flow_middle(&self, gaps: (f32, f32), parts: Vec<Node>) -> Node {
        Node::flow(self.px(gaps.0), Along::Start, self.px(gaps.1), parts)
    }

    fn words(&self, words: &str) -> Node {
        self.kit.words(words, false, false)
    }

    fn quiet(&self, words: &str) -> Node {
        self.kit.words(words, false, true)
    }

    /// Words on `lines` lines at most.
    fn lines(&self, words: &str, quiet: bool, lines: usize) -> Node {
        let colour = if quiet { self.kit.colors.quiet } else { self.kit.colors.ink };
        self.kit.nu_text(words, Role::Text, colour, Some(lines), TextAlign::Left)
    }

    /// Words in Medium, on `lines` lines at most.
    fn medium(&self, words: &str, lines: Option<usize>) -> Node {
        self.kit.nu_text(words, Role::TextMedium, self.kit.colors.ink, lines, TextAlign::Left)
    }

    /// A title on `lines` lines at most.
    fn title(&self, words: &str, lines: usize) -> Node {
        self.kit.nu_text(words, Role::Title, self.kit.colors.ink, Some(lines), TextAlign::Left).is(Is::a(What::Heading))
    }

    /// An action called `name`.
    fn act(&self, words: &str, style: ActionStyle, name: impl Into<String>) -> Node {
        self.kit.action(words, style).pressing(Press::new(name))
    }

    /// The same, not to be pressed while `off`, for `reason`.
    fn act_unless(&self, words: &str, style: ActionStyle, name: &str, off: bool, reason: Option<&str>) -> Node {
        let style = ActionStyle { disabled: off, ..style };
        self.kit.action(words, style).pressing(Press::new(name).unless(off, reason))
    }

    /// With its words at the edge.
    fn flush(&self, node: Node) -> Node {
        node.outside(vec![self.kit.flush_start()])
    }

    /// `Choice.menu`: the value of `what`, the rest a press away.
    fn choice_menu(&self, value: &str, name: &str, what: &str, size: Modifier) -> Node {
        let press = Press::new(name).caption(format!("Choose the {what}"));
        let says = Modifier::Describes(what.to_string());
        self.kit.choice_menu(value).outside(vec![size, says, Modifier::Press(press)])
    }

    /// `Choice.row`: every option in its place, each called `prefix` and its place.
    fn choice_row(&self, chosen: usize, options: &[&str], prefix: &str) -> Node {
        let one = |(i, words): (usize, &&str)| {
            self.kit.chosen_word(words, i == chosen, i == chosen).pressing(Press::new(format!("{prefix}{i}")))
        };
        self.kit.across(0, options.iter().enumerate().map(one).collect())
    }

    /// A key's name, where there are keys.
    fn cap(&self, words: &str) -> Option<Node> {
        (!self.phone && self.kit.has_keys()).then(|| self.kit.keys(words))
    }

    fn key(&self, action: DeskAction) -> Option<Node> {
        self.cap(&chord(action)?)
    }

    /// An action and its key.
    fn keyed(&self, action: Node, key: Option<Node>) -> Node {
        self.row(6.0, std::iter::once(action).chain(key).collect())
    }

    /// A field called `name`, on a line of its own.
    fn field(&self, name: &str, placeholder: &str) -> Node {
        let kept = kept(self.app, name).unwrap_or_default();
        let (said, caret) = parts::written(self.page.writing.as_ref(), name, &kept);
        let field = self.kit.field_typed(said, None, placeholder, caret, None);
        field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]).named(name)
    }

    /// A card's name; its passcode where the pool has none.
    fn card(&self, id: i32) -> String {
        card_name(self.app, id).unwrap_or_else(|| id.to_string())
    }

    /// The same, a passcode said as one.
    fn numbered(&self, id: i32) -> String {
        card_name(self.app, id).unwrap_or_else(|| format!("#{id}"))
    }

    fn alone(&self) -> bool {
        self.s.stand.as_ref().is_none_or(crate::shootout::Stand::alone)
    }

    /// Who the hands are against, or that they are against nobody.
    fn against(&self) -> String {
        let name = self.s.opponent_name().map(|name| self.called(self.s.opponent_id.as_deref(), name));
        name.map_or_else(|| "The deck alone".to_string(), |name| format!("Against {name}"))
    }

    /// The deck `id` as it is called now, or as it was when it was read: a session goes on with what it was read for, and it may be given
    /// another name meanwhile.
    fn called(&self, id: Option<&str>, read: &str) -> String {
        let deck = id.and_then(|id| self.app.held::<Webs>()?.deck(id));
        deck.map_or_else(|| read.to_string(), |deck| deck.entry.named())
    }

    /// The deck, the target and the hands judged.
    fn subtitle(&self) -> String {
        let deck = self.called(self.s.read_deck(), &self.s.deck_name);
        let deck = if neue_core::kotlin::is_blank(&deck) { "No deck" } else { &deck };
        format!("{deck} · {} · {} judged", self.against(), words::hands(self.s.judged()))
    }

    /// A view that scrolls: its parts, `gap` dp apart, in the page's margins.
    fn scrolls(&self, gap: f32, parts: Vec<Node>) -> Node {
        let (across, down) = (self.px(if self.phone { 16.0 } else { 32.0 }), self.px(24.0));
        self.column(gap, parts)
            .with(Modifier::Padding(across, down, across, down))
            .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(BODY))])
            .named(BODY)
    }

    /// `Working`, in the page's corner.
    fn working(&self, words: &str) -> Node {
        let pad = self.px(32.0);
        self.kit.working(words, None).outside(vec![Modifier::Padding(pad, pad, pad, pad)])
    }

    /// Whether the steps that teach Ai are offered, and Trust with them.
    fn teaches(&self) -> bool {
        self.ai && self.s.teach_shown()
    }

    /// `barRoom(h)`.
    fn bar_room(&self) -> f32 {
        if self.teaches() { BAR_ROOM_TEACHING } else { BAR_ROOM }
    }

    /// `HeaderActions`: the deck and the opponent, then Results and Trust with their keys.
    fn head_actions(&self) -> Vec<Node> {
        let s = self.s;
        let mut row = Vec::new();
        if !s.decks.is_empty() {
            let chosen = s.deck_named(self.app).and_then(|id| s.decks.iter().find(|(own, _)| own == id));
            let value = chosen.map_or("Choose a deck", |(_, name)| name);
            row.push(self.choice_menu(value, DECK, "deck", Modifier::Width(self.px(220.0))));
        }
        if s.stand.is_some() || !s.opponents.is_empty() {
            let value = s.opponent_id.as_ref().map_or_else(
                || "The deck alone".to_string(),
                |id| format!("Against {}", s.opponents.iter().find(|(own, _)| own == id).map_or("?", |(_, name)| name)),
            );
            row.push(self.choice_menu(&value, OPPONENT, "opponent", Modifier::Width(self.px(240.0))));
        }
        // Card against card has results and a stop of its own: the head only leads back.
        if s.view == View::Versus {
            row.push(self.act("Shootout", PLAIN, LEAVE));
            return row;
        }
        let shows = s.view == View::Results;
        let off = s.stand.is_none() || !shows && s.judged() == 0;
        let why = s.problem.as_deref().unwrap_or("Judge a few hands first");
        let results = self.act_unless(if shows { "Setup" } else { "Results" }, PLAIN, RESULTS, off, Some(why));
        row.push(self.keyed(results, self.key(DeskAction::ShootoutResults)));
        if self.teaches() {
            let trust = self.act_unless("Trust", OPENS, TRUST, s.stand.is_none(), s.problem.as_deref());
            row.push(self.keyed(trust, self.key(DeskAction::ShootoutTrust)));
        }
        row
    }

    /// `SessionActions`: Results, Trust and Stop, while a session runs.
    fn session_actions(&self, short: bool) -> Vec<Node> {
        let mut row = vec![self.keyed(self.act("Results", PLAIN, RESULTS), self.key(DeskAction::ShootoutResults))];
        if self.teaches() {
            row.push(self.keyed(self.act("Trust", OPENS, TRUST), self.key(DeskAction::ShootoutTrust)));
        }
        if !self.phone {
            let gutter = self.px(tokens().grid.gutter as f32);
            row.push(Node::space().with(Modifier::WidthIn(gutter, INFINITY)));
        }
        row.push(self.keyed(self.act(if short { "Stop" } else { "Stop the session" }, PLAIN, STOP), self.cap("Esc")));
        row
    }

    /// `PhoneSessionRow`: the same under a phone's bar.
    fn session_row(&self) -> Node {
        let mut row = vec![self.kit.label(&self.against(), true).weighted(1.0, true)];
        row.extend(self.session_actions(true));
        let across = self.px(12.0);
        self.row(4.0, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(self.px(44.0)),
            Modifier::Padding(across, 0, across, 0),
        ])
    }
}

fn card_name(app: &App, id: i32) -> Option<String> {
    app.builder.cards.by_id(neue_core::model::card::CardId(id)).map(|card| card.name.clone())
}
