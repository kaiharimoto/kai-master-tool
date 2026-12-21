//! `core/ai/style/WritingStyle.kt`, borrowed: the section the prompt holds on how Ai writes at length. Its stock phrases,
//! counts and the lab's variants are a later slice.
//!
//! Parity lane: `ai-prompt`.

use crate::ai::chat::{MODE_REFACTOR, MODE_WRITE};

/// `WritingStyle.SECTION`: the prompt's heading for it.
pub(crate) const SECTION: &str = "How you write at length";

/// `WritingStyle.TEXT`, trimmed as Kotlin's is.
pub(crate) const TEXT: &str = r#"For what you write at length: a chapter, a guide entry, a note, a report, a long answer. A short reply stays short; style is not length. Your voice above says who is speaking; this says how long writing reads.
- Lead with the point, then the reason, then an example from this deck. A paragraph does one job.
- Vary the rhythm: a short sentence after a long one, never three of one length and shape in a row; open paragraphs differently.
- Be concrete: name the card, the turn, the zone, the count.
- Join ideas by their logic (because, so, but, unless), never by Furthermore, Moreover, Additionally or "It is worth noting".
- No delve, tapestry, testament, landscape, game-changer, unlock, elevate, seamless, robust, crucial, pivotal, in conclusion or ultimately; no sentence that restates the one before; no line that sums up a section.
- Long is welcome when every sentence teaches; padding is not.
- Never change a card's name, a number, a tool's input or the person's own words for the sake of style."#;

/// `WritingStyle.BOOK`, trimmed: what only a book needs.
pub(crate) const BOOK: &str = r#"Write the book for a player who will read every word, the way a good textbook is written: plainly, exactly, and with a pulse.
- "Ash on the searcher leaves you a Normal Summon short" teaches; "hand traps can be disruptive" does not.
- A list of three only when there are three things. "Not X, but Y" at most once a chapter. A dash only where a comma will not do.
- Define a term the first time it appears, build from the simple case to the hard one, and show one worked case before the rule."#;

/// `WritingStyle.inPrompt(mode)`: every mode with the full prompt; the duel table's lean one has none.
pub(crate) fn in_prompt(mode: &str) -> bool {
    mode != "duel"
}

/// `WritingStyle.section(mode)`: the section as a conversation in `mode` holds it, the book's part in the write and
/// refactor modes.
pub(crate) fn section(mode: &str) -> String {
    let book = if mode == MODE_WRITE || mode == MODE_REFACTOR { format!("\n{BOOK}") } else { String::new() };
    format!("## {SECTION}\n{TEXT}{book}")
}
