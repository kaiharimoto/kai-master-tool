//! `core/present/edit/RichText.kt`: styled words edited as plain text. Paragraphs are lines; a styled stretch keeps its
//! style through the edits round it, and typed words take the style of what they follow.
//!
//! Places are Kotlin's, in UTF-16 units. An edit that swaps one half of an emoji cuts it between two runs in Kotlin,
//! whose text can hold half of one; here each half is the `?` the JVM writes for it to a file.
//!
//! Parity lane: `present-text`.

use crate::ai::{text_of, units};
use crate::present::present_model::{Para, Run, RunStyle};

/// `Span`: one stretch of styled units across the whole text.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    /// Its first unit.
    pub start: i32,
    /// The unit after its last.
    pub end: i32,
    /// Its style.
    pub style: RunStyle,
}

impl Span {
    fn new(start: i32, end: i32, style: &RunStyle) -> Self {
        Self { start, end, style: style.clone() }
    }
}

fn length(units: &[u16]) -> i32 {
    crate::present::size(units.len())
}

fn flat(paras: &[Para]) -> (Vec<u16>, Vec<Span>) {
    let mut text: Vec<u16> = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut put = |spans: &mut Vec<Span>, more: &[u16], style: RunStyle| {
        let start = length(&text);
        text.extend(more);
        spans.push(Span { start, end: length(&text), style });
    };
    for (i, p) in paras.iter().enumerate() {
        if i > 0 {
            // The line end takes the style before it.
            let style = spans.last().map_or_else(RunStyle::new, |s| s.style.clone());
            put(&mut spans, &[0x0a], style);
        }
        for r in p.runs.iter().filter(|r| !r.text.is_empty()) {
            put(&mut spans, &units(&r.text), r.style.clone());
        }
    }
    (text, merge(spans))
}

/// `flatten(paras)`: the words as one text, and their spans.
#[must_use]
pub fn flatten(paras: &[Para]) -> (String, Vec<Span>) {
    let (text, spans) = flat(paras);
    (text_of(&text), spans)
}

/// `edit(old, new)`: the paragraphs after their text became `new`. What is unchanged at either end keeps its style; what
/// is new takes the style of the unit before it, or after it at the start.
#[must_use]
pub fn edit(old: &[Para], new: &str) -> Vec<Para> {
    let (text, spans) = flat(old);
    let new = units(new);
    if text == new {
        return old.to_vec();
    }
    let same = text.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = text[same..].iter().rev().zip(new[same..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (pre, suf) = (crate::present::size(same), crate::present::size(tail));
    let removed_end = length(&text) - suf;
    let inserted = length(&new) - pre - suf;
    let typed = style_at(&spans, if pre > 0 { pre - 1 } else { pre });
    let shift = inserted - (removed_end - pre);
    let mut out = Vec::new();
    for s in &spans {
        // Before the change kept, after it shifted, across it cut.
        let left = Span::new(s.start, s.end.min(pre), &s.style);
        let right = Span::new(s.start.max(removed_end) + shift, s.end + shift, &s.style);
        if s.start < pre && left.end > left.start {
            out.push(left);
        }
        if s.end > removed_end && right.end > right.start {
            out.push(right);
        }
    }
    if inserted > 0 {
        out.push(Span { start: pre, end: pre + inserted, style: typed });
    }
    build(&new, &merge(out), old)
}

/// `restyle(paras, start, end, change)`: a style laid over the units from `start` until `end`.
#[must_use]
pub fn restyle(paras: &[Para], start: i32, end: i32, change: impl Fn(RunStyle) -> RunStyle) -> Vec<Para> {
    let (text, spans) = flat(paras);
    if start >= end {
        return paras.to_vec();
    }
    let mut out = Vec::new();
    for s in spans {
        if s.end <= start || s.start >= end {
            out.push(s);
            continue;
        }
        if s.start < start {
            out.push(Span::new(s.start, start, &s.style));
        }
        out.push(Span { start: s.start.max(start), end: s.end.min(end), style: change(s.style.clone()) });
        if s.end > end {
            out.push(Span::new(end, s.end, &s.style));
        }
    }
    build(&text, &merge(out), paras)
}

/// `styleOf(paras, start, end)`: the style of the first unit from `start` to `end`.
#[must_use]
pub fn style_of(paras: &[Para], start: i32, end: i32) -> RunStyle {
    let (_, spans) = flat(paras);
    let upto = end.max(start.wrapping_add(1));
    let inside = spans.iter().find(|s| s.end > start && s.start < upto);
    inside.or(spans.last()).map_or_else(RunStyle::new, |s| s.style.clone())
}

fn style_at(spans: &[Span], i: i32) -> RunStyle {
    spans.iter().find(|s| i >= s.start && i < s.end).or(spans.last()).map_or_else(RunStyle::new, |s| s.style.clone())
}

/// Spans in their order, those that touch and share a style made one.
fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|s| s.start);
    let mut out: Vec<Span> = Vec::new();
    for s in spans {
        match out.last_mut() {
            Some(last) if last.end == s.start && last.style == s.style => last.end = s.end,
            _ => out.push(s),
        }
    }
    out
}

/// The spans cut back into paragraphs at each line end, each keeping by its position the alignment and list it had; one
/// past them all takes the last's.
fn build(text: &[u16], spans: &[Span], shape: &[Para]) -> Vec<Para> {
    let mut at = 0;
    text.split(|u| *u == 0x0a)
        .enumerate()
        .map(|(i, line)| {
            let start = at;
            let end = start + length(line);
            at = end + 1;
            let cut = |s: &Span| {
                let (a, b) = (s.start.max(start), s.end.min(end));
                let units = usize::try_from(a).ok()?..usize::try_from(b).ok()?;
                (b > a).then(|| Run { text: text_of(&text[units]), style: s.style.clone() })
            };
            let mut runs: Vec<Run> = spans.iter().filter_map(cut).collect();
            if runs.is_empty() {
                runs.push(Run { text: String::new(), style: style_at(spans, (start - 1).max(0)) });
            }
            let template = shape.get(i).or(shape.last()).cloned().unwrap_or_else(Para::new);
            Para { runs, ..template }
        })
        .collect()
}
