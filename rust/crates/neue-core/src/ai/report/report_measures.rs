//! `core/ai/report/ReportMeasures.kt`, as far as a filed report keeps it: a measure counted by the app beside the scores Ai
//! gives itself, and what a report says when nothing has. Counting them (`ReportMeasures.of`) reads the exam's sittings, the
//! duels' records and the misplay reviews, which are later slices'.

use crate::kotlinx_class;

kotlinx_class! {
    /// `ReportMeasures.Measured`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Measured {
        /// What it is.
        "what" => pub what: String,
        /// Its number, in words.
        "value" => pub value: String,
        /// What it rests on.
        "detail" => pub detail: String = String::new(),
    }
}

/// `ReportMeasures.NONE`.
pub const NONE: &str = concat!(
    "Nothing has measured how well it plays this deck yet. Its duels with the deck against you on the Duel page ",
    "count here (each side playing only its own seat), and so does its exam when the deck is studied from a course with replays."
);
