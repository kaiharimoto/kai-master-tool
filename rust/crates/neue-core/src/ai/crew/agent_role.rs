//! `core/ai/crew/AgentRole.kt`: what kind of agent a task is, and the roles there are. A role's tools are the most it may
//! be offered; what it is offered is what the person's tiers allow of them.
//!
//! Parity lanes: `crew-claims` (the roles), `ai-code`.

use super::claim_scope;
use crate::ai::{ai_tools, question_tools};
use crate::kotlin;

/// `Roles.TALK`.
pub const TALK: &[&str] = &["agent_inbox", "agent_send"];

/// What every agent asks the person through, whatever else it may do.
const ASKS: &[&str] = &[question_tools::HOLD];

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

/// What a scout may not hold even though it only reads: the panel's own context, which is not its conversation.
const NOT_A_SCOUTS: &[&str] = &["context_status"];

/// `Roles.WRITES`: what a worker may write, each under a claim.
pub const WRITES: &[&str] = &[
    "playbook_write",
    "playbook_check",
    "memory",
    "brain_check",
    "code_propose",
    "code_admit",
    "deck_propose",
    "fx_request",
];

/// `Roles.MATCH_CREW`: the start of a match's crew id.
pub const MATCH_CREW: &str = "match-";

/// A role with no tools and one step, which only the app starts: `AgentRole`'s defaults for the rest.
fn apps_own(name: &str, summary: &str) -> AgentRole {
    AgentRole {
        name: name.to_string(),
        summary: summary.to_string(),
        instructions: String::new(),
        tools: Vec::new(),
        effort: "medium".to_string(),
        steps: 1,
        most_steps: 1,
        spawns: Vec::new(),
        looks_only: true,
        packages: Vec::new(),
    }
}

/// `AiTools.readOnly` less what no agent holds.
fn reading() -> Vec<String> {
    ai_tools::read_only().iter().filter(|t| !NOT_A_SCOUTS.contains(&t.as_str())).cloned().collect()
}

fn with(mut tools: Vec<String>, more: &[&str]) -> Vec<String> {
    for tool in more {
        if !tools.iter().any(|t| t == tool) {
            tools.push((*tool).to_string());
        }
    }
    tools
}

/// The name of [`scout`].
pub const SCOUT: &str = "scout";

/// `Roles.SCOUT`: reads and reports, changing nothing.
#[must_use]
pub fn scout() -> AgentRole {
    AgentRole {
        instructions: "## Your role: scout\n\
You are one of several agents working at once on a larger job; the one who sent you joins your report with the\n\
others'. Do exactly the job in your brief, no more. Your tools only read.\n\
- Look things up with tools; never answer from memory what a tool can tell you.\n\
- End with your report as your last message, nothing after it:\n\
\x20 **Found** — each finding on its own line, with where it came from (the tool and what you asked it).\n\
\x20 **Open** — what you could not settle, and why. What only the person can settle goes in hold_question first.\n\
- Messages from the agent who sent you may arrive with a tool's answer (\"new messages: agent_inbox\"): read them,\n\
\x20 they may change your job."
            .to_string(),
        steps: 12,
        most_steps: 30,
        tools: with(with(reading(), TALK), ASKS),
        ..apps_own(SCOUT, "Reads and reports; changes nothing.")
    }
}

/// The name of [`checker`].
pub const CHECKER: &str = "checker";

/// `Roles.CHECKER`: the app's own checks: code, never a model.
#[must_use]
pub fn checker() -> AgentRole {
    apps_own(CHECKER, "The app checking the brain by running it; no model.")
}

/// The name of [`advisor`].
pub const ADVISOR: &str = "advisor";

/// `Roles.ADVISOR`: asked one question by `consult`; look-only, and never asks another.
#[must_use]
pub fn advisor() -> AgentRole {
    AgentRole {
        instructions: "## Your role: advisor\n\
Another assistant asks you one question; your answer is an opinion they will check before they rely on it. Your\n\
tools only read.\n\
- Read what the brief gives you, and look things up with tools where it matters; never invent a card's text, a\n\
\x20 ruling or a number.\n\
- Say how sure you are and why, and what would change your mind.\n\
- Answer in a few short paragraphs, the recommendation first. End there."
            .to_string(),
        effort: "high".to_string(),
        steps: 8,
        most_steps: 12,
        tools: reading(),
        ..apps_own(ADVISOR, "Gives an opinion on one question; changes nothing.")
    }
}

/// The name of [`worker`].
pub const WORKER: &str = "worker";

/// `Roles.WORKER`: writes only what it claimed at its start.
#[must_use]
pub fn worker() -> AgentRole {
    AgentRole {
        instructions: "## Your role: worker\n\
You are one of several agents working at once on a larger job; the one who sent you joins your report with the\n\
others'. Do exactly the job in your brief. You may write only what you claimed when you were started — anything\n\
else is refused, with why.\n\
- Look things up with tools before you write; a number goes in only as a tool computed it, else \"(estimate)\".\n\
- A change to a deck's cards is never yours to make: deck_propose it; the person applies it.\n\
- Never guess: what only the person can settle goes in hold_question, and you go on without it.\n\
- You work without the screen: read decks with the tools, never by opening them.\n\
- End with your report as your last message, nothing after it:\n\
\x20 **Wrote** — each thing you wrote, where, and why.\n\
\x20 **Proposed** — each deck change you proposed.\n\
\x20 **Open** — what you could not settle, and why."
            .to_string(),
        steps: 16,
        most_steps: 30,
        looks_only: false,
        tools: with(
            with(reading().into_iter().filter(|t| !claim_scope::HEADLESS.contains(&t.as_str())).collect(), TALK),
            &[WRITES, ASKS].concat(),
        ),
        ..apps_own(
            WORKER,
            "Writes what it claimed at its start (a playbook, a guide, a brain); proposes deck changes; never the screen.",
        )
    }
}

/// A worker of Heavy Swarm's that writes a chapter of the guide: it is given the guide's own tool, which no other worker has, in the
/// place of the playbook's. Only the app starts one, and what it writes is a draft.
#[must_use]
pub fn chapter_writer() -> AgentRole {
    let mut role = worker();
    role.tools.retain(|t| !t.starts_with("playbook_") || t == "playbook_read" || t == "playbook_search");
    role.tools.push("reader_guide".to_string());
    role
}

/// The name of [`sleeper`].
pub const SLEEPER: &str = "sleeper";

/// `Roles.SLEEPER`: Sleep with Ai and Deep, the app's own run.
#[must_use]
pub fn sleeper() -> AgentRole {
    apps_own(SLEEPER, "Ai tidying one deck's brain for the person's review.")
}

/// The name of [`student`].
pub const STUDENT: &str = "student";

/// `Roles.STUDENT`: a course study run as a crew's task.
#[must_use]
pub fn student() -> AgentRole {
    AgentRole {
        looks_only: false,
        ..apps_own(STUDENT, "Ai studying one course into one deck's guide, notes and playbook.")
    }
}

/// The name of [`judge`].
pub const JUDGE: &str = "judge";

/// `Roles.JUDGE`: Shootout's requests.
#[must_use]
pub fn judge() -> AgentRole {
    apps_own(JUDGE, "Ai judging one Shootout hand, or reading the deck, for the person's ratings.")
}

/// The name of [`seat`].
pub const SEAT: &str = "match-seat";

/// `Roles.SEAT`: one seat of an Ai vs Ai match.
#[must_use]
pub fn seat() -> AgentRole {
    apps_own(SEAT, "One seat of an Ai vs Ai match, playing its own deck through the table alone.")
}

/// The name of [`critic`].
pub const CRITIC: &str = "critic";

/// `Roles.CRITIC`: the critic of Ai's code, which may only veto.
#[must_use]
pub fn critic() -> AgentRole {
    AgentRole {
        effort: "high".to_string(),
        steps: 3,
        most_steps: 3,
        ..apps_own(CRITIC, "Reads a package of Ai's code that passed the tests, and may only veto it.")
    }
}

/// The name of [`keeper`].
pub const KEEPER: &str = "keeper";

/// `Roles.KEEPER`: the advisor's Keep in a Heavy Swarm campaign.
#[must_use]
pub fn keeper() -> AgentRole {
    AgentRole {
        effort: "high".to_string(),
        steps: 3,
        most_steps: 3,
        ..apps_own(
            KEEPER,
            "The advisor: keeps, undoes or holds what a Heavy Swarm campaign drafted, after the app's gates.",
        )
    }
}

/// The name of [`planner`].
pub const PLANNER: &str = "planner";

/// `Roles.PLANNER`: Heavy Swarm's planner.
#[must_use]
pub fn planner() -> AgentRole {
    AgentRole {
        effort: "high".to_string(),
        steps: 3,
        most_steps: 3,
        ..apps_own(
            PLANNER,
            "Proposes a Heavy Swarm cycle's work from the app's board; the app admits or refuses each item.",
        )
    }
}

/// `Roles.ALL`: the roles an agent may ask for by name.
#[must_use]
pub fn all() -> Vec<AgentRole> {
    vec![scout(), worker()]
}

/// `Roles.named(name)`.
#[must_use]
pub fn named(name: Option<&str>) -> Option<AgentRole> {
    let name = kotlin::trim(name?);
    all().into_iter().find(|r| kotlin::equals_ignore_case(&r.name, name))
}
