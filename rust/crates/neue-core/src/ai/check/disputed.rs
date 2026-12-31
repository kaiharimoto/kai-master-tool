//! What an advisor disputes is settled by a tool and by nobody's word (IMPROVEMENTS 13). The advisor names each claim it holds for wrong on a
//! line of its own ([`ASKS`]). Until something was computed or looked up on that claim, no guide and no playbook takes it from whoever asked,
//! however sure they are that the advisor is mistaken. Which of the two was right is not judged here: the tool's answer stands in the
//! conversation, and what is written is held to it as every number is.

use std::collections::BTreeSet;

use crate::ai::chat::ChatTurn;
use crate::ai::evidence::evidence::{self, CONSULT, PROOFS, Source};
use crate::ai::evidence::numbers;
use crate::ai::web::one_line;
use crate::json::{self, Element, Object};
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

/// Words that many claims and many names have, which tell none from another.
const COMMON: &[&str] = &[
    "back",
    "banished",
    "been",
    "battle",
    "card",
    "cards",
    "cannot",
    "comes",
    "count",
    "deck",
    "draw",
    "draws",
    "each",
    "effect",
    "every",
    "extra",
    "field",
    "first",
    "from",
    "game",
    "graveyard",
    "hand",
    "hands",
    "have",
    "into",
    "level",
    "link",
    "made",
    "main",
    "monster",
    "monsters",
    "more",
    "most",
    "once",
    "only",
    "opens",
    "play",
    "plays",
    "rank",
    "second",
    "side",
    "special",
    "spell",
    "summon",
    "summoned",
    "than",
    "that",
    "their",
    "them",
    "then",
    "there",
    "this",
    "time",
    "times",
    "trap",
    "turn",
    "turns",
    "when",
    "wins",
    "with",
    "your",
];

/// What tells `text` from another of its kind: its marks without the [`COMMON`] ones.
fn own_marks(text: &str) -> BTreeSet<String> {
    marks(text).into_iter().filter(|w| !COMMON.contains(&w.as_str())).collect()
}

/// The keys under which a tool is told which cards it is asked of.
const CARDS: [&str; 7] = ["card", "cards", "with", "without", "and_cards", "name", "names"];

/// Whether a card that `input` asks of is one the claim names.
fn asks_of(claim: &BTreeSet<String>, input: &Object) -> bool {
    let asked = |(key, e): (&str, &Element)| {
        let names = match e {
            Element::Array(all) => all.iter().filter_map(Element::content).collect(),
            other => other.content().map(|name| vec![name]).unwrap_or_default(),
        };
        CARDS.contains(&key) && names.into_iter().any(|name| own_marks(name).iter().any(|w| claim.contains(w)))
    };
    input.entries().any(asked)
}

/// The numbers of `text`, as they are written.
fn numerals(text: &str) -> BTreeSet<&str> {
    text.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).collect()
}

/// Whether `s` is about the claim: a card it names looked up or counted, or one of its numbers computed.
fn settles(claim: &str, s: &Source) -> bool {
    let input = json::parse(&s.input).ok().and_then(|i| i.as_object().cloned()).unwrap_or_default();
    let of_card = || asks_of(&own_marks(claim), &input);
    if LOOKS.contains(&s.tool.as_str()) {
        return of_card();
    }
    let shares = || {
        let own = numerals(claim);
        let bare = numbers::BARE_TOOLS.contains(&s.tool.as_str());
        let of = |text: &str| numerals(text).iter().any(|n| own.contains(n));
        // Of any other answer only what it says a chance is: every answer has some number in it.
        let said = || numbers::claimed(claim).iter().any(|c| numbers::found(c, &evidence::values_of(s)));
        of(&s.input) || bare && of(&s.content) || said()
    };
    PROOFS.contains(&s.tool.as_str()) && (of_card() || shares())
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
            if !own.is_empty() && !sources[..at].iter().any(|s| settles(claim, s)) && !out.iter().any(|o| o == claim) {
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
         settles it: run calculate or hand_odds with its numbers, or card_info or rulings on a card it names, then write what it shows; or leave the \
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
