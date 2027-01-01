//! `core/ai/Compaction.kt`: keeping a long conversation inside what a model can read, the way the agent harnesses do
//! it. First the cheap step, old tool results cut to their head and tail; only then the costly one, a summary of the
//! oldest turns written by the model itself.
//!
//! A cut never falls between a tool call and its result, and the kept tail always starts at something the person
//! said. Characters are counted as Kotlin counts them, in UTF-16 units, and a size is an `Int`.
//!
//! Parity lane: `ai-compaction`.

use crate::duel::ai::cue;
use crate::json::{self, Element, Object};
use crate::kotlin;

use super::chat::{ChatTurn, Image, Part, Role};
use super::operator_words;
use super::tool_spec::ToolSpec;
use super::{take, take_last};

/// `CHARS_PER_TOKEN`: characters per token, near enough for a budget.
pub const CHARS_PER_TOKEN: i32 = 4;

/// `SUMMARIZE_AT`: past this share of the window the history is shortened before the next call.
pub const SUMMARIZE_AT: f64 = 0.6;

/// `PRUNED`: old tool results are cut to this many characters, head and tail.
pub const PRUNED: usize = 600;

/// `RESULT_CAP`: any one tool result, before it joins the history.
pub const RESULT_CAP: usize = 16_000;

/// `TRANSCRIPT_MAX`.
pub const TRANSCRIPT_MAX: usize = 60_000;

/// `TRANSCRIPT_RESULT`: a tool's result in a transcript.
pub const TRANSCRIPT_RESULT: usize = 1_200;

/// `SUMMARY_ASK`: what the model is asked when the oldest turns are summarised.
pub const SUMMARY_ASK: &str = "The conversation below is being shortened to fit. Write a summary that lets you carry on as if you remembered it: what the person wants and has decided, the decks, webs and cards involved (with their ids), what you did in the app and what is still open. Plain short lines, no greeting. Under 400 words.";

/// A text's length in UTF-16 units, as Kotlin's `Int`.
fn len(text: &str) -> i32 {
    i32::try_from(kotlin::length(text)).unwrap_or(i32::MAX)
}

fn object_len(object: &Object) -> i32 {
    len(&json::to_text(&Element::Object(object.clone())))
}

/// `estimate(system, turns, tools)`: roughly how many tokens a request is.
#[must_use]
pub fn estimate(system: &str, turns: &[ChatTurn], tools: &[ToolSpec]) -> i32 {
    let mut chars = len(system).wrapping_add(tool_chars(tools));
    for t in turns {
        chars = chars.wrapping_add(turn_size(t));
    }
    chars / CHARS_PER_TOKEN
}

/// `turnSize(t)`: a turn's characters on the wire. Where an Anthropic turn keeps its blocks whole in an opaque part,
/// only that copy counts, with its context, results and pictures; and the provider's own reasoning and fields count
/// only where there is no opaque copy.
#[must_use]
pub fn turn_size(t: &ChatTurn) -> i32 {
    let opaque: Vec<i32> = t
        .parts
        .iter()
        .filter_map(|p| match p {
            Part::Opaque(o) => Some(len(&o.json)),
            _ => None,
        })
        .collect();
    let own = t.reasoning.as_deref().map_or(0, len).wrapping_add(t.extra.as_ref().map_or(0, object_len));
    if opaque.is_empty() {
        return t.parts.iter().fold(0i32, |sum, p| sum.wrapping_add(size_of(p))).wrapping_add(own);
    }
    let kept = t
        .parts
        .iter()
        .filter(|p| matches!(p, Part::Context(_) | Part::ToolResult(_) | Part::Image(_)))
        .fold(0i32, |sum, p| sum.wrapping_add(size_of(p)));
    opaque.iter().fold(0i32, |sum, n| sum.wrapping_add(*n)).wrapping_add(kept)
}

/// `toolChars(tools)`: the characters tool specs take on the wire.
#[must_use]
pub fn tool_chars(tools: &[ToolSpec]) -> i32 {
    tools.iter().fold(0i32, |sum, t| {
        sum.wrapping_add(len(&t.name))
            .wrapping_add(len(&t.description))
            .wrapping_add(object_len(&t.schema))
            .wrapping_add(24)
    })
}

/// `sizeOf(p)`: a part's characters on the wire.
#[must_use]
pub fn size_of(p: &Part) -> i32 {
    match p {
        Part::Text(t) => len(&t.text),
        Part::Context(c) => len(&c.text),
        Part::ToolUse(u) => {
            len(&u.name).wrapping_add(object_len(&u.input)).wrapping_add(u.extra.as_ref().map_or(0, object_len))
        }
        Part::ToolResult(r) => len(&r.sent()),
        Part::Opaque(o) => len(&o.json),
        Part::Image(_) => i32::try_from(Image::WEIGHT).unwrap_or(i32::MAX),
        Part::Activity(_) | Part::Reasoning(_) => 0,
    }
}

/// `cut(text, max)`: a long text as its head and tail, with how much went between.
#[must_use]
pub fn cut(text: &str, max: usize) -> String {
    let length = kotlin::length(text);
    if length <= max {
        return text.to_string();
    }
    let tail = max / 4;
    let head = max - tail;
    format!(
        "{}\n[\u{2026} {} characters cut to fit \u{2026}]\n{}",
        take(text, head),
        length - head - tail,
        take_last(text, tail)
    )
}

/// `prune(turns, keep, max)`: tool results older than the last `keep` turns cut short; everything else as it was.
/// Only user turns change, so an assistant's own blocks are never touched.
#[must_use]
pub fn prune(turns: &[ChatTurn], keep: usize, max: usize) -> Vec<ChatTurn> {
    let from = turns.len().saturating_sub(keep);
    turns
        .iter()
        .enumerate()
        .map(|(i, t)| {
            if i >= from || t.role != Role::User || !t.tool_results().iter().any(|r| kotlin::length(&r.content) > max) {
                t.clone()
            } else {
                let parts = t
                    .parts
                    .iter()
                    .map(|p| match p {
                        Part::ToolResult(r) if kotlin::length(&r.content) > max => {
                            let mut shorter = r.clone();
                            shorter.content = cut(&r.content, max);
                            Part::ToolResult(shorter)
                        }
                        other => other.clone(),
                    })
                    .collect();
                ChatTurn { parts, ..t.clone() }
            }
        })
        .collect()
}

/// `cutAt(turns, keepTokens, from)`: where to cut for a summary so what is kept fits, always at something the person
/// said; none when there is nothing worth summarising.
#[must_use]
pub fn cut_at(turns: &[ChatTurn], keep_tokens: i32, from: usize) -> Option<usize> {
    let starts: Vec<usize> =
        (0..turns.len()).filter(|&i| i > from && turns[i].role == Role::User && !turns[i].is_tool_results()).collect();
    let last = *starts.last()?;
    Some(starts.into_iter().find(|&i| estimate("", &turns[i..], &[]) <= keep_tokens).unwrap_or(last))
}

/// `transcript(turns, maxChars)`: the turns a summary is written from, as plain lines.
#[must_use]
pub fn transcript(turns: &[ChatTurn], max_chars: usize) -> String {
    let all = lines(turns).join("\n");
    let length = kotlin::length(&all);
    if length <= max_chars {
        return all;
    }
    // As [`cut`], but that what is left of a line cut in two is marked as the rest of one.
    let tail = max_chars / 4;
    let (start, end) = (take(&all, max_chars - tail), take_last(&all, tail));
    let mark = if all.ends_with(&format!("\n{end}")) { "" } else { MARK };
    format!("{start}\n[\u{2026} {} characters cut to fit \u{2026}]\n{mark}{end}", length - max_chars)
}

/// What each line after the first of one thing said begins with in a transcript, so that it reads as a line of that and of nothing else.
const MARK: &str = "  | ";

/// `text`, each line after its first marked, whatever ends them.
fn marked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                out.push('\n');
                out.push_str(MARK);
            }
            c => out.push(c),
        }
    }
    out
}

/// `chunks(turns, maxChars)`: the turns in pieces whose transcripts each fit, a turn longer than a piece a piece of its
/// own.
#[must_use]
pub fn chunks(turns: &[ChatTurn], max_chars: usize) -> Vec<Vec<ChatTurn>> {
    let mut out = Vec::new();
    let mut piece: Vec<ChatTurn> = Vec::new();
    let mut size = 0usize;
    for t in turns {
        let n: usize = lines(std::slice::from_ref(t)).iter().map(|l| kotlin::length(l) + 1).sum();
        if !piece.is_empty() && size + n > max_chars {
            out.push(std::mem::take(&mut piece));
            size = 0;
        }
        piece.push(t.clone());
        size += n;
    }
    if !piece.is_empty() {
        out.push(piece);
    }
    out
}

fn lines(turns: &[ChatTurn]) -> Vec<String> {
    turns
        .iter()
        .filter_map(|t| {
            let line = if t.is_tool_results() {
                let results = t
                    .tool_results()
                    .iter()
                    .map(|r| {
                        let said = if kotlin::is_blank(&r.content) { &r.summary } else { &r.content };
                        format!("  ({}: {})", marked(&r.name), marked(&cut(said, TRANSCRIPT_RESULT)))
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let mut person = String::new();
                for w in t.person_words() {
                    person.push_str("\nPerson (while it worked): ");
                    person.push_str(&w);
                }
                results + &person
            } else if t.role == Role::User && !t.by.is_empty() {
                // Claude's or an agent's words to Ai, said as theirs: never "Person".
                let who = match t.by.as_str() {
                    operator_words::BY => "Claude",
                    cue::BY => "The duel table",
                    _ => "Its starter",
                };
                format!("{who}: {}", marked(&t.text()))
            } else if t.role == Role::User {
                format!("Person: {}", t.person_text())
            } else {
                let mut out = format!("Assistant: {}", marked(&t.text()));
                for u in t.tool_uses() {
                    out.push_str("\n  \u{2192} ");
                    out.push_str(&marked(&u.name));
                    out.push(' ');
                    out.push_str(&marked(&cut(&json::to_text(&Element::Object(u.input.clone())), 200)));
                }
                out
            };
            (!kotlin::is_blank(&line)).then_some(line)
        })
        .collect()
}

/// `overflowed(message)`: whether a provider's error says the history was too long, so shortening it is the fix.
#[must_use]
pub fn overflowed(message: &str) -> bool {
    let m = kotlin::lowercase(message);
    let has = |w: &str| m.contains(w);
    (has("context") && (has("length") || has("window") || has("too long") || has("exceed") || has("maximum")))
        || has("prompt is too long")
        || has("too many tokens")
        || has("maximum context")
        || has("input is too long")
}
