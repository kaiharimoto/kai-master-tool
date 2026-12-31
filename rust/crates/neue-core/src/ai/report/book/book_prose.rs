//! `core/ai/report/book/BookProse.kt`: the prose pass's law. Once a chapter's facts are settled Ai may rewrite its
//! words for how they read, and code holds everything else as it was: the sections, blocks, kinds, ids and fields, and in
//! each prose field the same numbers, names, references and quotes, each as often as before.
//!
//! Parity lane: `guide-style`.

use std::sync::LazyLock;

use super::guide_book::{self, Block, Chapter, content_or_null};
use crate::ai::take;
use crate::json::{Element, Object};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Failure;

/// `BookProse.PROSE`: a block kind's prose fields, by their JSON names.
pub const PROSE: &[(&str, &[&str])] = &[
    ("text", &["text"]),
    ("callout", &["text"]),
    ("lesson", &["maxim"]),
    ("claim", &["claim", "mechanism", "evidence", "consequence"]),
    ("choice", &["why", "count"]),
    ("abstract", &["text"]),
    ("objectives", &["items"]),
    ("term", &["definition"]),
    ("caption", &["text"]),
    ("note", &["text"]),
    ("formula", &["words"]),
    ("hands", &["verdict", "answer"]),
    ("cards", &["note"]),
    ("ledger", &["plan", "why"]),
    ("line", &["note"]),
    ("checklist", &["items"]),
];

static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:[.,]\d+)*", false));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));
static QUOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new("[\"\u{201c}]([^\"\u{201d}]{4,})[\"\u{201d}]", false));
static ESTIMATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(estimate\)", true));

fn fields_of(kind: &str) -> &'static [&'static str] {
    PROSE.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, fields)| fields)
}

/// A block as the JSON its serializer writes.
fn object(b: &Block) -> Result<Object, Failure> {
    match guide_book::tree(b)? {
        Element::Object(o) => Ok(o),
        _ => Err(Failure::new("a block that is no object")),
    }
}

/// `BookProse.check(before, after)`: what stops `after` replacing `before` as a pass over its prose, a sentence each.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn check(before: &Chapter, after: &Chapter) -> Result<Vec<String>, Failure> {
    let (was, now) = (&before.sections, &after.sections);
    if was.len() != now.len() {
        return Ok(vec![format!(
            "the pass changed the sections: {} before, {} after. Rewrite the words only.",
            was.len(),
            now.len()
        )]);
    }
    let mut out: Vec<String> = Vec::new();
    if !kotlin::is_blank(&after.title) {
        out.extend(prose("the chapter's title", &before.title, &after.title));
    }
    out.extend(prose("the chapter's summary", &before.summary, &after.summary));
    for (si, (a, b)) in was.iter().zip(now).enumerate() {
        let place = format!("section {} (\"{}\")", si + 1, take(&a.title, 50));
        if a.id != b.id && !kotlin::is_blank(&b.id) {
            out.push(format!("{place}: its id changed from {} to {}.", a.id, b.id));
        }
        out.extend(prose(&format!("{place}'s title"), &a.title, &b.title));
        let (x, y) = (&a.blocks.0, &b.blocks.0);
        if x.len() != y.len() {
            out.push(format!(
                "{place}: {} blocks before, {} after. A pass keeps every block, in its place.",
                x.len(),
                y.len()
            ));
            continue;
        }
        for (bi, (x, y)) in x.iter().zip(y).enumerate() {
            out.extend(block(&format!("{place}, block {}", bi + 1), x, y)?);
        }
    }
    Ok(out)
}

/// `BookProse.paragraphs(c)`: a chapter's prose in reading order: its summary, then its blocks' prose fields.
///
/// # Errors
///
/// None a chapter can hold: a block this build cannot read gives none.
pub fn paragraphs(c: &Chapter) -> Result<Vec<String>, Failure> {
    let mut out = vec![c.summary.clone()];
    for b in c.blocks().filter(|b| !matches!(b, Block::Unknown(_))) {
        let j = Element::Object(object(b)?);
        for f in fields_of(&b.kind()) {
            prose_of(&j, f, &mut out);
        }
    }
    out.retain(|p| !kotlin::is_blank(p));
    Ok(out)
}

/// Everything a block says, a table's cells and a line's steps too: each text of it but what the app reads of it. None of one this
/// build cannot read.
pub(super) fn words_of(b: &Block) -> Vec<String> {
    const READ: [&str; 6] = ["type", "id", "kind", "imageAsset", "representativeCard", "tone"];
    fn all(e: &Element, out: &mut Vec<String>) {
        match e {
            Element::Object(o) => o.entries().filter(|(k, _)| !READ.contains(k)).for_each(|(_, v)| all(v, out)),
            Element::Array(items) => items.iter().for_each(|x| all(x, out)),
            Element::Primitive { .. } => out.extend(e.content().map(str::to_string)),
            Element::Null => {}
        }
    }
    let mut out = Vec::new();
    if let (false, Ok(o)) = (matches!(b, Block::Unknown(_)), object(b)) {
        all(&Element::Object(o), &mut out);
    }
    out.retain(|t| !kotlin::is_blank(t));
    out
}


/// A block's prose, and the block without it: what else it holds.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub(crate) fn apart(b: &Block) -> Result<(Vec<String>, Element), Failure> {
    let whole = Element::Object(object(b)?);
    let kind = b.kind();
    let fields = fields_of(&kind);
    let mut prose = Vec::new();
    for f in fields {
        prose_of(&whole, f, &mut prose);
    }
    prose.retain(|p| !kotlin::is_blank(p));
    Ok((prose, strip(&whole, fields)))
}

/// `BookProse.kept(before, after)`: `after` as it is kept: every id and stamp the chapter had, the prose rewritten.
#[must_use]
pub fn kept(before: &Chapter, after: &Chapter) -> Chapter {
    let mut next = before.clone();
    // A title is prose too; one left out is no title taken away.
    if !kotlin::is_blank(&after.title) {
        next.title.clone_from(&after.title);
    }
    next.summary.clone_from(&after.summary);
    next.sections = after
        .sections
        .iter()
        .zip(&before.sections)
        .map(|(s, was)| {
            let mut section = s.clone();
            section.id.clone_from(&was.id);
            section.blocks.0 = s
                .blocks
                .0
                .iter()
                .zip(&was.blocks.0)
                .map(|(b, wb)| match (b, wb) {
                    // The pass owns the words alone: the author's links and pictures stay.
                    (Block::Text(b), Block::Text(wb)) => {
                        let mut text = wb.clone();
                        text.text.clone_from(&b.text);
                        Block::Text(text)
                    }
                    _ => b.with_id(&wb.id()),
                })
                .collect();
            section
        })
        .collect();
    next
}

fn block(place: &str, a: &Block, b: &Block) -> Result<Vec<String>, Failure> {
    let (ja, jb) = (object(a)?, object(b)?);
    if matches!(a, Block::Unknown(_)) || matches!(b, Block::Unknown(_)) {
        return Ok(if ja == jb {
            Vec::new()
        } else {
            vec![format!("{place}: a block this version cannot read is kept as it was.")]
        });
    }
    let kind = content_or_null(ja.get("type")).unwrap_or_default().to_string();
    if kind != b.kind() {
        return Ok(vec![format!("{place}: its kind changed from {kind}. A pass keeps every block's kind.")]);
    }
    let (from, to) = (a.id(), b.id());
    if !kotlin::is_blank(&to) && from != to {
        return Ok(vec![format!("{place}: its id changed from {from} to {to}; the person's notes are kept by it.")]);
    }
    let fields = fields_of(&kind);
    let mut out: Vec<String> = Vec::new();
    let (ja, jb) = (Element::Object(ja), Element::Object(jb));
    let (fixed_a, fixed_b) = (strip(&ja, fields), strip(&jb, fields));
    if fixed_a != fixed_b {
        out.push(format!(
            "{place} ({kind}): only its words may change, never its {}.",
            changed(&fixed_a, &fixed_b).join(", ")
        ));
    }
    let texts = |j: &Element, f: &str| {
        let mut all = Vec::new();
        prose_of(j, f, &mut all);
        all
    };
    for f in fields {
        for (k, (x, y)) in texts(&ja, f).iter().zip(texts(&jb, f)).enumerate() {
            let which = if k > 0 { format!(" {}", k + 1) } else { String::new() };
            out.extend(prose(&format!("{place} ({kind}) {f}{which}"), x, &y));
        }
    }
    for f in fields {
        let (x, y) = (texts(&ja, f).len(), texts(&jb, f).len());
        if x != y {
            out.push(format!("{place} ({kind}): {f} has {x} items before, {y} after."));
        }
    }
    Ok(out)
}

/// `e` with its prose fields and its ids taken out, at any depth.
fn strip(e: &Element, fields: &[&str]) -> Element {
    match e {
        Element::Object(o) => {
            let mut out = Object::default();
            for (k, v) in o.entries().filter(|(k, _)| !fields.contains(k) && *k != "id") {
                out.put(k, strip(v, fields));
            }
            Element::Object(out)
        }
        Element::Array(items) => Element::Array(items.iter().map(|x| strip(x, fields)).collect()),
        other => other.clone(),
    }
}

/// The strings under every `field` of `e`, at any depth, in order.
fn prose_of(e: &Element, field: &str, out: &mut Vec<String>) {
    match e {
        Element::Object(o) => {
            for (k, v) in o.entries() {
                if k != field {
                    prose_of(v, field, out);
                    continue;
                }
                match v {
                    Element::Array(items) => {
                        out.extend(items.iter().filter_map(Element::content).map(ToString::to_string));
                    }
                    other => out.extend(other.content().map(ToString::to_string)),
                }
            }
        }
        Element::Array(items) => items.iter().for_each(|x| prose_of(x, field, out)),
        _ => {}
    }
}

/// The top-level keys whose values differ: what a refusal names.
fn changed(a: &Element, b: &Element) -> Vec<String> {
    let (Some(x), Some(y)) = (a.as_object(), b.as_object()) else { return vec!["content".to_string()] };
    let mut keys: Vec<&str> = x.keys().collect();
    keys.extend(y.keys().filter(|k| x.get(k).is_none()));
    let out: Vec<String> = keys.into_iter().filter(|k| x.get(k) != y.get(k)).map(ToString::to_string).collect();
    if out.is_empty() { vec!["content".to_string()] } else { out }
}

fn counts(items: &[String]) -> Vec<(String, i32)> {
    super::guide_facts::counted(items)
}

/// What `a` holds more often than `b`, each quoted.
fn more(a: &[(String, i32)], b: &[(String, i32)]) -> Option<String> {
    let held = |k: &str| b.iter().find(|(x, _)| x == k).map_or(0, |(_, n)| *n);
    let out: Vec<String> =
        a.iter().filter(|(k, n)| held(k) < *n).map(|(k, _)| format!("\u{201c}{k}\u{201d}")).collect();
    (!out.is_empty()).then(|| out.join(", "))
}

/// `BookProse.prose(where, before, after)`: why `after` may not stand for `before` as the same prose.
#[must_use]
pub fn prose(place: &str, before: &str, after: &str) -> Option<String> {
    if before == after {
        return None;
    }
    let mut lost: Vec<String> = Vec::new();
    for (what, a, b) in [
        ("the number", numbers(before), numbers(after)),
        ("the name", names(before), names(after)),
        ("the quote", quotes(before), quotes(after)),
    ] {
        let (ca, cb) = (counts(&a), counts(&b));
        lost.extend(more(&ca, &cb).map(|gone| format!("{what} {gone} gone")));
        lost.extend(more(&cb, &ca).map(|new| format!("{what} {new} added")));
    }
    if !kotlin::is_blank(before) && kotlin::is_blank(after) {
        lost.push("its words removed".to_string());
    }
    if ESTIMATE.find_all(before).len() != ESTIMATE.find_all(after).len() {
        lost.push("an \"(estimate)\" mark changed".to_string());
    }
    (!lost.is_empty()).then(|| {
        format!("{place}: {}. A pass keeps every number, card, reference and quote as written.", lost.join("; "))
    })
}

/// `BookProse.numbers(t)`: every number as written, those inside a name left out.
#[must_use]
pub fn numbers(t: &str) -> Vec<String> {
    let bare = names(t).iter().fold(t.to_string(), |acc, n| acc.replace(&format!("[[{n}]]"), " "));
    NUMBER.find_all(&bare).iter().map(|m| m.value().trim_end_matches(['.', ',']).to_string()).collect()
}

/// `BookProse.names(t)`: every `[[…]]`, trimmed.
#[must_use]
pub fn names(t: &str) -> Vec<String> {
    NAME.find_all(t).iter().map(|m| kotlin::trim(m.group(1)).to_string()).collect()
}

/// `BookProse.quotes(t)`: every quotation, as written.
#[must_use]
pub fn quotes(t: &str) -> Vec<String> {
    QUOTE.find_all(t).iter().map(|m| m.group(1).to_string()).collect()
}
