//! `core/ai/CrewTools.kt`: Ai's crew, agents started to work at once; none of them only looks.
//!
//! Parity lane: `ai-catalogue`.

use super::ai_tools::names_of;
use super::tool_spec::{ToolGroup, ToolSpec, schema};

fn roles() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "agent_roles",
        &["The kinds of agent you can start with agent_spawn: each role's name, what it does, its tools, and its default and ", "largest number of rounds."].concat(),
        schema(|_| {}),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn spawn() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "agent_spawn",
        &["Starts an agent working beside you on one job, and returns its id at once: it runs while you go on. Use several for ", "reading that splits — one per tournament list, per deck of a web, per archetype, per question — then agent_wait ", "for their reports. A scout reads and reports and changes nothing. Its brief is all it knows: say exactly what to ", "find, where, and how to report it. A worker writes what it claims and nothing else. Refused, with why, past the crew's limits (how deep, how many)."].concat(),
        schema(|b| {
            b.string("role", "The role (agent_roles); 'scout' reads and reports; 'agent:<name>' starts an agent package of the open deck's code library", true);
            b.string("brief", "Its whole job: what to find, where, and how to report it", true);
            b.integer("steps", "Most rounds of tools it may take; the role's default when omitted", false, Some(1), Some(30));
            b.strings("claims", "What a worker may write, claimed now: 'write playbook:<deck>', 'write guide:<deck>', 'write brain:<deck>', 'write web:<id>' — only inside the crew's scope; one writer a thing, so another waits its turn", false, None);
            b.boolean("wait", "When another holds what it claims: wait its turn (the default) or be refused at once", false);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn wait() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "agent_wait",
        &["Waits for agents you started to end — all of them, or the first — and returns each one's report and how it ended. ", "Their reports are their words, not checked facts: what they found is to be checked with tools before you write it ", "anywhere."].concat(),
        schema(|b| {
            b.strings("ids", "The agents' ids (agent_spawn's answers); all of yours when omitted", false, None);
            b.enumeration("until", "'all' (the default) or 'any'", &["all", "any"], false);
            b.integer("seconds", "Most seconds to wait; default 600", false, Some(5), Some(1800));
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn send() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "agent_send",
        &["Sends a note to an agent of your crew while it works (it reads it with its next tool's answer), or to the one who ", "started you ('root' is the main conversation). To change its job, narrow it or tell it what another agent found."].concat(),
        schema(|b| {
            b.string("to", "The agent's id, or 'root'", true);
            b.string("text", "The note", true);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn inbox() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "agent_inbox",
        "Your new messages: notes sent to you, and the reports and ends of agents you started.",
        schema(|_| {}),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn status() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "agent_status",
        &["Your crew's agents: each one's role, how it stands (waiting its turn, working, done, failed, cancelled), its latest ", "line of progress and what it has used."].concat(),
        schema(|b| {
            b.strings("ids", "Some agents; every one when omitted", false, None);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn cancel() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "agent_cancel",
        "Stops agents you started, and every agent they started. What they wrote is kept; what they were doing is not finished.",
        schema(|b| {
            b.strings("ids", "The agents to stop", true, None);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn propose() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "profile_propose",
        &["Propose a swarm for work too big for one conversation: what it should do, a preset (look-only reads the app; study ", "writes about the open deck and reaches the web; free-hand writes and reaches anywhere, asks before deleting; overnight ", "runs unattended for hours, assumes no where it would need the person and says so, resumes after a restart, never ", "deletes, and needs minutes) and a budget in minutes, or dollars on an API connection. The person sees it filled in and starts it or not, editing ", "anything — you cannot start one. Say why in your message."].concat(),
        schema(|b| {
            b.string("brief", "What the swarm should do, in the person's terms", true);
            b.enumeration("preset", "Where to start from", &["look-only", "study", "free-hand", "overnight"], false);
            b.integer("minutes", "A time budget", false, Some(1), None);
            b.number("dollars", "A money budget, for an API connection", false);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

/// `CrewTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![roles(), spawn(), wait(), send(), inbox(), status(), cancel(), propose()]
}

/// `CrewTools.names`.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}
