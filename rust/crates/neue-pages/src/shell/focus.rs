//! The keys walking from control to control (NEUE-UI §6.6; Compose's own focus, which every `clickable` and field is a stop
//! of): Tab goes on and Shift Tab back, in the order the page is laid out, round at the ends, only within what is open over
//! the page; Enter and Space press what they are on; a field they reach takes the keys. The mark stands before the control
//! while the keys led last, and goes at a press of the pointer.

use neue_core::input::back_chain::Unwind;
use neue_kit::layout::Placed;
use neue_kit::press::Press;

use super::app::App;
use super::page::Drawn;
use super::pointer::{SCROLL, scroll};
use super::{Shell, VEIL, palette};
use crate::builder::SEARCH;
use crate::desk::Outcome;

/// Where the keys are among the controls.
#[derive(Debug, Default)]
pub(super) struct Focus {
    /// The control they are on, by its name.
    on: Option<String>,
    /// Whether the keys led last: the mark is shown while they did.
    led: bool,
    /// What they were on when something opened over it, which they are on again once that is closed.
    under: Option<String>,
    /// The field that had the caret when the keys were last put somewhere, or an input came. A dialog's goes on showing its own
    /// as they go on from it, so only one that has come since has taken them.
    caret: Option<String>,
}

impl Focus {
    /// A press of the pointer or a finger: the mark goes, and the keys stand on `field` when one was pressed, else on
    /// nothing, so that Enter never presses what is not marked.
    pub(super) fn pressed(&mut self, field: Option<&str>) {
        *self = Focus { on: field.map(str::to_string), ..Focus::default() };
    }

    /// The keys on `name`, `led` there by hand; what they were on is remembered while it is under what is open.
    fn put(&mut self, placed: &Placed, name: &str, led: bool) {
        let stops = stops(placed);
        let there = |name: &str| stops.iter().any(|press| press.name == name);
        let under = [self.under.take(), self.on.take()].into_iter().flatten().find(|name| !there(name));
        *self = Focus { on: Some(name.to_string()), led, under, caret: placed.caret_name() };
    }

    /// A screen reader pressed `name`: it is there, and Enter, which it did not ask for, presses nothing.
    pub(super) fn asked(&mut self, placed: &Placed, name: &str) {
        self.put(placed, name, false);
    }

    /// The field the caret has come to since, by a key of its own or as something opened: the keys are its.
    fn taken(&self, placed: &Placed) -> Option<String> {
        let caret = placed.caret_name().filter(|name| self.caret.as_ref() != Some(name))?;
        stops(placed).iter().any(|press| press.name == caret).then_some(caret)
    }

    /// An input has come: a field that has taken the keys since the last one has Enter and the space too, and what they were
    /// walked to before it is pressed no more (B1477).
    pub(super) fn follows(&mut self, placed: &Placed) {
        match self.taken(placed).filter(|field| self.on.as_ref() != Some(field)) {
            Some(field) => self.put(placed, &field, false),
            None => self.caret = placed.caret_name(),
        }
    }

    /// What of the page the keys are on: a field that has just taken them, what they were put on, or what they were on before
    /// something opened, once that is closed.
    fn stands(&self, placed: &Placed) -> Option<String> {
        self.taken(placed).or_else(|| {
            let stops = stops(placed);
            let mut both = [&self.on, &self.under].into_iter().flatten();
            both.find(|name| stops.iter().any(|press| press.name == **name)).cloned()
        })
    }

    /// The keys on nothing.
    pub(super) fn leave(&mut self) {
        *self = Focus::default();
    }
}

/// Whether `name` is what lies under something open and closes it: the window's own, or a page's drawer's.
fn veils(name: &str) -> bool {
    name == VEIL || name.ends_with(":veil")
}

/// The controls the keys may stand on, in the order the page is laid out: what can be pressed, of the newest thing open
/// over the page alone. What takes a press over the whole window without being a veil (the setup on opening, a card read
/// large) keeps the keys from what is under it too.
pub(crate) fn stops(placed: &Placed) -> Vec<&Press> {
    let presses = placed.presses();
    let (wide, tall) = (placed.bounds.width as f32, placed.bounds.height as f32);
    let whole = |at: &[f32; 4]| at[0] <= 0.0 && at[1] <= 0.0 && at[2] >= wide && at[3] >= tall;
    let over = |(press, at): &(&Press, [f32; 4])| veils(&press.name) || whole(at);
    let from = presses.iter().rposition(over).map_or(0, |at| at + 1);
    let mut out: Vec<&Press> = Vec::new();
    for (press, _) in &presses[from..] {
        let stop = !press.holds() && !press.off;
        if stop && !out.iter().any(|own| own.name == press.name) {
            out.push(press);
        }
    }
    out
}

impl Shell {
    /// Where the control the keys are on is drawn, while they led last: never a field, whose own mark is its caret.
    pub fn focus_mark(&self, placed: &Placed) -> Option<[f32; 4]> {
        let name = self.focus.stands(placed).filter(|_| self.focus.led)?;
        stops(placed).into_iter().find(|press| press.name == *name && !press.text)?;
        placed.press_at(&name).filter(|r| r[2] > r[0])
    }

    /// What the keys are on, by its name.
    pub fn focused(&self) -> Option<&str> {
        self.focus.on.as_deref()
    }

    /// What a screen reader is told the keys are on: the control, the builder's search, or what the page's own keys stand on.
    pub fn reads_on(&self, app: &App, placed: &Placed) -> Option<String> {
        let search = app.builder.search_focused.then_some(SEARCH);
        // A field the keys were walked to and that has let them go has them no more.
        let left = |name: &String| self.field(app).is_none() && stops(placed).iter().any(|p| p.text && p.name == *name);
        let on = self.focus.stands(placed).filter(|name| !left(name)).or_else(|| search.map(str::to_string));
        on.or_else(|| self.shown().stands(app).filter(|_| !app.overlaid()))
    }

    /// What Enter in the field that has the keys would take, of a list the arrows walk while it is written in: the pool's
    /// results, the commands.
    pub fn reads_among(&self, app: &App) -> Option<String> {
        if let Some(open) = &app.palette {
            return Some(format!("{}{}", palette::ROW, open.at));
        }
        self.shown().among(app).filter(|_| !app.overlaid())
    }

    /// Whether the keys were walked to what they are on, and no pointer has pressed anything since.
    pub(super) fn led(&self) -> bool {
        self.focus.led
    }

    /// The control before the one the keys are on when `back`, else the one after; the first or the last from nowhere.
    pub(super) fn step_focus(&mut self, app: &mut App, drawn: &Drawn<'_>, back: bool) -> Outcome {
        let stops = stops(drawn.placed);
        let now = self.focus.stands(drawn.placed).or_else(|| app.builder.search_focused.then(|| SEARCH.to_string()));
        let at = now.and_then(|name| stops.iter().position(|press| press.name == name));
        let next = match (at, back) {
            (Some(at), false) => (at + 1) % stops.len(),
            (Some(0) | None, true) => stops.len().saturating_sub(1),
            (Some(at), true) => at - 1,
            (None, false) => 0,
        };
        let Some(press) = stops.get(next) else { return Outcome::default() };
        let (name, text) = (press.name.clone(), press.text);
        self.stand(app, drawn, &name, text)
    }

    /// The keys put on `name`, brought into view: a field takes them, and one they leave lets them go.
    pub(super) fn stand(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str, text: bool) -> Outcome {
        for (list, view, own) in drawn.placed.standing(SCROLL, name).unwrap_or_default() {
            let by = if own[1] < view[1] { own[1] - view[1] } else { (own[3] - view[3]).max(0.0) };
            scroll(app, drawn, &list, by);
        }
        if text {
            let outcome = self.choose(app, drawn, name);
            self.focus.put(drawn.placed, name, true);
            return outcome;
        }
        if !app.dialog_open() && self.field(app).is_some() && !crate::ai::hands::lets_go(app) {
            self.shown_mut().unwind(app, Unwind::Focus);
        }
        self.focus.put(drawn.placed, name, true);
        Outcome::done()
    }

    /// Enter or Space on what the keys are on: pressed. None while they are on nothing that is there, or on a field.
    pub(super) fn press_focus(&mut self, app: &mut App, drawn: &Drawn<'_>, again: bool) -> Option<Outcome> {
        let name = self.focus.stands(drawn.placed)?;
        stops(drawn.placed).into_iter().find(|press| press.name == name && !press.text)?;
        // A key held down presses once.
        if again {
            return Some(Outcome::taken());
        }
        Some(self.choose(app, drawn, &name))
    }
}
