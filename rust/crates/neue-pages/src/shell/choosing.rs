//! Words on a page chosen by hand and copied (`SelectionContainer`): a drag chooses from where it was pressed, a second press a
//! word and a third all of one text, Shift goes on from where the choosing began, and `Ctrl C` copies. A right-click, or a finger
//! held still, opens a menu of what to do with them, on the word there when nothing was chosen under it.
//!
//! One thing is chosen in the window at a time, and a press anywhere else lets it go. What was chosen before something came over it
//! waits until that is gone: `Ctrl C` is then for what stands over it. What a field is then told by the keys is newer than what is
//! chosen beside it, and lets it go; so does shutting the dialog it is in, or turning its page.

use neue_core::model::card::CardId;
use neue_kit::choosing::{Choosing, Spot};
use neue_kit::kit::Kit;
use neue_kit::layout::Modifier;

use super::app::{App, Held};
use super::editing::DOUBLE_MS;
use super::field::Field;
use super::menu::{Menu, Row};
use super::page::Drawn;
use crate::ai::WORDS;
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
    /// What stood over the page as it was chosen.
    over: Over,
}

/// How many dialogs, the card opened large, and whether the palette.
type Over = (usize, Option<CardId>, bool);

fn over(app: &App) -> Over {
    (app.dialogs().count(), app.desk.viewing, app.palette.is_some())
}

/// What is chosen in the window, as whatever draws words is handed it: the box it is in, and from where to where.
pub type Choice = (String, (Spot, Spot));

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

/// What makes the words of a box ones to choose, the box called `name`: a name no other box has while it is on show, and one of
/// its own for each words it says in turn.
pub fn chooses(kit: &Kit, app: &App, name: String) -> Modifier {
    chooses_of(kit, app.builder.chosen.as_ref(), name)
}

/// The same for what is drawn without the app at hand, `chosen` what the builder was last told is ([`BuilderState::chosen`]).
///
/// [`BuilderState::chosen`]: crate::builder::BuilderState::chosen
pub fn chooses_of(kit: &Kit, chosen: Option<&Choice>, name: String) -> Modifier {
    let chosen = chosen.filter(|(on, _)| *on == name).map(|(_, range)| *range);
    Modifier::Chosen(Choosing { name, chosen, colour: kit.colors.selection })
}

/// What is chosen changed by `does`, and whatever draws words told.
fn changes<R>(app: &mut App, does: impl FnOnce(&mut Chosen) -> R) -> R {
    let over = over(app);
    app.with(|on: &mut Chosen, app| {
        on.over = over;
        let done = does(on);
        app.builder.chosen = on.range().map(|range| (on.name.clone(), range));
        done
    })
}

/// A press of the first button at `at`. Whether it is on words to choose.
pub(super) fn pressed(app: &mut App, drawn: &Drawn<'_>, at: (f32, f32), shift: bool, time: i64) -> bool {
    let Some(name) = drawn.placed.chooses_at(at.0, at.1) else { return false };
    let Some(spot) = drawn.placed.spot(name, at.0, at.1) else { return false };
    changes(app, |on| {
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
    changes(app, |on| {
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
        && changes(app, |on| {
            *on = Chosen::default();
            true
        })
}

/// The field that has the keys was written in, or its caret moved, by them: that is newer than what is chosen where the field
/// stands. Whether anything was let go.
pub(super) fn written(app: &mut App) -> bool {
    let over = over(app);
    app.held::<Chosen>().is_some_and(|on| on.over == over) && let_go(app)
}

/// The dialog `at` from the first is shut: what was chosen in it, or in one over it, is gone with it.
pub(super) fn shut(app: &mut App, at: usize) {
    if app.held::<Chosen>().is_some_and(|on| on.over.0 > at) {
        let_go(app);
    }
}

/// Another page is on show: what was chosen on the last one is out of sight. Ai's panel stands beside them all.
pub(super) fn turned(app: &mut App) {
    if app.held::<Chosen>().is_some_and(|on| !on.name.starts_with(WORDS)) {
        let_go(app);
    }
}

/// What is chosen copied, unless something has come over it since. Whether anything was.
pub(super) fn copy(app: &mut App) -> bool {
    let over = over(app);
    let chosen = app.held::<Chosen>().filter(|on| on.over == over).map(|on| on.words.clone());
    let Some(text) = chosen.filter(|words| !words.is_empty()) else {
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
    changes(app, |on| {
        let under = on.name == name && on.range().is_some_and(|(from, to)| (from..=to).contains(&spot));
        if !under {
            on.name = name.to_string();
            on.word(drawn, spot);
        }
        on.press = Press::default();
    });
    let name = name.to_string();
    let all = Row::new("all", "Select all", move |app: &mut App| {
        changes(app, |on| {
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
