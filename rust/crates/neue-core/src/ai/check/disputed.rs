//! What an advisor disputes is settled by a tool and by nobody's word (IMPROVEMENTS 13). The advisor names each claim it holds for wrong on a
//! line of its own ([`ASKS`]). Until something was computed or looked up on that claim, no guide and no playbook takes it from whoever asked,
//! however sure they are that the advisor is mistaken. Which of the two was right is not judged here: the tool's answer stands in the
//! conversation, and what is written is held to it as every number is.

use std::collections::BTreeSet;

use crate::ai::chat::ChatTurn;
use crate::ai::evidence::evidence::{self, CONSULT, PROOFS, Source};
use crate::ai::evidence::numbers;
use crate::ai::web::one_line;
use crate::json::{Element, Object};
use crate::kotlin;

/// What an advisor's line of it begins with.
const MARK: &str = "disputed:";
/// What an advisor is asked for, at the end of its brief.
pub const ASKS: &str = "If you hold anything the question states for wrong, end with a line of its own for each: \u{201c}Disputed: \u{201d} and that claim, word for word as the question states it.";
/// The most taken from one conversation, the newest first.
const MOST: usize = 20;
/// How much of a claim's own words a sentence has to share to be the same claim: three of five.
const SAME: (usize, usize) = (3, 5);

/// The tools beside [`PROOFS`] that settle one: the printed text and the rulings.
const LOOKS: [&str; 2] = ["card_info", "rulings"];

/// What tells one claim from another: its numbers, and its words but for the shortest.
fn marks(text: &str) -> BTreeSet<String> {
    let low = kotlin::lowercase(text);
    let words = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    words.filter(|w| w.chars().count() > 3 || w.starts_with(|c: char| c.is_ascii_digit())).map(str::to_string).collect()
}

fn is_it(claim: &BTreeSet<String>, sentence: &str) -> bool {
    let said = marks(sentence);
    let shared = claim.iter().filter(|w| said.contains(*w)).count();
    !claim.is_empty() && shared * SAME.1 >= claim.len() * SAME.0
}

/// The claims an advisor's `answer` disputes.
fn claims(answer: &str) -> impl Iterator<Item = &str> {
    answer.lines().filter_map(|line| {
        let line = line.trim_matches(|c: char| kotlin::is_whitespace_char(c) || "-*_#>".contains(c));
        let rest = line.get(MARK.len()..).filter(|_| line[..MARK.len()].eq_ignore_ascii_case(MARK))?;
        let claim = rest.trim_matches(|c: char| kotlin::is_whitespace_char(c) || "*_\"\u{201c}\u{201d}".contains(c));
        (!claim.is_empty()).then_some(claim)
    })
}

/// Whether `s` computed or looked up something on the claim.
fn settles(claim: &BTreeSet<String>, s: &Source) -> bool {
    let tool = PROOFS.contains(&s.tool.as_str()) || LOOKS.contains(&s.tool.as_str());
    tool && marks(&format!("{} {}", s.input, s.content)).iter().any(|w| claim.contains(w))
}

/// The claims disputed in `turns` that nothing was run on since, the newest first.
#[must_use]
pub fn open(turns: &[ChatTurn]) -> Vec<String> {
    // The newest first.
    let sources = evidence::sources(turns);
    let mut out: Vec<String> = Vec::new();
    for (at, asked) in sources.iter().enumerate().filter(|(_, s)| s.tool == CONSULT) {
        for claim in claims(&asked.content) {
            let own = marks(claim);
            if !own.is_empty() && !sources[..at].iter().any(|s| settles(&own, s)) && !out.iter().any(|o| o == claim) {
                out.push(claim.to_string());
            }
        }
    }
    out.truncate(MOST);
    out
}

/// [`refused`], by what is disputed in `turns`.
#[must_use]
pub fn refusal(text: &str, turns: &[ChatTurn]) -> Option<String> {
    refused(text, &open(turns))
}

/// Why `text` is not written: it says one of the claims that are disputed (`open`) and that nothing was run on. A sentence that calls itself
/// an estimate says so itself.
#[must_use]
pub fn refused(text: &str, open: &[String]) -> Option<String> {
    let says = |claim: &&String| {
        let own = marks(claim);
        evidence::sentences(text).into_iter().any(|s| is_it(&own, s) && !numbers::is_estimate(s))
    };
    let claim = open.iter().find(says)?;
    Some(format!(
        "Not written: the advisor you asked disputes {}, and nothing was run on it since. Neither your word nor the advisor's \
         settles it: run calculate, hand_odds, card_info or rulings on that very claim, then write what it shows; or leave the \
         claim out; or, if no tool can settle it, say so in that sentence with \u{201c}(estimate)\u{201d}.",
        one_line::quoted(claim, one_line::MAX)
    ))
}

/// Every text in a tool's `input`, a line each: what a write brings, whatever its shape.
#[must_use]
pub fn texts(input: &Object) -> String {
    fn of(e: &Element, out: &mut Vec<String>) {
        match e {
            Element::Primitive { content, is_string: true } => out.push(content.clone()),
            Element::Array(all) => all.iter().for_each(|e| of(e, out)),
            Element::Object(o) => o.entries().for_each(|(_, e)| of(e, out)),
            Element::Primitive { .. } | Element::Null => {}
        }
    }
    let mut out = Vec::new();
    input.entries().for_each(|(_, e)| of(e, &mut out));
    out.join("\n")
}
