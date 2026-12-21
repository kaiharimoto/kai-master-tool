//! `core/ai/report/book/BookStyle.kt`, borrowed: a guide's private writing style taken out of a `reader_guide` answer
//! before the evidence ledger reads it.

const PRIVATE: &str = "Private writing_style for this guide only.";

/// `BookStyle.withoutPreference(answer)`: `answer` without the lines that start with the private style's mark.
pub(crate) fn without_preference(answer: &str) -> String {
    if answer.contains(PRIVATE) {
        crate::kotlin::lines(answer).into_iter().filter(|l| !l.starts_with(PRIVATE)).collect::<Vec<_>>().join("\n")
    } else {
        answer.to_string()
    }
}
