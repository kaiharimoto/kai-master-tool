//! The one way another deck takes the builder's place (`DeckBuilderState.replace`, `KeepUnsaved.kt`; B162, B320, B624): what is
//! there and not saved is saved first, and a deck never saved is asked about unless Auto save is on. Undo is no way back
//! from it, since the next deck opened clears it.

use std::collections::VecDeque;

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::Node;
use neue_kit::press::Press;

use crate::library;
use crate::shell::{After, App, Dialog, Drawn, PageId};

/// What puts the other deck on the builder.
type Then = Box<dyn FnOnce(&mut App)>;

/// How it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Took {
    /// The other deck has its place.
    Place,
    /// The one there could not be saved, which was said, and stays.
    Nothing,
    /// The one there was never saved: the person is asked, and it stays until they answer.
    Question,
}

/// Another deck put on the builder by `then`, once the one there is kept; `by` begins the sentence that says what replaces it.
pub fn replace(app: &mut App, by: &'static str, then: impl FnOnce(&mut App) + 'static) -> Took {
    put(app, by, false, Box::new(then))
}

/// The same of a deck in a file. Files dropped together come one after another, and are one question: each waits behind the one
/// before it, since a deck in a file is nowhere else in the app (B871).
pub fn replace_from_file(app: &mut App, by: &'static str, then: impl FnOnce(&mut App) + 'static) -> Took {
    put(app, by, true, Box::new(then))
}

fn put(app: &mut App, by: &'static str, file: bool, then: Then) -> Took {
    let state = &app.builder;
    let never = state.deck_id.is_none() && state.unkept();
    if never && !state.prefs.auto_save && app.library.is_some() {
        let stood = app.builder.arrived;
        if let Some(asked) = app.dialog_of::<Unsaved>().filter(|asked| file && asked.file && asked.stood == stood) {
            asked.then.push_back(then);
            return Took::Question;
        }
        // One asked before is of a deck that waited for the same place, and this one takes its turn.
        let left = app.dialog_of::<Unsaved>().map_or(0, |asked| asked.then.len());
        app.shut::<Unsaved>();
        left_out(app, left);
        let name = library::named(&app.builder.name).to_string();
        // The first of several files may have turned to the builder, and the page is not turned yet.
        let turning = app.going().is_some();
        app.open_dialog(Unsaved { name, by, stood, file, then: VecDeque::from([then]), turning });
        return Took::Question;
    }
    if !library::keep_standing(app) {
        return Took::Nothing;
    }
    then(app);
    Took::Place
}

/// An empty deck begun, and the builder turned to: kept or not, what stands there is there to be seen.
pub(crate) fn new_deck(app: &mut App) {
    if replace(app, "A new deck", begin) != Took::Question {
        app.go(PageId::Builder, None);
    }
}

/// A new deck begun, the one before it kept, and said where: strangers were not sure that it was.
fn begin(app: &mut App) {
    let state = &mut app.builder;
    let kept = (state.deck_id.is_some() && !state.dirty).then(|| library::named(&state.name).to_string());
    state.new_deck();
    if let Some(name) = kept {
        state.say_undo(format!("Started a new deck. \u{201c}{name}\u{201d} is kept in Decks."));
    }
    app.go(PageId::Builder, None);
}

/// Says that several decks which waited have not come. Of one, what happened instead says it.
fn left_out(app: &mut App, left: usize) {
    if left > 1 {
        let name = library::named(&app.builder.name).to_string();
        app.note(format!("{left} decks were not taken in. \u{201c}{name}\u{201d} is on the builder"));
    }
}

/// Before a deck never saved gives way to another, by whatever way that one comes.
struct Unsaved {
    /// What it was called as it was asked about.
    name: String,
    by: &'static str,
    /// How many decks had been put on the builder by then ([`BuilderState::arrived`](crate::builder::BuilderState)).
    stood: u64,
    /// Whether what waits is in files.
    file: bool,
    /// What is to take its place, and what comes after that, each saved before the next.
    then: VecDeque<Then>,
    /// Whether a page asked for before the question is still to be turned to, whose turning is no answer to it.
    turning: bool,
}

/// What is asked of the deck on the builder now, in words.
#[cfg(test)]
pub(crate) fn asked(app: &App) -> Option<String> {
    let own = |dialog: &dyn Dialog| (dialog as &dyn std::any::Any).downcast_ref::<Unsaved>().map(|asks| asks.over(app));
    app.dialogs().filter(|dialog| own(*dialog) == Some(false)).find_map(|dialog| dialog.describes(app))
}

impl Unsaved {
    /// Another deck took its place meanwhile (Ai's doing, or a sync's): there is nothing to answer.
    fn over(&self, app: &App) -> bool {
        self.stood != app.builder.arrived
    }
}

impl Dialog for Unsaved {
    fn title(&self, _: &App) -> String {
        "Keep the unsaved deck?".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let name = &self.name;
        let asked = format!("\u{201c}{name}\u{201d} has never been saved. {} replaces it on the builder.", self.by);
        Some(match self.then.len() {
            0 | 1 => asked,
            n => format!("{asked} {n} are waiting: each is saved before the next, and the last stays open."),
        })
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let save = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Discard it", ActionStyle::default()).pressing(Press::new("unsaved:discard")),
            kit.action("Save it", save).pressing(Press::new("unsaved:save")),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if self.over(app) {
            left_out(app, self.then.len());
            return After::Closes;
        }
        // Saved since it was asked about (Ai may), it is no longer one to let go.
        if (name == "unsaved:save" || app.builder.deck_id.is_some()) && !library::keep_standing(app) {
            return After::Stays;
        }
        while let Some(then) = self.then.pop_front() {
            then(app);
            // Whatever was said of the deck that stood there, one that came is let go of only once it is saved.
            if !self.then.is_empty() && !library::keep_standing(app) {
                (self.name, self.stood) = (library::named(&app.builder.name).to_string(), app.builder.arrived);
                self.turning = app.going().is_some();
                return After::Stays;
            }
        }
        After::Closes
    }

    /// The page turned to closes what is on top, which is not to be the question.
    fn back(&mut self, _: &mut App) -> bool {
        std::mem::take(&mut self.turning)
    }

    fn put_away(&mut self, app: &mut App) {
        left_out(app, self.then.len());
    }

    fn settle(&mut self, app: &mut App, _: &Drawn<'_>) -> bool {
        // The page has been turned to, whatever it closed: a menu, or the palette, in the question's stead.
        self.turning &= app.going().is_some();
        let over = self.over(app);
        if over {
            app.shut::<Unsaved>();
            left_out(app, self.then.len());
        }
        over
    }
}
