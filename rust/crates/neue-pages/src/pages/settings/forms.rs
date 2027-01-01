//! What is written on a settings page besides its search: a place's address and password, this device's name, where the site
//! is. Kept while its topic is open and let go of with it, as Kotlin's `remember` keeps it; a password is drawn as dots and
//! never read out.

use std::collections::HashMap;

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Modifier, Node};
use neue_kit::press::Press;
use neue_kit::text::Caret;

use crate::desk::{Input, Outcome};
use crate::parts::{Writing, Wrote};
use crate::shell::{App, Field};

/// A field of a settings page.
pub(super) struct Line {
    /// What the page calls it.
    pub name: &'static str,
    /// Whether it is drawn as dots.
    pub secret: bool,
    /// The most letters it holds.
    pub most: usize,
    /// What it says before anything is written in it.
    pub kept: fn(&App) -> &str,
    /// What Enter in it does (`onSubmit`).
    pub done: fn(&mut App, &mut Forms),
    /// What leaving it does (`onFocusChange`).
    pub left: fn(&mut App, &mut Forms),
}

/// A field that does nothing of its own.
pub(super) const LINE: Line =
    Line { name: "", secret: false, most: usize::MAX, kept: |_| "", done: |_, _| {}, left: |_, _| {} };

/// The page's fields.
#[derive(Default)]
pub(super) struct Forms {
    /// What each says since it was written in, by its name.
    said: HashMap<&'static str, String>,
    /// The one with the keys.
    writing: Option<(&'static Line, Writing)>,
    /// The place looked at but not yet synced with, and the one that was synced with then (`remember(prefs.service)`).
    pub place: Option<(String, String)>,
    /// Whether a server was tried from here, and whether that is still under way.
    pub tried: bool,
    pub trying: bool,
    /// Whether the address pasted held no sign-in.
    pub refused: bool,
}

impl Forms {
    /// What `line` says.
    pub fn says<'a>(&'a self, app: &'a App, line: &Line) -> &'a str {
        self.said.get(line.name).map_or_else(|| (line.kept)(app), String::as_str)
    }

    /// Whether the person wrote in `line` since it last said what is kept.
    pub fn wrote(&self, line: &Line) -> bool {
        self.said.contains_key(line.name)
    }

    /// `line` made to say `words`, the caret after them where it has the keys.
    pub fn say(&mut self, line: &'static Line, words: &str) {
        self.said.insert(line.name, words.to_string());
        if let Some((_, writing)) = self.writing.as_mut().filter(|(of, _)| of.name == line.name) {
            writing.kept(words.to_string());
        }
    }

    /// `line` says what is kept again.
    pub fn forget(&mut self, app: &App, line: &'static Line) {
        self.said.remove(line.name);
        let kept = (line.kept)(app).to_string();
        if let Some((_, writing)) = self.writing.as_mut().filter(|(of, _)| of.name == line.name) {
            writing.kept(kept);
        }
    }

    /// What the field with the keys says; dots for a password's.
    pub fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|(_, writing)| writing.field.text())
    }

    /// Its field that has the keys handed to `change` (`Page::edits`). Whether one has them.
    pub fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        self.writing.as_mut().is_some_and(|(_, writing)| {
            change(&mut writing.field);
            true
        })
    }

    /// What the field with the keys is called.
    pub fn typing(&self) -> Option<&str> {
        self.writing.as_ref().map(|(line, _)| line.name)
    }

    /// The keys put in `line`.
    pub fn write(&mut self, app: &mut App, line: &'static Line) {
        if self.writing.as_ref().is_some_and(|(of, _)| of.name == line.name) {
            return;
        }
        self.let_go(app);
        let mut writing = Writing::new(line.name, self.says(app, line), false);
        if line.secret {
            writing.field = writing.field.hidden();
        }
        self.writing = Some((line, writing));
    }

    /// The keys taken from whichever has them. Whether one had.
    pub fn let_go(&mut self, app: &mut App) -> bool {
        let Some((line, _)) = self.writing.take() else { return false };
        (line.left)(app, self);
        true
    }

    /// The keys, while a field has them; `next` is the fields down the page, for Tab.
    pub fn takes(&mut self, app: &mut App, input: &Input<'_>, next: &[&'static Line]) -> Outcome {
        let Some((line, writing)) = &mut self.writing else { return Outcome::default() };
        let line = *line;
        if let Input::Key("tab", false, back, false) | Input::Again("tab", false, back, false) = *input {
            let at = next.iter().position(|of| of.name == line.name);
            let to = at.and_then(|at| if back { at.checked_sub(1) } else { Some(at + 1) });
            match to.and_then(|to| next.get(to)) {
                Some(to) => self.write(app, to),
                // Past the last of them it goes on to the page's other controls.
                None => return Outcome::default(),
            }
            return Outcome::done();
        }
        match writing.takes(input) {
            Wrote::Nothing => return Outcome::default(),
            Wrote::Moved => {}
            Wrote::Changed => {
                let kept = first(writing.field.text(), line.most).to_string();
                writing.kept(kept.clone());
                self.said.insert(line.name, kept);
                self.refused = false;
            }
            Wrote::Done => (line.done)(app, self),
        }
        Outcome::done()
    }

    /// `line` as it is drawn, on a line of its own or a `dense` one: `placeholder` while it says nothing.
    pub fn draw(&self, kit: &Kit, app: &App, line: &Line, placeholder: &str, dense: bool) -> Node {
        let writing = self.writing.as_ref().filter(|(of, _)| of.name == line.name);
        let said = self.says(app, line);
        let caret = writing.map(|(_, writing)| writing.field.caret());
        // A dot a letter as Compose counts them.
        let units = |text: &str| text.encode_utf16().count();
        let dots = line.secret.then(|| "\u{2022}".repeat(units(said)));
        let caret = caret.map(|Caret { at, from }| {
            let place = |at: usize| if line.secret { units(&said[..at]) * '\u{2022}'.len_utf8() } else { at };
            Caret { at: place(at), from: place(from) }
        });
        let shown = dots.as_deref().unwrap_or(said);
        let node = if dense {
            kit.dense_typed(shown, placeholder, caret)
        } else {
            kit.field_typed(shown, None, placeholder, caret, None)
        };
        let node = if line.secret { node.outside(vec![Modifier::HoldsKey(said.to_string())]) } else { node };
        node.outside(vec![Modifier::Press(Press::field(line.name))]).named(line.name)
    }
}

/// The first `most` letters of `text`, as Kotlin counts them (`take`), and never half of one.
pub(super) fn first(text: &str, most: usize) -> &str {
    let mut units = 0;
    let end = text.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > most
    });
    end.map_or(text, |(at, _)| &text[..at])
}

/// How a line of actions is drawn.
pub(super) const PLAIN: ActionStyle =
    ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };
