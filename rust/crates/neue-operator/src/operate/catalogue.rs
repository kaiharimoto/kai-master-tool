//! Ai's tools as `desk_ai_tool` tells of them: which there are, and what one of them takes. Claude at the desk has no other way to
//! know them: a name it guessed was answered with "no such tool" five times of six (B1767).

use neue_core::ai::tool_spec::{self, ToolGroup, ToolSpec};
use neue_core::ai::vision::name_match;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::operator::operator_reach;
use neue_host::Host;
use neue_pages::tools;

use crate::words::take;

/// What `about` is given for the list of them all.
const ALL: &str = "all";
pub(super) const WHICH: &str =
    "Which tool? about: \"all\" lists Ai's tools, and about: \"<a tool's name>\" says what one takes.";
/// How much of a tool's words stands in the list.
const LINE: usize = 90;
const GROUPS: [(ToolGroup, &str); 8] = [
    (ToolGroup::Look, "Looking"),
    (ToolGroup::Cards, "Cards"),
    (ToolGroup::Build, "Decks, siding, the duel and the guide"),
    (ToolGroup::Format, "The format, Prep and games"),
    (ToolGroup::App, "The app"),
    (ToolGroup::Memory, "What Ai knows"),
    (ToolGroup::Ask, "Asking"),
    (ToolGroup::Meta, "Others"),
];

/// Ai's tools that are here and that Claude may run.
pub(super) fn offered(host: &mut Host) -> Vec<&'static ToolSpec> {
    let mut all = host.app.with(|tools: &mut tools::Host, app| tools.tools(app));
    all.retain(|spec| operator_reach::tool_refusal(&spec.name, &Object::default()).is_none());
    all
}

/// The tools by their group, or what one of them is and takes.
///
/// # Errors
///
/// There is none of that name.
pub(super) fn about(all: &[&ToolSpec], name: &str) -> Result<String, String> {
    if name.is_empty() || name == ALL {
        let group = |(group, words): &(ToolGroup, &str)| {
            let of = all.iter().filter(|spec| spec.group == *group);
            let lines: Vec<String> =
                of.map(|spec| format!("- {}: {}\n", spec.name, first(&spec.description))).collect();
            if lines.is_empty() { String::new() } else { format!("\n{words}:\n{}", lines.concat()) }
        };
        let groups: String = GROUPS.iter().map(group).collect();
        return Ok(format!("Ai's tools. about: \"<name>\" says all of one and what it takes.\n{groups}"));
    }
    let spec = all.iter().find(|spec| spec.name == name).ok_or_else(|| none(all, name))?;
    Ok(format!("{}: {}\n{}", spec.name, spec.description, takes(spec)))
}

/// Whether a call names a tool that is here and gives it what it needs.
///
/// # Errors
///
/// The nearest names, or what the tool takes.
pub(super) fn will_do(all: &[&ToolSpec], name: &str, input: &Object) -> Result<(), String> {
    let spec = all.iter().find(|spec| spec.name == name).ok_or_else(|| none(all, name))?;
    tool_spec::problem(spec, input).map_or(Ok(()), |why| Err(format!("{why} {}", takes(spec))))
}

fn takes(spec: &ToolSpec) -> String {
    format!("Its input, as a JSON schema: {}", json::to_text(&Element::Object(spec.schema.clone())))
}

/// A tool's first sentence, short.
fn first(words: &str) -> String {
    let end = words.find(['.', ':', ';', '\n']).unwrap_or(words.len());
    let line = &words[..end];
    if kotlin::length(line) > LINE { format!("{}\u{2026}", take(line, LINE)) } else { line.to_string() }
}

fn none(all: &[&ToolSpec], name: &str) -> String {
    let asked = kotlin::lowercase(name);
    let parts: Vec<&str> = asked.split('_').filter(|part| part.len() > 3).collect();
    // The three nearest: first one a letter or two off, then those that share most of its words.
    let mut near: Vec<(usize, usize, &str)> = all
        .iter()
        .map(|spec| {
            let shares = parts.iter().filter(|part| spec.name.contains(**part)).count();
            let far = name_match::distance(&spec.name, &asked);
            // A slip of the hand comes before a word in common.
            (if far <= 2 { 0 } else { 1 + parts.len() - shares }, far, spec.name.as_str())
        })
        .filter(|(lacks, ..)| *lacks <= parts.len())
        .collect();
    near.sort_unstable();
    let near: Vec<&str> = near.into_iter().take(3).map(|(.., name)| name).collect();
    let near = if near.is_empty() { String::new() } else { format!(" Nearest: {}.", near.join(", ")) };
    format!("Ai has no tool {} here: nothing was done.{near} about: \"all\" lists them.", take(name, 60))
}
