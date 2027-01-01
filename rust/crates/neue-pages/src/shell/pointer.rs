//! The hands over the window's own chrome (`WindowPointer.kt`, and every `muClickable` there is): what is pressed is
//! chosen as the press comes up on it, a list is scrolled by the wheel or a finger, the index comes out as the pointer
//! reaches for the edge, and the cursor says what a press would do. What none of it takes is the page's.

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::cursor_target::CursorTarget;
use neue_core::input::desk_mouse;
use neue_core::input::desk_touch;
use neue_core::input::two_finger;
use neue_core::layout::edge_reveal::{self, Bars, Revealed, Strips};
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::layout::Placed;
use neue_kit::tokens::tokens;

use super::app::App;
use super::choosing;
use super::commands;
use super::gutter;
use super::keys::choose_command;
use super::page::{Drawn, HOLD, Hold, PageId};
use super::{
    After, DONE, FULL, GRIP, Grip, HELP, MENU, MORE, PIN, PLACE, SEARCH, Shell, THEME, Tapped, UPDATE, VEIL, WORK,
    notes, palette, turn,
};
use crate::ai::seminar::bar as seminar;
use crate::ai::{self, AiState, hands};
use crate::builder::IMMERSIVE_TOP;
use crate::chessy::stage;
use crate::cursor::{self, Caption};
use crate::desk::{Button, Input, Outcome, Wheel};
use crate::fingers::{Finger, FingerPhase, LONG_PRESS_MS, SLOP_DP};
use crate::{operator, updates, viewer, zen};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};

/// What a finger touches of a small thing at the least (Compose's `minimumTouchTargetSize`), dp.
const TOUCHED_DP: f32 = 48.0;

/// What a scrolling box the window moves is called.
pub(super) const SCROLL: &str = "scroll:";
/// One that runs across the page and not down it, on the page and in a dialog.
const ACROSS: [&str; 2] = ["scroll:across:", "scroll:dialog:across:"];

/// A box in which a finger that strays from what it came down on is the page's, and not only the thing's it left.
pub const SWIPE: &str = "swipe:";

/// The same for the mouse: a press that strays from what it is on in such a box is the page's, told where it came down.
pub const CARRY: &str = "carry:";
/// How far a mouse goes before it drags, in dp (Compose's `touchSlop` on a desktop).
pub const MOUSE_SLOP: f32 = 18.0;
/// A box that stands over the lists under it: the wheel and a finger on it reach none of them.
pub const WALL: &str = "scroll:wall:";

/// What the hands are doing to the window, and where they are.
#[derive(Default)]
pub(super) struct Hands {
    /// Where the pointer is, while it is over the window.
    pub(super) pointer: Option<(f32, f32)>,
    /// What the pointer is told of the chrome it is over.
    pub(super) caption: Option<Caption>,
    /// The press on the window's chrome, until it comes up.
    pub(super) down: Option<Down>,
    /// Where the mouse came down on it.
    came: (f32, f32),
    /// Whether a press is the page's: everything is, until it comes up.
    pub(super) page: bool,
    /// The mouse's button whose press is under way: it alone ends what it began, and no other is heard until then.
    pub(super) button: Option<Button>,
    /// What the middle button went down on, until it comes up.
    middle: Option<String>,
    /// What opens a menu under a finger that is the page's, held still: its name, where the finger is and when it does.
    rests: Option<(String, (f32, f32), i64)>,
    /// What a finger is on that is told its name when it is held still ([`cursor::held`]): where it came down, what is said, and when.
    names: Option<((f32, f32), Caption, i64)>,
    /// The name being shown, and when it goes: a while after the finger has.
    named: Option<(Caption, Option<i64>)>,
    /// The list under a finger that is the page's, which takes it once it runs along it.
    pub(super) list: Option<Run>,
    /// Fingers on the glass, and the tap they may be making together.
    pub(super) on: Vec<i32>,
    tap: Tap,
    /// The first of them, as the window's bars are reached for with it.
    lead: Option<Lead>,
    /// The part of a dialog that is held ([`super::GRIP`]), by its name, until every hand has let go.
    grip: Option<String>,
    /// The time of the input being answered.
    pub(super) now: i64,
    /// Ai's panel held by its edge: how far across the hand was last.
    edge: Option<f32>,
    /// A list held by its edge.
    gutter: Option<gutter::Held>,
    /// The press that is held ([`HOLD`]), and by which finger, none for the mouse.
    held: Option<(String, Option<i32>)>,
    /// The last press that did something ([`Did`]).
    pub(super) did: Option<Did>,
    /// What was last chosen, for a window's log.
    chose: Option<String>,
    /// Pixels a dp, as the window was last drawn.
    pub(super) density: f32,
}

/// A press that did something, whose next is the second of a double-click: many people double-click everything. Where it took away what it was
/// on, or put something over that, the second would fall on what lies there then, which nobody meant (B1816).
pub(super) struct Did {
    /// What it was on.
    name: String,
    at: (f32, f32),
    time: i64,
}

/// A press on the chrome.
#[derive(Default)]
pub(super) struct Down {
    /// What it is on; empty for what is only in the way.
    name: String,
    /// The finger, if it is one, and the list it may run along.
    run: Option<Run>,
    /// What opens a menu under a finger held still: its name, and when it does.
    menu: Option<(String, i64)>,
    /// When the finger came down, by its own clock.
    since: i64,
    /// Why what is under the finger cannot be pressed now, which a tap on it says (`explainsWhenDisabled`): a finger has no
    /// caption to read it in.
    why: Option<String>,
}

/// A finger that may run along a list.
#[derive(Clone)]
pub(super) struct Run {
    finger: i32,
    /// The scrolling boxes it is over, from the one on top.
    lists: Vec<String>,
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
    /// What was on screen as the first of them came down: a menu they close was still in the way.
    over: Option<DeskContext>,
}

/// The first finger on the glass, watched for a tap on the paper the window's bars come out of.
#[derive(Clone, Copy)]
struct Lead {
    finger: i32,
    at: (f32, f32),
    /// Where it was and when, as the newest finger came down (`fingerFrom`, `fingerAt`); none once one has lifted.
    from: Option<((f32, f32), i64)>,
}

impl Hands {
    /// Whether a press at `at` is the second of a double-click whose first was on something else there: it is spent, and so is a third. `long` and
    /// `far` are how soon and how near it is one.
    fn spends(&mut self, drawn: &Drawn<'_>, at: (f32, f32), time: i64, long: i64) -> bool {
        let far = SLOP_DP * drawn.density;
        let soon = |did: &Did| time - did.time < long && (did.at.0 - at.0).hypot(did.at.1 - at.1) <= far;
        let Some(did) = self.did.take().filter(soon) else { return false };
        let same = drawn.placed.pressed(at.0, at.1).is_some_and(|(press, _)| press.name == did.name);
        if !same {
            self.did = Some(Did { time, ..did });
        }
        !same
    }

    /// Whether a finger runs along a list.
    pub(super) fn runs(&self) -> bool {
        let own = self.down.as_ref().and_then(|down| down.run.as_ref());
        self.list.iter().chain(own).any(|run| run.running)
    }

    /// Where the pointer is, while it is over the window.
    pub(super) fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer
    }

    /// A finger counted among those on the glass, and what it does kept for a tap of several together.
    pub(super) fn counts(&mut self, finger: Finger) {
        let (id, at) = (finger.id, (finger.x, finger.y));
        let own = self.tap.downs.iter().find(|(down, ..)| *down == id).map(|(.., from)| *from);
        match finger.phase {
            FingerPhase::Down => {
                if self.on.is_empty() {
                    self.tap = Tap::default();
                }
                self.on.push(id);
                self.tap.downs.push((id, finger.time, at));
            }
            FingerPhase::Moved => {
                let gone = own.map_or(0.0, |from| (from.0 - at.0).hypot(from.1 - at.1));
                self.tap.travel = self.tap.travel.max(gone);
            }
            FingerPhase::Up => {
                self.on.retain(|other| *other != id);
                self.tap.ups.extend(own.map(|_| (id, finger.time)));
            }
            FingerPhase::Cancelled => (self.on, self.tap) = (Vec::new(), Tap::default()),
        }
    }
}

impl Shell {
    /// What a hand does while Chessy has the whole window: hers, and nothing under her hears it. None where the window is to
    /// answer it as it does anything else.
    pub(super) fn on_stage(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        input: Input<'_>,
        time: i64,
    ) -> Option<Outcome> {
        if !stage::covers(app) {
            return None;
        }
        match input {
            Input::Moved(x, y) | Input::Pressed(x, y, ..) | Input::Released(x, y, _) => {
                self.hands.pointer = Some((x, y));
            }
            Input::Left => self.hands.pointer = None,
            _ => {}
        }
        // What a hand had hold of as she broke in is still its own to let go of.
        let hands = &self.hands;
        let holding = hands.page || hands.down.is_some() || hands.grip.is_some() || hands.gutter.is_some();
        let held = match input {
            Input::Moved(..) | Input::Released(..) => holding,
            Input::Finger(finger) => finger.phase != FingerPhase::Down && hands.on.contains(&finger.id),
            _ => false,
        };
        if stage::plays(app) {
            if held {
                return None;
            }
            // One finger at a time: two tapped together undo.
            if matches!(input, Input::Finger(_)) && !hands.on.is_empty() {
                return Some(Outcome::taken());
            }
        }
        let looks = matches!(input, Input::Moved(x, y) if stage::hovers(app, drawn, (x, y)));
        let outcome = stage::input(app, drawn, input, time);
        if outcome.is_some() {
            self.hands.caption = None;
            return outcome;
        }
        if let Input::Moved(..) = input {
            // One of her room's own words, or the drawer's: the caption is the window's, and the page hears nothing.
            let redraw = self.hands.down.is_none() && self.point(app, drawn);
            return Some(Outcome { redraw: redraw || looks, ..Outcome::taken() });
        }
        None
    }

    /// What the pointer is told now: of the window's chrome, or by the page's own hands.
    pub fn caption<'a>(&'a self, app: &'a App) -> Option<&'a Caption> {
        let named = self.hands.named.as_ref().map(|(caption, _)| caption);
        // The cards' own, of the builder and of the duel's table, is of the pointer's last move over them: what a key has opened over them
        // since, or the page it turned to, is what the pointer is on now (B1636). Chessy's room, over any page, has its own (B1641).
        let cards = [PageId::Builder, PageId::Duel].contains(&self.on) && !app.covered();
        let page = if stage::covers(app) { app.hers.as_ref() } else { app.desk.caption.as_ref().filter(|_| cards) };
        named.or(self.hands.caption.as_ref()).or(page)
    }

    /// Where the pointer is, while it is over the window.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.hands.pointer
    }

    /// Whether the pointer is Chessy's paw now, and whether it is pressed ([`stage::paw`]).
    pub fn paw(&self, app: &App) -> Option<bool> {
        stage::paw(app, self.hands.pointer?)
    }

    /// Whether a button is held, for the triangle drawn hollow.
    pub fn holding(&self, app: &App) -> bool {
        let page = self.hands.page && self.hands.caption.is_some();
        self.hands.down.is_some() || self.hands.gutter.is_some() || page || app.desk.holding() || app.zen.held()
    }

    pub(super) fn moved(&mut self, app: &mut App, drawn: &Drawn<'_>, at: (f32, f32), time: i64) -> Outcome {
        self.hands.pointer = Some(at);
        let mut outcome = Outcome { redraw: self.reach(app, drawn, self.hands.pointer), ..Outcome::default() };
        if self.hands.page {
            outcome.with(self.shown_mut().input(app, drawn, Input::Moved(at.0, at.1), time));
            return outcome;
        }
        if self.hands.grip.is_some() {
            outcome.with(self.grip(app, drawn, |to| Grip::Moved(0, to(at))));
            return outcome;
        }
        if let Some(held) = &mut self.hands.gutter {
            outcome.with(Outcome { redraw: held.moved(app, drawn, at.1), ..Outcome::taken() });
            return outcome;
        }
        if let Some(from) = self.hands.edge {
            self.hands.edge = Some(at.0);
            hands::widen(app, (from - at.0) / drawn.density);
            return Outcome::done();
        }
        if self.hands.held.is_some() {
            outcome.with(self.hold_on(app, drawn, at));
            return outcome;
        }
        if self.hands.down.is_some() {
            let from = self.hands.came;
            let strayed = (at.0 - from.0).hypot(at.1 - from.1) > MOUSE_SLOP * drawn.density;
            // One that was spent is on nothing, and begins nothing.
            let strayed = strayed && self.hands.down.as_ref().is_some_and(|down| !down.name.is_empty());
            if strayed && !app.overlaid() && drawn.placed.hit(CARRY, from.0, from.1).is_some() {
                (self.hands.down, self.hands.page) = (None, true);
                let began = Input::Pressed(from.0, from.1, Button::Primary, false);
                outcome.with(self.shown_mut().input(app, drawn, began, time));
                outcome.with(self.shown_mut().input(app, drawn, Input::Moved(at.0, at.1), time));
            }
            outcome.handled = true;
            return outcome;
        }
        if let Some(chosen) = self.drag_field(app, drawn, at) {
            outcome.with(chosen);
            return outcome;
        }
        if let Some(further) = choosing::dragged(app, drawn, at) {
            outcome.with(Outcome { redraw: further, ..Outcome::taken() });
            return outcome;
        }
        // The caption is painted over the page and lays none of it out.
        outcome.repaint |= self.point(app, drawn);
        outcome.redraw |= point_dialog(app, drawn, Some(at), time);
        outcome.redraw |= hands::pointed(app, drawn.placed.pressed(at.0, at.1).map(|(press, _)| press.name.as_str()));
        // Over a list's edge the pointer is on nothing of the list.
        let edge = gutter::told(app, drawn, at).is_some();
        let over = drawn.placed.pressed(at.0, at.1).map(|(press, _)| press).filter(|_| !edge);
        if let Some(row) = over.and_then(|press| press.name.strip_prefix(palette::ROW)?.parse::<usize>().ok())
            && let Some(open) = &mut app.palette
            && open.at != row
        {
            open.at = row;
            outcome.redraw = true;
        }
        if let Some(card) = over.filter(|_| !app.covered()).and_then(|press| hands::reads(app, &press.name)) {
            // The page has nothing under the pointer, and what is read beside it is the answer's card.
            if app.builder.hovered != Some(card) {
                outcome.with(self.shown_mut().input(app, drawn, Input::Left, time));
                app.builder.hovered = Some(card);
                outcome.redraw = true;
            }
            return outcome;
        }
        let mine = over.is_some_and(|press| press.holds() || press.name.starts_with("shell:"));
        let input = if edge || mine || app.covered() { Input::Left } else { Input::Moved(at.0, at.1) };
        outcome.with(self.shown_mut().input(app, drawn, input, time));
        outcome
    }

    pub(super) fn left(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> Outcome {
        self.hands.pointer = None;
        let mut outcome = Outcome { redraw: self.reach(app, drawn, self.hands.pointer), ..Outcome::default() };
        outcome.repaint |= self.hands.caption.take().is_some();
        outcome.redraw |= point_dialog(app, drawn, None, time);
        outcome.with(self.shown_mut().input(app, drawn, Input::Left, time));
        outcome
    }

    /// The bars the pointer at `at` reaches for (`EdgeReveal.next`): the index at the left edge of a desk's window, and in
    /// immersive mode the bar at the top, which stays while a field has the keys. Whether one came out or went.
    fn reach(&mut self, app: &App, drawn: &Drawn<'_>, at: Option<(f32, f32)>) -> bool {
        self.hands.density = drawn.density;
        let before = (self.index_out(app), self.bar_out(app));
        self.revealed = if app.builder.form.touch() && !app.immersive() {
            Revealed::NONE
        } else {
            let bars = Bars {
                height: drawn.size.1 as f32,
                rail_width: index_width(app, drawn),
                top_height: self.folded.get() as f32,
                bottom_height: 0.0,
            };
            let suppress = app.builder.carry.is_some() || app.menu.is_some() || app.zen.deep();
            let at = (at.map(|p| p.0), at.map(|p| p.1));
            let next = edge_reveal::next(self.revealed, at, bars, app.immersive(), self.writing(app), suppress);
            // The builder has no footer since 1.0.9: nothing comes up from the bottom.
            Revealed { bottom: false, ..next }
        };
        before != (self.index_out(app), self.bar_out(app))
    }

    /// Whether a field but the pool's search has the keys: the bar it may be in stays out.
    fn writing(&self, app: &App) -> bool {
        self.field(app).is_some() && !app.builder.search_focused
    }

    /// A finger's way to the bars, which it cannot reach for (`EdgeReveal.onTap`): in immersive mode a tap on the paper
    /// along the top brings the bar out, one down the left the index, and one anywhere else folds both.
    fn tap_bars(
        &mut self,
        app: &App,
        drawn: &Drawn<'_>,
        at: (f32, f32),
        (from, till): (((f32, f32), i64), i64),
    ) -> bool {
        let far = (at.0 - from.0.0).hypot(at.1 - from.0.1);
        let tapped = far < SLOP_DP * drawn.density && till - from.1 < desk_touch::DOUBLE_TAP_MS;
        if !app.immersive() || app.builder.carry.is_some() || !tapped {
            return false;
        }
        let strip = IMMERSIVE_TOP * drawn.density;
        let strips = Strips {
            top_strip: strip,
            left_strip: strip,
            top_height: self.folded.get() as f32,
            rail_width: tokens().grid.strip as f32 * drawn.density,
        };
        let next = edge_reveal::on_tap(self.revealed, at.0, at.1, strips, true);
        std::mem::replace(&mut self.revealed, next) != next
    }

    /// The caption of what the pointer rests on. Whether it changed.
    fn point(&mut self, app: &App, drawn: &Drawn<'_>) -> bool {
        let at = self.hands.pointer.filter(|_| app.builder.carry.is_none() && !app.builder.form.touch());
        let next = at.and_then(|at| {
            if let Some((list, target)) = gutter::told(app, drawn, at) {
                let hook = (list.as_str(), Some(&target));
                return cursor::caption(self.hands.caption.as_ref(), hook, None, at, drawn.density);
            }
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
    pub(super) fn rest(&mut self, app: &App, drawn: &Drawn<'_>) {
        self.hands.density = drawn.density;
        if app.zen.deep() {
            self.over_the_garden(app, drawn);
        } else if !self.pressing() {
            self.point(app, drawn);
        }
    }

    /// Whether a press is under way, on the page or on the window's own chrome: until it ends the caption is of what it began
    /// on, wherever that has gone since.
    pub fn pressing(&self) -> bool {
        self.hands.page || self.hands.down.is_some() || self.hands.gutter.is_some()
    }

    pub(super) fn pressed(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (at, button, shift): ((f32, f32), Button, bool),
        time: i64,
    ) -> Outcome {
        self.hands.pointer = Some(at);
        if self.hands.button.is_some_and(|held| held != button) {
            return Outcome::taken();
        }
        self.hands.button = Some(button);
        if button == Button::Primary && self.hands.spends(drawn, at, time, desk_mouse::DOUBLE_CLICK_MS) {
            self.hands.down = Some(Down::default());
            return Outcome::taken();
        }
        let folded = self.press_outside(app, drawn, at);
        let mut outcome = Outcome { redraw: folded, ..Outcome::default() };
        self.hands.gutter = if button == Button::Primary { gutter::takes(app, drawn, at) } else { None };
        if self.hands.gutter.is_some() {
            outcome.handled = true;
            return outcome;
        }
        if self.press_words(app, drawn, (at, button, shift), time) {
            return Outcome::done();
        }
        if button == Button::Primary && app.menu.is_none() {
            outcome.redraw |= choosing::let_go(app);
        }
        let found = drawn.placed.pressed(at.0, at.1).map(|(press, _)| press);
        self.focus.pressed(found.filter(|press| press.text && !press.off).map(|press| press.name.as_str()));
        // What has a menu and no press of its own: a group's line.
        if found.is_none()
            && button == Button::Secondary
            && let Some(name) = menu_at(app, drawn, at)
        {
            outcome.with(self.menu_of(app, drawn, &name, at));
        }
        if !app.overlaid() {
            outcome.with(self.shown_mut().touched(app, drawn, found.map(|press| press.name.as_str()), at));
        }
        if button == Button::Middle {
            let name = found.filter(|press| !press.off && !press.name.starts_with("shell:")).map(|press| &press.name);
            self.hands.middle = name.filter(|_| !app.overlaid()).cloned();
            return outcome;
        }
        let Some(press) = found else {
            self.hands.page = true;
            outcome.with(self.shown_mut().input(app, drawn, Input::Pressed(at.0, at.1, button, shift), time));
            return outcome;
        };
        if press.handed && button == Button::Primary && !press.off && !app.overlaid() {
            self.hands.page = true;
            outcome.with(self.shown_mut().input(app, drawn, Input::Pressed(at.0, at.1, button, shift), time));
            return outcome;
        }
        outcome.handled = true;
        if press.name == VEIL
            && let Some(menu) = app.menu.take()
        {
            // The press that closes a menu is spent on it, but where the menu asks for what is under it.
            outcome.redraw = true;
            self.hands.did = Some(Did { name: VEIL.into(), at, time });
            if let Some(name) = beneath(&menu, drawn, at).filter(|_| button == Button::Primary) {
                self.hands.down = Some(Down { name, ..Down::default() });
                app.tapped = Tapped { down: time, up: time, at };
                self.hands.came = at;
            }
        } else if button == Button::Secondary {
            if let Some(name) = menu_at(app, drawn, at) {
                outcome.with(self.menu_of(app, drawn, &name, at));
            } else if press.text && !press.off {
                let name = press.name.clone();
                outcome.with(self.menu_of_field(app, drawn, &name, at));
            }
        } else if button == Button::Primary && press.name.starts_with(GRIP) {
            self.hands.grip = Some(press.name.clone());
            outcome.with(self.grip(app, drawn, |to| Grip::Down(0, to(at))));
        } else if button == Button::Primary && press.name == hands::EDGE {
            self.hands.edge = Some(at.0);
        } else if button == Button::Primary && press.off && app.builder.form.touch() {
            // A mouse on a touch screen has no caption to read it in, as a finger has none.
            if let Some(why) = press.reason.clone() {
                app.note(why);
                outcome.redraw = true;
            }
        } else if button == Button::Primary && !press.off && press.name.starts_with(HOLD) {
            outcome.with(self.take_hold(app, press.name.clone(), None));
        } else if button == Button::Primary && press.text && !press.off {
            // A field takes the keys as it is pressed, and the caret goes where the press is.
            let name = press.name.clone();
            let before = if shift { self.caret_of(app, drawn, &name) } else { None };
            outcome.with(self.give_keys(app, drawn, &name));
            self.press_field(app, drawn, (&name, at, time), before);
        } else if button == Button::Primary && !press.off {
            self.hands.down = Some(Down { name: press.name.clone(), ..Down::default() });
            app.tapped = Tapped { down: time, up: time, at };
            self.hands.came = at;
        }
        outcome
    }

    /// A press on words that may be chosen, which is theirs. Whether it was one.
    fn press_words(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (at, button, shift): ((f32, f32), Button, bool),
        time: i64,
    ) -> bool {
        match button {
            // What a menu of them does is to what is chosen.
            _ if app.menu.is_some() => false,
            Button::Primary if choosing::pressed(app, drawn, at, shift, time) => {
                self.focus.pressed(None);
                true
            }
            Button::Secondary => choosing::menu(app, drawn, at),
            Button::Primary | Button::Middle => false,
        }
    }

    /// The index held out folds at a press past it, and the bar's own field lets go at one under the bar that is out over
    /// the page, which would never fold otherwise. Whether either did. A press on the bar itself does neither (B115).
    fn press_outside(&mut self, app: &mut App, drawn: &Drawn<'_>, at: (f32, f32)) -> bool {
        let under = at.1 > self.folded.get() as f32;
        let fold = self.held && at.0 > index_width(app, drawn) && under;
        if fold {
            self.held = false;
        }
        let lets_go = self.bar_out(app) && under && self.writing(app);
        if lets_go {
            self.shown_mut().unwind(app, Unwind::Focus);
        }
        fold || lets_go
    }

    pub(super) fn released(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (at, button): ((f32, f32), Button),
        time: i64,
    ) -> Outcome {
        self.hands.pointer = Some(at);
        if self.hands.button.is_some_and(|held| held != button) {
            return Outcome::taken();
        }
        self.hands.button = None;
        if button == Button::Primary && (self.release_field() || choosing::released(app)) {
            return Outcome::taken();
        }
        if button == Button::Middle {
            let over = drawn.placed.pressed(at.0, at.1).map(|(press, _)| &press.name);
            let on = self.hands.middle.take().filter(|name| over == Some(name));
            return on.map_or_else(Outcome::default, |name| self.shown_mut().middle(app, &name));
        }
        if std::mem::take(&mut self.hands.page) {
            return self.shown_mut().input(app, drawn, Input::Released(at.0, at.1, button), time);
        }
        if button == Button::Primary && self.hands.gutter.take().is_some() {
            return Outcome { repaint: self.point(app, drawn), ..Outcome::taken() };
        }
        if button == Button::Primary && self.hands.edge.take().is_some() {
            return Outcome::taken();
        }
        if button == Button::Primary && self.hands.held.is_some() {
            return self.let_hold_go(app);
        }
        if button == Button::Primary && self.hands.grip.is_some() {
            let outcome = self.grip(app, drawn, |_| Grip::Up(0));
            self.hands.grip = None;
            return outcome;
        }
        let Some(down) = self.hands.down.take_if(|_| button == Button::Primary) else { return Outcome::default() };
        let over = drawn.placed.pressed(at.0, at.1).is_some_and(|(press, _)| press.name == down.name);
        if down.name.is_empty() || !over {
            // The page heard last where the press began: a card under that button was read out once it was let go elsewhere.
            let mut outcome = Outcome::taken();
            outcome.with(self.moved(app, drawn, at, time));
            return outcome;
        }
        app.tapped.up = time;
        let outcome = self.choose(app, drawn, &down.name);
        self.hands.did = Some(Did { name: down.name, at, time });
        outcome
    }

    /// The window lost the focus: a press under way does nothing, and nothing is held by it any more.
    pub(super) fn lost(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> Outcome {
        if self.hands.button.take().is_none() {
            return Outcome::default();
        }
        self.hands.gutter = None;
        if self.hands.grip.is_some() {
            let outcome = self.grip(app, drawn, |_| Grip::Up(0));
            self.hands.grip = None;
            return outcome;
        }
        let pressed = self.hands.down.take().is_some();
        let mut outcome = Outcome { redraw: pressed, ..Outcome::default() };
        if std::mem::take(&mut self.hands.page) {
            outcome.with(self.shown_mut().input(app, drawn, Input::Lost, time));
        }
        outcome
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
        let lists = self.hands.pointer.map(|at| lists_at(app, drawn, at)).unwrap_or_default();
        if !lists.is_empty() {
            // With Shift a turn goes across, which a list down the page takes as nothing, and without it the other way:
            // each is the first's that goes that way and is not at its end there.
            let goes = |list: &&String| flat(list) == wheel.across() && moves(app, drawn, list, wheel.notches);
            let Some(list) = lists.iter().find(goes) else { return Outcome::taken() };
            let tall = drawn.placed.targets(list).first().map_or(0.0, |(_, r)| r[3] - r[1]);
            let pixels = wheel.pixels(tall.round() as i32, drawn.density);
            return Outcome { redraw: scroll(app, drawn, list, pixels), ..Outcome::taken() };
        }
        if let Some(turned) = self.hands.pointer.and_then(|at| gutter::turned(app, drawn, at, wheel)) {
            return turned;
        }
        if app.covered() {
            return Outcome::taken();
        }
        self.shown_mut().input(app, drawn, Input::Wheel(wheel), time)
    }

    /// One finger's event: the window's bars hear it first, then what it is on.
    pub(super) fn finger(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger, time: i64) -> Outcome {
        let bars = self.watch(app, drawn, finger);
        let mut outcome = self.fingered(app, drawn, finger, time);
        outcome.redraw |= bars;
        outcome
    }

    /// What a finger does to the window's bars (`windowPointer`, which hears it before what it is on). Whether one came out
    /// or went.
    fn watch(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger) -> bool {
        let at = (finger.x, finger.y);
        let mut changed = false;
        if finger.phase == FingerPhase::Cancelled {
            self.hands.lead = None;
            return false;
        }
        let lead = self.hands.lead.get_or_insert(Lead { finger: finger.id, at, from: None });
        if lead.finger == finger.id {
            lead.at = at;
        }
        let now = lead.at;
        if finger.phase == FingerPhase::Down {
            lead.from = Some((now, finger.time));
            changed = self.press_outside(app, drawn, now);
        }
        changed |= self.reach(app, drawn, Some(now));
        if finger.phase == FingerPhase::Up {
            let from = self.hands.lead.as_mut().and_then(|lead| lead.from.take());
            changed |= from.is_some_and(|from| self.tap_bars(app, drawn, now, (from, finger.time)));
            self.hands.lead.take_if(|lead| lead.finger == finger.id);
        }
        changed
    }

    fn fingered(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger, time: i64) -> Outcome {
        self.hands.density = drawn.density;
        let at = (finger.x, finger.y);
        let slop = SLOP_DP * drawn.density;
        let mut outcome = Outcome::default();
        if let Some(from) = self.hands.edge {
            self.hands.edge = (finger.phase == FingerPhase::Moved).then_some(at.0);
            hands::widen(app, (from - at.0) / drawn.density);
            return Outcome::done();
        }
        let grips = |placed: &Placed| placed.pressed(at.0, at.1).is_some_and(|(press, _)| press.name == hands::EDGE);
        if finger.phase == FingerPhase::Down && self.hands.on.is_empty() && grips(drawn.placed) {
            self.hands.edge = Some(at.0);
            return Outcome::taken();
        }
        if let Some(outcome) = self.gripping(app, drawn, finger).or_else(|| self.holding_on(app, drawn, finger)) {
            return outcome;
        }
        let first = finger.phase == FingerPhase::Down && self.hands.on.is_empty();
        outcome.repaint |= self.names(drawn, finger, slop, time);
        self.hands.counts(finger);
        if first {
            self.hands.tap.over = Some(self.context(app));
        }
        match finger.phase {
            FingerPhase::Down => {
                if self.hands.on.len() == 1 {
                    app.tapped = Tapped { down: finger.time, up: finger.time, at };
                    outcome = self.touch(app, drawn, finger, time);
                    if !self.hands.page {
                        return outcome;
                    }
                } else {
                    // A second finger: what the first was on is not tapped, and no list runs.
                    (self.hands.list, self.hands.rests) = (None, None);
                    if self.hands.down.take().is_some() {
                        self.hands.down = Some(Down::default());
                    }
                }
            }
            FingerPhase::Moved => {
                self.hands.rests.take_if(|(_, from, _)| (from.0 - at.0).hypot(from.1 - at.1) > slop);
                self.swipes(app, drawn, finger, slop, time, &mut outcome);
                if self.run_along(app, drawn, finger, slop, time, &mut outcome) {
                    return outcome;
                }
            }
            FingerPhase::Up => {
                self.hands.rests = None;
            }
            FingerPhase::Cancelled => {
                self.hands.down = None;
                (self.hands.list, self.hands.rests) = (None, None);
            }
        }
        if self.hands.page {
            outcome.with(self.shown_mut().input(app, drawn, Input::Finger(finger), time));
        }
        if finger.phase == FingerPhase::Up {
            outcome.with(self.lifted(app, drawn, finger, slop, time));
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
        let held = self.hands.grip.as_ref().and_then(|name| Some((name, drawn.placed.press_at(name)?)));
        let Some((name, corner)) = held else { return Outcome::taken() };
        let grip = what(&|at| (at.0 - corner[0], at.1 - corner[1]));
        let took = app.with_dialog(|dialog, app| (After::Stays, dialog.gripped(app, name, grip, drawn.density)));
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

    /// A press that is held gone down, under the mouse or a finger.
    fn take_hold(&mut self, app: &mut App, name: String, finger: Option<i32>) -> Outcome {
        let outcome = self.held_by_a_page(app, Hold::Press(&name), true).unwrap_or_else(Outcome::taken);
        self.hands.held = Some((name, finger));
        outcome
    }

    /// The hand that holds is at `at`: off what it holds, it has let go (`waitForUpOrCancellation`), a finger once it is off
    /// what one can touch of it.
    fn hold_on(&mut self, app: &mut App, drawn: &Drawn<'_>, at: (f32, f32)) -> Outcome {
        let Some((name, finger)) = &self.hands.held else { return Outcome::taken() };
        let least = if finger.is_some() { TOUCHED_DP * drawn.density } else { 0.0 };
        let on = drawn.placed.presses().into_iter().filter(|(press, _)| press.name == *name).any(|(_, r)| {
            let (x, y) = ((least - (r[2] - r[0])).max(0.0) / 2.0, (least - (r[3] - r[1])).max(0.0) / 2.0);
            (r[0] - x..r[2] + x).contains(&at.0) && (r[1] - y..r[3] + y).contains(&at.1)
        });
        if on { Outcome::taken() } else { self.let_hold_go(app) }
    }

    fn let_hold_go(&mut self, app: &mut App) -> Outcome {
        let Some((name, _)) = self.hands.held.take() else { return Outcome::taken() };
        self.held_by_a_page(app, Hold::Press(&name), false).unwrap_or_else(Outcome::taken)
    }

    /// The first finger on a press that is held, until it lifts; the others do nothing meanwhile. None for any other.
    fn holding_on(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger) -> Option<Outcome> {
        let at = (finger.x, finger.y);
        if self.hands.held.is_none() {
            let first = finger.phase == FingerPhase::Down && self.hands.on.is_empty();
            let (press, _) = drawn.placed.pressed(at.0, at.1)?;
            if !first || press.off || !press.name.starts_with(HOLD) {
                return None;
            }
            let name = press.name.clone();
            return Some(self.take_hold(app, name, Some(finger.id)));
        }
        let mine = self.hands.held.as_ref().is_some_and(|(_, held)| *held == Some(finger.id));
        Some(match finger.phase {
            FingerPhase::Moved if mine => self.hold_on(app, drawn, at),
            FingerPhase::Up | FingerPhase::Cancelled if mine => self.let_hold_go(app),
            _ => Outcome::taken(),
        })
    }

    /// The first finger down: on the window's chrome, or the page's.
    fn touch(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger, time: i64) -> Outcome {
        let at = (finger.x, finger.y);
        let lists = lists_at(app, drawn, at);
        let run = Run { finger: finger.id, lists, from: at, last: at, running: false, strayed: false };
        if self.hands.spends(drawn, at, finger.time, desk_touch::DOUBLE_TAP_MS) {
            self.hands.down = Some(Down::default());
            return Outcome::taken();
        }
        let found = drawn.placed.pressed(at.0, at.1).map(|(press, _)| press);
        let mut outcome = Outcome::default();
        if !app.overlaid() {
            outcome.with(self.shown_mut().touched(app, drawn, found.map(|press| press.name.as_str()), at));
        }
        let handed = found.is_some_and(|press| press.handed && !press.off) && !app.overlaid();
        let hold = time + desk_touch::hold_ms(LONG_PRESS_MS);
        let words = drawn.placed.chooses_at(at.0, at.1).filter(|_| app.menu.is_none()).map(str::to_string);
        let opens = words.or_else(|| menu_at(app, drawn, at));
        let found = found.filter(|_| !handed);
        if found.is_none() && (handed || opens.is_none()) {
            self.hands.page = true;
            self.hands.list = (!run.lists.is_empty()).then_some(run);
            self.hands.rests = opens.filter(|_| handed).map(|name| (name, at, hold));
            return outcome;
        }
        let menu = if found.is_some_and(|press| press.name == VEIL) { app.menu.take() } else { None };
        let closed = menu.is_some();
        if closed {
            self.hands.did = Some(Did { name: VEIL.into(), at, time: finger.time });
        }
        let under = menu.and_then(|menu| beneath(&menu, drawn, at));
        let name = found.filter(|press| !closed && !press.off).map(|press| press.name.clone()).or(under);
        let name = name.unwrap_or_default();
        let opens = opens.filter(|_| !closed);
        let why = found.filter(|press| !closed && press.off).and_then(|press| press.reason.clone());
        let menu = opens.map(|name| (name, hold));
        self.hands.down = Some(Down { name, run: Some(run), menu, since: finger.time, why });
        outcome.with(if closed { Outcome::done() } else { Outcome::taken() });
        outcome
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
        // A list that runs the way the finger went has it first.
        let (across, down) = ((finger.x - from.0).abs(), (finger.y - from.1).abs());
        let runs =
            |list: &String| if flat(list) { across > slop && across >= down } else { down > slop && down >= across };
        let listed =
            self.hands.down.as_ref().and_then(|down| down.run.as_ref()).is_some_and(|r| r.lists.iter().any(runs));
        if strayed && !listed && drawn.placed.hit(SWIPE, from.0, from.1).is_some() {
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
        // The first that goes the way the finger went, and has any way left to go there, is its own from then on: what stands at
        // its end hands the finger on to what it stands in (Compose's nested scroll).
        let goes = |list: &String| {
            let (along, off) = if flat(list) { (across, down) } else { (down, across) };
            along.abs() > slop && along.abs() >= off.abs() && moves(app, drawn, list, -along)
        };
        let first = !run.running && run.lists.iter().any(goes);
        if first {
            run.lists = run.lists.iter().find(|list| goes(list)).cloned().into_iter().collect();
            run.running = true;
        }
        if !run.running {
            return chrome;
        }
        let Some(list) = run.lists.first().cloned() else { return chrome };
        let by = if flat(&list) { run.last.0 - finger.x } else { run.last.1 - finger.y };
        run.last = (finger.x, finger.y);
        if first && !chrome {
            // The page's own hands let go of it.
            let gone = Finger { phase: FingerPhase::Cancelled, ..finger };
            outcome.with(self.shown_mut().input(app, drawn, Input::Finger(gone), time));
            self.hands.page = false;
            self.hands.down = Some(Down { run: self.hands.list.take(), ..Down::default() });
        }
        outcome.redraw |= scroll(app, drawn, &list, by);
        outcome.handled = true;
        true
    }

    /// A finger's part in the name of what it is held on (B1465, `PlatformTip`): put down it may come to be told it, straying it is not, and
    /// up it leaves the name there a while. Whether one that was shown goes.
    fn names(&mut self, drawn: &Drawn<'_>, finger: Finger, slop: f32, time: i64) -> bool {
        let at = (finger.x, finger.y);
        match finger.phase {
            FingerPhase::Down => {
                self.hands.names = None;
                let went = self.hands.named.take().is_some();
                // One finger's alone. What is held for something else, a card or a menu, is not told by it, nor is a field.
                let found = drawn.placed.pressed(at.0, at.1).filter(|_| self.hands.on.is_empty());
                if let Some((press, bounds)) = found.filter(|(press, _)| !(press.holds() || press.handed || press.text))
                    && let Some(said) = cursor::held(press, bounds, drawn.density)
                {
                    self.hands.names = Some((at, said, time + desk_touch::hold_ms(LONG_PRESS_MS)));
                }
                return went;
            }
            FingerPhase::Moved => {
                self.hands.names.take_if(|(from, ..)| (from.0 - at.0).hypot(from.1 - at.1) > slop);
            }
            FingerPhase::Up | FingerPhase::Cancelled => {
                self.hands.names = None;
                if let Some((_, until)) = &mut self.hands.named {
                    until.get_or_insert(time + desk_touch::LABEL_LINGER_MS);
                }
            }
        }
        false
    }

    /// Time passed: the name of what is held comes, or goes. Whether it did.
    fn names_by(&mut self, time: i64) -> bool {
        let went = self.hands.named.take_if(|(_, until)| until.is_some_and(|until| time >= until)).is_some();
        let came = self.hands.names.take_if(|(_, _, at)| time >= *at);
        let comes = came.is_some();
        if let Some((_, said, _)) = came {
            self.hands.named = Some((said, None));
        }
        went || comes
    }

    /// When a finger held still on what has a menu opens it, or is told a name, and when that goes.
    pub(super) fn holds_until(&self) -> Option<i64> {
        let down = self.hands.down.as_ref().and_then(|down| down.menu.as_ref()).map(|(_, at)| *at);
        let menu = down.or(self.hands.rests.as_ref().map(|(_, _, at)| *at));
        let names = self.hands.names.as_ref().map(|(_, _, at)| *at);
        let goes = self.hands.named.as_ref().and_then(|(_, until)| *until);
        [menu, names, goes].into_iter().flatten().min()
    }

    /// Time passed under a finger held still: the menu it opens, once it is time. What the finger is on is not tapped as it
    /// lifts.
    pub(super) fn held_still(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> Outcome {
        let mut outcome = Outcome { repaint: self.names_by(time), ..Outcome::default() };
        outcome.with(self.menu_held(app, drawn, time));
        // What is held for its menu says its name by none.
        if app.menu.is_some() {
            (self.hands.names, self.hands.named) = (None, None);
        }
        outcome
    }

    fn menu_held(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> Outcome {
        if let Some((name, at, _)) = self.hands.rests.take_if(|(_, _, at)| time >= *at) {
            // The page lets go of the finger, and what it is on is not tapped as it lifts.
            let id = self.hands.on.first().copied().unwrap_or_default();
            let gone = Finger { id, phase: FingerPhase::Cancelled, x: at.0, y: at.1, time };
            let mut outcome = self.shown_mut().input(app, drawn, Input::Finger(gone), time);
            (self.hands.page, self.hands.list) = (false, None);
            self.hands.down = Some(Down::default());
            outcome.with(self.shown_mut().menu(app, drawn, &name, at));
            return outcome;
        }
        let Some(down) = &mut self.hands.down else { return Outcome::default() };
        let Some((name, _)) = down.menu.take_if(|(_, at)| time >= *at) else { return Outcome::default() };
        (down.name, down.why) = (String::new(), None);
        let at = down.run.as_ref().map_or((0.0, 0.0), |run| run.from);
        self.menu_of(app, drawn, &name, at)
    }

    /// The menu of what is called `name`: the newest dialog's to open, else the page's.
    fn menu_of(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        if drawn.placed.chooses_at(at.0, at.1) == Some(name) {
            choosing::menu(app, drawn, at);
            return Outcome::done();
        }
        if hands::menu(app, name) {
            return Outcome::done();
        }
        match app.with_dialog(|dialog, app| (After::Stays, dialog.opens_menu(app, drawn, name, at))) {
            Some(()) => Outcome::done(),
            None => self.shown_mut().menu(app, drawn, name, at),
        }
    }

    /// A finger up: what it tapped, and what the fingers tapped together do (`DeskTouch.window`).
    fn lifted(&mut self, app: &mut App, drawn: &Drawn<'_>, finger: Finger, slop: f32, time: i64) -> Outcome {
        let mut outcome = Outcome::default();
        let mine = |down: &mut Down| down.run.as_ref().is_some_and(|run| run.finger == finger.id);
        if let Some(down) = self.hands.down.take_if(mine) {
            outcome = Outcome::taken();
            let still = down.run.as_ref().is_some_and(|run| !run.strayed && !run.running);
            if still && app.menu.is_none() {
                outcome.redraw |= choosing::let_go(app);
            }
            let at = (finger.x, finger.y);
            let on = drawn.placed.pressed(at.0, at.1).map(|(press, _)| press);
            let field = on.is_some_and(|press| press.text && press.name == down.name);
            // A thumb that rested on it and lets go pressed nothing (`restingFingerFiresNothing`).
            let tap = desk_touch::is_tap(down.since, finger.time, 0.0, slop, desk_touch::hold_ms(LONG_PRESS_MS));
            if still
                && tap
                && let Some(why) = down.why
            {
                app.note(why);
                outcome.with(Outcome::done());
            }
            if !down.name.is_empty() && still && (tap || field) {
                if down.name != crate::builder::SEARCH {
                    app.builder.let_go_of_search();
                }
                app.tapped.up = finger.time;
                if field {
                    // In a field the caret goes where the finger was.
                    outcome.with(self.give_keys(app, drawn, &down.name));
                    self.press_field(app, drawn, (&down.name, at, time), None);
                    self.release_field();
                } else {
                    outcome.with(self.choose(app, drawn, &down.name));
                    self.hands.did = Some(Did { name: down.name, at, time: finger.time });
                }
            }
        } else if self.hands.tap.downs.len() == 1 && self.hands.tap.travel <= slop && self.field_put_away(app) {
            // A tap where nothing is to press lets the field go, and a phone's keyboard with it.
            outcome = Outcome::done();
        }
        if !self.hands.on.is_empty() {
            return outcome;
        }
        self.hands.down = None;
        outcome.with(self.tapped_together(app, drawn, slop));
        outcome
    }

    /// The last finger up: two tapped together undo and three redo, whatever of the page each was on (`MultiTap`).
    pub(super) fn tapped_together(&mut self, app: &mut App, drawn: &Drawn<'_>, slop: f32) -> Outcome {
        if !self.hands.on.is_empty() {
            return Outcome::default();
        }
        let tap = std::mem::take(&mut self.hands.tap);
        let now = self.context(app);
        let downs: Vec<i64> = tap.downs.iter().map(|(_, at, _)| *at).collect();
        let ups: Vec<i64> = tap
            .downs
            .iter()
            .filter_map(|(id, ..)| tap.ups.iter().find(|(up, _)| up == id).map(|(_, at)| *at))
            .collect();
        if !downs.is_empty()
            && ups.len() == downs.len()
            && let Some(gesture) = two_finger::classify_taps(&downs, &ups, tap.travel, slop)
            && let Some(action) = desk_touch::window_action(gesture, &now)
            && tap.over.is_none_or(|over| desk_touch::window_action(gesture, &over).is_some())
        {
            return self.run(app, drawn, action);
        }
        Outcome::default()
    }

    /// The page's field let go, where one has the keys and nothing stands over the page: Esc's work, for a
    /// soft keyboard put away. Whether one was.
    pub fn let_go_of_field(&mut self, app: &mut App) -> bool {
        let mut flags = BackFlags::default();
        self.shown().unwinds(app, &mut flags);
        // A field that Esc shuts together with its window ([`Page::typing_over`]) says no focus of its own, and is let go of too.
        let page = self.shown();
        let typing = page.typing(app).is_some() || page.typing_over(app).is_some();
        let away = (flags.focus || typing) && !app.covered();
        if away {
            self.shown_mut().unwind(app, Unwind::Focus);
        }
        away
    }

    /// The page's field let go, where one has the keys and nothing stands over the page. Whether one was. The
    /// Builder's search is its own hands', on the field and off it.
    fn field_put_away(&mut self, app: &mut App) -> bool {
        let mut flags = BackFlags::default();
        self.shown().unwinds(app, &mut flags);
        let away = flags.focus && !app.covered() && self.on != PageId::Builder;
        if away {
            self.shown_mut().unwind(app, Unwind::Focus);
        }
        away
    }

    /// What was pressed, by its name: the window's own answered here, the rest by the newest dialog or the page.
    pub(super) fn choose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        self.hands.chose = Some(name.to_string());
        if zen::chose(app, name, self.hands.now) {
            return Outcome::done();
        }
        if let Some(outcome) = stage::chose(app, name, self.hands.now) {
            return outcome;
        }
        if seminar::chose(app, name) {
            return Outcome::done();
        }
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
                    app.back_or_close();
                }
            }
            DONE => {
                app.close_dialog();
            }
            PLACE if app.index_stands() => self.go(app, PageId::Builder, None),
            PLACE => self.held = !self.held,
            WORK => app.go_to_settings(SettingsTopic::Offline),
            UPDATE => updates::open(app),
            operator::CLAUDE => app.menu = Some(operator::menu(app, drawn.below(operator::CLAUDE))),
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
            notes::SECOND => {
                if let Some(does) = app.notes.second() {
                    does(app);
                }
            }
            name if name.starts_with(notes::READ) => {
                let _ = app.notes.read(&name[notes::READ.len()..]);
            }
            name if name.starts_with(notes::MENDS) => {
                if let Some(does) = app.notes.read(&name[notes::MENDS.len()..]) {
                    does(app);
                }
            }
            notes::UNDO => {
                app.builder.take_back();
                return Outcome { edited: true, ..Outcome::done() };
            }
            name if name.starts_with("shell:") => {}
            name if app.dialog_open() && !clear_of_veil(drawn, name) => {
                app.with_dialog(|dialog, app| (dialog.chose_at(app, drawn, name), ()));
            }
            name if name.starts_with(hands::OWN) => {
                self.shown_mut().unwind(app, Unwind::Focus);
                hands::chose(app, drawn, name);
            }
            name if app.desk.viewing.is_some() && self.on != PageId::Builder => {
                viewer::chose(app, drawn, name);
            }
            name => {
                hands::lets_go(app);
                return self.shown_mut().chose(app, drawn, name);
            }
        }
        Outcome::done()
    }

    /// What was last pressed of the chrome and the page's own, by its name, since this was last asked: for a window's log.
    pub fn take_chosen(&mut self) -> Option<String> {
        self.hands.chose.take()
    }
}

/// The newest dialog told where the pointer is, unless a menu or the palette is over it. Whether it changed.
fn point_dialog(app: &mut App, drawn: &Drawn<'_>, at: Option<(f32, f32)>, time: i64) -> bool {
    let at = at.filter(|_| app.menu.is_none() && app.palette.is_none());
    app.with_dialog(|dialog, app| (After::Stays, dialog.pointed(app, drawn, at, time))) == Some(true)
}

/// Whether what is called `name` stands clear of the veil of what is open: the bar's own, over a dialog that is its page's. What a
/// dialog has scrolled out of sight stands nowhere, and is the dialog's: the keys come to it there, and a screen reader presses it.
fn clear_of_veil(drawn: &Drawn<'_>, name: &str) -> bool {
    let at = |name: &str| drawn.placed.press_at(name);
    let own = at(name).filter(|own| own[2] > own[0] && own[3] > own[1]);
    at(VEIL).zip(own).is_some_and(|(veil, own)| own[3] <= veil[1] || own[2] <= veil[0] || own[1] >= veil[3])
}

/// How wide the index is where it comes out over the page, in pixels: a finger's is its strip.
fn index_width(app: &App, drawn: &Drawn<'_>) -> f32 {
    (if app.builder.form.touch() { tokens().grid.strip } else { super::rail::width(app) }) as f32 * drawn.density
}

/// What at `at` opens a menu of its own: the topmost that has one, through what stands on it; none past what is in the way,
/// or under what is open over the page.
fn menu_at(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<String> {
    if app.menu.is_some() || app.palette.is_some() {
        return None;
    }
    let presses = drawn.placed.presses();
    let under = |r: &[f32; 4]| at.0 >= r[0] && at.0 < r[2] && at.1 >= r[1] && at.1 < r[3];
    let on = presses.iter().rev().filter(|(_, r)| under(r)).map(|(press, _)| press);
    on.take_while(|press| !press.holds()).find(|press| press.menu).map(|press| press.name.clone())
}

/// What a press that closes `menu` does as well: the thing under it the menu asked for (`MenuSpec.beneath`).
fn beneath(menu: &super::Menu, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<String> {
    let of = menu.beneath?;
    let under = |r: &[f32; 4]| at.0 >= r[0] && at.0 < r[2] && at.1 >= r[1] && at.1 < r[3];
    let presses = drawn.placed.presses();
    let found = presses.iter().rev().find(|(press, r)| press.name.starts_with(of) && !press.off && under(r));
    found.map(|(press, _)| press.name.clone())
}

/// Whether `list` runs across the page.
pub(super) fn flat(list: &str) -> bool {
    ACROSS.iter().any(|across| list.starts_with(across))
}

/// The scrolling boxes at `at` the window moves, from the one on top: of what is open over the page, its own alone.
pub(super) fn lists_at(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Vec<String> {
    let reached = |list: &str| match () {
        () if app.menu.is_some() => list.starts_with("scroll:menu"),
        () if app.palette.is_some() => list.starts_with(palette::LIST),
        () if app.dialog_open() => list.starts_with("scroll:dialog:"),
        () if app.desk.viewing.is_some() => list == viewer::SCROLL,
        () => !list.starts_with(WALL),
    };
    let under = |r: &[f32; 4]| at.0 >= r[0] && at.1 >= r[1] && at.0 < r[2] && at.1 < r[3];
    let lists = drawn.placed.targets(SCROLL).into_iter().rev().filter(|(_, r)| under(r)).map(|(list, _)| list);
    // What is under the first that is not reached is not reached through it.
    lists.take_while(|list| reached(list)).collect()
}

/// Whether the box called `list` has any way left to go, toward its end where `by` is more than nought.
fn moves(app: &App, drawn: &Drawn<'_>, list: &str, by: f32) -> bool {
    // One of which only what is on show is laid out knows its own ends (`ai::lazy`): it is asked as it is moved.
    let Some((_, most)) = drawn.placed.scroll(list) else { return true };
    let at = app.scrolled(list).min(most);
    if by > 0.0 { at < most } else { at > 0 }
}

/// What is called `name` scrolled to where it is seen, in every box it stands in. Whether anything moved.
pub(super) fn into_view(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    drawn.placed.standing(SCROLL, name).unwrap_or_default().into_iter().fold(false, |moved, (list, view, own)| {
        let by = if own[1] < view[1] { own[1] - view[1] } else { (own[3] - view[3]).max(0.0) };
        scroll(app, drawn, &list, by) || moved
    })
}

/// The box called `list` scrolled `pixels` down, held to its ends. Whether it moved.
pub(super) fn scroll(app: &mut App, drawn: &Drawn<'_>, list: &str, pixels: f32) -> bool {
    if !crate::GUESTS_ALONE
        && list.starts_with(ai::SCROLL)
        && let Some(moved) = app.with(|ai: &mut AiState, _| ai.scrolls(list, pixels))
    {
        return moved;
    }
    if let Some(moved) = app.with_dialog(|dialog, _| (After::Stays, dialog.moves(list, pixels))).flatten() {
        return moved;
    }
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
