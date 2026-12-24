//! `core/ai/chessy/ChessyLine.kt`: Chessy's line in chrome: her name lower case, set like a terminal, with the emoticon of
//! her mood.
//!
//! Parity lane: `chessy-words`.

use crate::ai::avatar::expression::Expression;

/// Her name in chrome: lower case. Prose keeps "Chessy".
pub const NAME: &str = "chessy";
/// The prompt before the emoticon.
pub const PROMPT: &str = "chessy:~$ ";
/// The phone's bar, which has no room for her name.
pub const SHORT_PROMPT: &str = "~$ ";
/// The block caret after it, drawn and never blinking.
pub const CARET: &str = "█";
/// What a screen reader hears for the line: her name, never the punctuation of a face.
pub const SPOKEN: &str = NAME;

/// `of`: her emoticon for `mood`: one for each of the twenty, so the line says how she is.
#[must_use]
pub fn of(mood: Expression) -> &'static str {
    match mood {
        Expression::Idle => "(=^·ω·^=)",
        Expression::Listening => "(=^°ω°^=)",
        Expression::Thinking => "(=^-ω·^=)",
        Expression::Working => "(=^•ω•^=)>",
        Expression::Reading => "(=^·ω·^=)_",
        Expression::Speaking => "(=^·o·^=)",
        Expression::Found => "(=^°ω°^=)!",
        Expression::Done => "(=^‿^=)",
        Expression::Waiting => "(=^·ω·^=)~",
        Expression::Oops => "(=^×ω×^=)",
        Expression::Surprised => "(=^ºoº^=)!?",
        Expression::Wink => "(=^·ω-^=)",
        Expression::Sad => "(=^;ω;^=)",
        Expression::Sleeping => "(=^-ω-^=)zZ",
        Expression::Waking => "(=^·ω·^=)?",
        Expression::Delighted => "(=^˘ω˘^=)",
        Expression::Love => "(=^˘ω˘^=)<3",
        Expression::Shy => "(=^/ω\\^=)",
        Expression::Angry => "(=^`ω´^=)",
        Expression::Crying => "(=^TωT^=)",
    }
}

/// `line`: the whole line for `mood`; `short` is the phone's.
#[must_use]
pub fn line(mood: Expression, short: bool) -> String {
    format!("{}{}{CARET}", if short { SHORT_PROMPT } else { PROMPT }, of(mood))
}
