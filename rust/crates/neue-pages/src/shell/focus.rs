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
use super::{Shell, VEIL};
use crate::builder::SEARCH;
use crate::desk::Outcome;

/// Where the keys are among the controls.
#[derive(Debug, Default)]
pub(super) struct Focus {
    /// The control they are on, by its name.
    on: Option<String>,
    /// Whether the keys led last: the mark is shown while they did.
    led: bool,
}

impl Focus {
    /// A press of the pointer or a finger: the mark goes, and the keys stand on `field` when one was pressed, else on
    /// nothing, so that Enter never presses what is not marked.
    pub(super) fn pressed(&mut self, field: Option<&str>) {
        *self = Focus { on: field.map(str::to_string), led: false };
    }

    /// The keys on nothing.
    pub(super) fn leave(&mut self) {
        *self = Focus::default();
    }
}

/// The controls the keys may stand on, in the order the page is laid out: what can be pressed, of the newest thing open
/// over the page alone.
pub(crate) fn stops(placed: &Placed) -> Vec<&Press> {
    let presses = placed.presses();
    let from = presses.iter().rposition(|(press, _)| press.name == VEIL).map_or(0, |at| at + 1);
    let mut out: Vec<&Press> = Vec::new();
    for (press, _) in &presses[from..] {
        let stop = !press.holds() && !press.off && press.name != VEIL;
        if stop && !out.iter().any(|own| own.name == press.name) {
            out.push(press);
        }
    }
    out
}

impl Shell {
    /// Where the control the keys are on is drawn, while they led last: never a field, whose own mark is its caret.
    pub fn focus_mark(&self, placed: &Placed) -> Option<[f32; 4]> {
        let name = self.focus.on.as_ref().filter(|_| self.focus.led)?;
        stops(placed).into_iter().find(|press| press.name == *name && !press.text)?;
        placed.press_at(name).filter(|r| r[2] > r[0])
    }

    /// What the keys are on, by its name.
    pub fn focused(&self) -> Option<&str> {
        self.focus.on.as_deref()
    }

    /// Whether the keys were walked to what they are on, and no pointer has pressed anything since.
    pub(super) fn led(&self) -> bool {
        self.focus.led
    }

    /// The control before the one the keys are on when `back`, else the one after; the first or the last from nowhere.
    pub(super) fn step_focus(&mut self, app: &mut App, drawn: &Drawn<'_>, back: bool) -> Outcome {
        let stops = stops(drawn.placed);
        let now = self.focus.on.as_deref().or_else(|| app.builder.search_focused.then_some(SEARCH));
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
            self.focus = Focus { on: Some(name.to_string()), led: true };
            return outcome;
        }
        if !app.dialog_open() && self.field(app).is_some() && !crate::ai::hands::lets_go(app) {
            self.shown_mut().unwind(app, Unwind::Focus);
        }
        self.focus = Focus { on: Some(name.to_string()), led: true };
        Outcome::done()
    }

    /// Enter or Space on what the keys are on: pressed. None while they are on nothing that is there, or on a field.
    pub(super) fn press_focus(&mut self, app: &mut App, drawn: &Drawn<'_>, again: bool) -> Option<Outcome> {
        let name = self.focus.on.clone()?;
        stops(drawn.placed).into_iter().find(|press| press.name == name && !press.text)?;
        // A key held down presses once.
        if again {
            return Some(Outcome::taken());
        }
        Some(self.choose(app, drawn, &name))
    }
}
