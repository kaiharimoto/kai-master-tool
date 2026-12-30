//! What a yes does by itself, a row for each kind of [`Deed`](neue_core::ai::questions::tray::Deed): whoever has a question of theirs
//! change something adds a row. The tray calls it as the person answers, and its undoing as they take the answer back.

use neue_core::ai::questions::tray::Question;

use crate::shell::App;

/// A kind of change a question may make.
pub(crate) struct Kind {
    /// Its name in the question.
    pub name: &'static str,
    /// Makes the change of this deck's question: what was made or changed, each as its store names it, or why it could not be.
    pub does: fn(&mut App, &str, &Question) -> Result<Vec<String>, String>,
    /// Takes it back, by what [`Question::done`] says was made; or why it could not be, and then it stands.
    pub undoes: fn(&mut App, &str, &Question) -> Result<(), String>,
}

/// Every kind this version knows.
const KINDS: &[Kind] = &[];

/// How `q`'s change is made; none where it makes none, or one this version does not know.
pub(crate) fn of(q: &Question) -> Option<&'static Kind> {
    let deed = q.does.as_ref()?;
    KINDS.iter().find(|kind| kind.name == deed.kind)
}
