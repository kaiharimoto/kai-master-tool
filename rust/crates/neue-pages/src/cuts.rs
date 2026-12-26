//! What a cut breaks (`NeueEffects`): an edit that takes a card's last copy out of the deck on the builder names the combos, the
//! mapped boards and the playbook's lines that used it, with Undo.

use neue_core::deck::deck_dependents::{self, Of};
use neue_core::model::deck::Deck;
use neue_store::shelf::{Answer, Asked};

use crate::shell::{App, Held, Note};
use crate::tools::Cut;

/// The deck on the builder as it was last looked at, and the cuts whose lines are still being looked for.
#[derive(Default)]
struct Stood {
    deck: Option<(Option<String>, Deck)>,
    asked: Vec<(Edit, Asked<Vec<Of>>)>,
}

/// An edit of a saved deck: its id, and its cards before and after.
#[derive(Clone)]
struct Edit {
    id: Option<String>,
    before: Deck,
    after: Deck,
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
    let edit = Edit { id, before, after: deck };
    let root = app.folder.clone();
    // The deck's files are read where the library is written, so that no disk holds the window.
    let Some(library) = &mut app.library else {
        let broke = cut.breaks(root.as_ref());
        return says(app, edit, &broke) || heard;
    };
    let asked = library.ask_each(move |_| cut.breaks(root.as_ref()));
    app.with(|stood: &mut Stood, _| stood.asked.push((edit, asked)));
    hear(app) || heard
}

/// What the cuts broke, as far as it is known by now. Whether something is said.
fn hear(app: &mut App) -> bool {
    let came = app.with(|stood: &mut Stood, _| {
        let mut came = Vec::new();
        stood.asked.retain(|(edit, asked)| match asked.now() {
            Answer::Waits => true,
            Answer::Came(broke) => {
                came.push((edit.clone(), broke));
                false
            }
            Answer::Never => false,
        });
        came
    });
    came.into_iter().fold(false, |said, (edit, broke)| says(app, edit, &broke) || said)
}

/// What the cut `edit` broke, with the way back from that edit and no other: none where the deck has gone on already.
fn says(app: &mut App, edit: Edit, broke: &[Of]) -> bool {
    if broke.is_empty() {
        return false;
    }
    let words: Vec<String> = broke.iter().map(deck_dependents::words).collect();
    let note = Note::new(words.join(" \u{b7} "));
    let stands = app.builder.deck == edit.after;
    let back = move |app: &mut App| app.builder.put_back(edit.id.as_deref(), &edit.before, &edit.after);
    app.notes.say(if stands { note.with("Undo", back) } else { note });
    true
}
