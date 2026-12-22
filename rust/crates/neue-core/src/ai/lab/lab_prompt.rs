//! `core/ai/lab/LabPrompt.kt`: a variant's prompt: the shipped system prompt cut at its `## ` headings and edited. Cutting
//! and joining again with no edits gives the same text, byte for byte.
//!
//! A skill is [`SkillCopy`], the lab's own copy of one: `Skill` itself is the skills slice's (R6.4a).
//!
//! Parity lane: `harness-lab`.

use super::harness_variant::{self, HarnessVariant, PromptEdit};
use super::lab_snapshot::SkillCopy;
use crate::ai::take;
use crate::kotlin;

/// `LabPrompt.Piece`: a piece of the prompt: its heading ("" before the first) and its whole text, the heading's line
/// included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The heading.
    pub heading: String,
    /// The text.
    pub text: String,
}

fn piece(heading: &str, text: impl Into<String>) -> Piece {
    Piece { heading: heading.to_string(), text: text.into() }
}

/// `LabPrompt.pieces(prompt)`: each starting at a line that begins with `## `. Joined, they are `prompt`.
#[must_use]
pub fn pieces(prompt: &str) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut start = 0;
    let mut heading = "";
    for (i, _) in prompt.match_indices("## ") {
        if i != 0 && prompt.as_bytes()[i - 1] != b'\n' {
            continue;
        }
        if i > start || !out.is_empty() || !heading.is_empty() {
            out.push(piece(heading, &prompt[start..i]));
        }
        start = i;
        let line = prompt[i + 3..].split('\n').next().unwrap_or_default();
        heading = kotlin::trim(line);
    }
    out.push(piece(heading, &prompt[start..]));
    out
}

/// `LabPrompt.sections(prompt)`: the headings, in order; "" first when text stands before the first.
#[must_use]
pub fn sections(prompt: &str) -> Vec<String> {
    pieces(prompt).into_iter().map(|p| p.heading).collect()
}

/// `LabPrompt.resolve(edit, headings)`: a saved variant's edit of a section the prompt has since renamed, on its new name.
pub(crate) fn resolve(edit: &PromptEdit, headings: &[String]) -> PromptEdit {
    let old = "This conversation writes the reader's guide: a book about the deck, for people";
    let current = "This conversation writes the player's guide";
    let has = |h: &str| headings.iter().any(|one| one == h);
    let mut edit = edit.clone();
    if edit.section == old && !has(old) && has(current) {
        edit.section = current.to_string();
    }
    edit
}

fn whole(pieces: &[Piece]) -> String {
    pieces.iter().map(|p| p.text.as_str()).collect()
}

/// `LabPrompt.apply(variant, shipped, skills)`: `shipped` with the variant's edits, then the skills it writes in.
///
/// # Errors
///
/// An edit no longer fits the prompt, or a skill is not there; the words Kotlin throws.
pub fn apply(variant: &HarnessVariant, shipped: &str, skills: &[SkillCopy]) -> Result<String, String> {
    let mut now = pieces(shipped);
    for stored in &variant.prompt {
        let headings: Vec<String> = now.iter().map(|p| p.heading.clone()).collect();
        now = edited(now, &resolve(stored, &headings))?;
    }
    let prompt = whole(&now);
    if variant.skills_in_prompt.is_empty() {
        return Ok(prompt);
    }
    let mut written = String::new();
    for name in &variant.skills_in_prompt {
        let s = skills.iter().find(|s| s.name == *name).ok_or_else(|| format!("No skill {name}"))?;
        written.push_str(&format!("## The skill {name}, written in (no need to read it with skill_view)\n"));
        written.push_str(&body(&demoted(&s.body)));
    }
    Ok(format!("{}\n\n{}\n", kotlin::trim_end(&prompt), kotlin::trim_end(&written)))
}

fn edited(mut now: Vec<Piece>, e: &PromptEdit) -> Result<Vec<Piece>, String> {
    match e.op.as_str() {
        harness_variant::REPLACE_SECTION => {
            let at = one(&now, &e.section)?;
            now[at] = piece(&e.section, heading_line(&now[at]) + &body(&e.text));
            Ok(now)
        }
        harness_variant::REMOVE_SECTION => {
            let at = one(&now, &e.section)?;
            now.remove(at);
            Ok(now)
        }
        harness_variant::ADD_SECTION => {
            let heading = kotlin::trim(&e.heading);
            let added = piece(heading, format!("## {heading}\n{}", body(&e.text)));
            let rest = if e.section.is_empty() { Vec::new() } else { now.split_off(one(&now, &e.section)? + 1) };
            ended(&mut now);
            now.push(added);
            now.extend(rest);
            Ok(now)
        }
        harness_variant::REPLACE_TEXT => {
            let text = whole(&now);
            let n = count(&text, &e.old);
            if n != 1 {
                return Err(format!(
                    "replace_text: the words are written {n} times in the prompt, not once: \"{}\"",
                    take(&e.old, 60)
                ));
            }
            Ok(pieces(&text.replace(&e.old, &e.text)))
        }
        harness_variant::APPEND => {
            let last = now.last_mut().ok_or("List is empty.")?;
            last.text = format!("{}\n\n{}\n", kotlin::trim_end(&last.text), kotlin::trim_end(&e.text));
            Ok(now)
        }
        op => Err(format!("No prompt edit {op}")),
    }
}

/// `LabPrompt.skills(variant, skills)`: `skills` with the variant's edits made: what `skill_view` answers in its run.
///
/// # Errors
///
/// Words to replace are not written exactly once; the words Kotlin throws.
pub fn skills(variant: &HarnessVariant, skills: &[SkillCopy]) -> Result<Vec<SkillCopy>, String> {
    let mut out = skills.to_vec();
    for s in &mut out {
        for e in variant.skills.iter().filter(|e| e.name == s.name) {
            if let Some(text) = &e.text {
                s.body.clone_from(text);
                continue;
            }
            let n = count(&s.body, &e.old);
            if n != 1 {
                return Err(format!(
                    "skills: the words are written {n} times in {}, not once: \"{}\"",
                    s.name,
                    take(&e.old, 60)
                ));
            }
            s.body = s.body.replace(&e.old, &e.new);
        }
    }
    Ok(out)
}

/// `LabPrompt.demoted(body)`: a skill's own headings one level under the section it is written into.
#[must_use]
pub fn demoted(body: &str) -> String {
    let line = |l: &str| {
        let marks = l.bytes().take_while(|b| *b == b'#').count();
        let rest = &l[marks..];
        if (1..=5).contains(&marks) && rest.starts_with(' ') {
            "#".repeat((marks + 1).max(3)) + rest
        } else {
            l.to_string()
        }
    };
    kotlin::lines(body).into_iter().map(line).collect::<Vec<_>>().join("\n")
}

fn one(pieces: &[Piece], heading: &str) -> Result<usize, String> {
    let at: Vec<usize> = (0..pieces.len()).filter(|i| pieces[*i].heading == heading).collect();
    match at[..] {
        [only] => Ok(only),
        _ => Err(format!("The section \"{heading}\" is written {} times in the prompt, not once.", at.len())),
    }
}

fn heading_line(p: &Piece) -> String {
    if p.heading.is_empty() { String::new() } else { format!("{}\n", p.text.split('\n').next().unwrap_or_default()) }
}

/// A body ends with a blank line before the next heading, as the prompt's own sections do.
fn body(text: &str) -> String {
    format!("{}\n\n", kotlin::trim_end(text))
}

/// The last piece made to end in a blank line, so an added piece starts its own paragraph.
fn ended(pieces: &mut [Piece]) {
    if let Some(last) = pieces.last_mut()
        && !last.text.ends_with("\n\n")
    {
        last.text = body(&last.text);
    }
}

fn count(text: &str, words: &str) -> usize {
    if words.is_empty() { 0 } else { text.matches(words).count() }
}
