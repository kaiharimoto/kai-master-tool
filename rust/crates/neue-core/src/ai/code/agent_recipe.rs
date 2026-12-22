//! `core/ai/code/AgentRecipe.kt`: an `agent` package's answer (W.4f), a recipe: instructions, the tools it may use from
//! an allow-list for agents, the packages it may run and a step limit, pinned by its admitted file.
//!
//! Parity lane: `ai-code`.

use crate::ai::crew::agent_role::{AgentRole, TALK};
use crate::ai::distinct;
use crate::json::{Element, Object};
use crate::kotlin;

use super::code_package;

/// `AgentRecipe.PREFIX`.
pub const PREFIX: &str = "agent:";
/// `AgentRecipe.MOST_STEPS`.
pub const MOST_STEPS: i32 = 30;

/// `AgentRecipe.ALLOW`: what an agent of Ai's may use: nothing outward, nothing that writes.
pub const ALLOW: &[&str] = &[
    "card_info",
    "search_cards",
    "list_decks",
    "get_deck",
    "analyze_deck",
    "playbook_search",
    "playbook_read",
    "brain_search",
    "brain_read",
    "run_instrument",
    "code_run",
    "calculate",
    "hand_odds",
];

/// `AgentRecipe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRecipe {
    /// `instructions`.
    pub instructions: String,
    /// `tools`.
    pub tools: Vec<String>,
    /// `packages`.
    pub packages: Vec<String>,
    /// `steps`.
    pub steps: i32,
}

impl AgentRecipe {
    /// `role(name, summary)`: the role it is, look-only.
    #[must_use]
    pub fn role(&self, name: &str, summary: &str) -> AgentRole {
        let talk = TALK.iter().map(ToString::to_string);
        AgentRole {
            name: format!("{PREFIX}{name}"),
            summary: format!("Ai's own agent: {summary}"),
            instructions: format!(
                "## Your role: {PREFIX}{name}\nYou are an agent Ai wrote for this deck. Your tools only read.\n\n{}\n\n\
                 End with your report as your last message: **Found**, each with the tool it came from; **Open**, what \
                 you could not settle.",
                self.instructions
            ),
            tools: distinct(self.tools.iter().cloned().chain(talk)),
            effort: "medium".to_string(),
            steps: self.steps,
            most_steps: self.steps,
            spawns: Vec::new(),
            looks_only: true,
            packages: self.packages.clone(),
        }
    }
}

fn text(e: Option<&Element>) -> Option<&str> {
    match e {
        Some(Element::Primitive { content, is_string: true }) => Some(kotlin::trim(content)),
        _ => None,
    }
}

fn sorted(of: impl IntoIterator<Item = String>) -> String {
    let mut all: Vec<String> = of.into_iter().collect();
    all.sort_by(|a, b| kotlin::compare(a, b));
    all.join(", ")
}

fn allowed() -> String {
    sorted(ALLOW.iter().map(ToString::to_string))
}

fn names(o: &Object, key: &str) -> Result<Vec<String>, String> {
    let Some(Element::Array(all)) = o.get(key) else { return Ok(Vec::new()) };
    let read = all.iter().map(|e| text(Some(e)).map(str::to_string).ok_or(format!("{key} is a list of names")));
    read.collect::<Result<Vec<_>, _>>().map(distinct)
}

/// `AgentRecipe.read(answer)`.
///
/// # Errors
///
/// Why it is no recipe: an unknown tool, or one off the allow-list, is refused by name, never silently dropped.
pub fn read(answer: Option<&Element>) -> Result<AgentRecipe, String> {
    let o = answer.and_then(Element::as_object).ok_or("an agent answers {instructions, tools, packages, steps}")?;
    let instructions = text(o.get("instructions")).unwrap_or_default().to_string();
    if instructions.is_empty() {
        return Err("an agent's instructions are its job, in words".to_string());
    }
    if kotlin::length(&instructions) > 6_000 {
        return Err("an agent's instructions are at most 6,000 characters".to_string());
    }
    let tools = names(o, "tools")?;
    if tools.is_empty() {
        return Err(format!("an agent names the tools it uses, from: {}", allowed()));
    }
    let not: Vec<String> = tools.iter().filter(|t| !ALLOW.contains(&t.as_str())).cloned().collect();
    if !not.is_empty() {
        return Err(format!("not tools an agent may hold: {} (only {})", sorted(not), allowed()));
    }
    let packages = names(o, "packages")?;
    if let Some(p) = packages.iter().find(|p| !code_package::valid_name(p)) {
        return Err(format!("“{p}” is not a package's name"));
    }
    if !packages.is_empty() && !tools.iter().any(|t| t == "code_run") {
        return Err("an agent that runs packages holds code_run".to_string());
    }
    let steps = o.get("steps").and_then(Element::int_or_null).unwrap_or(12);
    if !(1..=MOST_STEPS).contains(&steps) {
        return Err(format!("an agent's steps are 1 to {MOST_STEPS}"));
    }
    Ok(AgentRecipe { instructions, tools, packages, steps })
}
