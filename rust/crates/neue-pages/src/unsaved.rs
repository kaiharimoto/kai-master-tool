//! The one way another deck takes the builder's place (`DeckBuilderState.replace`, `KeepUnsaved.kt`; B162, B320, B624): what is
//! there and not saved is saved first, and a deck never saved is asked about unless Auto save is on. Undo is no way back
//! from it, since the next deck opened clears it.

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
    let state = &app.builder;
    let never = state.dirty && state.deck_id.is_none() && state.deck.total_cards() > 0;
    if never && !state.prefs.auto_save && app.library.is_some() {
        // One asked before is of a deck that waited for the same place, and this one takes its turn.
        app.shut::<Unsaved>();
        let (name, stood) = (library::named(&app.builder.name).to_string(), app.builder.arrived);
        app.open_dialog(Unsaved { name, by, stood, then: Some(Box::new(then)) });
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
    /// What it was called as it was asked about.
    name: String,
    by: &'static str,
    /// How many decks had been put on the builder by then ([`BuilderState::arrived`](crate::builder::BuilderState)).
    stood: u64,
    then: Option<Then>,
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
        Some(format!("\u{201c}{name}\u{201d} has never been saved. {} replaces it on the builder.", self.by))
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
            return After::Closes;
        }
        // Saved since it was asked about (Ai may), it is no longer one to let go.
        if (name == "unsaved:save" || app.builder.deck_id.is_some()) && !library::keep_standing(app) {
            return After::Stays;
        }
        if let Some(then) = self.then.take() {
            then(app);
        }
        After::Closes
    }

    fn settle(&mut self, app: &mut App, _: &Drawn<'_>) -> bool {
        let over = self.over(app);
        if over {
            app.shut::<Unsaved>();
        }
        over
    }
}
