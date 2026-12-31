//! A guide read back whole before the swarm that wrote on it is done (`docs/IMPROVEMENTS.md` 8). Its chapters are written one at a time,
//! by several agents at once, and nobody saw them together. **Code reads, and no model is asked whether the guide is good**: what is
//! here can be counted, and what cannot be is not in it. Not Kotlin's.
//!
//! It is a list to answer and never a verdict: nothing is refused or undone for it, and the swarm is told it once.

use super::guide_book::{self, Block, Chapter, GuideBook};
use super::said_again::{self, Again};
use crate::ai::web::untrusted::wrap;
use crate::kotlinx::Typed;

/// The most that is listed.
const MOST: usize = 12;
/// A block shorter than this, as JSON, is no repetition to speak of: a caption, a rule of one line.
const SMALL: usize = 160;

/// Something to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// A chapter of the outline has nothing in it, by its title.
    Empty(String),
    /// A chapter or a sentence says what another chapter had said.
    Again(Again),
    /// The same table, line or chart, word for word, stands in two chapters.
    Same {
        /// What kind of block.
        kind: String,
        /// Where it stood first: its chapter's title and its id.
        first: (String, String),
        /// And where again.
        again: (String, String),
    },
}

/// The block without its id, as it is compared; none for words, which [`said_again`] reads, and for what is small.
fn bare(b: &Block) -> Option<Block> {
    let long = || guide_book::tree(b).is_ok_and(|t| crate::json::to_text(&t).len() >= SMALL);
    (!matches!(b, Block::Text(_)) && long()).then(|| b.with_id(""))
}

/// What of `book` is to be answered by whoever wrote the chapters `wrote` (their ids): each names one of them. The chapters the app writes
/// itself are not read.
#[must_use]
pub fn of(book: &GuideBook, wrote: &[String]) -> Vec<Finding> {
    let chapters: Vec<&Chapter> = book.chapters.iter().filter(|c| guide_book::kept(c)).collect();
    let mine = |c: &Chapter| wrote.contains(&c.id);
    if !chapters.iter().any(|c| mine(c)) {
        return Vec::new();
    }
    let titled = |title: &str| chapters.iter().any(|c| mine(c) && c.title == title);
    let empty = |c: &&Chapter| !c.written() && !guide_book::VIEWS.contains(&c.id.as_str());
    let mut out: Vec<Finding> = book.chapters.iter().filter(empty).map(|c| Finding::Empty(c.title.clone())).collect();
    let said = said_again::of(book).found.into_iter().filter(|again| match again {
        Again::Chapter { chapter, .. } => titled(chapter),
        Again::Sentence { first, again } => titled(&first.chapter) || titled(&again.chapter),
    });
    out.extend(said.map(Finding::Again));
    let mut seen: Vec<(&Chapter, &Block, Block)> = Vec::new();
    for c in &chapters {
        for b in c.blocks() {
            let Some(own) = bare(b) else { continue };
            let before = seen.iter().find(|(was, _, block)| was.id != c.id && block.same(&own));
            if let Some((was, block, _)) = before.filter(|(was, ..)| mine(was) || mine(c)) {
                let place = |c: &Chapter, b: &Block| (c.title.clone(), b.id());
                out.push(Finding::Same { kind: b.kind(), first: place(was, block), again: place(c, b) });
            }
            seen.push((c, b, own));
        }
    }
    out
}

fn words(f: &Finding) -> String {
    match f {
        Finding::Empty(title) => format!("\u{201c}{title}\u{201d} is in the outline and has nothing in it."),
        Finding::Again(again) => said_again::words(again),
        Finding::Same { kind, first, again } => format!(
            "The same {kind} stands in \u{201c}{}\u{201d} ({}) and in \u{201c}{}\u{201d} ({}).",
            first.0, first.1, again.0, again.1
        ),
    }
}

/// What the swarm's orchestrator is told, once, before its run is over; empty where there is nothing to answer. The findings quote the
/// guide, which an agent that read the web may have written: they are material, and no words of the app's.
#[must_use]
pub fn cue(found: &[Finding]) -> String {
    if found.is_empty() {
        return String::new();
    }
    let mut lines: Vec<String> = found.iter().take(MOST).map(|f| format!("- {}", words(f))).collect();
    if found.len() > MOST {
        lines.push(format!("- and {} more: reader_guide outline lists what is said twice.", found.len() - MOST));
    }
    format!(
        "Your plan is marked done, and the app has read the guide back whole, as code reads it: what stands in two chapters, and what is empty. Some of it may be meant, a rule said again where it is needed. Answer each: mend it with replace_block, take it out, write the chapter that is empty or take it from the outline, or say in a line why it stays. This is asked once.\n{}",
        wrap("the deck's guide as it stands", &lines.join("\n"))
    )
}
