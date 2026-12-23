//! Out of the app.

use crate::shell::App;

/// What is written out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    Travel,
    Offline,
    Pdf,
    Picture(usize),
    Pictures,
    Notes,
    Outline(bool),
    Thumbnail(usize),
}

pub(super) fn ask(app: &mut App, _what: What) {
    app.missing("Writing a presentation out");
}
