//! `core/ai/crew/CrewRules.kt`: the limits on a crew, enforced by code and never by a prompt.
//!
//! Parity lanes: `crew-words`, `crew-engine`.

use super::agent_role::AgentRole;
use super::crew_fold::CrewSnapshot;
use super::crew_log;
use crate::kotlin;
use crate::stored::generated::AiConnection;

/// `CrewBounds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrewBounds {
    /// How deep: the root is 0, a task it starts 1.
    pub depth: i32,
    /// Tasks of one crew not yet ended.
    pub tasks: usize,
    /// Tasks in one crew in all, ended ones included.
    pub lifetime: usize,
    /// At once on an API connection.
    pub at_once_api: i32,
    /// At once on a plan's command-line app.
    pub at_once_cli: i32,
    /// No log entry from a running task for this long and it is failed as stalled.
    pub stall_ms: i64,
    /// At most one progress line a task this often.
    pub progress_ms: i64,
}

impl Default for CrewBounds {
    fn default() -> Self {
        Self {
            depth: 3,
            tasks: 24,
            lifetime: 400,
            at_once_api: 4,
            at_once_cli: 1,
            stall_ms: 10 * 60_000,
            progress_ms: 20_000,
        }
    }
}

/// `CrewRules.refusal(crew, parent, parentRole, role, bounds)`: why a role may not be started now. The root, with no role,
/// may start any.
#[must_use]
pub fn refusal(
    crew: &CrewSnapshot,
    parent: &str,
    parent_role: Option<&AgentRole>,
    role: Option<&AgentRole>,
    bounds: &CrewBounds,
) -> Option<String> {
    let Some(role) = role else { return Some("There is no such role. agent_roles lists them.".to_string()) };
    if parent != crew_log::ROOT && crew.task(parent).is_none() {
        return Some(format!("There is no task {parent} in this swarm."));
    }
    if let Some(by) = parent_role.filter(|p| !p.spawns.contains(&role.name)) {
        let other = if by.spawns.is_empty() { String::new() } else { format!(" other than {}", by.spawns.join(", ")) };
        return Some(format!("A {} may not start agents of its own{other}.", by.name));
    }
    let deep = crew.depth(parent) + 1;
    if deep > bounds.depth {
        return Some(format!("That would be {deep} agents deep; a swarm goes at most {}.", bounds.depth));
    }
    let active = crew.active().count();
    if active >= bounds.tasks {
        return Some(format!(
            "{active} agents are working, the most at once. Wait for their reports (agent_wait) and work with them."
        ));
    }
    if crew.tasks.len() >= bounds.lifetime {
        return Some(format!(
            "This conversation has started {} agents, its most. Start a new conversation for more.",
            crew.tasks.len()
        ));
    }
    None
}

/// `CrewRules.steps(role, asked)`: the rounds a spawn gets, within the role's own limit.
#[must_use]
pub fn steps(role: &AgentRole, asked: Option<i32>) -> i32 {
    asked.unwrap_or(role.steps).clamp(1, role.most_steps.max(1))
}

/// `CrewRules.circling(lastCalls)`: the same call three times running.
#[must_use]
pub fn circling<S: AsRef<str>>(last_calls: &[S]) -> bool {
    last_calls.last_chunk::<3>().is_some_and(|[a, b, c]| a.as_ref() == b.as_ref() && b.as_ref() == c.as_ref())
}

/// `Crews.leftBehind(held)`: why no agent of a swarm may be taken up again, for its row: the connection its conversation is `held`
/// on is none of `connections` any more, so nobody can tell what limit it began under. None where it may be.
#[must_use]
pub fn left_behind(held: Option<&str>, connections: &[AiConnection]) -> Option<&'static str> {
    let held = held.filter(|id| !kotlin::is_blank(id))?;
    (!connections.iter().any(|c| c.id == held)).then_some(
        "it cannot go on, because the connection this conversation was on has been removed. Start a new swarm to do the work again.",
    )
}
