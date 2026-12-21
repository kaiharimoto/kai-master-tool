//! `core/ai/report/book/SuggestionsTool.kt`, borrowed: the read of Editor Suggestions and the person's own lines in it,
//! which the evidence ledger counts as their words.

use std::sync::LazyLock;

use crate::kotlin::{self, regex::Regex};

/// `SuggestionsTool.READ`.
pub(crate) const READ: &str = "suggestions";

static PERSON_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^\\s+The person (wrote|said|wants the title)( \\(new\\))?: \u{201c}", false));

/// `SuggestionsTool.personLines(content)`: the lines of the person's own words, each trimmed.
pub(crate) fn person_lines(content: &str) -> String {
    kotlin::lines(content)
        .into_iter()
        .filter(|l| PERSON_LINE.contains_match_in(l))
        .map(kotlin::trim)
        .collect::<Vec<_>>()
        .join("\n")
}
