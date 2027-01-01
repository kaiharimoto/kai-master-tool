//! What the hands and the keys do in any field that has the keys, wherever it stands (`BasicTextField`): the caret put where a
//! press is, words chosen by a drag, a double-click or Shift, and the clipboard. Here the caret alone is moved
//! ([`Page::edits`](super::Page::edits)); what changes the words goes on as typing and as a plain key, which is where a page or a
//! dialog keeps them.

use super::Shell;
use super::app::App;
use super::choosing;
use super::dialog::After;
use super::field::Field;
use super::menu::{Menu, Row};
use super::page::{Drawn, PageId};
use crate::brought::{self, For};
use crate::desk::{Input, Outcome};
use crate::menus::Ask;
use neue_kit::text::Caret;
use std::hash::{DefaultHasher, Hash, Hasher};

/// How long after a press another on the same field is a double-click (`ViewConfiguration.doubleTapTimeoutMillis`).
pub(super) const DOUBLE_MS: i64 = 300;

/// A press in a field.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pressing {
    /// The field, and how many presses there were on it one after the other.
    name: String,
    times: usize,
    at: (f32, f32),
    time: i64,
    /// Whether the button is still down, so that the pointer chooses as it goes.
    held: bool,
}

/// A key held with the modifiers it had: its name, Ctrl or Command, Shift and Alt.
pub(super) type Chord<'a> = (&'a str, bool, bool, bool);

impl Shell {
    /// The field that has the keys handed to `change`: the palette's, the newest dialog's, Ai's panel's or the page's.
    fn edits(&mut self, app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        if let Some(open) = &mut app.palette {
            change(&mut open.field);
            return true;
        }
        if let Some(had) = app.with_dialog(|dialog, _| (After::Stays, dialog.edits(change))) {
            return had;
        }
        if crate::ai::hands::edits(app, change) {
            return true;
        }
        self.shown_mut().edits(app, change)
    }

    /// Where the caret of the field that has the keys stands, and what is chosen in it. None where none has them.
    pub fn caret(&mut self, app: &mut App) -> Option<Caret> {
        let mut caret = None;
        self.edits(app, &mut |field| caret = Some(field.caret()));
        caret
    }

    /// The same with its words, for a screen reader. None of one that hides them.
    pub fn written(&mut self, app: &mut App) -> Option<(String, Caret)> {
        let mut written = None;
        let had = self.edits(app, &mut |field| {
            written = (!field.hides()).then(|| (field.text().to_string(), field.caret()));
        });
        written.or_else(|| self.written_by_hand(app).filter(|_| !had).map(|(_, words, caret)| (words, caret)))
    }

    /// What stands in the field that has the keys and where its caret is, as one number: another as soon as either is. Of a password
    /// only how long it is.
    pub(super) fn stands(&mut self, app: &mut App) -> Option<u64> {
        let mut stands = None;
        self.edits(app, &mut |field| {
            let mut of = DefaultHasher::new();
            let (caret, words) = (field.caret(), field.text());
            (caret.at, caret.from, words.len()).hash(&mut of);
            if !field.hides() {
                words.hash(&mut of);
            }
            stands = Some(of.finish());
        });
        stands
    }

    /// Whether the field that has the keys holds a key or a password, whoever's it is: a soft keyboard learns nothing of it, and
    /// no log says what is typed.
    pub fn hides(&mut self, app: &mut App) -> bool {
        let mut hides = false;
        self.edits(app, &mut |field| hides = field.hides());
        hides
    }

    /// The caret put where an input method has it, and what it has chosen. Whether that is another place.
    pub fn put_caret(&mut self, app: &mut App, to: Caret) -> bool {
        let mut moved = false;
        self.edits(app, &mut |field| {
            let was = field.caret();
            field.put(to.from, false);
            field.put(to.at, true);
            moved = field.caret() != was;
        });
        if moved {
            super::choosing::written(app);
        }
        moved
    }

    /// A press at `at` in the field called `name`, which has just been given the keys: the caret where it is, from where it stood
    /// `before` when Shift is held, or the word there at a double-click and all of it at a third.
    pub(super) fn press_field(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (name, at, time): (&str, (f32, f32), i64),
        before: Option<usize>,
    ) {
        let Some(byte) = drawn.placed.caret_at(name, at.0, at.1) else { return };
        let near = |p: &&Pressing| {
            p.name == name && time - p.time < DOUBLE_MS && (p.at.0 - at.0).hypot(p.at.1 - at.1) < 4.0 * drawn.density
        };
        let mut times = self.pressing.as_ref().filter(near).map_or(1, |p| p.times + 1);
        self.edits(app, &mut |field| match (before, times) {
            // As a third press leaves it, which a hand that is not still does not undo.
            (None, 1) if field.opens_whole() => times = 3,
            (Some(from), _) => {
                field.put(from, false);
                field.put_drawn(byte, true);
            }
            (None, 1) => field.put_drawn(byte, false),
            (None, 2) => field.mark_drawn(byte),
            (None, _) => field.mark(),
        });
        self.pressing = Some(Pressing { name: name.to_string(), times, at, time, held: true });
    }

    /// The menu of the field called `name`, which is given the keys (`NuContextMenuRepresentation`, over Compose's own rows): what is
    /// chosen stays chosen under the press, else the word there is. A password is neither cut nor copied.
    pub(super) fn menu_of_field(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        let mut was = None;
        if drawn.placed.caret_inside(name) {
            self.edits(app, &mut |field| was = field.marking());
        }
        let mut outcome = self.give_keys(app, drawn, name);
        choosing::let_go(app);
        let byte = drawn.placed.caret_at(name, at.0, at.1);
        let (mut taken, mut whole) = (false, true);
        let had = self.edits(app, &mut |field| {
            match (was, byte) {
                (Some((from, to)), Some(byte)) if (from..=to).contains(&byte) => {
                    field.put(from, false);
                    field.put(to, true);
                }
                (_, Some(byte)) => field.mark_drawn(byte),
                (_, None) => {}
            }
            taken = field.marked().is_some();
            whole = field.text().is_empty() || field.marking() == Some((0, field.text().len()));
        });
        if had {
            let row =
                |key: &'static str, words: &str| Row::new(key, words, move |app: &mut App| app.editing = Some(key));
            let of = [(taken, "x", "Cut"), (taken, "c", "Copy"), (true, "v", "Paste"), (!whole, "a", "Select all")];
            let rows = of.into_iter().filter(|(on, ..)| *on).map(|(_, key, words)| row(key, words)).collect();
            app.menu = Some(Menu::new("field", at, rows));
            outcome.with(Outcome::done());
        }
        outcome
    }

    /// Where the caret of the field called `name` stands, if it has the keys: what a press with Shift chooses from.
    pub(super) fn caret_of(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Option<usize> {
        // The field that has the keys is the one whose caret is drawn.
        drawn.placed.caret_inside(name).then(|| {
            let mut from = None;
            self.edits(app, &mut |field| from = Some(field.caret().from));
            from
        })?
    }

    /// The keys given to the field called `name` by a press. One that had them already is the same field: what was typed in it
    /// may still be taken back, though its page begins it anew.
    pub(super) fn give_keys(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        let mut was = None;
        // The caret of a long text may stand where nothing is laid out: the page says whose keys they are.
        if drawn.placed.caret_inside(name) || !app.covered() && self.shown_mut().typing() == Some(name) {
            self.edits(app, &mut |field| was = Some(field.clone()));
        }
        let outcome = self.choose(app, drawn, name);
        if let Some(was) = was {
            self.edits(app, &mut |field| field.goes_on_from(was.clone()));
        }
        outcome
    }

    /// The pointer moved with the button held since a press in a field: its words chosen as far as `at`. Whether there was one.
    pub(super) fn drag_field(&mut self, app: &mut App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<Outcome> {
        let pressing = self.pressing.as_ref().filter(|p| p.held)?;
        // A double-click's hand is seldom still: its word stays chosen.
        if pressing.times > 1 {
            return Some(Outcome::taken());
        }
        let byte = drawn.placed.caret_at(&pressing.name, at.0, at.1);
        let mut moved = false;
        if let Some(byte) = byte {
            self.edits(app, &mut |field| {
                let was = field.caret();
                field.put_drawn(byte, true);
                moved = field.caret() != was;
            });
        }
        Some(Outcome { redraw: moved, ..Outcome::taken() })
    }

    /// The button let go of. Whether a press in a field had it.
    pub(super) fn release_field(&mut self) -> bool {
        self.pressing.as_mut().is_some_and(|p| std::mem::take(&mut p.held))
    }

    /// A key while a field has the keys. None where it is not one a field reads by itself, or where the plain key is to do the
    /// rest: that one is given back in `key`.
    pub(super) fn edit_key(&mut self, app: &mut App, drawn: &Drawn<'_>, key: &mut Chord<'_>) -> Option<Outcome> {
        let (name, ctrl, shift, alt) = *key;
        let mac = cfg!(target_os = "macos");
        // A Mac's words are Option's, and its Command goes to a line's ends.
        let (name, words) = match (mac, name) {
            (true, "left") if ctrl => ("line-left", false),
            (true, "right") if ctrl => ("line-right", false),
            (true, _) => (name, alt),
            (false, _) => (name, ctrl),
        };
        if alt && !mac {
            return None;
        }
        match name {
            "left" | "right" | "home" | "end" | "line-left" | "line-right" => self
                .edits(app, &mut |field| {
                    field.moved(name, words, shift);
                })
                .then(Outcome::done),
            "up" | "down" if (self.many_lines() || crate::ai::hands::in_the_box(app)) && !app.covered() && !ctrl => {
                let [x, y, wide, tall] = drawn.placed.caret_place()?;
                let y = if name == "up" { y - tall / 2.0 } else { y + tall * 1.5 };
                let field = drawn.placed.caret_name()?;
                let lines = drawn.placed.words_of(&field)?;
                let (first, end) = drawn.placed.part_of(&field)?;
                let mut length = 0;
                self.edits(app, &mut |field| length = field.text().len());
                // Past the first line is its start, and past the last its end.
                let to = match () {
                    // The line it goes to is not laid out: the field finds it in its words.
                    () if (y < lines[1] && first > 0) || (y > lines[3] && end < length) => return None,
                    () if y < lines[1] => 0,
                    () if y > lines[3] => usize::MAX,
                    () => drawn.placed.caret_at(&field, x + wide / 2.0, y)?,
                };
                self.edits(app, &mut |field| field.put(to, shift)).then(Outcome::done)
            }
            "a" if ctrl && !shift => self.edits(app, &mut Field::mark).then(Outcome::done),
            "c" | "x" if ctrl && !shift => {
                let mut words = None;
                if !self.edits(app, &mut |field| words = field.marked().map(str::to_string)) {
                    return None;
                }
                let Some(words) = words else { return Some(Outcome::taken()) };
                app.asked.push(Ask::Copy { text: words, said: String::new() });
                if name == "c" {
                    return Some(Outcome::done());
                }
                *key = ("delete", false, false, false);
                None
            }
            "v" if ctrl && !shift => self.edits(app, &mut |_| ()).then(|| {
                let ai = crate::ai::hands::in_the_box(app) && !app.covered();
                // A deck pasted in the Builder's search is a deck; anything else is searched for.
                let searched = self.on == PageId::Builder && app.builder.search_focused && !app.covered();
                if ai {
                    brought::ask(app, For::Ai, Ask::PasteForAi);
                } else {
                    app.asked.push(if searched { Ask::PasteDeck } else { Ask::PasteWords });
                }
                Outcome::done()
            }),
            "z" | "y" if ctrl && !(name == "y" && (mac || shift)) => {
                if self.edits(app, &mut |_| ()) {
                    *key = (if name == "z" && !shift { "undo" } else { "redo" }, false, false, false);
                }
                None
            }
            "backspace" | "delete" if words => {
                if self.edits(app, &mut |field| field.mark_rest(name)) {
                    *key = (name, false, false, false);
                }
                None
            }
            _ => None,
        }
    }
}

/// What is typed to bring `words` in from the clipboard: in a field of `many` lines each line after the first begins with Enter;
/// in a field of one they are one line, as Compose's `singleLine` makes of them. Control letters are left out.
pub fn pasting(words: &str, many: bool) -> Vec<Pasting> {
    let words = words.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n").replace('\t', " ");
    let words = words.trim_end_matches('\n');
    let clean = |line: &str| line.chars().filter(|c| !c.is_control()).collect::<String>();
    if !many {
        return vec![Pasting::Words(clean(&words.replace('\n', " ")))];
    }
    let mut out = Vec::new();
    for (i, line) in words.split('\n').enumerate() {
        if i > 0 {
            out.push(Pasting::Enter);
        }
        out.push(Pasting::Words(clean(line)));
    }
    out
}

/// One thing typed of what is pasted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pasting {
    /// Words.
    Words(String),
    /// Another line.
    Enter,
}

impl Pasting {
    /// As the window is told of it.
    pub fn input(&self) -> Input<'_> {
        self.input_with(false)
    }

    /// The same where Enter sends what is written, and only with Shift begins another line.
    pub fn input_with(&self, shift: bool) -> Input<'_> {
        match self {
            Pasting::Words(words) => Input::Typed(words),
            Pasting::Enter => Input::Key("enter", false, shift, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Pasting, pasting};

    #[test]
    fn what_is_pasted_is_one_line_in_a_field_of_one_and_as_it_was_in_a_note() {
        let words = |w: &str| Pasting::Words(w.to_string());
        assert_eq!(pasting("Marsh\r\nchoir\t2\n", false), [words("Marsh choir 2")]);
        assert_eq!(
            pasting("a\r\n\nb\u{7}\n", true),
            [words("a"), Pasting::Enter, words(""), Pasting::Enter, words("b")]
        );
        assert_eq!(pasting("", true), [words("")]);
    }
}
