//! What a yes does by itself, a row for each kind of [`Deed`](neue_core::ai::questions::tray::Deed): whoever has a question of theirs
//! change something adds a row. The tray calls it as the person answers, and its undoing as they take the answer back.

use neue_core::ai::questions::cards;
use neue_core::ai::questions::reading::Reading;
use neue_core::ai::questions::tray::{self, Question, State};

use super::{guide_words, taught, writes};
use crate::shell::App;

/// What a no does.
pub(crate) type Refuses = fn(&mut App, &str, &Question) -> Result<(), String>;

/// A kind of change a question may make. **What stands is compared first**: a change is made only where its deck and what it changes are as `deck` and
/// `was` of the question say, or its key is what stands already, and then nothing more is; anything else is an error in words.
pub(crate) struct Kind {
    /// Its name in the question.
    pub name: &'static str,
    /// The change in words, read out of `data` and `was` by code: the person sees it beside what was said of it, and says yes to this. Words that are not
    /// the app's own can only stand in it quoted ([`Reading::quotes`]). `every_kind_quotes_what_is_not_the_apps_own` holds each row to it.
    pub says: fn(&App, &Question) -> Reading,
    /// Makes the change of this deck's question, by the function the person's own click would call: what was made or changed, each as its store names
    /// it, or why it could not be. **What stands already is named too**: the app may have closed between the change and its record, and what is not
    /// named can never be undone.
    pub does: fn(&mut App, &str, &Question) -> Result<Vec<String>, String>,
    /// Takes back what it made, or says why it cannot be, and then it stands.
    pub undoes: fn(&mut App, &str, &Question, &[String]) -> Result<(), String>,
    /// What a no does, for a change that stands until the person has spoken; none for one that a no leaves unmade.
    pub refuses: Option<Refuses>,
    /// Where else it has to be answered, in words, for a change that only one device can make; none where it can be here.
    pub elsewhere: fn(&App, &Question) -> Option<Reading>,
    /// Whether what a no took out stays out, so that the no cannot be taken back.
    pub lasting: bool,
}

/// Every kind this version knows.
const KINDS: &[Kind] = &[
    Kind {
        name: writes::KIND,
        says: writes::shows,
        does: writes::does,
        undoes: writes::undoes,
        refuses: Some(writes::refuses),
        elsewhere: writes::elsewhere,
        lasting: true,
    },
    super::siding::ROW,
    super::ruling::ROW,
    taught::ROW,
    guide_words::ROW,
];

/// Their names, for the test that holds every row.
#[cfg(test)]
pub(super) fn names() -> Vec<&'static str> {
    KINDS.iter().map(|kind| kind.name).collect()
}

/// How `q`'s change is made; none where it makes none, or one this version does not know.
pub(crate) fn of(q: &Question) -> Option<&'static Kind> {
    let deed = q.does.as_ref()?;
    let kinds = KINDS.iter();
    #[cfg(test)]
    let kinds = kinds.chain(super::tests::KINDS);
    kinds.into_iter().find(|kind| kind.name == deed.kind)
}

/// Said where a question makes a change this version does not know.
pub(crate) const UNKNOWN: &str = "This version of the app does not know how to do that. Update it, then try again.";

/// `q`'s change as the app reads it, never as anybody put it; none where it makes none.
pub(crate) fn says(app: &App, q: &Question) -> Option<String> {
    let deed = q.does.as_ref()?;
    let said = match of(q) {
        Some(kind) => (kind.says)(app, q),
        // Another version's, or a file's own.
        None => {
            cards::read(deed).map_or_else(|| Reading::says(UNKNOWN), |moved| cards::says(&moved, &app.builder.cards))
        }
    };
    Some(said.text().to_string())
}

/// Whether the app does nothing by itself for a yes to `q`: a question in words alone, or a change of a deck's cards. The person is told so.
pub(crate) fn does_nothing(q: &Question) -> bool {
    q.does.is_none() || is_word(q)
}

/// Whether a yes to `q` is the person's word and no more: a change of a deck's cards, which is proposed then and applied by them.
pub(crate) fn is_word(q: &Question) -> bool {
    q.does.as_ref().is_some_and(|deed| deed.kind == cards::KIND)
}

/// Where else `q` is answered; none where it can be here.
pub(crate) fn elsewhere(app: &App, q: &Question) -> Option<String> {
    of(q).and_then(|kind| (kind.elsewhere)(app, q)).map(|said| said.text().to_string())
}

/// Whether the person's answer to `q` stands for good: what it did was done, and cannot be undone from here.
pub(crate) fn lasts(q: &Question) -> bool {
    let out = q.became().is_some_and(|e| e.kind == tray::UNDONE);
    out && q.state() != State::Yes && of(q).is_some_and(|kind| kind.lasting)
}
