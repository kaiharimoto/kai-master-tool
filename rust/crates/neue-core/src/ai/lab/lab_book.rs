//! `core/ai/lab/LabBook.kt`: `reader_guide` in a lab run: the shipped tool ([`reader_guide_tool`]) on the run's own book.
//! Two differences, both a lab's: the words of a run's first message never prove a number, and with `partial_chapters` a
//! chapter keeps the sections that pass.
//!
//! Parity lane: `lab-book`.

use crate::ai::chat::ChatTurn;
use crate::ai::evidence::evidence;
use crate::ai::evidence::numbers::{self, Claimed};
use crate::ai::report::book::book_checks::{self, number_texts};
use crate::ai::report::book::book_writer::{self, Context, Written};
use crate::ai::report::book::guide_book::{self, Chapter, GuideBook};
use crate::ai::report::book::reader_guide_tool;
use crate::ai::tool_spec;
use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlinx::Failure;

/// `LabBook.NUMBERS`: refused for a number nothing computed.
pub const NUMBERS: &str = "numbers";
/// `LabBook.CHECK`: refused by the writer's checks.
pub const CHECK: &str = "check";
pub use crate::ai::report::book::reader_guide_tool::{ACTIONS, WRITES};

/// `LabBook.Outcome`: what a call came to.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The tool's own answer.
    pub result: Written,
    /// Why a write was refused: [`NUMBERS`] or [`CHECK`].
    pub refused: Option<&'static str>,
    /// Sections of a chapter kept.
    pub kept_sections: usize,
    /// And sent.
    pub sent_sections: usize,
}

/// `LabBook.Proofs`: what a number in the book may be proven by in this run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Proofs {
    /// Tools' answers, the deck's facts and the notes.
    pub sources: Vec<String>,
    /// The answers of tools whose whole answer is a number.
    pub calculated: Vec<String>,
}

/// What a run has beside its book: its own turns, its copy of the guide's entries, and the numbers the app itself put in
/// its first message.
#[derive(Debug, Clone, Copy, Default)]
pub struct Beside<'a> {
    /// The run's turns.
    pub transcript: &'a [ChatTurn],
    /// The guide's entries.
    pub notes: &'a [String],
    /// The app's own facts.
    pub app_facts: &'a [String],
}

/// `LabBook.run(input, book, ctx, transcript, notes, partial, appFacts)`.
///
/// # Errors
///
/// Where the shipped tool throws.
pub fn run(
    input: &Object,
    book: &GuideBook,
    ctx: &Context<'_>,
    beside: Beside<'_>,
    partial: bool,
) -> Result<Outcome, Failure> {
    let writes = tool_spec::string(input, "action") == Some("write_chapter");
    let proven = proofs(book, ctx, beside);
    let handed = reader_guide_tool::Proofs {
        sources: &proven.sources,
        calculated: &proven.calculated,
        ..reader_guide_tool::Proofs::default()
    };
    let result = reader_guide_tool::run(book, input, ctx, &handed)?;
    let numbers = !result.ok && result.message.starts_with(reader_guide_tool::NUMBERS_REFUSAL);
    let chapter = tool_spec::element(input, "chapter");
    // A chapter refused for its numbers keeps the sections that pass.
    if writes && partial && numbers {
        return partially(book, chapter, ctx, &proven);
    }
    let sent = if writes { sections(chapter).len() } else { 0 };
    let changes = tool_spec::string(input, "action").is_some_and(|a| WRITES.contains(&a));
    let refused = (!result.ok && changes).then_some(if numbers { NUMBERS } else { CHECK });
    Ok(Outcome { refused, kept_sections: if result.ok { sent } else { 0 }, sent_sections: sent, result })
}

/// `LabBook.proofs(book, ctx, transcript, notes, appFacts)`: never the lab's own first message.
#[must_use]
pub fn proofs(book: &GuideBook, ctx: &Context<'_>, beside: Beside<'_>) -> Proofs {
    let (bare, said): (Vec<_>, Vec<_>) = evidence::sources(beside.transcript)
        .into_iter()
        .filter(|s| s.tool != evidence::PERSON)
        .partition(|s| numbers::BARE_TOOLS.contains(&s.tool.as_str()));
    let mut sources: Vec<String> = said.into_iter().map(|s| s.content).collect();
    sources.push(book_writer::facts(book, ctx));
    sources.extend(beside.notes.iter().chain(beside.app_facts).cloned());
    Proofs { sources, calculated: bare.into_iter().map(|s| s.content).collect() }
}

/// `LabBook.unsourced(chapter, p)`: the numbers nothing computed, estimates left alone.
#[must_use]
pub fn unsourced(chapter: Option<&Element>, p: &Proofs) -> Vec<Claimed> {
    number_texts(chapter)
        .iter()
        .filter(|t| !numbers::is_estimate(t))
        .flat_map(|t| numbers::unsourced(t, &p.sources, &p.calculated))
        .collect()
}

/// The sections that pass kept, the rest named with what to fix; none passing is the whole refusal, as shipped.
fn partially(book: &GuideBook, chapter: Option<&Element>, ctx: &Context<'_>, p: &Proofs) -> Result<Outcome, Failure> {
    let all = sections(chapter);
    let Some(whole) = chapter.and_then(Element::as_object).filter(|_| !all.is_empty()) else {
        let result = book_writer::write_chapter(book, chapter.filter(|c| c.as_object().is_some()), ctx)?;
        let refused = (!result.ok).then_some(CHECK);
        return Ok(Outcome { result, refused, kept_sections: 0, sent_sections: 0 });
    };
    let holding = |sections: Vec<Element>| {
        let mut one = whole.clone();
        one.put("sections", Element::Array(sections));
        Element::Object(one)
    };
    let found: Vec<Vec<String>> = all
        .iter()
        .map(|s| {
            let numbers: Vec<String> = unsourced(Some(s), p).into_iter().map(|c| c.written).collect();
            let mut found = Vec::new();
            if !numbers.is_empty() {
                found.push(reader_guide_tool::numbers_refusal(&numbers));
            }
            match guide_book::from_tree::<Chapter>(&holding(vec![(*s).clone()])) {
                Ok(read) => found.extend(book_checks::check(&read, ctx)),
                Err(_) => found.push("this section did not read as a section of blocks".to_string()),
            }
            found
        })
        .collect();
    let problems: Vec<(usize, &Vec<String>)> = found.iter().enumerate().filter(|(_, f)| !f.is_empty()).collect();
    let numbers_only =
        problems.iter().all(|(_, f)| f.iter().all(|w| w.starts_with(reader_guide_tool::NUMBERS_REFUSAL)));
    let kind = if numbers_only { NUMBERS } else { CHECK };
    let sent_sections = all.len();
    let kept: Vec<Element> = all.iter().zip(&found).filter(|(_, f)| f.is_empty()).map(|(s, _)| (*s).clone()).collect();
    if kept.is_empty() {
        let list: Vec<String> = found.iter().flatten().map(|w| format!("- {w}")).collect();
        let message = format!("Not kept \u{2014} fix these and write it again:\n{}", list.join("\n"));
        let result = book_writer::refused(book, message);
        return Ok(Outcome { result, refused: Some(kind), kept_sections: 0, sent_sections });
    }
    let kept_sections = kept.len();
    let mut result = book_writer::write_chapter(book, Some(&holding(kept)), ctx)?;
    if !result.ok {
        return Ok(Outcome { result, refused: Some(CHECK), kept_sections: 0, sent_sections });
    }
    if !problems.is_empty() {
        let title = whole.get("title").and_then(Element::content).unwrap_or_default();
        let list: Vec<String> = problems
            .iter()
            .map(|(i, f)| format!("- Section {} ({}): {}", i + 1, title_of(all[*i]), f.join(" ")))
            .collect();
        result.message.push_str(&format!(
            "\n\nKept {kept_sections} of {sent_sections} sections. Not kept \u{2014} fix these and write \"{title}\" again with every section:\n{}",
            list.join("\n")
        ));
    }
    Ok(Outcome { result, refused: (!problems.is_empty()).then_some(kind), kept_sections, sent_sections })
}

fn sections(chapter: Option<&Element>) -> Vec<&Element> {
    match chapter.and_then(Element::as_object).and_then(|o| o.get("sections")) {
        Some(Element::Array(all)) => all.iter().collect(),
        _ => Vec::new(),
    }
}

fn title_of(section: &Element) -> &str {
    let title = section.as_object().and_then(|o| o.get("title")).and_then(Element::content).unwrap_or_default();
    if kotlin::is_blank(title) { "untitled" } else { title }
}

/// `LabBook.textsOf(e)`: every string in it.
#[must_use]
pub fn texts_of(e: Option<&Element>) -> Vec<String> {
    match e {
        Some(Element::Object(o)) => o.entries().flat_map(|(_, v)| texts_of(Some(v))).collect(),
        Some(Element::Array(all)) => all.iter().flat_map(|v| texts_of(Some(v))).collect(),
        Some(Element::Primitive { content, is_string: true }) => vec![content.clone()],
        _ => Vec::new(),
    }
}
