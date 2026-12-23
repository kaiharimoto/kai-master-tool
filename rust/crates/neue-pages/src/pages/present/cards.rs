//! Cards chosen for a slide (`CardPicker`).

use crate::shell::App;

/// What the cards are for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum For {
    /// A card of its own on the slide.
    New,
    /// Cards in a row.
    Row,
    /// Those of what is selected.
    Replace,
}

pub(super) fn open(app: &mut App, _what: &For) {
    app.missing("Choosing cards for a slide");
}
