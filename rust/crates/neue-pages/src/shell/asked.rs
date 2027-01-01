//! What a screen reader asks of the page, done as the hand it stands for would do it: the press of a control is that press,
//! one of a card a click where the card stands, and a list moves on by most of what it shows.

use neue_kit::reader::Does;

use super::Shell;
use super::app::App;
use super::page::Drawn;
use super::pointer::{SCROLL, into_view, scroll};
use crate::builder::DECK_SCROLL;
use crate::desk::{Ask, Button, Input, MOST_OF, Outcome, Wheel, WheelSystem};
use crate::fingers::{Finger, FingerPhase};

/// The finger a reader presses with, which no hand is.
const READER: i32 = i32::MAX;

impl Shell {
    /// `ask` done to what `does`.
    pub(super) fn asked_of(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (does, ask): (&Does, Ask),
        time: i64,
    ) -> Outcome {
        match (does, ask) {
            (Does::Press(name), Ask::Press) => {
                let press =
                    drawn.placed.presses().into_iter().map(|(press, _)| press).find(|press| press.name == *name);
                if press.is_none_or(|press| press.off) {
                    return Outcome::default();
                }
                self.focus.asked(drawn.placed, name);
                self.choose(app, drawn, name)
            }
            (Does::Press(name), Ask::Other) => {
                let Some(at) = drawn.placed.press_at(name).map(middle) else { return Outcome::default() };
                self.shown_mut().menu(app, drawn, name, at)
            }
            // To be seen is all that is asked, and VoiceOver asks it of the very field it has come to: whatever is written in keeps
            // the keys.
            (Does::Press(name), Ask::Show) if self.field(app).is_some() => {
                Outcome { redraw: into_view(app, drawn, name), ..Outcome::taken() }
            }
            (Does::Press(name), Ask::Focus | Ask::Show) => {
                let text = drawn.placed.presses().iter().any(|(press, _)| press.name == *name && press.text);
                // Looked at alone, a field is not written in.
                self.stand(app, drawn, name, text && ask == Ask::Focus)
            }
            (Does::Hands(name), Ask::Press | Ask::Other | Ask::Focus) => {
                if !app.overlaid()
                    && let Some(outcome) = self.shown_mut().asked(app, drawn, name, ask)
                {
                    self.focus.leave();
                    return outcome;
                }
                let seen = drawn.placed.targets(name).into_iter().find(|(own, r)| own == name && r[2] > r[0]);
                let Some((_, r)) = seen else { return Outcome::default() };
                let button = if ask == Ask::Other { Button::Secondary } else { Button::Primary };
                self.pressed_at(app, drawn, middle(r), button, time)
            }
            (Does::Scrolls(name), Ask::On | Ask::Back) => {
                let Some(r) = drawn.placed.whole(name) else { return Outcome::default() };
                let by = (r[3] - r[1]) * if ask == Ask::On { MOST_OF } else { -MOST_OF };
                self.scrolled_by(app, drawn, (name, middle(r)), by, time)
            }
            (Does::Stands(name), Ask::Show) => {
                let Some((list, room, own)) = drawn.placed.told_at(name) else { return Outcome::default() };
                // Seen as it is, it stays; else it comes a quarter down the list, clear of whatever stands over its top.
                if own[1] >= room[1] && own[3] <= room[3] {
                    return Outcome::taken();
                }
                let by = own[1] - room[1] - (room[3] - room[1]) / 4.0;
                self.scrolled_by(app, drawn, (&list, middle(room)), by, time)
            }
            _ => Outcome::default(),
        }
    }

    /// A press and its release at `at`, a finger's where the page is for fingers. The pointer is where it was after it.
    fn pressed_at(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (x, y): (f32, f32),
        button: Button,
        time: i64,
    ) -> Outcome {
        let mut outcome = Outcome::taken();
        // No hand's: what was pressed before it is no first half of a double-click, nor is this one.
        self.hands.did = None;
        if app.builder.form.touch() && button == Button::Primary {
            for phase in [FingerPhase::Down, FingerPhase::Up] {
                let finger = Finger { id: READER, phase, x, y, time };
                outcome.with(self.input(app, drawn, Input::Finger(finger), time));
            }
            self.hands.did = None;
            return outcome;
        }
        let was = self.hands.pointer;
        for input in [Input::Moved(x, y), Input::Pressed(x, y, button, false), Input::Released(x, y, button)] {
            outcome.with(self.input(app, drawn, input, time));
        }
        self.hands.did = None;
        outcome.with(self.input(app, drawn, was.map_or(Input::Left, |(x, y)| Input::Moved(x, y)), time));
        outcome
    }

    /// The list `name`, whose middle is `at`, moved `by` pixels down.
    fn scrolled_by(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (name, at): (&str, (f32, f32)),
        by: f32,
        time: i64,
    ) -> Outcome {
        if name.starts_with(SCROLL) {
            return Outcome { redraw: scroll(app, drawn, name, by), ..Outcome::taken() };
        }
        if name == DECK_SCROLL {
            let most = drawn.placed.scroll(name).map_or(0, |(_, most)| most) as f32;
            app.builder.deck_scroll = (app.builder.deck_scroll + by).clamp(0.0, most);
            return Outcome::done();
        }
        // A list of the page's own hears the wheel, a Mac's, whose notch is ten dp.
        let notches = by / (10.0 * drawn.density);
        let was = self.hands.pointer;
        let wheel = Wheel { notches, shift: false, system: WheelSystem::Mac, lines: 1.0 };
        let mut outcome = self.input(app, drawn, Input::Moved(at.0, at.1), time);
        outcome.with(self.input(app, drawn, Input::Wheel(wheel), time));
        outcome.with(self.input(app, drawn, was.map_or(Input::Left, |(x, y)| Input::Moved(x, y)), time));
        outcome
    }
}

fn middle(r: [f32; 4]) -> (f32, f32) {
    (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
}
