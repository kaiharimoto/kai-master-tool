//! The keys walking from control to control (NEUE-UI §6.6; Compose's own focus, which every `clickable` and field is a stop
//! of): Tab goes on and Shift Tab back, in the order the page is laid out, round at the ends, only within what is open over
//! the page; Enter and Space press what they are on; a field they reach takes the keys. The mark stands before the control
//! while the keys led last, and goes at a press of the pointer.

use neue_core::input::back_chain::Unwind;
use neue_kit::layout::Placed;
use neue_kit::press::Press;
use neue_kit::text::Caret;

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
    under: Vec<Under>,
    /// The field that had the caret when the keys were last put somewhere, or an input came. A dialog's goes on showing its own
    /// as they go on from it, so only one that has come since has taken them.
    caret: Option<String>,
    /// Whether they are on a field that took them by itself: nobody walked to it or pressed it.
    came: bool,
    /// Where they go once the window is laid out again: a dialog that they pressed says where they go on.
    next: Option<String>,
    /// Whether an arrow has moved what the page's own keys stand on since they were put here: that has them then, and this is only
    /// where Tab goes on from (B1505).
    aside: bool,
}

/// The most that is remembered under what is open: more than ever stands one over another.
const DEEP: usize = 8;

/// What the keys were on when something opened over it.
#[derive(Debug)]
struct Under {
    name: String,
    /// Whether they led there: they do again, as what is over it closes.
    led: bool,
    /// The field that had the caret then. One that has it as they come back has not taken them.
    caret: Option<String>,
    /// Whether the page's own keys had them.
    aside: bool,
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
        let (led_there, caret, aside) = (self.led, self.caret.take(), self.aside);
        let on = self.on.take().map(|name| Under { name, led: led_there, caret, aside });
        let mut under = std::mem::take(&mut self.under);
        under.extend(on);
        under.retain(|under| !there(&under.name));
        under.drain(..under.len().saturating_sub(DEEP));
        *self = Focus {
            on: Some(name.to_string()),
            led,
            under,
            caret: placed.caret_name(),
            came: false,
            next: None,
            aside: false,
        };
    }

    /// A screen reader pressed `name`: it is there, and Enter, which it did not ask for, presses nothing.
    pub(super) fn asked(&mut self, placed: &Placed, name: &str) {
        self.put(placed, name, false);
    }

    /// What was under something that has closed: there again, with the caret where it was, so that nothing has taken the keys.
    fn back(&self, placed: &Placed) -> Option<&Under> {
        let closed = self.on.as_ref().is_some_and(|name| !stops(placed).iter().any(|press| press.name == *name));
        self.newest(placed).map(|at| &self.under[at]).filter(|under| closed && under.caret == placed.caret_name())
    }

    /// Which of what is under is there, the newest of them.
    fn newest(&self, placed: &Placed) -> Option<usize> {
        let stops = stops(placed);
        self.under.iter().rposition(|under| stops.iter().any(|press| press.name == under.name))
    }

    /// The field the caret has come to since, by a key of its own or as something opened: the keys are its.
    fn taken(&self, placed: &Placed) -> Option<String> {
        let caret = placed.caret_name().filter(|name| self.caret.as_ref() != Some(name))?;
        stops(placed).iter().any(|press| press.name == caret).then_some(caret)
    }

    /// An input has come: a field that has taken the keys since the last one has Enter and the space too, and what they were
    /// walked to before it is pressed no more (B1477).
    pub(super) fn follows(&mut self, placed: &Placed) {
        if self.back(placed).is_some()
            && let Some(at) = self.newest(placed)
        {
            let mut under = std::mem::take(&mut self.under);
            under.truncate(at + 1);
            if let Some(Under { name, led, caret, aside }) = under.pop() {
                *self = Focus { on: Some(name), led, under, caret, came: false, next: None, aside };
            }
            return;
        }
        match self.taken(placed).filter(|field| self.on.as_ref() != Some(field)) {
            Some(field) => {
                // One beside what they were on, not over it, gives them back too as it goes: Ai's box, its panel closed.
                let beside = self.on.clone().filter(|name| stops(placed).iter().any(|press| press.name == *name));
                let (led, caret, aside) = (self.led, self.caret.clone(), self.aside);
                let beside = beside.map(|name| Under { name, led, caret, aside });
                self.put(placed, &field, false);
                self.came = true;
                self.under.extend(beside);
            }
            None => self.caret = placed.caret_name(),
        }
    }

    /// Whether what they are on is a field that took them by itself.
    fn came(&self, placed: &Placed) -> bool {
        let taken = self.taken(placed).is_some_and(|field| self.on.as_ref() != Some(&field));
        self.back(placed).is_none() && (taken || self.came)
    }

    /// What of the page the keys are on: a field that has just taken them, what they were put on, or what they were on before
    /// something opened, once that is closed.
    fn stands(&self, placed: &Placed) -> Option<String> {
        self.back(placed).map(|under| under.name.clone()).or_else(|| self.taken(placed)).or_else(|| {
            let on = self.on.as_ref().filter(|name| stops(placed).iter().any(|press| press.name == **name));
            on.or_else(|| self.newest(placed).map(|at| &self.under[at].name)).cloned()
        })
    }

    /// They go on to `name` once it is there to be stood on.
    pub(super) fn goes_on(&mut self, name: Option<String>) {
        self.next = name;
    }

    /// The window is laid out: they stand where they were to go on, if that is there. Whether they do.
    pub(super) fn goes(&mut self, placed: &Placed) -> bool {
        let Some(name) = self.next.take() else { return false };
        let there = stops(placed).iter().any(|press| press.name == name);
        if there {
            self.put(placed, &name, true);
        }
        there
    }

    /// Whether the page's own keys have them: an arrow moved those last.
    fn aside(&self, placed: &Placed) -> bool {
        self.back(placed).map_or(self.aside, |under| under.aside)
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
        let stop = !press.holds() && !press.off && !press.dragged;
        if stop && !out.iter().any(|own| own.name == press.name) {
            out.push(press);
        }
    }
    out
}

impl Shell {
    /// Where the control the keys are on is drawn, while they led last: never a field, whose own mark is its caret.
    pub fn focus_mark(&self, placed: &Placed) -> Option<[f32; 4]> {
        let led = self.focus.back(placed).map_or(self.focus.led, |under| under.led) && !self.focus.aside(placed);
        let name = self.focus.stands(placed).filter(|_| led)?;
        stops(placed).into_iter().find(|press| press.name == *name && !press.text)?;
        placed.press_at(&name).filter(|r| r[2] > r[0])
    }

    /// What the keys are on, by its name.
    pub fn focused(&self) -> Option<&str> {
        self.focus.on.as_deref()
    }

    /// What a screen reader is told the keys are on: the control, the builder's search, or what the page's own keys stand on.
    /// Nothing as a dialog opens, though its field has them already: the dialog itself is told of first.
    pub fn reads_on(&self, app: &App, placed: &Placed) -> Option<String> {
        if let Some((own, ..)) = self.written_by_hand(app) {
            return Some(own);
        }
        let search = app.builder.search_focused.then_some(SEARCH);
        // A field the keys were walked to and that has let them go has them no more.
        let left = |name: &String| self.field(app).is_none() && stops(placed).iter().any(|p| p.text && p.name == *name);
        let opened = app.overlaid() && self.focus.came(placed);
        // A field that has the keys is written in, wherever the arrows had come to: the command box over the table.
        let of_the_page = || self.shown().stands(app).filter(|_| !app.overlaid() && self.field(app).is_none());
        if let Some(own) = of_the_page().filter(|_| self.focus.aside(placed)) {
            return Some(own);
        }
        let on = self.focus.stands(placed).filter(|name| !opened && !left(name));
        let on = on.or_else(|| search.map(str::to_string));
        on.or_else(of_the_page)
    }

    /// What the page's own hands write in while it has the keys: nothing is open over it, and Ai's box has them not.
    pub(super) fn written_by_hand(&self, app: &App) -> Option<(String, String, Caret)> {
        let free = !app.overlaid() && crate::ai::hands::field(app).is_none();
        self.shown().written(app).filter(|_| free)
    }

    /// What Enter in the field that has the keys would take, of a list the arrows walk while it is written in: the pool's
    /// results, the commands.
    ///
    /// Only once an arrow has walked it for what is written now: a reader goes to the row it is told of, and NVDA says none of the
    /// letters that are typed from then on (B1509). Till then the first is said as it is found ([`Shell::tells_found`]).
    pub fn reads_among(&self, app: &App) -> Option<String> {
        self.walked.as_ref().filter(|(palette, _)| *palette == app.palette.is_some())?;
        if let Some(open) = &app.palette {
            return Some(format!("{}{}", palette::ROW, open.at));
        }
        self.shown().among(app).filter(|_| !app.overlaid())
    }

    /// After `key` has done what it does: an arrow the page took moves what its own keys stand on, and has the keys with that, as Tab
    /// has them with what it comes to. The control they were on is pressed no more, and Tab goes on from it.
    ///
    /// One with Ctrl or Alt is another thing's key: Alt and an arrow is the web's next deck, and moves nothing that is stood on.
    pub(super) fn arrowed(&mut self, app: &App, key: &str, handled: bool) {
        // The brackets walk what stands on a slide as the arrows walk the cards (B1614).
        let arrow = ["up", "down", "left", "right", "bracketleft", "bracketright"].contains(&key) && handled;
        if arrow && !app.covered() && self.field(app).is_none() && self.shown().stands(app).is_some() {
            self.focus.aside = true;
        }
    }

    /// After every input: what the page's own keys stood on let go of, the control Tab was at has the keys again, as a reader is told;
    /// and a list whose field says something else now is walked no more.
    pub(super) fn stands_still(&mut self, app: &App) {
        // While its words are written in it is there still.
        let gone = self.shown().stands(app).is_none() && self.shown().raised_for(app).is_none();
        if self.focus.aside && !app.overlaid() && gone {
            self.focus.aside = false;
        }
        // Under something opened over it, it is as it was.
        let over = app.dialog_open() || app.palette.is_some();
        let other = self.walked.as_ref().is_some_and(|(palette, said)| {
            if *palette {
                app.palette.is_none() || self.field(app) != Some(said)
            } else {
                !over && self.field(app) != Some(said)
            }
        });
        if other {
            self.walked = None;
        }
    }

    /// Whether the keys were walked to what they are on, and no pointer has pressed anything since.
    pub(super) fn led(&self) -> bool {
        self.focus.led && !self.focus.aside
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
        let open = app.dialogs().count();
        let outcome = self.choose(app, drawn, &name);
        // One that closed gives them back to where they were.
        let still = app.top_dialog().filter(|_| app.dialogs().count() == open);
        self.focus.goes_on(still.and_then(|dialog| dialog.leads(app)));
        Some(outcome)
    }
}
