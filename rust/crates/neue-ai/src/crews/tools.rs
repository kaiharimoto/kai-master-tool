//! The crew's tools (`AiCrewTools.kt`, O.1): starting agents, waiting for them, talking with them. Who calls is the panel's
//! conversation or an agent of its crew; what it may start is the supervisor's to decide.

use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::run_profile;
use neue_core::ai::questions::reading;
use neue_core::ai::{crew_tools, tool_spec};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_net::live::Stop;

use super::agent::CrewRun;
use super::asked::Ask;
use super::handing::WHY;
use super::running::Crews;

/// `AgentRecipe.PREFIX`: a role that is an agent of the open deck's code library.
const RECIPE: &str = "agent:";

/// Why no agent is started in the conversation of a swarm that is over: the budget the person gave it is over too, and an agent begun there
/// would have none (B1628).
const RUN_OVER: &str = "This conversation's swarm is over, and the budget the person gave it with it. More agents are a new swarm: \
                        profile_propose shows the person one, which they start. Or do it here yourself, with delegate for a long reading.";

/// A tool's answer (`MetaAnswer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// What the model reads.
    pub content: String,
    /// What the chat shows for it.
    pub summary: String,
    /// Whether it failed.
    pub is_error: bool,
}

/// A swarm the conversation proposes (`CrewProposal`): the start dialog, filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    /// What it should do.
    pub brief: String,
    /// Which profile it starts from.
    pub preset: String,
    /// A clock, in minutes.
    pub minutes: Option<i32>,
    /// A limit in dollars.
    pub dollars: Option<f64>,
}

/// What the tools ask of the app beside its crews.
pub trait Asks {
    /// `AiCodeTools.agentRole(h, ai, deck, asked)`: an agent Ai wrote for the open deck, admitted on this device.
    ///
    /// # Errors
    ///
    /// Why it is not to be had, as the tool says it.
    fn recipe(&self, asked: &str) -> Result<AgentRole, String>;

    /// The deck open in the builder and the web it belongs to, by their ids.
    fn deck(&self) -> (Option<String>, Option<String>);

    /// `SyncPlatform.deviceName`: what this computer is called.
    fn device(&self) -> String;

    /// `ai.crewProposal = …; ai.crewStartOpen = true`: the person is shown the start dialog.
    fn propose(&self, proposal: Proposal);
}

pub(super) fn ok(content: impl Into<String>, summary: impl Into<String>) -> Answer {
    Answer { content: content.into(), summary: summary.into(), is_error: false }
}

pub(super) fn fail(why: impl Into<String>) -> Answer {
    let why = why.into();
    Answer { content: why.clone(), summary: why, is_error: true }
}

fn roles() -> String {
    let said = |r: &AgentRole| {
        let mut tools = r.tools.clone();
        tools.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        let starts = if r.spawns.is_empty() { "none".to_string() } else { r.spawns.join(", ") };
        format!(
            "{}: {} Rounds: {} by default, at most {}. Starts agents: {starts}. Tools: {}.",
            r.name,
            r.summary,
            r.steps,
            r.most_steps,
            tools.join(", ")
        )
    };
    agent_role::all().iter().map(said).collect::<Vec<_>>().join("\n\n")
        + "\n\nagent:<name>: an agent package of the open deck's code library (code_list lists them), admitted on this device \u{2014} it only looks, with the tools and packages its recipe names."
}

fn status(crew: &CrewSnapshot, ids: &[String]) -> Answer {
    let rows: Vec<String> = crew
        .tasks
        .iter()
        .filter(|t| ids.is_empty() || ids.contains(&t.id))
        .map(|t| {
            let mut row = format!("{} ({}, from {}): {}", t.id, t.role, t.parent, t.state.word());
            if !kotlin::is_blank(&t.progress) && !t.state.ended() {
                row += &format!(" \u{2014} {}", t.progress);
            }
            row += &format!(" \u{2014} {} tokens", t.spent.read() + t.spent.output);
            if !kotlin::is_blank(&t.why) {
                row += &format!(" \u{2014} {}", reading::quote(&t.why, WHY));
            }
            row
        })
        .collect();
    let said = if rows.is_empty() { "No agents yet.".to_string() } else { rows.join("\n") };
    ok(said, format!("Swarm: {} working", crew.active().count()))
}

/// A call of one of them.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    /// The agent that asks; none for the panel's conversation.
    pub me: Option<&'a CrewRun>,
    /// The conversation whose crew it is; none when there is no conversation yet.
    pub conversation: Option<&'a str>,
    /// Ends a wait of it.
    pub stop: &'a Stop,
}

impl Crews {
    /// `AiCrewTools.run(name, i)`: its answer, or none when it is not one of the crew's tools. It may take as long as an
    /// agent it waits for. A call whose conversation was stopped meanwhile says so, and nobody hears it.
    #[must_use]
    pub fn tool(&self, call: Call<'_>, asks: &dyn Asks, name: &str, input: &Object) -> Option<Answer> {
        if !crew_tools::names().iter().any(|known| known == name) {
            return None;
        }
        let Some(conversation) = call.me.map(|me| me.crew.as_str()).or(call.conversation) else {
            return Some(fail("Agents belong to a conversation: there is none yet."));
        };
        let me = call.me.map_or(crew_log::ROOT, |me| me.task.as_str());
        Some(match name {
            "agent_roles" => ok(roles(), "Read the roles"),
            "agent_spawn" => self.spawn_tool(call, conversation, asks, input).unwrap_or_else(fail),
            "agent_wait" => self.wait_tool(conversation, me, input, call.stop),
            "agent_send" => self.send_tool(conversation, me, input),
            "agent_inbox" => {
                let crew = self.of(conversation);
                let (new, now) = (crew.inbox(me), crew.snapshot());
                match crew.handing(me, |handing| handing.read(&now.tasks, new)) {
                    None => ok("No new messages.", "No new messages"),
                    Some((said, many)) => ok(said, format!("{many} new messages")),
                }
            }
            "agent_status" => status(&self.of(conversation).snapshot(), &tool_spec::strings(input, "ids")),
            "agent_cancel" => {
                let crew = self.of(conversation);
                let mine = started_by(&crew.snapshot(), me);
                let ids: Vec<String> =
                    tool_spec::strings(input, "ids").into_iter().filter(|id| mine.contains(id)).collect();
                if ids.is_empty() {
                    return Some(fail("Name agents you started."));
                }
                let n = crew.cancel(&ids);
                ok(format!("Stopped {n} agent{}.", if n == 1 { "" } else { "s" }), format!("Stopped {n} agents"))
            }
            "profile_propose" => propose(call.me, asks, input),
            _ => return None,
        })
    }

    fn spawn_tool(
        &self,
        call: Call<'_>,
        conversation: &str,
        asks: &dyn Asks,
        input: &Object,
    ) -> Result<Answer, String> {
        if self.run_is_over(conversation) {
            return Err(RUN_OVER.to_string());
        }
        let asked = kotlin::trim(tool_spec::string(input, "role").unwrap_or_default());
        // An agent Ai wrote for the deck: its recipe, admitted on this device, is the role.
        let role = if asked.starts_with(RECIPE) { Some(asks.recipe(asked)?) } else { agent_role::named(Some(asked)) };
        let mut claims = Vec::new();
        for word in tool_spec::strings(input, "claims") {
            claims.push(Claim::parse(&word).ok_or_else(|| {
                format!("\u{201c}{word}\u{201d} names nothing a task can claim: 'write playbook:<deck>', 'write guide:<deck>', 'write brain:<deck>', 'write web:<id>'.")
            })?);
        }
        if let Some(role) = role.as_ref().filter(|r| r.looks_only)
            && claims.iter().any(|c| c.write)
        {
            return Err(format!("A {} only reads: start a worker to write.", role.name));
        }
        let ask = Ask {
            caller: call.me,
            stop: Some(call.stop),
            steps: tool_spec::int(input, "steps"),
            claims,
            wait_claims: tool_spec::bool(input, "wait").unwrap_or(true),
            ..Ask::new(conversation, role.as_ref(), tool_spec::string(input, "brief").unwrap_or_default())
        };
        let spawned = self.spawn(&ask);
        match (spawned.task, role) {
            (Some(task), Some(role)) => Ok(ok(
                format!("Started {task} ({}). It works while you go on; agent_wait for its report.", role.name),
                format!("Started {task}, a {}", role.name),
            )),
            _ => Err(spawned.refused.unwrap_or_else(|| "Not started.".to_string())),
        }
    }

    /// The reports of agents that `me` started, each handed over once and none left out without a word. Named ones are handed over again.
    fn wait_tool(&self, conversation: &str, me: &str, input: &Object, stop: &Stop) -> Answer {
        let crew = self.of(conversation);
        let now = crew.snapshot();
        let mine = started_by(&now, me);
        let named = tool_spec::strings(input, "ids");
        let every = named.is_empty();
        let mut ids = if every { mine.clone() } else { named };
        ids.retain(|id| mine.contains(id));
        if ids.is_empty() {
            return fail("You have no agents to wait for.");
        }
        let all = tool_spec::string(input, "until") != Some("any");
        let new = |now: &CrewSnapshot| -> Vec<String> {
            let has = |id: &String| now.task(id).is_some_and(|t| crew.handing(me, |handing| handing.has(t)));
            ids.iter().filter(|id| !has(id)).cloned().collect()
        };
        // Those whose report is still owed, of the named ones too: the same ids named again hand over what there was no room for, and the
        // first to end is the first since this was last asked. Where every named one was handed over, they begin again.
        let owed = new(&now);
        let had: Vec<String> =
            ids.iter().filter(|id| !every && !owed.is_empty() && !owed.contains(id)).cloned().collect();
        let waits = if owed.is_empty() && !every { ids.clone() } else { owed };
        if waits.is_empty() {
            let had = format!(
                "You have the reports of all {} agents you started. agent_wait with ids hands one over again.",
                ids.len()
            );
            let notes = crew.inbox(me);
            let notes = crew.handing(me, |handing| handing.waited(&[], notes));
            let said = if notes.is_empty() { had } else { format!("{had}\n\n{notes}") };
            return ok(said, "No new reports");
        }
        let seconds = tool_spec::int(input, "seconds").unwrap_or(600).clamp(5, 1800);
        let Ok(got) = crew.wait(&waits, all, i64::from(seconds) * 1000, Some(me), stop) else {
            return fail("The wait was stopped.");
        };
        let ended = got.iter().filter(|t| t.state.ended()).count();
        // What the reports say is in this answer: read.
        let inbox = crew.inbox(me);
        let mut said = crew.handing(me, |handing| handing.waited(&got, inbox));
        if !had.is_empty() {
            let had = had.join(", ");
            said += &format!(
                "\n\n[You have the reports of {had} already: agent_wait with those ids alone hands them over again]"
            );
        }
        ok(said, format!("{ended} of {} agents ended", got.len()))
    }

    fn send_tool(&self, conversation: &str, me: &str, input: &Object) -> Answer {
        let crew = self.of(conversation);
        let to = kotlin::trim(tool_spec::string(input, "to").unwrap_or_default());
        let now = crew.snapshot();
        // The one who started you (the root has none), or an agent you started.
        let mine = now.task(me).is_some_and(|t| t.parent == to) || now.task(to).is_some_and(|t| t.parent == me);
        if !mine {
            return fail("You may write to the agents you started and to the one who started you.");
        }
        // A note carries what its sender read from outside, the root's included, both ways.
        if let Err(why) = self.reviews().outside().inherit(conversation, to, &[me.to_string()]) {
            return fail(format!("Not sent: what you read from outside could not be written down for them. {why}"));
        }
        match crew.send(me, to, tool_spec::string(input, "text").unwrap_or_default()) {
            Some(why) => fail(why),
            None => ok(format!("Sent to {to}."), format!("Note to {to}")),
        }
    }
}

fn started_by(crew: &CrewSnapshot, me: &str) -> Vec<String> {
    crew.children(me).map(|t| t.id.clone()).collect()
}

fn propose(me: Option<&CrewRun>, asks: &dyn Asks, input: &Object) -> Answer {
    // The panel's conversation proposes to the person; an agent reports to its starter instead.
    if me.is_some() {
        return fail("Only the conversation the person is in proposes a swarm: say it in your report.");
    }
    let brief = kotlin::trim(tool_spec::string(input, "brief").unwrap_or_default());
    if brief.is_empty() {
        return fail("Say what the swarm should do.");
    }
    let preset = tool_spec::string(input, "preset").filter(|p| run_profile::PRESETS.contains(p));
    asks.propose(Proposal {
        brief: brief.to_string(),
        preset: preset.unwrap_or(run_profile::LOOK_ONLY).to_string(),
        minutes: tool_spec::int(input, "minutes"),
        dollars: tool_spec::double(input, "dollars"),
    });
    ok(
        "Shown to the person as the swarm's start, filled in. They start it, edit it or close it; you cannot start it. If they start it, a new conversation begins with it.",
        "Proposed a swarm",
    )
}
