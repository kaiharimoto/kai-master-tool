//! Zen as the window hears it (`WindowPointer.kt`, `NeueKeys.kt`): what wakes the builder before zen is deep, and whose the
//! hands are once it is. From the moment it is, a press is a card's, the table's or one of the corner's words', nothing the
//! pointer does wakes it, and the first key does that and nothing else.

use neue_core::input::cursor_target::{CursorBox, CursorMode, CursorTarget};
use neue_core::layout::edge_reveal::Revealed;

use super::Shell;
use super::app::App;
use super::page::{Drawn, PageId};
use crate::builder::TARGET;
use crate::desk::{Button, Input, Outcome, Target};
use crate::fingers::{FingerPhase, SLOP_DP};
use crate::{cursor, zen};

/// How far a pointer goes with a card before it is carried, in dp: a finger's slop on the desk, for a mouse as well, which is
/// what Compose's own wait for it reads (`awaitTouchSlopOrCancellation`).
const DESK_SLOP_DP: f32 = 18.0;

impl Shell {
    /// Zen hears an input before anything else does. What came of it, when it was zen's alone.
    pub(super) fn rests(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Option<Outcome> {
        if app.immersive() {
            match input {
                Input::Moved(x, y) | Input::Pressed(x, y, ..) | Input::Released(x, y, _) => {
                    app.zen.points(Some((x, y)));
                }
                Input::Finger(finger) => app.zen.points(Some((finger.x, finger.y))),
                Input::Left => app.zen.points(None),
                _ => {}
            }
        }
        if !app.zen.deep() {
            let stirs = match input {
                Input::Moved(x, y) => app.zen.stirred((x, y)),
                Input::Finger(finger) if finger.phase == FingerPhase::Moved => app.zen.stirred((finger.x, finger.y)),
                Input::Tick | Input::Left | Input::Lost | Input::Holding(_) => false,
                _ => true,
            };
            if stirs {
                app.zen.wake(time);
            }
            return None;
        }
        // One of the corner's words is pressed as any other of the window's is.
        let pressing = self.hands.down.is_some();
        let on_corner = |zen: &zen::Zen, at: (f32, f32)| {
            let over = drawn.placed.pressed(at.0, at.1);
            zen.corner_out() && over.is_some_and(|(press, _)| press.name.starts_with(zen::NAMES))
        };
        let touch = app.builder.form.touch() || app.listened;
        match input {
            Input::Tick | Input::Holding(_) | Input::LetGo(_) | Input::Asked(..) => None,
            Input::Key(..) | Input::Again(..) | Input::Typed(_) | Input::Query(_) => {
                app.zen.wake(time);
                Some(Outcome::done())
            }
            Input::Chosen(_) => {
                app.zen.wake(time);
                None
            }
            Input::Left => {
                self.hands.pointer = None;
                app.zen.reach(None, touch, 0.0);
                Some(Outcome { redraw: self.hands.caption.take().is_some(), ..Outcome::taken() })
            }
            // The button is let go of over another window, and never told to this one: a card in the air comes down here.
            Input::Lost => {
                let at = self.hands.pointer.filter(|_| !pressing && app.zen.held())?;
                Some(app.zen.released(at, true))
            }
            Input::Moved(x, y) => {
                self.hands.pointer = Some((x, y));
                if pressing {
                    return Some(Outcome::taken());
                }
                let row = drawn.placed.whole(zen::ROW).map_or(0.0, |own| own[2] - own[0]);
                app.zen.reach(Some((x, y)), touch, row);
                let App { zen, faces, .. } = app;
                let mut outcome = zen.moved(faces.lights(), (x, y));
                outcome.redraw |= self.over_the_garden(app, drawn);
                Some(outcome)
            }
            Input::Pressed(x, y, button, shift) => {
                self.hands.pointer = Some((x, y));
                if on_corner(&app.zen, (x, y)) {
                    return None;
                }
                let held = (button == Button::Primary, shift);
                Some(app.zen.pressed(((x, y), card_at(drawn, (x, y))), held, DESK_SLOP_DP * drawn.density, time))
            }
            Input::Released(x, y, button) => {
                if pressing {
                    return None;
                }
                Some(app.zen.released((x, y), button == Button::Primary))
            }
            Input::Wheel(wheel) => {
                let groups = !app.builder.groups.groups.groups.is_empty();
                Some(app.zen.wheel(wheel.notches, groups))
            }
            Input::Finger(finger) => {
                let at = (finger.x, finger.y);
                if pressing || (finger.phase == FingerPhase::Down && !app.zen.held() && on_corner(&app.zen, at)) {
                    return None;
                }
                self.hands.counts(finger);
                let App { zen, faces, .. } = app;
                let (on, slop) = (card_at(drawn, at), SLOP_DP * drawn.density);
                let mut outcome = zen.finger(faces.lights(), (finger.id, at, on), finger.phase, slop, time);
                // Two fingers tapped undo here too, and three redo; zen is not woken by it.
                if finger.phase == FingerPhase::Up {
                    outcome.with(self.tapped_together(app, drawn, slop));
                }
                Some(outcome)
            }
        }
    }

    /// Zen's clock. Whether the window is to be laid out again. As it goes deep, whatever the hands were doing to the page is
    /// let go, and the bars that had come out fold.
    pub(super) fn zen_ticks(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64) -> bool {
        let was = app.zen.deep();
        let changed = zen::tick(app, self.on, time);
        if app.zen.deep() && !was {
            (self.revealed, self.held) = (Revealed::NONE, false);
            (self.hands.down, self.hands.page, self.hands.list, self.hands.on) = (None, false, None, Vec::new());
            self.hands.button = None;
            self.shown_mut().input(app, drawn, Input::Left, time);
            app.zen.reach(self.hands.pointer, app.builder.form.touch() || app.listened, 0.0);
        }
        changed
    }

    /// What the pointer is told in deep zen: of a corner's word, or that the card under it moves. Whether that changed.
    pub(super) fn over_the_garden(&mut self, app: &App, drawn: &Drawn<'_>) -> bool {
        let at = self.hands.pointer.filter(|_| !app.builder.form.touch());
        let next = at.and_then(|at| {
            let over = drawn.placed.pressed(at.0, at.1).filter(|(press, _)| press.name.starts_with(zen::NAMES));
            if let Some((press, bounds)) = over.filter(|_| app.zen.corner_out() && !app.zen.held()) {
                let target = cursor::press_target(press, bounds);
                let hook = (press.name.as_str(), Some(&target));
                return cursor::caption(self.hands.caption.as_ref(), hook, press.tip.as_deref(), at, drawn.density);
            }
            let (key, words) = app.zen.caption(card_at(drawn, at))?;
            let bounds = app.zen.layer.rect_of(key)?;
            let bounds = CursorBox { x: bounds[0], y: bounds[1], w: bounds[2] - bounds[0], h: bounds[3] - bounds[1] };
            let target =
                CursorTarget { caption: Some(words), emphasis: true, ..CursorTarget::new(CursorMode::Pointer, bounds) };
            let hook = format!("zen:card:{key}");
            cursor::caption(self.hands.caption.as_ref(), (&hook, Some(&target)), None, at, drawn.density)
        });
        let changed = next != self.hands.caption;
        self.hands.caption = next;
        changed
    }

    /// Zen, now (`Z`): what is open closes, the builder is turned to and fills the screen, and the deck floats at once. An
    /// empty deck has none.
    pub(super) fn zen_now(&mut self, app: &mut App, time: i64) {
        if app.builder.deck.total_cards() == 0 {
            return;
        }
        if self.on == PageId::Builder {
            app.dismiss_top();
        } else {
            self.go(app, PageId::Builder, None);
        }
        let was = app.immersive();
        if !was {
            self.immerse(app);
        }
        app.zen.ask(time, was);
    }
}

/// The deck's card that is drawn on top at a place in the window, afloat as it is, by its name in zen.
fn card_at(drawn: &Drawn<'_>, (x, y): (f32, f32)) -> Option<i32> {
    match Target::parse(&drawn.placed.hit(TARGET, x, y)?)? {
        Target::Deck(section, p) => Some(zen::key(section, p)),
        Target::Pool(_) => None,
    }
}
