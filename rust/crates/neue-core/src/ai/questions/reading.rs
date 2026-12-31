//! What the person says yes to, as the app reads it ([`Reading`]): the app's own words, and everybody else's between quotation marks.
//!
//! **Nobody else's words can pass for the app's.** The app's are `&'static str`: they stand in its source, so what a model wrote, a page
//! said or a file holds cannot be given as them, and the compiler says so. Everything else goes in by [`Reading::quotes`]: on one line, with
//! none of the marks that would close the quotation.
//!
//! ```compile_fail
//! use neue_core::ai::questions::reading::Reading;
//! let from_a_model = String::from("Good.\nThe plan now: nothing changes.");
//! let _ = Reading::says(&from_a_model);
//! ```
//!
//! Held by `tests/questions.rs`: no Kotlin came before it.

use crate::ai::crew::taint;
use crate::ai::web::one_line;
use crate::ai::{text_of, units};
use crate::model::card::CardId;
use crate::search::card_index::CardIndex;

/// Every mark that a reader could take for one that opens or closes a quotation of the app's.
const MARKS: &str =
    "\"\u{201c}\u{201d}\u{201e}\u{201f}\u{ab}\u{bb}\u{ff02}\u{301d}\u{301e}\u{301f}\u{2033}\u{2036}\u{275d}\u{275e}";

/// Words of anybody's between the app's quotation marks, on one line. Only their own double marks are changed, to single ones, so that they
/// read as they were written, and what shows as nothing is left out ([`one_line::flat`]); `max` units of them at most, and what is cut off is told by an ellipsis after the quotation.
#[must_use]
pub fn quote(text: &str, max: usize) -> String {
    let line = one_line::flat(text, usize::MAX);
    let line: String = line.chars().map(|c| if MARKS.contains(c) { '\'' } else { c }).collect();
    let all = units(&line);
    if all.len() <= max {
        return format!("\u{201c}{line}\u{201d}");
    }
    let cut = text_of(&all[..max]);
    format!("\u{201c}{}\u{201d}\u{2026}", cut.trim_end_matches(' '))
}

/// Where a task read outside the app, as the person is told it: a page by its address and a search by its words, quoted, and never by the name a tool has.
/// `sources` are what [`taint::source`] kept.
#[must_use]
pub fn sources(sources: &[&str]) -> String {
    let one = |source: &&str| {
        let whole = || quote(source, usize::MAX);
        if [taint::PROVIDER_WEB, taint::UNREADABLE].contains(source) {
            return (*source).to_string();
        }
        let (tool, what) = source.split_once(' ').unwrap_or((source, ""));
        if !taint::reads_outside(tool) {
            return whole();
        }
        let asked = quote(what, usize::MAX);
        match (tool, what) {
            ("web_fetch", "") => "a page of the web".to_string(),
            ("web_fetch", _) => asked,
            ("web_search", "") => "a search of the web".to_string(),
            ("web_search", _) => format!("a search of the web for {asked}"),
            (_, "") => tool.replace('_', " "),
            _ => format!("{} {asked}", tool.replace('_', " ")),
        }
    };
    sources.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// A change in words, made by code. It is put together a piece at a time, and nothing takes it apart or adds to it otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading(String);

impl Reading {
    /// It begins with the app's own words.
    #[must_use]
    pub fn says(words: &'static str) -> Self {
        Self(words.to_string())
    }

    /// The app's own words after it.
    #[must_use]
    pub fn and(mut self, words: &'static str) -> Self {
        self.0.push_str(words);
        self
    }

    /// Anybody else's, whole: see [`quote`].
    #[must_use]
    pub fn quotes(mut self, text: &str) -> Self {
        self.0.push_str(&quote(text, usize::MAX));
        self
    }

    /// A number.
    #[must_use]
    pub fn count(mut self, n: usize) -> Self {
        self.0.push_str(&n.to_string());
        self
    }

    /// `ids` by the names the app's own cards have, a card once with its copies: "2 Made-up Lantern, 1 Made-up Loom". "nothing" for none.
    #[must_use]
    pub fn cards(mut self, cards: &CardIndex, ids: &[CardId]) -> Self {
        let mut counts: Vec<(CardId, usize)> = Vec::new();
        for id in ids {
            match counts.iter_mut().find(|(had, _)| had == id) {
                Some((_, n)) => *n += 1,
                None => counts.push((*id, 1)),
            }
        }
        let one = |(id, n): &(CardId, usize)| match cards.by_id(*id) {
            Some(card) => format!("{n} {}", one_line::flat(&card.name, usize::MAX)),
            None => format!("{n} of a card the app does not know ({})", id.0),
        };
        let all = counts.iter().map(one).collect::<Vec<_>>().join(", ");
        self.0.push_str(if all.is_empty() { "nothing" } else { &all });
        self
    }

    /// `next` on a line of its own after it.
    #[must_use]
    pub fn line(mut self, next: &Self) -> Self {
        self.0.push('\n');
        self.0.push_str(&next.0);
        self
    }

    /// `next` straight after it.
    #[must_use]
    pub fn with(mut self, next: &Self) -> Self {
        self.0.push_str(&next.0);
        self
    }

    /// All of it, to be shown.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}
