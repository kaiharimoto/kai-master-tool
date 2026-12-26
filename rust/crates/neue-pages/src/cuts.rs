//! What a cut breaks (`NeueEffects`): an edit that takes a card's last copy out of the deck on the builder names the combos, the
//! mapped boards and the playbook's lines that used it, with Undo.

use neue_core::deck::deck_dependents;
use neue_core::model::deck::Deck;

use crate::shell::{App, Held, Note};
use crate::tools;

/// The deck on the builder as it was last looked at.
#[derive(Default)]
struct Stood(Option<(Option<String>, Deck)>);

impl Held for Stood {
    fn make(_: &App) -> Self {
        Stood::default()
    }
}

/// Looks at the deck again. Only an edit of the one that is open is a cut: another deck opened is none.
pub(crate) fn follow(app: &mut App) {
    let now = &app.builder;
    let same = |(id, deck): &(Option<String>, Deck)| *id == now.deck_id && *deck == now.deck;
    if app.held::<Stood>().is_some_and(|stood| stood.0.as_ref().is_some_and(same)) {
        return;
    }
    let (id, deck) = (now.deck_id.clone(), now.deck.clone());
    let before = app.with(|stood: &mut Stood, _| stood.0.replace((id.clone(), deck.clone())));
    let Some((_, before)) = before.filter(|(was, _)| id.is_some() && *was == id) else { return };
    let broke = tools::cut_breaks(app, id.as_deref(), &before, &deck);
    if !broke.is_empty() {
        let words: Vec<String> = broke.iter().map(deck_dependents::words).collect();
        app.notes.say(Note::new(words.join(" \u{b7} ")).with("Undo", |app| app.builder.undo()));
    }
}
