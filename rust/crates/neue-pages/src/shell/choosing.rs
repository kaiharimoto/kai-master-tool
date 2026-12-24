//! Words on a page chosen by hand and copied (`SelectionContainer`): a drag chooses from where it was pressed, a second press a
//! word and a third all of one text, Shift goes on from where the choosing began, and `Ctrl C` copies. A right-click, or a finger
//! held still, opens a menu of what to do with them, on the word there when nothing was chosen under it.
//!
//! One thing is chosen in the window at a time, and a press anywhere else lets it go.

use neue_kit::choosing::{Choosing, Spot};
use neue_kit::kit::Kit;
use neue_kit::layout::Modifier;

use super::app::{App, Held};
use super::editing::DOUBLE_MS;
use super::field::Field;
use super::menu::{Menu, Row};
use super::page::Drawn;
use crate::menus::Ask;

/// What is chosen, and the press that chooses it.
#[derive(Default)]
struct Chosen {
    /// The box it is in, by its name.
    name: String,
    /// Where the choosing began, and where it has come to.
    from: Spot,
    to: Spot,
    /// The words, as they were when they were chosen: their box may since have scrolled out of sight.
    words: String,
    press: Press,
}

#[derive(Default)]
struct Press {
    at: (f32, f32),
    time: i64,
    times: usize,
    held: bool,
}

impl Held for Chosen {
    fn make(_: &App) -> Self {
        Chosen::default()
    }
}

impl Chosen {
    fn range(&self) -> Option<(Spot, Spot)> {
        (self.from != self.to).then(|| (self.from.min(self.to), self.from.max(self.to)))
    }

    /// The two ends put, and the words between them read. Whether either is another.
    fn put(&mut self, drawn: &Drawn<'_>, from: Spot, to: Spot) -> bool {
        let moved = (self.from, self.to) != (from, to);
        (self.from, self.to) = (from, to);
        self.words = self.range().map(|range| drawn.placed.words_between(&self.name, range)).unwrap_or_default();
        moved
    }

    /// The word at `spot`.
    fn word(&mut self, drawn: &Drawn<'_>, spot: Spot) {
        let words = drawn.placed.words_in(&self.name).and_then(|all| all.get(spot.text).map(ToString::to_string));
        let mut field = Field::new(words.unwrap_or_default());
        field.mark_word(spot.byte);
        let caret = field.caret();
        self.put(drawn, Spot { byte: caret.from, ..spot }, Spot { byte: caret.at, ..spot });
    }
}

/// What makes the words of a box ones to choose, the box called `name`: a name no other box has while it is on show.
pub fn chooses(kit: &Kit, app: &App, name: String) -> Modifier {
    let chosen = app.held::<Chosen>().filter(|on| on.name == name).and_then(Chosen::range);
    Modifier::Chosen(Choosing { name, chosen, colour: kit.colors.selection })
}

/// A press of the first button at `at`. Whether it is on words to choose.
pub(super) fn pressed(app: &mut App, drawn: &Drawn<'_>, at: (f32, f32), shift: bool, time: i64) -> bool {
    let Some(name) = drawn.placed.chooses_at(at.0, at.1) else { return false };
    let Some(spot) = drawn.placed.spot(name, at.0, at.1) else { return false };
    app.with(|on: &mut Chosen, _| {
        let here = on.name == name;
        let was = &on.press;
        let again =
            here && time - was.time < DOUBLE_MS && (was.at.0 - at.0).hypot(was.at.1 - at.1) < 4.0 * drawn.density;
        let times = if again { was.times + 1 } else { 1 };
        on.name = name.to_string();
        match times {
            1 => {
                let from = if shift && here { on.from } else { spot };
                on.put(drawn, from, spot);
            }
            2 => on.word(drawn, spot),
            _ => {
                let long = drawn.placed.words_in(name).and_then(|all| all.get(spot.text).map(|words| words.len()));
                on.put(drawn, Spot { byte: 0, ..spot }, Spot { byte: long.unwrap_or_default(), ..spot });
            }
        }
        on.press = Press { at, time, times, held: true };
    });
    true
}

/// The pointer moved to `at`: what is chosen goes as far, while the button that began it is held. None where none is; else
/// whether that is any further.
pub(super) fn dragged(app: &mut App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<bool> {
    let held = |on: &Chosen| on.press.held;
    app.held::<Chosen>().filter(|on| held(on))?;
    app.with(|on: &mut Chosen, _| {
        // A double-click's hand is seldom still: its word stays chosen.
        let to = drawn.placed.spot(&on.name, at.0, at.1).filter(|_| on.press.times == 1);
        let from = on.from;
        Some(to.is_some_and(|to| on.put(drawn, from, to)))
    })
}

/// The button let go of. Whether it was choosing.
pub(super) fn released(app: &mut App) -> bool {
    app.held::<Chosen>().is_some_and(|on| on.press.held)
        && app.with(|on: &mut Chosen, _| std::mem::take(&mut on.press.held))
}

/// What is chosen let go. Whether anything was.
pub(super) fn let_go(app: &mut App) -> bool {
    app.held::<Chosen>().is_some_and(|on| on.range().is_some())
        && app.with(|on: &mut Chosen, _| {
            *on = Chosen::default();
            true
        })
}

/// What is chosen copied. Whether anything was.
pub(super) fn copy(app: &mut App) -> bool {
    let Some(text) = app.held::<Chosen>().map(|on| on.words.clone()).filter(|words| !words.is_empty()) else {
        return false;
    };
    app.asked.push(Ask::Copy { text, said: String::new() });
    true
}

/// The menu of the words at `at`, on the word there where nothing was chosen under it. Whether there are any.
pub(super) fn menu(app: &mut App, drawn: &Drawn<'_>, at: (f32, f32)) -> bool {
    let Some(name) = drawn.placed.chooses_at(at.0, at.1) else { return false };
    let Some(spot) = drawn.placed.spot(name, at.0, at.1) else { return false };
    let texts = drawn.placed.words_in(name).unwrap_or_default();
    let last = texts.last().map(|words| Spot { text: texts.len() - 1, byte: words.len() }).unwrap_or_default();
    let every = drawn.placed.words_between(name, (Spot::default(), last));
    app.with(|on: &mut Chosen, _| {
        let under = on.name == name && on.range().is_some_and(|(from, to)| (from..=to).contains(&spot));
        if !under {
            on.name = name.to_string();
            on.word(drawn, spot);
        }
        on.press = Press::default();
    });
    let name = name.to_string();
    let all = Row::new("all", "Select all", move |app: &mut App| {
        app.with(|on: &mut Chosen, _| {
            (on.name, on.words) = (name.clone(), every.clone());
            (on.from, on.to) = (Spot::default(), last);
        });
    });
    let copies = Row::new("copy", "Copy", |app: &mut App| {
        copy(app);
    });
    app.menu = Some(Menu::new("words", at, vec![copies, all]));
    true
}
