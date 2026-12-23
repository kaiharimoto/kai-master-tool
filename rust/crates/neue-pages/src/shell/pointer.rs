//! The hands over the window's own chrome (`WindowPointer.kt`, and every `muClickable` there is): what is pressed is
//! chosen as the press comes up on it, a list is scrolled by the wheel or a finger, the index comes out as the pointer
//! reaches for the edge, and the cursor says what a press would do. What none of it takes is the page's.

use neue_core::input::cursor_target::CursorTarget;
use neue_core::input::desk_touch;
use neue_core::input::two_finger;
use neue_core::layout::edge_reveal::{self, Bars, Revealed};
use neue_kit::tokens::tokens;

use super::app::App;
use super::commands;
use super::keys::choose_command;
use super::page::{Drawn, PageId};
use super::{
    After, FULL, GRIP, Grip, HELP, MENU, MORE, PIN, PLACE, SEARCH, Shell, THEME, UPDATE, VEIL, WORK, notes, palette,
    turn,
};
use crate::cursor::{self, Caption};
use crate::desk::{Button, Input, Outcome, Wheel};
use crate::fingers::{Finger, FingerPhase, LONG_PRESS_MS, SLOP_DP};
use neue_core::input::desk_shortcuts::DeskAction;

/// What a scrolling box the window moves is called.
const SCROLL: &str = "scroll:";
/// One that runs across the page and not down it.
const ACROSS: &str = "scroll:across:";

/// A box in which a finger that strays from what it came down on is the page's, and not only the thing's it left.
pub const SWIPE: &str = "swipe:";

/// What the hands are doing to the window, and where they are.
#[derive(Default)]
pub(super) struct Hands {
    /// Where the pointer is, while it is over the window.
    pointer: Option<(f32, f32)>,
    /// What the pointer is told of the chrome it is over.
    caption: Option<Caption>,
    /// The press on the window's chrome, until it comes up.
    down: Option<Down>,
    /// Whether a press is the page's: everything is, until it comes up.
    page: bool,
    /// The list under a finger that is the page's, which takes it once it runs along it.
    list: Option<Run>,
    /// Fingers on the glass, and the tap they may be making together.
    on: Vec<i32>,
    tap: Tap,
    /// The part of a dialog that is held ([`super::GRIP`]), by its name, until every hand has let go.
    grip: Option<String>,
    /// What was last chosen, for a window's log.
    chose: Option<String>,
    /// Pixels a dp, as the window was last drawn.
    pub(super) density: f32,
}

/// A press on the chrome.
struct Down {
    /// What it is on; empty for what is only in the way.
    name: String,
    /// The finger, if it is one, and the list it may run along.
    run: Option<Run>,
    /// What opens a menu under a finger held still: its name, and when it does.
    menu: Option<(String, i64)>,
}

/// A finger that may run along a list.
#[derive(Clone)]
struct Run {
    finger: i32,
    /// The scrolling box it is over, if it is over one.
    list: Option<String>,
    from: (f32, f32),
    last: (f32, f32),
    running: bool,
    /// It went too far to be a tap.
    strayed: bool,
}

/// Fingers tapped together (`MultiTap`): each one's down and up, and how far the furthest went.
#[derive(Default)]
struct Tap {
    downs: Vec<(i32, i64, (f32, f32))>,
    ups: Vec<(i32, i64)>,
    travel: f32,
}

impl Shell {
    /// What the pointer is told now: of the window's chrome, or by the page's own hands.
    pub fn caption<'a>(&'a self, app: &'a App) -> Option<&'a Caption> {
        self.hands.caption.as_ref().or(app.desk.caption.as_ref())
    }

    /// Where the pointer is, while it is over the window.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.hands.pointer
    }

    /// Whether a button is held, for the triangle drawn hollow.
    pub fn holding(&self, app: &App) -> bool {
        self.hands.down.is_some() || app.desk.holding()
    }

    pub(super) fn moved(&mut self, app: &mut App, drawn: &Drawn<'_>, at: (f32, f32), time: i64) -> Outcome {
        self.hands.pointer = Some(at);
        let mut outcome = Outcome { redraw: self.reach(app, drawn), ..Outcome::default() };
        if self.hands.page {
            outcome.with(self.shown_mut().input(app, drawn, Input::Moved(at.0, at.1), time));
            return outcome;
        }
        if self.hands.grip.is_some() {
            outcome.with(self.grip(app, drawn, |to| Grip::Moved(0, to(at))));
            return outcome;
        }
        if self.hands.down.is_some() {
            outcome.handled = true;
            return outcome;
        }
        outcome.redraw |= self.point(app, drawn);
        let over = drawn.placed.pressed(at.0, at.1).map(|(press, _)| press);
        if let Some(row) = over.and_then(|press| press.name.strip_prefix(palette::ROW)?.parse::<usize>().ok())
            && let Some(open) = &mut app.palette
            && open.at != row
        {
            open.at = row;
            outcome.redraw = true;
        }
        let mine = over.is_some_and(|press| press.holds() || press.name.starts_with("shell:"));
        let input = if mine || app.overlaid() { Input::Left } else { Input::Moved(at.0, at.1) };
        outcome.with(self.shown_mut().input(app, drawn, input, time));
        outcome
    }

    pub(super) fn left(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> Outcome {
        self.hands.pointer = None;
        let mut outcome = Outcome { redraw: self.reach(app, drawn), ..Outcome::default() };
        outcome.redraw |= self.hands.caption.take().is_some();
        outcome.with(self.shown_mut().input(app, drawn, Input::Left, time));
        outcome
    }

    /// The bars the pointer reaches for (`EdgeReveal.next`): on a desk alone, the index at the left edge. Whether one came
    /// out or went.
    fn reach(&mut self, app: &App, drawn: &Drawn<'_>) -> bool {
        self.hands.density = drawn.density;
        let grid = tokens().grid;
        let before = self.index_out(app);
        self.revealed = if app.builder.form.touch() {
            Revealed::NONE
        } else {
            let bars = Bars {
                height: drawn.size.1 as f32,
                rail_width: grid.rail as f32 * drawn.density,
                top_height: 0.0,
                bottom_height: 0.0,
            };
            let at = self.hands.pointer;
            let suppress = app.builder.carry.is_some() || app.menu.is_some();
            let next =
                edge_reveal::next(self.revealed, (at.map(|p| p.0), at.map(|p| p.1)), bars, false, false, suppress);
            // The builder has no footer since 1.0.9: nothing comes up from the bottom.
            Revealed { bottom: false, ..next }
        };
        before != self.index_out(app)
    }

    /// The caption of what the pointer rests on. Whether it changed.
    fn point(&mut self, app: &App, drawn: &Drawn<'_>) -> bool {
        let at = self.hands.pointer.filter(|_| app.builder.carry.is_none() && !app.builder.form.touch());
        let next = at.and_then(|at| {
            let (press, bounds) = drawn.placed.pressed(at.0, at.1)?;
            let target: CursorTarget = cursor::press_target(press, bounds);
            let hook = (press.name.as_str(), Some(&target));
            cursor::caption(self.hands.caption.as_ref(), hook, press.tip.as_deref(), at, drawn.density)
        });
        let changed = next != self.hands.caption;
        self.hands.caption = next;
        changed
    }

    /// The same after the window was laid out under a pointer that did not move.
    pub(super) fn rest(&mut self, app: &App, drawn: &Drawn<'_>) -> bool {
        self.hands.density = drawn.density;
        !self.hands.page && self.hands.down.is_none() && self.point(app, drawn)
    }

    pub(super) fn pressed(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (at, button, shift): ((f32, f32), Button, bool),
        time: i64,
    ) -> Outcome {
        self.hands.pointer = Some(at);
        let folded = self.press_outside(app, drawn, at);
        let mut outcome = Outcome { redraw: folded, ..Outcome::default() };
        let found = drawn.placed.pressed(at.0, at.1).map(|(press, _)| press);
        let Some(press) = found else {
            self.hands.page = true;
            outcome.with(self.shown_mut().input(app, drawn, Input::Pressed(at.0, at.1, button, shift), time));
            return outcome;
        };
        outcome.handled = true;
        if press.name == VEIL && app.menu.take().is_some() {
            // The press that closes a menu is spent on it.
            outcome.redraw = true;
        } else if button == Button::Secondary {
            if let Some(name) = menu_at(app, drawn, at) {
                outcome.with(self.shown_mut().menu(app, drawn, &name, at));
            }
        } else if button == Button::Primary && press.name.starts_with(GRIP) {
            self.hands.grip = Some(press.name.clone());
            outcome.with(self.grip(app, drawn, |to| Grip::Down(0, to(at))));
        } else if button == Button::Primary && !press.off {
            self.hands.down = Some(Down { name: press.name.clone(), run: None, menu: None });
        }
        outcome
    }

    /// The index held out folds at a press outside it and the bar. Whether it did.
    fn press_outside(&mut self, app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> bool {
        let grid = tokens().grid;
        let outside = at.0 > grid.rail as f32 * drawn.density && at.1 > grid.bar as f32 * drawn.density;
        let fold = self.held && outside && !app.builder.form.touch();
        if fold {
            self.held = false;
        }
        fold
    }

    pub(super) fn released(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (at, button): ((f32, f32), Button),
        time: i64,
    ) -> Outcome {
        self.hands.pointer = Some(at);
        if std::mem::take(&mut self.hands.page) {
            return self.shown_mut().input(app, drawn, Input::Released(at.0, at.1, button), time);
        }
        if button == Button::Primary && self.hands.grip.is_some() {
            let outcome = self.grip(app, drawn, |_| Grip::Up(0));
            self.hands.grip = None;
            return outcome;
        }
        let Some(down) = self.hands.down.take_if(|_| button == Button::Primary) else { return Outcome::default() };
        let over = drawn.placed.pressed(at.0, at.1).is_some_and(|(press, _)| press.name == down.name);
        if down.name.is_empty() || !over {
            return Outcome::taken();
        }
        self.choose(app, drawn, &down.name)
    }

    /// The wheel: the list under the pointer, else the page's own.
    pub(super) fn wheel(&mut self, app: &mut App, drawn: &Drawn<'_>, wheel: Wheel, time: i64) -> Outcome {
        let over = self.hands.pointer.and_then(|at| Some((at, drawn.placed.pressed(at.0, at.1)?.0)));
        if let Some((at, press)) = over.filter(|(_, press)| press.name.starts_with(GRIP)) {
            let held = self.hands.grip.replace(press.name.clone());
            let outcome = self.grip(app, drawn, |to| Grip::Wheel(to(at), wheel.notches));
            self.hands.grip = held;
            return outcome;
        }
        let list = self.hands.pointer.and_then(|at| list_at(app, drawn, at));
        if let Some(list) = list {
            let tall = drawn.placed.targets(&list).first().map_or(0.0, |(_, r)| r[3] - r[1]);
            // With Shift a turn goes across, which a list down the page takes as nothing, and without it the other way.
            let along = wheel.shift == list.starts_with(ACROSS);
            let pixels = if along { wheel.pixels(tall.round() as i32, drawn.density) } else { 0.0 };
            return Outcome { redraw: scroll(app, drawn, &list, pixels), ..Outcome::taken() };
        }
        if app.overlaid() {
            return Outcome::taken();
        }
        self.shown_mut().input(app, drawn, Input::Wheel(wheel), time)
    }

    /// One finger's event.
    pub(super) fn finger(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger, time: i64) -> Outcome {
        self.hands.density = drawn.density;
        let at = (finger.x, finger.y);
        let slop = SLOP_DP * drawn.density;
        let mut outcome = Outcome::default();
        if let Some(outcome) = self.gripping(app, drawn, finger) {
            return outcome;
        }
        match finger.phase {
            FingerPhase::Down => {
                if self.hands.on.is_empty() {
                    self.hands.tap = Tap::default();
                }
                self.hands.on.push(finger.id);
                self.hands.tap.downs.push((finger.id, finger.time, at));
                if self.hands.on.len() == 1 {
                    outcome = self.touch(app, drawn, finger, time);
                    if !self.hands.page {
                        return outcome;
                    }
                } else {
                    // A second finger: what the first was on is not tapped, and no list runs.
                    self.hands.list = None;
                    if self.hands.down.take().is_some() {
                        self.hands.down = Some(Down { name: String::new(), run: None, menu: None });
                    }
                }
            }
            FingerPhase::Moved => {
                if let Some((_, _, from)) = self.hands.tap.downs.iter().find(|(id, ..)| *id == finger.id) {
                    self.hands.tap.travel = self.hands.tap.travel.max((from.0 - at.0).hypot(from.1 - at.1));
                }
                self.swipes(app, drawn, finger, slop, time, &mut outcome);
                if self.run_along(app, drawn, finger, slop, time, &mut outcome) {
                    return outcome;
                }
            }
            FingerPhase::Up => {
                self.hands.on.retain(|id| *id != finger.id);
                if self.hands.tap.downs.iter().any(|(id, ..)| *id == finger.id) {
                    self.hands.tap.ups.push((finger.id, finger.time));
                }
            }
            FingerPhase::Cancelled => {
                self.hands.on = Vec::new();
                self.hands.down = None;
                self.hands.list = None;
                self.hands.tap = Tap::default();
            }
        }
        if self.hands.page {
            outcome.with(self.shown_mut().input(app, drawn, Input::Finger(finger), time));
        }
        if finger.phase == FingerPhase::Up {
            outcome.with(self.lifted(app, drawn, finger, slop));
        }
        if self.hands.on.is_empty() {
            (self.hands.page, self.hands.list) = (false, None);
        }
        outcome
    }

    /// The part held, told of a hand on it in its own pixels.
    fn grip(
        &self,
        app: &mut App,
        drawn: &Drawn<'_>,
        what: impl Fn(&dyn Fn((f32, f32)) -> (f32, f32)) -> Grip,
    ) -> Outcome {
        let corner = self.hands.grip.as_ref().and_then(|name| drawn.placed.press_at(name));
        let Some(corner) = corner else { return Outcome::taken() };
        let grip = what(&|at| (at.0 - corner[0], at.1 - corner[1]));
        let took = app.with_dialog(|dialog, app| (After::Stays, dialog.gripped(app, grip, drawn.density)));
        if took == Some(true) { Outcome::done() } else { Outcome::taken() }
    }

    /// A finger on a part that is held: every finger is, once the first took hold of it, until they have all let go. None
    /// for any other.
    fn gripping(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger) -> Option<Outcome> {
        let at = (finger.x, finger.y);
        if self.hands.grip.is_none() {
            let first = finger.phase == FingerPhase::Down && self.hands.on.is_empty();
            let (press, _) =
                drawn.placed.pressed(at.0, at.1).filter(|(press, _)| first && press.name.starts_with(GRIP))?;
            self.hands.grip = Some(press.name.clone());
        }
        match finger.phase {
            FingerPhase::Down => self.hands.on.push(finger.id),
            FingerPhase::Moved => {}
            FingerPhase::Up | FingerPhase::Cancelled => self.hands.on.retain(|id| *id != finger.id),
        }
        let outcome = self.grip(app, drawn, |to| match finger.phase {
            FingerPhase::Down => Grip::Down(finger.id, to(at)),
            FingerPhase::Moved => Grip::Moved(finger.id, to(at)),
            FingerPhase::Up | FingerPhase::Cancelled => Grip::Up(finger.id),
        });
        if self.hands.on.is_empty() {
            self.hands.grip = None;
        }
        Some(outcome)
    }

    /// The first finger down: on the window's chrome, or the page's.
    fn touch(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger, time: i64) -> Outcome {
        let at = (finger.x, finger.y);
        let list = list_at(app, drawn, at);
        let run = Run { finger: finger.id, list, from: at, last: at, running: false, strayed: false };
        let Some((press, _)) = drawn.placed.pressed(at.0, at.1) else {
            self.hands.page = true;
            self.hands.list = run.list.is_some().then_some(run);
            return Outcome::default();
        };
        let closed = press.name == VEIL && app.menu.take().is_some();
        let name = if closed || press.off { String::new() } else { press.name.clone() };
        let opens = menu_at(app, drawn, at).filter(|_| !closed);
        let menu = opens.map(|name| (name, time + desk_touch::hold_ms(LONG_PRESS_MS)));
        self.hands.down = Some(Down { name, run: Some(run), menu });
        if closed { Outcome::done() } else { Outcome::taken() }
    }

    /// A finger that strays off what it was put down on, in a box the page calls [`SWIPE`]: it is the page's from here, told
    /// where and when it came down.
    fn swipes(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        finger: Finger,
        slop: f32,
        time: i64,
        outcome: &mut Outcome,
    ) {
        let on = |down: &Down| down.run.as_ref().is_some_and(|run| run.finger == finger.id && !run.running);
        if app.overlaid() || !self.hands.down.as_ref().is_some_and(on) {
            return;
        }
        let Some((_, at, from)) = self.hands.tap.downs.iter().rev().find(|(id, ..)| *id == finger.id).copied() else {
            return;
        };
        let strayed = (finger.x - from.0).hypot(finger.y - from.1) > slop;
        if strayed && drawn.placed.hit(SWIPE, from.0, from.1).is_some() {
            (self.hands.down, self.hands.page) = (None, true);
            let began = Finger { phase: FingerPhase::Down, x: from.0, y: from.1, time: at, ..finger };
            outcome.with(self.shown_mut().input(app, drawn, Input::Finger(began), time));
        }
    }

    /// A finger moving along a list scrolls it, once it is past the slop; a page's finger is then the list's. Whether it
    /// was the list's.
    fn run_along(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        finger: Finger,
        slop: f32,
        time: i64,
        outcome: &mut Outcome,
    ) -> bool {
        let chrome = self.hands.down.is_some();
        let run = match &mut self.hands.down {
            Some(down) => down.run.as_mut(),
            None => self.hands.list.as_mut(),
        };
        let Some(run) = run.filter(|run| run.finger == finger.id) else { return chrome };
        let (across, down) = (finger.x - run.from.0, finger.y - run.from.1);
        run.strayed |= across.hypot(down) > slop;
        let strayed = run.strayed;
        if let Some(down) = self.hands.down.as_mut().filter(|_| strayed) {
            down.menu = None;
        }
        let run = match &mut self.hands.down {
            Some(down) => down.run.as_mut(),
            None => self.hands.list.as_mut(),
        };
        let Some(run) = run else { return chrome };
        // How far along the list, and how far off it.
        let flat = run.list.as_ref().is_some_and(|list| list.starts_with(ACROSS));
        let (along, off) = if flat { (across.abs(), down.abs()) } else { (down.abs(), across.abs()) };
        let first = !run.running && run.list.is_some() && along > slop && along >= off;
        run.running |= first;
        if !run.running {
            return chrome;
        }
        let by = if flat { run.last.0 - finger.x } else { run.last.1 - finger.y };
        run.last = (finger.x, finger.y);
        let list = run.list.clone().unwrap_or_default();
        if first && !chrome {
            // The page's own hands let go of it.
            let gone = Finger { phase: FingerPhase::Cancelled, ..finger };
            outcome.with(self.shown_mut().input(app, drawn, Input::Finger(gone), time));
            self.hands.page = false;
            self.hands.down = Some(Down { name: String::new(), run: self.hands.list.take(), menu: None });
        }
        outcome.redraw |= scroll(app, drawn, &list, by);
        outcome.handled = true;
        true
    }

    /// When a finger held still on what has a menu opens it.
    pub(super) fn holds_until(&self) -> Option<i64> {
        self.hands.down.as_ref()?.menu.as_ref().map(|(_, at)| *at)
    }

    /// Time passed under a finger held still: the menu it opens, once it is time. What the finger is on is not tapped as it
    /// lifts.
    pub(super) fn held_still(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> Outcome {
        let Some(down) = &mut self.hands.down else { return Outcome::default() };
        let Some((name, _)) = down.menu.take_if(|(_, at)| time >= *at) else { return Outcome::default() };
        down.name = String::new();
        let at = down.run.as_ref().map_or((0.0, 0.0), |run| run.from);
        self.shown_mut().menu(app, drawn, &name, at)
    }

    /// A finger up: what it tapped, and what the fingers tapped together do (`DeskTouch.window`).
    fn lifted(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger, slop: f32) -> Outcome {
        let mut outcome = Outcome::default();
        let mine = |down: &mut Down| down.run.as_ref().is_some_and(|run| run.finger == finger.id);
        if let Some(down) = self.hands.down.take_if(mine) {
            outcome = Outcome::taken();
            if !down.name.is_empty() && down.run.is_some_and(|run| !run.strayed && !run.running) {
                app.builder.let_go_of_search();
                outcome.with(self.choose(app, drawn, &down.name));
            }
        }
        if !self.hands.on.is_empty() {
            return outcome;
        }
        self.hands.down = None;
        let tap = std::mem::take(&mut self.hands.tap);
        let downs: Vec<i64> = tap.downs.iter().map(|(_, at, _)| *at).collect();
        let ups: Vec<i64> = tap
            .downs
            .iter()
            .filter_map(|(id, ..)| tap.ups.iter().find(|(up, _)| up == id).map(|(_, at)| *at))
            .collect();
        if !downs.is_empty()
            && ups.len() == downs.len()
            && let Some(gesture) = two_finger::classify_taps(&downs, &ups, tap.travel, slop)
            && let Some(row) = desk_touch::WINDOW.iter().find(|row| row.gesture == gesture)
        {
            outcome.with(self.run(app, drawn, row.action));
        }
        outcome
    }

    /// What was pressed, by its name: the window's own answered here, the rest by the newest dialog or the page.
    fn choose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        self.hands.chose = Some(name.to_string());
        if name.starts_with(MENU) {
            let row = app.menu.take().and_then(|menu| menu.row(name).and_then(|row| row.does.clone()));
            if let Some(does) = row {
                does(app);
            }
            return Outcome::done();
        }
        if name == MORE && app.builder.form.phone() {
            app.menu = Some(commands::phone_menu(app, self.shown(), drawn.below(MORE)));
            return Outcome::done();
        }
        if let Some(row) = name.strip_prefix(palette::ROW).and_then(|at| at.parse().ok()) {
            choose_command(app, row, false);
            return Outcome::done();
        }
        if let Some(page) = PageId::ALL.into_iter().find(|page| turn(*page) == name) {
            self.go(app, page, None);
            return Outcome::done();
        }
        match name {
            VEIL => {
                if app.palette.take().is_none() {
                    app.close_dialog();
                }
            }
            PLACE if app.index_stands() => self.go(app, PageId::Builder, None),
            PLACE => self.held = !self.held,
            WORK => self.go(app, PageId::Settings, None),
            UPDATE => app.missing("Updating by itself"),
            PIN => {
                app.update_settings(|s| s.rail_pinned = !s.rail_pinned);
                self.held = false;
            }
            FULL => return self.run(app, drawn, DeskAction::Immersive),
            HELP => return self.run(app, drawn, DeskAction::Help),
            SEARCH => return self.run(app, drawn, DeskAction::Palette),
            THEME => return self.run(app, drawn, DeskAction::ToggleTheme),
            notes::NOTE => {
                if let Some(does) = app.notes.answer() {
                    does(app);
                }
            }
            notes::UNDO => {
                app.builder.take_back();
                return Outcome { edited: true, ..Outcome::done() };
            }
            name if name.starts_with("shell:") => {}
            name if app.dialog_open() => {
                app.under = drawn.under_choice(name);
                app.with_dialog(|dialog, app| (dialog.chose(app, name), ()));
            }
            name => return self.shown_mut().chose(app, drawn, name),
        }
        Outcome::done()
    }

    /// What was last pressed of the chrome and the page's own, by its name, since this was last asked: for a window's log.
    pub fn take_chosen(&mut self) -> Option<String> {
        self.hands.chose.take()
    }
}

/// What at `at` opens a menu of its own: the topmost that has one, through what stands on it; none past what is in the way,
/// or under what is open over the page.
fn menu_at(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<String> {
    if app.overlaid() {
        return None;
    }
    let presses = drawn.placed.presses();
    let under = |r: &[f32; 4]| at.0 >= r[0] && at.0 < r[2] && at.1 >= r[1] && at.1 < r[3];
    let on = presses.iter().rev().filter(|(_, r)| under(r)).map(|(press, _)| press);
    on.take_while(|press| !press.holds()).find(|press| press.menu).map(|press| press.name.clone())
}

/// The scrolling box at `at` the window moves: of what is open over the page, its own alone.
fn list_at(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<String> {
    let list = drawn.placed.hit(SCROLL, at.0, at.1)?;
    let over = |prefix: &str| list.starts_with(prefix);
    let reached = match () {
        () if app.menu.is_some() => over("scroll:menu"),
        () if app.palette.is_some() => over(palette::LIST),
        () if app.dialog_open() => over("scroll:dialog:"),
        () => true,
    };
    reached.then_some(list)
}

/// The box called `list` scrolled `pixels` down, held to its ends. Whether it moved.
fn scroll(app: &mut App, drawn: &Drawn<'_>, list: &str, pixels: f32) -> bool {
    let Some((_, most)) = drawn.placed.scroll(list) else { return false };
    if !pixels.is_finite() || pixels == 0.0 {
        return false;
    }
    if list == palette::LIST
        && let Some(open) = &mut app.palette
    {
        // The list is the hand's until the palette closes.
        open.follow.scrolled_by_hand();
    }
    let most = most as f32;
    let was = app.scrolls.get(list).copied().unwrap_or(0.0).min(most);
    let now = (was + pixels).clamp(0.0, most);
    app.scrolls.insert(list.to_string(), now);
    // Whole pixels: a list moves by them alone.
    (now.round() - was.round()).abs() >= 1.0
}
