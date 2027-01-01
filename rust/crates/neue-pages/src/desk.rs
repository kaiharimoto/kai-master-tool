//! The builder's hands: a pointer's presses and moves, and the keys, made into what the Kotlin app makes of them. One
//! [`Desk::dispatch`] for every way in, the window's events and a test's script alike, free of any toolkit.
//!
//! - **What a press is over** is asked of the page as laid out ([`Placed::hit`]): the card painted on top at that point,
//!   a raised card where it is drawn.
//! - **What a gesture is** follows `CardPointer.cardPointer`: a primary press selects at once, then is a click when it
//!   comes up, a drag once it passes the slop, or a hold after [`desk_mouse::HOLD_MS`] of stillness; a second press on
//!   the same card within [`desk_mouse::DOUBLE_CLICK_MS`] is a double-click; a secondary press is a right-click when it
//!   comes up before the hold, else a right-hold, with Shift read as it went down.
//! - **What a gesture does** is the ported table's ([`desk_mouse::resolve`]) and `CardActions.onPool` / `onDeck`'s,
//!   through the builder's edits ([`crate::edits`]); a drag is [`Carry`].
//! - **What a key does** is the ported shortcut table's ([`desk_shortcuts::resolve`]) in the builder's context, then the
//!   window's `run(action)` for the actions the builder answers; a key nothing binds types into a focused search.
//! - **What the wheel does** is the pool's lazy grid's and `DeckBody`'s: over the pool it scrolls the results as Compose's
//!   desktop scrolls a list ([`Wheel`]), over the deck it sizes the deck a notch at a time (`DeckZoom.wheel`), and with
//!   Shift and the groups out it sets the gap between them (`DeckColumn.kt`'s `onPointer(Scroll)`).

use std::borrow::Cow;

use neue_core::input::back_chain::{self, BackFlags, Unwind};
use neue_core::input::carry_offset;
use neue_core::input::desk_mouse::{self, MouseAction, MouseGesture, MouseTarget};
use neue_core::input::desk_shortcuts::{self, DeskAction, DeskContext};
use neue_core::input::key_chord::KeyChord;
use neue_core::layout::deck_zoom;
use neue_core::layout::grid_step::{self, StepDirection};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckSection;
use neue_kit::layout::Placed;
use neue_kit::reader::Does;

use crate::builder::{
    Arrangement, BuilderState, DECK_SCROLL, DECK_WHEEL, Frame, POOL_WHEEL, PoolGrid, Selection, TARGET, WHEEL,
    section_word,
};
use crate::carry::{Carry, Targets};
use crate::cursor::{self, Caption};
use crate::feel::Event;
use crate::fingers::{self, Finger, FingerPhase, Fingers};
use crate::lean::Motion;
use crate::shell::Field;
use crate::{panes, phone};

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The primary, the left on most mice.
    Primary,
    /// The secondary, the right.
    Secondary,
    /// The wheel pressed: only what says it has a use for it hears it ([`crate::shell::Page::middle`]).
    Middle,
}

/// One thing the hands did. Positions are pixels of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input<'a> {
    /// The pointer moved to `x`, `y`.
    Moved(f32, f32),
    /// A button went down at `x`, `y`, with Shift held or not.
    Pressed(f32, f32, Button, bool),
    /// A button came up at `x`, `y`.
    Released(f32, f32, Button),
    /// The pointer left the window.
    Left,
    /// The window lost the focus, and may never be told that a button came up: what it held goes back where it was.
    Lost,
    /// A key went down: its name as the shortcut table names keys (`z`, `slash`, `delete`, `left`), and Ctrl (or
    /// Command), Shift and Alt.
    Key(&'a str, bool, bool, bool),
    /// The same, for a key held down that says itself again: only a row that repeats, or a field, hears it.
    Again(&'a str, bool, bool, bool),
    /// A key came up, by its name; or, with none, whatever is down is let go of, as when the window loses the keyboard and
    /// will not hear it come up.
    LetGo(Option<&'a str>),
    /// Words typed, for a field that has the keys.
    Typed(&'a str),
    /// The search's whole text as an input method holds it now (Android's `GameTextInput`), for a field that has the
    /// keys: what it says replaces what the search said.
    Query(&'a str),
    /// The wheel turned, where the pointer is.
    Wheel(Wheel),
    /// An action chosen from the system's own menu bar (a Mac's): another way to press its key, so it does what the key would
    /// where the window stands, and nothing where the key would not.
    Chosen(DeskAction),
    /// The modifiers held changed, for a press that reads more of them than Shift.
    Holding(Holding),
    /// Time passed, for a press held still.
    Tick,
    /// Something a screen reader asked of what it was told stands on the page ([`neue_kit::reader`]).
    Asked(&'a Does, Ask),
    /// A finger on a touch screen ([`crate::fingers`]): read by `DeskTouch`'s table, never the mouse's.
    Finger(Finger),
}

/// How much of what a list shows a reader's ask moves it on by, so that its last line is seen again as its first.
pub const MOST_OF: f32 = 0.8;

/// What a screen reader asks of a thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// To be pressed.
    Press,
    /// Its other press: a right-click's.
    Other,
    /// The keys put on it.
    Focus,
    /// To be brought into view.
    Show,
    /// A list, on by most of what it shows.
    On,
    /// And back.
    Back,
}

/// The modifiers held: Ctrl (or Command), Shift and Alt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Holding {
    /// Ctrl, or Command.
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt.
    pub alt: bool,
}

/// Whose scroll configuration turns a wheel's notches into pixels of a list (Compose's desktop `ScrollConfig`,
/// `DesktopScrollable.desktop.kt` in foundation-desktop 1.11.1, chosen by `DesktopPlatform.Current`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelSystem {
    /// `LinuxGnomeConfig`: a notch is the square root of the list's height.
    Linux,
    /// `WindowsWinUIConfig`: a notch is a twentieth of the list's height.
    Windows,
    /// `MacOSCocoaConfig`: a notch is 10 dp.
    Mac,
    /// Foundation's own on Android (`AndroidConfig`): a notch is `ViewConfiguration`'s scroll factor, 64 dp.
    Android,
}

/// A turn of the wheel as a window hands it to Compose (`ComposeSceneMediator.onMouseWheelEvent`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wheel {
    /// Notches turned, positive down the page (AWT's `preciseWheelRotation`).
    pub notches: f32,
    /// Shift held: the turn goes across the page, which a list that scrolls down takes as nothing ([`Wheel::across`]).
    pub shift: bool,
    /// Whose scroll configuration.
    pub system: WheelSystem,
    /// Lines a notch (AWT's `MouseWheelEvent.getScrollAmount`): 3 from X11, the system's setting on Windows, and 1 for an
    /// event with no AWT event behind it, as the studio's are (`DesktopScrollable_desktopKt.getScrollAmount`).
    pub lines: f32,
}

impl Wheel {
    /// The pixels down a list `height` pixels tall at `density` the turn scrolls it, negative up: the scroll config's
    /// step for the system, times the lines a notch (`calculateMouseWheelScroll`).
    pub fn pixels(&self, height: i32, density: f32) -> f32 {
        let step = match self.system {
            WheelSystem::Linux => f64::from(height as f32).sqrt() as f32,
            WheelSystem::Windows => height as f32 / 20.0,
            WheelSystem::Mac => 10.0 * density,
            WheelSystem::Android => 64.0 * density,
        };
        self.notches * step * self.lines
    }

    /// Whether the turn goes across the page: with Shift, as AWT has it. Android's never does.
    pub fn across(&self) -> bool {
        self.shift && self.system != WheelSystem::Android
    }
}

/// `NeuePreferences.MIN_GAP` and `MAX_GAP`: the groups' gap is held between them when it is set (`sanitised`).
const GAP_LEAST: f32 = 0.4;
const GAP_MOST: f32 = 3.0;

/// How much of the groups' gap a notch of Shift and the wheel takes off (`DeckColumn.kt`: `groupGap - step * 0.15f`).
const GAP_NOTCH: f32 = 0.15;

/// The page as it is drawn, for a dispatch to find what the pointer is over.
pub struct View<'a> {
    /// The page laid out.
    pub page: &'a Placed,
    /// Where its panes and the deck's cards stand.
    pub frame: &'a Frame,
}

/// What a dispatch did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Facts, each read alone.
pub struct Outcome {
    /// Anything that is drawn changed: draw the page again.
    pub redraw: bool,
    /// Only what is read as the page is painted changed: paint it again as it is laid out.
    pub repaint: bool,
    /// The deck or its groups changed: what Auto save waits on.
    pub edited: bool,
    /// The person asked for the deck to be saved (`Ctrl S`).
    pub save: bool,
    /// The input was the builder's, and nothing else should take it.
    pub handled: bool,
}

impl Outcome {
    /// With what something else did too.
    pub fn with(&mut self, other: Outcome) {
        self.redraw |= other.redraw;
        self.repaint |= other.repaint;
        self.edited |= other.edited;
        self.save |= other.save;
        self.handled |= other.handled;
    }

    /// Taken, and drawn again.
    pub fn done() -> Self {
        Outcome { redraw: true, handled: true, ..Outcome::default() }
    }

    /// Taken, with nothing to draw.
    pub fn taken() -> Self {
        Outcome { handled: true, ..Outcome::default() }
    }
}

/// What a card under the pointer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// A card of the pool, by its place in the results.
    Pool(usize),
    /// A card of the deck, by section and position.
    Deck(DeckSection, usize),
}

impl Target {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        let rest = name.strip_prefix(TARGET)?;
        let (place, at) = rest.split_once(':')?;
        let at: usize = at.parse().ok()?;
        Some(match place {
            "pool" => Target::Pool(at),
            "main" => Target::Deck(DeckSection::Main, at),
            "extra" => Target::Deck(DeckSection::Extra, at),
            "side" => Target::Deck(DeckSection::Side, at),
            _ => return None,
        })
    }

    /// What it is called on the page.
    fn name(self) -> String {
        match self {
            Target::Pool(at) => format!("{TARGET}pool:{at}"),
            Target::Deck(section, at) => format!("{TARGET}{}:{at}", section_word(section)),
        }
    }

    pub(crate) fn mouse(self) -> MouseTarget {
        match self {
            Target::Pool(_) => MouseTarget::Pool,
            Target::Deck(..) => MouseTarget::Deck,
        }
    }

    /// The card it holds, and its size as drawn.
    pub(crate) fn card(self, state: &BuilderState) -> Option<Card> {
        match self {
            Target::Pool(row) => state.results().0.get(row).map(|c| (*c).clone()),
            Target::Deck(section, at) => {
                state.deck.section(section).get(at).and_then(|id| state.card_of(*id)).map(Cow::into_owned)
            }
        }
    }
}

/// A press in progress.
#[derive(Debug, Clone)]
struct Press {
    target: Target,
    card: Card,
    button: Button,
    shift: bool,
    at: (f32, f32),
    size: (i32, i32),
    time: i64,
    /// Waiting to be a click, a drag or a hold; or spent, when what it does is done.
    waiting: bool,
}

/// `touchSlop` (18 dp on the desktop) times Compose's mouse share of it (`mouseSlop` / `defaultTouchSlop`, 0.125 dp
/// over 18): how far a mouse moves before a press is a drag.
const MOUSE_SLOP: f32 = 0.125;

/// The builder's hands: where the pointer is, the press in progress, and the last click on each card.
#[derive(Debug, Default)]
pub struct Desk {
    pointer: Option<(f32, f32)>,
    press: Option<Press>,
    last_click: Option<(Target, i64)>,
    /// The card opened large by a hold (`NeueState.viewing`).
    pub viewing: Option<CardId>,
    /// The cursor's caption, while the pointer is over something that says one.
    pub caption: Option<Caption>,
    /// The fingers on a touch screen.
    fingers: Fingers,
    /// When a card carried to the deck's edge last scrolled it.
    scrolled_at: Option<i64>,
    /// Whether one is there.
    at_edge: bool,
    /// The finger on the deck, for what leans under it.
    finger: Option<(f32, f32)>,
    /// How the deck leans, and the clock it was last moved at.
    motion: Motion,
    now: i64,
}

impl Desk {
    /// No pointer yet, nothing pressed.
    pub fn new() -> Self {
        Desk::default()
    }

    /// The page is turned: nothing of it is under the pointer any more, and what leaned lies flat.
    pub(crate) fn leave(&mut self, state: &mut BuilderState) {
        (self.pointer, self.finger, self.press) = (None, None, None);
        (self.caption, state.hovered, state.pointed) = (None, None, None);
        self.motion = Motion::default();
        state.lean.lie_flat();
        // Its card has left the page: a card in the air goes home (`CarryCancelTest`).
        state.carry = None;
    }

    /// Where the pointer is, if it is over the window.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer
    }

    /// The page left with the pointer, a button or a finger still on it: whatever they were doing ends, a card in the air is
    /// put back where it was, and no card is under the pointer until the page is come back to ([`Desk::point`]).
    pub fn put_down(&mut self, state: &mut BuilderState) {
        *self = Desk { last_click: self.last_click.take(), ..Desk::default() };
        (state.carry, state.hovered, state.pointed) = (None, None, None);
        state.sizing.rest();
        state.opening.get_mut().rest();
    }

    /// The page come back to with the pointer already over it, where it may be still: the wheel turns what is under it.
    pub fn point(&mut self, pointer: Option<(f32, f32)>) {
        self.pointer = pointer;
    }

    /// A mouse's press the system took back (Android's `ACTION_CANCEL`): nothing is clicked or held, and a card in the air is
    /// where it was.
    pub fn cut_off(&mut self, state: &mut BuilderState) {
        (self.press, state.carry) = (None, None);
    }

    /// Whether a button is held over a card, for the triangle drawn hollow.
    pub fn holding(&self) -> bool {
        self.press.is_some()
    }

    /// The caption as the pointer, where it is now over the page as drawn, should show it (`NeueCursor.refresh`): none
    /// while a card is carried or the pointer is out of the window. Whether it changed.
    fn refresh_caption(&mut self, state: &BuilderState, view: &View<'_>) -> bool {
        let next = match self.pointer.filter(|_| state.carry.is_none()) {
            None => None,
            Some(at) => {
                let found = under_named(view, at);
                let target = found.as_ref().and_then(|(t, name, rect)| {
                    t.card(state).map(|card| (name.clone(), cursor::card_target(&card.name, *rect)))
                });
                let (hook, target) = match &target {
                    Some((name, t)) => (name.as_str(), Some(t)),
                    None => ("", None),
                };
                cursor::caption(self.caption.as_ref(), (hook, target), None, at, view.frame.density)
            }
        };
        let changed = next != self.caption;
        self.caption = next;
        changed
    }

    /// When a card being pressed is held, on the clock [`Desk::dispatch`] is given: [`Input::Tick`] is wanted then. The same
    /// for a finger's tap, which opens a card on a phone once no second tap follows. None while neither is on its way.
    pub fn wakes(&self) -> Option<i64> {
        let press = self.press.as_ref().filter(|p| p.waiting).map(|p| p.time + desk_mouse::HOLD_MS);
        press.into_iter().chain(self.fingers.wakes()).chain(self.motion.wakes(self.now)).min()
    }

    /// Whether a finger is on the glass.
    pub fn touching(&self) -> bool {
        self.fingers.touching()
    }

    /// One input at `time` (milliseconds on any steady clock), against the page as drawn now.
    pub fn dispatch(&mut self, state: &mut BuilderState, view: &View<'_>, input: Input<'_>, time: i64) -> Outcome {
        let before = (state.deck.clone(), state.groups.clone(), state.groups_on);
        self.now = time;
        if let Input::Finger(finger) = input {
            let on = matches!(finger.phase, FingerPhase::Down | FingerPhase::Moved);
            self.finger = on.then_some((finger.x, finger.y));
        }
        let mut outcome = match input {
            Input::Moved(x, y) => self.moved(state, view, (x, y), time),
            Input::Pressed(x, y, button, shift) => self.pressed(state, view, (x, y), button, shift, time),
            Input::Released(x, y, button) => self.released(state, view, (x, y), button, time),
            Input::Left => {
                self.pointer = None;
                let caption = self.caption.take().is_some();
                let pointed = state.pointed.take().is_some();
                let redraw = state.hovered.take().is_some() || pointed;
                Outcome { redraw, repaint: caption, ..Outcome::default() }
            }
            Input::Lost => {
                self.press = None;
                let carried = state.carry.take().is_some();
                Outcome { redraw: carried, handled: carried, ..Outcome::default() }
            }
            // `+` is Shift and `=` on most layouts; zoom means the same either way (`DeskKeys.chord`).
            Input::Key(key, ctrl, shift, alt) | Input::Again(key, ctrl, shift, alt) => {
                self.key(state, view, KeyChord { key, ctrl, shift: shift && key != "equals", alt })
            }
            Input::Typed(words) => typed(state, view, words),
            Input::Query(words) if state.search_focused && words != state.query => {
                set_query(state, view, words.to_string())
            }
            // An action of the system's menu is the window's own to answer, and nothing here lasts as long as a key is held.
            Input::Query(_) | Input::Chosen(_) | Input::Holding(_) | Input::Asked(..) | Input::LetGo(_) => {
                Outcome::default()
            }
            Input::Wheel(wheel) => self.wheel(state, view, wheel),
            Input::Tick => {
                let mut outcome = self.tick(state, view, time);
                let fingers = self.fingers.tick(state, view, &mut self.viewing, time);
                outcome.redraw |= fingers.redraw;
                outcome.handled |= fingers.handled;
                outcome
            }
            Input::Finger(finger) => {
                let mut fingers = std::mem::take(&mut self.fingers);
                let outcome = fingers.touch(self, state, view, finger, time);
                self.fingers = fingers;
                outcome
            }
        };
        self.lean(state, view, time);
        if matches!(input, Input::Tick) {
            outcome.repaint |= self.motion.step(&state.lean, time);
        }
        if (&state.deck, &state.groups, state.groups_on) != (&before.0, &before.1, before.2) {
            outcome.edited = true;
            outcome.redraw = true;
        }
        outcome
    }

    /// What leans is told what the hands do now.
    fn lean(&mut self, state: &BuilderState, view: &View<'_>, time: i64) {
        let on_deck = |at: &(f32, f32)| view.page.hit(WHEEL, at.0, at.1).is_some_and(|over| over == DECK_WHEEL);
        let hover = self.pointer.or(self.finger).filter(on_deck);
        let carry = state.carry.as_ref().map(|carry| carry.pointer);
        let mouse = self.press.as_ref().filter(|press| press.waiting).map(|press| (press.target, desk_mouse::HOLD_MS));
        let pressed = mouse.or(self.fingers.pressed()).map(|(target, hold)| (target.name(), hold));
        self.motion.follow(&state.lean, (hover, carry, pressed), state.still || crate::motion::still(), time);
    }

    /// After the page is laid out again: the card under a pointer that did not move, as Compose's synthetic move
    /// tells the cards after a layout.
    pub fn settle(&mut self, state: &mut BuilderState, view: &View<'_>) -> bool {
        self.motion.laid_out(&state.lean, state.still || crate::motion::still());
        // The pool's scroll as the grid's measure leaves it: on the first line laid out now, its rows' width as they are.
        let tucked = state.follow_width() | state.dock.follow(view.frame.dock.as_ref()) | follow_deck(state, view);
        if let Some(read) = state.inspected().map(|card| card.id) {
            state.last_read = Some(read);
        }
        if let Some(grid) = pool_grid(state, view) {
            let pixels = grid.pixels(&state.pool_scroll);
            state.pool_scroll = grid.position(pixels, state.pool_scroll.rest);
        }
        if self.press.as_ref().is_some_and(|p| p.waiting) || state.carry.is_some() {
            return tucked;
        }
        // With no pointer over the page, what is read is as whoever has it left it: a card in Ai's panel, or none.
        let hovered = match self.pointer {
            Some(at) => under(view, at).and_then(|t| t.card(state)).map(|c| c.id),
            None => state.hovered,
        };
        let pointed = self.pointer.and_then(|at| under_named(view, at)).map(|(_, name, _)| name);
        let changed = hovered != state.hovered || pointed != state.pointed;
        state.hovered = hovered;
        state.pointed = pointed;
        // The caption is painted over the page as it is laid out, and nothing in it is laid out by it.
        self.refresh_caption(state, view);
        changed || tucked
    }

    fn moved(&mut self, state: &mut BuilderState, view: &View<'_>, at: (f32, f32), time: i64) -> Outcome {
        self.pointer = Some(at);
        let mut outcome = Outcome::default();
        if let Some(mut carry) = state.carry.take() {
            let targets = Targets::of(state, view.frame, view.page);
            carry.move_to(state, &targets, at);
            state.carry = Some(carry);
            self.near_edge(state, view);
            return Outcome { redraw: true, handled: true, ..outcome };
        }
        if let Some(press) = self.press.clone().filter(|p| p.waiting) {
            if press.button == Button::Primary {
                let (dx, dy) = (at.0 - press.at.0, at.1 - press.at.1);
                let slop = MOUSE_SLOP * view.frame.density;
                if time - press.time >= desk_mouse::HOLD_MS {
                    outcome = self.hold(state, time);
                } else if (dx * dx + dy * dy).sqrt() > slop {
                    // Past the slop: a drag, where the card may be carried (a pool card while copies remain).
                    let enabled = match press.target {
                        Target::Pool(_) => state.remaining(&press.card) > 0,
                        Target::Deck(..) => true,
                    };
                    if let Some(p) = &mut self.press {
                        p.waiting = false;
                    }
                    if enabled {
                        // A drag is not the second half of a double-click.
                        self.last_click = None;
                        let targets = Targets::of(state, view.frame, view.page);
                        let (from, index) = match press.target {
                            Target::Pool(row) => (None, row),
                            Target::Deck(section, at) => (Some(section), at),
                        };
                        let held = (press.card.id, from, index, press.size);
                        state.carry = Some(Carry::start(state, &targets, held, at));
                        return Outcome { redraw: true, handled: true, ..Outcome::default() };
                    }
                }
            }
            return Outcome { handled: true, ..outcome };
        }
        // Hover: the card under the pointer is read in the side column, and the cursor says what a press does.
        let hovered = under(view, at).and_then(|t| t.card(state)).map(|c| c.id);
        let pointed = under_named(view, at).map(|(_, name, _)| name);
        if hovered != state.hovered || pointed != state.pointed {
            state.hovered = hovered;
            state.pointed = pointed;
            outcome.redraw = true;
        }
        // Painted over the page, it lays none of it out.
        outcome.repaint |= self.refresh_caption(state, view);
        outcome
    }

    fn pressed(
        &mut self,
        state: &mut BuilderState,
        view: &View<'_>,
        at: (f32, f32),
        button: Button,
        shift: bool,
        time: i64,
    ) -> Outcome {
        self.pointer = Some(at);
        if panes::past_layer(view.page, at) == Some(true) {
            // A press past the pane that is out over the deck is spent on putting it away.
            state.tuck_away();
            return Outcome::done();
        }
        let Some((target, rect)) = under_with_box(view, at) else { return Outcome::default() };
        let Some(card) = target.card(state) else { return Outcome::default() };
        let size = ((rect[2] - rect[0]).round() as i32, (rect[3] - rect[1]).round() as i32);
        let mut press = Press { target, card, button, shift, at, size, time, waiting: true };
        let mut outcome = Outcome { redraw: true, handled: true, ..Outcome::default() };
        if button == Button::Primary {
            if let Some((last, then)) = self.last_click
                && last == target
                && time - then < desk_mouse::DOUBLE_CLICK_MS
            {
                self.last_click = None;
                let gesture = if shift { MouseGesture::ShiftDoubleClick } else { MouseGesture::DoubleClick };
                fire(state, &mut self.viewing, &press, gesture);
                press.waiting = false;
            } else {
                self.last_click = Some((target, time));
                fire(state, &mut self.viewing, &press, MouseGesture::Click);
            }
        }
        if press.waiting || button == Button::Primary {
            self.press = Some(press);
        }
        outcome.redraw = true;
        outcome
    }

    fn released(
        &mut self,
        state: &mut BuilderState,
        view: &View<'_>,
        at: (f32, f32),
        button: Button,
        time: i64,
    ) -> Outcome {
        self.pointer = Some(at);
        if let Some(carry) = state.carry.take() {
            self.press = None;
            let mut carry = carry;
            let targets = Targets::of(state, view.frame, view.page);
            carry.move_to(state, &targets, at);
            carry.drop(state);
            return Outcome { redraw: true, handled: true, ..Outcome::default() };
        }
        let Some(press) = self.press.take().filter(|p| p.button == button) else { return Outcome::default() };
        if !press.waiting {
            return Outcome { handled: true, ..Outcome::default() };
        }
        let held = time - press.time >= desk_mouse::HOLD_MS;
        match button {
            Button::Secondary => {
                let gesture = match (held, press.shift) {
                    (true, _) => MouseGesture::RightHold,
                    (false, true) => MouseGesture::ShiftRightClick,
                    (false, false) => MouseGesture::RightClick,
                };
                fire(state, &mut self.viewing, &press, gesture);
            }
            // Up before the hold: the click it was is already done. Held still past it: the hold, then the lift.
            Button::Primary if held => {
                self.press = Some(press);
                let outcome = self.hold(state, time);
                self.press = None;
                return outcome;
            }
            Button::Primary | Button::Middle => {}
        }
        Outcome { redraw: true, handled: true, ..Outcome::default() }
    }

    /// The wheel where the pointer is: the pool's grid scrolls, the deck is sized, or with Shift and the groups out the
    /// gap between them is set.
    fn wheel(&mut self, state: &mut BuilderState, view: &View<'_>, wheel: Wheel) -> Outcome {
        let Some((x, y)) = self.pointer else { return Outcome::default() };
        let Some(over) = view.page.hit(WHEEL, x, y) else { return Outcome::default() };
        // Under a pane that is out over the deck nothing turns.
        if panes::past_layer(view.page, (x, y)).is_some_and(|past| past || over != POOL_WHEEL) {
            return Outcome::default();
        }
        if over == POOL_WHEEL {
            // A list down the page takes the turn's part down the page: across, with Shift, there is none.
            let Some(grid) = pool_grid(state, view).filter(|_| !wheel.across()) else { return Outcome::default() };
            let pixels = wheel.pixels(grid.viewport, view.frame.density);
            // `isLowScrollingDelta`: less than half a pixel does nothing.
            if pixels.is_nan() || pixels.abs() < 0.5 {
                return Outcome::default();
            }
            let moved = state.run_pool(&grid, pixels);
            if moved && state.carry.is_none() && self.press.as_ref().is_none_or(|press| !press.waiting) {
                // The card that comes under the pointer is read with the page the turn lays out, and not with one more after it.
                let origin = view.page.targets(POOL_WHEEL).into_iter().find(|(name, _)| name == POOL_WHEEL);
                let on = origin.and_then(|(_, r)| grid.item_at(&state.pool_scroll, (x - r[0], y - r[1])));
                state.hovered = on.and_then(|at| Target::Pool(at).card(state)).map(|card| card.id);
                state.pointed = on.map(|at| Target::Pool(at).name());
            }
            return Outcome { redraw: moved, handled: true, ..Outcome::default() };
        }
        // The deck: never while a card is carried (`drag.held != null`).
        if over != DECK_WHEEL || state.carry.is_some() || wheel.notches == 0.0 {
            return Outcome::default();
        }
        let step = wheel.notches;
        if wheel.shift && state.groups_on {
            let gap = state.prefs.group_gap - step * GAP_NOTCH;
            state.prefs.group_gap = if gap.is_finite() { gap.clamp(GAP_LEAST, GAP_MOST) } else { 1.0 };
        } else {
            let from = state.prefs.deck_zoom;
            let to = deck_zoom::wheel(from, step);
            if to.to_bits() != from.to_bits() {
                state.sizing.turned(from);
                state.prefs.deck_zoom = to;
            }
        }
        Outcome { redraw: true, handled: true, ..Outcome::default() }
    }

    fn tick(&mut self, state: &mut BuilderState, view: &View<'_>, time: i64) -> Outcome {
        let mut outcome = match &self.press {
            Some(p) if p.waiting && time - p.time >= desk_mouse::HOLD_MS => self.hold(state, time),
            _ => Outcome::default(),
        };
        outcome.redraw |= state.dock.step(time) | self.carried_past(state, view, time);
        outcome.redraw |= state.sizing.step(state.prefs.deck_zoom, time);
        outcome.redraw |= state.opening.get_mut().step(time);
        outcome
    }

    /// A card carried near the top or the bottom of a deck that scrolls scrolls it (`DeckBody`'s autoscroll), as fast as it
    /// is near, and lands anew where the deck then stands.
    fn carried_past(&mut self, state: &mut BuilderState, view: &View<'_>, time: i64) -> bool {
        let Some(speed) = edge_speed(state, view) else {
            (self.scrolled_at, self.at_edge) = (None, false);
            return false;
        };
        let since = self.scrolled_at.replace(time).map_or(16, |last| (time - last).clamp(0, 64));
        let moved = fingers::scroll_deck(state, view, speed * since as f32 / 16.0).redraw;
        if let Some(mut carry) = state.carry.take() {
            let at = carry.pointer;
            carry.move_to(state, &Targets::of(state, view.frame, view.page), at);
            state.carry = Some(carry);
        }
        moved
    }

    /// A card carried to a deck's edge asks for its first frame.
    pub(crate) fn near_edge(&mut self, state: &BuilderState, view: &View<'_>) {
        self.at_edge |= edge_speed(state, view).is_some();
    }

    /// Whether something of the page is on its way, and the next frame is wanted: the dock to its stop, the deck to
    /// the size the wheel gave it, the groups' gaps open or shut, or one a carried card scrolls.
    pub(crate) fn moving(&self, state: &BuilderState) -> bool {
        state.dock.moving() || state.sizing.moving() || state.opening.borrow().moving() || self.at_edge
    }

    /// A press held still for the hold: once, then it is spent.
    fn hold(&mut self, state: &mut BuilderState, _time: i64) -> Outcome {
        let Some(press) = &mut self.press else { return Outcome::default() };
        press.waiting = false;
        self.last_click = None;
        let press = press.clone();
        let gesture = if press.button == Button::Primary { MouseGesture::Hold } else { MouseGesture::RightHold };
        fire(state, &mut self.viewing, &press, gesture);
        Outcome { redraw: true, handled: true, ..Outcome::default() }
    }

    fn key(&mut self, state: &mut BuilderState, view: &View<'_>, chord: KeyChord<'_>) -> Outcome {
        let context = DeskContext {
            text_input_focused: state.search_focused,
            search_focused: state.search_focused,
            ai: false,
            ..DeskContext::default()
        };
        let Some(action) = desk_shortcuts::resolve(&chord, &context) else {
            // A key nothing binds, in the search: a field's own editing.
            if chord.ctrl || chord.alt {
                return Outcome::default();
            }
            return write(state, view, |field| field.key(chord.key));
        };
        let mut outcome = Outcome { redraw: true, handled: true, ..Outcome::default() };
        self.run(state, view, action, &mut outcome);
        outcome
    }

    /// `run(action)`: the actions the builder answers.
    pub(crate) fn run(&mut self, state: &mut BuilderState, view: &View<'_>, action: DeskAction, outcome: &mut Outcome) {
        match action {
            DeskAction::Undo => state.undo(),
            DeskAction::Redo => state.redo(),
            DeskAction::Save => outcome.save = true,
            DeskAction::FocusSearch => {
                state.focus_search();
            }
            DeskAction::Dismiss => {
                let flags = BackFlags {
                    focus: state.search_focused,
                    selection: state.selection.is_some(),
                    top: self.viewing.is_some(),
                    ..BackFlags::default()
                };
                match back_chain::esc(&flags) {
                    Some(Unwind::Top) => self.viewing = None,
                    Some(Unwind::Focus) => state.search_focused = false,
                    Some(Unwind::Selection) => state.selection = None,
                    _ => {}
                }
            }
            DeskAction::PoolPrevious => move_selection(state, view, StepDirection::Up),
            DeskAction::PoolNext => move_selection(state, view, StepDirection::Down),
            DeskAction::SelectLeft => move_selection(state, view, StepDirection::Left),
            DeskAction::SelectRight => move_selection(state, view, StepDirection::Right),
            // Never a card nobody sees: where the pool is away it comes, with its search (B575).
            DeskAction::PoolAdd | DeskAction::PoolAddToSide if state.pool_away() => state.focus_search(),
            DeskAction::PoolAdd | DeskAction::PoolAddToSide => {
                let card = state.results().0.get(state.pool_cursor).map(|c| (*c).clone());
                if let Some(card) = card {
                    let side = (action == DeskAction::PoolAddToSide) != state.prefs.pool_to_side;
                    add(state, &card, side);
                }
            }
            DeskAction::RemoveSelected => {
                if let Some(Selection::InDeck(id, section, at)) = state.selection {
                    if let Some(card) = state.card_of(id).map(Cow::into_owned) {
                        state.remove_at(&card, section, at as i32);
                    }
                    // Stay on the same slot, so Delete held down clears a row.
                    let ids = state.deck.section(section);
                    let next = at.min(ids.len().saturating_sub(1));
                    let there = ids.get(next).and_then(|id| state.card_of(*id)).map(|card| card.id);
                    state.selection = there.map(|id| Selection::InDeck(id, section, next));
                }
            }
            DeskAction::ViewSelected => {
                self.viewing = match state.selection {
                    Some(Selection::InDeck(id, ..) | Selection::InPool(id, _)) => Some(id),
                    None => state.results().0.get(state.pool_cursor).map(|c| c.id),
                };
            }
            DeskAction::ToggleKeys => state.set_groups(!state.groups_on),
            DeskAction::Groups => state.set_groups(true),
            DeskAction::NewGroup => state.start_draft(state.selected_in_deck()),
            DeskAction::GroupArrangement => {
                // As is, fitted, separate, round; the groups come out if they were not.
                let all = Arrangement::ALL;
                let at = all.iter().position(|a| *a == state.prefs.arrangement).unwrap_or(0);
                state.prefs.arrangement = all[(at + 1) % all.len()];
                state.set_groups(true);
            }
            DeskAction::ToggleInspector => state.toggle_column(),
            DeskAction::TogglePool => state.toggle_pool(),
            _ => *outcome = Outcome::default(),
        }
    }
}

/// How near the top or the bottom of a deck that scrolls a carried card scrolls it, and the most it does a frame, in dp.
const EDGE: f32 = 48.0;
const EDGE_STEP: f32 = 12.0;

/// How far down a frame a carried card scrolls the deck where it is, in pixels; none where it does not.
pub(crate) fn edge_speed(state: &BuilderState, view: &View<'_>) -> Option<f32> {
    let carry = state.carry.as_ref().filter(|_| !view.frame.fit.fit.fits)?;
    let (_, r) = view.page.targets(DECK_SCROLL).pop()?;
    let density = view.frame.density;
    let (x, y) = carry_offset::drop_point(&carry.drawn(carry.pointer, density));
    let (edge, most) = (EDGE * density, EDGE_STEP * density);
    if r[3] - r[1] < edge * 2.0 || x < r[0] || x > r[2] || y < r[1] || y > r[3] {
        return None;
    }
    if y < r[1] + edge {
        return Some(-most * (1.0 - ((y - r[1]) / edge).clamp(0.0, 1.0)));
    }
    (y > r[3] - edge).then(|| most * (1.0 - ((r[3] - y) / edge).clamp(0.0, 1.0)))
}

/// A deck that scrolls after it is laid out: the row being read is kept when a phone's cards change size
/// (`PhoneDeck.reflow`), and it never stands past its ends. Whether it moved.
fn follow_deck(state: &mut BuilderState, view: &View<'_>) -> bool {
    let before = state.deck_scroll;
    let fit = &view.frame.fit.fit;
    let now = view.frame.pieces.enlarged.map(|row| (row, fit.clone()));
    if let (Some((was, old)), Some((row, _))) = (&state.deck_was, &now)
        && was != row
    {
        state.deck_scroll = phone::reflow(old, fit, before.round() as i32) as f32;
    }
    state.deck_was = now;
    let most = view.page.scroll(DECK_SCROLL).map_or(0, |(_, most)| most);
    state.deck_scroll = state.deck_scroll.clamp(0.0, most as f32);
    state.deck_scroll.to_bits() != before.to_bits()
}

/// The card painted on top at `at`, its name on the page and where it is drawn.
pub(crate) fn under_named(view: &View<'_>, at: (f32, f32)) -> Option<(Target, String, [f32; 4])> {
    let (name, rect) = view
        .page
        .targets(TARGET)
        .into_iter()
        .rev()
        .find(|(_, r)| at.0 >= r[0] && at.1 >= r[1] && at.0 < r[2] && at.1 < r[3])?;
    let target = Target::parse(&name)?;
    // Under a pane that is out over the deck no card is reached: the pool's own, in its pane, alone.
    let reached = panes::past_layer(view.page, at).is_none_or(|past| !past && matches!(target, Target::Pool(_)));
    reached.then_some((target, name, rect))
}

/// The card painted on top at `at`, and where it is drawn.
pub(crate) fn under_with_box(view: &View<'_>, at: (f32, f32)) -> Option<(Target, [f32; 4])> {
    under_named(view, at).map(|(t, _, rect)| (t, rect))
}

fn under(view: &View<'_>, at: (f32, f32)) -> Option<Target> {
    under_with_box(view, at).map(|(t, _)| t)
}

/// What `gesture` on the pressed card does (`DeskMouse.resolve`, then `CardActions`).
fn fire(state: &mut BuilderState, viewing: &mut Option<CardId>, press: &Press, gesture: MouseGesture) {
    let Some(action) = desk_mouse::resolve(press.target.mouse(), gesture) else { return };
    act(state, viewing, press.target, &press.card, action);
}

/// `action` done to `card` at `target` (`CardActions.onPool` / `onDeck`): what the mouse's table and the finger's both
/// answer with.
/// What it did is told, for a finger to feel it ([`crate::feel`]); a mouse feels nothing.
pub(crate) fn act(
    state: &mut BuilderState,
    viewing: &mut Option<CardId>,
    target: Target,
    card: &Card,
    action: MouseAction,
) -> Option<Event> {
    match target {
        Target::Pool(row) => on_pool(state, viewing, action, card, row),
        Target::Deck(section, at) => on_deck(state, viewing, action, card, section, at),
    }
}

/// `CardActions.add`: into the card's own section, or the Side Deck.
fn add(state: &mut BuilderState, card: &Card, side: bool) -> bool {
    let section = if side { DeckSection::Side } else { card.required_section() };
    state.add_card(card, section)
}

/// `CardActions.onPool`, with the pool's own `poolCursor` on a click.
fn on_pool(
    state: &mut BuilderState,
    viewing: &mut Option<CardId>,
    action: MouseAction,
    card: &Card,
    row: usize,
) -> Option<Event> {
    if action == MouseAction::Select {
        state.pool_cursor = row;
    }
    // The pool's Side switch trades its two adds.
    match desk_mouse::for_pool(action, state.prefs.pool_to_side) {
        MouseAction::Select => state.selection = Some(Selection::InPool(card.id, row)),
        MouseAction::Add => return add(state, card, false).then_some(Event::Added),
        MouseAction::AddToSide => return add(state, card, true).then_some(Event::Added),
        MouseAction::View => {
            state.selection = Some(Selection::InPool(card.id, row));
            *viewing = Some(card.id);
            return Some(Event::HoldOpened);
        }
        MouseAction::AddCopy | MouseAction::Remove | MouseAction::Inspect | MouseAction::PickUp => {}
    }
    None
}

/// `CardActions.onDeck`.
fn on_deck(
    state: &mut BuilderState,
    viewing: &mut Option<CardId>,
    action: MouseAction,
    card: &Card,
    section: DeckSection,
    at: usize,
) -> Option<Event> {
    match action {
        // While a group is drawn up the deck is chosen from, not edited: a click is a vote.
        MouseAction::Select if state.draft.is_some() => state.vote(card.id),
        MouseAction::AddCopy | MouseAction::Remove if state.draft.is_some() => {}
        MouseAction::Select => state.selection = Some(Selection::InDeck(card.id, section, at)),
        // Another copy: beside this one in its own section, else at the end of the card's own.
        MouseAction::AddCopy => {
            if state.remaining(card) > 0 {
                let home = card.required_section();
                if section == home {
                    state.add_card_at(card, section, at as i32 + 1);
                } else {
                    state.add_card(card, home);
                }
            }
        }
        MouseAction::Remove => {
            let gone = state.remove_at(card, section, at as i32);
            if let Some(Selection::InDeck(_, s, i)) = state.selection
                && s == section
                && i >= at
            {
                state.selection = None;
            }
            return gone.then_some(Event::Removed);
        }
        MouseAction::View => {
            state.selection = Some(Selection::InDeck(card.id, section, at));
            *viewing = Some(card.id);
            return Some(Event::HoldOpened);
        }
        MouseAction::Add | MouseAction::AddToSide | MouseAction::Inspect | MouseAction::PickUp => {}
    }
    None
}

/// The card at `at` of `section` chosen, by the card it is whatever picture it is in.
pub(crate) fn choose(state: &mut BuilderState, section: DeckSection, at: usize) {
    let id = state.deck.section(section).get(at).and_then(|id| state.card_of(*id)).map(|card| card.id);
    if let Some(id) = id {
        state.selection = Some(Selection::InDeck(id, section, at));
    }
}

/// `moveSelection`: the arrows walk the selected deck card's section (by a decklist's rows), on into the next section
/// up or down, or the pool's selected card through its grid; with nothing selected, or the search's keys, the results.
fn move_selection(state: &mut BuilderState, view: &View<'_>, direction: StepDirection) {
    let selection = if state.search_focused { None } else { state.selection };
    match selection {
        Some(Selection::InDeck(_, section, at)) => {
            let columns = view.frame.pieces.enlarged.unwrap_or_else(|| columns_of(section));
            let size = state.deck.section(section).len() as i32;
            if let Some(next) = grid_step::step(at as i32, size, columns, direction) {
                choose(state, section, next as usize);
            } else if matches!(direction, StepDirection::Up | StepDirection::Down) {
                let mut shown = vec![DeckSection::Main];
                if state.prefs.extra_visible {
                    shown.push(DeckSection::Extra);
                }
                if state.prefs.side_visible {
                    shown.push(DeckSection::Side);
                }
                shown.retain(|s| !state.deck.section(*s).is_empty());
                let here = shown.iter().position(|s| *s == section);
                // From a section put away, down is the first on show.
                let there = match direction {
                    StepDirection::Down => Some(here.map_or(0, |h| h + 1)),
                    _ => here.and_then(|h| h.checked_sub(1)),
                };
                if let Some(target) = there.and_then(|t| shown.get(t)).copied() {
                    let size = state.deck.section(target).len() as i32;
                    let cols = view.frame.pieces.enlarged.unwrap_or_else(|| columns_of(target));
                    let column = (at as i32 % columns).min(cols - 1);
                    let index = if direction == StepDirection::Down {
                        column.min(size - 1)
                    } else {
                        (((size - 1) / cols) * cols + column).min(size - 1)
                    };
                    choose(state, target, index as usize);
                }
            }
        }
        Some(Selection::InPool(..)) if state.pool_away() => state.focus_search(),
        Some(Selection::InPool(_, row)) => {
            let results: Vec<CardId> = state.results().0.iter().map(|c| c.id).collect();
            let columns = pool_columns(state, view).max(1);
            if let Some(next) = grid_step::step(row as i32, results.len() as i32, columns, direction) {
                let next = next as usize;
                state.selection = Some(Selection::InPool(results[next], next));
                state.pool_cursor = next;
                reveal(state, view, next);
            }
        }
        None if state.pool_away() && matches!(direction, StepDirection::Up | StepDirection::Down) => {
            state.focus_search();
        }
        // Nothing is picked out: across goes to the deck's first card, which no other key comes to.
        None if !state.search_focused && matches!(direction, StepDirection::Left | StepDirection::Right) => {
            choose(state, DeckSection::Main, 0);
        }
        None => {
            let count = state.results().0.len();
            let before = state.pool_cursor;
            match direction {
                StepDirection::Up => state.pool_cursor = state.pool_cursor.saturating_sub(1),
                StepDirection::Down => state.pool_cursor = (state.pool_cursor + 1).min(count.saturating_sub(1)),
                StepDirection::Left | StepDirection::Right => {}
            }
            if state.pool_cursor != before {
                reveal(state, view, state.pool_cursor);
            }
        }
    }
    state.hovered = None;
}

/// The pool's grid as it is drawn now, for the wheel and the scroll: from the box the wheel scrolls and the deck's card.
pub(crate) fn pool_grid(state: &BuilderState, view: &View<'_>) -> Option<PoolGrid> {
    let (_, r) = view.page.targets(POOL_WHEEL).into_iter().find(|(name, _)| name == POOL_WHEEL)?;
    let (width, height) = ((r[2] - r[0]).round() as i32, (r[3] - r[1]).round() as i32);
    let frame = view.frame;
    let count = state.results().0.len();
    Some(PoolGrid::for_frame(frame, count, state.prefs.pool_columns, frame.pool_card(), width, height))
}

/// The pool's results laid out on the page as drawn: the first and the last (`visibleItemsInfo`).
fn shown_results(view: &View<'_>) -> Option<(usize, usize)> {
    let prefix = format!("{TARGET}pool:");
    let shown: Vec<usize> =
        view.page.targets(&prefix).iter().filter_map(|(name, _)| name.strip_prefix(&prefix)?.parse().ok()).collect();
    Some((*shown.iter().min()?, *shown.iter().max()?))
}

/// A result the keys moved to off the lines laid out, scrolled to the grid's top (`PoolPane.kt`'s two `scrollToItem`
/// effects, for the selected row and the keyboard's cursor).
fn reveal(state: &mut BuilderState, view: &View<'_>, item: usize) {
    let Some((first, last)) = shown_results(view) else { return };
    if (item < first || item > last)
        && let Some(grid) = pool_grid(state, view)
    {
        state.pool_scroll = grid.to_item(item);
    }
}

/// `columnsOf`: a decklist's row, ten for the Main Deck and fifteen for the others.
fn columns_of(section: DeckSection) -> i32 {
    if section == DeckSection::Main { 10 } else { 15 }
}

/// How many cards a row of the pool holds as laid out (`NeueState.poolColumns`, the widest column of the visible items
/// and one): read off the grid, since a raised card is drawn off its row.
fn pool_columns(state: &BuilderState, view: &View<'_>) -> i32 {
    let count = state.results().0.len();
    pool_grid(state, view).map_or(0, |grid| grid.columns().min(count) as i32)
}

/// Words typed into the search, when it has the keys (`PoolSearchLine`'s `onQuery`).
fn typed(state: &mut BuilderState, view: &View<'_>, words: &str) -> Outcome {
    // Pasted, its lines are one.
    let words = if words == "\n" { words.to_string() } else { words.replace('\n', " ") };
    write(state, view, |field| field.typed(&words))
}

/// What the hands do in the search's field, when it has the keys: the caret moved alone searches for nothing again.
fn write(state: &mut BuilderState, view: &View<'_>, does: impl FnOnce(&mut Field) -> bool) -> Outcome {
    if !state.search_focused {
        return Outcome::default();
    }
    let field = state.search();
    if !does(field) {
        return Outcome::default();
    }
    let query = field.text().to_string();
    if query == state.query {
        return Outcome::done();
    }
    // An input method says anew what it is composing.
    state.composing = None;
    set_query(state, view, query)
}

/// A new search: the keyboard's cursor back on the first result, and the results at their top unless the first is
/// already laid out (`LaunchedEffect(cursor, state.results)`'s `scrollToItem`).
fn set_query(state: &mut BuilderState, view: &View<'_>, query: String) -> Outcome {
    state.query = query;
    state.pool_cursor = 0;
    if shown_results(view).is_some_and(|(first, _)| first > 0) {
        state.pool_scroll = crate::builder::PoolScroll::default();
    }
    Outcome { redraw: true, handled: true, ..Outcome::default() }
}

#[cfg(test)]
mod tests {
    use super::{Wheel, WheelSystem};

    #[test]
    fn a_notch_is_what_compose_s_desktop_scrolls_a_list_by() {
        let wheel = |system, notches, lines| Wheel { notches, shift: false, system, lines };
        // Linux: the square root of the list's height, a line a notch for the studio's events, three for X11's.
        assert!((wheel(WheelSystem::Linux, 1.0, 1.0).pixels(900, 1.0) - 30.0).abs() < 1e-6);
        assert!((wheel(WheelSystem::Linux, -2.0, 3.0).pixels(900, 1.0) + 180.0).abs() < 1e-6);
        // Windows: a twentieth of it; the Mac: 10 dp.
        assert!((wheel(WheelSystem::Windows, 1.0, 3.0).pixels(900, 1.0) - 135.0).abs() < 1e-6);
        assert!((wheel(WheelSystem::Mac, 1.0, 1.0).pixels(900, 2.0) - 20.0).abs() < 1e-6);
        assert!((wheel(WheelSystem::Android, 1.0, 1.0).pixels(900, 2.0) - 128.0).abs() < 1e-6);
        let shifted = |system| Wheel { shift: true, ..wheel(system, 1.0, 1.0) }.across();
        assert!(
            shifted(WheelSystem::Linux) && !shifted(WheelSystem::Android),
            "Shift turns no wheel across on Android"
        );
    }
}
