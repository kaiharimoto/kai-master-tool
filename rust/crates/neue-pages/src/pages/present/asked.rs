//! A dialog written as a form: what is chosen in it is one value, which its fields, its menus and its actions all change.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::present::themes::{self, Theme};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::form::{Form, Sheet};
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field};

const FOOT: &str = "present:foot:";

/// What a dialog has chosen so far, held by everything in it that changes it.
pub(super) struct Kept<S>(pub Rc<RefCell<S>>);

impl<S> Clone for Kept<S> {
    fn clone(&self) -> Self {
        Kept(Rc::clone(&self.0))
    }
}

impl<S: 'static> Kept<S> {
    /// A deed that changes it.
    pub(super) fn does(&self, change: impl Fn(&mut S) + 'static) -> impl Fn(&mut App) + 'static {
        let kept = self.clone();
        move |_| change(&mut kept.0.borrow_mut())
    }

    /// One that puts what it is given in it.
    pub(super) fn puts<T: ?Sized + 'static>(
        &self,
        change: impl Fn(&mut S, &T) + 'static,
    ) -> impl Fn(&mut App, &T) + 'static {
        let kept = self.clone();
        move |_, value| change(&mut kept.0.borrow_mut(), value)
    }

    /// The same for something as small as a switch.
    pub(super) fn sets<T: Copy + 'static>(
        &self,
        change: impl Fn(&mut S, T) + 'static,
    ) -> impl Fn(&mut App, T) + 'static {
        let kept = self.clone();
        move |_, value| change(&mut kept.0.borrow_mut(), value)
    }
}

/// An action at a dialog's foot.
pub(super) struct Foot<S> {
    pub label: String,
    /// The one to press.
    pub primary: bool,
    /// It opens something over this.
    pub opens: bool,
    /// What a pointer resting on it is told, and its key.
    pub tip: Option<String>,
    /// Why it cannot be now.
    pub off: Option<String>,
    /// What it does; the dialog closes unless it says otherwise. None only closes it.
    pub deed: Option<fn(&Kept<S>, &mut App) -> After>,
}

impl<S> Foot<S> {
    pub(super) fn new(label: &str, deed: Option<fn(&Kept<S>, &mut App) -> After>) -> Self {
        Foot { label: label.to_string(), primary: false, opens: false, tip: None, off: None, deed }
    }

    /// Not to be pressed while there is a reason.
    pub(super) fn unless(mut self, off: Option<&str>) -> Self {
        self.off = off.map(str::to_string);
        self
    }

    /// It opens something over this.
    pub(super) fn opens(mut self) -> Self {
        self.opens = true;
        self
    }

    pub(super) fn tip(mut self, words: String) -> Self {
        self.tip = Some(words);
        self
    }

    /// The one to press, unless there is a reason it cannot be.
    pub(super) fn first(mut self, off: Option<&str>) -> Self {
        (self.primary, self.off) = (true, off.map(str::to_string));
        self
    }
}

/// What a dialog asks.
pub(super) trait Asks: Sized + 'static {
    /// How many stand under it: what is in it is called otherwise than what is in them.
    const LAYER: usize = 0;

    fn title(&self) -> String;

    fn describes(&self, _: &App) -> Option<String> {
        None
    }

    fn width(&self) -> f32;

    /// What it asks, `kept` for what changes it.
    fn form(&self, kept: &Kept<Self>, app: &App) -> Form;

    fn foot(&self, app: &App) -> Vec<Foot<Self>>;

    /// What stands beside the form, `width` pixels wide, where there is room for both; under it or over it where there is not:
    /// from how wide in dp, the form's share of it, and whether it goes over it.
    fn beside(&self, _kit: &Kit, _app: &App, _width: i32) -> Option<Node> {
        None
    }

    /// From how wide, in dp, the two stand side by side, how much of the room the form has, and whether what is beside it goes
    /// over it where they do not.
    fn splits(&self) -> (f32, f32, bool) {
        (700.0, 0.47, false)
    }

    /// Whether it stands in the place of the one it was opened from.
    fn replaces(&self) -> bool {
        false
    }

    /// What colours are read by.
    fn theme(&self) -> Theme {
        themes::of(themes::NEUE)
    }

    /// Enter in its field.
    fn entered(&mut self, _app: &mut App) {}

    /// A picture the system's picker or the clipboard gave. Whether it was for this.
    fn given(&mut self, _app: &mut App, _picture: &[u8]) -> bool {
        false
    }
}

/// The dialog of what is asked.
pub(super) struct Asked<S> {
    pub(super) kept: Kept<S>,
    writing: Option<Writing>,
}

/// Opens it.
pub(super) fn open<S: Asks>(app: &mut App, state: S) {
    app.open_dialog(Asked { kept: Kept(Rc::new(RefCell::new(state))), writing: None });
}

impl<S: Asks> Asked<S> {
    fn form(&self, app: &App) -> Form {
        self.kept.0.borrow().form(&self.kept, app)
    }

    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        match self.writing.as_mut().map_or(Wrote::Nothing, |writing| writing.takes(input)) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => {
                self.writing = None;
                self.kept.0.borrow_mut().entered(app);
            }
            Wrote::Changed => {
                let Some(writing) = &self.writing else { return true };
                let (name, text) = (writing.name.clone(), writing.field.text().to_string());
                if let Some(put) = self.form(app).wrote(&name, false) {
                    put(app, &text);
                }
            }
        }
        true
    }
}

impl<S: Asks> Dialog for Asked<S> {
    fn title(&self, _: &App) -> String {
        self.kept.0.borrow().title()
    }

    fn describes(&self, app: &App) -> Option<String> {
        self.kept.0.borrow().describes(app)
    }

    fn width(&self) -> f32 {
        self.kept.0.borrow().width()
    }

    fn replaces(&self) -> bool {
        self.kept.0.borrow().replaces()
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let state = self.kept.0.borrow();
        let form = state.form(&self.kept, app);
        let theme = state.theme();
        let (from, share, over) = state.splits();
        let on = |width: i32| {
            let writing = self.writing.as_ref();
            Sheet { kit, app, theme: &theme, writing, width, asked: Some(S::LAYER) }
        };
        let sheet = |width: i32| on(width).draw(&form);
        let gap = kit.px(28.0);
        let wide = room as f32 >= from * kit.density;
        let own = if wide { ((room - gap) as f32 * share).round() as i32 } else { room };
        let left = if wide { room - gap - own } else { room };
        let Some(mut beside) = state.beside(kit, app, left) else { return Some(sheet(room)) };
        if !form.under().is_empty() {
            let line = kit.px(tokens().grid.line as f32);
            beside = Node::column(line, Bias::START, vec![beside, on(left).column(form.under())]);
        }
        if wide {
            return Some(Node::row(gap, Bias::START, vec![sheet(own), beside]));
        }
        let mut both = vec![sheet(room), beside];
        if over {
            both.reverse();
        }
        Some(Node::column(kit.px(16.0), Bias::START, both).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let feet = self.kept.0.borrow().foot(app);
        let each = feet.iter().enumerate().map(|(i, foot)| {
            let off = foot.off.is_some();
            let style =
                ActionStyle { primary: foot.primary, opens: foot.opens, disabled: off, ..ActionStyle::default() };
            let press = Press::new(format!("{FOOT}{}:{i}", S::LAYER)).unless(off, foot.off.as_deref());
            let press = foot.tip.iter().fold(press, Press::caption);
            kit.action(&foot.label, style).pressing(press)
        });
        each.collect()
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        self.writing = None;
        if let Some(at) = name.strip_prefix(FOOT).and_then(|at| at.rsplit_once(':')?.1.parse::<usize>().ok()) {
            let foot = self.kept.0.borrow().foot(app).into_iter().nth(at);
            return foot.and_then(|foot| foot.deed).map_or(After::Closes, |deed| deed(&self.kept, app));
        }
        let form = self.form(app);
        if let Some((text, lines)) = form.written(name) {
            self.writing = Some(Writing::new(name, &text, lines));
            return After::Stays;
        }
        let theme = self.kept.0.borrow().theme();
        form.chose(app, drawn, (name, &theme));
        After::Stays
    }

    fn given(&mut self, app: &mut App, picture: &[u8]) -> bool {
        self.kept.0.borrow_mut().given(app, picture)
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|writing| writing.field.text())
    }
}
