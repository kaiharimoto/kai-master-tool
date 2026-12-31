//! The tools of the question tray ([`super::questions`], IMPROVEMENTS 126): one that has a question held for the person, and one that
//! reads what they answered.

use super::ai_tools::{self, names_of};
use super::tool_spec::{ToolGroup, ToolSpec, schema};

/// Holds a question.
pub const HOLD: &str = "hold_question";
/// Reads the tray.
pub const HELD: &str = "held_questions";

fn hold() -> ToolSpec {
    let mut spec = ToolSpec::new(
        HOLD,
        "Holds a yes-or-no question for the person, who answers it when they are there, on the desk or the phone. It is held for the deck you work on, and returns at once: go on with \
         other work, and write nothing that rests on it until it is answered. Use it for whatever you cannot settle with a tool and would \
         otherwise guess: a claim only their experience decides, a choice that is theirs, evidence that points both ways. Look it up first: \
         what a tool can settle is no question. Give the evidence each way, the side against your claim too. What they said no to is never \
         asked again, in other words neither; held_questions says what they answered.",
        schema(|b| {
            b.string("claim", "What they say yes or no to: one plain sentence that is true or false", true);
            b.string("why", "Why you think it is so, in a sentence or two", true);
            b.string("changes", "What a yes would change, in a sentence", true);
            b.strings(
                "for",
                "What speaks for it, a line each, with where it is from (a tool, a game, a page)",
                false,
                None,
            );
            b.strings("against", "What speaks against it, the same way", false, None);
            b.string(
                "unlike",
                "Only when you were told it reads like another, or stands beside a no of theirs: how it is a different question. They see this",
                false,
            );
            ai_tools::ops(
                b,
                "Only when it is about the deck's cards: the change itself, in order, as edit_deck takes it. Nothing is changed by \
                 it, now or by a yes. The app works out what it comes to, so that their no holds for it in any words",
                false,
            );
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn held() -> ToolSpec {
    let mut spec = ToolSpec::new(
        HELD,
        "Reads the questions held for the person about a deck: what they answered, in their own words, and what still waits. Go by their \
         answers.",
        schema(|b| b.string("deck_id", "The deck; the open deck when omitted", false)),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

/// Both.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![hold(), held()]
}

/// Their names.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}
