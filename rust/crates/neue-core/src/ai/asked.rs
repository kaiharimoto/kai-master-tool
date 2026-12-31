//! What a run of Ai's waits on the person for (`AiState.kt`'s `Confirm` and `Question` in `:neue`), and what they said: words
//! alone, so that the tools, the run and the panel share them without one knowing another.

use crate::model::card::CardId;

/// Something the run waits on the person for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// `Confirm`: whether to do it.
    Confirm {
        /// What, in a line.
        title: String,
        /// What it would do.
        detail: String,
        /// The tool that asks.
        action: String,
        /// All that it was given, where `detail` cut any of it; empty where that is all.
        whole: String,
    },
    /// `Question`: a question of Ai's (`ask_user`).
    Question {
        /// The question.
        question: String,
        /// Its answers to choose from.
        options: Vec<String>,
        /// Whether more than one may be chosen.
        multiple: bool,
        /// The cards it is about.
        cards: Vec<CardId>,
        /// What Ai understood so far.
        heard: Vec<String>,
    },
}

/// The person's answer to an [`Asked`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// To a [`Asked::Confirm`].
    Confirmed(bool),
    /// To a [`Asked::Question`], in words.
    Words(String),
}
