//! What a cut breaks (`NeueEffects`): an edit that takes a card's last copy out of the deck on the builder names the combos, the
//! mapped boards and the playbook's lines that used it, with Undo.

use neue_core::deck::deck_dependents::{self, Of};
use neue_core::model::deck::Deck;
use neue_store::shelf::{Answer, Asked};

use crate::shell::{App, Held, Note};
use crate::tools::Cut;

/// The deck on the builder as it was last looked at, and the cuts whose lines are still being looked for, each with the deck it left.
#[derive(Default)]
struct Stood {
    deck: Option<(Option<String>, Deck)>,
    asked: Vec<(Deck, Asked<Vec<Of>>)>,
}

impl Held for Stood {
    fn make(_: &App) -> Self {
        Stood::default()
    }
}

/// Looks at the deck again. Only an edit of the one that is open is a cut: another deck opened is none. Whether something is said.
pub(crate) fn follow(app: &mut App) -> bool {
    let heard = app.held::<Stood>().is_some_and(|stood| !stood.asked.is_empty()) && hear(app);
    let now = &app.builder;
    let same = |(id, deck): &(Option<String>, Deck)| *id == now.deck_id && *deck == now.deck;
    if app.held::<Stood>().is_some_and(|stood| stood.deck.as_ref().is_some_and(same)) {
        return heard;
    }
    let (id, deck) = (now.deck_id.clone(), now.deck.clone());
    let before = app.with(|stood: &mut Stood, _| stood.deck.replace((id.clone(), deck.clone())));
    let Some((_, before)) = before.filter(|(was, _)| id.is_some() && *was == id) else { return heard };
    let Some(cut) = Cut::of(app, id.as_deref(), &before, &deck) else { return heard };
    let root = app.folder.clone();
    // The deck's files are read where the library is written, so that no disk holds the window.
    let Some(library) = &mut app.library else {
        let broke = cut.breaks(root.as_ref());
        return says(app, &deck, &broke) || heard;
    };
    let asked = library.ask_each(move |_| cut.breaks(root.as_ref()));
    app.with(|stood: &mut Stood, _| stood.asked.push((deck, asked)));
    hear(app) || heard
}

/// What the cuts broke, as far as it is known by now. Whether something is said.
fn hear(app: &mut App) -> bool {
    let came = app.with(|stood: &mut Stood, _| {
        let mut came = Vec::new();
        stood.asked.retain(|(deck, asked)| match asked.now() {
            Answer::Waits => true,
            Answer::Came(broke) => {
                came.push((deck.clone(), broke));
                false
            }
            Answer::Never => false,
        });
        came
    });
    came.into_iter().fold(false, |said, (deck, broke)| says(app, &deck, &broke) || said)
}

/// What the cut that left `deck` broke. Its Undo stands only while it is what an undo would take back.
fn says(app: &mut App, deck: &Deck, broke: &[Of]) -> bool {
    if broke.is_empty() {
        return false;
    }
    let words: Vec<String> = broke.iter().map(deck_dependents::words).collect();
    let note = Note::new(words.join(" \u{b7} "));
    let undoes = app.builder.deck == *deck;
    app.notes.say(if undoes { note.with("Undo", |app| app.builder.undo()) } else { note });
    true
}
