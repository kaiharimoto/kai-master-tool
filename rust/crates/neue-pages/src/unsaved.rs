//! The one way another deck takes the builder's place (`DeckBuilderState.replace`, `KeepUnsaved.kt`; B162, B320, B624): what is
//! there and not saved is saved first, and a deck never saved is asked about unless Auto save is on. Undo is no way back
//! from it, since the next deck opened clears it.

use std::collections::VecDeque;

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::Node;
use neue_kit::press::Press;

use crate::library;
use crate::shell::{After, App, Dialog, PageId};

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
    let state = &app.builder;
    let never = state.dirty && state.deck_id.is_none() && state.deck.total_cards() > 0;
    if never && !state.prefs.auto_save && app.library.is_some() {
        // Several decks dropped together are one question, and wait for its answer one after another (B871).
        if let Some(asked) = app.dialog_of::<Unsaved>() {
            asked.then.push_back(Box::new(then));
        } else {
            // The first of them turns to the builder, which puts away what is on top; the question is not that page's.
            let turning = app.going().is_some();
            app.open_dialog(Unsaved { by, then: VecDeque::from([Box::new(then) as Then]), turning });
        }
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

fn begin(app: &mut App) {
    app.builder.new_deck();
    app.go(PageId::Builder, None);
}

/// Before a deck never saved gives way to another, by whatever way that one comes.
struct Unsaved {
    by: &'static str,
    /// What is to take its place, and what comes after that, each saved before the next.
    then: VecDeque<Then>,
    /// Whether it was asked with a page still to be turned to, whose turning is no answer to it.
    turning: bool,
}

impl Dialog for Unsaved {
    fn title(&self, _: &App) -> String {
        "Keep the unsaved deck?".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = library::named(&app.builder.name);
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
        if name == "unsaved:save" && !library::keep_standing(app) {
            return After::Stays;
        }
        while let Some(then) = self.then.pop_front() {
            then(app);
            // Whatever was said of the deck that stood there, one that came is let go of only once it is saved.
            if !self.then.is_empty() && !library::keep_standing(app) {
                self.turning = app.going().is_some();
                return After::Stays;
            }
        }
        After::Closes
    }

    fn back(&mut self, _: &mut App) -> bool {
        std::mem::take(&mut self.turning)
    }

    /// Put away unanswered: nothing takes the deck's place, which is said where several were to.
    fn put_away(&mut self, app: &mut App) {
        let left = self.then.len();
        if left > 1 {
            app.note(format!(
                "{left} decks were not taken in. \u{201c}{}\u{201d} stays",
                library::named(&app.builder.name)
            ));
        }
    }
}
