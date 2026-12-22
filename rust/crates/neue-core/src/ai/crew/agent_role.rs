//! `core/ai/crew/AgentRole.kt`, borrowed: what a role is, and what every agent holds to hear its crew. The roles
//! themselves are the crews', a later slice.
//!
//! Parity lane: `ai-code`.

/// `Roles.TALK`.
pub const TALK: &[&str] = &["agent_inbox", "agent_send"];

/// `AgentRole`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRole {
    /// `name`.
    pub name: String,
    /// `summary`: one line for the roles' list.
    pub summary: String,
    /// `instructions`: the role's own words.
    pub instructions: String,
    /// `tools`: every tool it may be offered.
    pub tools: Vec<String>,
    /// `effort`.
    pub effort: String,
    /// `steps`: its default rounds of tools.
    pub steps: i32,
    /// `mostSteps`.
    pub most_steps: i32,
    /// `spawns`: the roles it may start.
    pub spawns: Vec<String>,
    /// `looksOnly`.
    pub looks_only: bool,
    /// `packages`: the packages of the deck's library it runs.
    pub packages: Vec<String>,
}
