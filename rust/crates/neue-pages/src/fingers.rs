//! A finger on the builder (`NEUE.md` §1b–§1c): what Kotlin's `CardPointer.touch` and `gapTaps`, `DeckColumn`'s two
//! fingers and `WindowPointer`'s taps of two and three fingers make of a touch screen, read through `DeskTouch`'s table
//! ([`desk_touch`]) and answered by the same card actions the mouse's table is ([`crate::desk`]). Free of any toolkit, so
//! the tests touch the page as a window does.
//!
//! - **A finger on a card** is a tap when it lifts before the hold, a long press when it is held still for the hold, and a
//!   drag past the slop, except a drag along the pool, which scrolls it (`DeskTouch.picksUp`). A deck card is picked up
//!   only past 12 dp (`CarryOffset.PICKUP_DP`).
//! - **Taps are counted by surface** ([`TapBurst`]): the pool, and each deck section. A second tap soon after the first
//!   lift and near it is a double-tap on the **first** card, wherever it landed; in the pool every further tap adds
//!   again. A tap in the gap between a section's cards counts with that section.
//! - **Held, then moved**, a card is picked up after all; on a phone the hold opens the card only once the finger lifts
//!   where it held.
//! - **A carried card rides above the finger** ([`crate::carry::Carry::start_by`]) and lands where it is drawn. A second
//!   finger lets it go home.
//! - **Two fingers on the deck** ([`two_finger`]): apart or together sizes the deck, slid up or down with the groups out
//!   sets their gap, spread past full size hides the pool and the inspector, pinched at full size brings them back.
//! - **Two fingers tapped undo, three redo**, anywhere (`DeskTouch.window`).
//! - **On a phone** a tap opens the card large once no second tap follows ([`desk_touch::PHONE_VIEW_MS`]).
//!
//! What the platform decides is said here as Android's defaults: its touch slop ([`SLOP_DP`]) and its long-press delay
//! ([`LONG_PRESS_MS`]). A device whose settings differ (the accessibility "touch and hold delay") is not read yet.

use neue_core::input::carry_offset;
use neue_core::input::desk_mouse::{MouseAction, MouseTarget};
use neue_core::input::desk_touch::{self, TouchGesture};
use neue_core::input::tap_burst::{TapBurst, TapKind};
use neue_core::input::two_finger::{self, TwoFingerKind};
use neue_core::layout::deck_zoom;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckSection;

use crate::builder::{BuilderState, DECK_WHEEL, DOCK, PANE, POOL_WHEEL, SEARCH, section_word};
use crate::carry::{Carry, Targets};
use crate::desk::{self, Desk, Outcome, Target, View};
use crate::menus;
use crate::phone::PoolStop;

/// Android's touch slop (`ViewConfiguration.getScaledTouchSlop`, `config_viewConfigurationTouchSlop`): 8 dp. Compose on
/// Android reads the same.
pub const SLOP_DP: f32 = 8.0;

/// Android's long-press delay (`ViewConfiguration.getLongPressTimeout`): 400 ms.
pub const LONG_PRESS_MS: i64 = 400;

/// `NeuePreferences.MIN_GAP` and `MAX_GAP`: the groups' gap is held between them.
const GAP_LEAST: f32 = 0.4;
const GAP_MOST: f32 = 3.0;

/// What a finger did, as the window saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FingerPhase {
    /// It touched.
    Down,
    /// It moved.
    Moved,
    /// It lifted.
    Up,
    /// The system took the gesture away (another window, a system gesture): everything it was doing ends.
    Cancelled,
}

/// One finger's event: which finger, what it did, where in pixels of the page, and the event's own time in
/// milliseconds (a steady clock of the platform's, which taps are counted by, as Kotlin counts them by the events'
/// uptimes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finger {
    /// The finger, as the platform numbers it while it is down.
    pub id: i32,
    /// What it did.
    pub phase: FingerPhase,
    /// Where, across, in pixels.
    pub x: f32,
    /// Where, down, in pixels.
    pub y: f32,
    /// The event's time, in milliseconds.
    pub time: i64,
}

/// The surfaces taps are counted on: the pool's grid, and each deck section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Pool,
    Section(DeckSection),
}

impl Surface {
    fn of(target: Target) -> Self {
        match target {
            Target::Pool(_) => Surface::Pool,
            Target::Deck(section, _) => Surface::Section(section),
        }
    }

    fn index(self) -> usize {
        match self {
            Surface::Pool => 0,
            Surface::Section(DeckSection::Main) => 1,
            Surface::Section(DeckSection::Extra) => 2,
            Surface::Section(DeckSection::Side) => 3,
        }
    }
}

/// One surface's taps (`TapSurface`): its burst, and the first card's answer to it.
#[derive(Debug, Clone)]
struct Taps {
    burst: TapBurst,
    /// The card the burst began on, which a double-tap is answered by.
    anchor: Option<(Target, Card)>,
}

/// Where a finger's press stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Before the hold, the slop and the lift.
    Waiting,
    /// Held: its long press is done, and a move past the slop picks the card up after all.
    Held,
    /// Held on a phone: the card opens when the finger lifts here, and a move past the slop is a drag instead.
    HeldUntilLift,
    /// Running along the pool, which it scrolls.
    Scrolling,
    /// Done: nothing it does now is the card's.
    Spent,
}

/// A finger pressed on a card.
#[derive(Debug, Clone)]
struct Press {
    id: i32,
    target: Target,
    card: Card,
    /// Its size as drawn, in pixels.
    size: (i32, i32),
    /// Where it went down, in pixels.
    at: (f32, f32),
    /// When it went down: the event's time, and the hands' clock's.
    event: i64,
    clock: i64,
    phase: Phase,
    /// Where it last was, for a scroll.
    last: (f32, f32),
}

/// A finger pressed where no card is: in a deck section's gaps, or on the pool's paper.
#[derive(Debug, Clone, Copy)]
struct Blank {
    id: i32,
    /// The section whose gaps it is in, or none on the pool.
    section: Option<DeckSection>,
    at: (f32, f32),
    event: i64,
    last: (f32, f32),
    scrolling: bool,
}

/// Two fingers on the deck (`DeckColumn`'s pinch).
#[derive(Debug, Clone, Copy)]
struct Pinch {
    /// How far apart they started, in pixels, and their middle.
    from: f32,
    centre: (f32, f32),
    start_zoom: f32,
    start_gap: f32,
    kind: TwoFingerKind,
}

/// A finger pressed on chrome a tap answers: the search field, or an upright phone's dock's stops.
#[derive(Debug, Clone)]
struct Chrome {
    id: i32,
    name: String,
    at: (f32, f32),
}

/// Fingers tapped together (`WindowPointer`'s `MultiTap`): each finger's down and up times, and the most any travelled.
#[derive(Debug, Clone, Default)]
struct Multi {
    downs: Vec<(i32, i64, (f32, f32))>,
    ups: Vec<(i32, i64)>,
    travel: f32,
}

/// The fingers on the builder.
#[derive(Debug, Clone)]
pub(crate) struct Fingers {
    /// Each finger on the glass: its id and where it is now.
    on: Vec<(i32, (f32, f32))>,
    press: Option<Press>,
    blank: Option<Blank>,
    chrome: Option<Chrome>,
    pinch: Option<Pinch>,
    multi: Multi,
    surfaces: [Taps; 4],
    /// On a phone: the card a tap opens, and when, on the hands' clock (`NeueState.viewSoon`).
    view_soon: Option<(CardId, i64)>,
    /// When more than one finger was last down (`NeueState.fingersAt`): a tap then opens nothing.
    many_at: Option<i64>,
}

impl Default for Fingers {
    fn default() -> Self {
        let taps = |repeats| Taps { burst: TapBurst::new(repeats), anchor: None };
        Fingers {
            on: Vec::new(),
            press: None,
            blank: None,
            chrome: None,
            pinch: None,
            multi: Multi::default(),
            // The pool's taps repeat: each further tap adds again.
            surfaces: [taps(true), taps(false), taps(false), taps(false)],
            view_soon: None,
            many_at: None,
        }
    }
}

fn handled() -> Outcome {
    Outcome { redraw: true, handled: true, ..Outcome::default() }
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn inside(r: [f32; 4], (x, y): (f32, f32)) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// The first box named exactly `name` on the page.
fn named(view: &View<'_>, name: &str) -> Option<[f32; 4]> {
    view.page.targets(name).into_iter().find(|(n, _)| n == name).map(|(_, r)| r)
}

impl Fingers {
    /// Whether the hands should keep time: a press waiting for its hold, or a phone's tap waiting to open its card.
    pub(crate) fn waiting(&self) -> bool {
        self.press.as_ref().is_some_and(|p| matches!(p.phase, Phase::Waiting)) || self.view_soon.is_some()
    }

    /// Whether a finger is on the glass.
    pub(crate) fn touching(&self) -> bool {
        !self.on.is_empty()
    }

    /// One finger's event, against the page as drawn, at `clock` on the hands' clock.
    pub(crate) fn touch(
        &mut self,
        desk: &mut Desk,
        state: &mut BuilderState,
        view: &View<'_>,
        finger: Finger,
        clock: i64,
    ) -> Outcome {
        let at = (finger.x, finger.y);
        match finger.phase {
            FingerPhase::Down => self.down(state, view, finger, clock),
            FingerPhase::Moved => {
                if let Some(on) = self.on.iter_mut().find(|(id, _)| *id == finger.id) {
                    on.1 = at;
                }
                if let Some((_, _, from)) = self.multi.downs.iter().find(|(id, ..)| *id == finger.id) {
                    self.multi.travel = self.multi.travel.max(distance(*from, at));
                }
                if self.on.len() >= 2 {
                    return self.pinched(state, view);
                }
                self.moved(desk, state, view, finger)
            }
            FingerPhase::Up => {
                let was = self.on.len();
                self.on.retain(|(id, _)| *id != finger.id);
                let mut outcome = self.lifted(desk, state, view, finger, clock, was);
                if self.multi.downs.iter().any(|(id, ..)| *id == finger.id) {
                    self.multi.ups.push((finger.id, finger.time));
                }
                if let Some(action) = self.multi_tap(view.frame.density) {
                    let mut ran = Outcome::default();
                    desk.run(state, view, action, &mut ran);
                    outcome.redraw |= ran.redraw;
                    outcome.handled = true;
                }
                if self.on.is_empty() {
                    self.finish_pinch(state);
                }
                outcome
            }
            FingerPhase::Cancelled => {
                self.on = Vec::new();
                self.press = None;
                self.blank = None;
                self.chrome = None;
                self.pinch = None;
                self.multi = Multi::default();
                for taps in &mut self.surfaces {
                    taps.burst.reset();
                }
                // The card in the air goes home.
                let carried = state.carry.take().is_some();
                Outcome { redraw: carried, handled: carried, ..Outcome::default() }
            }
        }
    }

    fn down(&mut self, state: &mut BuilderState, view: &View<'_>, finger: Finger, clock: i64) -> Outcome {
        let at = (finger.x, finger.y);
        if self.on.is_empty() {
            self.multi = Multi::default();
        }
        self.on.push((finger.id, at));
        self.multi.downs.push((finger.id, finger.time, at));
        if self.on.len() > 1 {
            // A second finger: whatever the first was doing to a card, it is not a tap, a hold or a drag, and a card in
            // the air goes home (`touch`'s CANCEL; rec 21).
            self.many_at = Some(clock);
            self.view_soon = None;
            if let Some(press) = self.press.take() {
                self.surfaces[Surface::of(press.target).index()].burst.reset();
            }
            self.blank = None;
            self.chrome = None;
            state.carry = None;
            self.start_pinch(state, view);
            return handled();
        }
        // A finger on the deck or the side column lets go of the search (`releasesTypingOnFinger`).
        let over_pool = named(view, crate::builder::POOL).is_some_and(|pool| inside(pool, at));
        let mut outcome = Outcome::default();
        // A menu open takes the finger: a row is answered as it lifts, and anywhere else closes the menu and is spent.
        if state.menu.is_some() {
            let row = view.page.targets(menus::MENU).into_iter().find(|(_, r)| inside(*r, at)).map(|(name, _)| name);
            if let Some(name) = row {
                self.chrome = Some(Chrome { id: finger.id, name, at });
            } else {
                state.menu = None;
            }
            return handled();
        }
        // The search field, an upright phone's dock's stops and a bar's actions that open a menu: answered as the
        // finger lifts where it went down.
        let chrome = [SEARCH, DOCK, menus::ACTION].into_iter().find_map(|prefix| {
            view.page.targets(prefix).into_iter().find(|(_, r)| inside(*r, at)).map(|(name, _)| name)
        });
        if let Some(name) = chrome {
            self.chrome = Some(Chrome { id: finger.id, name, at });
            return Outcome { handled: true, ..outcome };
        }
        if state.search_focused && !over_pool {
            state.let_go_of_search();
            outcome = handled();
        }
        if let Some((target, rect)) = desk::under_with_box(view, at)
            && let Some(card) = target.card(state)
        {
            let size = ((rect[2] - rect[0]).round() as i32, (rect[3] - rect[1]).round() as i32);
            self.press = Some(Press {
                id: finger.id,
                target,
                card,
                size,
                at,
                event: finger.time,
                clock,
                phase: Phase::Waiting,
                last: at,
            });
            return Outcome { handled: true, ..outcome };
        }
        // No card: a section's gaps, or the pool's paper.
        let section = [DeckSection::Main, DeckSection::Extra, DeckSection::Side]
            .into_iter()
            .find(|s| named(view, &format!("{PANE}{}", section_word(*s))).is_some_and(|r| inside(r, at)));
        let on_pool = named(view, POOL_WHEEL).is_some_and(|r| inside(r, at));
        if section.is_some() || on_pool {
            self.blank = Some(Blank { id: finger.id, section, at, event: finger.time, last: at, scrolling: false });
        }
        outcome
    }

    fn moved(&mut self, desk: &mut Desk, state: &mut BuilderState, view: &View<'_>, finger: Finger) -> Outcome {
        let at = (finger.x, finger.y);
        let density = view.frame.density;
        let slop = SLOP_DP * density;
        // A card in the air follows the finger.
        if let Some(mut carry) = state.carry.take() {
            let targets = Targets::of(state, view.frame, view.page);
            carry.move_to(state, &targets, at);
            state.carry = Some(carry);
            return handled();
        }
        if let Some(blank) = &mut self.blank
            && blank.id == finger.id
        {
            // The pool's paper scrolls the pool, up and down, once the finger is past the slop.
            if blank.section.is_none() {
                if !blank.scrolling && distance(blank.at, at) > slop {
                    blank.scrolling = true;
                    state.let_go_of_search();
                }
                if blank.scrolling {
                    let dy = blank.last.1 - at.1;
                    blank.last = at;
                    return scroll(state, view, dy);
                }
            }
            return Outcome::default();
        }
        let Some(mut press) = self.press.take().filter(|p| p.id == finger.id) else { return Outcome::default() };
        let total = (at.0 - press.at.0, at.1 - press.at.1);
        let travelled = total.0.hypot(total.1);
        let from_deck = press.target.mouse() == MouseTarget::Deck;
        // A deck card is picked up only past 12 dp: a rolled tap moved cards a slot (rec 12).
        let pick_up = if from_deck { slop.max(carry_offset::PICKUP_DP * density) } else { slop };
        let after_hold = slop.max(carry_offset::PICKUP_DP * density);
        let enabled = match press.target {
            Target::Pool(_) => state.remaining(&press.card) > 0,
            Target::Deck(..) => true,
        };
        let outcome = match press.phase {
            Phase::Waiting => {
                if travelled > slop && !desk_touch::picks_up(press.target.mouse(), total.0, total.1, true, false) {
                    // Along the pool: the finger is the scroll's, and the card lets it go.
                    self.surfaces[Surface::of(press.target).index()].burst.reset();
                    press.phase = Phase::Scrolling;
                    state.let_go_of_search();
                    press.last = at;
                    scroll(state, view, press.at.1 - at.1)
                } else if travelled > pick_up {
                    self.surfaces[Surface::of(press.target).index()].burst.reset();
                    if enabled {
                        return self.pick_up(desk, state, view, press, at);
                    }
                    // Not to be carried (no copies left): it scrolls, as the grid would take it.
                    press.phase = Phase::Scrolling;
                    press.last = at;
                    Outcome::default()
                } else {
                    Outcome::default()
                }
            }
            // Held, then moved: picked up after all, Android's own "hold to drag" (1.0.39); on a phone the card it was
            // to open gives way to the drag.
            Phase::Held | Phase::HeldUntilLift if enabled && travelled > after_hold => {
                desk.viewing = None;
                return self.pick_up(desk, state, view, press, at);
            }
            Phase::Scrolling => {
                let dy = press.last.1 - at.1;
                press.last = at;
                if matches!(press.target, Target::Pool(_)) { scroll(state, view, dy) } else { Outcome::default() }
            }
            Phase::Held | Phase::HeldUntilLift | Phase::Spent => Outcome::default(),
        };
        self.press = Some(press);
        outcome
    }

    /// The pressed card lifted onto the finger, at `at`.
    fn pick_up(
        &mut self,
        desk: &mut Desk,
        state: &mut BuilderState,
        view: &View<'_>,
        press: Press,
        at: (f32, f32),
    ) -> Outcome {
        self.view_soon = None;
        desk.viewing = None;
        let targets = Targets::of(state, view.frame, view.page);
        let (from, index) = match press.target {
            Target::Pool(row) => (None, row),
            Target::Deck(section, at) => (Some(section), at),
        };
        let held = (press.card.id, from, index, press.size);
        state.carry = Some(Carry::start_by(state, &targets, held, at, true));
        state.hovered = None;
        self.press = Some(Press { phase: Phase::Spent, ..press });
        handled()
    }

    fn lifted(
        &mut self,
        desk: &mut Desk,
        state: &mut BuilderState,
        view: &View<'_>,
        finger: Finger,
        clock: i64,
        fingers: usize,
    ) -> Outcome {
        let at = (finger.x, finger.y);
        // A card in the air is let go where it is drawn.
        if self.press.as_ref().is_some_and(|p| p.id == finger.id)
            && let Some(mut carry) = state.carry.take()
        {
            self.press = None;
            let targets = Targets::of(state, view.frame, view.page);
            carry.move_to(state, &targets, at);
            carry.drop(state);
            return handled();
        }
        if let Some(chrome) = self.chrome.take_if(|c| c.id == finger.id) {
            if fingers > 1 || distance(chrome.at, at) > SLOP_DP * view.frame.density {
                return Outcome::default();
            }
            if chrome.name == SEARCH {
                // The field takes the keys; the window shows the keyboard for it.
                state.search_focused = true;
                state.prefs.pool_visible = true;
            } else if let Some(stop) = chrome.name.strip_prefix(DOCK) {
                // A deliberate stop wins over the usual return from a search.
                state.let_go_of_search();
                state.prefs.dock = PoolStop::of(stop);
            } else if let Some(rect) = named(view, &chrome.name) {
                // A bar's action or a menu's row: the menu it opens, or what it asks of the platform.
                state.let_go_of_search();
                menus::tap(state, &chrome.name, rect, view.frame.density);
            }
            return handled();
        }
        if let Some(blank) = self.blank.take_if(|b| b.id == finger.id) {
            return self.gap_tap(desk, state, blank, finger, clock, view.frame.density);
        }
        let Some(press) = self.press.take_if(|p| p.id == finger.id) else { return Outcome::default() };
        if fingers > 1 {
            return Outcome::default();
        }
        let phone = state.form.phone();
        match press.phase {
            Phase::Waiting => self.tapped(desk, state, &press, finger.time, clock, view.frame.density),
            // On a phone the hold opens the card as the finger lifts where it held.
            Phase::HeldUntilLift => {
                self.gesture(desk, state, press.target, &press.card, TouchGesture::LongPress, clock, phone);
                handled()
            }
            Phase::Held | Phase::Scrolling | Phase::Spent => Outcome::default(),
        }
    }

    /// A finger up before the hold: a tap, counted with its surface's taps.
    fn tapped(
        &mut self,
        desk: &mut Desk,
        state: &mut BuilderState,
        press: &Press,
        up: i64,
        clock: i64,
        density: f32,
    ) -> Outcome {
        let surface = &mut self.surfaces[Surface::of(press.target).index()];
        surface.burst.press(press.event, press.at.0 / density, press.at.1 / density, 0);
        let result = surface.burst.release(up);
        let phone = state.form.phone();
        if result.kind == TapKind::Tap {
            surface.anchor = Some((press.target, press.card.clone()));
            state.hovered = None;
            self.gesture(desk, state, press.target, &press.card, TouchGesture::Tap, clock, phone);
        } else {
            // A double-tap, or in the pool another add: the first card's, wherever this one landed.
            let (target, card) = surface.anchor.clone().unwrap_or_else(|| (press.target, press.card.clone()));
            self.gesture(desk, state, target, &card, TouchGesture::DoubleTap, clock, phone);
        }
        handled()
    }

    /// A finger lifted from a section's gaps or the pool's paper: in a section's gaps, a second tap is the first card's
    /// double-tap and a first tap is nobody's (`gapTaps`).
    fn gap_tap(
        &mut self,
        desk: &mut Desk,
        state: &mut BuilderState,
        blank: Blank,
        finger: Finger,
        clock: i64,
        density: f32,
    ) -> Outcome {
        let Some(section) = blank.section else { return Outcome::default() };
        if self.on.len() > 1 || distance(blank.at, (finger.x, finger.y)) > SLOP_DP * density {
            self.surfaces[Surface::Section(section).index()].burst.reset();
            return Outcome::default();
        }
        let surface = &mut self.surfaces[Surface::Section(section).index()];
        surface.burst.press(blank.event, blank.at.0 / density, blank.at.1 / density, 0);
        if surface.burst.release(finger.time).kind == TapKind::Tap {
            surface.anchor = None;
            return Outcome::default();
        }
        let Some((target, card)) = surface.anchor.clone() else { return Outcome::default() };
        let phone = state.form.phone();
        self.gesture(desk, state, target, &card, TouchGesture::DoubleTap, clock, phone);
        handled()
    }

    /// `gesture` on `card` at `target`, as `DeskTouch` reads it, through the card actions; on a phone a tap opens the
    /// card once no second tap follows, and anything else a finger does to a card puts that off.
    #[allow(clippy::too_many_arguments)] // The gesture, its card and where, and the phone's own rule.
    fn gesture(
        &mut self,
        desk: &mut Desk,
        state: &mut BuilderState,
        target: Target,
        card: &Card,
        gesture: TouchGesture,
        clock: i64,
        phone: bool,
    ) {
        let Some(action) = desk_touch::resolve(target.mouse(), gesture, false) else { return };
        // `cancelViewSoon(secondTap = …)`: anything but a select or a view puts off the card a tap would open.
        if action != MouseAction::Select && action != MouseAction::View {
            self.view_soon = None;
        }
        desk::act(state, &mut desk.viewing, target, card, action);
        if action == MouseAction::Select
            && phone
            && self.many_at.is_none_or(|at| clock - at >= desk_touch::PHONE_VIEW_MS)
        {
            self.view_soon = Some((card.id, clock + desk_touch::PHONE_VIEW_MS));
        }
    }

    /// Time passed: a press held still for the hold is a long press, and a phone's tap with no second tap opens its card.
    pub(crate) fn tick(
        &mut self,
        state: &mut BuilderState,
        _view: &View<'_>,
        viewing: &mut Option<CardId>,
        clock: i64,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        if let Some((card, due)) = self.view_soon
            && clock >= due
        {
            self.view_soon = None;
            // A two- or three-finger tap is undo or redo, and each finger is also a card's tap: none of them opens it.
            if self.many_at.is_none_or(|at| clock - at >= 2 * desk_touch::PHONE_VIEW_MS) {
                *viewing = Some(card);
                outcome = handled();
            }
        }
        let hold = desk_touch::hold_ms(LONG_PRESS_MS);
        let Some(press) = self.press.as_mut().filter(|p| p.phase == Phase::Waiting && clock - p.clock >= hold) else {
            return outcome;
        };
        self.surfaces[Surface::of(press.target).index()].burst.reset();
        if state.form.phone() {
            // A phone's hold, then a drag up onto the deck, flashed the viewer open under the finger (the red team,
            // 2026-10): it waits for the lift.
            press.phase = Phase::HeldUntilLift;
            return handled();
        }
        press.phase = Phase::Held;
        let (target, card) = (press.target, press.card.clone());
        if let Some(action) = desk_touch::resolve(target.mouse(), TouchGesture::LongPress, false) {
            desk::act(state, viewing, target, &card, action);
        }
        handled()
    }

    /// Two fingers down: over the deck they are its pinch.
    fn start_pinch(&mut self, state: &BuilderState, view: &View<'_>) {
        self.pinch = None;
        let [(_, a), (_, b)] = self.on[..] else { return };
        let over_deck = named(view, DECK_WHEEL).is_some_and(|deck| inside(deck, a) && inside(deck, b));
        if !over_deck {
            return;
        }
        self.pinch = Some(Pinch {
            from: distance(a, b),
            centre: (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1)),
            start_zoom: state.prefs.deck_zoom,
            start_gap: state.prefs.group_gap,
            kind: TwoFingerKind::Nothing,
        });
    }

    /// Two fingers moved: decided over their first 12 dp, then the deck's size, the groups' gap or the panes.
    fn pinched(&mut self, state: &mut BuilderState, view: &View<'_>) -> Outcome {
        let Some(pinch) = &mut self.pinch else { return Outcome::default() };
        let [(_, a), (_, b), ..] = self.on[..] else { return Outcome::default() };
        let density = view.frame.density;
        let phone = state.form.phone();
        let apart = distance(a, b);
        let middle = (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1));
        let ratio = if pinch.from > 0.0 { apart / pinch.from } else { 1.0 };
        if matches!(pinch.kind, TwoFingerKind::Nothing | TwoFingerKind::Zoom) {
            let next = two_finger::classify(
                pinch.from / density,
                apart / density,
                (middle.0 - pinch.centre.0) / density,
                (middle.1 - pinch.centre.1) / density,
                state.groups_on,
                !phone && pinch.start_zoom >= 1.0 - 1e-3,
                !phone && !state.prefs.pool_visible && !state.prefs.inspector_visible,
            );
            if next != TwoFingerKind::Nothing {
                pinch.kind = next;
            }
        }
        match pinch.kind {
            // A phone changes one size as the fingers lift (`PhoneCardSize.pinch`), which the preview has no sizes for.
            TwoFingerKind::Zoom if !phone => {
                state.prefs.deck_zoom = zoom(pinch.start_zoom * ratio);
            }
            TwoFingerKind::Gap => {
                let dy = (middle.1 - pinch.centre.1) / density;
                let gap = pinch.start_gap + dy / two_finger::GAP_STEP_DP * two_finger::GAP_STEP;
                state.prefs.group_gap = if gap.is_finite() { gap.clamp(GAP_LEAST, GAP_MOST) } else { 1.0 };
            }
            // Undone while the fingers are down; the panes answer as they lift.
            TwoFingerKind::HidePanes | TwoFingerKind::ShowPanes => state.prefs.deck_zoom = pinch.start_zoom,
            TwoFingerKind::Zoom | TwoFingerKind::Nothing => return Outcome { handled: true, ..Outcome::default() },
        }
        handled()
    }

    /// Every finger up: a spread or a pinch at full size hides or brings back the panes.
    fn finish_pinch(&mut self, state: &mut BuilderState) {
        let Some(pinch) = self.pinch.take() else { return };
        match pinch.kind {
            TwoFingerKind::HidePanes => {
                state.prefs.pool_visible = false;
                state.prefs.inspector_visible = false;
            }
            TwoFingerKind::ShowPanes => {
                state.prefs.pool_visible = true;
                state.prefs.inspector_visible = true;
            }
            TwoFingerKind::Zoom | TwoFingerKind::Gap | TwoFingerKind::Nothing => {}
        }
    }

    /// Every finger of a tap up: two together undo, three redo (`MultiTap.classify`, `DeskTouch.window`).
    fn multi_tap(&mut self, density: f32) -> Option<neue_core::input::desk_shortcuts::DeskAction> {
        let multi = &self.multi;
        if multi.downs.is_empty() || multi.ups.len() != multi.downs.len() {
            return None;
        }
        let downs: Vec<i64> = multi.downs.iter().map(|(_, at, _)| *at).collect();
        let ups: Vec<i64> = multi
            .downs
            .iter()
            .filter_map(|(id, ..)| multi.ups.iter().find(|(up, _)| up == id).map(|(_, at)| *at))
            .collect();
        let gesture = two_finger::classify_taps(&downs, &ups, multi.travel, SLOP_DP * density);
        self.multi = Multi::default();
        let gesture = gesture?;
        desk_touch::WINDOW.iter().find(|w| w.gesture == gesture).map(|w| w.action)
    }
}

/// `deckZoom` as `NeuePreferences.sanitised` holds it.
fn zoom(wanted: f32) -> f32 {
    if wanted.is_finite() { wanted.clamp(deck_zoom::MIN, 1.0) } else { 1.0 }
}

/// The pool scrolled `pixels` down its results by a finger (the lazy grid's own drag).
fn scroll(state: &mut BuilderState, view: &View<'_>, pixels: f32) -> Outcome {
    let Some(grid) = desk::pool_grid(state, view) else { return Outcome::default() };
    if pixels == 0.0 || !pixels.is_finite() {
        return Outcome { handled: true, ..Outcome::default() };
    }
    let before = grid.pixels(&state.pool_scroll);
    state.pool_scroll = grid.scrolled(&state.pool_scroll, pixels);
    let moved = grid.pixels(&state.pool_scroll) != before;
    Outcome { redraw: moved, handled: true, ..Outcome::default() }
}
