//! What a yes does by itself, a row for each kind of [`Deed`](neue_core::ai::questions::tray::Deed): whoever has a question of theirs
//! change something adds a row. The tray calls it as the person answers, and its undoing as they take the answer back.

use neue_core::ai::questions::tray::Question;

use crate::shell::App;

/// A kind of change a question may make. **What stands is compared first**: a change is made only where its deck and what it changes are as `deck` and
/// `was` of the question say, or its key is what stands already, and then nothing more is; anything else is an error in words.
pub(crate) struct Kind {
    /// Its name in the question.
    pub name: &'static str,
    /// Makes the change of this deck's question, by the function the person's own click would call: what was made or changed, each as its store names
    /// it, or why it could not be.
    pub does: fn(&mut App, &str, &Question) -> Result<Vec<String>, String>,
    /// Takes back what it made, or says why it cannot be, and then it stands.
    pub undoes: fn(&mut App, &str, &Question, &[String]) -> Result<(), String>,
}

/// Every kind this version knows.
const KINDS: &[Kind] = &[];

/// How `q`'s change is made; none where it makes none, or one this version does not know.
pub(crate) fn of(q: &Question) -> Option<&'static Kind> {
    let deed = q.does.as_ref()?;
    let kinds = KINDS.iter();
    #[cfg(test)]
    let kinds = kinds.chain(super::tests::KINDS);
    kinds.into_iter().find(|kind| kind.name == deed.kind)
}
